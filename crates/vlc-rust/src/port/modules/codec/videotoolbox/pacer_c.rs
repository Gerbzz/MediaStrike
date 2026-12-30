//! Pure-Rust port of `videolan/vlc` `modules/codec/videotoolbox/pacer.c`
//! (and its companion header `modules/codec/videotoolbox/pacer.h`).
//!
//! Decoder picture output pacing for VideoToolbox: bounds the number of
//! allocated output fields and in-flight decode fields so decoder buffer
//! allocation does not outrun display/filter consumption.
//!
//! Upstream provenance:
//! - Source: `modules/codec/videotoolbox/pacer.c` (~129 LOC)
//! - Copyright © 2017-2022 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Maximum extra pictures reserved across the output pipeline:
/// `1` (callback, pre-reorder) + `2` (filters) + `1` (display) + `1` (next/prev display).
pub const PIC_PACER_ALLOCATABLE_MAX: u8 = 1 + 2 + 1 + 1;

/// Maximum number of async decode fields queued before the output callback.
pub const PIC_PACER_DECODE_QUEUE: u8 = 4;

/// Default initial picture capacity (`6` pics = `12` fields).
const PIC_PACER_INITIAL_FIELDS_MAX: u8 = 6 * 2;

/// Snapshot of the mutable pacing counters guarded by [`PicPacer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicPacerState {
    pub nb_fields_out: u8,
    pub allocated_fields_max: u8,
    pub allocated_fields_next: u8,
    pub queued_fields_for_decode: u8,
}

impl Default for PicPacerState {
    fn default() -> Self {
        Self {
            nb_fields_out: 0,
            allocated_fields_max: PIC_PACER_INITIAL_FIELDS_MAX,
            allocated_fields_next: PIC_PACER_INITIAL_FIELDS_MAX,
            queued_fields_for_decode: 0,
        }
    }
}

/// Decoder picture output pacer (`struct pic_pacer`).
///
/// Tracks fields currently allocated out of the pool (`nb_fields_out`), fields
/// currently scheduled for asynchronous decode (`queued_fields_for_decode`),
/// and dynamic high-water limits (`allocated_fields_max`, `allocated_fields_next`).
#[derive(Debug)]
pub struct PicPacer {
    lock: Mutex<PicPacerState>,
    wait: Condvar,
}

/// C-style alias matching `struct pic_pacer` from `pacer.h`.
pub type pic_pacer = PicPacer;

impl Default for PicPacer {
    fn default() -> Self {
        Self::new()
    }
}

impl PicPacer {
    /// Creates and initializes a new [`PicPacer`] (`pic_pacer_Init`).
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(PicPacerState::default()),
            wait: Condvar::new(),
        }
    }

    /// Re-initializes all pacing counters to their default state (`pic_pacer_Init`).
    pub fn init(&self) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        *state = PicPacerState::default();
    }

    /// Cleans up pacer resources (`pic_pacer_Clean`).
    ///
    /// In pure Rust, synchronization primitives are released automatically on drop.
    pub fn clean(&self) {}

    /// Returns a consistent snapshot of the current pacing counters.
    pub fn state(&self) -> PicPacerState {
        *self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Records allocation of a field (`b_field == true`, +1) or frame (`b_field == false`, +2).
    pub fn account_allocation(&self, b_field: bool) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        state.nb_fields_out = state.nb_fields_out.saturating_add(field_count(b_field));
    }

    /// Records scheduling of a field or frame for asynchronous decode.
    pub fn account_scheduled_decode(&self, b_field: bool) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        state.queued_fields_for_decode = state
            .queued_fields_for_decode
            .saturating_add(field_count(b_field));
    }

    /// Records completion of a scheduled decode and wakes any waiting allocator.
    pub fn account_finished_decode(&self, b_field: bool) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        state.queued_fields_for_decode = state
            .queued_fields_for_decode
            .saturating_sub(field_count(b_field));
        self.wait.notify_one();
    }

    /// Returns `true` if a slot for a field (`b_field == true`) or frame
    /// (`b_field == false`) is currently available without waiting.
    pub fn has_allocatable_slot(&self, b_field: bool) -> bool {
        let state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        !should_wait_for_slot(&state, b_field)
    }

    /// Blocks until an allocation slot is available for a field or frame.
    pub fn wait_allocatable_slot(&self, b_field: bool) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        while should_wait_for_slot(&state, b_field) {
            state = self.wait.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Waits up to `timeout` for an allocation slot to become available.
    ///
    /// Returns `true` if a slot is available, or `false` if the timeout elapsed.
    pub fn wait_allocatable_slot_timeout(&self, b_field: bool, timeout: Duration) -> bool {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if !should_wait_for_slot(&state, b_field) {
            return true;
        }
        let deadline = std::time::Instant::now() + timeout;
        while should_wait_for_slot(&state, b_field) {
            let now = std::time::Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining = deadline - now;
            let (next_state, wait_res) = self
                .wait
                .wait_timeout(state, remaining)
                .unwrap_or_else(|e| e.into_inner());
            state = next_state;
            if wait_res.timed_out() && should_wait_for_slot(&state, b_field) {
                return false;
            }
        }
        true
    }

    /// Records deallocation of a field or frame, applies deferred shrink if eligible,
    /// and wakes any waiting allocator.
    ///
    /// Panics if `nb_fields_out == 0`, matching upstream `assert(pic_pacer->nb_fields_out > 0)`.
    pub fn account_deallocation(&self, b_field: bool) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        assert!(
            state.nb_fields_out > 0,
            "pic_pacer_AccountDeallocation called with nb_fields_out == 0"
        );
        state.nb_fields_out = state.nb_fields_out.saturating_sub(field_count(b_field));

        // Shrink condition: apply pending lower max once live allocations drop to or below it.
        if state.allocated_fields_next < state.allocated_fields_max
            && state.nb_fields_out <= state.allocated_fields_next
        {
            state.allocated_fields_max = state.allocated_fields_next;
        }

        self.wait.notify_one();
    }

    /// Updates maximum buffering based on `pic_max` reorder/DPB picture count.
    ///
    /// Growing increases `allocated_fields_max` immediately and wakes waiters;
    /// shrinking defers reducing `allocated_fields_max` until `nb_fields_out`
    /// drains to or below `allocated_fields_next`.
    pub fn update_max_buffering(&self, pic_max: u8) {
        let mut state = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let fields_max = pic_max
            .saturating_add(PIC_PACER_ALLOCATABLE_MAX)
            .saturating_mul(2);
        let growing = fields_max > state.allocated_fields_max;
        if growing {
            state.allocated_fields_max = fields_max;
            state.allocated_fields_next = fields_max;
            self.wait.notify_one();
        } else {
            state.allocated_fields_next = fields_max;
        }
    }
}

#[inline]
const fn field_count(b_field: bool) -> u8 {
    if b_field { 1 } else { 2 }
}

#[inline]
fn should_wait_for_slot(state: &PicPacerState, b_field: bool) -> bool {
    let allocatable_fields_total =
        u16::from(state.allocated_fields_max) + u16::from(PIC_PACER_DECODE_QUEUE);
    let frame_bias = if b_field { 0u16 } else { 1u16 };
    let used = u16::from(state.queued_fields_for_decode)
        + u16::from(state.nb_fields_out)
        + frame_bias;
    used >= allocatable_fields_total
}

/// C-compatible wrapper for [`PicPacer::clean`].
pub fn pic_pacer_Clean(pic_pacer: &mut PicPacer) {
    pic_pacer.clean();
}

/// C-compatible wrapper for [`PicPacer::init`].
pub fn pic_pacer_Init(pic_pacer: &mut PicPacer) {
    pic_pacer.init();
}

/// C-compatible wrapper for [`PicPacer::account_allocation`].
pub fn pic_pacer_AccountAllocation(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_allocation(b_field);
}

/// C-compatible wrapper for [`PicPacer::account_scheduled_decode`].
pub fn pic_pacer_AccountScheduledDecode(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_scheduled_decode(b_field);
}

/// C-compatible wrapper for [`PicPacer::account_finished_decode`].
pub fn pic_pacer_AccountFinishedDecode(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_finished_decode(b_field);
}

/// C-compatible wrapper for [`PicPacer::wait_allocatable_slot`].
pub fn pic_pacer_WaitAllocatableSlot(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.wait_allocatable_slot(b_field);
}

/// C-compatible wrapper for [`PicPacer::account_deallocation`].
pub fn pic_pacer_AccountDeallocation(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_deallocation(b_field);
}

/// C-compatible wrapper for [`PicPacer::update_max_buffering`].
pub fn pic_pacer_UpdateMaxBuffering(pic_pacer: &PicPacer, pic_max: u8) {
    pic_pacer.update_max_buffering(pic_max);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn constants_and_init_defaults() {
        assert_eq!(PIC_PACER_ALLOCATABLE_MAX, 5);
        assert_eq!(PIC_PACER_DECODE_QUEUE, 4);

        let mut pacer = PicPacer::new();
        pacer.account_allocation(false);
        assert_eq!(pacer.state().nb_fields_out, 2);

        pic_pacer_Init(&mut pacer);
        assert_eq!(
            pacer.state(),
            PicPacerState {
                nb_fields_out: 0,
                allocated_fields_max: 12,
                allocated_fields_next: 12,
                queued_fields_for_decode: 0,
            }
        );

        pic_pacer_Clean(&mut pacer);
    }

    #[test]
    fn allocation_and_decode_accounting() {
        let pacer = PicPacer::new();

        pic_pacer_AccountScheduledDecode(&pacer, false);
        pic_pacer_AccountScheduledDecode(&pacer, true);
        assert_eq!(pacer.state().queued_fields_for_decode, 3);

        pic_pacer_AccountFinishedDecode(&pacer, true);
        assert_eq!(pacer.state().queued_fields_for_decode, 2);

        pic_pacer_AccountAllocation(&pacer, false);
        pic_pacer_AccountAllocation(&pacer, true);
        assert_eq!(pacer.state().nb_fields_out, 3);

        pic_pacer_AccountFinishedDecode(&pacer, false);
        pic_pacer_AccountDeallocation(&pacer, true);
        pic_pacer_AccountDeallocation(&pacer, false);

        let state = pacer.state();
        assert_eq!(state.queued_fields_for_decode, 0);
        assert_eq!(state.nb_fields_out, 0);
    }

    #[test]
    fn max_buffering_grow_and_deferred_shrink() {
        let pacer = PicPacer::new();

        // Grow: (10 + 5) * 2 = 30 (> 12), applies immediately.
        pic_pacer_UpdateMaxBuffering(&pacer, 10);
        let state = pacer.state();
        assert_eq!(state.allocated_fields_max, 30);
        assert_eq!(state.allocated_fields_next, 30);

        // Allocate 9 frames = 18 fields out.
        for _ in 0..9 {
            pic_pacer_AccountAllocation(&pacer, false);
        }
        assert_eq!(pacer.state().nb_fields_out, 18);

        // Shrink: (2 + 5) * 2 = 14 (< 30), deferred while nb_fields_out (18) > 14.
        pic_pacer_UpdateMaxBuffering(&pacer, 2);
        let state = pacer.state();
        assert_eq!(state.allocated_fields_max, 30);
        assert_eq!(state.allocated_fields_next, 14);

        // Deallocate 1 frame -> 16 fields out (still > 14, no shrink yet).
        pic_pacer_AccountDeallocation(&pacer, false);
        assert_eq!(pacer.state().allocated_fields_max, 30);

        // Deallocate 1 frame -> 14 fields out (<= 14, shrink commits).
        pic_pacer_AccountDeallocation(&pacer, false);
        let state = pacer.state();
        assert_eq!(state.nb_fields_out, 14);
        assert_eq!(state.allocated_fields_max, 14);
    }

    #[test]
    fn slot_pacing_and_timeout_wakeup() {
        let pacer = Arc::new(PicPacer::new());
        // Initial total = 12 + 4 = 16 fields.
        // Fill 7 frames (14 fields) + 1 field = 15 fields out.
        for _ in 0..7 {
            pacer.account_allocation(false);
        }
        pacer.account_allocation(true);

        // 15 used < 16: a single field fits, but a full frame (needs 2) must wait.
        assert!(pacer.has_allocatable_slot(true));
        assert!(!pacer.has_allocatable_slot(false));
        assert!(!pacer.wait_allocatable_slot_timeout(false, Duration::ZERO));

        let pacer_bg = Arc::clone(&pacer);
        let handle = std::thread::spawn(move || {
            pacer_bg.account_deallocation(false);
        });

        assert!(pacer.wait_allocatable_slot_timeout(false, Duration::from_millis(500)));
        handle.join().expect("deallocation thread should finish cleanly");
    }
}
