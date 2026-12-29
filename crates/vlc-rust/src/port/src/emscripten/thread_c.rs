//! Pure-Rust port of `videolan/vlc` `src/emscripten/thread.c`.
//!
//! Upstream provenance:
//! - Source: `src/emscripten/thread.c`
//! - Copyright (C) 2021 - VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::sync::atomic::{AtomicU64, Ordering};

use crate::prelude::*;

// Mirrors upstream `static_assert(sizeof(pthread_t) <= sizeof(unsigned long), ...)`,
// ensuring pointer-sized thread handles always fit without truncation in `u64`.
const _: () = assert!(
    std::mem::size_of::<usize>() <= std::mem::size_of::<u64>(),
    "invalid thread handle size"
);

static NEXT_THREAD_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static CURRENT_THREAD_ID: u64 = allocate_thread_id();
}

fn allocate_thread_id() -> u64 {
    loop {
        let id = NEXT_THREAD_ID.fetch_add(1, Ordering::Relaxed);
        if id != 0 {
            return id;
        }
    }
}

/// Returns a non-zero unique identifier for the calling thread.
///
/// Mirrors `vlc_thread_id(void)` from `src/emscripten/thread.c` (and the contract
/// documented in `include/vlc_threads.h`): the returned value is non-zero,
/// remains constant for the lifetime of the thread, and is distinct across all
/// concurrent threads.
pub fn vlc_thread_id() -> u64 {
    CURRENT_THREAD_ID.with(|&id| id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::thread;

    #[test]
    fn thread_id_is_nonzero_and_stable() {
        let first = vlc_thread_id();
        let second = vlc_thread_id();
        assert_ne!(first, 0);
        assert_eq!(first, second);
    }

    #[test]
    fn distinct_threads_receive_distinct_ids() {
        let main_id = vlc_thread_id();
        let handles: Vec<_> = (0..4)
            .map(|_| {
                thread::spawn(|| {
                    let a = vlc_thread_id();
                    let b = vlc_thread_id();
                    assert_eq!(a, b);
                    a
                })
            })
            .collect();

        let mut ids = HashSet::from([main_id]);
        for h in handles {
            let tid = h.join().expect("worker thread should not panic");
            assert_ne!(tid, 0);
            assert!(ids.insert(tid), "duplicate thread id: {tid}");
        }
        assert_eq!(ids.len(), 5);
    }

    #[test]
    fn allocator_produces_monotonic_nonzero_ids() {
        let a = allocate_thread_id();
        let b = allocate_thread_id();
        assert_ne!(a, 0);
        assert_ne!(b, 0);
        assert_ne!(a, b);
    }
}
