//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/media-source/VLCLocalMediaSourceNodeObservation.h`.
//!
//! Upstream source: `modules/gui/macosx/library/media-source/VLCLocalMediaSourceNodeObservation.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Change classification emitted by a media-source node observation
/// (`VLCMediaSourceNodeChange` from `VLCMediaSourceNodeObservation.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMediaSourceNodeChange {
    /// Child entries under the observed media-source node were updated.
    ChildrenUpdated,
    /// The observed media-source node was deleted, renamed, or otherwise invalidated.
    Invalidated,
}

/// Protocol contract for cancelling a media-source node observation
/// (`@protocol VLCMediaSourceNodeObservation`).
pub trait VlcMediaSourceNodeObservation {
    /// Cancels active observation and releases associated resources.
    fn cancel(&mut self);
}

/// Bitmask mirroring Darwin Grand Central Dispatch `dispatch_source_vnode_flags_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DispatchSourceVnodeFlags(u32);

impl DispatchSourceVnodeFlags {
    pub const NONE: Self = Self(0);
    pub const DELETE: Self = Self(1 << 0);
    pub const WRITE: Self = Self(1 << 1);
    pub const EXTEND: Self = Self(1 << 2);
    pub const ATTRIB: Self = Self(1 << 3);
    pub const LINK: Self = Self(1 << 4);
    pub const RENAME: Self = Self(1 << 5);
    pub const REVOKE: Self = Self(1 << 6);
    pub const FUNLOCK: Self = Self(1 << 8);

    /// Default vnode event mask monitored by `VLCLocalMediaSourceNodeObservation`:
    /// `DISPATCH_VNODE_WRITE | DISPATCH_VNODE_DELETE | DISPATCH_VNODE_RENAME`.
    pub const DEFAULT_WATCH_MASK: Self = Self(Self::WRITE.0 | Self::DELETE.0 | Self::RENAME.0);

    const ALL_KNOWN_BITS: u32 = Self::DELETE.0
        | Self::WRITE.0
        | Self::EXTEND.0
        | Self::ATTRIB.0
        | Self::LINK.0
        | Self::RENAME.0
        | Self::REVOKE.0
        | Self::FUNLOCK.0;

    /// Returns an empty set of vnode flags.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Constructs flags while masking off unknown bits.
    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL_KNOWN_BITS)
    }

    /// Returns the raw bitmask value.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if no flags are set.
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns `true` if any bit in `other` is set in `self`.
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    /// Returns the bitwise union of `self` and `other`.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns the bitwise intersection of `self` and `other`.
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// Maps Darwin vnode flags to a high-level `VlcMediaSourceNodeChange`.
    pub const fn to_node_change(self) -> Option<VlcMediaSourceNodeChange> {
        if self.intersects(Self(Self::DELETE.0 | Self::RENAME.0 | Self::REVOKE.0)) {
            Some(VlcMediaSourceNodeChange::Invalidated)
        } else if self.intersects(Self(Self::WRITE.0 | Self::EXTEND.0 | Self::ATTRIB.0 | Self::LINK.0))
        {
            Some(VlcMediaSourceNodeChange::ChildrenUpdated)
        } else {
            None
        }
    }
}

/// Callback invoked when watched vnode events occur on the observed local node.
pub type VnodeEventHandler = Box<dyn FnMut(DispatchSourceVnodeFlags) + Send>;

/// Pure-Rust port of `@interface VLCLocalMediaSourceNodeObservation : NSObject <VLCMediaSourceNodeObservation>`
/// declared in `modules/gui/macosx/library/media-source/VLCLocalMediaSourceNodeObservation.h`.
///
/// Observes a local filesystem node (given as a local path or `file://` URL) for
/// `WRITE | DELETE | RENAME` vnode changes and forwards matching flags to the
/// caller's event handler until cancelled or dropped.
pub struct VLCLocalMediaSourceNodeObservation {
    url: String,
    path: PathBuf,
    watch_flags: DispatchSourceVnodeFlags,
    cancelled: bool,
    event_handler: VnodeEventHandler,
}

impl fmt::Debug for VLCLocalMediaSourceNodeObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCLocalMediaSourceNodeObservation")
            .field("url", &self.url)
            .field("path", &self.path)
            .field("watch_flags", &self.watch_flags)
            .field("cancelled", &self.cancelled)
            .finish()
    }
}

impl VLCLocalMediaSourceNodeObservation {
    /// Port of `- (nullable instancetype)initWithURL:(NSURL *)url eventHandler:(void (^)(dispatch_source_vnode_flags_t eventFlags))eventHandler;`.
    ///
    /// Accepts a local filesystem path or `file://` URL, verifies that the target
    /// node exists locally (matching `open(url.path.UTF8String, O_EVTONLY) != -1`),
    /// and arms the observation with [`DispatchSourceVnodeFlags::DEFAULT_WATCH_MASK`].
    pub fn init_with_url<F>(url: impl AsRef<str>, event_handler: F) -> VlcResult<Self>
    where
        F: FnMut(DispatchSourceVnodeFlags) + Send + 'static,
    {
        let raw_url = url.as_ref();
        let path = resolve_local_url_path(raw_url)?;
        if let Err(err) = fs::metadata(&path) {
            return match err.kind() {
                std::io::ErrorKind::NotFound => Err(VlcError::NotFound(format!(
                    "local media-source node does not exist: {}",
                    path.display()
                ))),
                _ => Err(VlcError::Io(format!(
                    "failed to open local media-source node {}: {err}",
                    path.display()
                ))),
            };
        }

        Ok(Self {
            url: raw_url.to_string(),
            path,
            watch_flags: DispatchSourceVnodeFlags::DEFAULT_WATCH_MASK,
            cancelled: false,
            event_handler: Box::new(event_handler),
        })
    }

    /// Returns the original URL string passed to [`Self::init_with_url`].
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the resolved local filesystem path being observed.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Returns the active vnode watch mask.
    pub fn watch_flags(&self) -> DispatchSourceVnodeFlags {
        self.watch_flags
    }

    /// Returns `true` if [`Self::cancel`] has been called or the observation was dropped.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// Cancels the observation so subsequent vnode events are ignored.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Delivers a vnode event to the registered handler if active and matching `watch_flags`.
    ///
    /// Mirrors the dispatch-source callback guard in `VLCLocalMediaSourceNodeObservation.m`
    /// (`dispatch_source_testcancel` check before invoking `eventHandler`).
    pub fn notify_vnode_event(&mut self, event_flags: DispatchSourceVnodeFlags) -> bool {
        if self.cancelled {
            return false;
        }
        let matched = self.watch_flags.intersection(event_flags);
        if matched.is_empty() {
            return false;
        }
        (self.event_handler)(matched);
        true
    }
}

impl VlcMediaSourceNodeObservation for VLCLocalMediaSourceNodeObservation {
    fn cancel(&mut self) {
        VLCLocalMediaSourceNodeObservation::cancel(self);
    }
}

impl Drop for VLCLocalMediaSourceNodeObservation {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn resolve_local_url_path(raw_url: &str) -> VlcResult<PathBuf> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(
            "media-source observation URL cannot be empty".to_string(),
        ));
    }

    if let Some(after_scheme) = trimmed.strip_prefix("file://") {
        let without_host = after_scheme
            .strip_prefix("localhost/")
            .map(|rest| format!("/{rest}"))
            .unwrap_or_else(|| after_scheme.to_string());
        let decoded = percent_decode(&without_host)?;
        let normalized = normalize_file_url_path(&decoded);
        if normalized.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "file URL has empty path: {raw_url}"
            )));
        }
        return Ok(PathBuf::from(normalized));
    }

    if let Some(scheme_end) = trimmed.find("://") {
        let scheme = &trimmed[..scheme_end];
        if !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return Err(VlcError::Unsupported(format!(
                "local media-source observation only supports local file URLs, got '{scheme}://'"
            )));
        }
    }

    Ok(PathBuf::from(trimmed))
}

fn normalize_file_url_path(path: &str) -> &str {
    if let Some(rest) = path.strip_prefix('/') {
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return rest;
        }
    }
    path
}

fn percent_decode(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0usize;

    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated percent-encoding in URL: {input}"
                )));
            }
            let hi = hex_nibble(bytes[idx + 1]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid percent-encoding in URL: {input}"))
            })?;
            let lo = hex_nibble(bytes[idx + 2]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid percent-encoding in URL: {input}"))
            })?;
            out.push((hi << 4) | lo);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }

    String::from_utf8(out).map_err(|_| {
        VlcError::InvalidArg(format!("non-UTF-8 percent-encoded URL path: {input}"))
    })
}

const fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn path_to_file_url(path: &Path) -> String {
        let s = path.to_string_lossy().replace('\\', "/");
        let encoded = s.replace(' ', "%20");
        if encoded.starts_with('/') {
            format!("file://{encoded}")
        } else {
            format!("file:///{encoded}")
        }
    }

    #[test]
    fn vnode_flags_masking_and_node_change_mapping() {
        let mask = DispatchSourceVnodeFlags::DEFAULT_WATCH_MASK;
        assert!(mask.contains(DispatchSourceVnodeFlags::WRITE));
        assert!(mask.contains(DispatchSourceVnodeFlags::DELETE));
        assert!(mask.contains(DispatchSourceVnodeFlags::RENAME));
        assert!(!mask.contains(DispatchSourceVnodeFlags::ATTRIB));

        assert_eq!(
            DispatchSourceVnodeFlags::WRITE.to_node_change(),
            Some(VlcMediaSourceNodeChange::ChildrenUpdated)
        );
        assert_eq!(
            DispatchSourceVnodeFlags::DELETE.to_node_change(),
            Some(VlcMediaSourceNodeChange::Invalidated)
        );
        assert_eq!(
            DispatchSourceVnodeFlags::RENAME
                .union(DispatchSourceVnodeFlags::WRITE)
                .to_node_change(),
            Some(VlcMediaSourceNodeChange::Invalidated)
        );
        assert_eq!(DispatchSourceVnodeFlags::NONE.to_node_change(), None);
    }

    #[test]
    fn init_with_url_validates_scheme_and_existence() {
        let err_empty = VLCLocalMediaSourceNodeObservation::init_with_url("", |_| {})
            .expect_err("empty URL must fail");
        assert!(matches!(err_empty, VlcError::InvalidArg(_)));

        let err_remote =
            VLCLocalMediaSourceNodeObservation::init_with_url("https://example.com/media", |_| {})
                .expect_err("remote URL must fail");
        assert!(matches!(err_remote, VlcError::Unsupported(_)));

        let missing = std::env::temp_dir().join("mediastrike_nonexistent_vnode_target_123456");
        let err_missing =
            VLCLocalMediaSourceNodeObservation::init_with_url(path_to_file_url(&missing), |_| {})
                .expect_err("missing node must fail");
        assert!(matches!(err_missing, VlcError::NotFound(_)));

        let temp_dir = std::env::temp_dir();
        let file_url = path_to_file_url(&temp_dir);
        let obs = VLCLocalMediaSourceNodeObservation::init_with_url(&file_url, |_| {})
            .expect("existing temp directory should succeed");
        assert_eq!(obs.url(), file_url);
        assert_eq!(obs.path(), temp_dir.as_path());
        assert!(!obs.is_cancelled());
    }

    #[test]
    fn observation_dispatches_watched_events_until_cancelled() {
        let received = Arc::new(Mutex::new(Vec::new()));
        let received_cb = Arc::clone(&received);

        let mut obs =
            VLCLocalMediaSourceNodeObservation::init_with_url(path_to_file_url(&std::env::temp_dir()), move |flags| {
                if let Ok(mut guard) = received_cb.lock() {
                    guard.push(flags);
                }
            })
            .expect("temp dir observation should initialize");

        assert!(obs.notify_vnode_event(DispatchSourceVnodeFlags::WRITE));
        assert!(!obs.notify_vnode_event(DispatchSourceVnodeFlags::ATTRIB));
        assert!(obs.notify_vnode_event(
            DispatchSourceVnodeFlags::RENAME.union(DispatchSourceVnodeFlags::ATTRIB)
        ));

        obs.cancel();
        assert!(obs.is_cancelled());
        assert!(!obs.notify_vnode_event(DispatchSourceVnodeFlags::DELETE));

        let events = received.lock().expect("mutex not poisoned").clone();
        assert_eq!(
            events,
            vec![
                DispatchSourceVnodeFlags::WRITE,
                DispatchSourceVnodeFlags::RENAME,
            ]
        );
    }

    #[test]
    fn trait_cancel_stops_observation_polymorphically() {
        fn cancel_via_trait(target: &mut dyn VlcMediaSourceNodeObservation) {
            target.cancel();
        }

        let mut obs = VLCLocalMediaSourceNodeObservation::init_with_url(
            std::env::temp_dir().to_string_lossy(),
            |_| {},
        )
        .expect("temp dir path should initialize");

        assert!(!obs.is_cancelled());
        cancel_via_trait(&mut obs);
        assert!(obs.is_cancelled());
        assert!(!obs.notify_vnode_event(DispatchSourceVnodeFlags::WRITE));
    }
}
