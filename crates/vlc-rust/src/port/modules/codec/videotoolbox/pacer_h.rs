//! Pure-Rust port of `videolan/vlc` `modules/codec/videotoolbox/pacer.h`.
//!
//! Decoder picture output pacing (`struct pic_pacer` and its synchronization
//! and field-accounting operations), used by the VideoToolbox decoder to bound
//! in-flight decoded pictures and scheduled decode frames.
//!
//! Upstream provenance:
//! - Original file: `modules/codec/videotoolbox/pacer.h`
//! - Copyright (C) 2017-2022 VideoLabs, VideoLAN and VLC authors
//! - License: LGPL-2.1-or-later

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Upstream C header guard constant (`VIDEOTOOLBOX_PACER_H`).
pub const VIDEOTOOLBOX_PACER_H: bool = true;

/// Minimum extra picture slots reserved by the pacer (`PIC_PACER_ALLOCATABLE_MAX`):
/// 1 callback pre-reorder + 2 filters + 1 display + 1 next/prev display.
pub const PIC_PACER_ALLOCATABLE_MAX: u8 = 1 + 2 + 1 + 1;

/// Maximum async decode picture slots queued before callback (`PIC_PACER_DECODE_QUEUE`).
pub const PIC_PACER_DECODE_QUEUE: u8 = 4;

/// Default initial picture buffering capacity before decoder update (6 pictures = 12 fields).
pub const PIC_PACER_DEFAULT_PICS_MAX: u8 = 6;

/// Default initial field allocation ceiling (`allocated_fields_max = 6 * 2`).
pub const PIC_PACER_DEFAULT_ALLOCATED_FIELDS_MAX: u8 = PIC_PACER_DEFAULT_PICS_MAX * 2;

/// Computes the field count consumed by one picture (`1` for a single field, `2` for a frame).
#[inline]
const fn field_cost(b_field: bool) -> u8 {
    if b_field { 1 } else { 2 }
}

/// Snapshot of the mutable field-accounting state inside [`PicPacer`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PicPacerState {
    /// Number of fields currently allocated and held downstream (`nb_fields_out`).
    pub nb_fields_out: u8,
    /// Active maximum number of allocated fields (`allocated_fields_max`).
    pub allocated_fields_max: u8,
    /// Pending target maximum number of allocated fields for deferred shrinking (`allocated_fields_next`).
    pub allocated_fields_next: u8,
    /// Number of fields currently queued for asynchronous decode (`queued_fields_for_decode`).
    pub queued_fields_for_decode: u8,
}

impl Default for PicPacerState {
    fn default() -> Self {
        Self::new()
    }
}

impl PicPacerState {
    /// Creates the default initialized state matching `pic_pacer_Init`.
    #[inline]
    pub const fn new() -> Self {
        Self {
            nb_fields_out: 0,
            allocated_fields_max: PIC_PACER_DEFAULT_ALLOCATED_FIELDS_MAX,
            allocated_fields_next: PIC_PACER_DEFAULT_ALLOCATED_FIELDS_MAX,
            queued_fields_for_decode: 0,
        }
    }

    /// Returns the total allocatable field capacity (`allocated_fields_max + PIC_PACER_DECODE_QUEUE`).
    #[inline]
    pub const fn allocatable_fields_total(&self) -> u16 {
        self.allocated_fields_max as u16 + PIC_PACER_DECODE_QUEUE as u16
    }

    /// Returns `true` when at least one slot is available for a field (`b_field = true`)
    /// or a full two-field frame (`b_field = false`).
    #[inline]
    pub const fn has_allocatable_slot(&self, b_field: bool) -> bool {
        let frame_extra = if b_field { 0u16 } else { 1u16 };
        let used = (self.queued_fields_for_decode as u16)
            + (self.nb_fields_out as u16)
            + frame_extra;
        used < self.allocatable_fields_total()
    }
}

/// Decoder picture output pacer (`struct pic_pacer`).
///
/// Tracks fields queued for decode and fields allocated downstream, blocking
/// producers in [`PicPacer::wait_allocatable_slot`] until capacity is available.
#[derive(Debug)]
pub struct PicPacer {
    lock: Mutex<PicPacerState>,
    wait: Condvar,
}

impl Default for PicPacer {
    fn default() -> Self {
        Self::new()
    }
}

impl PicPacer {
    /// Creates and initializes a new [`PicPacer`] (`pic_pacer_Init`).
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(PicPacerState::new()),
            wait: Condvar::new(),
        }
    }

    #[inline]
    fn lock_state(&self) -> MutexGuard<'_, PicPacerState> {
        self.lock.lock().unwrap_or_else(|err| err.into_inner())
    }

    /// Releases pacer resources (`pic_pacer_Clean`, no-op in safe Rust).
    #[inline]
    pub fn clean(&self) {}

    /// Resets the pacer back to its initial state (`pic_pacer_Init`).
    pub fn init(&self) {
        let mut state = self.lock_state();
        *state = PicPacerState::new();
        drop(state);
        self.wait.notify_all();
    }

    /// Returns a consistent snapshot of the current pacer counters.
    pub fn snapshot(&self) -> PicPacerState {
        *self.lock_state()
    }

    /// Returns `true` if a slot is currently available without blocking.
    pub fn has_allocatable_slot(&self, b_field: bool) -> bool {
        self.lock_state().has_allocatable_slot(b_field)
    }

    /// Accounts for an allocated output picture or field (`pic_pacer_AccountAllocation`).
    pub fn account_allocation(&self, b_field: bool) {
        let mut state = self.lock_state();
        state.nb_fields_out = state.nb_fields_out.saturating_add(field_cost(b_field));
    }

    /// Accounts for a frame or field scheduled for decode (`pic_pacer_AccountScheduledDecode`).
    pub fn account_scheduled_decode(&self, b_field: bool) {
        let mut state = self.lock_state();
        state.queued_fields_for_decode = state
            .queued_fields_for_decode
            .saturating_add(field_cost(b_field));
    }

    /// Accounts for a finished decode and wakes one waiting producer (`pic_pacer_AccountFinishedDecode`).
    pub fn account_finished_decode(&self, b_field: bool) {
        let mut state = self.lock_state();
        state.queued_fields_for_decode = state
            .queued_fields_for_decode
            .saturating_sub(field_cost(b_field));
        drop(state);
        self.wait.notify_one();
    }

    /// Blocks until a field (`b_field = true`) or frame (`b_field = false`) slot is available
    /// (`pic_pacer_WaitAllocatableSlot`).
    pub fn wait_allocatable_slot(&self, b_field: bool) {
        let mut state = self.lock_state();
        while !state.has_allocatable_slot(b_field) {
            state = self
                .wait
                .wait(state)
                .unwrap_or_else(|err| err.into_inner());
        }
    }

    /// Waits up to `timeout` for a field or frame slot to become available.
    ///
    /// Returns `Ok(())` when a slot is available, or `Err(VlcError::Timeout)` if `timeout` elapses.
    pub fn wait_allocatable_slot_timeout(&self, b_field: bool, timeout: Duration) -> VlcResult<()> {
        let deadline = Instant::now() + timeout;
        let mut state = self.lock_state();
        while !state.has_allocatable_slot(b_field) {
            let now = Instant::now();
            if now >= deadline {
                return Err(VlcError::Timeout);
            }
            let remaining = deadline.saturating_duration_since(now);
            let (guard, wait_res) = self
                .wait
                .wait_timeout(state, remaining)
                .unwrap_or_else(|err| err.into_inner());
            state = guard;
            if wait_res.timed_out() && !state.has_allocatable_slot(b_field) {
                return Err(VlcError::Timeout);
            }
        }
        Ok(())
    }

    /// Accounts for a deallocated output picture or field, applies any pending shrink target,
    /// and wakes one waiting producer (`pic_pacer_AccountDeallocation`).
    pub fn account_deallocation(&self, b_field: bool) {
        let mut state = self.lock_state();
        state.nb_fields_out = state.nb_fields_out.saturating_sub(field_cost(b_field));

        if state.allocated_fields_next < state.allocated_fields_max
            && state.nb_fields_out <= state.allocated_fields_next
        {
            state.allocated_fields_max = state.allocated_fields_next;
        }

        drop(state);
        self.wait.notify_one();
    }

    /// Updates the maximum picture buffering limit (`pic_pacer_UpdateMaxBuffering`).
    ///
    /// Growing increases `allocated_fields_max` immediately and wakes a waiter; shrinking sets
    /// `allocated_fields_next` so `allocated_fields_max` shrinks once `nb_fields_out` drains.
    pub fn update_max_buffering(&self, pic_max: u8) {
        let mut state = self.lock_state();
        let fields_max = pic_max
            .saturating_add(PIC_PACER_ALLOCATABLE_MAX)
            .saturating_mul(2);
        let b_growing = fields_max > state.allocated_fields_max;

        if b_growing {
            state.allocated_fields_max = fields_max;
            state.allocated_fields_next = fields_max;
            drop(state);
            self.wait.notify_one();
        } else {
            state.allocated_fields_next = fields_max;
        }
    }
}

/// Trait exposing the VideoToolbox picture pacer contract declared in `pacer.h`.
pub trait PicPacerOps {
    fn clean(&self);
    fn init(&self);
    fn account_allocation(&self, b_field: bool);
    fn account_scheduled_decode(&self, b_field: bool);
    fn account_finished_decode(&self, b_field: bool);
    fn wait_allocatable_slot(&self, b_field: bool);
    fn account_deallocation(&self, b_field: bool);
    fn update_max_buffering(&self, pic_max: u8);
}

impl PicPacerOps for PicPacer {
    #[inline]
    fn clean(&self) {
        self.clean();
    }

    #[inline]
    fn init(&self) {
        self.init();
    }

    #[inline]
    fn account_allocation(&self, b_field: bool) {
        self.account_allocation(b_field);
    }

    #[inline]
    fn account_scheduled_decode(&self, b_field: bool) {
        self.account_scheduled_decode(b_field);
    }

    #[inline]
    fn account_finished_decode(&self, b_field: bool) {
        self.account_finished_decode(b_field);
    }

    #[inline]
    fn wait_allocatable_slot(&self, b_field: bool) {
        self.wait_allocatable_slot(b_field);
    }

    #[inline]
    fn account_deallocation(&self, b_field: bool) {
        self.account_deallocation(b_field);
    }

    #[inline]
    fn update_max_buffering(&self, pic_max: u8) {
        self.update_max_buffering(pic_max);
    }
}

/// Pure-Rust port of `pic_pacer_Clean(struct pic_pacer *)`.
#[inline]
pub fn pic_pacer_clean(pic_pacer: &PicPacer) {
    pic_pacer.clean();
}

/// Pure-Rust port of `pic_pacer_Init(struct pic_pacer *)`.
#[inline]
pub fn pic_pacer_init(pic_pacer: &PicPacer) {
    pic_pacer.init();
}

/// Pure-Rust port of `pic_pacer_AccountAllocation(struct pic_pacer *, bool b_field)`.
#[inline]
pub fn pic_pacer_account_allocation(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_allocation(b_field);
}

/// Pure-Rust port of `pic_pacer_AccountScheduledDecode(struct pic_pacer *, bool b_field)`.
#[inline]
pub fn pic_pacer_account_scheduled_decode(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_scheduled_decode(b_field);
}

/// Pure-Rust port of `pic_pacer_AccountFinishedDecode(struct pic_pacer *, bool b_field)`.
#[inline]
pub fn pic_pacer_account_finished_decode(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_finished_decode(b_field);
}

/// Pure-Rust port of `pic_pacer_WaitAllocatableSlot(struct pic_pacer *, bool b_field)`.
#[inline]
pub fn pic_pacer_wait_allocatable_slot(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.wait_allocatable_slot(b_field);
}

/// Pure-Rust port of `pic_pacer_AccountDeallocation(struct pic_pacer *, bool b_field)`.
#[inline]
pub fn pic_pacer_account_deallocation(pic_pacer: &PicPacer, b_field: bool) {
    pic_pacer.account_deallocation(b_field);
}

/// Pure-Rust port of `pic_pacer_UpdateMaxBuffering(struct pic_pacer *, uint8_t)`.
#[inline]
pub fn pic_pacer_update_max_buffering(pic_pacer: &PicPacer, pic_max: u8) {
    pic_pacer.update_max_buffering(pic_max);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn test_init_constants_and_clean() {
        assert!(VIDEOTOOLBOX_PACER_H);
        assert_eq!(PIC_PACER_ALLOCATABLE_MAX, 5);
        assert_eq!(PIC_PACER_DECODE_QUEUE, 4);
        assert_eq!(PIC_PACER_DEFAULT_ALLOCATED_FIELDS_MAX, 12);

        let pacer = PicPacer::new();
        let snap = pacer.snapshot();
        assert_eq!(snap.nb_fields_out, 0);
        assert_eq!(snap.allocated_fields_max, 12);
        assert_eq!(snap.allocated_fields_next, 12);
        assert_eq!(snap.queued_fields_for_decode, 0);
        assert_eq!(snap.allocatable_fields_total(), 16);
        assert!(pacer.has_allocatable_slot(false));
        assert!(pacer.has_allocatable_slot(true));

        pic_pacer_account_allocation(&pacer, false);
        assert_eq!(pacer.snapshot().nb_fields_out, 2);

        pic_pacer_init(&pacer);
        assert_eq!(pacer.snapshot(), PicPacerState::new());

        pic_pacer_clean(&pacer);
    }

    #[test]
    fn test_field_vs_frame_accounting_and_slot_boundaries() {
        let pacer = PicPacer::new();

        // Schedule 7 frames (14 fields) + 1 field = 15 of 16 total allocatable fields.
        for _ in 0..7 {
            pic_pacer_account_scheduled_decode(&pacer, false);
        }
        pic_pacer_account_scheduled_decode(&pacer, true);
        assert_eq!(pacer.snapshot().queued_fields_for_decode, 15);

        // 1 field remains free: single-field slot succeeds, two-field frame slot is full.
        assert!(pacer.has_allocatable_slot(true));
        assert!(!pacer.has_allocatable_slot(false));
        pic_pacer_wait_allocatable_slot(&pacer, true);
        assert_eq!(
            pacer.wait_allocatable_slot_timeout(false, Duration::from_millis(1)),
            Err(VlcError::Timeout)
        );

        // Finishing one field decode frees a full 2-field frame slot (14 + 1 < 16).
        pic_pacer_account_finished_decode(&pacer, true);
        assert_eq!(pacer.snapshot().queued_fields_for_decode, 14);
        assert!(pacer.has_allocatable_slot(false));
        pic_pacer_wait_allocatable_slot(&pacer, false);
    }

    #[test]
    fn test_update_max_buffering_grow_and_deferred_shrink() {
        let pacer = PicPacer::new();

        // Grow: (10 + 5) * 2 = 30 fields -> updates both max and next immediately.
        pic_pacer_update_max_buffering(&pacer, 10);
        let grown = pacer.snapshot();
        assert_eq!(grown.allocated_fields_max, 30);
        assert_eq!(grown.allocated_fields_next, 30);

        // Allocate 8 frames = 16 fields out.
        for _ in 0..8 {
            pic_pacer_account_allocation(&pacer, false);
        }
        assert_eq!(pacer.snapshot().nb_fields_out, 16);

        // Shrink target to (2 + 5) * 2 = 14 fields: deferred because nb_fields_out (16) > 14.
        pic_pacer_update_max_buffering(&pacer, 2);
        let pending_shrink = pacer.snapshot();
        assert_eq!(pending_shrink.allocated_fields_max, 30);
        assert_eq!(pending_shrink.allocated_fields_next, 14);

        // Deallocating 1 frame drops nb_fields_out to 14 <= 14 -> shrink takes effect.
        pic_pacer_account_deallocation(&pacer, false);
        let shrunk = pacer.snapshot();
        assert_eq!(shrunk.nb_fields_out, 14);
        assert_eq!(shrunk.allocated_fields_max, 14);
        assert_eq!(shrunk.allocated_fields_next, 14);
    }

    #[test]
    fn test_wait_slot_wakes_when_deallocation_frees_capacity() {
        let pacer = Arc::new(PicPacer::new());

        // Fill all 16 allocatable fields with 8 allocated frames.
        for _ in 0..8 {
            pic_pacer_account_allocation(&pacer, false);
        }
        assert!(!pacer.has_allocatable_slot(false));

        let releaser = Arc::clone(&pacer);
        let handle = thread::spawn(move || {
            pic_pacer_account_deallocation(&releaser, false);
        });

        let wait_res = pacer.wait_allocatable_slot_timeout(false, Duration::from_millis(200));
        handle.join().expect("releaser thread should join cleanly");
        assert_eq!(wait_res, Ok(()));
        assert_eq!(pacer.snapshot().nb_fields_out, 14);
    }
}
