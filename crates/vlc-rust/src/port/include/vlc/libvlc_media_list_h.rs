//! Pure-Rust port of `videolan/vlc` `include/vlc/libvlc_media_list.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc/libvlc_media_list.h`
//! - Copyright (C) 1998-2008 VLC authors and VideoLAN
//! - Authors: Pierre d'Herbemont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! A LibVLC media list holds multiple [`LibvlcMedia`] descriptors and supports
//! reference-counted lifetime management, associated parent media, indexed
//! insertion/removal, read-only enforcement, and explicit mutual-exclusion locking.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::ThreadId;

use crate::prelude::*;

/// Self-contained pure-Rust representation of an opaque `libvlc_media_t` descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcMedia {
    /// Media resource locator (MRL / URI).
    pub mrl: String,
    /// Media duration in VLC ticks (`VLC_TICK_INVALID` when unknown).
    pub duration: VlcTick,
    /// Associated metadata fields.
    pub meta: VlcMeta,
}

impl LibvlcMedia {
    /// Creates a new media descriptor for the given MRL.
    pub fn new(mrl: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        })
    }

    /// Creates a new media descriptor with explicit duration and metadata.
    pub fn with_details(mrl: impl Into<String>, duration: VlcTick, meta: VlcMeta) -> Arc<Self> {
        Arc::new(Self {
            mrl: mrl.into(),
            duration,
            meta,
        })
    }

    /// Returns the media resource locator.
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the media duration in VLC ticks.
    pub fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Returns the media metadata map.
    pub fn meta(&self) -> &VlcMeta {
        &self.meta
    }
}

/// C-compatible type alias for `libvlc_media_t`.
#[allow(non_camel_case_types)]
pub type libvlc_media_t = LibvlcMedia;

#[derive(Debug, Default)]
struct MediaListInner {
    media: Option<Arc<LibvlcMedia>>,
    items: Vec<Arc<LibvlcMedia>>,
    read_only: bool,
    locked_by: Option<ThreadId>,
}

/// Pure-Rust representation of `libvlc_media_list_t` (LibVLC media list / playlist).
#[derive(Debug, Default)]
pub struct LibvlcMediaList {
    inner: Mutex<MediaListInner>,
    cvar: Condvar,
}

impl LibvlcMediaList {
    /// Creates an empty, writable media list.
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Creates an empty, read-only media list.
    pub fn new_readonly() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(MediaListInner {
                media: None,
                items: Vec::new(),
                read_only: true,
                locked_by: None,
            }),
            cvar: Condvar::new(),
        })
    }

    /// Retains a reference to this media list (increments its reference count).
    pub fn retain(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    fn lock_inner(&self) -> MutexGuard<'_, MediaListInner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Waits until no *other* thread holds `libvlc_media_list_lock`.
    fn wait_for_access(&self) -> MutexGuard<'_, MediaListInner> {
        let current = std::thread::current().id();
        let mut guard = self.lock_inner();
        while let Some(owner) = guard.locked_by {
            if owner == current {
                break;
            }
            guard = self
                .cvar
                .wait(guard)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        guard
    }

    /// Waits until the list is completely unlocked, rejecting re-entry by the lock owner.
    fn wait_for_unlocked(&self) -> VlcResult<MutexGuard<'_, MediaListInner>> {
        let current = std::thread::current().id();
        let mut guard = self.lock_inner();
        while let Some(owner) = guard.locked_by {
            if owner == current {
                return Err(VlcError::Generic(
                    "libvlc_media_list_lock must not be held upon entering this function"
                        .to_string(),
                ));
            }
            guard = self
                .cvar
                .wait(guard)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
        Ok(guard)
    }

    /// Sets whether this media list is read-only from a user point of view.
    pub fn set_readonly(&self, read_only: bool) {
        let mut guard = self.wait_for_access();
        guard.read_only = read_only;
    }

    /// Indicates whether this media list is read-only from a user point of view.
    pub fn is_readonly(&self) -> bool {
        self.lock_inner().read_only
    }

    /// Returns `true` if the media list lock is currently held by any thread.
    pub fn is_locked(&self) -> bool {
        self.lock_inner().locked_by.is_some()
    }

    /// Returns `true` if the media list lock is currently held by the calling thread.
    pub fn is_locked_by_current_thread(&self) -> bool {
        self.lock_inner().locked_by == Some(std::thread::current().id())
    }

    /// Acquires the media list lock, waiting if another thread holds it.
    ///
    /// Returns an error if the calling thread already holds the lock (matching
    /// VLC's non-recursive mutex contract without self-deadlocking).
    pub fn lock(&self) -> VlcResult<()> {
        let mut guard = self.wait_for_unlocked()?;
        guard.locked_by = Some(std::thread::current().id());
        Ok(())
    }

    /// Attempts to acquire the media list lock without blocking.
    pub fn try_lock(&self) -> bool {
        let mut guard = self.lock_inner();
        if guard.locked_by.is_none() {
            guard.locked_by = Some(std::thread::current().id());
            true
        } else {
            false
        }
    }

    /// Releases the media list lock if held by the calling thread.
    pub fn unlock(&self) -> VlcResult<()> {
        let current = std::thread::current().id();
        let mut guard = self.lock_inner();
        if guard.locked_by != Some(current) {
            return Err(VlcError::Generic(
                "libvlc_media_list_unlock called without holding the lock".to_string(),
            ));
        }
        guard.locked_by = None;
        self.cvar.notify_all();
        Ok(())
    }

    /// Acquires the media list lock and returns an RAII guard that unlocks on drop.
    pub fn lock_guard(&self) -> VlcResult<LibvlcMediaListGuard<'_>> {
        self.lock()?;
        Ok(LibvlcMediaListGuard { list: self })
    }

    /// Associates a media instance with this media list, replacing any prior instance.
    ///
    /// The media list lock must not be held by the calling thread.
    pub fn set_media(&self, md: Option<Arc<LibvlcMedia>>) -> VlcResult<()> {
        let mut guard = self.wait_for_unlocked()?;
        guard.media = md;
        Ok(())
    }

    /// Gets the associated media instance, retaining an additional reference.
    ///
    /// The media list lock must not be held by the calling thread.
    pub fn media(&self) -> VlcResult<Option<Arc<LibvlcMedia>>> {
        let guard = self.wait_for_unlocked()?;
        Ok(guard.media.clone())
    }

    /// Appends a media instance to the end of the media list.
    pub fn add_media(&self, md: Arc<LibvlcMedia>) -> VlcResult<()> {
        let mut guard = self.wait_for_access();
        if guard.read_only {
            return Err(VlcError::Generic("media list is read-only".to_string()));
        }
        guard.items.push(md);
        Ok(())
    }

    /// Inserts a media instance into the media list at `pos`.
    pub fn insert_media(&self, md: Arc<LibvlcMedia>, pos: usize) -> VlcResult<()> {
        let mut guard = self.wait_for_access();
        if guard.read_only {
            return Err(VlcError::Generic("media list is read-only".to_string()));
        }
        if pos > guard.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "insert position {pos} out of bounds (len={})",
                guard.items.len()
            )));
        }
        guard.items.insert(pos, md);
        Ok(())
    }

    /// Removes and returns the media instance at `pos`.
    pub fn remove_index(&self, pos: usize) -> VlcResult<Arc<LibvlcMedia>> {
        let mut guard = self.wait_for_access();
        if guard.read_only {
            return Err(VlcError::Generic("media list is read-only".to_string()));
        }
        if pos >= guard.items.len() {
            return Err(VlcError::NotFound(format!(
                "media list index {pos} not found (len={})",
                guard.items.len()
            )));
        }
        Ok(guard.items.remove(pos))
    }

    /// Returns the number of items in the media list.
    pub fn count(&self) -> usize {
        self.wait_for_access().items.len()
    }

    /// Returns a retained handle to the media instance at `pos`, or `None` if out of bounds.
    pub fn item_at_index(&self, pos: usize) -> Option<Arc<LibvlcMedia>> {
        self.wait_for_access().items.get(pos).cloned()
    }

    /// Finds the first index matching `md` by instance identity (`Arc::ptr_eq`).
    pub fn index_of_item(&self, md: &Arc<LibvlcMedia>) -> Option<usize> {
        self.wait_for_access()
            .items
            .iter()
            .position(|item| Arc::ptr_eq(item, md))
    }

    /// Returns a retained snapshot of all media items currently in the list.
    pub fn items_snapshot(&self) -> Vec<Arc<LibvlcMedia>> {
        self.wait_for_access().items.clone()
    }
}

/// RAII lock guard for [`LibvlcMediaList`].
#[derive(Debug)]
pub struct LibvlcMediaListGuard<'a> {
    list: &'a LibvlcMediaList,
}

impl<'a> LibvlcMediaListGuard<'a> {
    /// Returns a reference to the underlying media list.
    pub fn list(&self) -> &'a LibvlcMediaList {
        self.list
    }

    /// Appends a media instance to the locked media list.
    pub fn add_media(&self, md: Arc<LibvlcMedia>) -> VlcResult<()> {
        self.list.add_media(md)
    }

    /// Inserts a media instance into the locked media list at `pos`.
    pub fn insert_media(&self, md: Arc<LibvlcMedia>, pos: usize) -> VlcResult<()> {
        self.list.insert_media(md, pos)
    }

    /// Removes and returns the media instance at `pos`.
    pub fn remove_index(&self, pos: usize) -> VlcResult<Arc<LibvlcMedia>> {
        self.list.remove_index(pos)
    }

    /// Returns the number of items in the locked media list.
    pub fn count(&self) -> usize {
        self.list.count()
    }

    /// Returns a retained handle to the media instance at `pos`.
    pub fn item_at_index(&self, pos: usize) -> Option<Arc<LibvlcMedia>> {
        self.list.item_at_index(pos)
    }

    /// Finds the first index matching `md` by instance identity.
    pub fn index_of_item(&self, md: &Arc<LibvlcMedia>) -> Option<usize> {
        self.list.index_of_item(md)
    }

    /// Returns `true` if the media list is read-only.
    pub fn is_readonly(&self) -> bool {
        self.list.is_readonly()
    }

    /// Returns a retained snapshot of all items in the media list.
    pub fn items_snapshot(&self) -> Vec<Arc<LibvlcMedia>> {
        self.list.items_snapshot()
    }
}

impl Drop for LibvlcMediaListGuard<'_> {
    fn drop(&mut self) {
        let _ = self.list.unlock();
    }
}

/// C-compatible type alias for `libvlc_media_list_t`.
#[allow(non_camel_case_types)]
pub type libvlc_media_list_t = LibvlcMediaList;

/// Creates an empty media list (`libvlc_media_list_new`).
pub fn libvlc_media_list_new() -> Arc<libvlc_media_list_t> {
    LibvlcMediaList::new()
}

/// Releases a media list reference created or retained via LibVLC (`libvlc_media_list_release`).
pub fn libvlc_media_list_release(p_ml: Arc<libvlc_media_list_t>) {
    drop(p_ml);
}

/// Retains a reference to a media list (`libvlc_media_list_retain`).
pub fn libvlc_media_list_retain(p_ml: &Arc<libvlc_media_list_t>) -> Arc<libvlc_media_list_t> {
    Arc::clone(p_ml)
}

/// Associates a media instance with this media list (`libvlc_media_list_set_media`).
///
/// The `libvlc_media_list_lock` should NOT be held upon entering this function.
pub fn libvlc_media_list_set_media(p_ml: &libvlc_media_list_t, p_md: Option<Arc<libvlc_media_t>>) {
    let _ = p_ml.set_media(p_md);
}

/// Gets the associated media instance with its refcount incremented (`libvlc_media_list_media`).
///
/// The `libvlc_media_list_lock` should NOT be held upon entering this function.
pub fn libvlc_media_list_media(p_ml: &libvlc_media_list_t) -> Option<Arc<libvlc_media_t>> {
    p_ml.media().ok().flatten()
}

/// Adds a media instance to the media list (`libvlc_media_list_add_media`).
///
/// Returns `0` on success, `-1` if the media list is read-only.
pub fn libvlc_media_list_add_media(
    p_ml: &libvlc_media_list_t,
    p_md: Arc<libvlc_media_t>,
) -> i32 {
    match p_ml.add_media(p_md) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Inserts a media instance into the media list at `i_pos` (`libvlc_media_list_insert_media`).
///
/// Returns `0` on success, `-1` if the media list is read-only or `i_pos` is invalid.
pub fn libvlc_media_list_insert_media(
    p_ml: &libvlc_media_list_t,
    p_md: Arc<libvlc_media_t>,
    i_pos: i32,
) -> i32 {
    let Ok(pos) = usize::try_from(i_pos) else {
        return -1;
    };
    match p_ml.insert_media(p_md, pos) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Removes the media instance at `i_pos` (`libvlc_media_list_remove_index`).
///
/// Returns `0` on success, `-1` if the list is read-only or the item was not found.
pub fn libvlc_media_list_remove_index(p_ml: &libvlc_media_list_t, i_pos: i32) -> i32 {
    let Ok(pos) = usize::try_from(i_pos) else {
        return -1;
    };
    match p_ml.remove_index(pos) {
        Ok(_) => 0,
        Err(_) => -1,
    }
}

/// Returns the number of items in the media list (`libvlc_media_list_count`).
pub fn libvlc_media_list_count(p_ml: &libvlc_media_list_t) -> i32 {
    i32::try_from(p_ml.count()).unwrap_or(i32::MAX)
}

/// Returns the retained media instance at `i_pos`, or `None` if not found (`libvlc_media_list_item_at_index`).
pub fn libvlc_media_list_item_at_index(
    p_ml: &libvlc_media_list_t,
    i_pos: i32,
) -> Option<Arc<libvlc_media_t>> {
    let pos = usize::try_from(i_pos).ok()?;
    p_ml.item_at_index(pos)
}

/// Finds the first index position of `p_md` in the media list, or `-1` if not found (`libvlc_media_list_index_of_item`).
pub fn libvlc_media_list_index_of_item(
    p_ml: &libvlc_media_list_t,
    p_md: &Arc<libvlc_media_t>,
) -> i32 {
    p_ml.index_of_item(p_md)
        .and_then(|idx| i32::try_from(idx).ok())
        .unwrap_or(-1)
}

/// Indicates whether the media list is read-only from a user point of view (`libvlc_media_list_is_readonly`).
pub fn libvlc_media_list_is_readonly(p_ml: &libvlc_media_list_t) -> bool {
    p_ml.is_readonly()
}

/// Acquires the lock on media list items (`libvlc_media_list_lock`).
pub fn libvlc_media_list_lock(p_ml: &libvlc_media_list_t) {
    let _ = p_ml.lock();
}

/// Releases the lock on media list items (`libvlc_media_list_unlock`).
pub fn libvlc_media_list_unlock(p_ml: &libvlc_media_list_t) {
    let _ = p_ml.unlock();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn test_new_retain_release_and_associated_media() {
        let ml = libvlc_media_list_new();
        assert_eq!(Arc::strong_count(&ml), 1);
        assert!(!libvlc_media_list_is_readonly(&ml));
        assert!(libvlc_media_list_media(&ml).is_none());

        let ml2 = libvlc_media_list_retain(&ml);
        assert_eq!(Arc::strong_count(&ml), 2);
        libvlc_media_list_release(ml2);
        assert_eq!(Arc::strong_count(&ml), 1);

        let mut meta = VlcMeta::new();
        meta.set("title", "Parent Playlist");
        let parent = LibvlcMedia::with_details("file:///playlist.m3u", vlc_tick_from_sec(120), meta);
        assert_eq!(Arc::strong_count(&parent), 1);

        libvlc_media_list_set_media(&ml, Some(Arc::clone(&parent)));
        assert_eq!(Arc::strong_count(&parent), 2);

        let fetched = libvlc_media_list_media(&ml).expect("associated media should exist");
        assert!(Arc::ptr_eq(&fetched, &parent));
        assert_eq!(Arc::strong_count(&parent), 3);
        drop(fetched);

        libvlc_media_list_set_media(&ml, None);
        assert!(libvlc_media_list_media(&ml).is_none());
        assert_eq!(Arc::strong_count(&parent), 1);
    }

    #[test]
    fn test_add_insert_remove_index_and_count() {
        let ml = libvlc_media_list_new();
        let m1 = LibvlcMedia::new("file:///track1.mp3");
        let m2 = LibvlcMedia::new("file:///track2.mp3");
        let m3 = LibvlcMedia::new("file:///track3.mp3");
        let m2_clone_mrl = LibvlcMedia::new("file:///track2.mp3");

        libvlc_media_list_lock(&ml);
        assert_eq!(libvlc_media_list_add_media(&ml, Arc::clone(&m1)), 0);
        assert_eq!(libvlc_media_list_add_media(&ml, Arc::clone(&m3)), 0);
        assert_eq!(libvlc_media_list_insert_media(&ml, Arc::clone(&m2), 1), 0);
        assert_eq!(libvlc_media_list_insert_media(&ml, Arc::clone(&m2), -1), -1);
        assert_eq!(libvlc_media_list_insert_media(&ml, Arc::clone(&m2), 99), -1);
        assert_eq!(libvlc_media_list_count(&ml), 3);

        // Duplicate entry: index_of_item must return the first matched position.
        assert_eq!(libvlc_media_list_add_media(&ml, Arc::clone(&m2)), 0);
        assert_eq!(libvlc_media_list_index_of_item(&ml, &m2), 1);
        // Different instance with identical MRL must not match by pointer identity.
        assert_eq!(libvlc_media_list_index_of_item(&ml, &m2_clone_mrl), -1);

        let item = libvlc_media_list_item_at_index(&ml, 1).expect("item at index 1");
        assert!(Arc::ptr_eq(&item, &m2));
        assert_eq!(item.mrl(), "file:///track2.mp3");
        drop(item);
        assert!(libvlc_media_list_item_at_index(&ml, -1).is_none());
        assert!(libvlc_media_list_item_at_index(&ml, 4).is_none());

        assert_eq!(libvlc_media_list_remove_index(&ml, 3), 0);
        assert_eq!(libvlc_media_list_remove_index(&ml, 1), 0);
        assert_eq!(libvlc_media_list_remove_index(&ml, -1), -1);
        assert_eq!(libvlc_media_list_remove_index(&ml, 10), -1);
        assert_eq!(libvlc_media_list_count(&ml), 2);
        assert_eq!(libvlc_media_list_index_of_item(&ml, &m3), 1);
        libvlc_media_list_unlock(&ml);
    }

    #[test]
    fn test_readonly_rejects_mutations() {
        let ml = LibvlcMediaList::new_readonly();
        assert!(libvlc_media_list_is_readonly(&ml));

        let m1 = LibvlcMedia::new("file:///ro.mp4");
        libvlc_media_list_lock(&ml);
        assert_eq!(libvlc_media_list_add_media(&ml, Arc::clone(&m1)), -1);
        assert_eq!(libvlc_media_list_insert_media(&ml, Arc::clone(&m1), 0), -1);
        assert_eq!(libvlc_media_list_remove_index(&ml, 0), -1);
        assert_eq!(libvlc_media_list_count(&ml), 0);
        libvlc_media_list_unlock(&ml);

        ml.set_readonly(false);
        assert!(!libvlc_media_list_is_readonly(&ml));
        assert!(ml.add_media(m1).is_ok());
        assert_eq!(ml.count(), 1);
    }

    #[test]
    fn test_lock_contract_and_raii_guard() {
        let ml = LibvlcMediaList::new();
        let m1 = LibvlcMedia::new("file:///guarded.flac");

        assert!(ml.unlock().is_err());

        {
            let guard = ml.lock_guard().expect("lock_guard should acquire lock");
            assert!(ml.is_locked());
            assert!(ml.is_locked_by_current_thread());
            // Re-locking from the same thread is rejected rather than deadlocking.
            assert!(ml.lock().is_err());
            // set_media/media reject calls while lock is held by calling thread.
            assert!(ml.set_media(Some(Arc::clone(&m1))).is_err());
            assert!(ml.media().is_err());

            assert!(guard.add_media(Arc::clone(&m1)).is_ok());
            assert_eq!(guard.count(), 1);
        }

        assert!(!ml.is_locked());
        assert!(!ml.is_locked_by_current_thread());
        assert!(ml.set_media(Some(Arc::clone(&m1))).is_ok());
        assert!(ml.media().expect("media lookup succeeds").is_some());
    }

    #[test]
    fn test_cross_thread_locking_excludes_concurrent_access() {
        let ml = libvlc_media_list_new();
        let m1 = LibvlcMedia::new("file:///worker.ogg");
        libvlc_media_list_lock(&ml);

        let worker_saw_locked = Arc::new(AtomicBool::new(false));
        let worker_acquired = Arc::new(AtomicBool::new(false));

        let ml_worker = Arc::clone(&ml);
        let saw_clone = Arc::clone(&worker_saw_locked);
        let acq_clone = Arc::clone(&worker_acquired);
        let m1_worker = Arc::clone(&m1);

        let handle = std::thread::spawn(move || {
            if !ml_worker.try_lock() {
                saw_clone.store(true, Ordering::SeqCst);
            }
            libvlc_media_list_lock(&ml_worker);
            acq_clone.store(true, Ordering::SeqCst);
            assert_eq!(libvlc_media_list_add_media(&ml_worker, m1_worker), 0);
            libvlc_media_list_unlock(&ml_worker);
        });

        while !worker_saw_locked.load(Ordering::SeqCst) {
            std::thread::yield_now();
        }
        assert!(!worker_acquired.load(Ordering::SeqCst));

        libvlc_media_list_unlock(&ml);
        handle.join().expect("worker thread should finish cleanly");

        assert!(worker_acquired.load(Ordering::SeqCst));
        assert_eq!(libvlc_media_list_count(&ml), 1);
        assert_eq!(libvlc_media_list_index_of_item(&ml, &m1), 0);
    }
}
