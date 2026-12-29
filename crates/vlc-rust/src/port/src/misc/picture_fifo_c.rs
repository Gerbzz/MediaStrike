//! Pure-Rust port of `videolan/vlc` `src/misc/picture_fifo.c` (`picture_fifo_t`).
//!
//! Upstream provenance:
//! - Source: `src/misc/picture_fifo.c` (with public contract in `include/vlc_picture_fifo.h`)
//! - Copyright (C) 2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, TryLockError};

use crate::prelude::*;

/// Minimal safe representation of a VLC video picture (`picture_t`) needed for
/// `picture_fifo_t` queueing and timestamp-based flushing.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Presentation timestamp (`picture_t::date`).
    pub date: VlcTick,
    /// Pixel format / chroma fourcc.
    pub fourcc: VlcFourcc,
    /// Picture width in pixels.
    pub width: u32,
    /// Picture height in pixels.
    pub height: u32,
    /// Backing frame payload / timing metadata.
    pub frame: VlcFrame,
    /// Force display flag (`b_force`).
    pub force: bool,
    /// Progressive frame flag (`b_progressive`).
    pub progressive: bool,
    /// Top field first flag (`b_top_field_first`).
    pub top_field_first: bool,
    /// Left eye multiview flag (`b_multiview_left_eye`).
    pub multiview_left_eye: bool,
    /// Number of displayed fields (`i_nb_fields`).
    pub nb_fields: u32,
    /// Optional chained next picture (`p_next`).
    pub next: Option<Box<Picture>>,
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            fourcc: VlcFourcc::default(),
            width: 0,
            height: 0,
            frame: VlcFrame::new(Vec::new()),
            force: false,
            progressive: false,
            top_field_first: false,
            multiview_left_eye: false,
            nb_fields: 2,
            next: None,
        }
    }
}

impl Picture {
    /// Creates a new unchained picture with the given presentation timestamp.
    pub fn new(date: VlcTick) -> Self {
        Self {
            date,
            ..Self::default()
        }
    }

    /// Creates a new unchained picture with explicit format dimensions and frame data.
    pub fn with_frame(
        date: VlcTick,
        fourcc: VlcFourcc,
        width: u32,
        height: u32,
        frame: VlcFrame,
    ) -> Self {
        Self {
            date,
            fourcc,
            width,
            height,
            frame,
            ..Self::default()
        }
    }

    /// Returns `true` if this picture has chained pictures (`picture_HasChainedPics`).
    pub fn has_chained_pics(&self) -> bool {
        self.next.is_some()
    }
}

/// Checks whether a picture has other pictures linked (`picture_HasChainedPics`).
pub fn picture_has_chained_pics(picture: &Picture) -> bool {
    picture.has_chained_pics()
}

/// Releases a picture reference (`picture_Release`).
pub fn picture_release(picture: Picture) {
    drop(picture);
}

/// Intrusive-equivalent singly-ended FIFO picture chain (`vlc_picture_chain_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PictureChain {
    pics: VecDeque<Picture>,
}

impl PictureChain {
    /// Creates and initializes an empty picture chain (`vlc_picture_chain_Init`).
    pub fn new() -> Self {
        Self {
            pics: VecDeque::new(),
        }
    }

    /// Resets the picture chain to empty (`vlc_picture_chain_Init`).
    pub fn init(&mut self) {
        self.pics.clear();
    }

    /// Returns `true` if the chain holds no pictures (`vlc_picture_chain_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.pics.is_empty()
    }

    /// Returns `true` if the chain holds more than one picture (`vlc_picture_chain_HasNext`).
    pub fn has_next(&self) -> bool {
        self.pics.len() > 1
    }

    /// Returns the number of pictures in the chain.
    pub fn len(&self) -> usize {
        self.pics.len()
    }

    /// Pops and returns the front picture from the chain (`vlc_picture_chain_PopFront`).
    pub fn pop_front(&mut self) -> Option<Picture> {
        let mut pic = self.pics.pop_front()?;
        pic.next = None;
        Some(pic)
    }

    /// Peeks at the front picture without removing it (`vlc_picture_chain_PeekFront`).
    pub fn peek_front(&self) -> Option<&Picture> {
        self.pics.front()
    }

    /// Appends a single unchained picture to the tail of the chain (`vlc_picture_chain_Append`).
    pub fn append(&mut self, mut pic: Picture) {
        assert!(
            !picture_has_chained_pics(&pic),
            "cannot append a picture with chained pictures"
        );
        pic.next = None;
        self.pics.push_back(pic);
    }

    /// Moves all pictures from `self` into `out` and clears `self` (`vlc_picture_chain_GetAndClear`).
    pub fn get_and_clear(&mut self, out: &mut PictureChain) {
        *out = std::mem::take(self);
    }
}

/// Internal unlocked state of `PictureFifo`, mirroring `struct picture_fifo_t`.
#[derive(Debug, Default)]
struct PictureFifoInner {
    pics: PictureChain,
    count: usize,
}

/// Resets the FIFO chain and count (`PictureFifoReset`).
fn picture_fifo_reset(inner: &mut PictureFifoInner) {
    inner.pics.init();
    inner.count = 0;
}

/// Appends an unchained picture to the FIFO (`PictureFifoPush`).
fn picture_fifo_push_inner(inner: &mut PictureFifoInner, picture: Picture) {
    assert!(
        !picture_has_chained_pics(&picture),
        "cannot push a picture with chained pictures into picture_fifo"
    );
    inner.pics.append(picture);
    inner.count += 1;
}

/// Thread-safe picture FIFO handle (`picture_fifo_t`).
///
/// Mirrors VLC's explicit locking discipline: callers acquire a [`PictureFifoGuard`]
/// via [`PictureFifo::lock`] (or [`picture_fifo_lock`]) before performing `push`,
/// `pop`, `is_empty`, `get_count`, or `flush`, proving lock ownership at compile time
/// in place of runtime `vlc_mutex_assert`.
#[derive(Debug, Default)]
pub struct PictureFifo {
    lock: Mutex<PictureFifoInner>,
}

/// Locked guard for [`PictureFifo`], providing access to all locked FIFO operations.
#[derive(Debug)]
pub struct PictureFifoGuard<'a> {
    inner: MutexGuard<'a, PictureFifoInner>,
}

impl PictureFifo {
    /// Creates an empty `PictureFifo` (`picture_fifo_New`).
    pub fn new() -> Self {
        let mut inner = PictureFifoInner::default();
        picture_fifo_reset(&mut inner);
        Self {
            lock: Mutex::new(inner),
        }
    }

    /// Acquires the FIFO mutex and returns a guard for FIFO operations (`picture_fifo_Lock`).
    pub fn lock(&self) -> PictureFifoGuard<'_> {
        let guard = self
            .lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        PictureFifoGuard { inner: guard }
    }

    /// Attempts to acquire the FIFO mutex without blocking.
    pub fn try_lock(&self) -> VlcResult<PictureFifoGuard<'_>> {
        match self.lock.try_lock() {
            Ok(guard) => Ok(PictureFifoGuard { inner: guard }),
            Err(TryLockError::WouldBlock) => Err(VlcError::Timeout),
            Err(TryLockError::Poisoned(poisoned)) => Ok(PictureFifoGuard {
                inner: poisoned.into_inner(),
            }),
        }
    }

    /// Releases the FIFO mutex guard (`picture_fifo_Unlock`).
    pub fn unlock(guard: PictureFifoGuard<'_>) {
        drop(guard);
    }

    /// Flushes all queued pictures and destroys the FIFO (`picture_fifo_Delete`).
    pub fn delete(self) {
        {
            let mut guard = self.lock();
            guard.flush(VLC_TICK_INVALID, true);
        }
        drop(self);
    }
}

impl<'a> PictureFifoGuard<'a> {
    /// Pushes a single unchained picture onto the back of the FIFO (`picture_fifo_Push`).
    pub fn push(&mut self, picture: Picture) {
        picture_fifo_push_inner(&mut self.inner, picture);
    }

    /// Pops and returns the oldest picture from the front of the FIFO (`picture_fifo_Pop`).
    ///
    /// Returns `None` immediately if the FIFO is empty.
    pub fn pop(&mut self) -> Option<Picture> {
        let pic = self.inner.pics.pop_front();
        if pic.is_some() {
            self.inner.count -= 1;
        }
        pic
    }

    /// Returns `true` if the FIFO contains no pictures (`picture_fifo_IsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.inner.pics.is_empty()
    }

    /// Returns the number of pictures currently queued in the FIFO (`picture_fifo_GetCount`).
    pub fn get_count(&self) -> usize {
        self.inner.count
    }

    /// Flushes and releases pictures according to `date` and `flush_before` (`picture_fifo_Flush`).
    ///
    /// - If `date == VLC_TICK_INVALID`, all pictures in the FIFO are released.
    /// - If `flush_before` is `true`, all pictures with `picture.date <= date` are released.
    /// - If `flush_before` is `false`, all pictures with `picture.date >= date` are released.
    pub fn flush(&mut self, date: VlcTick, flush_before: bool) {
        let mut flush_chain = PictureChain::new();
        self.inner.count = 0;

        if date == VLC_TICK_INVALID {
            self.inner.pics.get_and_clear(&mut flush_chain);
        } else {
            let mut filter_chain = PictureChain::new();
            self.inner.pics.get_and_clear(&mut filter_chain);

            while let Some(picture) = filter_chain.pop_front() {
                if (flush_before && picture.date <= date)
                    || (!flush_before && picture.date >= date)
                {
                    flush_chain.append(picture);
                } else {
                    picture_fifo_push_inner(&mut self.inner, picture);
                }
            }
        }

        while let Some(picture) = flush_chain.pop_front() {
            picture_release(picture);
        }
    }
}

/// Creates an empty `PictureFifo` (`picture_fifo_New`).
pub fn picture_fifo_new() -> PictureFifo {
    PictureFifo::new()
}

/// Destroys a `PictureFifo`, releasing all queued pictures (`picture_fifo_Delete`).
pub fn picture_fifo_delete(fifo: PictureFifo) {
    fifo.delete();
}

/// Locks the `PictureFifo` (`picture_fifo_Lock`).
pub fn picture_fifo_lock(fifo: &PictureFifo) -> PictureFifoGuard<'_> {
    fifo.lock()
}

/// Unlocks the `PictureFifo` (`picture_fifo_Unlock`).
pub fn picture_fifo_unlock(guard: PictureFifoGuard<'_>) {
    PictureFifo::unlock(guard);
}

/// Saves a picture into the locked FIFO (`picture_fifo_Push`).
pub fn picture_fifo_push(guard: &mut PictureFifoGuard<'_>, picture: Picture) {
    guard.push(picture);
}

/// Retrieves the front picture from the locked FIFO, or `None` if empty (`picture_fifo_Pop`).
pub fn picture_fifo_pop(guard: &mut PictureFifoGuard<'_>) -> Option<Picture> {
    guard.pop()
}

/// Returns whether the locked FIFO is empty (`picture_fifo_IsEmpty`).
pub fn picture_fifo_is_empty(guard: &PictureFifoGuard<'_>) -> bool {
    guard.is_empty()
}

/// Returns the number of pictures queued in the locked FIFO (`picture_fifo_GetCount`).
pub fn picture_fifo_get_count(guard: &PictureFifoGuard<'_>) -> usize {
    guard.get_count()
}

/// Flushes pictures from the locked FIFO matching the `date` / `flush_before` rule (`picture_fifo_Flush`).
pub fn picture_fifo_flush(guard: &mut PictureFifoGuard<'_>, date: VlcTick, flush_before: bool) {
    guard.flush(date, flush_before);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fifo_push_pop_and_count_order() {
        let fifo = picture_fifo_new();
        let mut guard = picture_fifo_lock(&fifo);

        assert!(picture_fifo_is_empty(&guard));
        assert_eq!(picture_fifo_get_count(&guard), 0);
        assert_eq!(picture_fifo_pop(&mut guard), None);

        let d1 = VLC_TICK_0 + vlc_tick_from_ms(10);
        let d2 = VLC_TICK_0 + vlc_tick_from_ms(20);
        let d3 = VLC_TICK_0 + vlc_tick_from_ms(30);

        picture_fifo_push(&mut guard, Picture::new(d1));
        picture_fifo_push(&mut guard, Picture::new(d2));
        picture_fifo_push(&mut guard, Picture::new(d3));

        assert!(!picture_fifo_is_empty(&guard));
        assert_eq!(picture_fifo_get_count(&guard), 3);

        assert_eq!(picture_fifo_pop(&mut guard).map(|p| p.date), Some(d1));
        assert_eq!(picture_fifo_get_count(&guard), 2);
        assert_eq!(picture_fifo_pop(&mut guard).map(|p| p.date), Some(d2));
        assert_eq!(picture_fifo_pop(&mut guard).map(|p| p.date), Some(d3));
        assert_eq!(picture_fifo_pop(&mut guard), None);
        assert!(picture_fifo_is_empty(&guard));
        assert_eq!(picture_fifo_get_count(&guard), 0);

        picture_fifo_unlock(guard);
        picture_fifo_delete(fifo);
    }

    #[test]
    fn test_fifo_flush_before_and_after_boundaries() {
        let fifo = picture_fifo_new();
        let mut guard = picture_fifo_lock(&fifo);

        for ms in [100, 200, 300, 400] {
            picture_fifo_push(&mut guard, Picture::new(VLC_TICK_0 + vlc_tick_from_ms(ms)));
        }
        assert_eq!(picture_fifo_get_count(&guard), 4);

        // Flush <= 200 ms: removes 100 ms and 200 ms, preserves 300 ms and 400 ms in FIFO order.
        picture_fifo_flush(&mut guard, VLC_TICK_0 + vlc_tick_from_ms(200), true);
        assert_eq!(picture_fifo_get_count(&guard), 2);

        // Append 500 ms, then flush >= 400 ms: removes 400 ms and 500 ms, leaving only 300 ms.
        picture_fifo_push(&mut guard, Picture::new(VLC_TICK_0 + vlc_tick_from_ms(500)));
        assert_eq!(picture_fifo_get_count(&guard), 3);

        picture_fifo_flush(&mut guard, VLC_TICK_0 + vlc_tick_from_ms(400), false);
        assert_eq!(picture_fifo_get_count(&guard), 1);
        assert_eq!(
            picture_fifo_pop(&mut guard).map(|p| p.date),
            Some(VLC_TICK_0 + vlc_tick_from_ms(300))
        );
        assert!(picture_fifo_is_empty(&guard));
    }

    #[test]
    fn test_fifo_flush_invalid_clears_all() {
        let fifo = picture_fifo_new();
        {
            let mut guard = picture_fifo_lock(&fifo);
            picture_fifo_push(&mut guard, Picture::new(VLC_TICK_0 + 1));
            picture_fifo_push(&mut guard, Picture::new(VLC_TICK_0 + 2));
            assert_eq!(picture_fifo_get_count(&guard), 2);

            picture_fifo_flush(&mut guard, VLC_TICK_INVALID, false);
            assert!(picture_fifo_is_empty(&guard));
            assert_eq!(picture_fifo_get_count(&guard), 0);
        }
        picture_fifo_delete(fifo);
    }

    #[test]
    #[should_panic(expected = "chained")]
    fn test_push_chained_picture_panics() {
        let fifo = picture_fifo_new();
        let mut guard = picture_fifo_lock(&fifo);
        let mut pic = Picture::new(VLC_TICK_0);
        pic.next = Some(Box::new(Picture::new(VLC_TICK_0 + 1)));
        assert!(picture_has_chained_pics(&pic));
        picture_fifo_push(&mut guard, pic);
    }

    #[test]
    fn test_try_lock_returns_timeout_when_locked() {
        let fifo = PictureFifo::new();
        let _guard = fifo.lock();
        assert_eq!(fifo.try_lock().unwrap_err(), VlcError::Timeout);
    }
}
