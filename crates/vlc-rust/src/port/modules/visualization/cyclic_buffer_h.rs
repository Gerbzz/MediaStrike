//! Pure-Rust port of `videolan/vlc` `modules/visualization/cyclic_buffer.h`.
//!
//! Cyclic buffer helper types for VLC audio visualizations.
//!
//! # Upstream Provenance
//! - Source: `modules/visualization/cyclic_buffer.h` (videolan/vlc)
//! - Copyright © 2012 Vovoid Media Technologies
//! - Authors: Jonatan "jaw" Wallmander
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Number of `f32` audio samples stored per [`BlockHolder`].
pub const BLOCK_HOLDER_DATA_SIZE: usize = 512;

/// Number of [`BlockHolder`] slots in [`CyclicBlockQueue`].
pub const CYCLIC_BUFFER_SIZE: usize = 128;

/// Returns a monotonic VLC tick in microseconds (`vlc_tick_now()`).
///
/// Anchored at [`VLC_TICK_0`] so valid monotonic timestamps are always strictly
/// greater than `0` (`VLC_TICK_INVALID`), matching upstream `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let start = EPOCH.get_or_init(Instant::now);
    let micros = start.elapsed().as_micros();
    VLC_TICK_0.saturating_add(i64::try_from(micros).unwrap_or(i64::MAX))
}

/// Single sample-block slot (`block_holder` in `cyclic_buffer.h`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockHolder {
    /// Sample data holder (`float data[512]`).
    pub data: [f32; BLOCK_HOLDER_DATA_SIZE],
    /// Machine time (`vlc_tick_t`) when this block is to be played.
    pub pts: VlcTick,
}

impl Default for BlockHolder {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockHolder {
    /// Creates a zero-initialized [`BlockHolder`] with `pts = 0`.
    pub const fn new() -> Self {
        Self {
            data: [0.0; BLOCK_HOLDER_DATA_SIZE],
            pts: 0,
        }
    }
}

/// Fixed-capacity cyclic queue of [`BlockHolder`]s (`cyclic_block_queue` in `cyclic_buffer.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct CyclicBlockQueue {
    cycl_buffer: Box<[BlockHolder; CYCLIC_BUFFER_SIZE]>,
    consumer_pos: usize,
    insertion_pos: usize,
}

impl Default for CyclicBlockQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl CyclicBlockQueue {
    /// Creates a new [`CyclicBlockQueue`] with all `pts` set to `0` and
    /// `consumer_pos == 0`, `insertion_pos == 0`.
    pub fn new() -> Self {
        let boxed_slice = vec![BlockHolder::new(); CYCLIC_BUFFER_SIZE].into_boxed_slice();
        let cycl_buffer: Box<[BlockHolder; CYCLIC_BUFFER_SIZE]> = boxed_slice
            .try_into()
            .unwrap_or_else(|_| unreachable!("vec length equals CYCLIC_BUFFER_SIZE"));
        Self {
            cycl_buffer,
            consumer_pos: 0,
            insertion_pos: 0,
        }
    }

    /// Advances `consumer_pos` past slots whose `pts` is earlier than the current
    /// machine time (`vlc_tick_now()`) and returns a mutable reference to the
    /// resulting slot.
    pub fn consume(&mut self) -> &mut BlockHolder {
        self.consume_at(vlc_tick_now())
    }

    /// Deterministic counterpart of [`Self::consume`] using an explicit
    /// `cur_machine_time` timestamp.
    ///
    /// Advances `consumer_pos` at most [`CYCLIC_BUFFER_SIZE`] steps while
    /// `cycl_buffer[consumer_pos].pts < cur_machine_time`, wrapping modulo
    /// [`CYCLIC_BUFFER_SIZE`], then returns `&mut cycl_buffer[consumer_pos]`.
    pub fn consume_at(&mut self, cur_machine_time: VlcTick) -> &mut BlockHolder {
        let mut steps = 0;
        while self.cycl_buffer[self.consumer_pos].pts < cur_machine_time
            && steps < CYCLIC_BUFFER_SIZE
        {
            steps += 1;
            self.consumer_pos += 1;
            if self.consumer_pos == CYCLIC_BUFFER_SIZE {
                self.consumer_pos = 0;
            }
        }
        &mut self.cycl_buffer[self.consumer_pos]
    }

    /// Advances `insertion_pos` by one (wrapping modulo [`CYCLIC_BUFFER_SIZE`])
    /// and returns a mutable reference to the next insertion slot.
    pub fn get_insertion_object(&mut self) -> &mut BlockHolder {
        self.insertion_pos += 1;
        if self.insertion_pos == CYCLIC_BUFFER_SIZE {
            self.insertion_pos = 0;
        }
        &mut self.cycl_buffer[self.insertion_pos]
    }

    /// Resets every slot's `pts` to `0` and resets both `consumer_pos` and
    /// `insertion_pos` to `0`.
    pub fn reset(&mut self) {
        for slot in self.cycl_buffer.iter_mut() {
            slot.pts = 0;
        }
        self.consumer_pos = 0;
        self.insertion_pos = 0;
    }

    /// Returns the current consumer cursor index.
    pub const fn consumer_pos(&self) -> usize {
        self.consumer_pos
    }

    /// Returns the current insertion cursor index.
    pub const fn insertion_pos(&self) -> usize {
        self.insertion_pos
    }

    /// Returns a shared slice view of the underlying cyclic buffer.
    pub fn buffer(&self) -> &[BlockHolder; CYCLIC_BUFFER_SIZE] {
        &self.cycl_buffer
    }

    /// Returns a mutable slice view of the underlying cyclic buffer.
    pub fn buffer_mut(&mut self) -> &mut [BlockHolder; CYCLIC_BUFFER_SIZE] {
        &mut self.cycl_buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_constants() {
        assert_eq!(BLOCK_HOLDER_DATA_SIZE, 512);
        assert_eq!(CYCLIC_BUFFER_SIZE, 128);

        let block = BlockHolder::default();
        assert_eq!(block.pts, 0);
        assert_eq!(block.data.len(), 512);
        assert!(block.data.iter().all(|&s| s == 0.0));

        let queue = CyclicBlockQueue::default();
        assert_eq!(queue.consumer_pos(), 0);
        assert_eq!(queue.insertion_pos(), 0);
        assert!(queue.buffer().iter().all(|b| b.pts == 0));
        assert!(vlc_tick_now() >= VLC_TICK_0);
    }

    #[test]
    fn insertion_wraps_around_ring_buffer() {
        let mut queue = CyclicBlockQueue::new();

        for i in 1..=(CYCLIC_BUFFER_SIZE + 5) {
            let slot = queue.get_insertion_object();
            slot.pts = i as VlcTick;
            slot.data[0] = i as f32;
        }

        // First call increments insertion_pos from 0 -> 1; after 128 calls it wraps to 0;
        // after 133 calls it lands at 5.
        assert_eq!(queue.insertion_pos(), 5);
        assert_eq!(queue.buffer()[0].pts, 128);
        assert_eq!(queue.buffer()[5].pts, (CYCLIC_BUFFER_SIZE + 5) as VlcTick);
        assert_eq!(queue.buffer()[6].pts, 6);
    }

    #[test]
    fn consume_at_advances_to_first_future_pts() {
        let mut queue = CyclicBlockQueue::new();

        for ts in [100_i64, 200, 300, 400] {
            let slot = queue.get_insertion_object();
            slot.pts = ts;
            slot.data[0] = ts as f32;
        }

        // Slot 0 has pts=0 (<250), slot 1 has 100 (<250), slot 2 has 200 (<250), slot 3 has 300 (>=250).
        let current = queue.consume_at(250);
        assert_eq!(current.pts, 300);
        assert_eq!(current.data[0], 300.0);
        assert_eq!(queue.consumer_pos(), 3);

        // Consuming again at the same timestamp must stay on slot 3.
        assert_eq!(queue.consume_at(250).pts, 300);
        assert_eq!(queue.consumer_pos(), 3);
    }

    #[test]
    fn consume_at_bounded_when_all_stale_and_reset_clears_state() {
        let mut queue = CyclicBlockQueue::new();
        for i in 0..CYCLIC_BUFFER_SIZE {
            let slot = queue.get_insertion_object();
            slot.pts = (i as VlcTick) + 1;
            slot.data[1] = 42.0;
        }

        // All entries have pts < 10_000; loop is bounded to CYCLIC_BUFFER_SIZE steps and wraps back.
        let slot = queue.consume_at(10_000);
        assert_eq!(slot.data[1], 42.0);
        assert_eq!(queue.consumer_pos(), 0);

        // Advance consumer_pos partway, then verify reset() clears all pts and cursors.
        queue.buffer_mut()[2].pts = 50_000;
        let _ = queue.consume_at(20_000);
        assert_eq!(queue.consumer_pos(), 2);

        queue.reset();
        assert_eq!(queue.consumer_pos(), 0);
        assert_eq!(queue.insertion_pos(), 0);
        assert!(queue.buffer().iter().all(|b| b.pts == 0));
    }
}
