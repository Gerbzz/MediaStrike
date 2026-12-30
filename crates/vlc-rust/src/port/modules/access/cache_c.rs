//! Pure-Rust port of `videolan/vlc` `modules/access/cache.c` (and its companion
//! definitions in `modules/access/cache.h`): thread-safe timed access context cache.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/access/cache.c`)
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, Once, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Default time-to-live for cached access entries (`VLC_ACCESS_CACHE_TTL = 5s`).
pub const VLC_ACCESS_CACHE_TTL: VlcTick = vlc_tick_from_sec(5);

/// Maximum number of concurrent entries kept in [`VlcAccessCache`] before the
/// oldest entry is scheduled for immediate eviction (`VLC_ACCESS_CACHE_MAX_ENTRY`).
pub const VLC_ACCESS_CACHE_MAX_ENTRY: usize = 5;

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic microsecond [`VlcTick`] (`>= VLC_TICK_0`), matching `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed = epoch.elapsed();
    let secs_us = i64::try_from(elapsed.as_secs())
        .unwrap_or(i64::MAX / CLOCK_FREQ)
        .saturating_mul(CLOCK_FREQ);
    let sub_us = i64::from(elapsed.subsec_micros());
    VLC_TICK_0.saturating_add(secs_us).saturating_add(sub_us)
}

/// Cached access session entry (`struct vlc_access_cache_entry`).
pub struct VlcAccessCacheEntry<T: Send + 'static> {
    context: Option<T>,
    url: String,
    username: Option<String>,
    timeout: VlcTick,
    free_cb: Option<Box<dyn FnOnce(T) + Send>>,
}

impl<T: Send + 'static> VlcAccessCacheEntry<T> {
    /// Creates a new access cache entry (`vlc_access_cache_entry_New`).
    ///
    /// `free_cb` is invoked with `context` if the entry expires, is evicted on
    /// capacity overflow, or remains in the cache when [`VlcAccessCache::destroy`] runs.
    pub fn new<F>(
        context: T,
        url: impl Into<String>,
        username: Option<&str>,
        free_cb: F,
    ) -> Self
    where
        F: FnOnce(T) + Send + 'static,
    {
        Self {
            context: Some(context),
            url: url.into(),
            username: username.map(str::to_owned),
            timeout: VLC_TICK_INVALID,
            free_cb: Some(Box::new(free_cb)),
        }
    }

    /// Formats a canonical SMB URL (`vlc_access_cache_entry_CreateSmbUrl`).
    pub fn create_smb_url(server: &str, share: &str) -> String {
        format!("smb://{server}/{share}")
    }

    /// Creates a new SMB access cache entry (`vlc_access_cache_entry_NewSmb`).
    pub fn new_smb<F>(
        context: T,
        server: &str,
        share: &str,
        username: Option<&str>,
        free_cb: F,
    ) -> Self
    where
        F: FnOnce(T) + Send + 'static,
    {
        let url = Self::create_smb_url(server, share);
        Self::new(context, url, username, free_cb)
    }

    /// Returns the entry URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the optional entry username.
    pub fn username(&self) -> Option<&str> {
        self.username.as_deref()
    }

    /// Returns the expiration tick (`VLC_TICK_INVALID` when unset or marked for
    /// immediate eviction).
    pub fn timeout(&self) -> VlcTick {
        self.timeout
    }

    /// Borrows the stored context.
    pub fn context(&self) -> &T {
        self.context
            .as_ref()
            .expect("access cache entry context already consumed")
    }

    /// Mutably borrows the stored context.
    pub fn context_mut(&mut self) -> &mut T {
        self.context
            .as_mut()
            .expect("access cache entry context already consumed")
    }

    /// Extracts the stored context and deletes the entry **without** firing `free_cb`.
    pub fn into_context(mut self) -> T {
        self.free_cb = None;
        self.context
            .take()
            .expect("access cache entry context already consumed")
    }

    /// Deletes the entry **without** firing `free_cb` (`vlc_access_cache_entry_Delete`).
    pub fn delete(mut self) {
        self.free_cb = None;
        self.context = None;
    }

    /// Invokes `free_cb(context)` and consumes the entry.
    pub fn expire(mut self) {
        if let (Some(ctx), Some(cb)) = (self.context.take(), self.free_cb.take()) {
            cb(ctx);
        }
    }
}

struct CacheInner<T: Send + 'static> {
    running: bool,
    destroyed: bool,
    entries: VecDeque<VlcAccessCacheEntry<T>>,
}

struct CacheShared<T: Send + 'static> {
    inner: Mutex<CacheInner<T>>,
    cond: Condvar,
    ttl: VlcTick,
}

/// Thread-safe, TTL-evicting access session cache (`struct vlc_access_cache`).
///
/// Mirrors `VLC_ACCESS_CACHE_CAN_REGISTER` semantics: the background reaper
/// thread (`"vlc-axs-cache"`) is started lazily once on first [`Self::add_entry`]
/// or [`Self::get_entry`] and joined cleanly on [`Self::destroy`] (and [`Drop`]).
pub struct VlcAccessCache<T: Send + 'static> {
    shared: Arc<CacheShared<T>>,
    init_once: Once,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl<T: Send + 'static> Default for VlcAccessCache<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Send + 'static> VlcAccessCache<T> {
    /// Creates an empty, unstarted access cache with [`VLC_ACCESS_CACHE_TTL`].
    pub fn new() -> Self {
        Self::with_ttl(VLC_ACCESS_CACHE_TTL)
    }

    /// Creates an empty, unstarted access cache with a custom TTL in [`VlcTick`]s.
    pub fn with_ttl(ttl: VlcTick) -> Self {
        Self {
            shared: Arc::new(CacheShared {
                inner: Mutex::new(CacheInner {
                    running: false,
                    destroyed: false,
                    entries: VecDeque::new(),
                }),
                cond: Condvar::new(),
                ttl,
            }),
            init_once: Once::new(),
            thread: Mutex::new(None),
        }
    }

    /// Returns the configured entry TTL.
    pub fn ttl(&self) -> VlcTick {
        self.shared.ttl
    }

    /// Returns the number of currently queued entries.
    pub fn len(&self) -> usize {
        let guard = lock_unpoison(&self.shared.inner);
        guard.entries.len()
    }

    /// Returns `true` if no entries are currently cached.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns `true` if the background reaper thread is active.
    pub fn is_running(&self) -> bool {
        let guard = lock_unpoison(&self.shared.inner);
        guard.running
    }

    fn init_once(&self) {
        self.init_once.call_once(|| {
            let mut guard = lock_unpoison(&self.shared.inner);
            if guard.destroyed {
                return;
            }
            guard.running = true;

            let shared = Arc::clone(&self.shared);
            let spawned = thread::Builder::new()
                .name("vlc-axs-cache".to_string())
                .spawn(move || vlc_access_cache_thread(shared));

            match spawned {
                Ok(handle) => {
                    let mut thread_slot = lock_unpoison(&self.thread);
                    *thread_slot = Some(handle);
                }
                Err(_) => {
                    guard.running = false;
                }
            }
        });
    }

    /// Adds an entry to the cache (`vlc_access_cache_AddEntry`).
    ///
    /// If the cache is not running (e.g. already destroyed or reaper thread failed
    /// to start), `entry` is immediately freed via its `free_cb` without being queued.
    /// If the cache already holds [`VLC_ACCESS_CACHE_MAX_ENTRY`] entries, the
    /// oldest entry's timeout is cleared so the reaper thread evicts it immediately.
    pub fn add_entry(&self, mut entry: VlcAccessCacheEntry<T>) {
        self.init_once();

        let mut guard = lock_unpoison(&self.shared.inner);
        if !guard.running {
            drop(guard);
            entry.expire();
            return;
        }

        if guard.entries.len() >= VLC_ACCESS_CACHE_MAX_ENTRY {
            if let Some(oldest) = guard.entries.front_mut() {
                oldest.timeout = VLC_TICK_INVALID;
            }
        }

        let deadline = vlc_tick_now().saturating_add(self.shared.ttl).max(VLC_TICK_0);
        entry.timeout = deadline;
        guard.entries.push_back(entry);

        self.shared.cond.notify_one();
    }

    /// Looks up and removes the first entry matching `(url, username)`
    /// (`vlc_access_cache_GetEntry`).
    pub fn get_entry(
        &self,
        url: &str,
        username: Option<&str>,
    ) -> Option<VlcAccessCacheEntry<T>> {
        self.init_once();

        let mut guard = lock_unpoison(&self.shared.inner);
        let idx = guard
            .entries
            .iter()
            .position(|it| it.url == url && it.username.as_deref() == username)?;

        let entry = guard.entries.remove(idx);
        self.shared.cond.notify_one();
        entry
    }

    /// Looks up and removes an SMB entry matching `(server, share, username)`
    /// (`vlc_access_cache_GetSmbEntry`).
    pub fn get_smb_entry(
        &self,
        server: &str,
        share: &str,
        username: Option<&str>,
    ) -> Option<VlcAccessCacheEntry<T>> {
        let url = VlcAccessCacheEntry::<T>::create_smb_url(server, share);
        self.get_entry(&url, username)
    }

    /// Stops the background reaper thread, joins it, and fires `free_cb` on
    /// every remaining cached entry (`vlc_access_cache_Destroy`).
    ///
    /// Calling `destroy` multiple times is safe and idempotent.
    pub fn destroy(&self) {
        {
            let mut guard = lock_unpoison(&self.shared.inner);
            guard.destroyed = true;
            if guard.running {
                guard.running = false;
                self.shared.cond.notify_one();
            }
        }

        let handle = {
            let mut thread_slot = lock_unpoison(&self.thread);
            thread_slot.take()
        };
        if let Some(handle) = handle {
            let _ = handle.join();
        }

        let remaining: Vec<VlcAccessCacheEntry<T>> = {
            let mut guard = lock_unpoison(&self.shared.inner);
            guard.entries.drain(..).collect()
        };
        for entry in remaining {
            entry.expire();
        }
    }
}

impl<T: Send + 'static> Drop for VlcAccessCache<T> {
    fn drop(&mut self) {
        self.destroy();
    }
}

fn lock_unpoison<M>(mutex: &Mutex<M>) -> std::sync::MutexGuard<'_, M> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn vlc_access_cache_thread<T: Send + 'static>(shared: Arc<CacheShared<T>>) {
    let mut guard = lock_unpoison(&shared.inner);

    while guard.running {
        if let Some(front) = guard.entries.front() {
            let timeout = front.timeout;
            let now = vlc_tick_now();

            if timeout == VLC_TICK_INVALID || now >= timeout {
                if let Some(entry) = guard.entries.pop_front() {
                    drop(guard);
                    entry.expire();
                    guard = lock_unpoison(&shared.inner);
                }
                continue;
            }

            let wait_us = u64::try_from(timeout - now).unwrap_or(0);
            let wait_dur = Duration::from_micros(wait_us);
            let (next_guard, wait_res) = match shared.cond.wait_timeout(guard, wait_dur) {
                Ok(pair) => pair,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard = next_guard;

            if !guard.running {
                break;
            }

            if wait_res.timed_out() {
                let expired = guard.entries.front().is_some_and(|e| {
                    e.timeout == VLC_TICK_INVALID || vlc_tick_now() >= e.timeout
                });
                if expired {
                    if let Some(entry) = guard.entries.pop_front() {
                        drop(guard);
                        entry.expire();
                        guard = lock_unpoison(&shared.inner);
                    }
                }
            }
        } else {
            guard = match shared.cond.wait(guard) {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
        }
    }
}

/// C-API alias for [`VlcAccessCacheEntry::create_smb_url`].
pub fn vlc_access_cache_entry_CreateSmbUrl(server: &str, share: &str) -> String {
    VlcAccessCacheEntry::<()>::create_smb_url(server, share)
}

/// C-API alias for [`VlcAccessCacheEntry::new`].
pub fn vlc_access_cache_entry_New<T, F>(
    context: T,
    url: impl Into<String>,
    username: Option<&str>,
    free_cb: F,
) -> VlcAccessCacheEntry<T>
where
    T: Send + 'static,
    F: FnOnce(T) + Send + 'static,
{
    VlcAccessCacheEntry::new(context, url, username, free_cb)
}

/// C-API alias for [`VlcAccessCacheEntry::new_smb`].
pub fn vlc_access_cache_entry_NewSmb<T, F>(
    context: T,
    server: &str,
    share: &str,
    username: Option<&str>,
    free_cb: F,
) -> VlcAccessCacheEntry<T>
where
    T: Send + 'static,
    F: FnOnce(T) + Send + 'static,
{
    VlcAccessCacheEntry::new_smb(context, server, share, username, free_cb)
}

/// C-API alias for [`VlcAccessCacheEntry::delete`].
pub fn vlc_access_cache_entry_Delete<T: Send + 'static>(entry: VlcAccessCacheEntry<T>) {
    entry.delete();
}

/// C-API alias for [`VlcAccessCache::add_entry`].
pub fn vlc_access_cache_AddEntry<T: Send + 'static>(
    cache: &VlcAccessCache<T>,
    entry: VlcAccessCacheEntry<T>,
) {
    cache.add_entry(entry);
}

/// C-API alias for [`VlcAccessCache::get_entry`].
pub fn vlc_access_cache_GetEntry<T: Send + 'static>(
    cache: &VlcAccessCache<T>,
    url: &str,
    username: Option<&str>,
) -> Option<VlcAccessCacheEntry<T>> {
    cache.get_entry(url, username)
}

/// C-API alias for [`VlcAccessCache::get_smb_entry`].
pub fn vlc_access_cache_GetSmbEntry<T: Send + 'static>(
    cache: &VlcAccessCache<T>,
    server: &str,
    share: &str,
    username: Option<&str>,
) -> Option<VlcAccessCacheEntry<T>> {
    cache.get_smb_entry(server, share, username)
}

/// C-API alias for [`VlcAccessCache::destroy`].
pub fn vlc_access_cache_Destroy<T: Send + 'static>(cache: &VlcAccessCache<T>) {
    cache.destroy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn constants_smb_url_and_delete_without_callback() {
        assert_eq!(VLC_ACCESS_CACHE_TTL, 5 * CLOCK_FREQ);
        assert_eq!(VLC_ACCESS_CACHE_MAX_ENTRY, 5);
        assert_eq!(
            vlc_access_cache_entry_CreateSmbUrl("nas.local", "videos"),
            "smb://nas.local/videos"
        );

        let freed = Arc::new(AtomicUsize::new(0));
        let freed_cb = Arc::clone(&freed);
        let entry = vlc_access_cache_entry_NewSmb(
            42_u32,
            "nas.local",
            "videos",
            Some("guest"),
            move |_| {
                freed_cb.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(entry.url(), "smb://nas.local/videos");
        assert_eq!(entry.username(), Some("guest"));
        assert_eq!(*entry.context(), 42);

        vlc_access_cache_entry_Delete(entry);
        assert_eq!(freed.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn add_get_username_matching_and_destroy() {
        let cache = VlcAccessCache::new();
        let freed = Arc::new(AtomicUsize::new(0));

        let f1 = Arc::clone(&freed);
        vlc_access_cache_AddEntry(
            &cache,
            vlc_access_cache_entry_NewSmb(1_u32, "srv", "pub", Some("alice"), move |_| {
                f1.fetch_add(1, Ordering::SeqCst);
            }),
        );

        let f2 = Arc::clone(&freed);
        vlc_access_cache_AddEntry(
            &cache,
            vlc_access_cache_entry_New(2_u32, "sftp://srv/home", None, move |_| {
                f2.fetch_add(1, Ordering::SeqCst);
            }),
        );

        assert!(vlc_access_cache_GetSmbEntry(&cache, "srv", "pub", None).is_none());
        assert!(vlc_access_cache_GetSmbEntry(&cache, "srv", "pub", Some("bob")).is_none());

        let hit = vlc_access_cache_GetSmbEntry(&cache, "srv", "pub", Some("alice"))
            .expect("matching SMB entry should be found");
        assert_eq!(hit.into_context(), 1);
        assert_eq!(freed.load(Ordering::SeqCst), 0);

        assert!(vlc_access_cache_GetSmbEntry(&cache, "srv", "pub", Some("alice")).is_none());

        vlc_access_cache_Destroy(&cache);
        assert!(!cache.is_running());
        assert!(cache.is_empty());
        assert_eq!(freed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn evicts_oldest_when_exceeding_max_entry() {
        let cache = VlcAccessCache::new();
        let freed_state = Arc::new((Mutex::new(Vec::<usize>::new()), Condvar::new()));

        for idx in 0..=VLC_ACCESS_CACHE_MAX_ENTRY {
            let state = Arc::clone(&freed_state);
            let url = format!("smb://host/share{idx}");
            cache.add_entry(VlcAccessCacheEntry::new(idx, url, None, move |val| {
                let (lock, cv) = &*state;
                let mut vec = lock.lock().unwrap();
                vec.push(val);
                cv.notify_all();
            }));
        }

        let (lock, cv) = &*freed_state;
        let guard = lock.lock().unwrap();
        let (guard, wait_res) = cv
            .wait_timeout_while(guard, Duration::from_millis(200), |v| v.is_empty())
            .unwrap();
        assert!(!wait_res.timed_out(), "expected oldest entry eviction");
        assert_eq!(*guard, vec![0]);
        drop(guard);

        assert!(cache.get_entry("smb://host/share0", None).is_none());
        let last = cache
            .get_entry(&format!("smb://host/share{VLC_ACCESS_CACHE_MAX_ENTRY}"), None)
            .expect("newest entry should still be cached");
        assert_eq!(last.into_context(), VLC_ACCESS_CACHE_MAX_ENTRY);

        cache.destroy();
        let remaining = lock.lock().unwrap();
        assert_eq!(remaining.len(), VLC_ACCESS_CACHE_MAX_ENTRY);
    }

    #[test]
    fn ttl_expiration_and_post_destroy_add() {
        let cache = VlcAccessCache::with_ttl(0);
        let signal = Arc::new((Mutex::new(0_usize), Condvar::new()));

        let s1 = Arc::clone(&signal);
        cache.add_entry(VlcAccessCacheEntry::new(
            10_u32,
            "http://example.invalid/a",
            None,
            move |_| {
                let (lock, cv) = &*s1;
                let mut count = lock.lock().unwrap();
                *count += 1;
                cv.notify_all();
            },
        ));

        let (lock, cv) = &*signal;
        let guard = lock.lock().unwrap();
        let (guard, wait_res) = cv
            .wait_timeout_while(guard, Duration::from_millis(200), |c| *c == 0)
            .unwrap();
        assert!(!wait_res.timed_out(), "expected zero-TTL entry expiration");
        assert_eq!(*guard, 1);
        drop(guard);

        cache.destroy();
        assert!(!cache.is_running());

        let s2 = Arc::clone(&signal);
        cache.add_entry(VlcAccessCacheEntry::new(
            20_u32,
            "http://example.invalid/b",
            None,
            move |_| {
                let (lock, _) = &*s2;
                let mut count = lock.lock().unwrap();
                *count += 1;
            },
        ));
        assert_eq!(*lock.lock().unwrap(), 2);
        assert!(cache.is_empty());
    }
}
