//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_add_item.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/commands/cmd_add_item.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Command type identifier returned by [`CmdAddItem::get_type`].
pub const CMD_ADD_ITEM_TYPE: &str = "add item";

/// Base command interface mirroring upstream `CmdGeneric` (`cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Executes the command's action.
    fn execute(&mut self);

    /// Returns the command type string (empty by default in `CmdGeneric`).
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command may be removed during queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Playlist entry created when enqueueing an item in the skins2 playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistItem {
    /// Normalized media URI.
    pub uri: String,
    /// Optional metadata associated with the input item.
    pub meta: VlcMeta,
}

impl PlaylistItem {
    /// Creates a new [`PlaylistItem`] with the given URI and empty metadata.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Playlist interface targeted by [`CmdAddItem`] during execution.
pub trait SkinsPlaylist {
    /// Appends `uri` to the playlist and optionally starts playback immediately.
    ///
    /// Returns the index of the enqueued item on success.
    fn append_and_maybe_play(&mut self, uri: &str, play_now: bool) -> VlcResult<usize>;
}

/// Thread-safe handle to a skins2 playlist backend (analogous to `intf_thread_t` playlist access).
pub type SharedPlaylist = Arc<Mutex<dyn SkinsPlaylist + Send>>;

/// In-memory skins2 playlist state mirroring `vlc_playlist_AppendOne`,
/// `vlc_playlist_IndexOfMedia`, and `vlc_playlist_PlayAt` interactions.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PlaylistState {
    items: Vec<PlaylistItem>,
    current_index: Option<usize>,
    playing: bool,
}

impl PlaylistState {
    /// Creates an empty playlist state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a [`PlaylistItem`] to the end of the playlist, returning its index.
    pub fn append_one(&mut self, item: PlaylistItem) -> usize {
        let index = self.items.len();
        self.items.push(item);
        index
    }

    /// Finds the first index matching `uri`.
    pub fn index_of_uri(&self, uri: &str) -> Option<usize> {
        self.items.iter().position(|item| item.uri == uri)
    }

    /// Starts playback at `index` if it is within bounds.
    pub fn play_at(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len {})",
                self.items.len()
            )));
        }
        self.current_index = Some(index);
        self.playing = true;
        Ok(())
    }

    /// Returns all queued items in order.
    pub fn items(&self) -> &[PlaylistItem] {
        &self.items
    }

    /// Returns the currently active playlist index, if any.
    pub fn current_index(&self) -> Option<usize> {
        self.current_index
    }

    /// Returns `true` if playback has been triggered.
    pub fn is_playing(&self) -> bool {
        self.playing
    }
}

impl SkinsPlaylist for PlaylistState {
    fn append_and_maybe_play(&mut self, uri: &str, play_now: bool) -> VlcResult<usize> {
        let index = self.append_one(PlaylistItem::new(uri));
        if play_now {
            self.play_at(index)?;
        }
        Ok(index)
    }
}

/// Converts a local filesystem path (or existing `scheme://...` URI) into a URI,
/// matching `CmdAddItem::execute`'s `strstr(m_name.c_str(), "://")` / `vlc_path2uri` flow.
pub fn path_to_uri(name: &str) -> VlcResult<String> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("item name/path cannot be empty".to_string()));
    }
    if name.contains('\0') {
        return Err(VlcError::InvalidArg(
            "item name/path cannot contain NUL byte".to_string(),
        ));
    }
    if name.contains("://") {
        return Ok(name.to_string());
    }

    let normalized = name.replace('\\', "/");
    let mut out = String::with_capacity(normalized.len() + 8);

    if let Some(unc_rest) = normalized.strip_prefix("//") {
        out.push_str("file://");
        percent_encode_path(unc_rest, &mut out);
    } else if is_windows_drive_path(&normalized) {
        out.push_str("file:///");
        let bytes = normalized.as_bytes();
        out.push(bytes[0] as char);
        out.push(':');
        percent_encode_path(&normalized[2..], &mut out);
    } else if normalized.starts_with('/') {
        out.push_str("file://");
        percent_encode_path(&normalized, &mut out);
    } else {
        out.push_str("file:///");
        percent_encode_path(&normalized, &mut out);
    }

    Ok(out)
}

fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn percent_encode_path(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in input.as_bytes() {
        let unreserved_or_slash =
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/');
        if unreserved_or_slash {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}

/// "Add item" command (`CmdAddItem` from `cmd_add_item.hpp`).
#[derive(Clone)]
pub struct CmdAddItem {
    /// Optional shared playlist interface (`pIntf` in upstream C++).
    intf: Option<SharedPlaylist>,
    /// Name or URI of the item to enqueue (`m_name`).
    name: String,
    /// Whether to play the item immediately (`m_playNow`).
    play_now: bool,
    /// Last error encountered by [`CmdGeneric::execute`], if any.
    last_error: Option<VlcError>,
}

impl fmt::Debug for CmdAddItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CmdAddItem")
            .field("has_intf", &self.intf.is_some())
            .field("name", &self.name)
            .field("play_now", &self.play_now)
            .field("last_error", &self.last_error)
            .finish()
    }
}

impl CmdAddItem {
    /// Constructs a new `CmdAddItem` bound to `intf`.
    ///
    /// Mirrors `CmdAddItem(intf_thread_t *pIntf, const std::string &rName, bool playNow)`.
    pub fn new(intf: SharedPlaylist, name: impl Into<String>, play_now: bool) -> Self {
        Self {
            intf: Some(intf),
            name: name.into(),
            play_now,
            last_error: None,
        }
    }

    /// Constructs a `CmdAddItem` without an attached playlist handle, useful for
    /// deferred execution via [`CmdAddItem::execute_on`].
    pub fn without_intf(name: impl Into<String>, play_now: bool) -> Self {
        Self {
            intf: None,
            name: name.into(),
            play_now,
            last_error: None,
        }
    }

    /// Returns the item name or URI (`m_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns whether the item should be played immediately (`m_playNow`).
    pub fn play_now(&self) -> bool {
        self.play_now
    }

    /// Returns the command type string `"add item"`.
    pub fn get_type(&self) -> &str {
        CMD_ADD_ITEM_TYPE
    }

    /// Returns the error from the most recent [`CmdGeneric::execute`] call, if it failed.
    pub fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }

    /// Normalizes `self.name` into a URI in place when it does not already contain `"://"`.
    pub fn resolve_uri(&mut self) -> VlcResult<&str> {
        if !self.name.contains("://") {
            self.name = path_to_uri(&self.name)?;
        } else if self.name.contains('\0') {
            return Err(VlcError::InvalidArg(
                "item URI cannot contain NUL byte".to_string(),
            ));
        }
        Ok(&self.name)
    }

    /// Executes the command against an explicit `playlist` target, returning the enqueued index.
    pub fn execute_on(&mut self, playlist: &mut dyn SkinsPlaylist) -> VlcResult<usize> {
        let play_now = self.play_now;
        let uri = self.resolve_uri()?.to_string();
        playlist.append_and_maybe_play(&uri, play_now)
    }

    /// Executes the command against the bound `intf` playlist handle, returning the enqueued index.
    pub fn try_execute(&mut self) -> VlcResult<usize> {
        let uri = self.resolve_uri()?.to_string();
        let intf = self.intf.as_ref().ok_or(VlcError::NoObj)?;
        let mut playlist = intf
            .lock()
            .map_err(|_| VlcError::Generic("playlist lock poisoned".to_string()))?;
        playlist.append_and_maybe_play(&uri, self.play_now)
    }
}

impl CmdGeneric for CmdAddItem {
    fn execute(&mut self) {
        match self.try_execute() {
            Ok(_) => self.last_error = None,
            Err(err) => self.last_error = Some(err),
        }
    }

    fn get_type(&self) -> &str {
        CMD_ADD_ITEM_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cmd_add_item_type_and_accessors() {
        let playlist = Arc::new(Mutex::new(PlaylistState::new()));
        let cmd = CmdAddItem::new(playlist, "https://example.org/stream.mkv", true);

        assert_eq!(cmd.get_type(), "add item");
        assert_eq!(CmdGeneric::get_type(&cmd), CMD_ADD_ITEM_TYPE);
        assert_eq!(cmd.name(), "https://example.org/stream.mkv");
        assert!(cmd.play_now());
        assert!(cmd.last_error().is_none());

        let other = CmdAddItem::without_intf("file:///other.mp3", false);
        assert!(cmd.check_remove(&other));
    }

    #[test]
    fn test_execute_enqueues_uri_without_autoplay() {
        let playlist = Arc::new(Mutex::new(PlaylistState::new()));
        let mut cmd = CmdAddItem::new(playlist.clone(), "rtsp://127.0.0.1/live", false);

        CmdGeneric::execute(&mut cmd);
        assert!(cmd.last_error().is_none());

        let guard = playlist.lock().unwrap();
        assert_eq!(guard.items().len(), 1);
        assert_eq!(guard.items()[0].uri, "rtsp://127.0.0.1/live");
        assert_eq!(guard.current_index(), None);
        assert!(!guard.is_playing());
    }

    #[test]
    fn test_execute_converts_local_paths_and_plays_immediately() {
        let playlist = Arc::new(Mutex::new(PlaylistState::new()));

        let mut unix_cmd = CmdAddItem::new(playlist.clone(), "/media/My Song #1.mp3", false);
        let idx0 = unix_cmd.try_execute().unwrap();
        assert_eq!(idx0, 0);
        assert_eq!(unix_cmd.name(), "file:///media/My%20Song%20%231.mp3");

        let mut win_cmd = CmdAddItem::new(playlist.clone(), r"C:\Media\clip 1.mkv", true);
        let idx1 = win_cmd.try_execute().unwrap();
        assert_eq!(idx1, 1);
        assert_eq!(win_cmd.name(), "file:///C:/Media/clip%201.mkv");

        let guard = playlist.lock().unwrap();
        assert_eq!(guard.items().len(), 2);
        assert_eq!(guard.current_index(), Some(1));
        assert!(guard.is_playing());
    }

    #[test]
    fn test_execute_error_handling_detached_and_invalid_input() {
        let mut detached = CmdAddItem::without_intf("file:///valid.ogg", false);
        CmdGeneric::execute(&mut detached);
        assert_eq!(detached.last_error(), Some(&VlcError::NoObj));

        let mut local_playlist = PlaylistState::new();
        assert_eq!(detached.execute_on(&mut local_playlist), Ok(0));
        assert_eq!(local_playlist.index_of_uri("file:///valid.ogg"), Some(0));

        let mut empty = CmdAddItem::without_intf("", true);
        assert!(matches!(empty.try_execute(), Err(VlcError::InvalidArg(_))));

        let mut nul_uri = CmdAddItem::without_intf("http://example.com/\0bad", false);
        assert!(matches!(nul_uri.try_execute(), Err(VlcError::InvalidArg(_))));
    }
}
