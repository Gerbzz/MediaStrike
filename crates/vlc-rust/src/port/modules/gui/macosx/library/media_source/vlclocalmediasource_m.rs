//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/media-source/VLCLocalMediaSource.m`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/library/media-source/VLCLocalMediaSource.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements `VLCLocalMediaSource`, a `VLCMediaSource` specialization for local
//! `file://` directory hierarchies on macOS. Provides direct non-hidden shallow
//! child counting (directories and playable media items via `input_item_Playable`)
//! and vnode-style node observation (`VLCLocalMediaSourceNodeObservation`) that
//! signals invalidation on delete/rename events or regenerates directory children
//! and emits `ChildrenUpdated` when the directory contents change.

use std::fs;
use std::ops::{BitAnd, BitOr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, Weak};

use crate::prelude::*;

/// Master playable container/video extensions (`MASTER_EXTENSIONS` in `vlc_input_item.h`).
/// Kept in alphabetical order matching upstream `src/input/item.c`.
pub const MASTER_EXTENSIONS: &[&str] = &[
    "asf", "avi", "divx", "f4v", "flv", "m1v", "m2v", "m4v", "mkv", "mov", "mp2", "mp2v", "mp4",
    "mp4v", "mpe", "mpeg", "mpeg1", "mpeg2", "mpeg4", "mpg", "mpv2", "mxf", "ogv", "ogx", "ps",
    "vro", "webm", "wmv", "wtv",
];

/// Slave subtitle extensions (`SLAVE_SPU_EXTENSIONS` in `vlc_input_item.h`).
pub const SLAVE_SPU_EXTENSIONS: &[&str] = &[
    "aqt", "ass", "cdg", "dks", "idx", "jss", "mpl2", "mpsub", "pjs", "psb", "rt", "sami", "sbv",
    "scc", "smi", "srt", "ssa", "stl", "sub", "tt", "ttml", "usf", "vtt", "webvtt",
];

/// Slave audio extensions (`SLAVE_AUDIO_EXTENSIONS` in `vlc_input_item.h`).
pub const SLAVE_AUDIO_EXTENSIONS: &[&str] = &[
    "aac", "ac3", "dts", "dtshd", "eac3", "flac", "m4a", "mp3", "pcm",
];

/// Vnode event bitmask (`dispatch_source_vnode_flags_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VnodeEventFlags(pub u32);

impl VnodeEventFlags {
    pub const NONE: Self = Self(0);
    pub const DELETE: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const EXTEND: Self = Self(1 << 2);
    pub const ATTRIB: Self = Self(1 << 3);
    pub const LINK: Self = Self(1 << 4);
    pub const RENAME: Self = Self(1 << 5);
    pub const REVOKE: Self = Self(1 << 6);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }
}

impl BitOr for VnodeEventFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitAnd for VnodeEventFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Change notification emitted for an observed media source node (`VLCMediaSourceNodeChange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceNodeChange {
    ChildrenUpdated,
    Invalidated,
}

/// Core input item type (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Network locality of an input item (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemNetType {
    #[default]
    Unknown,
    Net,
    Local,
}

/// Minimal representation of `VLCInputItem` used by `VLCLocalMediaSource`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LocalInputItem {
    pub mrl: String,
    pub name: String,
    pub input_type: InputItemType,
    pub net_type: InputItemNetType,
}

impl LocalInputItem {
    pub fn new(
        mrl: impl Into<String>,
        name: impl Into<String>,
        input_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Self {
        Self {
            mrl: mrl.into(),
            name: name.into(),
            input_type,
            net_type,
        }
    }
}

/// Minimal representation of `VLCInputNode` wrapping an optional `LocalInputItem` and its children.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LocalInputNode {
    pub input_item: Option<LocalInputItem>,
    pub children: Vec<LocalInputNode>,
    pub children_cache_valid: bool,
}

impl LocalInputNode {
    pub fn new(input_item: Option<LocalInputItem>) -> Self {
        Self {
            input_item,
            children: Vec::new(),
            children_cache_valid: false,
        }
    }

    pub fn from_mrl(mrl: impl Into<String>, name: impl Into<String>, input_type: InputItemType) -> Self {
        Self::new(Some(LocalInputItem::new(
            mrl,
            name,
            input_type,
            InputItemNetType::Local,
        )))
    }

    /// Mirrors `-[VLCInputNode clearChildrenCache]`.
    pub fn clear_children_cache(&mut self) {
        self.children_cache_valid = false;
    }

    /// Returns the node's MRL if an input item is attached.
    pub fn mrl(&self) -> Option<&str> {
        self.input_item.as_ref().map(|item| item.mrl.as_str())
    }
}

/// Protocol trait mirroring `@protocol VLCMediaSourceNodeObservation`.
pub trait MediaSourceNodeObservation: Send + Sync {
    fn cancel(&self);
    fn is_cancelled(&self) -> bool;
}

type NodeEventCallback = Arc<dyn Fn(VnodeEventFlags) + Send + Sync>;

/// Observation handle mirroring `VLCLocalMediaSourceNodeObservation`.
pub struct LocalMediaSourceNodeObservation {
    observed_path: PathBuf,
    cancelled: Arc<AtomicBool>,
    event_handler: Arc<Mutex<Option<NodeEventCallback>>>,
}

impl LocalMediaSourceNodeObservation {
    /// Creates an observation bound to `observed_path` and an event callback.
    /// Returns `None` if the target path does not exist or cannot be opened for observation.
    pub fn new(
        observed_path: PathBuf,
        event_handler: impl Fn(VnodeEventFlags) + Send + Sync + 'static,
    ) -> Option<Self> {
        if !observed_path.exists() {
            return None;
        }
        Some(Self {
            observed_path,
            cancelled: Arc::new(AtomicBool::new(false)),
            event_handler: Arc::new(Mutex::new(Some(Arc::new(event_handler)))),
        })
    }

    /// Returns the filesystem path being observed.
    pub fn observed_path(&self) -> &Path {
        &self.observed_path
    }

    /// Delivers a vnode event flag mask to the observation handler if not cancelled.
    pub fn dispatch_vnode_event(&self, event_flags: VnodeEventFlags) {
        if self.cancelled.load(Ordering::Acquire) {
            return;
        }
        let handler = {
            let guard = match self.event_handler.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if self.cancelled.load(Ordering::Acquire) {
                return;
            }
            guard.as_ref().map(Arc::clone)
        };
        if let Some(handler) = handler {
            handler(event_flags);
        }
    }
}

impl MediaSourceNodeObservation for LocalMediaSourceNodeObservation {
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        if let Ok(mut guard) = self.event_handler.lock() {
            *guard = None;
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

impl Drop for LocalMediaSourceNodeObservation {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Checks whether a filename or URL has a playable extension (`input_item_Playable`).
///
/// Mirrors `input_item_Playable` (`src/input/item.c`): returns `true` if the extension
/// matches `SLAVE_SPU_EXTENSIONS`, `SLAVE_AUDIO_EXTENSIONS`, or `MASTER_EXTENSIONS`
/// case-insensitively.
pub fn input_item_playable(filename: &str) -> bool {
    let trimmed = filename.split(['?', '#']).next().unwrap_or(filename);
    let last_segment = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    let Some(dot_idx) = last_segment.rfind('.') else {
        return false;
    };
    let ext = &last_segment[dot_idx + 1..];
    if ext.is_empty() {
        return false;
    }

    let ext_lower = ext.to_ascii_lowercase();
    MASTER_EXTENSIONS.binary_search(&ext_lower.as_str()).is_ok()
        || SLAVE_SPU_EXTENSIONS.binary_search(&ext_lower.as_str()).is_ok()
        || SLAVE_AUDIO_EXTENSIONS.binary_search(&ext_lower.as_str()).is_ok()
}

/// Decodes a `file://` MRL into a local filesystem `PathBuf`, returning `None` for non-file URLs.
pub fn file_url_to_path(mrl: &str) -> Option<PathBuf> {
    if mrl.len() < 7 || !mrl[..7].eq_ignore_ascii_case("file://") {
        return None;
    }
    let rest = &mrl[7..];
    let without_host = if let Some(after_localhost) = rest.strip_prefix("localhost") {
        if after_localhost.is_empty() || after_localhost.starts_with('/') {
            after_localhost
        } else {
            return None;
        }
    } else if rest.starts_with('/') {
        rest
    } else {
        return None;
    };

    let decoded = percent_decode(without_host);
    if decoded.is_empty() {
        return None;
    }

    let normalized = normalize_decoded_file_path(&decoded);
    Some(PathBuf::from(normalized))
}

/// Formats a local filesystem `Path` as a `file://` MRL string.
pub fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let encoded = percent_encode_path(&raw);
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

fn normalize_decoded_file_path(decoded: &str) -> String {
    let bytes = decoded.as_bytes();
    // Convert `/C:/...` into `C:/...` for Windows drive-letter URLs.
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        decoded[1..].to_string()
    } else {
        decoded.to_string()
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode_path(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX_UPPER[(byte >> 4) as usize] as char);
            out.push(HEX_UPPER[(byte & 0x0f) as usize] as char);
        }
    }
    out
}

const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn is_hidden_entry(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

#[derive(Default)]
struct LocalMediaSourceState {
    generation_count: usize,
}

/// Pure-Rust representation of `VLCLocalMediaSource` (`VLCLocalMediaSource.m`).
///
/// Specializes `VLCMediaSource` behavior for `file://` URLs:
/// - `child_count_for_input_node`: counts non-hidden directory entries that are
///   subdirectories or playable files (`input_item_playable`). Returns `Ok(None)`
///   when the node MRL is not a `file://` URL (delegating to base behavior).
/// - `observe_input_node`: creates a `LocalMediaSourceNodeObservation` that emits
///   `Invalidated` on `DELETE`/`RENAME` or regenerates directory children and emits
///   `ChildrenUpdated` on other vnode notifications.
#[derive(Clone, Default)]
pub struct LocalMediaSource {
    description: String,
    state: Arc<Mutex<LocalMediaSourceState>>,
}

impl LocalMediaSource {
    /// Creates a new `LocalMediaSource` with a display description.
    pub fn new(description: impl Into<String>) -> Self {
        Self {
            description: description.into(),
            state: Arc::new(Mutex::new(LocalMediaSourceState::default())),
        }
    }

    /// Returns the media source description.
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Returns how many times `generate_child_nodes_for_directory_node` has completed.
    pub fn generation_count(&self) -> usize {
        self.state
            .lock()
            .map(|guard| guard.generation_count)
            .unwrap_or(0)
    }

    /// Port of `-[VLCLocalMediaSource childCountForInputNode:error:]`.
    ///
    /// - If `input_node`'s MRL is not a `file://` URL, delegates to base
    ///   `VLCMediaSource` behavior which returns `Ok(None)` without an error.
    /// - Otherwise performs a shallow directory scan skipping hidden entries (`.`)
    ///   and counts subdirectories and playable files (`input_item_playable`).
    pub fn child_count_for_input_node(&self, input_node: &LocalInputNode) -> VlcResult<Option<usize>> {
        let Some(mrl) = input_node.mrl() else {
            return Ok(None);
        };
        let Some(dir_path) = file_url_to_path(mrl) else {
            return Ok(None);
        };

        let entries = fs::read_dir(&dir_path)
            .map_err(|err| VlcError::Io(format!("failed to read directory {}: {err}", dir_path.display())))?;

        let mut child_count = 0usize;
        for entry_res in entries {
            let entry = entry_res.map_err(|err| {
                VlcError::Io(format!("failed to enumerate directory {}: {err}", dir_path.display()))
            })?;
            let path = entry.path();
            if is_hidden_entry(&path) {
                continue;
            }

            let is_directory = fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false);
            let child_url = path_to_file_url(&path);
            if is_directory || input_item_playable(&child_url) {
                child_count += 1;
            }
        }

        Ok(Some(child_count))
    }

    /// Port of `-[VLCMediaSource generateChildNodesForDirectoryNode:withUrl:]`
    /// invoked by `observeInputNode:onChange:` when directory contents update.
    pub fn generate_child_nodes_for_directory_node(
        &self,
        directory_node: &mut LocalInputNode,
        directory_path: &Path,
    ) -> VlcResult<()> {
        Self::generate_child_nodes_with_state(&self.state, directory_node, directory_path)
    }

    fn generate_child_nodes_with_state(
        state: &Arc<Mutex<LocalMediaSourceState>>,
        directory_node: &mut LocalInputNode,
        directory_path: &Path,
    ) -> VlcResult<()> {
        directory_node.clear_children_cache();

        let mut state_guard = state
            .lock()
            .map_err(|_| VlcError::Generic("media source state lock poisoned".to_string()))?;

        directory_node.children.clear();

        let entries = fs::read_dir(directory_path).map_err(|err| {
            VlcError::Io(format!("failed to get directories for {}: {err}", directory_path.display()))
        })?;

        let mut collected: Vec<(bool, String, PathBuf)> = Vec::new();
        for entry_res in entries {
            let entry = entry_res.map_err(|err| {
                VlcError::Io(format!("failed to enumerate {}: {err}", directory_path.display()))
            })?;
            let path = entry.path();
            if is_hidden_entry(&path) {
                continue;
            }
            let is_dir = fs::metadata(&path).map(|m| m.is_dir()).unwrap_or(false);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            collected.push((is_dir, name, path));
        }

        // Directories first, then case-insensitive alphabetical filename order.
        collected.sort_by(|a, b| match (a.0, b.0) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.1.to_ascii_lowercase().cmp(&b.1.to_ascii_lowercase()),
        });

        for (is_dir, name, path) in collected {
            let url = path_to_file_url(&path);
            let input_type = if is_dir {
                InputItemType::Directory
            } else {
                InputItemType::File
            };
            if input_type != InputItemType::File || input_item_playable(&url) {
                directory_node.children.push(LocalInputNode::new(Some(LocalInputItem::new(
                    url,
                    name,
                    input_type,
                    InputItemNetType::Local,
                ))));
            }
        }

        directory_node.children_cache_valid = true;
        state_guard.generation_count += 1;
        Ok(())
    }

    /// Port of `-[VLCLocalMediaSource observeInputNode:onChange:]`.
    ///
    /// Returns `None` if `input_node` does not have a `file://` MRL or its target path
    /// cannot be opened. Otherwise returns a `LocalMediaSourceNodeObservation` whose
    /// `dispatch_vnode_event` mirrors the upstream `dispatch_source_vnode_flags_t` handler:
    /// - `DELETE` or `RENAME` emits `MediaSourceNodeChange::Invalidated` immediately.
    /// - Other events regenerate child nodes using a weak reference to `self` and
    ///   emit `MediaSourceNodeChange::ChildrenUpdated`.
    pub fn observe_input_node(
        &self,
        input_node: Arc<Mutex<LocalInputNode>>,
        change_handler: impl Fn(MediaSourceNodeChange) + Send + Sync + 'static,
    ) -> Option<LocalMediaSourceNodeObservation> {
        let mrl = {
            let guard = input_node.lock().ok()?;
            guard.mrl()?.to_string()
        };
        let node_path = file_url_to_path(&mrl)?;
        let weak_state: Weak<Mutex<LocalMediaSourceState>> = Arc::downgrade(&self.state);
        let observed_path = node_path.clone();

        LocalMediaSourceNodeObservation::new(observed_path, move |event_flags| {
            if event_flags.intersects(VnodeEventFlags::DELETE | VnodeEventFlags::RENAME) {
                change_handler(MediaSourceNodeChange::Invalidated);
                return;
            }

            let Some(strong_state) = weak_state.upgrade() else {
                return;
            };

            if let Ok(mut node_guard) = input_node.lock() {
                let _ = Self::generate_child_nodes_with_state(
                    &strong_state,
                    &mut node_guard,
                    &node_path,
                );
            }
            change_handler(MediaSourceNodeChange::ChildrenUpdated);
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempTestDir {
        path: PathBuf,
    }

    impl TempTestDir {
        fn new(label: &str) -> Self {
            let unique = format!(
                "vlc_local_media_source_test_{}_{}",
                std::process::id(),
                label
            );
            let path = std::env::temp_dir().join(unique);
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn non_file_url_returns_none_for_count_and_observation() {
        let source = LocalMediaSource::new("My Folders");
        let node = Arc::new(Mutex::new(LocalInputNode::from_mrl(
            "smb://fileserver.local/Media",
            "Media",
            InputItemType::Directory,
        )));

        let count = source
            .child_count_for_input_node(&node.lock().expect("lock node"))
            .expect("non-file MRL should not fail");
        assert_eq!(count, None);

        let obs = source.observe_input_node(Arc::clone(&node), |_| {});
        assert!(obs.is_none());
    }

    #[test]
    fn child_count_skips_hidden_and_unplayable_files() {
        let temp = TempTestDir::new("count_filter");
        fs::create_dir(temp.path.join("Subfolder")).expect("create subfolder");
        fs::create_dir(temp.path.join(".hidden_dir")).expect("create hidden dir");
        fs::write(temp.path.join("movie.MKV"), b"mkv").expect("create playable video");
        fs::write(temp.path.join("track.flac"), b"flac").expect("create playable audio");
        fs::write(temp.path.join("subs.srt"), b"srt").expect("create playable subtitle");
        fs::write(temp.path.join(".hidden_video.mp4"), b"mp4").expect("create hidden video");
        fs::write(temp.path.join("readme.txt"), b"txt").expect("create non-playable txt");
        fs::write(temp.path.join("no_extension"), b"bin").expect("create extensionless file");

        let source = LocalMediaSource::new("My Folders");
        let mrl = path_to_file_url(&temp.path);
        let node = LocalInputNode::from_mrl(mrl, "Root", InputItemType::Directory);

        let count = source
            .child_count_for_input_node(&node)
            .expect("counting local directory should succeed");
        // Subfolder + movie.MKV + track.flac + subs.srt = 4
        assert_eq!(count, Some(4));
    }

    #[test]
    fn observe_node_handles_write_invalidation_and_weak_self_drop() {
        let temp = TempTestDir::new("observe_events");
        fs::create_dir(temp.path.join("Albums")).expect("create subfolder");
        fs::write(temp.path.join("clip.mp4"), b"mp4").expect("create playable file");
        fs::write(temp.path.join("notes.md"), b"md").expect("create ignored file");

        let mrl = path_to_file_url(&temp.path);
        let node = Arc::new(Mutex::new(LocalInputNode::from_mrl(
            mrl,
            "Root",
            InputItemType::Directory,
        )));

        let changes = Arc::new(Mutex::new(Vec::new()));
        let changes_clone = Arc::clone(&changes);

        let source = LocalMediaSource::new("My Folders");
        let obs = source
            .observe_input_node(Arc::clone(&node), move |change| {
                changes_clone.lock().expect("lock changes").push(change);
            })
            .expect("file:// observation should be created");

        // Write event regenerates children (Albums directory first, then clip.mp4) and emits ChildrenUpdated.
        obs.dispatch_vnode_event(VnodeEventFlags::WRITE);
        assert_eq!(source.generation_count(), 1);
        {
            let guard = node.lock().expect("lock node");
            assert_eq!(guard.children.len(), 2);
            assert_eq!(
                guard.children[0].input_item.as_ref().map(|i| i.name.as_str()),
                Some("Albums")
            );
            assert_eq!(
                guard.children[1].input_item.as_ref().map(|i| i.name.as_str()),
                Some("clip.mp4")
            );
        }

        // Delete/rename emits Invalidated without regenerating children.
        obs.dispatch_vnode_event(VnodeEventFlags::DELETE);
        obs.dispatch_vnode_event(VnodeEventFlags::RENAME);
        assert_eq!(source.generation_count(), 1);
        assert_eq!(
            *changes.lock().expect("lock changes"),
            vec![
                MediaSourceNodeChange::ChildrenUpdated,
                MediaSourceNodeChange::Invalidated,
                MediaSourceNodeChange::Invalidated,
            ]
        );

        // Dropping the media source prevents subsequent write events from firing (weakSelf == nil).
        drop(source);
        obs.dispatch_vnode_event(VnodeEventFlags::WRITE);
        assert_eq!(changes.lock().expect("lock changes").len(), 3);

        // Cancelling suppresses even Invalidated events.
        obs.cancel();
        assert!(obs.is_cancelled());
        obs.dispatch_vnode_event(VnodeEventFlags::DELETE);
        assert_eq!(changes.lock().expect("lock changes").len(), 3);
    }

    #[test]
    fn file_url_roundtrip_handles_spaces_and_localhost() {
        let temp = TempTestDir::new("url space");
        let url = path_to_file_url(&temp.path);
        assert!(url.starts_with("file://"));
        assert!(url.contains("%20"));

        let decoded = file_url_to_path(&url).expect("decode file URL");
        assert_eq!(decoded, temp.path);

        assert!(file_url_to_path("file://localhost/tmp/media%20dir").is_some());
        assert!(file_url_to_path("https://example.com/video.mp4").is_none());
    }
}
