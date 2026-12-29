//! Pure-Rust port of `videolan/vlc` `src/playlist/item.h`.
//!
//! Upstream provenance:
//! - Source file: `src/playlist/item.h` (Copyright (C) 2018 VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Defines the internal `VlcPlaylistItem` (`struct vlc_playlist_item` /
//! `vlc_playlist_item_t`) structure and its constructor `vlc_playlist_item_new`
//! (`vlc_playlist_item_New`), along with self-contained pure-Rust representations
//! of the referenced `input_item_t`, `vlc_preparser_req`, and `vlc_atomic_rc_t`
//! types.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Pure-Rust equivalent of VLC's `vlc_atomic_rc_t`.
///
/// Tracks intrusive reference counts with acquire/release memory ordering on
/// decrement so releasing the final reference observes all prior writes.
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAtomicRc {
    /// Initializes an atomic reference counter with a count of `1`
    /// (`vlc_atomic_rc_init`).
    pub fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Returns the current reference count.
    pub fn count(&self) -> usize {
        self.refs.load(Ordering::Relaxed)
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    ///
    /// Returns `Err(VlcError::Generic)` if the counter is already zero or
    /// would overflow.
    pub fn inc(&self) -> VlcResult<usize> {
        let mut cur = self.refs.load(Ordering::Relaxed);
        loop {
            if cur == 0 {
                return Err(VlcError::Generic(
                    "cannot increment zeroed vlc_atomic_rc_t".to_string(),
                ));
            }
            let next = cur
                .checked_add(1)
                .ok_or_else(|| VlcError::Generic("vlc_atomic_rc_t overflow".to_string()))?;
            match self.refs.compare_exchange_weak(
                cur,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return Ok(next),
                Err(observed) => cur = observed,
            }
        }
    }

    /// Decrements the reference count (`vlc_atomic_rc_dec`).
    ///
    /// Returns `true` if this call released the final reference (count reached
    /// `0`), matching VLC's `vlc_atomic_rc_dec` contract.
    pub fn dec(&self) -> bool {
        let mut cur = self.refs.load(Ordering::Acquire);
        loop {
            if cur == 0 {
                return false;
            }
            match self.refs.compare_exchange_weak(
                cur,
                cur - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return cur == 1,
                Err(observed) => cur = observed,
            }
        }
    }
}

/// Lifecycle state of a preparser request (`vlc_preparser_req`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PreparserReqState {
    #[default]
    Pending,
    Running,
    Completed,
    Cancelled,
    Failed,
}

/// Self-contained pure-Rust representation of `vlc_preparser_req`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPreparserReq {
    pub id: u64,
    pub state: PreparserReqState,
    pub timeout: VlcTick,
}

impl Default for VlcPreparserReq {
    fn default() -> Self {
        Self {
            id: 0,
            state: PreparserReqState::Pending,
            timeout: VLC_TICK_INVALID,
        }
    }
}

impl VlcPreparserReq {
    /// Creates a new preparser request with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            state: PreparserReqState::Pending,
            timeout: VLC_TICK_INVALID,
        }
    }

    /// Creates a new preparser request with an explicit timeout tick.
    pub fn with_timeout(id: u64, timeout: VlcTick) -> Self {
        Self {
            id,
            state: PreparserReqState::Pending,
            timeout,
        }
    }

    /// Cancels this preparser request if it has not yet completed.
    pub fn cancel(&mut self) {
        if matches!(
            self.state,
            PreparserReqState::Pending | PreparserReqState::Running
        ) {
            self.state = PreparserReqState::Cancelled;
        }
    }
}

/// Self-contained pure-Rust representation of `input_item_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub primary_category: EsCategory,
    pub codec: VlcFourcc,
}

impl InputItem {
    /// Constructs a new `InputItem` with a URI and display name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> VlcResult<Self> {
        let uri = uri.into();
        if uri.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "input_item_t URI must not be empty".to_string(),
            ));
        }
        Ok(Self {
            uri,
            name: name.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            primary_category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
        })
    }

    /// Sets the item duration in `VlcTick` units.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the primary elementary stream category and codec fourcc.
    pub fn with_stream_hint(mut self, category: EsCategory, codec: VlcFourcc) -> Self {
        self.primary_category = category;
        self.codec = codec;
        self
    }
}

/// Type alias matching upstream `typedef struct vlc_playlist_item vlc_playlist_item_t;`.
pub type VlcPlaylistItemT = VlcPlaylistItem;

/// Type alias matching upstream `typedef struct input_item_t input_item_t;`.
pub type InputItemT = InputItem;

/// Playlist item (`struct vlc_playlist_item` / `vlc_playlist_item_t`).
///
/// Binds a media `InputItem` to a unique playlist item `id`, an optional
/// `VlcPreparserReq`, and an intrusive `VlcAtomicRc` reference counter.
#[derive(Debug)]
pub struct VlcPlaylistItem {
    pub media: Arc<InputItem>,
    pub id: u64,
    pub preparser_req: Option<Arc<VlcPreparserReq>>,
    pub rc: VlcAtomicRc,
}

impl VlcPlaylistItem {
    /// Constructs a new `VlcPlaylistItem` with reference count initialized to `1`,
    /// `preparser_req` set to `None`, and `media` held by `Arc`.
    pub fn new(media: Arc<InputItem>, id: u64) -> Self {
        Self {
            media,
            id,
            preparser_req: None,
            rc: VlcAtomicRc::new(),
        }
    }

    /// Returns a shared reference to the underlying `InputItem`
    /// (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> &Arc<InputItem> {
        &self.media
    }

    /// Returns the unique playlist item identifier (`vlc_playlist_item_GetId`).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Attaches or replaces the active preparser request.
    pub fn set_preparser_req(&mut self, req: Option<Arc<VlcPreparserReq>>) {
        self.preparser_req = req;
    }

    /// Clears any attached preparser request and returns it.
    pub fn take_preparser_req(&mut self) -> Option<Arc<VlcPreparserReq>> {
        self.preparser_req.take()
    }

    /// Increments the intrusive reference counter (`vlc_playlist_item_Hold`).
    pub fn hold(&self) -> VlcResult<usize> {
        self.rc.inc()
    }

    /// Decrements the intrusive reference counter (`vlc_playlist_item_Release`),
    /// returning `true` when the final reference is released.
    pub fn release(&self) -> bool {
        self.rc.dec()
    }
}

/// Private-by-convention constructor matching `vlc_playlist_item_New(input_item_t *media, uint64_t id)`.
///
/// Called when inserting new media into the playlist.
pub fn vlc_playlist_item_new(media: Arc<InputItem>, id: u64) -> VlcPlaylistItem {
    VlcPlaylistItem::new(media, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_initializes_fields_and_rc() {
        let media = Arc::new(
            InputItem::new("file:///media/clip.mkv", "clip.mkv")
                .expect("valid URI")
                .with_duration(vlc_tick_from_sec(120))
                .with_stream_hint(EsCategory::Video, VlcFourcc::from_bytes(*b"h264")),
        );
        let item = vlc_playlist_item_new(Arc::clone(&media), 42);

        assert_eq!(item.id(), 42);
        assert_eq!(item.media().uri, "file:///media/clip.mkv");
        assert_eq!(item.media().name, "clip.mkv");
        assert_eq!(item.media().duration, vlc_tick_from_sec(120));
        assert!(item.preparser_req.is_none());
        assert_eq!(item.rc.count(), 1);
        assert_eq!(Arc::strong_count(&media), 2);
    }

    #[test]
    fn atomic_rc_hold_and_release_lifecycle() {
        let media = Arc::new(InputItem::new("https://example.org/stream.ogg", "stream").unwrap());
        let item = vlc_playlist_item_new(media, 7);

        assert_eq!(item.hold().unwrap(), 2);
        assert_eq!(item.hold().unwrap(), 3);
        assert!(!item.release());
        assert_eq!(item.rc.count(), 2);
        assert!(!item.release());
        assert_eq!(item.rc.count(), 1);
        assert!(item.release());
        assert_eq!(item.rc.count(), 0);
        assert!(!item.release());
        assert!(item.hold().is_err());
    }

    #[test]
    fn preparser_req_attach_and_take() {
        let media = Arc::new(InputItem::new("file:///audio/track.flac", "track").unwrap());
        let mut item = vlc_playlist_item_new(media, 99);

        let mut req = VlcPreparserReq::with_timeout(1001, vlc_tick_from_ms(5000));
        assert_eq!(req.state, PreparserReqState::Pending);
        req.cancel();
        assert_eq!(req.state, PreparserReqState::Cancelled);

        item.set_preparser_req(Some(Arc::new(req)));
        assert_eq!(item.preparser_req.as_ref().map(|r| r.id), Some(1001));

        let taken = item.take_preparser_req();
        assert!(taken.is_some());
        assert!(item.preparser_req.is_none());
    }

    #[test]
    fn input_item_rejects_empty_uri() {
        let err = InputItem::new("   ", "empty").unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
