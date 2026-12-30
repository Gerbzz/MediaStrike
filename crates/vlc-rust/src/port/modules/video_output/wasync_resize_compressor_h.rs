//! Pure-Rust port of `videolan/vlc` `modules/video_output/wasync_resize_compressor.h`.
//!
//! Windows asynchronous resize compressor helper (`vlc_wasync_resize_compressor_t`).
//! Coalesces rapid bursts of window resize requests on a background timer worker
//! while ensuring `report_size` callbacks execute outside the compressor mutex.
//!
//! Upstream provenance:
//! - File: `modules/video_output/wasync_resize_compressor.h`
//! - Copyright (C) 2022 VideoLAN and VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Target window sink notified when compressed resize dimensions are committed.
///
/// Mirrors `vlc_window_ReportSize(vlc_window_t *, unsigned width, unsigned height)`.
pub trait VlcWindowSizeReporter: Send + Sync {
    /// Reports the latest target `width` and `height` to the underlying window.
    fn report_size(&self, width: u32, height: u32);
}

impl<F> VlcWindowSizeReporter for F
where
    F: Fn(u32, u32) + Send + Sync,
{
    fn report_size(&self, width: u32, height: u32) {
        self(width, height);
    }
}

/// Snapshot of the resize compressor's internal tracking state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WasyncResizeCompressorSnapshot {
    pub requested_width: u32,
    pub requested_height: u32,
    pub current_width: u32,
    pub current_height: u32,
    pub resizing: bool,
}

#[derive(Debug, Default)]
struct CompressorInner {
    requested_width: u32,
    requested_height: u32,
    current_width: u32,
    current_height: u32,
    resizing: bool,
    scheduled: bool,
    callback_running: bool,
    shutdown: bool,
}

struct Shared {
    inner: Mutex<CompressorInner>,
    cond: Condvar,
    window: Arc<dyn VlcWindowSizeReporter>,
}

/// Asynchronous resize compressor (`vlc_wasync_resize_compressor_t`).
///
/// Coalesces intermediate resize events that arrive while a `report_size`
/// callback is already in flight, delivering only the latest requested size
/// once the previous report finishes.
pub struct VlcWasyncResizeCompressor {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for VlcWasyncResizeCompressor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let snap = self.snapshot();
        f.debug_struct("VlcWasyncResizeCompressor")
            .field("requested_width", &snap.requested_width)
            .field("requested_height", &snap.requested_height)
            .field("current_width", &snap.current_width)
            .field("current_height", &snap.current_height)
            .field("resizing", &snap.resizing)
            .finish()
    }
}

fn wasync_resize_compressor_callback(shared: Arc<Shared>) {
    loop {
        let mut guard = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        while !guard.scheduled && !guard.shutdown {
            guard = shared.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        if guard.shutdown {
            guard.callback_running = false;
            guard.resizing = false;
            shared.cond.notify_all();
            break;
        }

        guard.scheduled = false;
        guard.callback_running = true;

        while !guard.shutdown
            && (guard.requested_width != guard.current_width
                || guard.requested_height != guard.current_height)
        {
            let w = guard.requested_width;
            let h = guard.requested_height;
            drop(guard);

            shared.window.report_size(w, h);

            guard = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.current_width = w;
            guard.current_height = h;
        }

        guard.resizing = false;
        guard.callback_running = false;
        shared.cond.notify_all();
    }
}

impl VlcWasyncResizeCompressor {
    /// Initializes a new resize compressor for `window`.
    ///
    /// Mirrors `vlc_wasync_resize_compressor_init`.
    pub fn new<W: VlcWindowSizeReporter + 'static>(window: Arc<W>) -> VlcResult<Self> {
        let dyn_window: Arc<dyn VlcWindowSizeReporter> = window;
        Self::from_reporter(dyn_window)
    }

    /// Initializes a new resize compressor from a type-erased reporter.
    pub fn from_reporter(window: Arc<dyn VlcWindowSizeReporter>) -> VlcResult<Self> {
        let shared = Arc::new(Shared {
            inner: Mutex::new(CompressorInner::default()),
            cond: Condvar::new(),
            window,
        });

        let thread_shared = Arc::clone(&shared);
        let worker = thread::Builder::new()
            .name("vlc-wasync-resize".to_string())
            .spawn(move || wasync_resize_compressor_callback(thread_shared))
            .map_err(|e| {
                VlcError::Generic(format!(
                    "vlc_wasync_resize_compressor_init: failed to create timer thread: {e}"
                ))
            })?;

        Ok(Self {
            shared,
            worker: Some(worker),
        })
    }

    /// Queues a window resize request to `(width, height)`.
    ///
    /// If a resize dispatch is not currently active, schedules the timer worker
    /// to run immediately; otherwise updates the target dimensions in place so
    /// intermediate requests are compressed.
    ///
    /// Mirrors `vlc_wasync_resize_compressor_reportSize`.
    pub fn report_size(&self, width: u32, height: u32) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.requested_width = width;
        guard.requested_height = height;
        if !guard.resizing {
            guard.scheduled = true;
            guard.resizing = true;
            self.shared.cond.notify_all();
        }
    }

    /// Disarms any pending resize notification and waits for any active
    /// `report_size` callback to finish.
    ///
    /// Mirrors `vlc_wasync_resize_compressor_dropOrWait`.
    pub fn drop_or_wait(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        if guard.scheduled && !guard.callback_running {
            guard.scheduled = false;
            guard.resizing = false;
        }
        while guard.callback_running {
            guard = self.shared.cond.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// Stops and destroys the resize compressor, joining its background thread.
    ///
    /// Mirrors `vlc_wasync_resize_compressor_destroy`.
    pub fn destroy(mut self) {
        self.shutdown_worker();
    }

    /// Returns a consistent snapshot of the compressor state.
    pub fn snapshot(&self) -> WasyncResizeCompressorSnapshot {
        let guard = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        WasyncResizeCompressorSnapshot {
            requested_width: guard.requested_width,
            requested_height: guard.requested_height,
            current_width: guard.current_width,
            current_height: guard.current_height,
            resizing: guard.resizing,
        }
    }

    fn shutdown_worker(&mut self) {
        {
            let mut guard = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            guard.shutdown = true;
            guard.scheduled = false;
            self.shared.cond.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for VlcWasyncResizeCompressor {
    fn drop(&mut self) {
        self.shutdown_worker();
    }
}

/// C-API-aligned helper for `vlc_wasync_resize_compressor_init`.
pub fn vlc_wasync_resize_compressor_init<W: VlcWindowSizeReporter + 'static>(
    window: Arc<W>,
) -> VlcResult<VlcWasyncResizeCompressor> {
    VlcWasyncResizeCompressor::new(window)
}

/// C-API-aligned helper for `vlc_wasync_resize_compressor_destroy`.
pub fn vlc_wasync_resize_compressor_destroy(compressor: VlcWasyncResizeCompressor) {
    compressor.destroy();
}

/// C-API-aligned helper for `vlc_wasync_resize_compressor_dropOrWait`.
pub fn vlc_wasync_resize_compressor_drop_or_wait(compressor: &VlcWasyncResizeCompressor) {
    compressor.drop_or_wait();
}

/// C-API-aligned helper for `vlc_wasync_resize_compressor_reportSize`.
pub fn vlc_wasync_resize_compressor_report_size(
    compressor: &VlcWasyncResizeCompressor,
    width: u32,
    height: u32,
) {
    compressor.report_size(width, height);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct RecordingWindow {
        state: Mutex<RecordingState>,
        cond: Condvar,
    }

    struct RecordingState {
        calls: Vec<(u32, u32)>,
        block_first: bool,
        first_entered: bool,
    }

    impl RecordingWindow {
        fn new(block_first: bool) -> Self {
            Self {
                state: Mutex::new(RecordingState {
                    calls: Vec::new(),
                    block_first,
                    first_entered: false,
                }),
                cond: Condvar::new(),
            }
        }

        fn wait_for_calls(&self, count: usize) -> Vec<(u32, u32)> {
            let mut guard = self.state.lock().unwrap();
            let timeout = Duration::from_millis(500);
            while guard.calls.len() < count {
                let (next, res) = self.cond.wait_timeout(guard, timeout).unwrap();
                guard = next;
                assert!(!res.timed_out(), "timed out waiting for resize reports");
            }
            guard.calls.clone()
        }

        fn wait_first_entered(&self) {
            let mut guard = self.state.lock().unwrap();
            let timeout = Duration::from_millis(500);
            while !guard.first_entered {
                let (next, res) = self.cond.wait_timeout(guard, timeout).unwrap();
                guard = next;
                assert!(!res.timed_out(), "timed out waiting for first callback");
            }
        }

        fn unblock_first(&self) {
            let mut guard = self.state.lock().unwrap();
            guard.block_first = false;
            self.cond.notify_all();
        }
    }

    impl VlcWindowSizeReporter for RecordingWindow {
        fn report_size(&self, width: u32, height: u32) {
            let mut guard = self.state.lock().unwrap();
            guard.calls.push((width, height));
            if guard.calls.len() == 1 {
                guard.first_entered = true;
                self.cond.notify_all();
                let timeout = Duration::from_millis(500);
                while guard.block_first {
                    let (next, res) = self.cond.wait_timeout(guard, timeout).unwrap();
                    guard = next;
                    assert!(!res.timed_out(), "timed out waiting to unblock first callback");
                }
            } else {
                self.cond.notify_all();
            }
        }
    }

    #[test]
    fn init_and_initial_state() {
        let win = Arc::new(RecordingWindow::new(false));
        let compressor = vlc_wasync_resize_compressor_init(Arc::clone(&win)).unwrap();
        let snap = compressor.snapshot();
        assert_eq!(snap, WasyncResizeCompressorSnapshot::default());
        vlc_wasync_resize_compressor_destroy(compressor);
    }

    #[test]
    fn single_resize_reports_dimensions_and_updates_state() {
        let win = Arc::new(RecordingWindow::new(false));
        let compressor = VlcWasyncResizeCompressor::new(Arc::clone(&win)).unwrap();

        vlc_wasync_resize_compressor_report_size(&compressor, 1280, 720);
        let calls = win.wait_for_calls(1);
        assert_eq!(calls, vec![(1280, 720)]);

        vlc_wasync_resize_compressor_drop_or_wait(&compressor);
        let snap = compressor.snapshot();
        assert_eq!(snap.requested_width, 1280);
        assert_eq!(snap.requested_height, 720);
        assert_eq!(snap.current_width, 1280);
        assert_eq!(snap.current_height, 720);
        assert!(!snap.resizing);
    }

    #[test]
    fn rapid_resizes_compress_intermediate_sizes() {
        let win = Arc::new(RecordingWindow::new(true));
        let compressor = VlcWasyncResizeCompressor::new(Arc::clone(&win)).unwrap();

        compressor.report_size(640, 480);
        win.wait_first_entered();

        // These intermediate sizes arrive while the first report is blocked.
        compressor.report_size(800, 600);
        compressor.report_size(1024, 768);
        compressor.report_size(1920, 1080);

        win.unblock_first();
        let calls = win.wait_for_calls(2);
        assert_eq!(calls, vec![(640, 480), (1920, 1080)]);

        compressor.drop_or_wait();
        let snap = compressor.snapshot();
        assert_eq!(snap.current_width, 1920);
        assert_eq!(snap.current_height, 1080);
        assert!(!snap.resizing);
    }

    #[test]
    fn zero_noop_and_sequential_resizes() {
        let win = Arc::new(RecordingWindow::new(false));
        let compressor = VlcWasyncResizeCompressor::new(Arc::clone(&win)).unwrap();

        // Requesting the initial (0, 0) size does not invoke report_size.
        compressor.report_size(0, 0);
        compressor.drop_or_wait();
        assert!(win.state.lock().unwrap().calls.is_empty());

        compressor.report_size(320, 240);
        assert_eq!(win.wait_for_calls(1), vec![(320, 240)]);

        compressor.drop_or_wait();
        let snap = compressor.snapshot();
        assert_eq!(snap.current_width, 320);
        assert_eq!(snap.current_height, 240);
        assert!(!snap.resizing);
    }
}
