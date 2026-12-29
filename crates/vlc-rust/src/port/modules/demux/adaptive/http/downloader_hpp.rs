//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/Downloader.hpp`
//! (and its associated runtime state machine in `Downloader.cpp`).
//!
//! Copyright (C) 2015 - VideoLAN Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};

use crate::prelude::{VlcError, VlcResult};

/// Default chunk bufferization read size (`HTTPChunkSource::CHUNK_SIZE`).
pub const HTTP_CHUNK_SIZE: usize = 32_768;

/// Thread name assigned to the adaptive HTTP downloader worker (`"vlc-adapt-dl"`).
pub const DOWNLOADER_THREAD_NAME: &str = "vlc-adapt-dl";

/// Pure-Rust interface corresponding to `adaptive::http::HTTPChunkBufferedSource`
/// as consumed by `adaptive::http::Downloader`.
pub trait HttpChunkBufferedSource: Send + Sync {
    /// Marks the source as held by the downloader queue so it is not recycled prematurely.
    fn hold(&self);

    /// Releases the downloader's hold on the source once buffered or cancelled.
    fn release(&self);

    /// Returns `true` when the source has completed downloading (`EOF` or done).
    fn is_done(&self) -> bool;

    /// Pulls up to `chunk_size` bytes into the source's internal read cache.
    fn bufferize(&self, chunk_size: usize);
}

/// Shared handle to a buffered HTTP chunk source.
pub type BufferedSourceRef = Arc<dyn HttpChunkBufferedSource>;

struct DownloaderState {
    killed: bool,
    cancel_current: bool,
    chunks: VecDeque<BufferedSourceRef>,
    current: Option<BufferedSourceRef>,
}

struct DownloaderShared {
    lock: Mutex<DownloaderState>,
    wait_cond: Condvar,
    updated_cond: Condvar,
}

impl DownloaderShared {
    fn lock_state(&self) -> MutexGuard<'_, DownloaderState> {
        match self.lock.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn wait_for_work<'a>(
        &self,
        guard: MutexGuard<'a, DownloaderState>,
    ) -> MutexGuard<'a, DownloaderState> {
        match self.wait_cond.wait(guard) {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn wait_for_update<'a>(
        &self,
        guard: MutexGuard<'a, DownloaderState>,
    ) -> MutexGuard<'a, DownloaderState> {
        match self.updated_cond.wait(guard) {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}

/// Background sequential chunk downloader for adaptive HTTP streaming
/// (`adaptive::http::Downloader`).
///
/// Mirrors the non-copyable VLC `Downloader` lifecycle: callers [`schedule`](Self::schedule)
/// buffered sources onto a FIFO queue, a dedicated worker thread (`vlc-adapt-dl`)
/// drains them via [`HttpChunkBufferedSource::bufferize`], and [`cancel`](Self::cancel)
/// synchronizes with the worker before removing or releasing a source.
pub struct Downloader {
    shared: Arc<DownloaderShared>,
    thread_handle: Option<JoinHandle<()>>,
}

impl Downloader {
    /// Creates a new `Downloader` in the idle, unstarted state.
    pub fn new() -> Self {
        Self {
            shared: Arc::new(DownloaderShared {
                lock: Mutex::new(DownloaderState {
                    killed: false,
                    cancel_current: false,
                    chunks: VecDeque::new(),
                    current: None,
                }),
                wait_cond: Condvar::new(),
                updated_cond: Condvar::new(),
            }),
            thread_handle: None,
        }
    }

    /// Starts the background downloader thread if it is not already running.
    ///
    /// Returns `true` if the worker thread is active (either newly spawned or
    /// already running), or `false` if spawning failed.
    pub fn start(&mut self) -> bool {
        self.try_start().is_ok()
    }

    /// Fallible variant of [`start`](Self::start) returning a [`VlcResult`].
    pub fn try_start(&mut self) -> VlcResult<()> {
        if self.thread_handle.is_some() {
            return Ok(());
        }

        let shared = Arc::clone(&self.shared);
        let handle = thread::Builder::new()
            .name(DOWNLOADER_THREAD_NAME.to_string())
            .spawn(move || Self::run_loop(shared))
            .map_err(|err| VlcError::Generic(format!("failed to spawn downloader thread: {err}")))?;

        self.thread_handle = Some(handle);
        Ok(())
    }

    /// Returns `true` if the background downloader thread has been started and not yet joined.
    pub fn is_running(&self) -> bool {
        self.thread_handle.is_some()
    }

    /// Returns the number of buffered chunk sources currently queued.
    pub fn pending_count(&self) -> usize {
        self.shared.lock_state().chunks.len()
    }

    /// Returns `true` if shutdown has been requested.
    pub fn is_killed(&self) -> bool {
        self.shared.lock_state().killed
    }

    /// Returns `true` if a `cancel` call has requested aborting the active chunk.
    pub fn is_cancelling(&self) -> bool {
        self.shared.lock_state().cancel_current
    }

    /// Holds `source`, appends it to the download queue, and wakes the worker thread.
    pub fn schedule(&self, source: BufferedSourceRef) {
        let mut state = self.shared.lock_state();
        source.hold();
        state.chunks.push_back(source);
        self.shared.wait_cond.notify_one();
    }

    /// Cancels `source`, waiting if it is currently being bufferized, and removes
    /// any remaining queued references if the source is not yet done.
    pub fn cancel(&self, source: &BufferedSourceRef) {
        let mut state = self.shared.lock_state();
        while state
            .current
            .as_ref()
            .is_some_and(|cur| Arc::ptr_eq(cur, source))
        {
            state.cancel_current = true;
            state = self.shared.wait_for_update(state);
        }

        if !source.is_done() {
            let mut removed = 0usize;
            state.chunks.retain(|entry| {
                if Arc::ptr_eq(entry, source) {
                    removed += 1;
                    false
                } else {
                    true
                }
            });
            for _ in 0..removed {
                source.release();
            }
        }
    }

    fn kill(&self) {
        let mut state = self.shared.lock_state();
        state.killed = true;
        self.shared.wait_cond.notify_all();
    }

    fn run_loop(shared: Arc<DownloaderShared>) {
        loop {
            let current_source = {
                let mut state = shared.lock_state();
                while state.chunks.is_empty() && !state.killed {
                    state = shared.wait_for_work(state);
                }

                if state.killed {
                    break;
                }

                let front = state.chunks.front().cloned();
                state.current = front.clone();
                front
            };

            if let Some(ref source) = current_source {
                source.bufferize(HTTP_CHUNK_SIZE);
            }

            {
                let mut state = shared.lock_state();
                if let Some(ref source) = current_source {
                    if source.is_done() || state.cancel_current {
                        if state
                            .chunks
                            .front()
                            .is_some_and(|front| Arc::ptr_eq(front, source))
                        {
                            state.chunks.pop_front();
                        }
                        source.release();
                    }
                }
                state.cancel_current = false;
                state.current = None;
                shared.updated_cond.notify_all();
            }
        }
    }
}

impl Default for Downloader {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Downloader {
    fn drop(&mut self) {
        self.kill();
        if let Some(handle) = self.thread_handle.take() {
            let _ = handle.join();
        }
        let mut state = self.shared.lock_state();
        while let Some(source) = state.chunks.pop_front() {
            source.release();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    struct MockChunkSource {
        id: usize,
        chunks_to_read: AtomicUsize,
        held: AtomicBool,
        hold_calls: AtomicUsize,
        release_calls: AtomicUsize,
        last_chunk_size: AtomicUsize,
        done: AtomicBool,
        log: Arc<Mutex<Vec<usize>>>,
        enter_signal: Option<Arc<(Mutex<bool>, Condvar)>>,
        proceed_signal: Option<Arc<(Mutex<bool>, Condvar)>>,
        done_notify: Option<Arc<(Mutex<usize>, Condvar)>>,
    }

    impl MockChunkSource {
        fn new(
            id: usize,
            chunks_to_read: usize,
            log: Arc<Mutex<Vec<usize>>>,
            done_notify: Option<Arc<(Mutex<usize>, Condvar)>>,
        ) -> Self {
            Self {
                id,
                chunks_to_read: AtomicUsize::new(chunks_to_read),
                held: AtomicBool::new(false),
                hold_calls: AtomicUsize::new(0),
                release_calls: AtomicUsize::new(0),
                last_chunk_size: AtomicUsize::new(0),
                done: AtomicBool::new(false),
                log,
                enter_signal: None,
                proceed_signal: None,
                done_notify,
            }
        }
    }

    impl HttpChunkBufferedSource for MockChunkSource {
        fn hold(&self) {
            self.held.store(true, Ordering::SeqCst);
            self.hold_calls.fetch_add(1, Ordering::SeqCst);
        }

        fn release(&self) {
            self.held.store(false, Ordering::SeqCst);
            self.release_calls.fetch_add(1, Ordering::SeqCst);
            if let Some(ref notify) = self.done_notify {
                let (lock, cond) = &**notify;
                let mut count = lock.lock().unwrap();
                *count += 1;
                cond.notify_all();
            }
        }

        fn is_done(&self) -> bool {
            self.done.load(Ordering::SeqCst)
        }

        fn bufferize(&self, chunk_size: usize) {
            self.last_chunk_size.store(chunk_size, Ordering::SeqCst);
            self.log.lock().unwrap().push(self.id);

            if let Some(ref enter) = self.enter_signal {
                let (lock, cond) = &**enter;
                let mut entered = lock.lock().unwrap();
                *entered = true;
                cond.notify_all();
            }

            if let Some(ref proceed) = self.proceed_signal {
                let (lock, cond) = &**proceed;
                let mut guard = lock.lock().unwrap();
                while !*guard {
                    let (next, res) = cond.wait_timeout(guard, Duration::from_millis(500)).unwrap();
                    guard = next;
                    if res.timed_out() {
                        break;
                    }
                }
            }

            let prev = self
                .chunks_to_read
                .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |v| {
                    Some(v.saturating_sub(1))
                })
                .unwrap_or(0);
            if prev <= 1 {
                self.done.store(true, Ordering::SeqCst);
            }
        }
    }

    #[test]
    fn initial_state_and_constants() {
        let dl = Downloader::new();
        assert_eq!(HTTP_CHUNK_SIZE, 32_768);
        assert_eq!(DOWNLOADER_THREAD_NAME, "vlc-adapt-dl");
        assert!(!dl.is_running());
        assert!(!dl.is_killed());
        assert_eq!(dl.pending_count(), 0);
    }

    #[test]
    fn schedule_and_start_processes_fifo_to_completion() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let notify = Arc::new((Mutex::new(0usize), Condvar::new()));

        let src1 = Arc::new(MockChunkSource::new(
            1,
            2,
            Arc::clone(&log),
            Some(Arc::clone(&notify)),
        ));
        let src2 = Arc::new(MockChunkSource::new(
            2,
            1,
            Arc::clone(&log),
            Some(Arc::clone(&notify)),
        ));

        let mut dl = Downloader::new();
        dl.schedule(src1.clone());
        dl.schedule(src2.clone());
        assert_eq!(dl.pending_count(), 2);
        assert!(src1.held.load(Ordering::SeqCst));
        assert!(src2.held.load(Ordering::SeqCst));

        assert!(dl.start());
        assert!(dl.start()); // idempotent start
        assert!(dl.is_running());

        let (lock, cond) = &*notify;
        let mut released = lock.lock().unwrap();
        while *released < 2 {
            let (next, res) = cond
                .wait_timeout(released, Duration::from_millis(500))
                .unwrap();
            released = next;
            assert!(!res.timed_out(), "downloader did not finish within timeout");
        }
        drop(released);

        assert!(src1.is_done());
        assert!(src2.is_done());
        assert!(!src1.held.load(Ordering::SeqCst));
        assert!(!src2.held.load(Ordering::SeqCst));
        assert_eq!(src1.hold_calls.load(Ordering::SeqCst), 1);
        assert_eq!(src2.hold_calls.load(Ordering::SeqCst), 1);
        assert_eq!(src1.release_calls.load(Ordering::SeqCst), 1);
        assert_eq!(src2.release_calls.load(Ordering::SeqCst), 1);
        assert_eq!(src1.last_chunk_size.load(Ordering::SeqCst), HTTP_CHUNK_SIZE);
        assert_eq!(src2.last_chunk_size.load(Ordering::SeqCst), HTTP_CHUNK_SIZE);
        assert_eq!(dl.pending_count(), 0);
        assert_eq!(*log.lock().unwrap(), vec![1, 1, 2]);
    }

    #[test]
    fn cancel_queued_source_before_start_releases_only_target() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let src1 = Arc::new(MockChunkSource::new(1, 1, Arc::clone(&log), None));
        let src2 = Arc::new(MockChunkSource::new(2, 1, Arc::clone(&log), None));

        let dl = Downloader::new();
        dl.schedule(src1.clone());
        dl.schedule(src2.clone());
        assert_eq!(dl.pending_count(), 2);

        let src1_ref: BufferedSourceRef = src1.clone();
        dl.cancel(&src1_ref);

        assert_eq!(dl.pending_count(), 1);
        assert!(!src1.held.load(Ordering::SeqCst));
        assert_eq!(src1.release_calls.load(Ordering::SeqCst), 1);
        assert!(src2.held.load(Ordering::SeqCst));
        assert_eq!(src2.release_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn cancel_active_source_waits_and_aborts_current() {
        use std::time::Instant;

        let log = Arc::new(Mutex::new(Vec::new()));
        let enter = Arc::new((Mutex::new(false), Condvar::new()));
        let proceed = Arc::new((Mutex::new(false), Condvar::new()));
        let notify = Arc::new((Mutex::new(0usize), Condvar::new()));

        let mut active = MockChunkSource::new(7, 5, Arc::clone(&log), Some(Arc::clone(&notify)));
        active.enter_signal = Some(Arc::clone(&enter));
        active.proceed_signal = Some(Arc::clone(&proceed));
        let active = Arc::new(active);

        let mut dl = Downloader::new();
        assert!(dl.start());
        let dl = Arc::new(dl);
        dl.schedule(active.clone());

        // Wait until worker is inside `bufferize` for `active`.
        {
            let (lock, cond) = &*enter;
            let mut entered = lock.lock().unwrap();
            while !*entered {
                let (next, res) = cond
                    .wait_timeout(entered, Duration::from_millis(500))
                    .unwrap();
                entered = next;
                assert!(!res.timed_out(), "worker never entered bufferize");
            }
        }

        // Start cancel on a background thread and wait deterministically until
        // `cancel()` sets `cancel_current` and waits on `updated_cond`.
        let dl_cancel = Arc::clone(&dl);
        let active_ref: BufferedSourceRef = active.clone();
        let cancel_thread = thread::spawn(move || {
            dl_cancel.cancel(&active_ref);
        });

        let deadline = Instant::now() + Duration::from_millis(500);
        while !dl.is_cancelling() {
            assert!(
                Instant::now() < deadline,
                "cancel thread did not set cancel_current in time"
            );
            thread::yield_now();
        }

        // Now unblock `bufferize` so the worker finishes its single iteration and sees `cancel_current`.
        {
            let (lock, cond) = &*proceed;
            let mut guard = lock.lock().unwrap();
            *guard = true;
            cond.notify_all();
        }

        cancel_thread.join().unwrap();

        // Cancelled after 1st chunk even though chunks_to_read started at 5 (`!is_done()`).
        assert!(!active.is_done());
        assert!(!active.held.load(Ordering::SeqCst));
        assert_eq!(active.hold_calls.load(Ordering::SeqCst), 1);
        assert_eq!(active.release_calls.load(Ordering::SeqCst), 1);
        assert_eq!(dl.pending_count(), 0);
        assert_eq!(*log.lock().unwrap(), vec![7]);
    }
}
