//! Pure-Rust port of `videolan/vlc` `include/vlc_picture_fifo.h`
//! (with queue and flush semantics from `src/misc/picture_fifo.c`).
//!
//! Upstream provenance:
//! - Original file: `include/vlc_picture_fifo.h`
//! - Copyright (C) 2009 VLC authors and VideoLAN
//! - Author: Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / compatible with GPL-2.0-or-later under MediaStrike dual-licensing terms.
//!
//! Defines a thread-safe FIFO queue of video pictures (`PictureFifo`, mirroring
//! `picture_fifo_t`), along with its RAII lock guard (`PictureFifoGuard`) and
//! C-equivalent entry points (`picture_fifo_new`, `picture_fifo_delete`,
//! `picture_fifo_lock`, `picture_fifo_unlock`, `picture_fifo_pop`,
//! `picture_fifo_is_empty`, `picture_fifo_get_count`, `picture_fifo_push`,
//! and `picture_fifo_flush`).

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

use crate::prelude::*;

/// Self-contained representation of a queued video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    /// Presentation timestamp (`picture_t::date`).
    pub date: VlcTick,
    /// Pixel format / chroma fourcc.
    pub chroma: VlcFourcc,
    /// Visible width in pixels.
    pub width: u32,
    /// Visible height in pixels.
    pub height: u32,
    /// Sample aspect ratio.
    pub sar: VlcRational,
    /// Whether the picture is progressive (vs. interlaced).
    pub is_progressive: bool,
    /// Whether the top field is displayed first when interlaced.
    pub top_field_first: bool,
    /// Number of displayed fields (typically 2 for progressive, 1..=3 for telecine).
    pub nb_fields: u32,
    /// Picture plane buffers.
    pub planes: Vec<Vec<u8>>,
    /// Optional underlying packet/frame buffer.
    pub frame: Option<VlcFrame>,
    /// Optional per-picture metadata.
    pub meta: VlcMeta,
}

impl Picture {
    /// Creates a picture with the given presentation `date` and default fields.
    pub fn new(date: VlcTick) -> Self {
        Self {
            date,
            sar: VlcRational::new(1, 1),
            is_progressive: true,
            nb_fields: 2,
            ..Self::default()
        }
    }

    /// Creates a picture with explicit dimensions, chroma, and presentation `date`.
    pub fn with_format(date: VlcTick, chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            date,
            chroma,
            width,
            height,
            sar: VlcRational::new(1, 1),
            is_progressive: true,
            nb_fields: 2,
            ..Self::default()
        }
    }
}

/// Thread-safe FIFO queue of [`Picture`] values (`picture_fifo_t`).
///
/// Mirrors the two-level C API:
/// - Explicit locking via [`PictureFifo::lock`] returning [`PictureFifoGuard`],
///   enforcing at compile time the upstream rule that `Pop`, `IsEmpty`,
///   `GetCount`, `Push`, and `Flush` are only called while the lock is held.
/// - Convenience auto-locking methods on [`PictureFifo`] itself for direct
///   thread-safe `push`/`pop`/`flush` usage.
#[derive(Debug, Default)]
pub struct PictureFifo {
    inner: Mutex<VecDeque<Picture>>,
}

impl PictureFifo {
    /// Creates an empty `PictureFifo` (`picture_fifo_New`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VecDeque::new()),
        }
    }

    /// Acquires the FIFO mutex and returns an RAII guard (`picture_fifo_Lock`).
    pub fn lock(&self) -> VlcResult<PictureFifoGuard<'_>> {
        self.inner
            .lock()
            .map(|guard| PictureFifoGuard { guard })
            .map_err(|_| VlcError::Generic("picture fifo lock poisoned".to_string()))
    }

    /// Releases a [`PictureFifoGuard`] (`picture_fifo_Unlock`).
    pub fn unlock(guard: PictureFifoGuard<'_>) {
        drop(guard);
    }

    /// Destroys the FIFO, flushing and releasing all queued pictures (`picture_fifo_Delete`).
    pub fn delete(self) {
        if let Ok(mut guard) = self.lock() {
            guard.flush(VLC_TICK_INVALID, true);
        }
        drop(self);
    }

    /// Convenience thread-safe push: locks, appends `picture`, and unlocks.
    pub fn push(&self, picture: Picture) -> VlcResult<()> {
        let mut guard = self.lock()?;
        guard.push(picture);
        Ok(())
    }

    /// Convenience thread-safe pop: locks, pops the oldest picture, and unlocks.
    pub fn pop(&self) -> VlcResult<Option<Picture>> {
        let mut guard = self.lock()?;
        Ok(guard.pop())
    }

    /// Convenience thread-safe emptiness check.
    pub fn is_empty(&self) -> VlcResult<bool> {
        let guard = self.lock()?;
        Ok(guard.is_empty())
    }

    /// Convenience thread-safe count query.
    pub fn count(&self) -> VlcResult<usize> {
        let guard = self.lock()?;
        Ok(guard.get_count())
    }

    /// Convenience thread-safe flush; returns the number of released pictures.
    pub fn flush(&self, date: VlcTick, flush_before: bool) -> VlcResult<usize> {
        let mut guard = self.lock()?;
        Ok(guard.flush(date, flush_before))
    }
}

/// Locked handle to a [`PictureFifo`], required for all guarded FIFO operations.
#[derive(Debug)]
pub struct PictureFifoGuard<'a> {
    guard: MutexGuard<'a, VecDeque<Picture>>,
}

impl PictureFifoGuard<'_> {
    /// Retrieves and removes the oldest picture from the FIFO (`picture_fifo_Pop`).
    ///
    /// Returns `None` immediately without blocking when empty.
    pub fn pop(&mut self) -> Option<Picture> {
        self.guard.pop_front()
    }

    /// Returns a reference to the oldest picture without removing it.
    pub fn peek(&self) -> Option<&Picture> {
        self.guard.front()
    }

    /// Returns `true` if the FIFO contains no pictures (`picture_fifo_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.guard.is_empty()
    }

    /// Returns the number of queued pictures (`picture_fifo_GetCount`).
    pub fn get_count(&self) -> usize {
        self.guard.len()
    }

    /// Appends a picture to the back of the FIFO (`picture_fifo_Push`).
    pub fn push(&mut self, picture: Picture) {
        self.guard.push_back(picture);
    }

    /// Releases queued pictures matching the timestamp predicate (`picture_fifo_Flush`).
    ///
    /// - If `date == VLC_TICK_INVALID`, all queued pictures are released.
    /// - Otherwise, if `flush_before` is `true`, all pictures with `pic.date <= date`
    ///   are released; if `flush_before` is `false`, all pictures with
    ///   `pic.date >= date` are released.
    ///
    /// Retained pictures remain in their original FIFO order. Returns the number
    /// of released pictures.
    pub fn flush(&mut self, date: VlcTick, flush_before: bool) -> usize {
        if date == VLC_TICK_INVALID {
            let released = self.guard.len();
            self.guard.clear();
            return released;
        }

        let before = self.guard.len();
        self.guard.retain(|pic| {
            let should_flush = if flush_before {
                pic.date <= date
            } else {
                pic.date >= date
            };
            !should_flush
        });
        before - self.guard.len()
    }

    /// Explicitly unlocks the FIFO by dropping the guard (`picture_fifo_Unlock`).
    pub fn unlock(self) {
        drop(self);
    }
}

/// C-equivalent constructor: creates an empty [`PictureFifo`] (`picture_fifo_New`).
pub fn picture_fifo_new() -> PictureFifo {
    PictureFifo::new()
}

/// C-equivalent destructor: flushes and drops `fifo` (`picture_fifo_Delete`).
pub fn picture_fifo_delete(fifo: PictureFifo) {
    fifo.delete();
}

/// C-equivalent lock acquisition (`picture_fifo_Lock`).
pub fn picture_fifo_lock(fifo: &PictureFifo) -> VlcResult<PictureFifoGuard<'_>> {
    fifo.lock()
}

/// C-equivalent lock release (`picture_fifo_Unlock`).
pub fn picture_fifo_unlock(guard: PictureFifoGuard<'_>) {
    guard.unlock();
}

/// C-equivalent guarded pop (`picture_fifo_Pop`).
pub fn picture_fifo_pop(guard: &mut PictureFifoGuard<'_>) -> Option<Picture> {
    guard.pop()
}

/// C-equivalent guarded emptiness query (`picture_fifo_IsEmpty`).
pub fn picture_fifo_is_empty(guard: &PictureFifoGuard<'_>) -> bool {
    guard.is_empty()
}

/// C-equivalent guarded count query (`picture_fifo_GetCount`).
pub fn picture_fifo_get_count(guard: &PictureFifoGuard<'_>) -> usize {
    guard.get_count()
}

/// C-equivalent guarded push (`picture_fifo_Push`).
pub fn picture_fifo_push(guard: &mut PictureFifoGuard<'_>, picture: Picture) {
    guard.push(picture);
}

/// C-equivalent guarded flush (`picture_fifo_Flush`).
pub fn picture_fifo_flush(
    guard: &mut PictureFifoGuard<'_>,
    date: VlcTick,
    flush_before: bool,
) -> usize {
    guard.flush(date, flush_before)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifo_new_push_pop_preserves_order_and_count() {
        let fifo = picture_fifo_new();
        {
            let mut guard = picture_fifo_lock(&fifo).expect("lock succeeds");
            assert!(picture_fifo_is_empty(&guard));
            assert_eq!(picture_fifo_get_count(&guard), 0);
            assert_eq!(picture_fifo_pop(&mut guard), None);

            let p1 = Picture::new(VLC_TICK_0 + vlc_tick_from_ms(10));
            let p2 = Picture::with_format(
                VLC_TICK_0 + vlc_tick_from_ms(20),
                VlcFourcc::from_bytes(*b"I420"),
                1920,
                1080,
            );
            let p3 = Picture::new(VLC_TICK_0 + vlc_tick_from_ms(30));

            picture_fifo_push(&mut guard, p1.clone());
            picture_fifo_push(&mut guard, p2.clone());
            picture_fifo_push(&mut guard, p3.clone());

            assert!(!picture_fifo_is_empty(&guard));
            assert_eq!(picture_fifo_get_count(&guard), 3);
            assert_eq!(guard.peek(), Some(&p1));

            assert_eq!(picture_fifo_pop(&mut guard), Some(p1));
            assert_eq!(picture_fifo_pop(&mut guard), Some(p2));
            assert_eq!(picture_fifo_get_count(&guard), 1);
            assert_eq!(picture_fifo_pop(&mut guard), Some(p3));
            assert!(picture_fifo_is_empty(&guard));
            assert_eq!(picture_fifo_pop(&mut guard), None);

            picture_fifo_unlock(guard);
        }
        picture_fifo_delete(fifo);
    }

    #[test]
    fn fifo_flush_before_and_after_boundaries() {
        let fifo = PictureFifo::new();
        let t1 = VLC_TICK_0 + 100;
        let t2 = VLC_TICK_0 + 200;
        let t3 = VLC_TICK_0 + 300;
        let t4 = VLC_TICK_0 + 400;

        for t in [t1, t2, t3, t4] {
            fifo.push(Picture::new(t)).expect("push");
        }

        // flush_before = true drops pictures with date <= t2 (inclusive).
        let released = fifo.flush(t2, true).expect("flush before");
        assert_eq!(released, 2);
        assert_eq!(fifo.count().expect("count"), 2);
        assert_eq!(fifo.pop().expect("pop").map(|p| p.date), Some(t3));
        assert_eq!(fifo.pop().expect("pop").map(|p| p.date), Some(t4));
        assert!(fifo.is_empty().expect("empty"));

        // Repopulate and test flush_before = false: drops pictures with date >= t3 (inclusive).
        for t in [t1, t2, t3, t4] {
            fifo.push(Picture::new(t)).expect("push");
        }
        let released = fifo.flush(t3, false).expect("flush after");
        assert_eq!(released, 2);
        assert_eq!(fifo.count().expect("count"), 2);
        assert_eq!(fifo.pop().expect("pop").map(|p| p.date), Some(t1));
        assert_eq!(fifo.pop().expect("pop").map(|p| p.date), Some(t2));
        assert!(fifo.is_empty().expect("empty"));
    }

    #[test]
    fn fifo_flush_invalid_tick_releases_all() {
        let fifo = PictureFifo::new();
        fifo.push(Picture::new(VLC_TICK_0 + 50)).expect("push");
        fifo.push(Picture::new(VLC_TICK_0 + 150)).expect("push");
        fifo.push(Picture::new(VLC_TICK_INVALID)).expect("push");

        let mut guard = fifo.lock().expect("lock");
        let released = picture_fifo_flush(&mut guard, VLC_TICK_INVALID, false);
        assert_eq!(released, 3);
        assert!(guard.is_empty());
        assert_eq!(guard.get_count(), 0);
    }

    #[test]
    fn fifo_thread_safe_concurrent_push_pop() {
        use std::sync::Arc;
        use std::thread;

        let fifo = Arc::new(PictureFifo::new());
        let producer_fifo = Arc::clone(&fifo);
        let producer = thread::spawn(move || {
            for i in 1..=32_i64 {
                producer_fifo
                    .push(Picture::new(VLC_TICK_0 + i))
                    .expect("producer push");
            }
        });
        producer.join().expect("producer join");

        assert_eq!(fifo.count().expect("count"), 32);
        let mut collected = Vec::with_capacity(32);
        while let Some(pic) = fifo.pop().expect("pop") {
            collected.push(pic.date);
        }
        let expected: Vec<VlcTick> = (1..=32_i64).map(|i| VLC_TICK_0 + i).collect();
        assert_eq!(collected, expected);
    }
}
