//! Pure-Rust port of `videolan/vlc` `lib/media_list.c` (`libvlc_media_list` API).
//!
//! Upstream provenance:
//! - Source: `lib/media_list.c` (with internal/public contracts from
//!   `lib/media_list_internal.h` and `include/vlc/libvlc_media_list.h`)
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Authors: Pierre d'Herbemont <pdherbemont # videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;

use crate::prelude::*;

/// Pure-Rust representation of `libvlc_media_t` used as elements and
/// parent media descriptors of [`LibvlcMediaList`].
#[derive(Debug, Clone, PartialEq)]
pub struct LibvlcMedia {
    /// Media Resource Locator (URI / path).
    pub mrl: String,
    /// Associated metadata map (`vlc_meta_t`).
    pub meta: VlcMeta,
    /// Media duration (`VLC_TICK_INVALID` when unknown).
    pub duration: VlcTick,
}

impl LibvlcMedia {
    /// Creates a new media descriptor with the given MRL.
    pub fn new(mrl: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            meta: VlcMeta::new(),
            duration: VLC_TICK_INVALID,
        })
    }

    /// Creates a new media descriptor with MRL, metadata, and duration.
    pub fn with_details(mrl: impl Into<String>, meta: VlcMeta, duration: VlcTick) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            meta,
            duration,
        })
    }
}

/// Type alias matching upstream `libvlc_media_t`.
pub type libvlc_media_t = Arc<LibvlcMedia>;

/// Type alias matching upstream `libvlc_media_list_t`.
pub type libvlc_media_list_t = Arc<LibvlcMediaList>;

/// Internal mutable state protected by `object_lock`.
#[derive(Debug, Default)]
struct MediaListInner {
    /// The media from which this media list comes, if any (`p_md`).
    p_md: Option<libvlc_media_t>,
    /// Internal media set by `media.c` (`p_internal_md`), taking precedence over `p_md`.
    p_internal_md: Option<libvlc_media_t>,
    /// Ordered list of media descriptors (`vlc_array_t items`).
    items: Vec<libvlc_media_t>,
    /// Most recent `libvlc_printerr` message recorded for diagnostics.
    last_error: Option<String>,
}

/// Logical external lock ownership for `libvlc_media_list_lock` / `unlock`.
#[derive(Debug, Default)]
struct ObjectLockOwner {
    owner: Option<ThreadId>,
    depth: usize,
}

/// LibVLC media list (`struct libvlc_media_list_t`).
///
/// Holds an ordered collection of media descriptors (`libvlc_media_t`),
/// an optional parent/source media descriptor (`p_md` / `p_internal_md`),
/// a read-only flag (`b_read_only`), an atomic reference count (`rc`),
/// and an `object_lock`.
#[derive(Debug)]
pub struct LibvlcMediaList {
    inner: Mutex<MediaListInner>,
    lock_state: Mutex<ObjectLockOwner>,
    rc: AtomicUsize,
    b_read_only: AtomicBool,
}

impl LibvlcMediaList {
    /// Creates an empty writable media list (`libvlc_media_list_new`).
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(MediaListInner::default()),
            lock_state: Mutex::new(ObjectLockOwner::default()),
            rc: AtomicUsize::new(1),
            b_read_only: AtomicBool::new(false),
        })
    }

    /// Creates an empty read-only media list (used internally for subitems).
    pub fn new_readonly(internal_md: Option<libvlc_media_t>) -> Arc<Self> {
        let mut inner = MediaListInner::default();
        inner.p_internal_md = internal_md;
        Arc::new(Self {
            inner: Mutex::new(inner),
            lock_state: Mutex::new(ObjectLockOwner::default()),
            rc: AtomicUsize::new(1),
            b_read_only: AtomicBool::new(true),
        })
    }

    /// Marks the media list as read-only or writable.
    pub fn set_read_only(&self, read_only: bool) {
        self.b_read_only.store(read_only, Ordering::Release);
    }

    /// Returns the current logical atomic refcount (`rc`).
    pub fn refcount(&self) -> usize {
        self.rc.load(Ordering::Acquire)
    }

    /// Returns the last recorded error message (`libvlc_printerr`), if any.
    pub fn last_error(&self) -> Option<String> {
        let guard = self.inner.lock().ok()?;
        guard.last_error.clone()
    }

    /// Returns `true` if the list is currently logically locked via `lock()`.
    pub fn is_locked(&self) -> bool {
        self.lock_state
            .lock()
            .map(|g| g.owner.is_some())
            .unwrap_or(false)
    }

    /// Acquires the logical media-list lock and returns an RAII guard that
    /// unlocks automatically when dropped.
    pub fn lock(&self) -> VlcResult<MediaListLockGuard<'_>> {
        libvlc_media_list_lock_checked(self)?;
        Ok(MediaListLockGuard { list: self })
    }

    /// Records an error string mimicking `libvlc_printerr`.
    fn record_err(inner: &mut MediaListInner, msg: &str) {
        inner.last_error = Some(msg.to_string());
    }

    /// Checks `mlist_is_writable`: returns `Ok(())` if writable, or records
    /// `"Attempt to write a read-only media list"` and returns `Err`.
    fn check_writable(&self, inner: &mut MediaListInner) -> VlcResult<()> {
        if self.b_read_only.load(Ordering::Acquire) {
            let msg = "Attempt to write a read-only media list";
            Self::record_err(inner, msg);
            return Err(VlcError::Generic(msg.to_string()));
        }
        Ok(())
    }

    /// Clears all items from the list (`libvlc_media_list_internal_clear`).
    pub fn internal_clear(&self) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.items.clear();
        }
    }

    /// Retains the list by incrementing `rc` (`libvlc_media_list_retain`).
    pub fn retain(self: &Arc<Self>) -> Arc<Self> {
        self.rc.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }

    /// Decrements `rc`; when it reaches 0, releases `p_md` and clears `items`
    /// (`libvlc_media_list_release`).
    pub fn release(&self) {
        let prev = self
            .rc
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
                cur.checked_sub(1)
            });

        if prev == Ok(1) {
            if let Ok(mut inner) = self.inner.lock() {
                inner.p_md = None;
                inner.items.clear();
            }
        }
    }

    /// Associates `p_md` with this media list (`libvlc_media_list_set_media`).
    ///
    /// Does nothing if `p_internal_md` is set or the list is read-only.
    pub fn set_media(&self, media: Option<libvlc_media_t>) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".into()))?;
        if inner.p_internal_md.is_some() {
            return Err(VlcError::Generic(
                "cannot override internal media descriptor".into(),
            ));
        }
        self.check_writable(&mut inner)?;
        inner.p_md = media;
        Ok(())
    }

    /// Returns the media associated with this media list (`libvlc_media_list_media`).
    ///
    /// Prefers `p_internal_md` over `p_md` when present.
    pub fn media(&self) -> Option<libvlc_media_t> {
        let inner = self.inner.lock().ok()?;
        inner
            .p_internal_md
            .as_ref()
            .or(inner.p_md.as_ref())
            .map(Arc::clone)
    }

    /// Returns the number of items in the media list (`libvlc_media_list_count`).
    pub fn count(&self) -> usize {
        self.inner.lock().map(|g| g.items.len()).unwrap_or(0)
    }

    /// Appends `media` if the list is writable (`libvlc_media_list_add_media`).
    pub fn add_media(&self, media: libvlc_media_t) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".into()))?;
        self.check_writable(&mut inner)?;
        inner.items.push(media);
        Ok(())
    }

    /// Appends `media` bypassing the read-only check (`libvlc_media_list_internal_add_media`).
    pub fn internal_add_media(&self, media: libvlc_media_t) {
        if let Ok(mut inner) = self.inner.lock() {
            inner.items.push(media);
        }
    }

    /// Inserts `media` at `index` if the list is writable (`libvlc_media_list_insert_media`).
    pub fn insert_media(&self, media: libvlc_media_t, index: usize) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".into()))?;
        self.check_writable(&mut inner)?;
        if index > inner.items.len() {
            let msg = "Index out of bounds";
            Self::record_err(&mut inner, msg);
            return Err(VlcError::InvalidArg(msg.to_string()));
        }
        inner.items.insert(index, media);
        Ok(())
    }

    /// Inserts `media` at `index` bypassing the read-only check
    /// (`libvlc_media_list_internal_insert_media`).
    pub fn internal_insert_media(&self, media: libvlc_media_t, index: usize) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".into()))?;
        if index > inner.items.len() {
            let msg = "Index out of bounds";
            Self::record_err(&mut inner, msg);
            return Err(VlcError::InvalidArg(msg.to_string()));
        }
        inner.items.insert(index, media);
        Ok(())
    }

    /// Removes the item at `index` if the list is writable (`libvlc_media_list_remove_index`).
    pub fn remove_index(&self, index: usize) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".into()))?;
        self.check_writable(&mut inner)?;
        if index >= inner.items.len() {
            let msg = "Index out of bounds";
            Self::record_err(&mut inner, msg);
            return Err(VlcError::InvalidArg(msg.to_string()));
        }
        inner.items.remove(index);
        Ok(())
    }

    /// Removes the item at `index` bypassing the read-only check
    /// (`libvlc_media_list_internal_remove_index`).
    pub fn internal_remove_index(&self, index: usize) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("media list lock poisoned".into()))?;
        if index >= inner.items.len() {
            let msg = "Index out of bounds";
            Self::record_err(&mut inner, msg);
            return Err(VlcError::InvalidArg(msg.to_string()));
        }
        inner.items.remove(index);
        Ok(())
    }

    /// Returns the media item at `index` (`libvlc_media_list_item_at_index`).
    pub fn item_at_index(&self, index: usize) -> Option<libvlc_media_t> {
        let mut inner = self.inner.lock().ok()?;
        if index >= inner.items.len() {
            Self::record_err(&mut inner, "Index out of bounds");
            return None;
        }
        Some(Arc::clone(&inner.items[index]))
    }

    /// Returns the index of the first item matching `searched` by pointer identity
    /// (`libvlc_media_list_index_of_item`).
    pub fn index_of_item(&self, searched: &libvlc_media_t) -> Option<usize> {
        let mut inner = self.inner.lock().ok()?;
        if let Some(pos) = inner.items.iter().position(|item| Arc::ptr_eq(item, searched)) {
            Some(pos)
        } else {
            Self::record_err(&mut inner, "Media not found");
            None
        }
    }

    /// Returns `true` if the media list is read-only (`libvlc_media_list_is_readonly`).
    pub fn is_readonly(&self) -> bool {
        self.b_read_only.load(Ordering::Acquire)
    }
}

impl Default for LibvlcMediaList {
    fn default() -> Self {
        Self {
            inner: Mutex::new(MediaListInner::default()),
            lock_state: Mutex::new(ObjectLockOwner::default()),
            rc: AtomicUsize::new(1),
            b_read_only: AtomicBool::new(false),
        }
    }
}

/// RAII guard for [`LibvlcMediaList::lock`].
#[derive(Debug)]
pub struct MediaListLockGuard<'a> {
    list: &'a LibvlcMediaList,
}

impl Drop for MediaListLockGuard<'_> {
    fn drop(&mut self) {
        libvlc_media_list_unlock(self.list);
    }
}

/// Private helper mirroring `static inline bool mlist_is_writable(libvlc_media_list_t *)`.
pub fn mlist_is_writable(p_mlist: Option<&LibvlcMediaList>) -> bool {
    let Some(mlist) = p_mlist else {
        return false;
    };
    let Ok(mut inner) = mlist.inner.lock() else {
        return false;
    };
    mlist.check_writable(&mut inner).is_ok()
}

/// Create an empty media list (`libvlc_media_list_new`).
pub fn libvlc_media_list_new() -> libvlc_media_list_t {
    LibvlcMediaList::new()
}

/// Clear all items in the media list (`libvlc_media_list_internal_clear`).
pub fn libvlc_media_list_internal_clear(p_mlist: &LibvlcMediaList) {
    p_mlist.internal_clear();
}

/// Release a reference to a media list (`libvlc_media_list_release`).
pub fn libvlc_media_list_release(p_mlist: &LibvlcMediaList) {
    p_mlist.release();
}

/// Retain a reference to a media list (`libvlc_media_list_retain`).
pub fn libvlc_media_list_retain(p_mlist: &libvlc_media_list_t) -> libvlc_media_list_t {
    p_mlist.retain()
}

/// Associate a media instance with this media list (`libvlc_media_list_set_media`).
pub fn libvlc_media_list_set_media(p_mlist: &LibvlcMediaList, p_md: Option<libvlc_media_t>) {
    let _ = p_mlist.set_media(p_md);
}

/// Get the media instance associated with this media list (`libvlc_media_list_media`).
pub fn libvlc_media_list_media(p_mlist: &LibvlcMediaList) -> Option<libvlc_media_t> {
    p_mlist.media()
}

/// Get the number of items in the media list (`libvlc_media_list_count`).
pub fn libvlc_media_list_count(p_mlist: &LibvlcMediaList) -> i32 {
    i32::try_from(p_mlist.count()).unwrap_or(i32::MAX)
}

/// Add a media instance to the media list (`libvlc_media_list_add_media`).
///
/// Returns `0` on success, `-1` if the media list is read-only.
pub fn libvlc_media_list_add_media(p_mlist: &LibvlcMediaList, p_md: libvlc_media_t) -> i32 {
    match p_mlist.add_media(p_md) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Internal add without read-only check (`libvlc_media_list_internal_add_media`).
pub fn libvlc_media_list_internal_add_media(p_mlist: &LibvlcMediaList, p_md: libvlc_media_t) {
    p_mlist.internal_add_media(p_md);
}

/// Insert a media instance at `index` (`libvlc_media_list_insert_media`).
///
/// Returns `0` on success, `-1` if the list is read-only or `index` is invalid.
pub fn libvlc_media_list_insert_media(
    p_mlist: &LibvlcMediaList,
    p_md: libvlc_media_t,
    index: i32,
) -> i32 {
    let Ok(idx) = usize::try_from(index) else {
        if let Ok(mut inner) = p_mlist.inner.lock() {
            LibvlcMediaList::record_err(&mut inner, "Index out of bounds");
        }
        return -1;
    };
    match p_mlist.insert_media(p_md, idx) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Internal insert without read-only check (`libvlc_media_list_internal_insert_media`).
pub fn libvlc_media_list_internal_insert_media(
    p_mlist: &LibvlcMediaList,
    p_md: libvlc_media_t,
    index: i32,
) {
    if let Ok(idx) = usize::try_from(index) {
        let _ = p_mlist.internal_insert_media(p_md, idx);
    } else if let Ok(mut inner) = p_mlist.inner.lock() {
        LibvlcMediaList::record_err(&mut inner, "Index out of bounds");
    }
}

/// Remove the media instance at `index` (`libvlc_media_list_remove_index`).
///
/// Returns `0` on success, `-1` if read-only or `index` is out of bounds.
pub fn libvlc_media_list_remove_index(p_mlist: &LibvlcMediaList, index: i32) -> i32 {
    if !mlist_is_writable(Some(p_mlist)) {
        return -1;
    }
    libvlc_media_list_internal_remove_index(p_mlist, index)
}

/// Internal remove without read-only check (`libvlc_media_list_internal_remove_index`).
///
/// Returns `0` on success, `-1` if `index` is out of bounds.
pub fn libvlc_media_list_internal_remove_index(p_mlist: &LibvlcMediaList, index: i32) -> i32 {
    let Ok(idx) = usize::try_from(index) else {
        if let Ok(mut inner) = p_mlist.inner.lock() {
            LibvlcMediaList::record_err(&mut inner, "Index out of bounds");
        }
        return -1;
    };
    match p_mlist.internal_remove_index(idx) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Get the media item at `index` (`libvlc_media_list_item_at_index`).
///
/// Returns `Some(media)` retained, or `None` if out of bounds.
pub fn libvlc_media_list_item_at_index(
    p_mlist: &LibvlcMediaList,
    index: i32,
) -> Option<libvlc_media_t> {
    let Ok(idx) = usize::try_from(index) else {
        if let Ok(mut inner) = p_mlist.inner.lock() {
            LibvlcMediaList::record_err(&mut inner, "Index out of bounds");
        }
        return None;
    };
    p_mlist.item_at_index(idx)
}

/// Find the index of the first matching media item (`libvlc_media_list_index_of_item`).
///
/// Returns the 0-based index, or `-1` if not found.
pub fn libvlc_media_list_index_of_item(
    p_mlist: &LibvlcMediaList,
    p_searched_md: &libvlc_media_t,
) -> i32 {
    match p_mlist.index_of_item(p_searched_md) {
        Some(idx) => i32::try_from(idx).unwrap_or(-1),
        None => -1,
    }
}

/// Returns `true` if the media list is read-only (`libvlc_media_list_is_readonly`).
pub fn libvlc_media_list_is_readonly(p_mlist: &LibvlcMediaList) -> bool {
    p_mlist.is_readonly()
}

fn libvlc_media_list_lock_checked(p_mlist: &LibvlcMediaList) -> VlcResult<()> {
    let tid = std::thread::current().id();
    let mut state = p_mlist
        .lock_state
        .lock()
        .map_err(|_| VlcError::Generic("media list lock poisoned".into()))?;
    match state.owner {
        None => {
            state.owner = Some(tid);
            state.depth = 1;
            Ok(())
        }
        Some(owner) if owner == tid => {
            state.depth = state.depth.saturating_add(1);
            Ok(())
        }
        Some(_) => Err(VlcError::Timeout),
    }
}

/// Acquire lock on media list items (`libvlc_media_list_lock`).
pub fn libvlc_media_list_lock(p_mlist: &LibvlcMediaList) {
    let _ = libvlc_media_list_lock_checked(p_mlist);
}

/// Release lock on media list items (`libvlc_media_list_unlock`).
pub fn libvlc_media_list_unlock(p_mlist: &LibvlcMediaList) {
    if let Ok(mut state) = p_mlist.lock_state.lock() {
        let tid = std::thread::current().id();
        if state.owner == Some(tid) {
            if state.depth <= 1 {
                state.owner = None;
                state.depth = 0;
            } else {
                state.depth -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_retain_release_refcount_lifecycle() {
        let mlist = libvlc_media_list_new();
        assert_eq!(mlist.refcount(), 1);
        assert!(!libvlc_media_list_is_readonly(&mlist));
        assert_eq!(libvlc_media_list_count(&mlist), 0);

        let parent = LibvlcMedia::new("file:///playlist.m3u");
        let item = LibvlcMedia::new("file:///track1.mp3");
        libvlc_media_list_set_media(&mlist, Some(Arc::clone(&parent)));
        assert_eq!(libvlc_media_list_add_media(&mlist, Arc::clone(&item)), 0);
        assert_eq!(libvlc_media_list_count(&mlist), 1);

        let retained = libvlc_media_list_retain(&mlist);
        assert_eq!(mlist.refcount(), 2);

        // First release decrements from 2 -> 1 without clearing contents.
        libvlc_media_list_release(&retained);
        assert_eq!(mlist.refcount(), 1);
        assert_eq!(libvlc_media_list_count(&mlist), 1);
        assert!(libvlc_media_list_media(&mlist).is_some());

        // Final release decrements 1 -> 0 and clears p_md and items.
        libvlc_media_list_release(&mlist);
        assert_eq!(mlist.refcount(), 0);
        assert_eq!(libvlc_media_list_count(&mlist), 0);
        assert!(libvlc_media_list_media(&mlist).is_none());
    }

    #[test]
    fn add_insert_remove_item_at_index_and_index_of() {
        let mlist = libvlc_media_list_new();
        let m1 = LibvlcMedia::new("file:///a.mkv");
        let m2 = LibvlcMedia::new("file:///b.mkv");
        let m3 = LibvlcMedia::new("file:///c.mkv");
        let missing = LibvlcMedia::new("file:///missing.mkv");

        assert_eq!(libvlc_media_list_add_media(&mlist, Arc::clone(&m1)), 0);
        assert_eq!(libvlc_media_list_add_media(&mlist, Arc::clone(&m3)), 0);
        assert_eq!(libvlc_media_list_insert_media(&mlist, Arc::clone(&m2), 1), 0);
        // Duplicate m1 at end; index_of_item must return the first match (0).
        assert_eq!(libvlc_media_list_insert_media(&mlist, Arc::clone(&m1), 3), 0);
        assert_eq!(libvlc_media_list_count(&mlist), 4);

        assert_eq!(libvlc_media_list_index_of_item(&mlist, &m1), 0);
        assert_eq!(libvlc_media_list_index_of_item(&mlist, &m2), 1);
        assert_eq!(libvlc_media_list_index_of_item(&mlist, &m3), 2);
        assert_eq!(libvlc_media_list_index_of_item(&mlist, &missing), -1);
        assert_eq!(mlist.last_error().as_deref(), Some("Media not found"));

        let got = libvlc_media_list_item_at_index(&mlist, 1).unwrap();
        assert!(Arc::ptr_eq(&got, &m2));

        // Negative and out-of-bounds indices must fail cleanly.
        assert!(libvlc_media_list_item_at_index(&mlist, -1).is_none());
        assert!(libvlc_media_list_item_at_index(&mlist, 4).is_none());
        assert_eq!(libvlc_media_list_remove_index(&mlist, -1), -1);
        assert_eq!(libvlc_media_list_remove_index(&mlist, 4), -1);
        assert_eq!(libvlc_media_list_insert_media(&mlist, Arc::clone(&m1), 5), -1);

        assert_eq!(libvlc_media_list_remove_index(&mlist, 1), 0);
        assert_eq!(libvlc_media_list_count(&mlist), 3);
        assert_eq!(libvlc_media_list_index_of_item(&mlist, &m3), 1);
    }

    #[test]
    fn readonly_list_rejects_public_writes_but_allows_internal_ops() {
        let mlist = LibvlcMediaList::new_readonly(None);
        assert!(libvlc_media_list_is_readonly(&mlist));
        assert!(!mlist_is_writable(None));
        assert!(!mlist_is_writable(Some(&mlist)));

        let m1 = LibvlcMedia::new("file:///ro1.mp4");
        let m2 = LibvlcMedia::new("file:///ro2.mp4");

        assert_eq!(libvlc_media_list_add_media(&mlist, Arc::clone(&m1)), -1);
        assert_eq!(
            mlist.last_error().as_deref(),
            Some("Attempt to write a read-only media list")
        );
        assert_eq!(libvlc_media_list_insert_media(&mlist, Arc::clone(&m1), 0), -1);
        assert_eq!(libvlc_media_list_remove_index(&mlist, 0), -1);
        assert!(mlist.set_media(Some(Arc::clone(&m1))).is_err());

        // Internal helpers bypass the user-side read-only guard.
        libvlc_media_list_internal_add_media(&mlist, Arc::clone(&m1));
        libvlc_media_list_internal_insert_media(&mlist, Arc::clone(&m2), 0);
        assert_eq!(libvlc_media_list_count(&mlist), 2);
        assert_eq!(libvlc_media_list_index_of_item(&mlist, &m2), 0);
        assert_eq!(libvlc_media_list_internal_remove_index(&mlist, 0), 0);
        assert_eq!(libvlc_media_list_count(&mlist), 1);
        libvlc_media_list_internal_clear(&mlist);
        assert_eq!(libvlc_media_list_count(&mlist), 0);
    }

    #[test]
    fn set_media_and_internal_md_precedence() {
        let mlist = libvlc_media_list_new();
        let md1 = LibvlcMedia::new("file:///album1");
        let md2 = LibvlcMedia::new("file:///album2");

        libvlc_media_list_set_media(&mlist, Some(Arc::clone(&md1)));
        assert!(Arc::ptr_eq(&libvlc_media_list_media(&mlist).unwrap(), &md1));

        libvlc_media_list_set_media(&mlist, Some(Arc::clone(&md2)));
        assert!(Arc::ptr_eq(&libvlc_media_list_media(&mlist).unwrap(), &md2));

        libvlc_media_list_set_media(&mlist, None);
        assert!(libvlc_media_list_media(&mlist).is_none());

        // When p_internal_md is set, media() returns it and set_media() is ignored.
        let internal_md = LibvlcMedia::new("dvd:///dev/sr0");
        let ro_list = LibvlcMediaList::new_readonly(Some(Arc::clone(&internal_md)));
        assert!(Arc::ptr_eq(
            &libvlc_media_list_media(&ro_list).unwrap(),
            &internal_md
        ));
        libvlc_media_list_set_media(&ro_list, Some(Arc::clone(&md1)));
        assert!(Arc::ptr_eq(
            &libvlc_media_list_media(&ro_list).unwrap(),
            &internal_md
        ));
    }

    #[test]
    fn lock_unlock_and_raii_guard() {
        let mlist = libvlc_media_list_new();
        assert!(!mlist.is_locked());

        libvlc_media_list_lock(&mlist);
        assert!(mlist.is_locked());
        let item = LibvlcMedia::new("file:///locked_item.flac");
        assert_eq!(libvlc_media_list_add_media(&mlist, Arc::clone(&item)), 0);
        assert_eq!(libvlc_media_list_count(&mlist), 1);
        libvlc_media_list_unlock(&mlist);
        assert!(!mlist.is_locked());

        {
            let _guard = mlist.lock().expect("lock acquisition should succeed");
            assert!(mlist.is_locked());
        }
        assert!(!mlist.is_locked());
    }
}
