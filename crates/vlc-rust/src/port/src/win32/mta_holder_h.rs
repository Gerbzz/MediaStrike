//! Pure-Rust port of `videolan/vlc` `src/win32/mta_holder.h` (`mta_holder.c`: Hold a MTA from another thread).
//!
//! Upstream provenance: `videolan/vlc` `src/win32/mta_holder.h`
//! Copyright (C) 2002-2017 the VideoLAN and AUTHORS
//! Author: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! Licensed under GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Win32 COM multi-threaded apartment initialization flag (`COINIT_MULTITHREADED`).
pub const COINIT_MULTITHREADED: u32 = 0x0;

/// Win32 COM flag disabling DDE for OLE1 compatibility (`COINIT_DISABLE_OLE1DDE`).
pub const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

/// Combined `CoInitializeEx` flags passed by `MtaMainLoop`.
pub const MTA_COINIT_FLAGS: u32 = COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE;

/// Name assigned to the dedicated MTA holder worker thread (`vlc_thread_set_name("vlc-mta")`).
pub const MTA_THREAD_NAME: &str = "vlc-mta";

/// Object variable name storing the active MTA holder on the root `libvlc` instance.
pub const MTA_HOLDER_VAR: &str = "mta-holder";

/// Standard COM `S_OK` HRESULT value.
pub const S_OK: i32 = 0;

/// Standard COM `S_FALSE` HRESULT value.
pub const S_FALSE: i32 = 1;

/// Counting semaphore mirroring `vlc_sem_t` using safe `std::sync` primitives.
#[derive(Debug)]
pub struct VlcSem {
    count: Mutex<usize>,
    cvar: Condvar,
}

impl VlcSem {
    /// Creates a new semaphore with `initial` permits (`vlc_sem_init`).
    pub fn new(initial: usize) -> Self {
        Self {
            count: Mutex::new(initial),
            cvar: Condvar::new(),
        }
    }

    /// Releases one permit and wakes a waiting thread (`vlc_sem_post`).
    pub fn post(&self) {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        *count = count.saturating_add(1);
        self.cvar.notify_one();
    }

    /// Blocks until a permit is available and consumes it (`vlc_sem_wait`).
    pub fn wait(&self) {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            count = self.cvar.wait(count).unwrap_or_else(|e| e.into_inner());
        }
        *count -= 1;
    }

    /// Attempts to consume a permit without blocking.
    pub fn try_wait(&self) -> bool {
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        if *count > 0 {
            *count -= 1;
            true
        } else {
            false
        }
    }

    /// Waits up to `timeout` for a permit, returning `true` if acquired.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut count = self.count.lock().unwrap_or_else(|e| e.into_inner());
        while *count == 0 {
            let now = Instant::now();
            let Some(remaining) = deadline.checked_duration_since(now) else {
                return false;
            };
            let (guard, result) = self
                .cvar
                .wait_timeout(count, remaining)
                .unwrap_or_else(|e| e.into_inner());
            count = guard;
            if result.timed_out() && *count == 0 {
                return false;
            }
        }
        *count -= 1;
        true
    }
}

/// Abstraction over Win32 COM MTA apartment initialization/teardown (`CoInitializeEx` / `CoUninitialize`).
pub trait MtaBackend: Send + Sync + std::fmt::Debug {
    /// Initializes the COM apartment on the calling thread and returns an HRESULT-like code.
    fn co_initialize_ex(&self, coinit_flags: u32) -> i32;

    /// Uninitializes the COM apartment on the calling thread.
    fn co_uninitialize(&self);
}

/// Pure-Rust default [`MtaBackend`] tracking COM apartment lifecycle state without FFI/unsafe code.
#[derive(Debug, Default)]
pub struct DefaultMtaBackend {
    active_apartments: AtomicUsize,
    init_calls: AtomicUsize,
    uninit_calls: AtomicUsize,
    last_coinit_flags: Mutex<Option<u32>>,
}

impl DefaultMtaBackend {
    /// Creates a fresh pure-Rust MTA backend.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of currently initialized MTA apartments.
    pub fn active_apartments(&self) -> usize {
        self.active_apartments.load(Ordering::Acquire)
    }

    /// Total number of `CoInitializeEx` invocations recorded.
    pub fn init_calls(&self) -> usize {
        self.init_calls.load(Ordering::Acquire)
    }

    /// Total number of `CoUninitialize` invocations recorded.
    pub fn uninit_calls(&self) -> usize {
        self.uninit_calls.load(Ordering::Acquire)
    }

    /// Flags passed to the most recent `CoInitializeEx` call, if any.
    pub fn last_coinit_flags(&self) -> Option<u32> {
        *self
            .last_coinit_flags
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }
}

impl MtaBackend for DefaultMtaBackend {
    fn co_initialize_ex(&self, coinit_flags: u32) -> i32 {
        *self
            .last_coinit_flags
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(coinit_flags);
        self.init_calls.fetch_add(1, Ordering::AcqRel);
        self.active_apartments.fetch_add(1, Ordering::AcqRel);
        S_OK
    }

    fn co_uninitialize(&self) {
        self.uninit_calls.fetch_add(1, Ordering::AcqRel);
        let _ = self
            .active_apartments
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
                Some(cur.saturating_sub(1))
            });
    }
}

/// Shared synchronization state between the MTA holder thread and callers.
#[derive(Debug)]
pub struct VlcMtaShared {
    pub ready_sem: VlcSem,
    pub release_sem: VlcSem,
    backend: Arc<dyn MtaBackend>,
    mta_active: AtomicBool,
}

impl VlcMtaShared {
    fn new(backend: Arc<dyn MtaBackend>) -> Self {
        Self {
            ready_sem: VlcSem::new(0),
            release_sem: VlcSem::new(0),
            backend,
            mta_active: AtomicBool::new(false),
        }
    }

    /// Returns `true` while the worker thread is actively holding an initialized MTA apartment.
    pub fn is_mta_active(&self) -> bool {
        self.mta_active.load(Ordering::Acquire)
    }
}

/// Reference-counted background MTA apartment holder mirroring `struct vlc_mta_holder`.
#[derive(Debug)]
pub struct VlcMtaHolder {
    thread: Option<JoinHandle<()>>,
    i_refcount: i32,
    shared: Arc<VlcMtaShared>,
}

impl VlcMtaHolder {
    /// Current reference count held by callers.
    pub fn refcount(&self) -> i32 {
        self.i_refcount
    }

    /// Returns `true` if the background MTA apartment is currently active.
    pub fn is_mta_active(&self) -> bool {
        self.shared.is_mta_active()
    }

    fn release_and_join(&mut self) {
        if let Some(handle) = self.thread.take() {
            self.shared.release_sem.post();
            let _ = handle.join();
        }
    }
}

impl Drop for VlcMtaHolder {
    fn drop(&mut self) {
        self.release_and_join();
    }
}

/// Background thread entry point mirroring `MtaMainLoop` in `src/win32/mta_holder.h`.
///
/// Initializes the COM multi-threaded apartment (`COINIT_MULTITHREADED | COINIT_DISABLE_OLE1DDE`),
/// posts `ready_sem`, waits on `release_sem`, and calls `CoUninitialize` before exiting.
pub fn mta_main_loop(shared: &VlcMtaShared) {
    let _hr = shared.backend.co_initialize_ex(MTA_COINIT_FLAGS);
    shared.mta_active.store(true, Ordering::Release);
    shared.ready_sem.post();

    shared.release_sem.wait();

    shared.mta_active.store(false, Ordering::Release);
    shared.backend.co_uninitialize();
}

/// Root `libvlc` instance state holding `VLC_MTA_MUTEX` and the `"mta-holder"` variable slot.
#[derive(Debug)]
pub struct VlcLibInstance {
    mta_holder: Mutex<Option<VlcMtaHolder>>,
    backend: Arc<dyn MtaBackend>,
}

impl Default for VlcLibInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibInstance {
    /// Creates a new root instance backed by [`DefaultMtaBackend`].
    pub fn new() -> Self {
        Self::with_backend(Arc::new(DefaultMtaBackend::new()))
    }

    /// Creates a new root instance with a custom [`MtaBackend`].
    pub fn with_backend(backend: Arc<dyn MtaBackend>) -> Self {
        Self {
            mta_holder: Mutex::new(None),
            backend,
        }
    }

    /// Returns the active reference count of the `"mta-holder"`, or `0` if none is active.
    pub fn mta_refcount(&self) -> i32 {
        let guard = self.mta_holder.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().map_or(0, |h| h.i_refcount)
    }

    /// Returns `true` if an MTA holder exists and its apartment is currently active.
    pub fn is_mta_active(&self) -> bool {
        let guard = self.mta_holder.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().is_some_and(VlcMtaHolder::is_mta_active)
    }

    /// Returns the configured [`MtaBackend`].
    pub fn backend(&self) -> &Arc<dyn MtaBackend> {
        &self.backend
    }
}

/// Lightweight handle mirroring `vlc_object_t *` whose root resolves via `vlc_object_instance`.
#[derive(Debug, Clone)]
pub struct VlcObject {
    instance: Arc<VlcLibInstance>,
    name: String,
}

impl VlcObject {
    /// Creates a `VlcObject` attached to the given root [`VlcLibInstance`].
    pub fn new(instance: Arc<VlcLibInstance>, name: impl Into<String>) -> Self {
        Self {
            instance,
            name: name.into(),
        }
    }

    /// Resolves the root instance (`vlc_object_instance(p_parent)`).
    pub fn vlc_object_instance(&self) -> &Arc<VlcLibInstance> {
        &self.instance
    }

    /// Returns the object name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

/// Ensures an MTA context will be available until [`vlc_mta_release`] gets called.
///
/// Mirrors `vlc_mta_acquire(vlc_object_t *p_parent)` in `src/win32/mta_holder.h`.
pub fn vlc_mta_acquire(parent: &VlcObject) -> bool {
    vlc_mta_acquire_result(parent).is_ok()
}

/// Fallible Rust counterpart to [`vlc_mta_acquire`] returning [`VlcResult`].
pub fn vlc_mta_acquire_result(parent: &VlcObject) -> VlcResult<()> {
    let instance = parent.vlc_object_instance();
    let mut slot = instance
        .mta_holder
        .lock()
        .map_err(|_| VlcError::Generic("VLC_MTA_MUTEX poisoned".to_string()))?;

    if let Some(holder) = slot.as_mut() {
        holder.i_refcount = holder
            .i_refcount
            .checked_add(1)
            .ok_or_else(|| VlcError::Generic("mta-holder refcount overflow".to_string()))?;
        return Ok(());
    }

    let shared = Arc::new(VlcMtaShared::new(Arc::clone(&instance.backend)));
    let shared_for_thread = Arc::clone(&shared);
    let handle = thread::Builder::new()
        .name(MTA_THREAD_NAME.to_string())
        .spawn(move || {
            mta_main_loop(&shared_for_thread);
        })
        .map_err(|err| VlcError::Io(format!("failed to spawn {MTA_THREAD_NAME} thread: {err}")))?;

    shared.ready_sem.wait();
    *slot = Some(VlcMtaHolder {
        thread: Some(handle),
        i_refcount: 1,
        shared,
    });
    Ok(())
}

/// Releases a reference to the MTA holder (`vlc_mta_release(vlc_object_t *p_parent)`).
///
/// Panics if no MTA holder is currently acquired on the root instance, matching upstream `assert(p_mta != NULL)`.
pub fn vlc_mta_release(parent: &VlcObject) {
    vlc_mta_release_result(parent).expect("vlc_mta_release called without an active mta-holder");
}

/// Fallible Rust counterpart to [`vlc_mta_release`] returning [`VlcResult`].
pub fn vlc_mta_release_result(parent: &VlcObject) -> VlcResult<()> {
    let instance = parent.vlc_object_instance();
    let mut to_join: Option<VlcMtaHolder> = None;

    {
        let mut slot = instance
            .mta_holder
            .lock()
            .map_err(|_| VlcError::Generic("VLC_MTA_MUTEX poisoned".to_string()))?;
        let holder = slot.as_mut().ok_or(VlcError::NoObj)?;
        holder.i_refcount -= 1;
        if holder.i_refcount == 0 {
            to_join = slot.take();
        }
    }

    if let Some(mut holder) = to_join {
        holder.release_and_join();
    }

    Ok(())
}

/// RAII guard acquiring an MTA reference on creation and releasing it on [`Drop`].
#[derive(Debug)]
pub struct VlcMtaGuard {
    parent: VlcObject,
}

impl VlcMtaGuard {
    /// Acquires an MTA reference for `parent` and returns an RAII guard.
    pub fn acquire(parent: VlcObject) -> VlcResult<Self> {
        vlc_mta_acquire_result(&parent)?;
        Ok(Self { parent })
    }
}

impl Drop for VlcMtaGuard {
    fn drop(&mut self) {
        let _ = vlc_mta_release_result(&self.parent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_coinit_flags_match_win32() {
        assert_eq!(COINIT_MULTITHREADED, 0x0);
        assert_eq!(COINIT_DISABLE_OLE1DDE, 0x4);
        assert_eq!(MTA_COINIT_FLAGS, 0x4);
        assert_eq!(MTA_THREAD_NAME, "vlc-mta");
        assert_eq!(MTA_HOLDER_VAR, "mta-holder");
    }

    #[test]
    fn semaphore_post_wait_and_timeout() {
        let sem = VlcSem::new(0);
        assert!(!sem.try_wait());
        assert!(!sem.wait_timeout(Duration::from_millis(1)));

        sem.post();
        assert!(sem.try_wait());
        assert!(!sem.try_wait());

        sem.post();
        assert!(sem.wait_timeout(Duration::from_millis(5)));
    }

    #[test]
    fn acquire_and_release_refcounts_and_joins_cleanly() {
        let backend = Arc::new(DefaultMtaBackend::new());
        let instance = Arc::new(VlcLibInstance::with_backend(backend.clone()));
        let child_a = VlcObject::new(Arc::clone(&instance), "d3d11-vout");
        let child_b = VlcObject::new(Arc::clone(&instance), "mmdevice-aout");

        assert!(vlc_mta_acquire(&child_a));
        assert_eq!(instance.mta_refcount(), 1);
        assert!(instance.is_mta_active());
        assert_eq!(backend.active_apartments(), 1);
        assert_eq!(backend.init_calls(), 1);
        assert_eq!(backend.last_coinit_flags(), Some(MTA_COINIT_FLAGS));

        assert!(vlc_mta_acquire(&child_b));
        assert_eq!(instance.mta_refcount(), 2);
        assert_eq!(backend.init_calls(), 1);

        vlc_mta_release(&child_a);
        assert_eq!(instance.mta_refcount(), 1);
        assert!(instance.is_mta_active());
        assert_eq!(backend.uninit_calls(), 0);

        vlc_mta_release(&child_b);
        assert_eq!(instance.mta_refcount(), 0);
        assert!(!instance.is_mta_active());
        assert_eq!(backend.active_apartments(), 0);
        assert_eq!(backend.uninit_calls(), 1);
    }

    #[test]
    fn reacquire_after_release_and_guard_cleanup() {
        let backend = Arc::new(DefaultMtaBackend::new());
        let instance = Arc::new(VlcLibInstance::with_backend(backend.clone()));
        let obj = VlcObject::new(Arc::clone(&instance), "wmf-decoder");

        assert_eq!(vlc_mta_release_result(&obj), Err(VlcError::NoObj));

        {
            let _guard = VlcMtaGuard::acquire(obj.clone()).expect("first guard acquire");
            assert_eq!(instance.mta_refcount(), 1);
            assert!(instance.is_mta_active());
        }

        assert_eq!(instance.mta_refcount(), 0);
        assert!(!instance.is_mta_active());
        assert_eq!(backend.init_calls(), 1);
        assert_eq!(backend.uninit_calls(), 1);

        assert!(vlc_mta_acquire(&obj));
        assert_eq!(instance.mta_refcount(), 1);
        assert_eq!(backend.init_calls(), 2);
        vlc_mta_release(&obj);
        assert_eq!(backend.uninit_calls(), 2);
        assert_eq!(backend.active_apartments(), 0);
    }
}
