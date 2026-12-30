//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_playlist.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/commands/cmd_playlist.cpp` (with command declarations
//!   from `modules/gui/skins2/commands/cmd_playlist.hpp`)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later distribution)

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Playlist playback repeat mode (`enum vlc_playlist_playback_repeat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Playlist playback order (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Lightweight input media item (`input_item_t` created via `input_item_New`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: Option<String>,
}

impl InputItem {
    /// Mirrors `input_item_New(uri, name)`.
    pub fn new(uri: impl Into<String>, name: Option<String>) -> Self {
        Self {
            uri: uri.into(),
            name,
        }
    }
}

/// Skins2 list interface used by `CmdPlaylistDel` (`VarList::delSelected`).
pub trait SkinsList {
    fn del_selected(&mut self);
}

/// Playlist backend interface matching the `vlc_playlist_*` operations used in `cmd_playlist.cpp`.
pub trait SkinsPlaylist {
    fn next(&mut self) -> VlcResult<()>;
    fn prev(&mut self) -> VlcResult<()>;
    fn set_playback_order(&mut self, order: PlaylistPlaybackOrder);
    fn set_playback_repeat(&mut self, repeat: PlaylistPlaybackRepeat);
    fn append_one(&mut self, media: InputItem) -> VlcResult<usize>;
    fn index_of_media(&self, uri: &str) -> Option<usize>;
    fn play_at(&mut self, index: usize) -> VlcResult<()>;
    fn export(&mut self, file: &str, module: &str) -> VlcResult<()>;
}

/// In-memory playlist state implementing `SkinsPlaylist` under mutex synchronization
/// (mirroring `vlc_playlist_Lock` / `vlc_playlist_Unlock`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PlaylistState {
    pub items: Vec<InputItem>,
    pub current_index: Option<usize>,
    pub order: PlaylistPlaybackOrder,
    pub repeat: PlaylistPlaybackRepeat,
    pub exports: Vec<(String, String)>,
}

impl PlaylistState {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SkinsPlaylist for PlaylistState {
    fn next(&mut self) -> VlcResult<()> {
        if self.items.is_empty() {
            return Err(VlcError::NotFound("playlist is empty".to_owned()));
        }
        let next_idx = match self.current_index {
            Some(idx) if idx + 1 < self.items.len() => idx + 1,
            Some(_) => {
                if self.repeat == PlaylistPlaybackRepeat::All {
                    0
                } else {
                    return Err(VlcError::Eof);
                }
            }
            None => 0,
        };
        self.current_index = Some(next_idx);
        Ok(())
    }

    fn prev(&mut self) -> VlcResult<()> {
        if self.items.is_empty() {
            return Err(VlcError::NotFound("playlist is empty".to_owned()));
        }
        let prev_idx = match self.current_index {
            Some(0) => {
                if self.repeat == PlaylistPlaybackRepeat::All {
                    self.items.len() - 1
                } else {
                    return Err(VlcError::Eof);
                }
            }
            Some(idx) => idx - 1,
            None => 0,
        };
        self.current_index = Some(prev_idx);
        Ok(())
    }

    fn set_playback_order(&mut self, order: PlaylistPlaybackOrder) {
        self.order = order;
    }

    fn set_playback_repeat(&mut self, repeat: PlaylistPlaybackRepeat) {
        self.repeat = repeat;
    }

    fn append_one(&mut self, media: InputItem) -> VlcResult<usize> {
        self.items.push(media);
        Ok(self.items.len() - 1)
    }

    fn index_of_media(&self, uri: &str) -> Option<usize> {
        self.items.iter().position(|item| item.uri == uri)
    }

    fn play_at(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.current_index = Some(index);
        Ok(())
    }

    fn export(&mut self, file: &str, module: &str) -> VlcResult<()> {
        if file.is_empty() || module.is_empty() {
            return Err(VlcError::InvalidArg(
                "export file and module must be non-empty".to_owned(),
            ));
        }
        self.exports.push((file.to_owned(), module.to_owned()));
        Ok(())
    }
}

/// Interface context holding shared playlist access and diagnostic error messages (`msg_Err`).
#[derive(Debug, Default)]
pub struct SkinsIntf<P: SkinsPlaylist = PlaylistState> {
    pub playlist: Arc<Mutex<P>>,
    pub error_log: Arc<Mutex<Vec<String>>>,
}

impl<P: SkinsPlaylist> Clone for SkinsIntf<P> {
    fn clone(&self) -> Self {
        Self {
            playlist: Arc::clone(&self.playlist),
            error_log: Arc::clone(&self.error_log),
        }
    }
}

impl<P: SkinsPlaylist> SkinsIntf<P> {
    pub fn new(playlist: Arc<Mutex<P>>) -> Self {
        Self {
            playlist,
            error_log: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn msg_err(&self, message: impl Into<String>) {
        if let Ok(mut log) = self.error_log.lock() {
            log.push(message.into());
        }
    }

    fn lock_playlist(&self) -> VlcResult<std::sync::MutexGuard<'_, P>> {
        self.playlist
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".to_owned()))
    }
}

/// Base command trait mirroring `CmdGeneric`.
pub trait CmdGeneric {
    fn execute(&mut self) -> VlcResult<()>;
    fn get_type(&self) -> &'static str;
    fn check_remove(&self) -> bool {
        true
    }
}

/// Converts a `file://` URI to a local filesystem path (mirrors `vlc_uri2path`).
///
/// Returns `None` for non-`file://` schemes, empty URIs, or invalid percent-encoding.
pub fn vlc_uri2path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path_part = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else if rest.starts_with('/') {
        rest.to_owned()
    } else {
        return None;
    };

    // Strip query/fragment if present.
    let raw_path = path_part
        .split(['?', '#'])
        .next()
        .unwrap_or(&path_part);

    let decoded = percent_decode(raw_path)?;
    // Normalize Windows drive URI `/C:/...` -> `C:/...`.
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        Some(decoded[1..].to_owned())
    } else {
        Some(decoded)
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_nibble(bytes[i + 1])?;
            let lo = hex_nibble(bytes[i + 2])?;
            let ch = (hi << 4) | lo;
            if ch == 0 {
                return None;
            }
            out.push(ch);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Resolves the VLC playlist export module name from a target file path
/// using the exact precedence from `CmdPlaylistSave::execute()`.
pub fn playlist_export_module(file: &str) -> Option<&'static str> {
    if file.contains(".xsp") {
        Some("export-xspf")
    } else if file.contains("m3u") {
        Some("export-m3u")
    } else if file.contains("html") {
        Some("export-html")
    } else {
        None
    }
}

/// Command to delete the selected items from a list (`CmdPlaylistDel`).
pub struct CmdPlaylistDel<'a, L: SkinsList> {
    list: &'a mut L,
}

impl<'a, L: SkinsList> CmdPlaylistDel<'a, L> {
    pub fn new(list: &'a mut L) -> Self {
        Self { list }
    }
}

impl<L: SkinsList> CmdGeneric for CmdPlaylistDel<'_, L> {
    fn execute(&mut self) -> VlcResult<()> {
        self.list.del_selected();
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        "playlist del"
    }
}

/// Command to jump to the next item (`CmdPlaylistNext`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistNext<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
}

impl<P: SkinsPlaylist> CmdPlaylistNext<P> {
    pub fn new(intf: SkinsIntf<P>) -> Self {
        Self { intf }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistNext<P> {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = self.intf.lock_playlist()?;
        pl.next()
    }

    fn get_type(&self) -> &'static str {
        "playlist next"
    }
}

/// Command to jump to the previous item (`CmdPlaylistPrevious`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistPrevious<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
}

impl<P: SkinsPlaylist> CmdPlaylistPrevious<P> {
    pub fn new(intf: SkinsIntf<P>) -> Self {
        Self { intf }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistPrevious<P> {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = self.intf.lock_playlist()?;
        pl.prev()
    }

    fn get_type(&self) -> &'static str {
        "playlist previous"
    }
}

/// Command to set the random state (`CmdPlaylistRandom`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistRandom<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
    value: bool,
}

impl<P: SkinsPlaylist> CmdPlaylistRandom<P> {
    pub fn new(intf: SkinsIntf<P>, value: bool) -> Self {
        Self { intf, value }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistRandom<P> {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = self.intf.lock_playlist()?;
        let order = if self.value {
            PlaylistPlaybackOrder::Random
        } else {
            PlaylistPlaybackOrder::Normal
        };
        pl.set_playback_order(order);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        "playlist random"
    }
}

/// Command to set the loop state (`CmdPlaylistLoop`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistLoop<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
    value: bool,
}

impl<P: SkinsPlaylist> CmdPlaylistLoop<P> {
    pub fn new(intf: SkinsIntf<P>, value: bool) -> Self {
        Self { intf, value }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistLoop<P> {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = self.intf.lock_playlist()?;
        let repeat = if self.value {
            PlaylistPlaybackRepeat::All
        } else {
            PlaylistPlaybackRepeat::None
        };
        pl.set_playback_repeat(repeat);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        "playlist loop"
    }
}

/// Command to set the repeat-current state (`CmdPlaylistRepeat`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistRepeat<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
    value: bool,
}

impl<P: SkinsPlaylist> CmdPlaylistRepeat<P> {
    pub fn new(intf: SkinsIntf<P>, value: bool) -> Self {
        Self { intf, value }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistRepeat<P> {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = self.intf.lock_playlist()?;
        let repeat = if self.value {
            PlaylistPlaybackRepeat::Current
        } else {
            PlaylistPlaybackRepeat::None
        };
        pl.set_playback_repeat(repeat);
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        "playlist repeat"
    }
}

/// Command to load a playlist (`CmdPlaylistLoad`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistLoad<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
    file: String,
}

impl<P: SkinsPlaylist> CmdPlaylistLoad<P> {
    pub fn new(intf: SkinsIntf<P>, file: impl Into<String>) -> Self {
        Self {
            intf,
            file: file.into(),
        }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistLoad<P> {
    fn execute(&mut self) -> VlcResult<()> {
        if vlc_uri2path(&self.file).is_none() {
            self.intf
                .msg_err(format!("unable to load playlist {}", self.file));
            return Err(VlcError::InvalidArg(format!(
                "unable to load playlist {}",
                self.file
            )));
        }

        let media = InputItem::new(self.file.clone(), None);
        let mut pl = self.intf.lock_playlist()?;
        pl.append_one(media)?;
        if let Some(index) = pl.index_of_media(&self.file) {
            pl.play_at(index)?;
        }
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        "playlist load"
    }
}

/// Command to save/export a playlist (`CmdPlaylistSave`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistSave<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
    file: String,
}

impl<P: SkinsPlaylist> CmdPlaylistSave<P> {
    pub fn new(intf: SkinsIntf<P>, file: impl Into<String>) -> Self {
        Self {
            intf,
            file: file.into(),
        }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistSave<P> {
    fn execute(&mut self) -> VlcResult<()> {
        let Some(module) = playlist_export_module(&self.file) else {
            self.intf
                .msg_err("Did not recognise playlist export file type");
            return Err(VlcError::Unsupported(
                "Did not recognise playlist export file type".to_owned(),
            ));
        };

        let mut pl = self.intf.lock_playlist()?;
        pl.export(&self.file, module)
    }

    fn get_type(&self) -> &'static str {
        "playlist save"
    }
}

/// Command to start playback at the first playlist item (`CmdPlaylistFirst`).
#[derive(Debug, Clone)]
pub struct CmdPlaylistFirst<P: SkinsPlaylist = PlaylistState> {
    intf: SkinsIntf<P>,
}

impl<P: SkinsPlaylist> CmdPlaylistFirst<P> {
    pub fn new(intf: SkinsIntf<P>) -> Self {
        Self { intf }
    }
}

impl<P: SkinsPlaylist> CmdGeneric for CmdPlaylistFirst<P> {
    fn execute(&mut self) -> VlcResult<()> {
        let mut pl = self.intf.lock_playlist()?;
        pl.play_at(0)
    }

    fn get_type(&self) -> &'static str {
        "playlist first"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockList {
        deleted_calls: usize,
    }

    impl SkinsList for MockList {
        fn del_selected(&mut self) {
            self.deleted_calls += 1;
        }
    }

    #[test]
    fn test_playback_order_and_repeat_commands() {
        let state = Arc::new(Mutex::new(PlaylistState::new()));
        let intf = SkinsIntf::new(Arc::clone(&state));

        CmdPlaylistRandom::new(intf.clone(), true).execute().unwrap();
        assert_eq!(state.lock().unwrap().order, PlaylistPlaybackOrder::Random);

        CmdPlaylistRandom::new(intf.clone(), false).execute().unwrap();
        assert_eq!(state.lock().unwrap().order, PlaylistPlaybackOrder::Normal);

        CmdPlaylistLoop::new(intf.clone(), true).execute().unwrap();
        assert_eq!(state.lock().unwrap().repeat, PlaylistPlaybackRepeat::All);

        CmdPlaylistRepeat::new(intf.clone(), true).execute().unwrap();
        assert_eq!(state.lock().unwrap().repeat, PlaylistPlaybackRepeat::Current);

        CmdPlaylistRepeat::new(intf, false).execute().unwrap();
        assert_eq!(state.lock().unwrap().repeat, PlaylistPlaybackRepeat::None);
    }

    #[test]
    fn test_load_navigation_and_delete_commands() {
        let state = Arc::new(Mutex::new(PlaylistState::new()));
        let intf = SkinsIntf::new(Arc::clone(&state));

        let uri1 = "file:///media/my%20playlist.xspf";
        let uri2 = "file:///C:/music/second.m3u";
        CmdPlaylistLoad::new(intf.clone(), uri1).execute().unwrap();
        CmdPlaylistLoad::new(intf.clone(), uri2).execute().unwrap();
        assert_eq!(state.lock().unwrap().current_index, Some(1));

        CmdPlaylistPrevious::new(intf.clone()).execute().unwrap();
        assert_eq!(state.lock().unwrap().current_index, Some(0));

        CmdPlaylistNext::new(intf.clone()).execute().unwrap();
        assert_eq!(state.lock().unwrap().current_index, Some(1));

        CmdPlaylistFirst::new(intf.clone()).execute().unwrap();
        assert_eq!(state.lock().unwrap().current_index, Some(0));

        let invalid = CmdPlaylistLoad::new(intf.clone(), "https://example.com/list.m3u").execute();
        assert!(invalid.is_err());
        assert_eq!(intf.error_log.lock().unwrap().len(), 1);

        let mut list = MockList { deleted_calls: 0 };
        let mut del_cmd = CmdPlaylistDel::new(&mut list);
        assert_eq!(del_cmd.get_type(), "playlist del");
        del_cmd.execute().unwrap();
        assert_eq!(list.deleted_calls, 1);
    }

    #[test]
    fn test_save_export_module_detection_and_uri2path() {
        assert_eq!(vlc_uri2path("file:///tmp/my%20list.xspf").as_deref(), Some("/tmp/my list.xspf"));
        assert_eq!(vlc_uri2path("file://localhost/tmp/a.m3u").as_deref(), Some("/tmp/a.m3u"));
        assert_eq!(vlc_uri2path("file:///C:/a/b.m3u").as_deref(), Some("C:/a/b.m3u"));
        assert_eq!(vlc_uri2path("http://example.com/a.m3u"), None);
        assert_eq!(vlc_uri2path("file:///bad%ZZ"), None);

        let state = Arc::new(Mutex::new(PlaylistState::new()));
        let intf = SkinsIntf::new(Arc::clone(&state));

        CmdPlaylistSave::new(intf.clone(), "/tmp/out.xspf").execute().unwrap();
        CmdPlaylistSave::new(intf.clone(), "/tmp/out.m3u8").execute().unwrap();
        CmdPlaylistSave::new(intf.clone(), "/tmp/out.html").execute().unwrap();
        assert!(CmdPlaylistSave::new(intf.clone(), "/tmp/out.txt").execute().is_err());

        let locked = state.lock().unwrap();
        assert_eq!(
            locked.exports,
            vec![
                ("/tmp/out.xspf".to_owned(), "export-xspf".to_owned()),
                ("/tmp/out.m3u8".to_owned(), "export-m3u".to_owned()),
                ("/tmp/out.html".to_owned(), "export-html".to_owned()),
            ]
        );
        assert_eq!(intf.error_log.lock().unwrap().len(), 1);
    }
}
