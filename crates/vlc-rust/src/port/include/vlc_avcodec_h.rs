//! Pure-Rust port of `videolan/vlc` `include/vlc_avcodec.h`.
//!
//! Upstream provenance:
//! - Original file: `include/vlc_avcodec.h` ("VLC thread support for libavcodec")
//! - Copyright (C) 2009-2010 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the process-global mutex abstraction (`VLC_AVCODEC_MUTEX`) and the
//! `vlc_avcodec_lock` / `vlc_avcodec_unlock` helpers used in VLC to serialize
//! non-thread-safe libavcodec entry points, along with idiomatic RAII guards.

use std::marker::PhantomData;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// Header guard equivalent of `#define VLC_AVCODEC_H 1`.
pub const VLC_AVCODEC_H: u32 = 1;

/// Global mutex identifier mirroring `VLC_AVCODEC_MUTEX` from `<vlc_threads.h>`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcGlobalMutex {
    /// Global lock protecting non-thread-safe libavcodec initialization/teardown.
    Avcodec,
}

/// Alias matching the C constant `VLC_AVCODEC_MUTEX`.
pub const VLC_AVCODEC_MUTEX: VlcGlobalMutex = VlcGlobalMutex::Avcodec;

#[derive(Debug, Default)]
struct LockState {
    locked: bool,
    owner: Option<ThreadId>,
    lock_count: u64,
}

/// Safe pure-Rust non-recursive mutex supporting explicit `lock`/`unlock` calls
/// as well as scoped RAII guards.
#[derive(Debug, Default)]
pub struct VlcAvcodecMutex {
    state: Mutex<LockState>,
    cvar: Condvar,
}

impl VlcAvcodecMutex {
    /// Creates a new unlocked `VlcAvcodecMutex`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the process-wide `VLC_AVCODEC_MUTEX` instance.
    pub fn global() -> &'static Self {
        static GLOBAL: OnceLock<VlcAvcodecMutex> = OnceLock::new();
        GLOBAL.get_or_init(VlcAvcodecMutex::new)
    }

    /// Acquires the mutex, blocking until it becomes available.
    pub fn lock(&self) {
        let current = thread::current().id();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        while guard.locked {
            guard = self.cvar.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        guard.locked = true;
        guard.owner = Some(current);
        guard.lock_count = guard.lock_count.saturating_add(1);
    }

    /// Attempts to acquire the mutex without blocking.
    ///
    /// Returns `true` if the lock was acquired by the current thread, or `false`
    /// if it is already held.
    pub fn try_lock(&self) -> bool {
        let current = thread::current().id();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if guard.locked {
            return false;
        }
        guard.locked = true;
        guard.owner = Some(current);
        guard.lock_count = guard.lock_count.saturating_add(1);
        true
    }

    /// Releases the mutex if it is currently locked by the calling thread.
    ///
    /// Returns an error if the mutex is unlocked or owned by a different thread.
    pub fn try_unlock(&self) -> VlcResult<()> {
        let current = thread::current().id();
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.locked {
            return Err(VlcError::InvalidArg(
                "VLC_AVCODEC_MUTEX is not currently locked".to_owned(),
            ));
        }
        if guard.owner != Some(current) {
            return Err(VlcError::InvalidArg(
                "VLC_AVCODEC_MUTEX cannot be unlocked by a non-owning thread".to_owned(),
            ));
        }
        guard.locked = false;
        guard.owner = None;
        self.cvar.notify_one();
        Ok(())
    }

    /// Releases the mutex if held by the calling thread.
    pub fn unlock(&self) {
        let _ = self.try_unlock();
    }

    /// Returns `true` if the mutex is currently locked.
    pub fn is_locked(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .locked
    }

    /// Returns the total number of successful lock acquisitions on this mutex.
    pub fn lock_count(&self) -> u64 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .lock_count
    }

    /// Acquires the mutex and returns an RAII guard that unlocks on drop.
    pub fn guard(&self) -> VlcAvcodecMutexGuard<'_> {
        self.lock();
        VlcAvcodecMutexGuard {
            mutex: self,
            _not_send: PhantomData,
        }
    }

    /// Runs `f` while holding this mutex, unlocking even if `f` unwinds.
    pub fn with_lock<F, R>(&self, f: F) -> R
    where
        F: FnOnce() -> R,
    {
        let _guard = self.guard();
        f()
    }
}

/// RAII lock guard for a [`VlcAvcodecMutex`]. Marked `!Send` so unlocking
/// always occurs on the owning thread.
#[must_use = "the lock is released immediately if the guard is dropped"]
pub struct VlcAvcodecMutexGuard<'a> {
    mutex: &'a VlcAvcodecMutex,
    _not_send: PhantomData<MutexGuard<'a, ()>>,
}

impl Drop for VlcAvcodecMutexGuard<'_> {
    fn drop(&mut self) {
        self.mutex.unlock();
    }
}

/// RAII lock guard for the global `VLC_AVCODEC_MUTEX`. Marked `!Send` so
/// unlocking always occurs on the owning thread.
#[must_use = "the lock is released immediately if the guard is dropped"]
pub struct VlcAvcodecGuard {
    _not_send: PhantomData<MutexGuard<'static, ()>>,
}

impl Drop for VlcAvcodecGuard {
    fn drop(&mut self) {
        vlc_avcodec_unlock();
    }
}

/// Locks the global libavcodec mutex (`vlc_global_lock(VLC_AVCODEC_MUTEX)`).
pub fn vlc_avcodec_lock() {
    VlcAvcodecMutex::global().lock();
}

/// Unlocks the global libavcodec mutex (`vlc_global_unlock(VLC_AVCODEC_MUTEX)`).
pub fn vlc_avcodec_unlock() {
    VlcAvcodecMutex::global().unlock();
}

/// Attempts to acquire the global libavcodec mutex without blocking.
pub fn vlc_avcodec_try_lock() -> bool {
    VlcAvcodecMutex::global().try_lock()
}

/// Attempts to unlock the global libavcodec mutex, reporting an error if
/// unlocked or owned by another thread.
pub fn vlc_avcodec_try_unlock() -> VlcResult<()> {
    VlcAvcodecMutex::global().try_unlock()
}

/// Returns `true` if the global libavcodec mutex is currently locked.
pub fn vlc_avcodec_is_locked() -> bool {
    VlcAvcodecMutex::global().is_locked()
}

/// Acquires the global libavcodec mutex and returns a scoped RAII guard.
pub fn vlc_avcodec_guard() -> VlcAvcodecGuard {
    vlc_avcodec_lock();
    VlcAvcodecGuard {
        _not_send: PhantomData,
    }
}

/// Executes `f` while holding the global libavcodec mutex.
pub fn vlc_avcodec_with_lock<F, R>(f: F) -> R
where
    F: FnOnce() -> R,
{
    let _guard = vlc_avcodec_guard();
    f()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn constants_and_initial_mutex_state() {
        assert_eq!(VLC_AVCODEC_H, 1);
        assert_eq!(VLC_AVCODEC_MUTEX, VlcGlobalMutex::Avcodec);

        let mtx = VlcAvcodecMutex::new();
        assert!(!mtx.is_locked());
        assert_eq!(mtx.lock_count(), 0);
        assert!(mtx.try_unlock().is_err());
    }

    #[test]
    fn lock_try_lock_and_ownership_checks() {
        let mtx = Arc::new(VlcAvcodecMutex::new());
        assert!(mtx.try_lock());
        assert!(mtx.is_locked());
        assert_eq!(mtx.lock_count(), 1);
        assert!(!mtx.try_lock());

        let mtx_clone = Arc::clone(&mtx);
        let non_owner_result = thread::spawn(move || {
            let try_acquire = mtx_clone.try_lock();
            let try_release = mtx_clone.try_unlock();
            (try_acquire, try_release)
        })
        .join()
        .expect("worker thread panicked");

        assert!(!non_owner_result.0);
        assert!(non_owner_result.1.is_err());
        assert!(mtx.is_locked());

        assert!(mtx.try_unlock().is_ok());
        assert!(!mtx.is_locked());
        assert!(mtx.try_unlock().is_err());
    }

    #[test]
    fn multithreaded_mutual_exclusion() {
        let mtx = Arc::new(VlcAvcodecMutex::new());
        let active_in_cs = Arc::new(AtomicUsize::new(0));
        let total_iterations = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for _ in 0..4 {
            let mtx_c = Arc::clone(&mtx);
            let active_c = Arc::clone(&active_in_cs);
            let total_c = Arc::clone(&total_iterations);
            handles.push(thread::spawn(move || {
                for _ in 0..50 {
                    mtx_c.with_lock(|| {
                        let prev = active_c.fetch_add(1, Ordering::SeqCst);
                        assert_eq!(prev, 0, "concurrent entry into critical section");
                        total_c.fetch_add(1, Ordering::SeqCst);
                        active_c.fetch_sub(1, Ordering::SeqCst);
                    });
                }
            }));
        }

        for h in handles {
            h.join().expect("thread panicked");
        }

        assert!(!mtx.is_locked());
        assert_eq!(total_iterations.load(Ordering::SeqCst), 200);
        assert_eq!(mtx.lock_count(), 200);
    }

    #[test]
    fn global_avcodec_lock_unlock_and_guard() {
        {
            let _guard = vlc_avcodec_guard();
            assert!(vlc_avcodec_is_locked());
            assert!(!vlc_avcodec_try_lock());

            let foreign_unlock = thread::spawn(vlc_avcodec_try_unlock)
                .join()
                .expect("thread panicked");
            assert!(foreign_unlock.is_err());
        }

        let res = vlc_avcodec_with_lock(|| {
            assert!(vlc_avcodec_is_locked());
            42
        });
        assert_eq!(res, 42);

        vlc_avcodec_lock();
        assert!(vlc_avcodec_is_locked());
        vlc_avcodec_unlock();
    }
}
