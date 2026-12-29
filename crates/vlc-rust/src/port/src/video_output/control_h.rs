//! Pure-Rust port of `videolan/vlc` `src/video_output/control.h` (vout internal control).
//!
//! Upstream provenance: `src/video_output/control.h` (Copyright (C) 2009-2010 Laurent Aimar),
//! licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GPL-2.0-or-later.
//!
//! Provides the synchronization primitive (`VoutControl` / `vout_control_t`) coordinating
//! external control threads (`wake`, `hold`, `release`, `release_and_wake`) with the video
//! output thread (`wait`).

use std::fmt;
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Monotonic process epoch used to convert `VlcTick` deadlines into `Duration` timeouts.
fn monotonic_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Returns the current monotonic `VlcTick` anchored at `VLC_TICK_0`.
///
/// Suitable for constructing deadlines passed to [`VoutControl::wait`] /
/// [`vout_control_Wait`].
pub fn vout_control_tick_now() -> VlcTick {
    let elapsed_us = monotonic_epoch().elapsed().as_micros();
    let clamped = elapsed_us.min(i64::MAX.saturating_sub(VLC_TICK_0) as u128) as i64;
    VLC_TICK_0.saturating_add(clamped)
}

/// Internal state protected by `VoutControl`'s mutex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct VoutControlState {
    forced_awake: bool,
    yielding: bool,
    is_held: bool,
    pending_count: u32,
}

/// Snapshot of [`VoutControl`] state flags for diagnostics and inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoutControlSnapshot {
    pub forced_awake: bool,
    pub yielding: bool,
    pub is_held: bool,
    pub pending_count: u32,
}

/// Video output internal thread control primitive (`vout_control_t`).
///
/// Coordinates exclusive control sections (`hold` / `release`) from outside the
/// vout thread with timed/yielding waits (`wait`) inside the vout thread.
pub struct VoutControl {
    state: Mutex<VoutControlState>,
    wait_request: Condvar,
    /// Signaled when control becomes available (`yielding && !is_held`, or `!is_held` for `wait`).
    wait_available: Condvar,
}

/// Upstream C type alias for [`VoutControl`].
#[allow(non_camel_case_types)]
pub type vout_control_t = VoutControl;

impl Default for VoutControl {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VoutControl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let snap = self.snapshot();
        f.debug_struct("VoutControl")
            .field("forced_awake", &snap.forced_awake)
            .field("yielding", &snap.yielding)
            .field("is_held", &snap.is_held)
            .field("pending_count", &snap.pending_count)
            .finish()
    }
}

impl VoutControl {
    /// Creates a new initialized `VoutControl` (`vout_control_Init`).
    pub fn new() -> Self {
        Self {
            state: Mutex::new(VoutControlState::default()),
            wait_request: Condvar::new(),
            wait_available: Condvar::new(),
        }
    }

    /// Resets control state back to freshly initialized defaults (`vout_control_Init`).
    pub fn init(&self) {
        let mut state = self.lock_state();
        *state = VoutControlState::default();
    }

    /// Returns a point-in-time snapshot of the internal control flags.
    pub fn snapshot(&self) -> VoutControlSnapshot {
        let state = self.lock_state();
        VoutControlSnapshot {
            forced_awake: state.forced_awake,
            yielding: state.yielding,
            is_held: state.is_held,
            pending_count: state.pending_count,
        }
    }

    /// Wakes the vout thread from a `wait` call (`vout_control_Wake`).
    pub fn wake(&self) {
        let mut state = self.lock_state();
        state.forced_awake = true;
        self.wait_request.notify_one();
    }

    /// Acquires exclusive control over the vout thread (`vout_control_Hold`).
    ///
    /// Blocks until the vout thread enters a yielding state and no other caller
    /// currently holds control.
    pub fn hold(&self) {
        let mut state = self.lock_state();
        state.pending_count = state.pending_count.saturating_add(1);
        self.wait_request.notify_one();
        while state.is_held || !state.yielding {
            state = self.wait_cond(&self.wait_available, state);
        }
        state.is_held = true;
        state.pending_count = state.pending_count.saturating_sub(1);
        if state.pending_count == 0 {
            self.wait_request.notify_one();
        }
    }

    /// Acquires exclusive control and returns an RAII guard that releases on drop.
    pub fn hold_guard(&self) -> VoutControlGuard<'_> {
        self.hold();
        VoutControlGuard {
            ctrl: self,
            released: false,
        }
    }

    /// Releases previously acquired control (`vout_control_Release`).
    ///
    /// # Panics
    /// Panics if the control is not currently held (mirroring upstream `assert(ctrl->is_held)`).
    pub fn release(&self) {
        let mut state = self.lock_state();
        assert!(state.is_held, "vout_control_Release called when not held");
        self.release_locked(&mut state);
    }

    /// Fallible variant of [`Self::release`] returning `Err(VlcError::InvalidArg)` if not held.
    pub fn try_release(&self) -> VlcResult<()> {
        let mut state = self.lock_state();
        if !state.is_held {
            return Err(VlcError::InvalidArg(
                "vout control is not currently held".to_owned(),
            ));
        }
        self.release_locked(&mut state);
        Ok(())
    }

    /// Releases previously acquired control and wakes the vout thread
    /// (`vout_control_ReleaseAndWake`).
    ///
    /// # Panics
    /// Panics if the control is not currently held (mirroring upstream `assert(ctrl->is_held)`).
    pub fn release_and_wake(&self) {
        let mut state = self.lock_state();
        assert!(
            state.is_held,
            "vout_control_ReleaseAndWake called when not held"
        );
        self.release_locked(&mut state);
        state.forced_awake = true;
        self.wait_request.notify_one();
    }

    /// Fallible variant of [`Self::release_and_wake`] returning
    /// `Err(VlcError::InvalidArg)` if not held.
    pub fn try_release_and_wake(&self) -> VlcResult<()> {
        let mut state = self.lock_state();
        if !state.is_held {
            return Err(VlcError::InvalidArg(
                "vout control is not currently held".to_owned(),
            ));
        }
        self.release_locked(&mut state);
        state.forced_awake = true;
        self.wait_request.notify_one();
        Ok(())
    }

    /// Yields to pending control holders and optionally waits until `deadline`
    /// (`vout_control_Wait`).
    ///
    /// Must only be called from inside the vout thread. Passing [`VLC_TICK_INVALID`]
    /// yields to any pending `hold` callers and returns once control is released,
    /// without waiting on a timer.
    pub fn wait(&self, deadline: VlcTick) {
        let mut state = self.lock_state();
        state.yielding = true;

        while state.pending_count != 0 {
            self.wait_available.notify_all();
            state = self.wait_cond(&self.wait_request, state);
        }

        if deadline != VLC_TICK_INVALID {
            loop {
                if state.forced_awake {
                    break;
                }
                self.wait_available.notify_all();
                let now = vout_control_tick_now();
                if now >= deadline {
                    break;
                }
                let remaining = Duration::from_micros((deadline - now) as u64);
                let (next_state, wait_res) = self
                    .wait_request
                    .wait_timeout(state, remaining)
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                state = next_state;
                if wait_res.timed_out() {
                    break;
                }
            }
        }

        state.yielding = false;

        while state.is_held {
            state = self.wait_cond(&self.wait_available, state);
        }

        state.forced_awake = false;
    }

    /// Relative-duration convenience wrapper around [`Self::wait`].
    ///
    /// Passing `None` behaves identically to `wait(VLC_TICK_INVALID)`.
    pub fn wait_timeout(&self, timeout: Option<Duration>) {
        let deadline = match timeout {
            None => VLC_TICK_INVALID,
            Some(dur) => {
                let us = dur.as_micros().min(i64::MAX as u128) as i64;
                vout_control_tick_now().saturating_add(us)
            }
        };
        self.wait(deadline);
    }

    fn lock_state(&self) -> MutexGuard<'_, VoutControlState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn wait_cond<'a>(
        &self,
        cond: &Condvar,
        guard: MutexGuard<'a, VoutControlState>,
    ) -> MutexGuard<'a, VoutControlState> {
        cond.wait(guard)
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn release_locked(&self, state: &mut VoutControlState) {
        state.is_held = false;
        self.wait_available.notify_all();
    }
}

/// RAII guard for an acquired [`VoutControl::hold`] lock.
#[derive(Debug)]
pub struct VoutControlGuard<'a> {
    ctrl: &'a VoutControl,
    released: bool,
}

impl VoutControlGuard<'_> {
    /// Releases control and wakes the vout thread (`vout_control_ReleaseAndWake`).
    pub fn release_and_wake(mut self) {
        self.released = true;
        self.ctrl.release_and_wake();
    }
}

impl Drop for VoutControlGuard<'_> {
    fn drop(&mut self) {
        if !self.released {
            let _ = self.ctrl.try_release();
        }
    }
}

/// Initializes a `vout_control_t` (`vout_control_Init`).
#[allow(non_snake_case)]
pub fn vout_control_Init(ctrl: &VoutControl) {
    ctrl.init();
}

/// Wakes the vout thread from outside (`vout_control_Wake`).
#[allow(non_snake_case)]
pub fn vout_control_Wake(ctrl: &VoutControl) {
    ctrl.wake();
}

/// Acquires exclusive control from outside the vout thread (`vout_control_Hold`).
#[allow(non_snake_case)]
pub fn vout_control_Hold(ctrl: &VoutControl) {
    ctrl.hold();
}

/// Releases exclusive control acquired via `vout_control_Hold` (`vout_control_Release`).
#[allow(non_snake_case)]
pub fn vout_control_Release(ctrl: &VoutControl) {
    ctrl.release();
}

/// Releases exclusive control and wakes the vout thread (`vout_control_ReleaseAndWake`).
#[allow(non_snake_case)]
pub fn vout_control_ReleaseAndWake(ctrl: &VoutControl) {
    ctrl.release_and_wake();
}

/// Yields and waits until `deadline` inside the vout thread (`vout_control_Wait`).
#[allow(non_snake_case)]
pub fn vout_control_Wait(ctrl: &VoutControl, deadline: VlcTick) {
    ctrl.wait(deadline);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    #[test]
    fn init_and_try_release_errors_when_not_held() {
        let ctrl = VoutControl::new();
        assert_eq!(
            ctrl.snapshot(),
            VoutControlSnapshot {
                forced_awake: false,
                yielding: false,
                is_held: false,
                pending_count: 0,
            }
        );
        assert!(matches!(ctrl.try_release(), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            ctrl.try_release_and_wake(),
            Err(VlcError::InvalidArg(_))
        ));

        vout_control_Wake(&ctrl);
        assert!(ctrl.snapshot().forced_awake);

        vout_control_Init(&ctrl);
        assert!(!ctrl.snapshot().forced_awake);
    }

    #[test]
    fn wait_invalid_deadline_and_wake_reset() {
        let ctrl = VoutControl::new();
        vout_control_Wait(&ctrl, VLC_TICK_INVALID);
        let snap = ctrl.snapshot();
        assert!(!snap.yielding);
        assert!(!snap.is_held);
        assert!(!snap.forced_awake);
        assert_eq!(snap.pending_count, 0);

        vout_control_Wake(&ctrl);
        assert!(ctrl.snapshot().forced_awake);

        // With forced_awake already set, wait returns immediately despite far deadline.
        let start = Instant::now();
        vout_control_Wait(&ctrl, vout_control_tick_now() + vlc_tick_from_ms(5_000));
        assert!(start.elapsed() < Duration::from_millis(1_500));
        assert!(!ctrl.snapshot().forced_awake);
    }

    #[test]
    fn hold_waits_for_yield_and_blocks_wait_until_released() {
        let ctrl = Arc::new(VoutControl::new());
        let acquired = Arc::new(AtomicBool::new(false));

        let ctrl_worker = Arc::clone(&ctrl);
        let acquired_worker = Arc::clone(&acquired);
        let handle = thread::spawn(move || {
            vout_control_Hold(&ctrl_worker);
            assert!(ctrl_worker.snapshot().is_held);
            acquired_worker.store(true, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(15));
            vout_control_Release(&ctrl_worker);
        });

        // Wait until the worker registers as a pending holder.
        while ctrl.snapshot().pending_count == 0 {
            thread::yield_now();
        }

        // VLC_TICK_INVALID must still drain pending holders and wait for release.
        vout_control_Wait(&ctrl, VLC_TICK_INVALID);

        assert!(acquired.load(Ordering::SeqCst));
        let snap = ctrl.snapshot();
        assert!(!snap.is_held);
        assert!(!snap.yielding);
        assert_eq!(snap.pending_count, 0);

        handle.join().expect("holder thread panicked");
    }

    #[test]
    fn hold_guard_release_and_wake_interrupts_timed_wait() {
        let ctrl = Arc::new(VoutControl::new());
        let vout_ctrl = Arc::clone(&ctrl);

        let vout_thread = thread::spawn(move || {
            let start = Instant::now();
            vout_ctrl.wait(vout_control_tick_now() + vlc_tick_from_ms(5_000));
            start.elapsed()
        });

        let guard = ctrl.hold_guard();
        assert!(ctrl.snapshot().is_held);
        guard.release_and_wake();

        let elapsed = vout_thread.join().expect("vout thread panicked");
        assert!(elapsed < Duration::from_millis(1_500));
        let snap = ctrl.snapshot();
        assert!(!snap.is_held);
        assert!(!snap.yielding);
        assert!(!snap.forced_awake);
    }
}
