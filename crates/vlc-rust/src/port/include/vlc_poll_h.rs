//! Pure-Rust port of `videolan/vlc` `include/vlc_poll.h`.
//!
//! Upstream source: `include/vlc_poll.h` ("poll implementation for the VideoLAN client").
//! Upstream license: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).
//! Copyright (C) 1999, 2002 VLC authors and VideoLAN
//! Copyright © 2007-2016 Rémi Denis-Courmont

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::prelude::*;

/// Maximum timeout slice (in milliseconds) per iteration on platforms without
/// native thread cancellation in `poll()` (Android `__ANDROID__` path).
pub const VLC_POLL_CANCEL_SLICE_MS: i32 = 50;

/// Standard POSIX `pollfd` event/revent bitflags.
pub const POLLIN: u16 = 0x0001;
pub const POLLPRI: u16 = 0x0002;
pub const POLLOUT: u16 = 0x0004;
pub const POLLERR: u16 = 0x0008;
pub const POLLHUP: u16 = 0x0010;
pub const POLLNVAL: u16 = 0x0020;
pub const POLLRDNORM: u16 = 0x0040;
pub const POLLRDBAND: u16 = 0x0080;
pub const POLLWRNORM: u16 = 0x0100;
pub const POLLWRBAND: u16 = 0x0200;

/// Safe Rust equivalent of C `struct pollfd`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PollFd {
    /// File descriptor or socket handle.
    pub fd: i32,
    /// Requested event mask (`POLLIN`, `POLLOUT`, etc.).
    pub events: u16,
    /// Returned event mask populated by `poll`.
    pub revents: u16,
}

impl PollFd {
    /// Creates a new `PollFd` with `revents` cleared.
    pub const fn new(fd: i32, events: u16) -> Self {
        Self {
            fd,
            events,
            revents: 0,
        }
    }

    /// Returns `true` if all bits in `mask` are set in `revents`.
    pub const fn has_revent(&self, mask: u16) -> bool {
        (self.revents & mask) == mask
    }

    /// Returns `true` if any bit in `mask` is set in `revents`.
    pub const fn any_revent(&self, mask: u16) -> bool {
        (self.revents & mask) != 0
    }

    /// Clears `revents` prior to a `poll` call.
    pub fn clear_revents(&mut self) {
        self.revents = 0;
    }
}

/// Platform branch selector matching the `#if / #elif / #else` dispatch in `include/vlc_poll.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PollPlatform {
    /// `_WIN32`: checks `vlc_testcancel()` before and on error after `poll()`.
    Win32,
    /// `__OS2__`: resolves `_vlc_poll_os2` dynamically from `vlccore`.
    Os2,
    /// `__ANDROID__`: slices timeouts to 50 ms intervals with `vlc_testcancel()`.
    Android,
    /// POSIX threads: `poll()` is directly a cancellation point.
    Posix,
}

impl PollPlatform {
    /// Detects the compile-time target platform branch matching `vlc_poll.h`.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Win32
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Posix
        }
    }
}

/// Semantic wrapper around C `int timeout` passed to `vlc_poll`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PollTimeout {
    /// Negative timeout (`< 0`): block indefinitely until an event or cancellation.
    Infinite,
    /// Zero timeout (`0`): non-blocking immediate poll.
    Immediate,
    /// Positive timeout in milliseconds (`> 0`).
    Millis(i32),
}

impl PollTimeout {
    /// Converts a raw C `int timeout` (in milliseconds) into `PollTimeout`.
    pub const fn from_raw_ms(timeout: i32) -> Self {
        if timeout < 0 {
            Self::Infinite
        } else if timeout == 0 {
            Self::Immediate
        } else {
            Self::Millis(timeout)
        }
    }

    /// Converts back to a raw C `int timeout` (milliseconds, or `-1` for infinite).
    pub const fn to_raw_ms(self) -> i32 {
        match self {
            Self::Infinite => -1,
            Self::Immediate => 0,
            Self::Millis(ms) => ms,
        }
    }

    /// Converts a `VlcTick` relative duration into a `PollTimeout`.
    /// `VLC_TICK_INVALID` or negative durations map to `Immediate`, or `Infinite` if desired.
    pub fn from_vlc_tick(tick: VlcTick) -> Self {
        if tick <= 0 {
            Self::Immediate
        } else {
            let ms = ms_from_vlc_tick(tick);
            if ms <= 0 {
                Self::Millis(1)
            } else if ms > i32::MAX as i64 {
                Self::Millis(i32::MAX)
            } else {
                Self::Millis(ms as i32)
            }
        }
    }

    /// Converts to `Option<Duration>` (`None` represents `Infinite`).
    pub fn to_duration(self) -> Option<Duration> {
        match self {
            Self::Infinite => None,
            Self::Immediate => Some(Duration::ZERO),
            Self::Millis(ms) => Some(Duration::from_millis(ms.max(0) as u64)),
        }
    }
}

/// Cooperative thread cancellation token mirroring `vlc_testcancel()` from `vlc_threads.h`.
#[derive(Debug, Clone, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
}

impl CancelToken {
    /// Creates an active, uncancelled token.
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Signals cancellation, analogous to `vlc_cancel()`.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// Returns `true` if cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Cancellation check analogous to `vlc_testcancel()`.
    pub fn test_cancel(&self) -> VlcResult<()> {
        if self.is_cancelled() {
            Err(VlcError::Generic("thread cancelled".to_owned()))
        } else {
            Ok(())
        }
    }
}

/// Underlying synchronous poll provider called by `vlc_poll` wrappers.
pub trait PollBackend {
    /// Polls `fds` for up to `timeout_ms` milliseconds (`< 0` means infinite).
    /// Returns the number of descriptors with non-zero `revents`.
    fn poll(&mut self, fds: &mut [PollFd], timeout_ms: i32) -> VlcResult<usize>;
}

/// Pure-Rust timer-only `PollBackend` supporting empty descriptor sets via `std::thread::sleep`.
/// Returns `VlcError::Unsupported` if non-empty raw FDs are passed without an OS/custom backend.
#[derive(Debug, Default, Copy, Clone)]
pub struct TimerOnlyPollBackend;

impl PollBackend for TimerOnlyPollBackend {
    fn poll(&mut self, fds: &mut [PollFd], timeout_ms: i32) -> VlcResult<usize> {
        if !fds.is_empty() {
            return Err(VlcError::Unsupported(
                "TimerOnlyPollBackend requires a native or custom PollBackend for non-empty fds"
                    .to_owned(),
            ));
        }
        if timeout_ms > 0 {
            thread::sleep(Duration::from_millis(timeout_ms as u64));
        } else if timeout_ms < 0 {
            return Err(VlcError::InvalidArg(
                "infinite timeout with empty pollfd slice would deadlock".to_owned(),
            ));
        }
        Ok(0)
    }
}

/// Abstraction for OS/2 dynamic resolution of `_vlc_poll_os2` from `vlccore`
/// (`DosLoadModule` + `DosQueryProcAddr` in `include/vlc_poll.h`).
pub trait Os2PollModule {
    /// Loads and caches the `_vlc_poll_os2` entry point, then executes the poll.
    fn call_vlc_poll_os2(&mut self, fds: &mut [PollFd], timeout_ms: i32) -> VlcResult<usize>;
}

/// Lazy-cached OS/2 poll dispatcher mirroring the static function pointer cache in `vlc_poll.h`.
#[derive(Debug)]
pub struct Os2LazyPoll<B: PollBackend> {
    module_name: &'static str,
    symbol_name: &'static str,
    resolved: bool,
    available: bool,
    backend: B,
}

impl<B: PollBackend> Os2LazyPoll<B> {
    /// Creates a new lazy OS/2 poll resolver for `"vlccore"` / `"_vlc_poll_os2"`.
    pub fn new(backend: B, available: bool) -> Self {
        Self {
            module_name: "vlccore",
            symbol_name: "_vlc_poll_os2",
            resolved: false,
            available,
            backend,
        }
    }

    /// Returns whether the `_vlc_poll_os2` symbol has been resolved and cached.
    pub fn is_resolved(&self) -> bool {
        self.resolved
    }
}

impl<B: PollBackend> Os2PollModule for Os2LazyPoll<B> {
    fn call_vlc_poll_os2(&mut self, fds: &mut [PollFd], timeout_ms: i32) -> VlcResult<usize> {
        if !self.resolved {
            if !self.available {
                return Err(VlcError::NotFound(format!(
                    "failed to resolve {} in module {}",
                    self.symbol_name, self.module_name
                )));
            }
            self.resolved = true;
        }
        self.backend.poll(fds, timeout_ms)
    }
}

/// Computes `(ugly_timeout, remaining_timeout)` for one iteration of the Android
/// cancellation-polling loop in `include/vlc_poll.h`:
///
/// ```c
/// int ugly_timeout = ((unsigned)timeout >= 50) ? 50 : timeout;
/// if (timeout >= 0)
///     timeout -= ugly_timeout;
/// ```
///
/// Note that negative `timeout` values (infinite wait) wrap as `u32` so
/// `(timeout as u32) >= 50` evaluates to `true`, yielding a 50 ms slice while
/// keeping `remaining_timeout` unchanged (`< 0`).
pub const fn compute_android_slice(timeout_ms: i32) -> (i32, i32) {
    let ugly_timeout = if (timeout_ms as u32) >= (VLC_POLL_CANCEL_SLICE_MS as u32) {
        VLC_POLL_CANCEL_SLICE_MS
    } else {
        timeout_ms
    };
    let remaining = if timeout_ms >= 0 {
        timeout_ms - ugly_timeout
    } else {
        timeout_ms
    };
    (ugly_timeout, remaining)
}

/// `_WIN32` `vlc_poll` implementation:
/// calls `vlc_testcancel()`, invokes `poll`, and re-checks `vlc_testcancel()` on error.
pub fn vlc_poll_win32(
    fds: &mut [PollFd],
    timeout_ms: i32,
    cancel: &CancelToken,
    backend: &mut impl PollBackend,
) -> VlcResult<usize> {
    cancel.test_cancel()?;
    match backend.poll(fds, timeout_ms) {
        Ok(ready) => Ok(ready),
        Err(err) => {
            cancel.test_cancel()?;
            Err(err)
        }
    }
}

/// `__ANDROID__` `vlc_poll` implementation:
/// splits waits into `<= 50 ms` slices, running `vlc_testcancel()` before each slice
/// until descriptors become ready or the timeout expires.
pub fn vlc_poll_android(
    fds: &mut [PollFd],
    mut timeout_ms: i32,
    cancel: &CancelToken,
    backend: &mut impl PollBackend,
) -> VlcResult<usize> {
    loop {
        let (ugly_timeout, next_timeout) = compute_android_slice(timeout_ms);
        timeout_ms = next_timeout;

        cancel.test_cancel()?;
        let ready = backend.poll(fds, ugly_timeout)?;
        if ready != 0 || timeout_ms == 0 {
            return Ok(ready);
        }
    }
}

/// `__OS2__` `vlc_poll` implementation:
/// resolves and invokes `_vlc_poll_os2` from the `vlccore` module.
pub fn vlc_poll_os2(
    fds: &mut [PollFd],
    timeout_ms: i32,
    os2_module: &mut impl Os2PollModule,
) -> VlcResult<usize> {
    os2_module.call_vlc_poll_os2(fds, timeout_ms)
}

/// POSIX `poll()` path: checks cancellation and delegates to the backend.
pub fn vlc_poll_posix(
    fds: &mut [PollFd],
    timeout_ms: i32,
    cancel: &CancelToken,
    backend: &mut impl PollBackend,
) -> VlcResult<usize> {
    cancel.test_cancel()?;
    backend.poll(fds, timeout_ms)
}

/// Dispatches `vlc_poll` for an explicit `PollPlatform`.
pub fn vlc_poll_for_platform(
    platform: PollPlatform,
    fds: &mut [PollFd],
    timeout_ms: i32,
    cancel: &CancelToken,
    backend: &mut impl PollBackend,
) -> VlcResult<usize> {
    match platform {
        PollPlatform::Win32 => vlc_poll_win32(fds, timeout_ms, cancel, backend),
        PollPlatform::Android => vlc_poll_android(fds, timeout_ms, cancel, backend),
        PollPlatform::Posix => vlc_poll_posix(fds, timeout_ms, cancel, backend),
        PollPlatform::Os2 => {
            cancel.test_cancel()?;
            backend.poll(fds, timeout_ms)
        }
    }
}

/// Portable `vlc_poll` entry point targeting the current platform (`PollPlatform::current()`).
pub fn vlc_poll(
    fds: &mut [PollFd],
    timeout_ms: i32,
    cancel: &CancelToken,
    backend: &mut impl PollBackend,
) -> VlcResult<usize> {
    vlc_poll_for_platform(PollPlatform::current(), fds, timeout_ms, cancel, backend)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ScriptedPollBackend {
        slices_seen: Vec<i32>,
        responses: Vec<VlcResult<usize>>,
        cancel_after_call: Option<(usize, CancelToken)>,
    }

    impl ScriptedPollBackend {
        fn new(responses: Vec<VlcResult<usize>>) -> Self {
            Self {
                slices_seen: Vec::new(),
                responses,
                cancel_after_call: None,
            }
        }
    }

    impl PollBackend for ScriptedPollBackend {
        fn poll(&mut self, fds: &mut [PollFd], timeout_ms: i32) -> VlcResult<usize> {
            self.slices_seen.push(timeout_ms);
            let idx = self.slices_seen.len() - 1;
            if let Some((target_idx, ref token)) = self.cancel_after_call {
                if idx == target_idx {
                    token.cancel();
                }
            }
            let res = if idx < self.responses.len() {
                self.responses[idx].clone()
            } else {
                Ok(0)
            };
            if let Ok(n) = res {
                for (i, fd) in fds.iter_mut().enumerate() {
                    fd.revents = if i < n { fd.events } else { 0 };
                }
            }
            res
        }
    }

    #[test]
    fn android_slice_math_handles_positive_zero_and_infinite() {
        assert_eq!(compute_android_slice(120), (50, 70));
        assert_eq!(compute_android_slice(70), (50, 20));
        assert_eq!(compute_android_slice(20), (20, 0));
        assert_eq!(compute_android_slice(0), (0, 0));
        assert_eq!(compute_android_slice(-1), (50, -1));
    }

    #[test]
    fn android_loop_slices_timeout_and_stops_on_ready_or_cancel() {
        let cancel = CancelToken::new();
        let mut fds = [PollFd::new(3, POLLIN)];
        let mut backend = ScriptedPollBackend::new(vec![Ok(0), Ok(0), Ok(1)]);

        let ready = vlc_poll_android(&mut fds, 120, &cancel, &mut backend).unwrap();
        assert_eq!(ready, 1);
        assert_eq!(backend.slices_seen, vec![50, 50, 20]);
        assert!(fds[0].has_revent(POLLIN));

        // Infinite wait cancels cleanly between 50ms slices.
        let cancel_inf = CancelToken::new();
        let mut backend_inf = ScriptedPollBackend::new(vec![Ok(0), Ok(0), Ok(0)]);
        backend_inf.cancel_after_call = Some((1, cancel_inf.clone()));
        let err = vlc_poll_android(&mut fds, -1, &cancel_inf, &mut backend_inf).unwrap_err();
        assert_eq!(err, VlcError::Generic("thread cancelled".to_owned()));
        assert_eq!(backend_inf.slices_seen, vec![50, 50]);
    }

    #[test]
    fn win32_checks_cancellation_before_and_after_error() {
        let cancel = CancelToken::new();
        let mut fds = [PollFd::new(4, POLLOUT)];
        let mut backend = ScriptedPollBackend::new(vec![Err(VlcError::Io("EINTR".to_owned()))]);
        backend.cancel_after_call = Some((0, cancel.clone()));

        let err = vlc_poll_win32(&mut fds, 100, &cancel, &mut backend).unwrap_err();
        assert_eq!(err, VlcError::Generic("thread cancelled".to_owned()));

        // Pre-cancelled token never invokes backend.
        let mut untouched = ScriptedPollBackend::new(vec![Ok(1)]);
        let err2 = vlc_poll_win32(&mut fds, 100, &cancel, &mut untouched).unwrap_err();
        assert_eq!(err2, VlcError::Generic("thread cancelled".to_owned()));
        assert!(untouched.slices_seen.is_empty());
    }

    #[test]
    fn os2_lazy_module_resolution_and_timeout_conversions() {
        let mut fds = [PollFd::new(7, POLLIN | POLLERR)];
        let mut missing = Os2LazyPoll::new(ScriptedPollBackend::new(vec![Ok(1)]), false);
        assert!(!missing.is_resolved());
        assert!(matches!(
            vlc_poll_os2(&mut fds, 10, &mut missing),
            Err(VlcError::NotFound(_))
        ));
        assert!(!missing.is_resolved());

        let mut ok_mod = Os2LazyPoll::new(ScriptedPollBackend::new(vec![Ok(1)]), true);
        assert_eq!(vlc_poll_os2(&mut fds, 10, &mut ok_mod).unwrap(), 1);
        assert!(ok_mod.is_resolved());

        assert_eq!(PollTimeout::from_raw_ms(-5), PollTimeout::Infinite);
        assert_eq!(PollTimeout::Infinite.to_raw_ms(), -1);
        assert_eq!(
            PollTimeout::from_vlc_tick(vlc_tick_from_ms(250)),
            PollTimeout::Millis(250)
        );
    }
}
