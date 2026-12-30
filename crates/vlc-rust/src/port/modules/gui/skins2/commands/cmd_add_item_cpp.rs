//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_add_item.cpp`
//! (and its companion declaration `modules/gui/skins2/commands/cmd_add_item.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the skins2 `CmdAddItem` command, which normalizes a local path
//! to a `file://` URI if no scheme separator (`"://"`) is present, creates an
//! `InputItem`, locks the playlist, appends the item, and optionally starts
//! playback at the newly inserted item's index.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Command type identifier returned by `CmdAddItem::get_type` (`"add item"`).
pub const CMD_ADD_ITEM_TYPE: &str = "add item";

static NEXT_INPUT_ITEM_ID: AtomicU64 = AtomicU64::new(1);

/// Base command interface corresponding to `CmdGeneric` in `cmd_generic.hpp`.
pub trait SkinCommand {
    /// Execute the command action.
    fn execute(&mut self) -> VlcResult<()>;

    /// Return the static command type identifier.
    fn get_type(&self) -> &'static str;

    /// During command-queue reduction, indicate whether this command may be coalesced/removed.
    fn check_remove(&self) -> bool {
        true
    }
}

/// Pure-Rust representation of VLC's `input_item_t` created by `input_item_New`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    id: u64,
    uri: String,
    name: String,
    duration: VlcTick,
    meta: VlcMeta,
}

impl InputItem {
    /// Create a new `InputItem` (`input_item_New(psz_uri, psz_name)`).
    ///
    /// Returns `VlcError::InvalidArg` if `uri` is empty. When `name` is `None`,
    /// defaults to the URI string (matching VLC's `psz_name == NULL` behavior).
    pub fn new(uri: impl Into<String>, name: Option<&str>) -> VlcResult<Arc<Self>> {
        let uri = uri.into();
        if uri.is_empty() {
            return Err(VlcError::InvalidArg("input item URI cannot be empty".into()));
        }
        let resolved_name = match name {
            Some(n) if !n.is_empty() => n.to_owned(),
            _ => uri.clone(),
        };
        Ok(Arc::new(Self {
            id: NEXT_INPUT_ITEM_ID.fetch_add(1, Ordering::Relaxed),
            uri,
            name: resolved_name,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }))
    }

    /// Unique instance identity used by `SkinsPlaylist::index_of_media`.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Item URI / MRL.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Display name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Item duration (`VLC_TICK_INVALID` when unknown).
    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Associated metadata map.
    pub fn meta(&self) -> &VlcMeta {
        &self.meta
    }
}

#[derive(Debug, Default)]
struct PlaylistState {
    items: Vec<Arc<InputItem>>,
    current_index: Option<usize>,
    playing: bool,
}

/// Thread-safe playlist model modeling `vlc_playlist_t` operations used by `CmdAddItem`.
#[derive(Debug, Default)]
pub struct SkinsPlaylist {
    state: Mutex<PlaylistState>,
}

impl SkinsPlaylist {
    /// Create an empty `SkinsPlaylist`.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn lock_state(&self) -> VlcResult<std::sync::MutexGuard<'_, PlaylistState>> {
        self.state
            .lock()
            .map_err(|_| VlcError::Generic("playlist mutex poisoned".into()))
    }

    /// Append a single item to the playlist (`vlc_playlist_AppendOne`).
    pub fn append_one(&self, media: Arc<InputItem>) -> VlcResult<()> {
        let mut guard = self.lock_state()?;
        guard.items.push(media);
        Ok(())
    }

    /// Return the index of `media` by unique item identity (`vlc_playlist_IndexOfMedia`).
    pub fn index_of_media(&self, media: &InputItem) -> VlcResult<Option<usize>> {
        let guard = self.lock_state()?;
        Ok(guard.items.iter().position(|entry| entry.id() == media.id()))
    }

    /// Start playback at `index` (`vlc_playlist_PlayAt`).
    pub fn play_at(&self, index: usize) -> VlcResult<()> {
        let mut guard = self.lock_state()?;
        if index >= guard.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "playlist index {index} out of bounds (len={})",
                guard.items.len()
            )));
        }
        guard.current_index = Some(index);
        guard.playing = true;
        Ok(())
    }

    /// Atomically lock the playlist, append `media`, and if `play_now` is true,
    /// locate `media` and call `play_at`, matching `CmdAddItem::execute`.
    pub fn append_and_maybe_play(
        &self,
        media: &Arc<InputItem>,
        play_now: bool,
    ) -> VlcResult<Option<usize>> {
        let mut guard = self.lock_state()?;
        guard.items.push(Arc::clone(media));
        if !play_now {
            return Ok(None);
        }
        if let Some(index) = guard.items.iter().position(|entry| entry.id() == media.id()) {
            guard.current_index = Some(index);
            guard.playing = true;
            return Ok(Some(index));
        }
        Ok(None)
    }

    /// Number of queued items in the playlist.
    pub fn len(&self) -> VlcResult<usize> {
        Ok(self.lock_state()?.items.len())
    }

    /// Whether the playlist is empty.
    pub fn is_empty(&self) -> VlcResult<bool> {
        Ok(self.lock_state()?.items.is_empty())
    }

    /// Currently active playlist index, if any.
    pub fn current_index(&self) -> VlcResult<Option<usize>> {
        Ok(self.lock_state()?.current_index)
    }

    /// Whether playback is currently active.
    pub fn is_playing(&self) -> VlcResult<bool> {
        Ok(self.lock_state()?.playing)
    }

    /// Snapshot of all items currently in the playlist.
    pub fn items(&self) -> VlcResult<Vec<Arc<InputItem>>> {
        Ok(self.lock_state()?.items.clone())
    }
}

/// Percent-encode a URI path while preserving `'/'` segment separators and unreserved characters.
fn encode_uri_path(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for &b in raw.as_bytes() {
        let normalized = if b == b'\\' { b'/' } else { b };
        if is_uri_path_unreserved(normalized) || normalized == b'/' {
            out.push(normalized as char);
        } else {
            let _ = write!(out, "%{normalized:02X}");
        }
    }
    out
}

const fn is_uri_path_unreserved(b: u8) -> bool {
    matches!(
        b,
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~'
    )
}

fn is_windows_drive_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 2
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && (b.len() == 2 || b[2] == b'\\' || b[2] == b'/')
}

/// Convert a local filesystem path into a `file://` (or custom-scheme) URI,
/// mirroring `vlc_path2uri(path, scheme)`.
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("path cannot be empty".into()));
    }
    let scheme = match scheme {
        Some("") => return Err(VlcError::InvalidArg("URI scheme cannot be empty".into())),
        Some(s) => s,
        None => "file",
    };

    // Strip Windows extended-length prefixes (`\\?\` and `\\?\UNC\`).
    if let Some(unc_rest) = path.strip_prefix(r"\\?\UNC\") {
        return format_unc_uri(scheme, unc_rest);
    }
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);

    // UNC path (`\\server\share\...` or `//server/share/...`).
    if let Some(unc_rest) = path.strip_prefix(r"\\").or_else(|| path.strip_prefix("//")) {
        return format_unc_uri(scheme, unc_rest);
    }

    // Windows drive-letter path (`C:\dir\file.mp4` or `C:/dir/file.mp4`).
    if is_windows_drive_path(path) {
        return Ok(format_windows_drive_uri(scheme, path));
    }

    // POSIX absolute path (`/dir/file.mp4`).
    if path.starts_with('/') {
        return Ok(format!("{scheme}://{}", encode_uri_path(path)));
    }

    // Relative path: resolve against current working directory when available.
    let joined = match std::env::current_dir() {
        Ok(cwd) => cwd.join(Path::new(path)),
        Err(_) => Path::new("/").join(Path::new(path)),
    };
    let joined_str = joined.to_string_lossy();
    if is_windows_drive_path(&joined_str) {
        Ok(format_windows_drive_uri(scheme, &joined_str))
    } else if joined_str.starts_with('/') {
        Ok(format!("{scheme}://{}", encode_uri_path(&joined_str)))
    } else {
        Ok(format!("{scheme}:///{}", encode_uri_path(&joined_str)))
    }
}

fn format_windows_drive_uri(scheme: &str, path: &str) -> String {
    let drive = path.as_bytes()[0] as char;
    let tail = &path[2..];
    let encoded_tail = if tail.is_empty() {
        "/".to_owned()
    } else {
        let enc = encode_uri_path(tail);
        if enc.starts_with('/') {
            enc
        } else {
            format!("/{enc}")
        }
    };
    format!("{scheme}:///{drive}:{encoded_tail}")
}

fn format_unc_uri(scheme: &str, unc_rest: &str) -> VlcResult<String> {
    let normalized = unc_rest.replace('\\', "/");
    let mut parts = normalized.splitn(2, '/');
    let host = parts.next().unwrap_or("");
    if host.is_empty() {
        return Err(VlcError::InvalidArg("UNC path missing host".into()));
    }
    let tail = parts.next().unwrap_or("");
    let encoded_tail = if tail.is_empty() {
        String::new()
    } else {
        format!("/{}", encode_uri_path(tail))
    };
    Ok(format!("{scheme}://{host}{encoded_tail}"))
}

/// Skins2 `"add item"` command (`CmdAddItem`).
///
/// Mirrors `modules/gui/skins2/commands/cmd_add_item.cpp`:
/// - Converts local paths without `"://"` into `file://` URIs via [`vlc_path2uri`].
/// - Instantiates an [`InputItem`] and appends it to the playlist under lock.
/// - If `play_now` is `true`, locates the appended item's index and starts playback.
#[derive(Debug, Clone)]
pub struct CmdAddItem {
    playlist: Arc<SkinsPlaylist>,
    name: String,
    play_now: bool,
}

impl CmdAddItem {
    /// Construct a new `CmdAddItem` (`CmdAddItem(pIntf, rName, playNow)`).
    pub fn new(playlist: Arc<SkinsPlaylist>, name: impl Into<String>, play_now: bool) -> Self {
        Self {
            playlist,
            name: name.into(),
            play_now,
        }
    }

    /// Current item name or normalized URI (`m_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether executing the command immediately starts playback (`m_playNow`).
    pub fn play_now(&self) -> bool {
        self.play_now
    }

    /// Execute the command (`CmdAddItem::execute`).
    pub fn execute(&mut self) -> VlcResult<()> {
        if !self.name.contains("://") {
            let uri = vlc_path2uri(&self.name, None)?;
            self.name = uri;
        }
        let media = InputItem::new(&self.name, None)?;
        self.playlist.append_and_maybe_play(&media, self.play_now)?;
        Ok(())
    }

    /// Return the command type string (`"add item"`).
    pub fn get_type(&self) -> &'static str {
        CMD_ADD_ITEM_TYPE
    }
}

impl SkinCommand for CmdAddItem {
    fn execute(&mut self) -> VlcResult<()> {
        CmdAddItem::execute(self)
    }

    fn get_type(&self) -> &'static str {
        CmdAddItem::get_type(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_type_and_uri_passthrough() {
        let pl = SkinsPlaylist::new();
        let mut cmd = CmdAddItem::new(Arc::clone(&pl), "https://example.org/stream.m3u8", false);
        assert_eq!(cmd.get_type(), "add item");
        assert!(!cmd.play_now());

        cmd.execute().expect("URI execute should succeed");
        assert_eq!(cmd.name(), "https://example.org/stream.m3u8");
        assert_eq!(pl.len().unwrap(), 1);
        assert_eq!(pl.current_index().unwrap(), None);
        assert!(!pl.is_playing().unwrap());
    }

    #[test]
    fn local_path_converted_to_uri_and_played_now() {
        let pl = SkinsPlaylist::new();
        let mut cmd = CmdAddItem::new(Arc::clone(&pl), "/media/My Videos/clip #1.mkv", true);
        cmd.execute().expect("POSIX path execute should succeed");

        assert_eq!(cmd.name(), "file:///media/My%20Videos/clip%20%231.mkv");
        assert_eq!(pl.len().unwrap(), 1);
        assert_eq!(pl.current_index().unwrap(), Some(0));
        assert!(pl.is_playing().unwrap());
        assert_eq!(
            pl.items().unwrap()[0].uri(),
            "file:///media/My%20Videos/clip%20%231.mkv"
        );
    }

    #[test]
    fn play_now_selects_newly_appended_duplicate_uri() {
        let pl = SkinsPlaylist::new();
        let mut first = CmdAddItem::new(Arc::clone(&pl), "file:///tmp/track.mp3", false);
        first.execute().unwrap();

        let mut second = CmdAddItem::new(Arc::clone(&pl), "file:///tmp/track.mp3", true);
        second.execute().unwrap();

        assert_eq!(pl.len().unwrap(), 2);
        assert_eq!(pl.current_index().unwrap(), Some(1));
        assert!(pl.is_playing().unwrap());
    }

    #[test]
    fn path2uri_handles_windows_drive_unc_and_empty_error() {
        assert_eq!(
            vlc_path2uri(r"C:\Media\Movie Title.mp4", None).unwrap(),
            "file:///C:/Media/Movie%20Title.mp4"
        );
        assert_eq!(
            vlc_path2uri(r"\\nas\videos\demo.ts", None).unwrap(),
            "file://nas/videos/demo.ts"
        );
        assert!(vlc_path2uri("", None).is_err());

        let pl = SkinsPlaylist::new();
        let mut empty_cmd = CmdAddItem::new(Arc::clone(&pl), "", true);
        assert!(empty_cmd.execute().is_err());
        assert!(pl.is_empty().unwrap());
    }
}
