//! Pure-Rust port of `videolan/vlc` `include/vlc_timestamp_helper.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_timestamp_helper.h` (`videolan/vlc`)
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - Author: Felix Abecassis <felix.abecassis@gmail.com>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! Implementation of a circular buffer of timestamps (`VlcTick`) with
//! overwriting of older values. Used as a workaround when decoders (such as
//! MediaCodec) expose only a single timestamp type and may silently drop frames
//! or reorder outputs, requiring bounded storage that discards stale entries
//! instead of growing unboundedly.

use crate::prelude::*;

/// Circular FIFO buffer of [`VlcTick`] timestamps that overwrites the oldest
/// entry when full.
///
/// Direct safe-Rust equivalent of `timestamp_fifo_t` from
/// `include/vlc_timestamp_helper.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimestampFifo {
    begin: u32,
    size: u32,
    capacity: u32,
    buffer: Vec<VlcTick>,
}

/// C-style type alias for `timestamp_fifo_t`.
#[allow(non_camel_case_types)]
pub type timestamp_fifo_t = TimestampFifo;

impl TimestampFifo {
    /// Creates a new [`TimestampFifo`] with the given `capacity`.
    ///
    /// Returns [`VlcError::NoMem`] if the backing buffer cannot be allocated.
    pub fn try_new(capacity: u32) -> VlcResult<Self> {
        let cap_usize = usize::try_from(capacity).map_err(|_| VlcError::NoMem)?;
        let mut buffer = Vec::new();
        buffer
            .try_reserve_exact(cap_usize)
            .map_err(|_| VlcError::NoMem)?;
        buffer.resize(cap_usize, VLC_TICK_INVALID);
        Ok(Self {
            begin: 0,
            size: 0,
            capacity,
            buffer,
        })
    }

    /// Creates a new [`TimestampFifo`] with the given `capacity`.
    ///
    /// Equivalent to `timestamp_FifoNew(capacity)` (infallible in standard
    /// Rust allocation contexts; see [`Self::try_new`] for fallible creation).
    pub fn new(capacity: u32) -> Self {
        let buffer = vec![VLC_TICK_INVALID; capacity as usize];
        Self {
            begin: 0,
            size: 0,
            capacity,
            buffer,
        }
    }

    /// Returns the maximum number of timestamps the FIFO can hold.
    #[inline]
    pub const fn capacity(&self) -> u32 {
        self.capacity
    }

    /// Returns the number of timestamps currently stored in the FIFO.
    #[inline]
    pub const fn len(&self) -> u32 {
        self.size
    }

    /// Returns `true` if the FIFO contains no timestamps (`timestamp_FifoIsEmpty`).
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.size == 0
    }

    /// Returns `true` if the FIFO has reached its capacity (`timestamp_FifoIsFull`).
    #[inline]
    pub const fn is_full(&self) -> bool {
        self.size == self.capacity
    }

    /// Removes all timestamps from the FIFO without deallocating its buffer
    /// (`timestamp_FifoEmpty`).
    #[inline]
    pub fn empty(&mut self) {
        self.size = 0;
    }

    /// Alias for [`Self::empty`].
    #[inline]
    pub fn clear(&mut self) {
        self.empty();
    }

    /// Pushes a timestamp `ts` into the FIFO (`timestamp_FifoPut`).
    ///
    /// When the FIFO is already full, the oldest stored timestamp is
    /// overwritten and the read cursor advances by one slot. If `capacity == 0`,
    /// this is a no-op.
    #[inline]
    pub fn put(&mut self, ts: VlcTick) {
        if self.capacity == 0 {
            return;
        }
        let cap = u64::from(self.capacity);
        let end = ((u64::from(self.begin) + u64::from(self.size)) % cap) as usize;
        self.buffer[end] = ts;
        if !self.is_full() {
            self.size += 1;
        } else {
            self.begin = ((u64::from(self.begin) + 1) % cap) as u32;
        }
    }

    /// Pops and returns the oldest timestamp from the FIFO (`timestamp_FifoGet`).
    ///
    /// Returns [`VLC_TICK_INVALID`] if the FIFO is empty.
    #[inline]
    pub fn get(&mut self) -> VlcTick {
        if self.is_empty() || self.capacity == 0 {
            return VLC_TICK_INVALID;
        }
        let result = self.buffer[self.begin as usize];
        self.begin = ((u64::from(self.begin) + 1) % u64::from(self.capacity)) as u32;
        self.size -= 1;
        result
    }

    /// Pops and returns the oldest timestamp as `Option<VlcTick>`, returning
    /// `None` when the FIFO is empty.
    #[inline]
    pub fn pop(&mut self) -> Option<VlcTick> {
        if self.is_empty() || self.capacity == 0 {
            None
        } else {
            Some(self.get())
        }
    }

    /// Returns the oldest timestamp without removing it, or `None` if empty.
    #[inline]
    pub fn peek(&self) -> Option<VlcTick> {
        if self.is_empty() || self.capacity == 0 {
            None
        } else {
            Some(self.buffer[self.begin as usize])
        }
    }
}

/// Allocates a boxed [`TimestampFifo`] (`timestamp_FifoNew`).
#[allow(non_snake_case)]
pub fn timestamp_FifoNew(capacity: u32) -> Option<Box<TimestampFifo>> {
    TimestampFifo::try_new(capacity).ok().map(Box::new)
}

/// Releases a boxed [`TimestampFifo`] (`timestamp_FifoRelease`).
#[allow(non_snake_case)]
#[inline]
pub fn timestamp_FifoRelease(fifo: Box<TimestampFifo>) {
    drop(fifo);
}

/// Returns `true` if `fifo` is empty (`timestamp_FifoIsEmpty`).
#[allow(non_snake_case)]
#[inline]
pub fn timestamp_FifoIsEmpty(fifo: &TimestampFifo) -> bool {
    fifo.is_empty()
}

/// Returns `true` if `fifo` is full (`timestamp_FifoIsFull`).
#[allow(non_snake_case)]
#[inline]
pub fn timestamp_FifoIsFull(fifo: &TimestampFifo) -> bool {
    fifo.is_full()
}

/// Empties `fifo` (`timestamp_FifoEmpty`).
#[allow(non_snake_case)]
#[inline]
pub fn timestamp_FifoEmpty(fifo: &mut TimestampFifo) {
    fifo.empty();
}

/// Inserts `ts` into `fifo`, overwriting the oldest element if full (`timestamp_FifoPut`).
#[allow(non_snake_case)]
#[inline]
pub fn timestamp_FifoPut(fifo: &mut TimestampFifo, ts: VlcTick) {
    fifo.put(ts);
}

/// Removes and returns the oldest timestamp from `fifo`, or [`VLC_TICK_INVALID`]
/// if empty (`timestamp_FifoGet`).
#[allow(non_snake_case)]
#[inline]
pub fn timestamp_FifoGet(fifo: &mut TimestampFifo) -> VlcTick {
    fifo.get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fifo_basic_order_and_empty_get() {
        let mut fifo = TimestampFifo::new(4);
        assert!(fifo.is_empty());
        assert!(!fifo.is_full());
        assert_eq!(fifo.capacity(), 4);
        assert_eq!(fifo.len(), 0);
        assert_eq!(fifo.get(), VLC_TICK_INVALID);

        fifo.put(VLC_TICK_0);
        fifo.put(vlc_tick_from_ms(10));
        fifo.put(vlc_tick_from_ms(20));

        assert!(!fifo.is_empty());
        assert!(!fifo.is_full());
        assert_eq!(fifo.len(), 3);
        assert_eq!(fifo.peek(), Some(VLC_TICK_0));

        assert_eq!(fifo.get(), VLC_TICK_0);
        assert_eq!(fifo.get(), vlc_tick_from_ms(10));
        assert_eq!(fifo.get(), vlc_tick_from_ms(20));
        assert_eq!(fifo.get(), VLC_TICK_INVALID);
        assert!(fifo.is_empty());
    }

    #[test]
    fn fifo_overwrites_oldest_when_full() {
        let mut fifo = TimestampFifo::new(3);
        fifo.put(100);
        fifo.put(200);
        fifo.put(300);
        assert!(fifo.is_full());
        assert_eq!(fifo.len(), 3);

        // Overwrite 100 and 200 with 400 and 500.
        fifo.put(400);
        assert!(fifo.is_full());
        assert_eq!(fifo.len(), 3);
        fifo.put(500);
        assert!(fifo.is_full());
        assert_eq!(fifo.len(), 3);

        assert_eq!(fifo.get(), 300);
        assert_eq!(fifo.get(), 400);
        assert_eq!(fifo.get(), 500);
        assert_eq!(fifo.get(), VLC_TICK_INVALID);
    }

    #[test]
    fn fifo_wraparound_interleaved_put_and_get() {
        let mut fifo = TimestampFifo::new(3);
        fifo.put(1);
        fifo.put(2);
        assert_eq!(fifo.get(), 1);

        fifo.put(3);
        fifo.put(4);
        assert!(fifo.is_full());

        // Overwrite 2 with 5.
        fifo.put(5);
        assert_eq!(fifo.get(), 3);
        assert_eq!(fifo.get(), 4);
        assert_eq!(fifo.get(), 5);
        assert!(fifo.is_empty());
    }

    #[test]
    fn fifo_clear_and_c_compat_helpers() {
        let mut fifo = timestamp_FifoNew(2).expect("small FIFO allocation succeeds");
        assert!(timestamp_FifoIsEmpty(&fifo));

        timestamp_FifoPut(&mut fifo, vlc_tick_from_sec(1));
        timestamp_FifoPut(&mut fifo, vlc_tick_from_sec(2));
        assert!(timestamp_FifoIsFull(&fifo));

        timestamp_FifoEmpty(&mut fifo);
        assert!(timestamp_FifoIsEmpty(&fifo));
        assert!(!timestamp_FifoIsFull(&fifo));
        assert_eq!(timestamp_FifoGet(&mut fifo), VLC_TICK_INVALID);

        timestamp_FifoPut(&mut fifo, vlc_tick_from_sec(3));
        assert_eq!(timestamp_FifoGet(&mut fifo), vlc_tick_from_sec(3));
        timestamp_FifoRelease(fifo);
    }

    #[test]
    fn fifo_zero_capacity_is_safe() {
        let mut fifo = TimestampFifo::new(0);
        assert!(fifo.is_empty());
        assert!(fifo.is_full());
        assert_eq!(fifo.peek(), None);
        assert_eq!(fifo.pop(), None);
        fifo.put(42);
        assert_eq!(fifo.len(), 0);
        assert_eq!(fifo.get(), VLC_TICK_INVALID);
    }
}
