//! Pure-Rust port of `videolan/vlc` `src/openbsd/thread.c`
//! ("openbsd/thread.c: OpenBSD specifics for threading").
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2020 Rémi Denis-Courmont
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! as published by the Free Software Foundation.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// Sentinel value matching `static _Thread_local pid_t tid = -1;` in `src/openbsd/thread.c`.
pub const VLC_THREAD_ID_UNINIT: i64 = -1;

/// Monotonic thread-ID allocator backing the safe pure-Rust equivalent of OpenBSD `getthrid()`.
static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// Per-thread cached thread identifier (`static _Thread_local pid_t tid = -1`).
    static THREAD_TID: Cell<i64> = const { Cell::new(VLC_THREAD_ID_UNINIT) };

    /// Per-thread name set via `vlc_thread_set_name` (equivalent to `pthread_set_name_np`).
    static THREAD_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Allocates a fresh positive thread identifier (`getthrid()` semantics).
fn allocate_thread_id() -> i64 {
    let raw = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
    // Keep within positive signed 64-bit range so `VLC_THREAD_ID_UNINIT (-1)` stays distinct.
    let bounded = (raw % (i64::MAX as u64)).max(1);
    bounded as i64
}

/// Returns a unique, thread-local cached identifier for the calling thread.
///
/// Mirrors `unsigned long vlc_thread_id(void)` from `src/openbsd/thread.c`,
/// caching the identifier in thread-local storage after the first lookup.
pub fn vlc_thread_id() -> u64 {
    THREAD_TID.with(|tid_cell| {
        let mut tid = tid_cell.get();
        if tid == VLC_THREAD_ID_UNINIT {
            tid = allocate_thread_id();
            tid_cell.set(tid);
        }
        tid as u64
    })
}

/// Sets the calling thread's name.
///
/// Mirrors `void (vlc_thread_set_name)(const char *name)` (`pthread_set_name_np(pthread_self(), name)`)
/// from `src/openbsd/thread.c`. Truncates at the first NUL byte (`'\0'`) to preserve C-string semantics.
pub fn vlc_thread_set_name(name: &str) {
    let c_prefix = match name.find('\0') {
        Some(idx) => &name[..idx],
        None => name,
    };
    THREAD_NAME.with(|slot| {
        *slot.borrow_mut() = Some(c_prefix.to_owned());
    });
}

/// Fallible wrapper around [`vlc_thread_set_name`] that rejects empty strings or interior NUL bytes.
pub fn vlc_thread_try_set_name(name: &str) -> VlcResult<()> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("thread name must not be empty".into()));
    }
    if name.contains('\0') {
        return Err(VlcError::InvalidArg(
            "thread name must not contain interior NUL bytes".into(),
        ));
    }
    vlc_thread_set_name(name);
    Ok(())
}

/// Returns the calling thread's configured name, falling back to `std::thread::current().name()`.
pub fn vlc_thread_get_name() -> Option<String> {
    THREAD_NAME.with(|slot| {
        if let Some(ref name) = *slot.borrow() {
            Some(name.clone())
        } else {
            std::thread::current().name().map(str::to_owned)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thread_id_is_cached_and_positive() {
        let first = vlc_thread_id();
        let second = vlc_thread_id();
        assert!(first >= 1);
        assert_eq!(first, second);
    }

    #[test]
    fn distinct_threads_receive_distinct_ids() {
        let main_id = vlc_thread_id();
        let h1 = std::thread::spawn(vlc_thread_id);
        let h2 = std::thread::spawn(vlc_thread_id);
        let id1 = h1.join().expect("thread 1 join");
        let id2 = h2.join().expect("thread 2 join");

        assert_ne!(main_id, id1);
        assert_ne!(main_id, id2);
        assert_ne!(id1, id2);
    }

    #[test]
    fn thread_set_name_is_thread_local_and_c_nul_terminated() {
        vlc_thread_set_name("vlc-openbsd\0trailing");
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-openbsd"));

        let spawned = std::thread::Builder::new()
            .name("std-worker".into())
            .spawn(|| {
                let initial = vlc_thread_get_name();
                vlc_thread_set_name("renamed-worker");
                let updated = vlc_thread_get_name();
                (initial, updated)
            })
            .expect("spawn named thread")
            .join()
            .expect("join named thread");

        assert_eq!(spawned.0.as_deref(), Some("std-worker"));
        assert_eq!(spawned.1.as_deref(), Some("renamed-worker"));
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-openbsd"));
    }

    #[test]
    fn try_set_name_validates_inputs() {
        assert!(matches!(
            vlc_thread_try_set_name(""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_thread_try_set_name("bad\0name"),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(vlc_thread_try_set_name("openbsd-demux"), Ok(()));
        assert_eq!(vlc_thread_get_name().as_deref(), Some("openbsd-demux"));
    }
}
