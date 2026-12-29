//! Pure-Rust port of `videolan/vlc` `src/playlist/item.c` (with declarations from `src/playlist/item.h` and `include/vlc_playlist.h`).
//!
//! Upstream provenance:
//! - Source: `src/playlist/item.c` (Copyright (C) 2018 VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) / `GPL-2.0-or-later`
//!
//! Implements reference-counted playlist items (`vlc_playlist_item_t`) binding an
//! `input_item_t` media handle, a stable numeric item ID, and an optional
//! asynchronous preparser request handle (`vlc_preparser_req`).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Atomic reference counter mirroring `vlc_atomic_rc_t` (`include/vlc_atomic.h`).
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl VlcAtomicRc {
    /// Initializes the reference counter to `1` (`vlc_atomic_rc_init`).
    pub const fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Resets the reference counter to `1`.
    pub fn init(&self) {
        self.refs.store(1, Ordering::Release);
    }

    /// Increments the reference counter (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        let prev = self.refs.fetch_add(1, Ordering::Relaxed);
        debug_assert!(prev > 0, "vlc_atomic_rc_inc called on dead refcount");
    }

    /// Decrements the reference counter and returns `true` when it reaches `0` (`vlc_atomic_rc_dec`).
    pub fn dec(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::AcqRel);
        debug_assert!(prev > 0, "vlc_atomic_rc_dec underflow");
        prev == 1
    }

    /// Returns the current reference count (`vlc_atomic_rc_get`, for diagnostics/assertions).
    pub fn get(&self) -> usize {
        self.refs.load(Ordering::Relaxed)
    }
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

/// C-style alias for `VlcAtomicRc`.
pub type vlc_atomic_rc_t = VlcAtomicRc;

/// Initializes an atomic reference counter to `1`.
pub fn vlc_atomic_rc_init(rc: &vlc_atomic_rc_t) {
    rc.init();
}

/// Increments an atomic reference counter.
pub fn vlc_atomic_rc_inc(rc: &vlc_atomic_rc_t) {
    rc.inc();
}

/// Decrements an atomic reference counter, returning `true` if it reached `0`.
pub fn vlc_atomic_rc_dec(rc: &vlc_atomic_rc_t) -> bool {
    rc.dec()
}

/// Returns the current reference count.
pub fn vlc_atomic_rc_get(rc: &vlc_atomic_rc_t) -> usize {
    rc.get()
}

#[derive(Debug)]
struct InputItemInner {
    uri: String,
    name: String,
    duration: VlcTick,
    meta: Mutex<VlcMeta>,
    rc: VlcAtomicRc,
}

/// Reference-counted media input item (`input_item_t`).
#[derive(Debug)]
pub struct InputItemHandle {
    inner: Arc<InputItemInner>,
}

impl InputItemHandle {
    /// Creates a new input item with an initial reference count of `1`.
    pub fn new(uri: impl Into<String>, name: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            inner: Arc::new(InputItemInner {
                uri: uri.into(),
                name: name.into(),
                duration,
                meta: Mutex::new(VlcMeta::new()),
                rc: VlcAtomicRc::new(),
            }),
        }
    }

    /// Increments the reference count and returns a new held handle (`input_item_Hold`).
    pub fn hold(&self) -> Self {
        self.inner.rc.inc();
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Releases this handle (`input_item_Release`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the media URI.
    pub fn uri(&self) -> &str {
        &self.inner.uri
    }

    /// Returns the media display name.
    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// Returns the media duration tick (`VLC_TICK_INVALID` if unknown).
    pub fn duration(&self) -> VlcTick {
        self.inner.duration
    }

    /// Sets a metadata field on the input item.
    pub fn set_meta(&self, key: impl Into<String>, value: impl Into<String>) -> VlcResult<()> {
        let mut guard = self
            .inner
            .meta
            .lock()
            .map_err(|_| VlcError::Generic("input item metadata lock poisoned".to_string()))?;
        guard.set(key, value);
        Ok(())
    }

    /// Reads a metadata field from the input item.
    pub fn get_meta(&self, key: &str) -> VlcResult<Option<String>> {
        let guard = self
            .inner
            .meta
            .lock()
            .map_err(|_| VlcError::Generic("input item metadata lock poisoned".to_string()))?;
        Ok(guard.get(key).map(str::to_owned))
    }

    /// Returns the current atomic reference count.
    pub fn ref_count(&self) -> usize {
        self.inner.rc.get()
    }
}

impl Clone for InputItemHandle {
    fn clone(&self) -> Self {
        self.hold()
    }
}

impl Drop for InputItemHandle {
    fn drop(&mut self) {
        let _ = self.inner.rc.dec();
    }
}

/// C-style alias for `InputItemHandle` (`input_item_t`).
pub type input_item_t = InputItemHandle;

/// Increments the reference count on an `input_item_t` and returns a held handle.
pub fn input_item_Hold(media: &input_item_t) -> input_item_t {
    media.hold()
}

/// Decrements the reference count on an `input_item_t`.
pub fn input_item_Release(media: input_item_t) {
    media.release();
}

#[derive(Debug)]
struct PreparserReqInner {
    id: u64,
    cancelled: AtomicBool,
    rc: VlcAtomicRc,
}

/// Reference-counted preparser request handle (`vlc_preparser_req`).
#[derive(Debug)]
pub struct PreparserReqHandle {
    inner: Arc<PreparserReqInner>,
}

impl PreparserReqHandle {
    /// Creates a new preparser request with an initial reference count of `1`.
    pub fn new(id: u64) -> Self {
        Self {
            inner: Arc::new(PreparserReqInner {
                id,
                cancelled: AtomicBool::new(false),
                rc: VlcAtomicRc::new(),
            }),
        }
    }

    /// Increments the reference count and returns a held handle.
    pub fn hold(&self) -> Self {
        self.inner.rc.inc();
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Releases this preparser request handle (`vlc_preparser_req_Release`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the request identifier.
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Marks the preparser request as cancelled.
    pub fn cancel(&self) {
        self.inner.cancelled.store(true, Ordering::Release);
    }

    /// Returns whether the preparser request was cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.inner.cancelled.load(Ordering::Acquire)
    }

    /// Returns the current atomic reference count.
    pub fn ref_count(&self) -> usize {
        self.inner.rc.get()
    }
}

impl Clone for PreparserReqHandle {
    fn clone(&self) -> Self {
        self.hold()
    }
}

impl Drop for PreparserReqHandle {
    fn drop(&mut self) {
        let _ = self.inner.rc.dec();
    }
}

/// C-style alias for `PreparserReqHandle` (`vlc_preparser_req`).
pub type vlc_preparser_req = PreparserReqHandle;

/// Increments the reference count on a `vlc_preparser_req`.
pub fn vlc_preparser_req_Hold(req: &vlc_preparser_req) -> vlc_preparser_req {
    req.hold()
}

/// Releases a `vlc_preparser_req` handle.
pub fn vlc_preparser_req_Release(req: vlc_preparser_req) {
    req.release();
}

#[derive(Debug)]
struct VlcPlaylistItemInner {
    media: InputItemHandle,
    id: u64,
    preparser_req: Mutex<Option<PreparserReqHandle>>,
    rc: VlcAtomicRc,
}

impl Drop for VlcPlaylistItemInner {
    fn drop(&mut self) {
        let req = match self.preparser_req.get_mut() {
            Ok(slot) => slot.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        if let Some(req) = req {
            vlc_preparser_req_Release(req);
        }
        // `self.media` is released immediately after this `Drop::drop` returns.
    }
}

/// Reference-counted playlist item (`struct vlc_playlist_item` / `vlc_playlist_item_t`).
///
/// Mirrors `src/playlist/item.c` with safe atomic reference counting:
/// - Creating an item holds a reference to its `InputItemHandle` (`media`).
/// - Holding increments the atomic refcount (`rc`).
/// - Releasing decrements `rc`; when `rc` reaches `0`, any attached
///   `PreparserReqHandle` and the underlying `InputItemHandle` are released.
#[derive(Debug)]
pub struct VlcPlaylistItem {
    inner: Arc<VlcPlaylistItemInner>,
}

impl VlcPlaylistItem {
    /// Creates a new playlist item for `media` with unique `id` (`vlc_playlist_item_New`).
    ///
    /// Acquires a held reference to `media` and initializes the item refcount to `1`.
    pub fn new(media: &InputItemHandle, id: u64) -> Self {
        let held_media = input_item_Hold(media);
        Self {
            inner: Arc::new(VlcPlaylistItemInner {
                media: held_media,
                id,
                preparser_req: Mutex::new(None),
                rc: VlcAtomicRc::new(),
            }),
        }
    }

    /// Increments the playlist item reference count (`vlc_playlist_item_Hold`).
    pub fn hold(&self) -> Self {
        self.inner.rc.inc();
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Releases one reference to the playlist item (`vlc_playlist_item_Release`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the media associated with this playlist item (`vlc_playlist_item_GetMedia`).
    pub fn media(&self) -> &InputItemHandle {
        &self.inner.media
    }

    /// Returns the unique identifier of this playlist item (`vlc_playlist_item_GetId`).
    pub fn id(&self) -> u64 {
        self.inner.id
    }

    /// Returns the current atomic reference count of this playlist item.
    pub fn ref_count(&self) -> usize {
        self.inner.rc.get()
    }

    /// Attaches or clears the associated preparser request (`preparser_req`).
    pub fn set_preparser_req(&self, req: Option<PreparserReqHandle>) -> VlcResult<()> {
        let mut guard = self
            .inner
            .preparser_req
            .lock()
            .map_err(|_| VlcError::Generic("playlist item preparser lock poisoned".to_string()))?;
        if let Some(prev) = guard.take() {
            vlc_preparser_req_Release(prev);
        }
        *guard = req;
        Ok(())
    }

    /// Returns a held clone of the attached preparser request, if any.
    pub fn preparser_req(&self) -> VlcResult<Option<PreparserReqHandle>> {
        let guard = self
            .inner
            .preparser_req
            .lock()
            .map_err(|_| VlcError::Generic("playlist item preparser lock poisoned".to_string()))?;
        Ok(guard.as_ref().map(vlc_preparser_req_Hold))
    }

    /// Detaches and returns the attached preparser request without cancelling it.
    pub fn take_preparser_req(&self) -> VlcResult<Option<PreparserReqHandle>> {
        let mut guard = self
            .inner
            .preparser_req
            .lock()
            .map_err(|_| VlcError::Generic("playlist item preparser lock poisoned".to_string()))?;
        Ok(guard.take())
    }
}

impl Clone for VlcPlaylistItem {
    fn clone(&self) -> Self {
        self.hold()
    }
}

impl Drop for VlcPlaylistItem {
    fn drop(&mut self) {
        let _ = self.inner.rc.dec();
    }
}

/// C-style alias for `VlcPlaylistItem` (`vlc_playlist_item_t`).
pub type vlc_playlist_item_t = VlcPlaylistItem;

/// Creates a new playlist item (`vlc_playlist_item_New`).
pub fn vlc_playlist_item_New(media: &input_item_t, id: u64) -> vlc_playlist_item_t {
    VlcPlaylistItem::new(media, id)
}

/// Increments the reference count of a playlist item (`vlc_playlist_item_Hold`).
pub fn vlc_playlist_item_Hold(item: &vlc_playlist_item_t) -> vlc_playlist_item_t {
    item.hold()
}

/// Decrements the reference count of a playlist item and destroys it when `0` (`vlc_playlist_item_Release`).
pub fn vlc_playlist_item_Release(item: vlc_playlist_item_t) {
    item.release();
}

/// Returns the media associated with the playlist item (`vlc_playlist_item_GetMedia`).
pub fn vlc_playlist_item_GetMedia(item: &vlc_playlist_item_t) -> &input_item_t {
    item.media()
}

/// Returns the unique id of the playlist item (`vlc_playlist_item_GetId`).
pub fn vlc_playlist_item_GetId(item: &vlc_playlist_item_t) -> u64 {
    item.id()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_holds_media_and_exposes_id_and_media() {
        let media = InputItemHandle::new("file:///sample.mkv", "Sample", vlc_tick_from_sec(120));
        media.set_meta("title", "Sample").expect("set_meta");
        assert_eq!(media.ref_count(), 1);

        let item = vlc_playlist_item_New(&media, 42);
        assert_eq!(item.ref_count(), 1);
        assert_eq!(media.ref_count(), 2);
        assert_eq!(vlc_playlist_item_GetId(&item), 42);
        assert_eq!(vlc_playlist_item_GetMedia(&item).uri(), "file:///sample.mkv");
        assert_eq!(
            vlc_playlist_item_GetMedia(&item)
                .get_meta("title")
                .expect("get_meta")
                .as_deref(),
            Some("Sample")
        );

        vlc_playlist_item_Release(item);
        assert_eq!(media.ref_count(), 1);
    }

    #[test]
    fn hold_and_release_manage_item_and_media_refcounts() {
        let media = InputItemHandle::new("https://example.org/stream.mp4", "Stream", VLC_TICK_INVALID);
        let item = vlc_playlist_item_New(&media, 7);
        assert_eq!(item.ref_count(), 1);
        assert_eq!(media.ref_count(), 2);

        let held = vlc_playlist_item_Hold(&item);
        assert_eq!(item.ref_count(), 2);
        assert_eq!(held.ref_count(), 2);
        assert_eq!(vlc_playlist_item_GetId(&held), 7);

        vlc_playlist_item_Release(held);
        assert_eq!(item.ref_count(), 1);
        assert_eq!(media.ref_count(), 2);

        vlc_playlist_item_Release(item);
        assert_eq!(media.ref_count(), 1);
    }

    #[test]
    fn releasing_last_item_releases_attached_preparser_req() {
        let media = InputItemHandle::new("file:///audio.flac", "Audio", vlc_tick_from_ms(3500));
        let req = PreparserReqHandle::new(99);
        assert_eq!(req.ref_count(), 1);

        let item = vlc_playlist_item_New(&media, 100);
        item.set_preparser_req(Some(vlc_preparser_req_Hold(&req)))
            .expect("set_preparser_req");
        assert_eq!(req.ref_count(), 2);

        let item_clone = vlc_playlist_item_Hold(&item);
        vlc_playlist_item_Release(item);
        // Second handle is still alive, so preparser_req must still be held.
        assert_eq!(req.ref_count(), 2);
        assert_eq!(media.ref_count(), 2);

        vlc_playlist_item_Release(item_clone);
        // Last handle released: both preparser_req and media references drop.
        assert_eq!(req.ref_count(), 1);
        assert_eq!(media.ref_count(), 1);
    }

    #[test]
    fn atomic_rc_inc_dec_semantics() {
        let rc = VlcAtomicRc::new();
        assert_eq!(vlc_atomic_rc_get(&rc), 1);
        vlc_atomic_rc_inc(&rc);
        assert_eq!(vlc_atomic_rc_get(&rc), 2);
        assert!(!vlc_atomic_rc_dec(&rc));
        assert_eq!(vlc_atomic_rc_get(&rc), 1);
        assert!(vlc_atomic_rc_dec(&rc));
        assert_eq!(vlc_atomic_rc_get(&rc), 0);

        vlc_atomic_rc_init(&rc);
        assert_eq!(vlc_atomic_rc_get(&rc), 1);
    }
}
