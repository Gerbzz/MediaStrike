//! Pure-Rust port of `videolan/vlc` `src/video_output/control.c` (vout internal control).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `src/video_output/control.c` (and companion `control.h`)
//! - Copyright (C) 2009-2010 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Returns the monotonic process-wide epoch used to translate [`VlcTick`] deadlines.
fn monotonic_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Returns the current monotonic timestamp in VLC microsecond ticks (`vlc_tick_now()`).
///
/// Always returns at least [`VLC_TICK_0`] so valid timestamps never collide with
/// [`VLC_TICK_INVALID`].
pub fn vlc_tick_now() -> VlcTick {
    let elapsed_us = monotonic_epoch().elapsed().as_micros();
    let max_offset = (i64::MAX - VLC_TICK_0) as u128;
    VLC_TICK_0 + elapsed_us.min(max_offset) as VlcTick
}

/// Snapshot of [`VoutControl`] state flags and waiter count for inspection and testing.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VoutControlState {
    pub forced_awake: bool,
    pub yielding: bool,
    pub is_held: bool,
    pub pending_count: u32,
}

/// Video output thread synchronization primitive (`vout_control_t`).
///
/// Coordinates exclusive control sections acquired by external threads (`hold` / `release`)
/// with the video output thread's timed wait loop (`wait`).
#[derive(Debug)]
pub struct VoutControl {
    lock: Mutex<VoutControlState>,
    wait_request: Condvar,
    wait_available: Condvar,
}

impl Default for VoutControl {
    fn default() -> Self {
        Self::new()
    }
}

impl VoutControl {
    /// Creates an initialized `VoutControl` matching `vout_control_Init`.
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(VoutControlState::default()),
            wait_request: Condvar::new(),
            wait_available: Condvar::new(),
        }
    }

    /// Re-initializes the control structure in place (`vout_control_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }

    /// Returns a point-in-time snapshot of the internal control state.
    pub fn state(&self) -> VoutControlState {
        *self.lock_state()
    }

    /// Wakes the video output thread from `wait` (`vout_control_Wake`).
    pub fn wake(&self) {
        let mut state = self.lock_state();
        state.forced_awake = true;
        self.wait_request.notify_one();
    }

    /// Acquires exclusive control over the video output (`vout_control_Hold`).
    ///
    /// Blocks until the video output thread enters `wait` (is yielding) and no other
    /// caller currently holds control.
    pub fn hold(&self) {
        let mut state = self.lock_state();
        state.pending_count = state
            .pending_count
            .checked_add(1)
            .expect("vout_control_Hold pending_count overflow");
        self.wait_request.notify_one();

        while state.is_held || !state.yielding {
            state = self
                .wait_available
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }

        state.is_held = true;
        state.pending_count -= 1;
        if state.pending_count == 0 {
            self.wait_request.notify_one();
        }
    }

    /// Acquires exclusive control and returns an RAII guard that releases on drop.
    pub fn hold_guard(&self) -> VoutControlGuard<'_> {
        self.hold();
        VoutControlGuard { ctrl: self }
    }

    /// Releases an active hold while the mutex is already locked (`vout_control_ReleaseUnlocked`).
    fn release_unlocked(&self, state: &mut VoutControlState) {
        assert!(state.is_held, "vout_control_Release called while not held");
        state.is_held = false;
        self.wait_available.notify_all();
    }

    /// Releases exclusive control acquired via [`Self::hold`] (`vout_control_Release`).
    ///
    /// # Panics
    /// Panics if control is not currently held.
    pub fn release(&self) {
        let mut state = self.lock_state();
        self.release_unlocked(&mut state);
    }

    /// Releases exclusive control and wakes the video output thread (`vout_control_ReleaseAndWake`).
    ///
    /// # Panics
    /// Panics if control is not currently held.
    pub fn release_and_wake(&self) {
        let mut state = self.lock_state();
        self.release_unlocked(&mut state);
        state.forced_awake = true;
        self.wait_request.notify_one();
    }

    /// Yields control from inside the video output thread until `deadline` or wake (`vout_control_Wait`).
    ///
    /// If `deadline` is [`VLC_TICK_INVALID`], drains any pending `hold` callers and waits until
    /// they release without performing a timed sleep.
    pub fn wait(&self, deadline: VlcTick) {
        let mut state = self.lock_state();

        state.yielding = true;

        while state.pending_count != 0 {
            // Let vout_control_Hold() callers pass.
            self.wait_available.notify_all();
            state = self
                .wait_request
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }

        if deadline != VLC_TICK_INVALID {
            loop {
                if state.forced_awake {
                    break;
                }

                self.wait_available.notify_all();

                let now = vlc_tick_now();
                if deadline <= now {
                    break;
                }

                let remaining = Duration::from_micros((deadline - now) as u64);
                let (guard, timeout) = self
                    .wait_request
                    .wait_timeout(state, remaining)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state = guard;

                if timeout.timed_out() {
                    break;
                }
            }
        }

        state.yielding = false;

        while state.is_held {
            state = self
                .wait_available
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }

        state.forced_awake = false;
    }

    fn lock_state(&self) -> MutexGuard<'_, VoutControlState> {
        self.lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// RAII guard for an exclusive hold acquired via [`VoutControl::hold_guard`].
#[derive(Debug)]
pub struct VoutControlGuard<'a> {
    ctrl: &'a VoutControl,
}

impl VoutControlGuard<'_> {
    /// Releases the hold and wakes the video output thread, consuming the guard.
    pub fn release_and_wake(self) {
        let ctrl = self.ctrl;
        std::mem::forget(self);
        ctrl.release_and_wake();
    }
}

impl Drop for VoutControlGuard<'_> {
    fn drop(&mut self) {
        self.ctrl.release();
    }
}

/// C-compatible type alias for `vout_control_t`.
pub type vout_control_t = VoutControl;

/// Initializes `ctrl` (`vout_control_Init`).
pub fn vout_control_Init(ctrl: &mut vout_control_t) {
    ctrl.init();
}

/// Wakes the video output thread (`vout_control_Wake`).
pub fn vout_control_Wake(ctrl: &vout_control_t) {
    ctrl.wake();
}

/// Acquires exclusive control (`vout_control_Hold`).
pub fn vout_control_Hold(ctrl: &vout_control_t) {
    ctrl.hold();
}

/// Releases exclusive control (`vout_control_Release`).
pub fn vout_control_Release(ctrl: &vout_control_t) {
    ctrl.release();
}

/// Releases exclusive control and wakes the video output thread (`vout_control_ReleaseAndWake`).
pub fn vout_control_ReleaseAndWake(ctrl: &vout_control_t) {
    ctrl.release_and_wake();
}

/// Waits inside the video output thread until `deadline` or wake (`vout_control_Wait`).
pub fn vout_control_Wait(ctrl: &vout_control_t, deadline: VlcTick) {
    ctrl.wait(deadline);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn init_resets_state_and_wait_invalid_returns_immediately() {
        let mut ctrl = VoutControl::new();
        ctrl.wake();
        assert!(ctrl.state().forced_awake);

        vout_control_Init(&mut ctrl);
        assert_eq!(ctrl.state(), VoutControlState::default());

        vout_control_Wait(&ctrl, VLC_TICK_INVALID);
        assert_eq!(ctrl.state(), VoutControlState::default());
    }

    #[test]
    fn wake_causes_wait_to_exit_early_and_clears_flag() {
        let ctrl = VoutControl::new();
        vout_control_Wake(&ctrl);
        assert!(ctrl.state().forced_awake);

        let start = Instant::now();
        vout_control_Wait(&ctrl, vlc_tick_now() + vlc_tick_from_sec(5));
        assert!(start.elapsed() < Duration::from_secs(1));
        assert!(!ctrl.state().forced_awake);
        assert!(!ctrl.state().yielding);
    }

    #[test]
    fn wait_times_out_at_deadline() {
        let ctrl = VoutControl::new();
        let delay = vlc_tick_from_ms(30);
        let start = Instant::now();
        vout_control_Wait(&ctrl, vlc_tick_now() + delay);

        assert!(start.elapsed() >= Duration::from_millis(20));
        assert_eq!(ctrl.state(), VoutControlState::default());
    }

    #[test]
    fn hold_and_release_synchronize_with_wait_thread() {
        let ctrl = Arc::new(VoutControl::new());
        let wait_exited = Arc::new(AtomicBool::new(false));

        let ctrl_worker = Arc::clone(&ctrl);
        let exited_worker = Arc::clone(&wait_exited);
        let handle = thread::spawn(move || {
            vout_control_Wait(&ctrl_worker, vlc_tick_now() + vlc_tick_from_sec(5));
            exited_worker.store(true, Ordering::SeqCst);
        });

        // Wait until the worker enters `yielding` (or acquire hold directly, which waits for it).
        vout_control_Hold(&ctrl);
        assert!(ctrl.state().is_held);
        assert!(!wait_exited.load(Ordering::SeqCst));

        // Even after a brief pause while held, Wait must not exit until released.
        thread::sleep(Duration::from_millis(20));
        assert!(!wait_exited.load(Ordering::SeqCst));

        vout_control_ReleaseAndWake(&ctrl);
        handle.join().expect("vout wait thread panicked");
        assert!(wait_exited.load(Ordering::SeqCst));
        assert_eq!(ctrl.state(), VoutControlState::default());
    }

    #[test]
    #[should_panic(expected = "vout_control_Release called while not held")]
    fn release_without_hold_panics() {
        let ctrl = VoutControl::new();
        vout_control_Release(&ctrl);
    }
}
