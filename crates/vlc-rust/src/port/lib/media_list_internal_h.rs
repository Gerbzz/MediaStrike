//! Pure-Rust port of `videolan/vlc` `lib/media_list_internal.h`.
//!
//! Upstream provenance:
//! - File: `lib/media_list_internal.h` ("Definition of opaque structures for libvlc exported API;
//!   Also contains some internal utility functions")
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   / compatible with `GPL-2.0-or-later`

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Atomic reference counter mirroring VLC's `vlc_atomic_rc_t`.
#[derive(Debug)]
pub struct VlcAtomicRc {
    count: AtomicUsize,
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAtomicRc {
    /// Initializes the reference counter to `1` (`vlc_atomic_rc_init`).
    pub const fn new() -> Self {
        Self {
            count: AtomicUsize::new(1),
        }
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
    }

    /// Decrements the reference count (`vlc_atomic_rc_dec`).
    ///
    /// Returns `true` if the count transitioned from `1` to `0` (the caller holds
    /// the last reference and should release owned resources).
    pub fn dec(&self) -> bool {
        let mut current = self.count.load(Ordering::Acquire);
        loop {
            if current == 0 {
                return false;
            }
            match self.count.compare_exchange_weak(
                current,
                current - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return current == 1,
                Err(actual) => current = actual,
            }
        }
    }

    /// Returns the current reference count.
    pub fn get(&self) -> usize {
        self.count.load(Ordering::Acquire)
    }
}

/// Opaque media descriptor handle corresponding to `libvlc_media_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibvlcMedia {
    /// Media resource locator (MRL / URI), if any.
    pub mrl: String,
    /// Associated metadata map (`vlc_meta_t`).
    pub meta: VlcMeta,
    /// Known media duration (`VLC_TICK_INVALID` when unknown).
    pub duration: VlcTick,
    /// Whether this media item has been parsed.
    pub parsed: bool,
}

impl Default for LibvlcMedia {
    fn default() -> Self {
        Self {
            mrl: String::new(),
            meta: VlcMeta::new(),
            duration: VLC_TICK_INVALID,
            parsed: false,
        }
    }
}

impl LibvlcMedia {
    /// Creates a new media descriptor for the given MRL.
    pub fn new(mrl: impl Into<String>) -> Self {
        Self {
            mrl: mrl.into(),
            ..Self::default()
        }
    }
}

/// C-name type alias for `libvlc_media_t`.
#[allow(non_camel_case_types)]
pub type libvlc_media_t = LibvlcMedia;

/// Internal representation of a LibVLC media list (`struct libvlc_media_list_t`).
#[derive(Debug)]
pub struct LibvlcMediaList {
    /// Object mutex (`vlc_mutex_t object_lock`).
    pub object_lock: Mutex<()>,
    /// Atomic reference count (`vlc_atomic_rc_t rc`).
    pub rc: VlcAtomicRc,
    /// The media from which the media list comes, if any (`p_md`).
    pub p_md: Option<Arc<LibvlcMedia>>,
    /// Internal media set from `media.c`, taking precedence over `p_md` (`p_internal_md`).
    pub p_internal_md: Option<Arc<LibvlcMedia>>,
    /// Ordered collection of media items (`vlc_array_t items`).
    pub items: Vec<Arc<LibvlcMedia>>,
    /// Indicates whether this media list is read-only from a user point of view (`b_read_only`).
    pub b_read_only: bool,
}

/// C-name type alias for `struct libvlc_media_list_t`.
#[allow(non_camel_case_types)]
pub type libvlc_media_list_t = LibvlcMediaList;

impl Default for LibvlcMediaList {
    fn default() -> Self {
        Self::new()
    }
}

impl LibvlcMediaList {
    /// Creates a new writable, empty media list with `rc = 1`.
    pub fn new() -> Self {
        Self {
            object_lock: Mutex::new(()),
            rc: VlcAtomicRc::new(),
            p_md: None,
            p_internal_md: None,
            items: Vec::new(),
            b_read_only: false,
        }
    }

    /// Acquires the list's `object_lock`.
    pub fn lock(&self) -> VlcResult<MutexGuard<'_, ()>> {
        self.object_lock
            .lock()
            .map_err(|_| VlcError::Generic("media list object_lock poisoned".to_string()))
    }

    /// Returns `true` if user-side mutations are allowed (`!self.b_read_only`).
    pub const fn is_writable(&self) -> bool {
        !self.b_read_only
    }

    /// Returns the number of items currently in the list.
    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Returns the effective parent/backing media (`p_internal_md` if set, otherwise `p_md`).
    pub fn effective_media(&self) -> Option<&Arc<LibvlcMedia>> {
        self.p_internal_md.as_ref().or(self.p_md.as_ref())
    }

    /// Clears all items from the media list, releasing their references.
    pub fn internal_clear(&mut self) {
        libvlc_media_list_internal_clear(self);
    }

    /// Appends a media item to the media list regardless of `b_read_only`.
    pub fn internal_add_media(&mut self, media: Arc<LibvlcMedia>) {
        libvlc_media_list_internal_add_media(self, media);
    }

    /// Inserts a media item at `index` regardless of `b_read_only`.
    pub fn internal_insert_media(
        &mut self,
        media: Arc<LibvlcMedia>,
        index: i32,
    ) -> VlcResult<()> {
        libvlc_media_list_internal_insert_media(self, media, index)
    }

    /// Removes the media item at `index` regardless of `b_read_only`.
    pub fn internal_remove_index(&mut self, index: i32) -> VlcResult<()> {
        libvlc_media_list_internal_remove_index(self, index)
    }
}

/// Clears all items from `p_mlist`, releasing each held media reference.
///
/// Mirrors `void libvlc_media_list_internal_clear( libvlc_media_list_t *p_mlist )`.
pub fn libvlc_media_list_internal_clear(p_mlist: &mut LibvlcMediaList) {
    p_mlist.items.clear();
}

/// Retains and appends `p_md` to `p_mlist` without checking `b_read_only`.
///
/// Mirrors `void libvlc_media_list_internal_add_media( libvlc_media_list_t *p_mlist, libvlc_media_t *p_md )`.
pub fn libvlc_media_list_internal_add_media(
    p_mlist: &mut LibvlcMediaList,
    p_md: Arc<LibvlcMedia>,
) {
    p_mlist.items.push(p_md);
}

/// Retains and inserts `p_md` into `p_mlist` at `index` without checking `b_read_only`.
///
/// Returns `Err(VlcError::InvalidArg(_))` if `index` is negative or greater than `items.len()`.
///
/// Mirrors `void libvlc_media_list_internal_insert_media( libvlc_media_list_t *p_mlist, libvlc_media_t *p_md, int index )`.
pub fn libvlc_media_list_internal_insert_media(
    p_mlist: &mut LibvlcMediaList,
    p_md: Arc<LibvlcMedia>,
    index: i32,
) -> VlcResult<()> {
    if index < 0 {
        return Err(VlcError::InvalidArg(format!(
            "negative media list insert index: {index}"
        )));
    }
    let idx = index as usize;
    if idx > p_mlist.items.len() {
        return Err(VlcError::InvalidArg(format!(
            "media list insert index {idx} out of bounds (len {})",
            p_mlist.items.len()
        )));
    }
    p_mlist.items.insert(idx, p_md);
    Ok(())
}

/// Removes and releases the media item at `index` in `p_mlist` without checking `b_read_only`.
///
/// Returns `Ok(())` on success (equivalent to `0` in C) or `Err(VlcError::InvalidArg(_))`
/// when `index` is negative or out of bounds (equivalent to `-1` in C).
///
/// Mirrors `int libvlc_media_list_internal_remove_index( libvlc_media_list_t *p_mlist, int index )`.
pub fn libvlc_media_list_internal_remove_index(
    p_mlist: &mut LibvlcMediaList,
    index: i32,
) -> VlcResult<()> {
    if index < 0 {
        return Err(VlcError::InvalidArg(format!(
            "negative media list remove index: {index}"
        )));
    }
    let idx = index as usize;
    if idx >= p_mlist.items.len() {
        return Err(VlcError::InvalidArg(format!(
            "media list remove index {idx} out of bounds (len {})",
            p_mlist.items.len()
        )));
    }
    let _removed = p_mlist.items.remove(idx);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_list_defaults_and_atomic_rc() {
        let mlist = LibvlcMediaList::new();
        assert!(mlist.items.is_empty());
        assert_eq!(mlist.count(), 0);
        assert!(!mlist.b_read_only);
        assert!(mlist.is_writable());
        assert!(mlist.p_md.is_none());
        assert!(mlist.p_internal_md.is_none());
        assert!(mlist.effective_media().is_none());

        assert_eq!(mlist.rc.get(), 1);
        mlist.rc.inc();
        assert_eq!(mlist.rc.get(), 2);
        assert!(!mlist.rc.dec());
        assert_eq!(mlist.rc.get(), 1);
        assert!(mlist.rc.dec());
        assert_eq!(mlist.rc.get(), 0);
        assert!(!mlist.rc.dec());

        let _guard = mlist.lock().expect("lock should succeed");
    }

    #[test]
    fn internal_add_insert_and_clear() {
        let mut mlist = LibvlcMediaList::new();
        let m1 = Arc::new(LibvlcMedia::new("file:///a.mkv"));
        let m2 = Arc::new(LibvlcMedia::new("file:///b.mkv"));
        let m3 = Arc::new(LibvlcMedia::new("file:///c.mkv"));

        libvlc_media_list_internal_add_media(&mut mlist, Arc::clone(&m1));
        libvlc_media_list_internal_add_media(&mut mlist, Arc::clone(&m3));
        libvlc_media_list_internal_insert_media(&mut mlist, Arc::clone(&m2), 1)
            .expect("middle insert should succeed");

        assert_eq!(mlist.count(), 3);
        assert_eq!(mlist.items[0].mrl, "file:///a.mkv");
        assert_eq!(mlist.items[1].mrl, "file:///b.mkv");
        assert_eq!(mlist.items[2].mrl, "file:///c.mkv");
        assert_eq!(Arc::strong_count(&m1), 2);
        assert_eq!(Arc::strong_count(&m2), 2);
        assert_eq!(Arc::strong_count(&m3), 2);

        // Out-of-bounds inserts fail cleanly without mutating the list.
        assert!(matches!(
            libvlc_media_list_internal_insert_media(&mut mlist, Arc::clone(&m1), -1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            libvlc_media_list_internal_insert_media(&mut mlist, Arc::clone(&m1), 4),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(mlist.count(), 3);

        libvlc_media_list_internal_clear(&mut mlist);
        assert_eq!(mlist.count(), 0);
        assert_eq!(Arc::strong_count(&m1), 1);
        assert_eq!(Arc::strong_count(&m2), 1);
        assert_eq!(Arc::strong_count(&m3), 1);
    }

    #[test]
    fn internal_remove_index_and_bounds() {
        let mut mlist = LibvlcMediaList::new();
        let m1 = Arc::new(LibvlcMedia::new("file:///first.mp4"));
        let m2 = Arc::new(LibvlcMedia::new("file:///second.mp4"));
        let m3 = Arc::new(LibvlcMedia::new("file:///third.mp4"));

        mlist.internal_add_media(Arc::clone(&m1));
        mlist.internal_add_media(Arc::clone(&m2));
        mlist.internal_add_media(Arc::clone(&m3));

        libvlc_media_list_internal_remove_index(&mut mlist, 1)
            .expect("valid removal should succeed");
        assert_eq!(mlist.count(), 2);
        assert_eq!(Arc::strong_count(&m2), 1);
        assert_eq!(mlist.items[0].mrl, "file:///first.mp4");
        assert_eq!(mlist.items[1].mrl, "file:///third.mp4");

        assert!(matches!(
            libvlc_media_list_internal_remove_index(&mut mlist, -1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            libvlc_media_list_internal_remove_index(&mut mlist, 2),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(mlist.count(), 2);
    }

    #[test]
    fn readonly_internal_mutation_and_media_precedence() {
        let mut mlist = LibvlcMediaList::new();
        mlist.b_read_only = true;
        assert!(!mlist.is_writable());

        let parent = Arc::new(LibvlcMedia::new("file:///parent.m3u"));
        let internal = Arc::new(LibvlcMedia::new("file:///internal.m3u"));
        let item = Arc::new(LibvlcMedia::new("file:///track01.flac"));

        mlist.p_md = Some(Arc::clone(&parent));
        assert_eq!(
            mlist.effective_media().map(|m| m.mrl.as_str()),
            Some("file:///parent.m3u")
        );

        mlist.p_internal_md = Some(Arc::clone(&internal));
        assert_eq!(
            mlist.effective_media().map(|m| m.mrl.as_str()),
            Some("file:///internal.m3u")
        );

        // Internal helpers still mutate read-only lists (e.g. subitem population).
        libvlc_media_list_internal_add_media(&mut mlist, item);
        assert_eq!(mlist.count(), 1);
        mlist.internal_clear();
        assert_eq!(mlist.count(), 0);
    }
}
