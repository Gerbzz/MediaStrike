//! Pure-Rust port of `videolan/vlc` `modules/audio_output/mmdevice.h`.
//!
//! Upstream provenance:
//! - File: `modules/audio_output/mmdevice.h` (Windows Multimedia Device API audio output plugin)
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as distributed in VLC.
//!
//! This module provides the safe, pure-Rust representation of the simplified Windows
//! `aout_stream` / `aout_stream_owner` interface, passthrough mode constants, block-queue
//! flushing/draining (`AppendBlock`, `PlayAll`, `Flush`), auto-reset buffer-ready event,
//! timing reporting, COM-style activation abstraction, and deadline timer state machine.

use std::any::Any;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Passthrough disabled (`MM_PASSTHROUGH_DISABLED`).
pub const MM_PASSTHROUGH_DISABLED: i32 = 0;
/// Standard compressed passthrough enabled (`MM_PASSTHROUGH_ENABLED`).
pub const MM_PASSTHROUGH_ENABLED: i32 = 1;
/// High-definition compressed passthrough enabled (`MM_PASSTHROUGH_ENABLED_HD`).
pub const MM_PASSTHROUGH_ENABLED_HD: i32 = 2;
/// Default passthrough mode (`MM_PASSTHROUGH_DEFAULT`).
pub const MM_PASSTHROUGH_DEFAULT: i32 = MM_PASSTHROUGH_DISABLED;

/// Sentinel timeout returned by [`AoutStreamOwner::process_timer`] when no timer is armed
/// (mirrors Win32 `INFINITE`).
pub const WAIT_INFINITE: u32 = u32::MAX;

/// Typed representation of the `MM_PASSTHROUGH_*` configuration values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MmPassthroughMode {
    #[default]
    Disabled = MM_PASSTHROUGH_DISABLED,
    Enabled = MM_PASSTHROUGH_ENABLED,
    EnabledHd = MM_PASSTHROUGH_ENABLED_HD,
}

impl MmPassthroughMode {
    /// Returns the raw integer value matching the upstream `MM_PASSTHROUGH_*` macro.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl TryFrom<i32> for MmPassthroughMode {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            MM_PASSTHROUGH_DISABLED => Ok(Self::Disabled),
            MM_PASSTHROUGH_ENABLED => Ok(Self::Enabled),
            MM_PASSTHROUGH_ENABLED_HD => Ok(Self::EnabledHd),
            other => Err(VlcError::InvalidArg(format!(
                "invalid MM_PASSTHROUGH mode: {other}"
            ))),
        }
    }
}

/// Safe pure-Rust representation of Windows `HRESULT` status codes used by `aout_stream`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct HResult(pub i32);

impl HResult {
    /// Operation completed successfully (`S_OK`).
    pub const S_OK: Self = Self(0);
    /// Operation completed with non-fatal false / backpressure status (`S_FALSE`).
    pub const S_FALSE: Self = Self(1);
    /// Unspecified failure (`E_FAIL`).
    pub const E_FAIL: Self = Self(0x8000_4005_u32 as i32);
    /// Invalid argument (`E_INVALIDARG`).
    pub const E_INVALIDARG: Self = Self(0x8007_0057_u32 as i32);
    /// Not implemented (`E_NOTIMPL`).
    pub const E_NOTIMPL: Self = Self(0x8000_4001_u32 as i32);
    /// Null/invalid pointer equivalent (`E_POINTER`).
    pub const E_POINTER: Self = Self(0x8000_4003_u32 as i32);

    /// Returns `true` when `self.0 >= 0` (mirrors Win32 `SUCCEEDED(hr)`).
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Returns `true` when `self.0 < 0` (mirrors Win32 `FAILED(hr)`).
    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    /// Alias for [`Self::succeeded`].
    pub const fn is_ok(self) -> bool {
        self.succeeded()
    }

    /// Alias for [`Self::failed`].
    pub const fn is_err(self) -> bool {
        self.failed()
    }

    /// Returns `true` if the status is specifically `S_FALSE`.
    pub const fn is_false(self) -> bool {
        self.0 == Self::S_FALSE.0
    }

    /// Returns the raw signed 32-bit `HRESULT` code.
    pub const fn code(self) -> i32 {
        self.0
    }

    /// Converts this `HRESULT` into a [`VlcResult`].
    pub fn to_vlc_result(self) -> VlcResult<()> {
        if self.succeeded() {
            Ok(())
        } else if self == Self::E_INVALIDARG {
            Err(VlcError::InvalidArg(format!("HRESULT 0x{:08x}", self.0 as u32)))
        } else if self == Self::E_NOTIMPL {
            Err(VlcError::Unsupported(format!(
                "HRESULT 0x{:08x}",
                self.0 as u32
            )))
        } else {
            Err(VlcError::Generic(format!("HRESULT 0x{:08x}", self.0 as u32)))
        }
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult(0x{:08x})", self.0 as u32)
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08x}", self.0 as u32)
    }
}

/// Safe representation of a Windows `GUID` / `IID` (`REFIID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Constructs a [`Guid`] from standard Windows component fields.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}}}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

/// Safe pure-Rust representation of `PROPVARIANT` activation parameters passed to
/// `aout_stream_Activate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PropVariant {
    #[default]
    Empty,
    Bool(bool),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    String(String),
    Blob(Vec<u8>),
}

/// Pure-Rust representation of VLC `audio_sample_format_t` passed to `aout_stream_start_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u16,
    pub channel_type: u8,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u32,
    pub channels: u8,
}

/// Safe auto-reset event mirroring the Win32 `CreateEvent(NULL, FALSE, FALSE, NULL)` handle
/// owned by `aout_stream_owner.buffer_ready_event`.
#[derive(Clone, Debug)]
pub struct BufferReadyEvent {
    inner: Arc<(Mutex<bool>, Condvar)>,
}

impl Default for BufferReadyEvent {
    fn default() -> Self {
        Self::new()
    }
}

impl BufferReadyEvent {
    /// Creates an initially non-signaled auto-reset event.
    pub fn new() -> Self {
        Self {
            inner: Arc::new((Mutex::new(false), Condvar::new())),
        }
    }

    /// Signals the event and wakes one waiter (`SetEvent`).
    pub fn set(&self) {
        let (lock, cvar) = &*self.inner;
        let mut signaled = lock.lock().unwrap_or_else(|e| e.into_inner());
        *signaled = true;
        cvar.notify_one();
    }

    /// Clears any pending signal (`ResetEvent`).
    pub fn reset(&self) {
        let (lock, _) = &*self.inner;
        let mut signaled = lock.lock().unwrap_or_else(|e| e.into_inner());
        *signaled = false;
    }

    /// Non-blocking check that consumes the signal if set (auto-reset).
    pub fn try_wait(&self) -> bool {
        let (lock, _) = &*self.inner;
        let mut signaled = lock.lock().unwrap_or_else(|e| e.into_inner());
        if *signaled {
            *signaled = false;
            true
        } else {
            false
        }
    }

    /// Waits up to `timeout` for the event to become signaled, consuming the signal on success.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let (lock, cvar) = &*self.inner;
        let mut signaled = lock.lock().unwrap_or_else(|e| e.into_inner());
        if *signaled {
            *signaled = false;
            return true;
        }
        if timeout.is_zero() {
            return false;
        }

        let start = Instant::now();
        loop {
            let elapsed = start.elapsed();
            if elapsed >= timeout {
                return false;
            }
            let remaining = timeout.saturating_sub(elapsed);
            let (guard, wait_res) = cvar
                .wait_timeout(signaled, remaining)
                .unwrap_or_else(|e| e.into_inner());
            signaled = guard;
            if *signaled {
                *signaled = false;
                return true;
            }
            if wait_res.timed_out() {
                return false;
            }
        }
    }

    /// Returns whether the event is currently signaled without consuming it.
    pub fn is_signaled(&self) -> bool {
        let (lock, _) = &*self.inner;
        *lock.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Sink receiving timing reports emitted via `aout_stream_TimingReport`.
pub trait AoutTimingSink: Send {
    /// Forwards `(system_ts, audio_ts)` to the underlying `audio_output_t`.
    fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick);
}

/// Simple timing sink that records reported `(system_ts, audio_ts)` pairs in memory.
#[derive(Debug, Default)]
pub struct RecordingTimingSink {
    pub reports: Vec<(VlcTick, VlcTick)>,
}

impl AoutTimingSink for RecordingTimingSink {
    fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick) {
        self.reports.push((system_ts, audio_ts));
    }
}

/// Opaque type-erased COM/device interface object returned by `aout_stream_Activate`.
pub type ActivatedObject = Box<dyn Any + Send>;

/// Safe callback equivalent to `HRESULT (*activate)(void *device, REFIID, PROPVARIANT *, void **)`.
pub type ActivateFn =
    Box<dyn FnMut(&Guid, Option<&PropVariant>) -> Result<ActivatedObject, HResult> + Send>;

/// Callback invoked when the stream deadline timer expires.
pub type StreamTimerCallback = Box<dyn FnMut(&mut dyn AoutStream, &mut AoutStreamHost) + Send>;

/// Deadline timer state embedded in `struct aout_stream_owner`.
#[derive(Default)]
pub struct StreamTimer {
    pub deadline: VlcTick,
    pub callback: Option<StreamTimerCallback>,
}

impl fmt::Debug for StreamTimer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamTimer")
            .field("deadline", &self.deadline)
            .field("has_callback", &self.callback.is_some())
            .finish()
    }
}

/// Audio output simplified stream API for Windows (`struct aout_stream`).
pub trait AoutStream: Send {
    /// Destroys/stops the audio output stream (`aout_stream_t::stop`).
    fn stop(&mut self, host: &mut AoutStreamHost);

    /// Submits a block for playback at `date` (`aout_stream_t::play`).
    ///
    /// Returning [`HResult::S_FALSE`] signals backpressure so the owner keeps the block queued
    /// at the head of its chain for a subsequent `play_all` pass.
    fn play(&mut self, host: &mut AoutStreamHost, block: &VlcFrame, date: VlcTick) -> HResult;

    /// Pauses or resumes the stream (`aout_stream_t::pause`).
    fn pause(&mut self, host: &mut AoutStreamHost, paused: bool) -> HResult;

    /// Flushes buffered audio from the stream (`aout_stream_t::flush`).
    fn flush(&mut self, host: &mut AoutStreamHost) -> HResult;

    /// Optional downcast hook for timer callbacks that inspect stream-specific state.
    fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
        None
    }
}

/// Function pointer type matching `aout_stream_start_t`.
pub type AoutStreamStartFn<S> =
    fn(host: &mut AoutStreamHost, fmt: &mut AudioSampleFormat, sid: Option<&Guid>) -> Result<S, HResult>;

/// Host services exposed to an [`AoutStream`] (mirrors the `aout_stream_*` helper functions
/// that recover `aout_stream_owner` via `container_of`).
pub struct AoutStreamHost {
    activate: Option<ActivateFn>,
    buffer_ready_event: BufferReadyEvent,
    timer: StreamTimer,
    timing_sink: Option<Box<dyn AoutTimingSink>>,
}

impl Default for AoutStreamHost {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl AoutStreamHost {
    /// Creates a new host context with an optional timing sink and device activator.
    pub fn new(
        timing_sink: Option<Box<dyn AoutTimingSink>>,
        activate: Option<ActivateFn>,
    ) -> Self {
        Self {
            activate,
            buffer_ready_event: BufferReadyEvent::new(),
            timer: StreamTimer {
                deadline: VLC_TICK_INVALID,
                callback: None,
            },
            timing_sink,
        }
    }

    /// Reports stream playback timing (`aout_stream_TimingReport`).
    pub fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick) {
        if let Some(sink) = self.timing_sink.as_mut() {
            sink.timing_report(system_ts, audio_ts);
        }
    }

    /// Activates a device interface identified by `iid` (`aout_stream_Activate`).
    pub fn activate(
        &mut self,
        iid: &Guid,
        actparms: Option<&PropVariant>,
    ) -> Result<ActivatedObject, HResult> {
        match self.activate.as_mut() {
            Some(cb) => cb(iid, actparms),
            None => Err(HResult::E_NOTIMPL),
        }
    }

    /// Returns a handle to the auto-reset buffer-ready event (`aout_stream_GetBufferReadyEvent`).
    pub fn buffer_ready_event(&self) -> &BufferReadyEvent {
        &self.buffer_ready_event
    }

    /// Arms or updates the stream timer (`aout_stream_TriggerTimer`).
    pub fn trigger_timer<F>(&mut self, callback: F, deadline: VlcTick)
    where
        F: FnMut(&mut dyn AoutStream, &mut AoutStreamHost) + Send + 'static,
    {
        self.timer.deadline = deadline;
        self.timer.callback = Some(Box::new(callback));
    }

    /// Disarms the stream timer (`aout_stream_DisarmTimer`).
    pub fn disarm_timer(&mut self) {
        self.timer.deadline = VLC_TICK_INVALID;
        self.timer.callback = None;
    }

    /// Returns the currently armed timer deadline (`VLC_TICK_INVALID` when disarmed).
    pub fn timer_deadline(&self) -> VlcTick {
        self.timer.deadline
    }

    /// Returns a shared reference to the timing sink, if present.
    pub fn timing_sink(&self) -> Option<&dyn AoutTimingSink> {
        self.timing_sink.as_deref()
    }

    /// Returns a mutable reference to the timing sink, if present.
    pub fn timing_sink_mut(&mut self) -> Option<&mut (dyn AoutTimingSink + 'static)> {
        self.timing_sink.as_deref_mut()
    }
}

/// Owner wrapper pairing an [`AoutStream`] implementation with its block FIFO chain,
/// timer, buffer-ready event, and timing/activation host (`struct aout_stream_owner`).
pub struct AoutStreamOwner<S: AoutStream> {
    stream: S,
    host: AoutStreamHost,
    chain: VecDeque<VlcFrame>,
    epoch: Instant,
}

impl<S: AoutStream> AoutStreamOwner<S> {
    /// Creates an initialized stream owner (`aout_stream_owner_New`).
    pub fn new(
        stream: S,
        timing_sink: Option<Box<dyn AoutTimingSink>>,
        activate: Option<ActivateFn>,
    ) -> Self {
        Self {
            stream,
            host: AoutStreamHost::new(timing_sink, activate),
            chain: VecDeque::new(),
            epoch: Instant::now(),
        }
    }

    /// Constructs an owner by invoking an `aout_stream_start_t`-style factory function.
    pub fn start_with(
        start_fn: AoutStreamStartFn<S>,
        fmt: &mut AudioSampleFormat,
        sid: Option<&Guid>,
        timing_sink: Option<Box<dyn AoutTimingSink>>,
        activate: Option<ActivateFn>,
    ) -> Result<Self, HResult> {
        let mut host = AoutStreamHost::new(timing_sink, activate);
        let stream = start_fn(&mut host, fmt, sid)?;
        Ok(Self {
            stream,
            host,
            chain: VecDeque::new(),
            epoch: Instant::now(),
        })
    }

    /// Returns a reference to the owned stream.
    pub fn stream(&self) -> &S {
        &self.stream
    }

    /// Returns a mutable reference to the owned stream.
    pub fn stream_mut(&mut self) -> &mut S {
        &mut self.stream
    }

    /// Returns a reference to the host services.
    pub fn host(&self) -> &AoutStreamHost {
        &self.host
    }

    /// Returns a mutable reference to the host services.
    pub fn host_mut(&mut self) -> &mut AoutStreamHost {
        &mut self.host
    }

    /// Returns the number of queued blocks waiting in `chain`.
    pub fn queued_blocks(&self) -> usize {
        self.chain.len()
    }

    /// Stops the underlying stream (`aout_stream_owner_Stop`).
    pub fn stop(&mut self) {
        self.stream.stop(&mut self.host);
    }

    /// Plays a single block immediately at `date` (`aout_stream_owner_Play`).
    pub fn play(&mut self, block: &VlcFrame, date: VlcTick) -> HResult {
        self.stream.play(&mut self.host, block, date)
    }

    /// Pauses or resumes playback (`aout_stream_owner_Pause`).
    pub fn pause(&mut self, paused: bool) -> HResult {
        self.stream.pause(&mut self.host, paused)
    }

    /// Releases all queued blocks and flushes the stream (`aout_stream_owner_Flush`).
    pub fn flush(&mut self) -> HResult {
        self.chain.clear();
        self.stream.flush(&mut self.host)
    }

    /// Appends a block scheduled for `date` to the tail of the block chain
    /// (`aout_stream_owner_AppendBlock`).
    pub fn append_block(&mut self, mut block: VlcFrame, date: VlcTick) {
        block.dts = date;
        self.chain.push_back(block);
    }

    /// Attempts to play all queued blocks in FIFO order (`aout_stream_owner_PlayAll`).
    ///
    /// Mirrors upstream behavior:
    /// - Clears `block.dts = VLC_TICK_INVALID` before passing the block to `play`.
    /// - If `play` returns [`HResult::S_FALSE`], leaves the block at the front of `chain`
    ///   and immediately returns [`HResult::S_FALSE`].
    /// - Otherwise pops the block from `chain`; if `play` failed (`FAILED(hr)`), returns `hr`.
    pub fn play_all(&mut self) -> HResult {
        while let Some(front) = self.chain.front_mut() {
            let date = front.dts;
            front.dts = VLC_TICK_INVALID;

            let hr = self.stream.play(&mut self.host, front, date);
            if hr == HResult::S_FALSE {
                return hr;
            }

            self.chain.pop_front();
            if hr.failed() {
                return hr;
            }
        }

        HResult::S_OK
    }

    /// Processes the stream deadline timer using this owner's monotonic clock
    /// (`aout_stream_owner_ProcessTimer`).
    pub fn process_timer(&mut self) -> u32 {
        let epoch = self.epoch;
        self.process_timer_with_clock(|| {
            let micros = i64::try_from(epoch.elapsed().as_micros()).unwrap_or(i64::MAX);
            VLC_TICK_0.saturating_add(micros)
        })
    }

    /// Processes the stream deadline timer using an injected clock function.
    ///
    /// Subtracts 1 ms from the deadline threshold to account for `WaitForMultipleObjects`
    /// waking slightly early, invokes the armed callback if expired, and returns the
    /// remaining wait timeout in milliseconds or [`WAIT_INFINITE`] when disarmed.
    pub fn process_timer_with_clock<F>(&mut self, mut now_fn: F) -> u32
    where
        F: FnMut() -> VlcTick,
    {
        let deadline = self.host.timer.deadline;
        if deadline == VLC_TICK_INVALID {
            return WAIT_INFINITE;
        }

        let mut now = now_fn();
        // Subtract 1 ms since WaitForMultipleObjects may wake slightly before the deadline.
        if now >= deadline.saturating_sub(vlc_tick_from_ms(1)) {
            let mut callback = self
                .host
                .timer
                .callback
                .take()
                .expect("timer callback must be set when deadline is armed");
            self.host.timer.deadline = VLC_TICK_INVALID;

            callback(&mut self.stream, &mut self.host);

            // timer.deadline might be re-armed from inside the callback.
            let next_deadline = self.host.timer.deadline;
            if next_deadline != VLC_TICK_INVALID {
                now = now_fn();
                return tick_delta_to_wait_ms(next_deadline.saturating_sub(now));
            }
            WAIT_INFINITE
        } else {
            tick_delta_to_wait_ms(deadline.saturating_sub(now))
        }
    }

    /// Consumes the owner and returns the inner stream (`aout_stream_owner_Delete` cleanup).
    pub fn into_inner(self) -> S {
        self.stream
    }
}

/// Converts a tick delta into a bounded `u32` millisecond wait timeout (`< WAIT_INFINITE`).
const fn tick_delta_to_wait_ms(delta: VlcTick) -> u32 {
    if delta <= 0 {
        return 0;
    }
    let ms = ms_from_vlc_tick(delta);
    let max_finite = (WAIT_INFINITE - 1) as i64;
    if ms >= max_finite {
        WAIT_INFINITE - 1
    } else {
        ms as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockStream {
        played: Vec<(Vec<u8>, VlcTick)>,
        next_play_hr: VecDeque<HResult>,
        flushed: usize,
        paused_states: Vec<bool>,
        stopped: bool,
        rearm_on_timer: Option<VlcTick>,
        timer_fires: usize,
    }

    impl MockStream {
        fn new() -> Self {
            Self {
                played: Vec::new(),
                next_play_hr: VecDeque::new(),
                flushed: 0,
                paused_states: Vec::new(),
                stopped: false,
                rearm_on_timer: None,
                timer_fires: 0,
            }
        }
    }

    impl AoutStream for MockStream {
        fn stop(&mut self, _host: &mut AoutStreamHost) {
            self.stopped = true;
        }

        fn play(&mut self, host: &mut AoutStreamHost, block: &VlcFrame, date: VlcTick) -> HResult {
            let hr = self.next_play_hr.pop_front().unwrap_or(HResult::S_OK);
            if hr == HResult::S_FALSE {
                return hr;
            }
            self.played.push((block.data.clone(), date));
            if hr.succeeded() {
                host.timing_report(date, date + vlc_tick_from_ms(10));
            }
            hr
        }

        fn pause(&mut self, _host: &mut AoutStreamHost, paused: bool) -> HResult {
            self.paused_states.push(paused);
            HResult::S_OK
        }

        fn flush(&mut self, _host: &mut AoutStreamHost) -> HResult {
            self.flushed += 1;
            HResult::S_OK
        }

        fn as_any_mut(&mut self) -> Option<&mut dyn Any> {
            Some(self)
        }
    }

    #[test]
    fn passthrough_constants_and_hresult_semantics() {
        assert_eq!(MM_PASSTHROUGH_DISABLED, 0);
        assert_eq!(MM_PASSTHROUGH_ENABLED, 1);
        assert_eq!(MM_PASSTHROUGH_ENABLED_HD, 2);
        assert_eq!(MM_PASSTHROUGH_DEFAULT, MM_PASSTHROUGH_DISABLED);
        assert_eq!(
            MmPassthroughMode::try_from(MM_PASSTHROUGH_ENABLED_HD),
            Ok(MmPassthroughMode::EnabledHd)
        );
        assert!(MmPassthroughMode::try_from(99).is_err());

        assert!(HResult::S_OK.succeeded());
        assert!(HResult::S_FALSE.succeeded());
        assert!(HResult::S_FALSE.is_false());
        assert!(HResult::E_FAIL.failed());
        assert!(HResult::E_INVALIDARG.to_vlc_result().is_err());
    }

    #[test]
    fn append_play_all_handles_backpressure_and_flush() {
        let sink = Box::new(RecordingTimingSink::default());
        let mut owner = AoutStreamOwner::new(MockStream::new(), Some(sink), None);

        owner.append_block(VlcFrame::new(vec![1, 2]), VLC_TICK_0 + 100);
        owner.append_block(VlcFrame::new(vec![3, 4]), VLC_TICK_0 + 200);
        owner.append_block(VlcFrame::new(vec![5, 6]), VLC_TICK_0 + 300);
        assert_eq!(owner.queued_blocks(), 3);

        // First succeeds, second hits S_FALSE backpressure and stays queued.
        owner.stream_mut().next_play_hr.push_back(HResult::S_OK);
        owner.stream_mut().next_play_hr.push_back(HResult::S_FALSE);

        let hr = owner.play_all();
        assert_eq!(hr, HResult::S_FALSE);
        assert_eq!(owner.queued_blocks(), 2);
        assert_eq!(owner.stream().played, vec![(vec![1, 2], VLC_TICK_0 + 100)]);

        // Retry drains the remaining two blocks; note the second block's dts was cleared to
        // VLC_TICK_INVALID on the first attempt, matching upstream mmdevice.h.
        let hr2 = owner.play_all();
        assert_eq!(hr2, HResult::S_OK);
        assert_eq!(owner.queued_blocks(), 0);
        assert_eq!(
            owner.stream().played,
            vec![
                (vec![1, 2], VLC_TICK_0 + 100),
                (vec![3, 4], VLC_TICK_INVALID),
                (vec![5, 6], VLC_TICK_0 + 300),
            ]
        );

        // Queue another block then flush clears queue and forwards to stream.flush.
        owner.append_block(VlcFrame::new(vec![9]), VLC_TICK_0 + 400);
        assert_eq!(owner.flush(), HResult::S_OK);
        assert_eq!(owner.queued_blocks(), 0);
        assert_eq!(owner.stream().flushed, 1);
    }

    #[test]
    fn process_timer_fires_within_one_ms_window_and_supports_rearm() {
        let mut owner = AoutStreamOwner::new(MockStream::new(), None, None);
        assert_eq!(owner.process_timer_with_clock(|| VLC_TICK_0), WAIT_INFINITE);

        let deadline = VLC_TICK_0 + vlc_tick_from_ms(20);
        owner.stream_mut().rearm_on_timer = Some(VLC_TICK_0 + vlc_tick_from_ms(50));
        owner.host_mut().trigger_timer(
            |stream, host| {
                let s = stream
                    .as_any_mut()
                    .and_then(|a| a.downcast_mut::<MockStream>())
                    .expect("MockStream downcast");
                s.timer_fires += 1;
                if let Some(next_deadline) = s.rearm_on_timer.take() {
                    host.trigger_timer(|_, _| {}, next_deadline);
                }
            },
            deadline,
        );

        // 5 ms before deadline -> returns 5 ms wait without firing.
        let wait_before = owner.process_timer_with_clock(|| VLC_TICK_0 + vlc_tick_from_ms(15));
        assert_eq!(wait_before, 5);
        assert_eq!(owner.stream().timer_fires, 0);

        // 1 ms before deadline -> triggers callback, re-arms to +50ms; clock at +20ms -> 30ms wait.
        let ticks = [
            VLC_TICK_0 + vlc_tick_from_ms(19),
            VLC_TICK_0 + vlc_tick_from_ms(20),
        ];
        let idx = AtomicUsize::new(0);
        let wait_after = owner.process_timer_with_clock(|| {
            let i = idx.fetch_add(1, Ordering::Relaxed);
            ticks[i.min(ticks.len() - 1)]
        });
        assert_eq!(owner.stream().timer_fires, 1);
        assert_eq!(wait_after, 30);

        owner.host_mut().disarm_timer();
        assert_eq!(owner.process_timer_with_clock(|| VLC_TICK_0 + 100_000), WAIT_INFINITE);
    }

    #[test]
    fn activate_and_auto_reset_buffer_ready_event() {
        let target_iid = Guid::new(
            0x1cb9_ad4c,
            0xdbfa,
            0x4c32,
            [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2],
        );
        let activate: ActivateFn = Box::new(move |iid, parms| {
            if *iid == target_iid {
                Ok(Box::new(parms.cloned().unwrap_or(PropVariant::Empty)))
            } else {
                Err(HResult::E_NOTIMPL)
            }
        });

        fn start_mock(
            _host: &mut AoutStreamHost,
            fmt: &mut AudioSampleFormat,
            sid: Option<&Guid>,
        ) -> Result<MockStream, HResult> {
            assert!(sid.is_some());
            fmt.rate = 48_000;
            Ok(MockStream::new())
        }

        let mut fmt = AudioSampleFormat {
            format: VlcFourcc::from_bytes(*b"f32l"),
            rate: 44_100,
            channels: 2,
            ..Default::default()
        };
        let mut owner =
            AoutStreamOwner::start_with(start_mock, &mut fmt, Some(&target_iid), None, Some(activate))
                .expect("start_with succeeds");
        assert_eq!(fmt.rate, 48_000);

        let obj = owner
            .host_mut()
            .activate(&target_iid, Some(&PropVariant::U32(48_000)))
            .expect("activation succeeds");
        let recovered = obj.downcast_ref::<PropVariant>().expect("PropVariant");
        assert_eq!(*recovered, PropVariant::U32(48_000));

        assert_eq!(owner.pause(true), HResult::S_OK);
        assert_eq!(owner.pause(false), HResult::S_OK);
        assert_eq!(owner.stream().paused_states, vec![true, false]);

        let ev = owner.host().buffer_ready_event().clone();
        assert!(!ev.try_wait());
        ev.set();
        assert!(ev.is_signaled());
        assert!(ev.wait_timeout(Duration::from_millis(1)));
        // Auto-reset clears the signal after one successful wait.
        assert!(!ev.try_wait());

        owner.stop();
        let inner = owner.into_inner();
        assert!(inner.stopped);
    }
}
