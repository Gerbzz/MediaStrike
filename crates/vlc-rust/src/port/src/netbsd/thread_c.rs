//! Pure-Rust port of `videolan/vlc` `src/netbsd/thread.c`.
//!
//! NetBSD specifics for threading: thread-local LWP thread identification
//! (`vlc_thread_id` / `_lwp_self`) and thread naming (`vlc_thread_set_name` /
//! `pthread_setname_np`).
//!
//! Upstream provenance:
//! - File: `src/netbsd/thread.c`
//! - Copyright (C) 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

/// NetBSD `lwpid_t` representation (`<sys/types.h>` / `<lwp.h>`).
pub type LwpId = i64;

/// Sentinel value indicating an uninitialized thread-local `lwpid_t` (`tid = -1`).
pub const LWPID_INVALID: LwpId = -1;

/// NetBSD `PTHREAD_MAX_NAMELEN_NP` buffer limit including the trailing NUL byte (`<pthread.h>`).
pub const PTHREAD_MAX_NAMELEN_NP: usize = 32;

static NEXT_LWP_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static CACHED_TID: Cell<LwpId> = const { Cell::new(LWPID_INVALID) };
    static THREAD_NAME: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn lwp_self() -> LwpId {
    let id = NEXT_LWP_ID.fetch_add(1, Ordering::Relaxed);
    LwpId::try_from(id).unwrap_or(LwpId::MAX)
}

/// Pure-Rust equivalent of `unsigned long vlc_thread_id(void)`.
///
/// Caches a unique per-thread LWP identifier in thread-local storage on first call
/// (mirroring `static _Thread_local lwpid_t tid = -1; if (unlikely(tid == -1)) tid = _lwp_self();`).
pub fn vlc_thread_id() -> u64 {
    CACHED_TID.with(|cell| {
        let mut tid = cell.get();
        if tid == LWPID_INVALID {
            tid = lwp_self();
            cell.set(tid);
        }
        tid as u64
    })
}

/// Formats a thread name truncated on a UTF-8 character boundary to fit NetBSD's
/// `PTHREAD_MAX_NAMELEN_NP - 1` (31-byte) `pthread_setname_np` payload limit.
pub fn format_pthread_name_np(name: &str) -> String {
    let max_bytes = PTHREAD_MAX_NAMELEN_NP.saturating_sub(1);
    if name.len() <= max_bytes {
        return name.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_owned()
}

/// Pure-Rust equivalent of `void (vlc_thread_set_name)(const char *name)`.
///
/// Records the calling thread's name in thread-local storage (mirroring
/// `pthread_setname_np(pthread_self(), "%s", (void *)name)`).
pub fn vlc_thread_set_name(name: &str) {
    THREAD_NAME.with(|cell| {
        *cell.borrow_mut() = Some(name.to_owned());
    });
}

/// Returns the thread name previously set via [`vlc_thread_set_name`], if any.
pub fn vlc_thread_get_name() -> Option<String> {
    THREAD_NAME.with(|cell| cell.borrow().clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn thread_id_is_cached_and_unique_across_threads() {
        let id1 = vlc_thread_id();
        let id2 = vlc_thread_id();
        assert!(id1 > 0);
        assert_eq!(id1, id2);

        let child_id = thread::spawn(vlc_thread_id)
            .join()
            .expect("child thread should join cleanly");
        assert!(child_id > 0);
        assert_ne!(id1, child_id);
    }

    #[test]
    fn thread_set_and_get_name_is_thread_local() {
        vlc_thread_set_name("vlc-netbsd-main");
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-netbsd-main"));

        let (child_initial, child_after) = thread::spawn(|| {
            let initial = vlc_thread_get_name();
            vlc_thread_set_name("vlc-netbsd-worker");
            (initial, vlc_thread_get_name())
        })
        .join()
        .expect("child thread should join cleanly");

        assert_eq!(child_initial, None);
        assert_eq!(child_after.as_deref(), Some("vlc-netbsd-worker"));
        assert_eq!(vlc_thread_get_name().as_deref(), Some("vlc-netbsd-main"));
    }

    #[test]
    fn netbsd_constants_and_pthread_name_truncation() {
        assert_eq!(LWPID_INVALID, -1);
        assert_eq!(PTHREAD_MAX_NAMELEN_NP, 32);

        assert_eq!(format_pthread_name_np("vlc-audio"), "vlc-audio");

        let long_ascii = "a".repeat(48);
        let truncated = format_pthread_name_np(&long_ascii);
        assert_eq!(truncated.len(), 31);

        // Multi-byte UTF-8 boundary check: 15 * 2-byte chars = 30 bytes + 1 * 2-byte char = 32 bytes.
        let utf8_name = "é".repeat(16);
        let truncated_utf8 = format_pthread_name_np(&utf8_name);
        assert_eq!(truncated_utf8.len(), 30);
        assert!(truncated_utf8.is_char_boundary(truncated_utf8.len()));
    }
}
