//! Pure-Rust port of `videolan/vlc` `lib/error.c` (LibVLC per-thread error handling).
//!
//! Upstream source: `lib/error.c` (Copyright (C) 2009 Rémi Denis-Courmont).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), compatible with MediaStrike's VLC port provenance.
//!
//! This module provides safe, self-contained thread-local error storage and
//! reference-counted thread-context lifecycle management without `unsafe` code.

use std::cell::RefCell;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use crate::prelude::*;

/// Static out-of-memory fallback message matching `static const char oom[]` in `lib/error.c`.
pub const LIBVLC_OOM_MSG: &str = "Out of memory";

#[derive(Debug, Default)]
struct ThreadsState {
    refs: usize,
    initialized: bool,
}

impl ThreadsState {
    const fn new() -> Self {
        Self {
            refs: 0,
            initialized: false,
        }
    }
}

static THREADS_STATE: Mutex<ThreadsState> = Mutex::new(ThreadsState::new());
static CURRENT_GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Default)]
struct ThreadErrorSlot {
    generation: u64,
    message: Option<String>,
}

thread_local! {
    static THREAD_ERROR: RefCell<ThreadErrorSlot> = const {
        RefCell::new(ThreadErrorSlot {
            generation: 0,
            message: None,
        })
    };
}

fn lock_threads_state() -> MutexGuard<'static, ThreadsState> {
    THREADS_STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn sync_slot_generation(slot: &mut ThreadErrorSlot) {
    let generation = CURRENT_GENERATION.load(Ordering::Acquire);
    if slot.generation != generation {
        slot.generation = generation;
        slot.message = None;
    }
}

fn get_error() -> Option<String> {
    THREAD_ERROR.with(|cell| {
        let mut slot = cell.borrow_mut();
        sync_slot_generation(&mut slot);
        slot.message.clone()
    })
}

fn set_error(msg: String) -> String {
    THREAD_ERROR.with(|cell| {
        let mut slot = cell.borrow_mut();
        sync_slot_generation(&mut slot);
        slot.message = Some(msg.clone());
        msg
    })
}

fn free_error() {
    THREAD_ERROR.with(|cell| {
        let mut slot = cell.borrow_mut();
        sync_slot_generation(&mut slot);
        slot.message = None;
    });
}

/// Initializes the LibVLC thread-specific error storage context.
///
/// Mirrors `libvlc_threads_init` in `lib/error.c`: increments the global
/// initialization reference count and starts a fresh thread-error epoch when
/// transitioning from `0` to `1`.
pub fn libvlc_threads_init() {
    let mut state = lock_threads_state();
    if state.refs == 0 {
        let next = CURRENT_GENERATION.load(Ordering::Relaxed).wrapping_add(1);
        CURRENT_GENERATION.store(next, Ordering::Release);
        state.initialized = true;
    }
    state.refs = state
        .refs
        .checked_add(1)
        .expect("libvlc_threads_init: reference count overflow");
}

/// Deinitializes the LibVLC thread-specific error storage context.
///
/// Mirrors `libvlc_threads_deinit` in `lib/error.c`: decrements the global
/// reference count (panicking if called when `refs == 0`, matching `assert(refs > 0)`),
/// and clears/invalidates thread-local errors when the last reference is released.
pub fn libvlc_threads_deinit() {
    let mut state = lock_threads_state();
    assert!(
        state.refs > 0,
        "libvlc_threads_deinit called with zero reference count"
    );
    state.refs -= 1;
    if state.refs == 0 {
        state.initialized = false;
        let next = CURRENT_GENERATION.load(Ordering::Relaxed).wrapping_add(1);
        CURRENT_GENERATION.store(next, Ordering::Release);
        free_error();
    }
}

/// Returns the active initialization reference count (`refs` in `lib/error.c`).
pub fn libvlc_threads_refcount() -> usize {
    lock_threads_state().refs
}

/// Returns whether the LibVLC thread-error subsystem is currently initialized.
pub fn libvlc_threads_is_initialized() -> bool {
    lock_threads_state().initialized
}

/// Gets a human-readable error message for the last LibVLC error in the calling thread.
///
/// Mirrors `libvlc_errmsg` in `lib/error.c`. Returns `None` if there was no error,
/// or `Some(message)` otherwise.
pub fn libvlc_errmsg() -> Option<String> {
    get_error()
}

/// Clears the LibVLC error status for the current thread.
///
/// Mirrors `libvlc_clearerr` in `lib/error.c`.
pub fn libvlc_clearerr() {
    free_error();
}

/// Formats and sets the LibVLC error status and message for the current thread.
///
/// Mirrors `libvlc_vprinterr` in `lib/error.c`. Any previous error in the calling
/// thread is overridden, and the resulting error string is returned.
pub fn libvlc_vprinterr(args: fmt::Arguments<'_>) -> String {
    set_error(fmt::format(args))
}

/// Sets the LibVLC error status and message for the current thread.
///
/// Mirrors `libvlc_printerr` in `lib/error.c`. Any previous error in the calling
/// thread is overridden, and the stored message is returned.
pub fn libvlc_printerr(msg: impl Into<String>) -> String {
    set_error(msg.into())
}

/// Sets the current thread's error message to the static OOM fallback [`LIBVLC_OOM_MSG`].
///
/// Mirrors the `vasprintf` allocation-failure fallback in `lib/error.c`.
pub fn libvlc_set_oom_err() -> &'static str {
    let _ = set_error(LIBVLC_OOM_MSG.to_owned());
    LIBVLC_OOM_MSG
}

/// Converts the current thread's LibVLC error message (if any) into a [`VlcError`].
pub fn libvlc_last_vlc_error() -> Option<VlcError> {
    get_error().map(|msg| {
        if msg == LIBVLC_OOM_MSG {
            VlcError::NoMem
        } else {
            VlcError::Generic(msg)
        }
    })
}

/// Records a [`VlcError`] into the calling thread's LibVLC error slot.
pub fn libvlc_set_vlc_error(err: &VlcError) -> String {
    match err {
        VlcError::NoMem => set_error(LIBVLC_OOM_MSG.to_owned()),
        other => set_error(other.to_string()),
    }
}

/// Unwraps a [`VlcResult`], recording any `Err` into the calling thread's error slot.
///
/// Leaves any prior error untouched on `Ok`, matching LibVLC's convention where
/// callers clear errors explicitly with [`libvlc_clearerr`] if desired.
pub fn libvlc_check_result<T>(res: VlcResult<T>) -> Option<T> {
    match res {
        Ok(val) => Some(val),
        Err(err) => {
            let _ = libvlc_set_vlc_error(&err);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock_test() -> MutexGuard<'static, ()> {
        TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn test_initial_and_clearerr() {
        let _guard = lock_test();
        libvlc_clearerr();
        assert_eq!(libvlc_errmsg(), None);
        assert_eq!(libvlc_last_vlc_error(), None);
    }

    #[test]
    fn test_printerr_vprinterr_and_override() {
        let _guard = lock_test();
        libvlc_clearerr();

        let first = libvlc_printerr("first failure");
        assert_eq!(first, "first failure");
        assert_eq!(libvlc_errmsg().as_deref(), Some("first failure"));

        let second = libvlc_vprinterr(format_args!("code {}: {}", 42, "boom"));
        assert_eq!(second, "code 42: boom");
        assert_eq!(libvlc_errmsg().as_deref(), Some("code 42: boom"));

        libvlc_clearerr();
        assert_eq!(libvlc_errmsg(), None);
    }

    #[test]
    fn test_oom_and_vlc_error_mapping() {
        let _guard = lock_test();
        libvlc_clearerr();

        assert_eq!(libvlc_set_oom_err(), LIBVLC_OOM_MSG);
        assert_eq!(libvlc_errmsg().as_deref(), Some("Out of memory"));
        assert_eq!(libvlc_last_vlc_error(), Some(VlcError::NoMem));

        let ok_val = libvlc_check_result(Ok(7_i32));
        assert_eq!(ok_val, Some(7));

        let err_val: Option<i32> =
            libvlc_check_result(Err(VlcError::InvalidArg("bad handle".to_owned())));
        assert_eq!(err_val, None);
        assert_eq!(
            libvlc_errmsg().as_deref(),
            Some("invalid argument: bad handle")
        );
        assert_eq!(
            libvlc_last_vlc_error(),
            Some(VlcError::Generic("invalid argument: bad handle".to_owned()))
        );

        libvlc_clearerr();
    }

    #[test]
    fn test_threads_init_deinit_refcount_and_epoch_reset() {
        let _guard = lock_test();
        libvlc_clearerr();
        let before = libvlc_threads_refcount();

        libvlc_threads_init();
        assert_eq!(libvlc_threads_refcount(), before + 1);
        assert!(libvlc_threads_is_initialized());

        libvlc_printerr("epoch error");
        assert_eq!(libvlc_errmsg().as_deref(), Some("epoch error"));

        libvlc_threads_init();
        assert_eq!(libvlc_threads_refcount(), before + 2);

        libvlc_threads_deinit();
        assert_eq!(libvlc_threads_refcount(), before + 1);
        assert_eq!(libvlc_errmsg().as_deref(), Some("epoch error"));

        libvlc_threads_deinit();
        assert_eq!(libvlc_threads_refcount(), before);
        if before == 0 {
            assert!(!libvlc_threads_is_initialized());
            assert_eq!(libvlc_errmsg(), None);
        }
    }

    #[test]
    fn test_thread_local_isolation() {
        let _guard = lock_test();
        libvlc_clearerr();
        libvlc_printerr("main-thread-err");

        let handle = std::thread::spawn(|| {
            assert_eq!(libvlc_errmsg(), None);
            libvlc_printerr("worker-thread-err");
            assert_eq!(libvlc_errmsg().as_deref(), Some("worker-thread-err"));
            libvlc_clearerr();
            assert_eq!(libvlc_errmsg(), None);
        });
        handle.join().expect("worker thread panicked");

        assert_eq!(libvlc_errmsg().as_deref(), Some("main-thread-err"));
        libvlc_clearerr();
    }
}
