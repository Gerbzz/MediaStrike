//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/media-source/VLCLocalMediaSourceNodeObservation.m`
//! (and its paired declaration `VLCLocalMediaSourceNodeObservation.h` /
//! `VLCMediaSourceNodeObservation.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/media-source/VLCLocalMediaSourceNodeObservation.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use crate::prelude::*;

/// High-level change notification kind from `VLCMediaSourceNodeChange`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceNodeChange {
    /// `VLCMediaSourceNodeChangeChildrenUpdated`
    ChildrenUpdated,
    /// `VLCMediaSourceNodeChangeInvalidated`
    Invalidated,
}

/// Bitmask mirroring macOS `dispatch_source_vnode_flags_t` (`DISPATCH_VNODE_*`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq, Hash)]
pub struct VnodeEventFlags(pub u32);

impl VnodeEventFlags {
    pub const NONE: Self = Self(0);
    /// `DISPATCH_VNODE_DELETE` (0x1)
    pub const DELETE: Self = Self(1 << 0);
    /// `DISPATCH_VNODE_WRITE` (0x2)
    pub const WRITE: Self = Self(1 << 1);
    /// `DISPATCH_VNODE_EXTEND` (0x4)
    pub const EXTEND: Self = Self(1 << 2);
    /// `DISPATCH_VNODE_ATTRIB` (0x8)
    pub const ATTRIB: Self = Self(1 << 3);
    /// `DISPATCH_VNODE_LINK` (0x10)
    pub const LINK: Self = Self(1 << 4);
    /// `DISPATCH_VNODE_RENAME` (0x20)
    pub const RENAME: Self = Self(1 << 5);
    /// `DISPATCH_VNODE_REVOKE` (0x40)
    pub const REVOKE: Self = Self(1 << 6);

    /// All defined vnode event flags.
    pub const ALL: Self = Self(
        Self::DELETE.0
            | Self::WRITE.0
            | Self::EXTEND.0
            | Self::ATTRIB.0
            | Self::LINK.0
            | Self::RENAME.0
            | Self::REVOKE.0,
    );

    /// Default event mask used by `VLCLocalMediaSourceNodeObservation`:
    /// `DISPATCH_VNODE_WRITE | DISPATCH_VNODE_DELETE | DISPATCH_VNODE_RENAME`.
    pub const DEFAULT_OBSERVED: Self =
        Self(Self::WRITE.0 | Self::DELETE.0 | Self::RENAME.0);

    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    #[must_use]
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Maps low-level vnode flags to high-level `VLCMediaSourceNodeChange`.
    #[must_use]
    pub const fn to_node_change(self) -> Option<MediaSourceNodeChange> {
        if self.intersects(Self(Self::DELETE.0 | Self::RENAME.0 | Self::REVOKE.0)) {
            Some(MediaSourceNodeChange::Invalidated)
        } else if self.intersects(Self(Self::WRITE.0 | Self::EXTEND.0 | Self::ATTRIB.0 | Self::LINK.0)) {
            Some(MediaSourceNodeChange::ChildrenUpdated)
        } else {
            None
        }
    }
}

impl BitOr for VnodeEventFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for VnodeEventFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for VnodeEventFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for VnodeEventFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl Not for VnodeEventFlags {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self(!self.0 & Self::ALL.0)
    }
}

/// Protocol trait mirroring `@protocol VLCMediaSourceNodeObservation`.
pub trait MediaSourceNodeObservation {
    fn cancel(&mut self);
}

#[derive(Debug, Clone, Eq, PartialEq)]
struct NodeSnapshot {
    is_dir: bool,
    len: u64,
    modified: Option<SystemTime>,
    children: Vec<OsString>,
}

impl NodeSnapshot {
    fn capture(path: &Path) -> VlcResult<Self> {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                return Err(VlcError::NotFound(format!(
                    "media source node not found: {}",
                    path.display()
                )));
            }
            Err(err) => {
                return Err(VlcError::Io(format!(
                    "failed to stat media source node {}: {err}",
                    path.display()
                )));
            }
        };

        let is_dir = meta.is_dir();
        let len = meta.len();
        let modified = meta.modified().ok();
        let mut children = Vec::new();
        if is_dir {
            let entries = fs::read_dir(path).map_err(|err| {
                VlcError::Io(format!(
                    "failed to read directory {}: {err}",
                    path.display()
                ))
            })?;
            for entry in entries {
                let entry = entry.map_err(|err| {
                    VlcError::Io(format!(
                        "failed to iterate directory {}: {err}",
                        path.display()
                    ))
                })?;
                children.push(entry.file_name());
            }
            children.sort();
        }

        Ok(Self {
            is_dir,
            len,
            modified,
            children,
        })
    }

    fn diff_flags(&self, current: Option<&Self>) -> VnodeEventFlags {
        let Some(curr) = current else {
            return VnodeEventFlags::DELETE;
        };

        let mut flags = VnodeEventFlags::NONE;
        if self.is_dir != curr.is_dir {
            flags |= VnodeEventFlags::DELETE;
        }
        if self.is_dir {
            if self.children != curr.children || self.modified != curr.modified {
                flags |= VnodeEventFlags::WRITE;
            }
        } else {
            if self.len != curr.len || self.modified != curr.modified {
                flags |= VnodeEventFlags::WRITE;
            }
            if curr.len > self.len {
                flags |= VnodeEventFlags::EXTEND;
            }
        }
        flags
    }
}

fn hex_val(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn percent_decode(input: &str) -> VlcResult<String> {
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
    String::from_utf8(out)
        .map_err(|err| VlcError::InvalidArg(format!("invalid UTF-8 in URL path: {err}")))
}

fn path_from_url(url: &str) -> VlcResult<PathBuf> {
    if url.is_empty() {
        return Err(VlcError::InvalidArg("URL cannot be empty".into()));
    }

    if let Some(rest) = url.strip_prefix("file://") {
        let rest = rest.strip_prefix("localhost").unwrap_or(rest);
        let decoded = percent_decode(rest)?;
        let normalized = if cfg!(windows)
            && decoded.starts_with('/')
            && decoded.as_bytes().get(2) == Some(&b':')
        {
            &decoded[1..]
        } else {
            decoded.as_str()
        };
        if normalized.is_empty() {
            return Err(VlcError::InvalidArg("file URL has an empty path".into()));
        }
        return Ok(PathBuf::from(normalized));
    }

    if url.contains("://") {
        return Err(VlcError::Unsupported(format!(
            "non-local media source URL is unsupported: {url}"
        )));
    }

    Ok(PathBuf::from(url))
}

type VnodeEventHandler = Box<dyn FnMut(VnodeEventFlags) + Send + 'static>;

/// Pure-Rust representation of `VLCLocalMediaSourceNodeObservation`.
///
/// Tracks observation state (`resumed`, `cancelled`), observed vnode event mask
/// (`WRITE | DELETE | RENAME`), filesystem snapshot state, and invokes the
/// registered handler until `cancel()` or `Drop`.
pub struct VlcLocalMediaSourceNodeObservation {
    path: PathBuf,
    observed_flags: VnodeEventFlags,
    cancelled: Arc<AtomicBool>,
    resumed: bool,
    snapshot: Option<NodeSnapshot>,
    event_handler: Option<VnodeEventHandler>,
}

impl VlcLocalMediaSourceNodeObservation {
    /// Mirrors `-[VLCLocalMediaSourceNodeObservation initWithURL:eventHandler:]`.
    pub fn init_with_url<F>(url: &str, event_handler: F) -> VlcResult<Self>
    where
        F: FnMut(VnodeEventFlags) + Send + 'static,
    {
        let path = path_from_url(url)?;
        Self::init_with_path(path, event_handler)
    }

    /// Initializes an active local node observation for `path`.
    pub fn init_with_path<P, F>(path: P, event_handler: F) -> VlcResult<Self>
    where
        P: AsRef<Path>,
        F: FnMut(VnodeEventFlags) + Send + 'static,
    {
        let path_buf = path.as_ref().to_path_buf();
        let snapshot = NodeSnapshot::capture(&path_buf)?;

        Ok(Self {
            path: path_buf,
            observed_flags: VnodeEventFlags::DEFAULT_OBSERVED,
            cancelled: Arc::new(AtomicBool::new(false)),
            resumed: true,
            snapshot: Some(snapshot),
            event_handler: Some(Box::new(event_handler)),
        })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[must_use]
    pub const fn observed_flags(&self) -> VnodeEventFlags {
        self.observed_flags
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.resumed && !self.is_cancelled()
    }

    /// Returns a shared cancellation flag matching the weak/testcancel guard in
    /// the upstream dispatch source event handler block.
    #[must_use]
    pub fn cancel_token(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancelled)
    }

    /// Delivers `event_flags` to the registered handler if the observation is
    /// still active and at least one observed flag matches.
    pub fn dispatch_event(&mut self, event_flags: VnodeEventFlags) -> bool {
        if !self.is_active() {
            return false;
        }
        let delivered = event_flags & self.observed_flags;
        if delivered.is_empty() {
            return false;
        }
        if let Some(handler) = self.event_handler.as_mut() {
            handler(delivered);
            true
        } else {
            false
        }
    }

    /// Polls the observed filesystem node for changes since the previous
    /// snapshot, dispatching any matching `observed_flags` to the handler.
    pub fn poll_changes(&mut self) -> VlcResult<VnodeEventFlags> {
        if !self.is_active() {
            return Ok(VnodeEventFlags::NONE);
        }

        let current = match NodeSnapshot::capture(&self.path) {
            Ok(snap) => Some(snap),
            Err(VlcError::NotFound(_)) => None,
            Err(err) => return Err(err),
        };

        let raw_flags = match &self.snapshot {
            Some(prev) => prev.diff_flags(current.as_ref()),
            None => VnodeEventFlags::NONE,
        };
        self.snapshot = current;

        let delivered = raw_flags & self.observed_flags;
        if !delivered.is_empty() {
            self.dispatch_event(delivered);
        }
        Ok(delivered)
    }

    /// Mirrors `-[VLCLocalMediaSourceNodeObservation cancel]`.
    /// Safe to call multiple times; releases the handler and stops delivery.
    pub fn cancel(&mut self) {
        if !self.cancelled.swap(true, Ordering::SeqCst) {
            self.resumed = false;
            self.event_handler = None;
            self.snapshot = None;
        }
    }
}

impl MediaSourceNodeObservation for VlcLocalMediaSourceNodeObservation {
    fn cancel(&mut self) {
        Self::cancel(self);
    }
}

impl Drop for VlcLocalMediaSourceNodeObservation {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir().join(format!(
                "vlc_node_obs_test_{prefix}_{}_{}",
                std::process::id(),
                id
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn test_vnode_flags_and_node_change_mapping() {
        assert_eq!(
            VnodeEventFlags::DEFAULT_OBSERVED,
            VnodeEventFlags::WRITE | VnodeEventFlags::DELETE | VnodeEventFlags::RENAME
        );
        assert_eq!(
            VnodeEventFlags::WRITE.to_node_change(),
            Some(MediaSourceNodeChange::ChildrenUpdated)
        );
        assert_eq!(
            VnodeEventFlags::DELETE.to_node_change(),
            Some(MediaSourceNodeChange::Invalidated)
        );
        assert_eq!(
            VnodeEventFlags::RENAME.to_node_change(),
            Some(MediaSourceNodeChange::Invalidated)
        );
        assert_eq!(VnodeEventFlags::NONE.to_node_change(), None);
    }

    #[test]
    fn test_init_rejects_missing_or_remote_urls() {
        let missing = std::env::temp_dir().join("vlc_definitely_missing_node_987654321");
        let _ = fs::remove_file(&missing);
        let err = VlcLocalMediaSourceNodeObservation::init_with_path(&missing, |_| {})
            .err()
            .expect("missing path should fail");
        assert!(matches!(err, VlcError::NotFound(_)));

        let remote = VlcLocalMediaSourceNodeObservation::init_with_url(
            "https://example.com/media",
            |_| {},
        )
        .err()
        .expect("remote URL should be unsupported");
        assert!(matches!(remote, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_dispatch_masks_flags_and_cancel_stops_delivery() {
        let dir = TempDirGuard::new("dispatch");
        let file_path = dir.path.join("sample.mkv");
        fs::write(&file_path, b"vlc").expect("write temp file");

        let received = Arc::new(Mutex::new(Vec::new()));
        let received_cb = Arc::clone(&received);

        let mut obs = VlcLocalMediaSourceNodeObservation::init_with_path(&file_path, move |flags| {
            received_cb.lock().expect("lock").push(flags);
        })
        .expect("init observation");

        assert!(obs.is_active());
        assert!(!obs.is_cancelled());

        // ATTRIB is outside DEFAULT_OBSERVED, so it is filtered out.
        assert!(!obs.dispatch_event(VnodeEventFlags::ATTRIB));
        // WRITE | EXTEND delivers only WRITE.
        assert!(obs.dispatch_event(VnodeEventFlags::WRITE | VnodeEventFlags::EXTEND));

        obs.cancel();
        // Cancel is idempotent and prevents further deliveries.
        obs.cancel();
        assert!(obs.is_cancelled());
        assert!(!obs.is_active());
        assert!(!obs.dispatch_event(VnodeEventFlags::DELETE));

        let events = received.lock().expect("lock");
        assert_eq!(*events, vec![VnodeEventFlags::WRITE]);
    }

    #[test]
    fn test_poll_changes_detects_directory_write_and_delete() {
        let dir = TempDirGuard::new("poll");
        let watched_dir = dir.path.join("watched");
        fs::create_dir_all(&watched_dir).expect("create watched dir");

        let received = Arc::new(Mutex::new(Vec::new()));
        let received_cb = Arc::clone(&received);

        let normalized_path = watched_dir.to_string_lossy().replace('\\', "/");
        let url = if normalized_path.starts_with('/') {
            format!("file://{normalized_path}")
        } else {
            format!("file:///{normalized_path}")
        };
        let mut obs = VlcLocalMediaSourceNodeObservation::init_with_url(&url, move |flags| {
            received_cb.lock().expect("lock").push(flags);
        })
        .expect("init observation from file URL");

        assert_eq!(obs.poll_changes().expect("no-op poll"), VnodeEventFlags::NONE);

        let child = watched_dir.join("track.mp3");
        fs::write(&child, b"audio").expect("create child file");
        assert_eq!(obs.poll_changes().expect("write poll"), VnodeEventFlags::WRITE);

        fs::remove_dir_all(&watched_dir).expect("remove watched dir");
        assert_eq!(obs.poll_changes().expect("delete poll"), VnodeEventFlags::DELETE);

        let events = received.lock().expect("lock");
        assert_eq!(*events, vec![VnodeEventFlags::WRITE, VnodeEventFlags::DELETE]);
    }

    #[test]
    fn test_drop_cancels_observation() {
        let dir = TempDirGuard::new("drop");
        let token = {
            let obs = VlcLocalMediaSourceNodeObservation::init_with_path(&dir.path, |_| {})
                .expect("init observation");
            let tok = obs.cancel_token();
            assert!(!tok.load(Ordering::SeqCst));
            tok
        };
        assert!(token.load(Ordering::SeqCst));
    }
}
