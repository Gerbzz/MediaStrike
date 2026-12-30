//! Port of `videolan/vlc` `modules/access/cache.h` (access cache helper).
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Default access cache entry time-to-live (`VLC_ACCESS_CACHE_TTL`, 5 seconds).
pub const VLC_ACCESS_CACHE_TTL: VlcTick = vlc_tick_from_sec(5);

/// Maximum number of entries retained simultaneously (`VLC_ACCESS_CACHE_MAX_ENTRY`).
pub const VLC_ACCESS_CACHE_MAX_ENTRY: usize = 5;

/// Type-alias for a type-erased access cache entry context.
pub type BoxedCacheContext = Box<dyn std::any::Any + Send>;

/// Type-alias for a cleanup callback invoked when a cached entry expires or is destroyed.
pub type FreeCallback<T> = Box<dyn FnOnce(T) + Send>;

/// Returns a monotonic `VlcTick` timestamp (`>= VLC_TICK_0`).
pub fn vlc_tick_now() -> VlcTick {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    let elapsed_us = ORIGIN.get_or_init(Instant::now).elapsed().as_micros();
    let ticks = i64::try_from(elapsed_us).unwrap_or(i64::MAX);
    VLC_TICK_0.saturating_add(ticks)
}

/// Cached access connection entry (`struct vlc_access_cache_entry`).
///
/// If dropped without calling [`VlcAccessCacheEntry::delete`] (or
/// [`vlc_access_cache_entry_delete`]), the optional `free_cb` is invoked with
/// the owned `context`.
pub struct VlcAccessCacheEntry<T> {
    context: Option<T>,
    pub url: String,
    pub username: Option<String>,
    pub timeout: VlcTick,
    free_cb: Option<FreeCallback<T>>,
}

impl<T: fmt::Debug> fmt::Debug for VlcAccessCacheEntry<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcAccessCacheEntry")
            .field("context", &self.context)
            .field("url", &self.url)
            .field("username", &self.username)
            .field("timeout", &self.timeout)
            .field("has_free_cb", &self.free_cb.is_some())
            .finish()
    }
}

impl<T> Drop for VlcAccessCacheEntry<T> {
    fn drop(&mut self) {
        if let Some(ctx) = self.context.take() {
            if let Some(cb) = self.free_cb.take() {
                cb(ctx);
            }
        }
    }
}

impl<T> VlcAccessCacheEntry<T> {
    /// Creates a new cache entry (`vlc_access_cache_entry_New`).
    pub fn new(
        context: T,
        url: impl Into<String>,
        username: Option<&str>,
        free_cb: Option<FreeCallback<T>>,
    ) -> Self {
        Self {
            context: Some(context),
            url: url.into(),
            username: username.map(str::to_owned),
            timeout: VLC_TICK_INVALID,
            free_cb,
        }
    }

    /// Creates a new SMB cache entry (`vlc_access_cache_entry_NewSmb`).
    pub fn new_smb(
        context: T,
        server: &str,
        share: &str,
        username: Option<&str>,
        free_cb: Option<FreeCallback<T>>,
    ) -> Self {
        let url = vlc_access_cache_entry_create_smb_url(server, share);
        Self::new(context, url, username, free_cb)
    }

    /// Returns a shared reference to the entry's context if still present.
    pub fn context(&self) -> Option<&T> {
        self.context.as_ref()
    }

    /// Returns a mutable reference to the entry's context if still present.
    pub fn context_mut(&mut self) -> Option<&mut T> {
        self.context.as_mut()
    }

    /// Deletes the cache entry without firing `free_cb`, returning the owned
    /// context (`vlc_access_cache_entry_Delete`).
    pub fn delete(mut self) -> Option<T> {
        self.free_cb = None;
        self.context.take()
    }

    /// Explicitly expires and drops the entry, firing `free_cb` if registered.
    pub fn expire(self) {
        drop(self);
    }
}

#[derive(Debug)]
struct VlcAccessCacheInner<T> {
    running: bool,
    entries: VecDeque<VlcAccessCacheEntry<T>>,
}

impl<T> VlcAccessCacheInner<T> {
    const fn new() -> Self {
        Self {
            running: true,
            entries: VecDeque::new(),
        }
    }

    fn take_expired(&mut self, now: VlcTick, out: &mut Vec<VlcAccessCacheEntry<T>>) {
        let mut i = 0;
        while i < self.entries.len() {
            let timeout = self.entries[i].timeout;
            if timeout == VLC_TICK_INVALID || timeout <= now {
                if let Some(removed) = self.entries.remove(i) {
                    out.push(removed);
                }
            } else {
                i += 1;
            }
        }
    }
}

/// Thread-safe access connection cache (`struct vlc_access_cache`).
///
/// Mirrors `VLC_ACCESS_CACHE_INITIALIZER` via [`VlcAccessCache::new`] (a
/// `const fn` suitable for `static` items) and cleans up remaining entries on
/// [`VlcAccessCache::destroy`] or [`Drop`].
pub struct VlcAccessCache<T> {
    inner: Mutex<VlcAccessCacheInner<T>>,
    cond: Condvar,
}

impl<T: fmt::Debug> fmt::Debug for VlcAccessCache<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        f.debug_struct("VlcAccessCache")
            .field("running", &guard.running)
            .field("len", &guard.entries.len())
            .finish()
    }
}

impl<T> Default for VlcAccessCache<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for VlcAccessCache<T> {
    fn drop(&mut self) {
        self.destroy();
    }
}

impl<T> VlcAccessCache<T> {
    /// Creates an empty, initialized cache (`VLC_ACCESS_CACHE_INITIALIZER`).
    pub const fn new() -> Self {
        Self {
            inner: Mutex::new(VlcAccessCacheInner::new()),
            cond: Condvar::new(),
        }
    }

    /// Returns the number of currently cached entries (including any not yet purged).
    pub fn len(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .entries
            .len()
    }

    /// Returns `true` if the cache currently holds no entries.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns whether the cache is still active (not destroyed).
    pub fn is_running(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .running
    }

    /// Purges all entries whose timeout has elapsed at `now`, invoking their
    /// `free_cb` outside the cache mutex. Returns the number of purged entries.
    pub fn purge_expired_at(&self, now: VlcTick) -> usize {
        let mut evicted = Vec::new();
        {
            let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            guard.take_expired(now, &mut evicted);
            if !evicted.is_empty() {
                self.cond.notify_all();
            }
        }
        let count = evicted.len();
        drop(evicted);
        count
    }

    /// Adds an entry to the cache using the current monotonic tick
    /// (`vlc_access_cache_AddEntry`).
    pub fn add_entry(&self, entry: VlcAccessCacheEntry<T>) {
        self.add_entry_at(entry, vlc_tick_now());
    }

    /// Adds an entry to the cache using an explicit timestamp `now`.
    pub fn add_entry_at(&self, mut entry: VlcAccessCacheEntry<T>, now: VlcTick) {
        let mut evicted = Vec::new();
        let mut rejected: Option<VlcAccessCacheEntry<T>> = None;

        {
            let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            if !guard.running {
                rejected = Some(entry);
            } else {
                guard.take_expired(now, &mut evicted);

                while guard.entries.len() >= VLC_ACCESS_CACHE_MAX_ENTRY {
                    if let Some(oldest) = guard.entries.pop_front() {
                        evicted.push(oldest);
                    }
                }

                entry.timeout = now.saturating_add(VLC_ACCESS_CACHE_TTL);
                guard.entries.push_back(entry);
                self.cond.notify_all();
            }
        }

        // Invoke free_cb callbacks strictly outside the lock.
        drop(rejected);
        drop(evicted);
    }

    /// Looks up and removes a matching entry using the current monotonic tick
    /// (`vlc_access_cache_GetEntry`).
    pub fn get_entry(&self, url: &str, username: Option<&str>) -> Option<VlcAccessCacheEntry<T>> {
        self.get_entry_at(url, username, vlc_tick_now())
    }

    /// Looks up and removes a matching entry at explicit timestamp `now`.
    pub fn get_entry_at(
        &self,
        url: &str,
        username: Option<&str>,
        now: VlcTick,
    ) -> Option<VlcAccessCacheEntry<T>> {
        let mut evicted = Vec::new();
        let mut found = None;

        {
            let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            guard.take_expired(now, &mut evicted);

            if guard.running {
                if let Some(pos) = guard
                    .entries
                    .iter()
                    .position(|it| it.url == url && it.username.as_deref() == username)
                {
                    found = guard.entries.remove(pos);
                    self.cond.notify_all();
                }
            }
        }

        drop(evicted);
        found
    }

    /// Looks up and removes an SMB entry using the current monotonic tick
    /// (`vlc_access_cache_GetSmbEntry`).
    pub fn get_smb_entry(
        &self,
        server: &str,
        share: &str,
        username: Option<&str>,
    ) -> Option<VlcAccessCacheEntry<T>> {
        let url = vlc_access_cache_entry_create_smb_url(server, share);
        self.get_entry(&url, username)
    }

    /// Looks up and removes an SMB entry at explicit timestamp `now`.
    pub fn get_smb_entry_at(
        &self,
        server: &str,
        share: &str,
        username: Option<&str>,
        now: VlcTick,
    ) -> Option<VlcAccessCacheEntry<T>> {
        let url = vlc_access_cache_entry_create_smb_url(server, share);
        self.get_entry_at(&url, username, now)
    }

    /// Destroys the cache, draining all remaining entries and firing their
    /// `free_cb` callbacks outside the lock (`vlc_access_cache_Destroy`).
    pub fn destroy(&self) {
        let drained: Vec<VlcAccessCacheEntry<T>> = {
            let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            guard.running = false;
            self.cond.notify_all();
            guard.entries.drain(..).collect()
        };
        drop(drained);
    }
}

/// Formats an SMB URL (`vlc_access_cache_entry_CreateSmbUrl`).
pub fn vlc_access_cache_entry_create_smb_url(server: &str, share: &str) -> String {
    format!("smb://{server}/{share}")
}

/// Creates a new cache entry (`vlc_access_cache_entry_New`).
pub fn vlc_access_cache_entry_new<T>(
    context: T,
    url: impl Into<String>,
    username: Option<&str>,
    free_cb: Option<FreeCallback<T>>,
) -> VlcAccessCacheEntry<T> {
    VlcAccessCacheEntry::new(context, url, username, free_cb)
}

/// Creates a new SMB cache entry (`vlc_access_cache_entry_NewSmb`).
pub fn vlc_access_cache_entry_new_smb<T>(
    context: T,
    server: &str,
    share: &str,
    username: Option<&str>,
    free_cb: Option<FreeCallback<T>>,
) -> VlcAccessCacheEntry<T> {
    VlcAccessCacheEntry::new_smb(context, server, share, username, free_cb)
}

/// Deletes a cache entry without firing its `free_cb` (`vlc_access_cache_entry_Delete`).
pub fn vlc_access_cache_entry_delete<T>(entry: VlcAccessCacheEntry<T>) -> Option<T> {
    entry.delete()
}

/// Adds an entry to the cache (`vlc_access_cache_AddEntry`).
pub fn vlc_access_cache_add_entry<T>(cache: &VlcAccessCache<T>, entry: VlcAccessCacheEntry<T>) {
    cache.add_entry(entry);
}

/// Retrieves and removes a matching entry from the cache (`vlc_access_cache_GetEntry`).
pub fn vlc_access_cache_get_entry<T>(
    cache: &VlcAccessCache<T>,
    url: &str,
    username: Option<&str>,
) -> Option<VlcAccessCacheEntry<T>> {
    cache.get_entry(url, username)
}

/// Retrieves and removes a matching SMB entry from the cache (`vlc_access_cache_GetSmbEntry`).
pub fn vlc_access_cache_get_smb_entry<T>(
    cache: &VlcAccessCache<T>,
    server: &str,
    share: &str,
    username: Option<&str>,
) -> Option<VlcAccessCacheEntry<T>> {
    cache.get_smb_entry(server, share, username)
}

/// Destroys a cache and frees all remaining entries (`vlc_access_cache_Destroy`).
pub fn vlc_access_cache_destroy<T>(cache: &VlcAccessCache<T>) {
    cache.destroy();
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn smb_url_and_entry_delete_skips_free_cb() {
        assert_eq!(
            vlc_access_cache_entry_create_smb_url("nas.local", "media"),
            "smb://nas.local/media"
        );

        let freed = Arc::new(AtomicUsize::new(0));
        let freed_clone = Arc::clone(&freed);

        let cache = VlcAccessCache::new();
        let entry = vlc_access_cache_entry_new_smb(
            42_u32,
            "nas.local",
            "media",
            Some("alice"),
            Some(Box::new(move |_| {
                freed_clone.fetch_add(1, Ordering::SeqCst);
            })),
        );

        let t0 = VLC_TICK_0 + vlc_tick_from_sec(10);
        cache.add_entry_at(entry, t0);
        assert_eq!(cache.len(), 1);

        // Wrong username must not match.
        assert!(
            cache
                .get_smb_entry_at("nas.local", "media", Some("bob"), t0 + 100)
                .is_none()
        );
        assert!(
            cache
                .get_smb_entry_at("nas.local", "media", None, t0 + 100)
                .is_none()
        );

        // Matching entry is removed and delete() retrieves context without invoking free_cb.
        let hit = cache
            .get_smb_entry_at("nas.local", "media", Some("alice"), t0 + 100)
            .expect("matching SMB entry should be found");
        assert_eq!(vlc_access_cache_entry_delete(hit), Some(42));
        assert_eq!(freed.load(Ordering::SeqCst), 0);
        assert!(cache.is_empty());
    }

    #[test]
    fn ttl_expiration_and_max_entry_eviction_fire_free_cb() {
        let freed = Arc::new(AtomicUsize::new(0));
        let cache = VlcAccessCache::new();
        let t0 = VLC_TICK_0;

        // Fill beyond VLC_ACCESS_CACHE_MAX_ENTRY to trigger oldest eviction.
        for i in 0..=VLC_ACCESS_CACHE_MAX_ENTRY {
            let f = Arc::clone(&freed);
            let e = vlc_access_cache_entry_new(
                i,
                format!("smb://srv/share{i}"),
                None,
                Some(Box::new(move |_| {
                    f.fetch_add(1, Ordering::SeqCst);
                })),
            );
            cache.add_entry_at(e, t0 + i as VlcTick);
        }

        assert_eq!(cache.len(), VLC_ACCESS_CACHE_MAX_ENTRY);
        assert_eq!(freed.load(Ordering::SeqCst), 1);
        assert!(cache.get_entry_at("smb://srv/share0", None, t0 + 10).is_none());

        // Advance past TTL: remaining entries expire and invoke free_cb.
        let expired_at = t0 + (VLC_ACCESS_CACHE_MAX_ENTRY as VlcTick) + VLC_ACCESS_CACHE_TTL;
        assert_eq!(
            cache.purge_expired_at(expired_at),
            VLC_ACCESS_CACHE_MAX_ENTRY
        );
        assert!(cache.is_empty());
        assert_eq!(
            freed.load(Ordering::SeqCst),
            VLC_ACCESS_CACHE_MAX_ENTRY + 1
        );
    }

    #[test]
    fn destroy_drains_entries_and_rejects_subsequent_adds() {
        let freed = Arc::new(AtomicUsize::new(0));
        let cache = VlcAccessCache::new();
        let t0 = VLC_TICK_0 + vlc_tick_from_sec(1);

        let f1 = Arc::clone(&freed);
        cache.add_entry_at(
            vlc_access_cache_entry_new(
                "ctx1",
                "http://example.org/a",
                None,
                Some(Box::new(move |_| {
                    f1.fetch_add(1, Ordering::SeqCst);
                })),
            ),
            t0,
        );

        vlc_access_cache_destroy(&cache);
        assert!(!cache.is_running());
        assert!(cache.is_empty());
        assert_eq!(freed.load(Ordering::SeqCst), 1);

        // Adding after destroy immediately frees the entry instead of storing it.
        let f2 = Arc::clone(&freed);
        cache.add_entry_at(
            vlc_access_cache_entry_new(
                "ctx2",
                "http://example.org/b",
                None,
                Some(Box::new(move |_| {
                    f2.fetch_add(1, Ordering::SeqCst);
                })),
            ),
            t0 + 1,
        );
        assert!(cache.is_empty());
        assert_eq!(freed.load(Ordering::SeqCst), 2);
    }
}
