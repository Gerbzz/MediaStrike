//! Pure-Rust port of `videolan/vlc`:
//! `modules/demux/adaptive/http/Downloader.cpp` (and `Downloader.hpp` interface).
//!
//! Preserves upstream VLC LGPL-2.1-or-later provenance:
//! Copyright (C) 2015 - VideoLAN Authors
//!
//! Provides the background HTTP chunk buffering queue (`Downloader`) and the
//! self-contained `BufferedChunkSource` contract mirroring
//! `adaptive::http::HTTPChunkBufferedSource` and `HTTPChunkSource::CHUNK_SIZE`.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Default bufferize chunk size (`HTTPChunkSource::CHUNK_SIZE = 32768`).
pub const HTTP_CHUNK_SIZE: usize = 32_768;

/// OS thread name assigned to the downloader worker (`"vlc-adapt-dl"`).
pub const DOWNLOADER_THREAD_NAME: &str = "vlc-adapt-dl";

/// Trait mirroring the subset of `adaptive::http::HTTPChunkBufferedSource`
/// driven by `Downloader`.
pub trait BufferedChunkSource: Send + Sync {
    /// Buffers up to `read_size` bytes into the chunk source.
    fn bufferize(&self, read_size: usize);

    /// Returns `true` when buffering for this chunk source has completed.
    fn is_done(&self) -> bool;

    /// Marks the chunk source as held by the downloader queue.
    fn hold(&self);

    /// Releases the downloader's hold on the chunk source.
    fn release(&self);
}

#[derive(Default)]
struct DownloaderState {
    killed: bool,
    cancel_current: bool,
    chunks: VecDeque<Arc<dyn BufferedChunkSource>>,
    current: Option<Arc<dyn BufferedChunkSource>>,
}

struct DownloaderInner {
    state: Mutex<DownloaderState>,
    wait_cond: Condvar,
    updated_cond: Condvar,
}

impl DownloaderInner {
    fn new() -> Self {
        Self {
            state: Mutex::new(DownloaderState::default()),
            wait_cond: Condvar::new(),
            updated_cond: Condvar::new(),
        }
    }

    fn run(&self) {
        loop {
            let current = {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());

                while state.chunks.is_empty() && !state.killed {
                    state = self
                        .wait_cond
                        .wait(state)
                        .unwrap_or_else(|e| e.into_inner());
                }

                if state.killed {
                    break;
                }

                let front = match state.chunks.front() {
                    Some(src) => Arc::clone(src),
                    None => continue,
                };
                state.current = Some(Arc::clone(&front));
                front
            };

            current.bufferize(HTTP_CHUNK_SIZE);

            {
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                if current.is_done() || state.cancel_current {
                    state.chunks.pop_front();
                    current.release();
                }
                state.cancel_current = false;
                state.current = None;
                self.updated_cond.notify_all();
            }
        }
    }
}

/// Asynchronous HTTP chunk downloader (`adaptive::http::Downloader`).
///
/// Schedules `BufferedChunkSource` items on a FIFO queue and drives them one at
/// a time on a dedicated `"vlc-adapt-dl"` background thread until done,
/// cancelled, or killed.
pub struct Downloader {
    inner: Arc<DownloaderInner>,
    thread_handle: Mutex<Option<JoinHandle<()>>>,
}

impl Downloader {
    /// Creates a new unstarted `Downloader` (`Downloader::Downloader()`).
    pub fn new() -> Self {
        Self {
            inner: Arc::new(DownloaderInner::new()),
            thread_handle: Mutex::new(None),
        }
    }

    /// Starts the background downloader thread (`Downloader::start()`).
    ///
    /// Returns `Ok(())` if the thread is already running or was spawned
    /// successfully, or `Err(VlcError::Generic(_))` if thread creation fails.
    pub fn try_start(&self) -> VlcResult<()> {
        let mut handle_guard = self.thread_handle.lock().unwrap_or_else(|e| e.into_inner());
        if handle_guard.is_some() {
            return Ok(());
        }

        let inner = Arc::clone(&self.inner);
        let handle = thread::Builder::new()
            .name(DOWNLOADER_THREAD_NAME.to_string())
            .spawn(move || {
                inner.run();
            })
            .map_err(|err| VlcError::Generic(format!("failed to spawn {DOWNLOADER_THREAD_NAME}: {err}")))?;

        *handle_guard = Some(handle);
        Ok(())
    }

    /// Starts the background downloader thread (`Downloader::start()`).
    ///
    /// Returns `true` if the thread is already running or was spawned
    /// successfully, and `false` on thread creation failure.
    pub fn start(&self) -> bool {
        self.try_start().is_ok()
    }

    /// Signals the worker loop to exit (`Downloader::kill()`).
    pub fn kill(&self) {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        state.killed = true;
        self.inner.wait_cond.notify_all();
    }

    /// Holds and enqueues `source` for background buffering
    /// (`Downloader::schedule(HTTPChunkBufferedSource *)`).
    pub fn schedule(&self, source: Arc<dyn BufferedChunkSource>) {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        source.hold();
        state.chunks.push_back(source);
        self.inner.wait_cond.notify_one();
    }

    /// Cancels `source`, waiting if it is currently being bufferized, and
    /// removes/releases it if not yet done
    /// (`Downloader::cancel(HTTPChunkBufferedSource *)`).
    pub fn cancel(&self, source: &Arc<dyn BufferedChunkSource>) {
        let mut state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        while state
            .current
            .as_ref()
            .is_some_and(|cur| Arc::ptr_eq(cur, source))
        {
            state.cancel_current = true;
            state = self
                .inner
                .updated_cond
                .wait(state)
                .unwrap_or_else(|e| e.into_inner());
        }

        if !source.is_done() {
            state.chunks.retain(|c| !Arc::ptr_eq(c, source));
            source.release();
        }
    }

    /// Returns `true` if the background downloader thread has been started.
    pub fn is_running(&self) -> bool {
        self.thread_handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    /// Returns `true` if `kill()` has been called.
    pub fn is_killed(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .killed
    }

    /// Returns the number of chunk sources currently queued.
    pub fn pending_count(&self) -> usize {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .chunks
            .len()
    }

    /// Returns `true` if a chunk source is currently executing `bufferize()`.
    pub fn has_current(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .current
            .is_some()
    }

    /// Returns `true` if cancellation of the active chunk source is pending.
    pub fn is_cancel_current(&self) -> bool {
        self.inner
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .cancel_current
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

        if let Some(handle) = self
            .thread_handle
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            let _ = handle.join();
        }
    }
}

impl fmt::Debug for Downloader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let running = self.is_running();
        let state = self.inner.state.lock().unwrap_or_else(|e| e.into_inner());
        f.debug_struct("Downloader")
            .field("running", &running)
            .field("killed", &state.killed)
            .field("pending_chunks", &state.chunks.len())
            .field("has_current", &state.current.is_some())
            .field("cancel_current", &state.cancel_current)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    struct MockSource {
        done_after: usize,
        bufferize_sizes: Mutex<Vec<usize>>,
        done: AtomicBool,
        held: AtomicBool,
        hold_calls: AtomicUsize,
        release_calls: AtomicUsize,
        released_cond: Condvar,
        released_lock: Mutex<()>,
    }

    impl MockSource {
        fn new(done_after: usize) -> Self {
            Self {
                done_after,
                bufferize_sizes: Mutex::new(Vec::new()),
                done: AtomicBool::new(false),
                held: AtomicBool::new(false),
                hold_calls: AtomicUsize::new(0),
                release_calls: AtomicUsize::new(0),
                released_cond: Condvar::new(),
                released_lock: Mutex::new(()),
            }
        }

        fn wait_released(&self, timeout: Duration) -> bool {
            let guard = self.released_lock.lock().unwrap_or_else(|e| e.into_inner());
            let ( _guard, res ) = self
                .released_cond
                .wait_timeout_while(guard, timeout, |_| {
                    self.release_calls.load(Ordering::Acquire) == 0
                })
                .unwrap_or_else(|e| e.into_inner());
            !res.timed_out()
        }
    }

    impl BufferedChunkSource for MockSource {
        fn bufferize(&self, read_size: usize) {
            let mut sizes = self.bufferize_sizes.lock().unwrap_or_else(|e| e.into_inner());
            sizes.push(read_size);
            if sizes.len() >= self.done_after {
                self.done.store(true, Ordering::Release);
            }
        }

        fn is_done(&self) -> bool {
            self.done.load(Ordering::Acquire)
        }

        fn hold(&self) {
            self.hold_calls.fetch_add(1, Ordering::AcqRel);
            self.held.store(true, Ordering::Release);
        }

        fn release(&self) {
            self.held.store(false, Ordering::Release);
            self.release_calls.fetch_add(1, Ordering::AcqRel);
            let _guard = self.released_lock.lock().unwrap_or_else(|e| e.into_inner());
            self.released_cond.notify_all();
        }
    }

    struct BlockingMockSource {
        in_bufferize: Mutex<bool>,
        in_bufferize_cond: Condvar,
        allow_finish: Mutex<bool>,
        allow_finish_cond: Condvar,
        held: AtomicBool,
        release_calls: AtomicUsize,
        bufferize_calls: AtomicUsize,
    }

    impl BlockingMockSource {
        fn new() -> Self {
            Self {
                in_bufferize: Mutex::new(false),
                in_bufferize_cond: Condvar::new(),
                allow_finish: Mutex::new(false),
                allow_finish_cond: Condvar::new(),
                held: AtomicBool::new(false),
                release_calls: AtomicUsize::new(0),
                bufferize_calls: AtomicUsize::new(0),
            }
        }

        fn wait_until_in_bufferize(&self, timeout: Duration) -> bool {
            let guard = self.in_bufferize.lock().unwrap_or_else(|e| e.into_inner());
            let (_guard, res) = self
                .in_bufferize_cond
                .wait_timeout_while(guard, timeout, |entered| !*entered)
                .unwrap_or_else(|e| e.into_inner());
            !res.timed_out()
        }

        fn unblock_bufferize(&self) {
            let mut allow = self.allow_finish.lock().unwrap_or_else(|e| e.into_inner());
            *allow = true;
            self.allow_finish_cond.notify_all();
        }
    }

    impl BufferedChunkSource for BlockingMockSource {
        fn bufferize(&self, _read_size: usize) {
            self.bufferize_calls.fetch_add(1, Ordering::AcqRel);
            {
                let mut entered = self.in_bufferize.lock().unwrap_or_else(|e| e.into_inner());
                *entered = true;
                self.in_bufferize_cond.notify_all();
            }
            let allow = self.allow_finish.lock().unwrap_or_else(|e| e.into_inner());
            let _ = self
                .allow_finish_cond
                .wait_timeout_while(allow, Duration::from_millis(500), |ok| !*ok);
        }

        fn is_done(&self) -> bool {
            false
        }

        fn hold(&self) {
            self.held.store(true, Ordering::Release);
        }

        fn release(&self) {
            self.held.store(false, Ordering::Release);
            self.release_calls.fetch_add(1, Ordering::AcqRel);
        }
    }

    #[test]
    fn test_constants_and_initial_state() {
        assert_eq!(HTTP_CHUNK_SIZE, 32_768);
        assert_eq!(DOWNLOADER_THREAD_NAME, "vlc-adapt-dl");

        let dl = Downloader::default();
        assert!(!dl.is_running());
        assert!(!dl.is_killed());
        assert_eq!(dl.pending_count(), 0);
        assert!(!dl.has_current());
        assert!(!dl.is_cancel_current());
    }

    #[test]
    fn test_start_idempotent_and_kill() {
        let dl = Downloader::new();
        assert!(dl.start());
        assert!(dl.is_running());
        // Calling start() a second time returns true without error.
        assert!(dl.start());
        assert!(dl.try_start().is_ok());

        dl.kill();
        assert!(dl.is_killed());
    }

    #[test]
    fn test_schedule_bufferizes_until_done_and_releases() {
        let dl = Downloader::new();
        assert!(dl.start());

        let src = Arc::new(MockSource::new(2));
        let src_trait: Arc<dyn BufferedChunkSource> = src.clone();
        dl.schedule(src_trait);

        assert!(src.wait_released(Duration::from_millis(500)));
        assert!(src.is_done());
        assert!(!src.held.load(Ordering::Acquire));
        assert_eq!(src.hold_calls.load(Ordering::Acquire), 1);
        assert_eq!(src.release_calls.load(Ordering::Acquire), 1);
        assert_eq!(dl.pending_count(), 0);

        let sizes = src.bufferize_sizes.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(*sizes, vec![HTTP_CHUNK_SIZE, HTTP_CHUNK_SIZE]);
    }

    #[test]
    fn test_cancel_queued_and_already_done_sources() {
        let dl = Downloader::new();

        let src1 = Arc::new(MockSource::new(1));
        let src2 = Arc::new(MockSource::new(1));
        let src1_trait: Arc<dyn BufferedChunkSource> = src1.clone();
        let src2_trait: Arc<dyn BufferedChunkSource> = src2.clone();

        dl.schedule(Arc::clone(&src1_trait));
        dl.schedule(Arc::clone(&src2_trait));
        assert_eq!(dl.pending_count(), 2);
        assert!(src1.held.load(Ordering::Acquire));
        assert!(src2.held.load(Ordering::Acquire));

        // Cancelling a pending (not done) source removes it and releases it.
        dl.cancel(&src1_trait);
        assert_eq!(dl.pending_count(), 1);
        assert!(!src1.held.load(Ordering::Acquire));
        assert_eq!(src1.release_calls.load(Ordering::Acquire), 1);

        // If a source is already marked done, cancel() does not remove/release it again.
        src2.done.store(true, Ordering::Release);
        dl.cancel(&src2_trait);
        assert_eq!(dl.pending_count(), 1);
        assert!(src2.held.load(Ordering::Acquire));
        assert_eq!(src2.release_calls.load(Ordering::Acquire), 0);
    }

    #[test]
    fn test_cancel_in_flight_source_waits_for_current_bufferize() {
        let dl = Arc::new(Downloader::new());
        assert!(dl.start());

        let src = Arc::new(BlockingMockSource::new());
        let src_trait: Arc<dyn BufferedChunkSource> = src.clone();
        dl.schedule(Arc::clone(&src_trait));

        assert!(src.wait_until_in_bufferize(Duration::from_millis(500)));

        let dl_cancel = Arc::clone(&dl);
        let src_cancel = Arc::clone(&src_trait);
        let cancel_thread = thread::spawn(move || {
            dl_cancel.cancel(&src_cancel);
        });

        let deadline = Instant::now() + Duration::from_millis(500);
        while !dl.is_cancel_current() && Instant::now() < deadline {
            thread::yield_now();
        }
        assert!(dl.is_cancel_current());

        src.unblock_bufferize();
        assert!(cancel_thread.join().is_ok());

        assert_eq!(dl.pending_count(), 0);
        assert!(!dl.has_current());
        assert!(!dl.is_cancel_current());
        assert!(!src.held.load(Ordering::Acquire));
        assert_eq!(src.bufferize_calls.load(Ordering::Acquire), 1);
        assert!(src.release_calls.load(Ordering::Acquire) >= 1);
    }
}
