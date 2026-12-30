//! Pure-Rust port of `videolan/vlc` `modules/video_output/win32/inhibit.c`.
//!
//! Windows screen saver inhibition module.
//!
//! Upstream provenance:
//! - File: `modules/video_output/win32/inhibit.c`
//! - Copyright (C) 2018 VLC authors and VideoLAN
//! - Authors: Steve Lhomme <robux4@ycbcr.xyz>
//! - License: LGPL-2.1-or-later (`GNU Lesser General Public License v2.1 or later`)

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "Windows screensaver";
pub const MODULE_DESCRIPTION: &str = "Windows screen saver inhibition";
pub const MODULE_CAPABILITY: &str = "inhibit";
pub const MODULE_SCORE: i32 = 10;

/// Worker thread name set in `Run()` via `vlc_thread_set_name`.
pub const INHIBIT_THREAD_NAME: &str = "vlc-inhibit-win";

/// Inhibition flag constants from `include/vlc_inhibit.h`.
pub const VLC_INHIBIT_NONE: u32 = 0;
pub const VLC_INHIBIT_SUSPEND: u32 = 0x1;
pub const VLC_INHIBIT_DISPLAY: u32 = 0x2;
pub const VLC_INHIBIT_AUDIO: u32 = VLC_INHIBIT_SUSPEND;
pub const VLC_INHIBIT_VIDEO: u32 = VLC_INHIBIT_SUSPEND | VLC_INHIBIT_DISPLAY;

/// Win32 `EXECUTION_STATE` bitflags from `<windows.h>`.
pub type ExecutionState = u32;
pub const ES_SYSTEM_REQUIRED: ExecutionState = 0x0000_0001;
pub const ES_DISPLAY_REQUIRED: ExecutionState = 0x0000_0002;
pub const ES_CONTINUOUS: ExecutionState = 0x8000_0000;

/// Computes the Win32 `EXECUTION_STATE` corresponding to a VLC inhibition mask.
///
/// Mirrors the loop body of `Run()` in `modules/video_output/win32/inhibit.c`:
/// when `VLC_INHIBIT_DISPLAY` is set, both `ES_DISPLAY_REQUIRED` and
/// `ES_SYSTEM_REQUIRED` are combined with `ES_CONTINUOUS` to prevent the
/// monitor from powering off.
pub const fn compute_execution_state(mask: u32) -> ExecutionState {
    let mut state = ES_CONTINUOUS;
    if (mask & VLC_INHIBIT_DISPLAY) != 0 {
        state |= ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED;
    }
    state
}

/// Sink abstraction for Win32 `SetThreadExecutionState`.
///
/// Because Windows requires `SetThreadExecutionState` to be invoked from the
/// same dedicated thread across state updates and teardown, [`VlcInhibit`]
/// owns the sink inside its `"vlc-inhibit-win"` worker thread.
pub trait ExecutionStateSink: Send + 'static {
    /// Applies `state` and returns the previous execution state.
    fn set_thread_execution_state(&mut self, state: ExecutionState) -> ExecutionState;
}

/// Default pure-Rust [`ExecutionStateSink`] tracking the latest execution state
/// atomically without FFI side effects.
#[derive(Debug, Clone)]
pub struct AtomicExecutionStateSink {
    last_state: Arc<AtomicU32>,
}

impl AtomicExecutionStateSink {
    /// Creates a new sink initialized to `ES_CONTINUOUS`.
    pub fn new() -> Self {
        Self {
            last_state: Arc::new(AtomicU32::new(ES_CONTINUOUS)),
        }
    }

    /// Returns a shared handle to the most recently applied execution state.
    pub fn handle(&self) -> Arc<AtomicU32> {
        Arc::clone(&self.last_state)
    }

    /// Reads the most recently applied execution state.
    pub fn current(&self) -> ExecutionState {
        self.last_state.load(Ordering::SeqCst)
    }
}

impl Default for AtomicExecutionStateSink {
    fn default() -> Self {
        Self::new()
    }
}

impl ExecutionStateSink for AtomicExecutionStateSink {
    fn set_thread_execution_state(&mut self, state: ExecutionState) -> ExecutionState {
        self.last_state.swap(state, Ordering::SeqCst)
    }
}

#[derive(Debug)]
struct InhibitState {
    mask: u32,
    exit: bool,
}

#[derive(Debug)]
struct InhibitShared {
    state: Mutex<InhibitState>,
    cond: Condvar,
}

/// Windows screen saver inhibition instance (`vlc_inhibit_t` / `vlc_inhibit_sys_t`).
#[derive(Debug)]
pub struct VlcInhibit {
    shared: Arc<InhibitShared>,
    thread: Option<JoinHandle<()>>,
}

impl VlcInhibit {
    /// Opens a Windows screen saver inhibitor using [`AtomicExecutionStateSink`].
    ///
    /// Mirrors `OpenInhibit` in `modules/video_output/win32/inhibit.c`.
    pub fn open() -> VlcResult<Self> {
        Self::open_with_sink(AtomicExecutionStateSink::new())
    }

    /// Opens a Windows screen saver inhibitor with an explicit [`ExecutionStateSink`].
    ///
    /// Spawns the dedicated `"vlc-inhibit-win"` worker thread so all calls to
    /// `set_thread_execution_state` occur on the same thread.
    pub fn open_with_sink<S: ExecutionStateSink>(sink: S) -> VlcResult<Self> {
        let shared = Arc::new(InhibitShared {
            state: Mutex::new(InhibitState {
                mask: VLC_INHIBIT_NONE,
                exit: false,
            }),
            cond: Condvar::new(),
        });

        let thread_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name(INHIBIT_THREAD_NAME.to_string())
            .spawn(move || run_worker(thread_shared, sink))
            .map_err(|e| VlcError::Generic(format!("failed to spawn {INHIBIT_THREAD_NAME}: {e}")))?;

        Ok(Self {
            shared,
            thread: Some(handle),
        })
    }

    /// Updates the inhibition bitmask (`VLC_INHIBIT_*`) and wakes the worker thread.
    ///
    /// Mirrors `Inhibit(vlc_inhibit_t *ih, unsigned mask)`.
    pub fn inhibit(&self, mask: u32) {
        let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.mask = mask;
        self.shared.cond.notify_one();
    }

    /// Returns the currently configured inhibition bitmask.
    pub fn current_mask(&self) -> u32 {
        let guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.mask
    }

    /// Signals the worker thread to exit, restores `ES_CONTINUOUS`, and joins it.
    ///
    /// Mirrors `CloseInhibit(vlc_object_t *obj)`. Calling `close` multiple times
    /// is safe and idempotent.
    pub fn close(&mut self) {
        if let Some(handle) = self.thread.take() {
            {
                let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
                guard.exit = true;
                self.shared.cond.notify_one();
            }
            let _ = handle.join();
        }
    }
}

impl Drop for VlcInhibit {
    fn drop(&mut self) {
        self.close();
    }
}

/// Worker entry point mirroring `Run(void* obj)` in `modules/video_output/win32/inhibit.c`.
fn run_worker<S: ExecutionStateSink>(shared: Arc<InhibitShared>, mut sink: S) {
    let mut guard = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    while !guard.exit {
        let state = compute_execution_state(guard.mask);
        sink.set_thread_execution_state(state);
        guard = shared.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
    }
    drop(guard);
    sink.set_thread_execution_state(ES_CONTINUOUS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    struct RecordingSink {
        log: Arc<(Mutex<Vec<(thread::ThreadId, ExecutionState)>>, Condvar)>,
        prev: ExecutionState,
    }

    impl RecordingSink {
        fn new() -> (
            Self,
            Arc<(Mutex<Vec<(thread::ThreadId, ExecutionState)>>, Condvar)>,
        ) {
            let log = Arc::new((Mutex::new(Vec::new()), Condvar::new()));
            (
                Self {
                    log: Arc::clone(&log),
                    prev: ES_CONTINUOUS,
                },
                log,
            )
        }
    }

    impl ExecutionStateSink for RecordingSink {
        fn set_thread_execution_state(&mut self, state: ExecutionState) -> ExecutionState {
            let old = self.prev;
            self.prev = state;
            let (lock, cv) = &*self.log;
            let mut entries = lock.lock().unwrap();
            entries.push((thread::current().id(), state));
            cv.notify_all();
            old
        }
    }

    fn wait_for_len(
        log: &(Mutex<Vec<(thread::ThreadId, ExecutionState)>>, Condvar),
        target_len: usize,
    ) -> Vec<(thread::ThreadId, ExecutionState)> {
        let (lock, cv) = log;
        let deadline = Instant::now() + Duration::from_millis(500);
        let mut guard = lock.lock().unwrap();
        while guard.len() < target_len {
            let rem = deadline.saturating_duration_since(Instant::now());
            assert!(!rem.is_zero(), "timed out waiting for {target_len} sink calls");
            let (next, _) = cv.wait_timeout(guard, rem).unwrap();
            guard = next;
        }
        guard.clone()
    }

    #[test]
    fn constants_and_execution_state_mapping() {
        assert_eq!(MODULE_CAPABILITY, "inhibit");
        assert_eq!(MODULE_SCORE, 10);
        assert_eq!(INHIBIT_THREAD_NAME, "vlc-inhibit-win");

        assert_eq!(compute_execution_state(VLC_INHIBIT_NONE), ES_CONTINUOUS);
        assert_eq!(compute_execution_state(VLC_INHIBIT_SUSPEND), ES_CONTINUOUS);
        assert_eq!(
            compute_execution_state(VLC_INHIBIT_DISPLAY),
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        );
        assert_eq!(
            compute_execution_state(VLC_INHIBIT_VIDEO),
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        );
        assert_eq!(compute_execution_state(VLC_INHIBIT_AUDIO), ES_CONTINUOUS);
    }

    #[test]
    fn worker_applies_states_on_single_thread_and_resets_on_close() {
        let (sink, log) = RecordingSink::new();
        let mut ih = VlcInhibit::open_with_sink(sink).expect("open_with_sink failed");

        let entries = wait_for_len(&log, 1);
        assert_eq!(entries[0].1, ES_CONTINUOUS);

        ih.inhibit(VLC_INHIBIT_DISPLAY);
        assert_eq!(ih.current_mask(), VLC_INHIBIT_DISPLAY);
        let entries = wait_for_len(&log, 2);
        assert_eq!(
            entries[1].1,
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        );

        ih.inhibit(VLC_INHIBIT_NONE);
        let entries = wait_for_len(&log, 3);
        assert_eq!(entries[2].1, ES_CONTINUOUS);

        ih.close();
        let entries = wait_for_len(&log, 4);
        assert_eq!(entries.last().unwrap().1, ES_CONTINUOUS);

        let worker_tid = entries[0].0;
        assert_ne!(worker_tid, thread::current().id());
        assert!(entries.iter().all(|(tid, _)| *tid == worker_tid));
    }

    #[test]
    fn drop_restores_es_continuous_and_joins_cleanly() {
        let (sink, log) = RecordingSink::new();
        {
            let ih = VlcInhibit::open_with_sink(sink).expect("open_with_sink failed");
            let _ = wait_for_len(&log, 1);
            ih.inhibit(VLC_INHIBIT_VIDEO);
            let entries = wait_for_len(&log, 2);
            assert_eq!(
                entries[1].1,
                ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
            );
        }

        let (lock, _) = &*log;
        let entries = lock.lock().unwrap();
        assert!(entries.len() >= 3);
        assert_eq!(entries.last().unwrap().1, ES_CONTINUOUS);
    }

    #[test]
    fn default_open_tracks_state_and_closes_idempotently() {
        let mut ih = VlcInhibit::open().expect("open failed");
        assert_eq!(ih.current_mask(), VLC_INHIBIT_NONE);
        ih.inhibit(VLC_INHIBIT_VIDEO);
        assert_eq!(ih.current_mask(), VLC_INHIBIT_VIDEO);
        ih.close();
        ih.close();
    }
}
