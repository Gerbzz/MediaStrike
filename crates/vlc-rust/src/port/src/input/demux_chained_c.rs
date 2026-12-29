//! Pure-Rust port of `videolan/vlc` `src/input/demux_chained.c`.
//!
//! Upstream provenance:
//! - Source: `src/input/demux_chained.c` (~169 LOC) and `include/vlc_demux.h`
//! - Copyright (C) 1999-2016 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Rémi Denis-Courmont
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! Implements a chained demultiplexer (`vlc_demux_chained_t`) that runs an inner
//! demuxer on a dedicated background thread fed via an in-memory block FIFO,
//! periodically snapshots stream statistics (`position`, `length`, `time`), and
//! exposes thread-safe control queries and clean shutdown semantics.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::prelude::*;

/// Thread name assigned to the chained demuxer worker (`"vlc-demux-chain"`).
pub const DEMUX_CHAINED_THREAD_NAME: &str = "vlc-demux-chain";

/// Default MRL passed to `demux_New` for a chained stream (`"vlc://nop"`).
pub const DEMUX_CHAINED_DEFAULT_URL: &str = "vlc://nop";

/// Periodic statistics refresh interval (`VLC_TICK_FROM_MS(250)`).
pub const DEMUX_CHAINED_STATS_INTERVAL: VlcTick = vlc_tick_from_ms(250);

/// Demux return value constants from `include/vlc_demux.h`.
pub const VLC_DEMUXER_EOF: i32 = 0;
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
pub const VLC_DEMUXER_SUCCESS: i32 = 1;
pub const VLC_DEMUXER_BUFFERING: i32 = 2;

/// `DEMUX_TEST_AND_CLEAR_FLAGS` bitmask constants from `include/vlc_demux.h`.
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;
pub const INPUT_UPDATE_META: u32 = 0x0040;
pub const INPUT_UPDATE_TITLE_LIST: u32 = 0x0100;

/// Monotonic clock epoch used by [`vlc_tick_now`].
static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns monotonic VLC ticks (microseconds) elapsed since initialization.
///
/// Mirrors `vlc_tick_now()`. Always returns a non-negative `VlcTick` so initial
/// comparisons against `next_update = 0` trigger on the first demux iteration.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let micros = epoch.elapsed().as_micros();
    if micros > i64::MAX as u128 {
        i64::MAX
    } else {
        micros as VlcTick
    }
}

/// Return status of a single `demux_Demux()` iteration.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    /// End of stream reached (`VLC_DEMUXER_EOF = 0`).
    Eof = VLC_DEMUXER_EOF,
    /// Unrecoverable demuxer error (`VLC_DEMUXER_EGENERIC = -1`).
    GenericError = VLC_DEMUXER_EGENERIC,
    /// Demuxed a frame/unit successfully (`VLC_DEMUXER_SUCCESS = 1`).
    Success = VLC_DEMUXER_SUCCESS,
    /// Demuxer is buffering and needs another iteration (`VLC_DEMUXER_BUFFERING = 2`).
    Buffering = VLC_DEMUXER_BUFFERING,
}

impl DemuxStatus {
    /// Matches `demux_Demux(demux) > 0` in `vlc_demux_chained_Thread`.
    pub const fn should_continue(self) -> bool {
        (self as i32) > 0
    }
}

/// Demux control queries (`enum demux_query_e`) used by `demux_chained.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    /// `DEMUX_SET_GROUP_ALL` — select all programs so ES output filters them.
    SetGroupAll,
    /// `DEMUX_GET_POSITION` — normalized playback position in `[0.0, 1.0]`.
    GetPosition,
    /// `DEMUX_GET_LENGTH` — total duration in `VlcTick` (`0` if unknown).
    GetLength,
    /// `DEMUX_GET_TIME` — current playback timestamp in `VlcTick` (`0` if unknown).
    GetTime,
    /// `DEMUX_TEST_AND_CLEAR_FLAGS` — test and clear the given `INPUT_UPDATE_*` bits.
    TestAndClearFlags(u32),
    /// Any other demux query identifier (unsupported by `vlc_demux_chained_ControlVa`).
    Other(i32),
}

/// Typed control query result corresponding to `va_list` outputs in C.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    /// Control succeeded without output payload (e.g. `DEMUX_SET_GROUP_ALL`).
    Unit,
    /// `double` value from `DEMUX_GET_POSITION`.
    Position(f64),
    /// `vlc_tick_t` value from `DEMUX_GET_LENGTH` or `DEMUX_GET_TIME`.
    Tick(VlcTick),
    /// `unsigned` bitmask returned by `DEMUX_TEST_AND_CLEAR_FLAGS`.
    Flags(u32),
}

/// Cached playback statistics synchronized between the demux thread and callers.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DemuxChainedStats {
    pub position: f64,
    pub length: VlcTick,
    pub time: VlcTick,
}

/// Elementary stream output sink (`es_out_t *` equivalent).
pub trait EsOutSink: Send + Sync {
    /// Delivers a demuxed elementary stream frame to the output.
    fn send_frame(&self, es_id: u32, frame: VlcFrame) -> VlcResult<()>;

    /// Notifies the ES output of program/group selection changes.
    fn set_group_all(&self) -> VlcResult<()> {
        Ok(())
    }
}

/// No-op ES output sink useful when callers only need demux control or tests.
#[derive(Debug, Default)]
pub struct NullEsOut;

impl EsOutSink for NullEsOut {
    fn send_frame(&self, _es_id: u32, _frame: VlcFrame) -> VlcResult<()> {
        Ok(())
    }
}

/// Demuxer instance driven by [`VlcDemuxChained`] on its worker thread.
pub trait ChainedDemuxer: Send {
    /// Executes one demux step (`pf_demux`).
    fn demux(&mut self) -> DemuxStatus;

    /// Handles a demux control query (`pf_control`).
    fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlValue>;

    /// Tests and clears update flags matching `mask` (`demux_TestAndClearFlags`).
    fn test_and_clear_flags(&mut self, mask: u32) -> u32 {
        match self.control(DemuxQuery::TestAndClearFlags(mask)) {
            Ok(DemuxControlValue::Flags(flags)) => flags,
            _ => 0,
        }
    }
}

/// Factory creating the inner [`ChainedDemuxer`] inside the worker thread,
/// mirroring `demux_New(parent, name, "vlc://nop", reader, out)`.
pub type DemuxFactory = Box<
    dyn FnOnce(&str, &str, StreamFifoReader, Arc<dyn EsOutSink>) -> VlcResult<Box<dyn ChainedDemuxer>>
        + Send,
>;

#[derive(Debug)]
struct StreamFifoState {
    queue: VecDeque<VlcFrame>,
    closed: bool,
    queued_bytes: usize,
}

#[derive(Debug)]
struct StreamFifoShared {
    state: Mutex<StreamFifoState>,
    ready: Condvar,
}

/// Producer endpoint of the in-memory block FIFO (`vlc_stream_fifo_t *`).
#[derive(Debug)]
pub struct StreamFifoWriter {
    shared: Arc<StreamFifoShared>,
    closed: bool,
}

/// Consumer endpoint of the in-memory block FIFO (`stream_t *`).
#[derive(Debug)]
pub struct StreamFifoReader {
    shared: Arc<StreamFifoShared>,
    current: Option<VlcFrame>,
    offset: usize,
}

/// Creates a connected `(StreamFifoWriter, StreamFifoReader)` pair,
/// mirroring `vlc_stream_fifo_New`.
pub fn stream_fifo_new() -> (StreamFifoWriter, StreamFifoReader) {
    let shared = Arc::new(StreamFifoShared {
        state: Mutex::new(StreamFifoState {
            queue: VecDeque::new(),
            closed: false,
            queued_bytes: 0,
        }),
        ready: Condvar::new(),
    });
    (
        StreamFifoWriter {
            shared: Arc::clone(&shared),
            closed: false,
        },
        StreamFifoReader {
            shared,
            current: None,
            offset: 0,
        },
    )
}

impl StreamFifoWriter {
    /// Queues a frame/block into the FIFO (`vlc_stream_fifo_Queue`).
    pub fn queue(&self, frame: VlcFrame) -> VlcResult<()> {
        let mut state = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("stream FIFO mutex poisoned".to_owned()))?;
        if state.closed {
            return Err(VlcError::Eof);
        }
        state.queued_bytes = state.queued_bytes.saturating_add(frame.data.len());
        state.queue.push_back(frame);
        self.shared.ready.notify_all();
        Ok(())
    }

    /// Marks the FIFO closed and wakes any blocked reader (`vlc_stream_fifo_Close`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Ok(mut state) = self.shared.state.lock() {
            state.closed = true;
            self.shared.ready.notify_all();
        }
    }

    /// Returns `true` if the FIFO writer has been closed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl Drop for StreamFifoWriter {
    fn drop(&mut self) {
        self.close();
    }
}

impl StreamFifoReader {
    fn take_partial_current(&mut self) -> Option<VlcFrame> {
        let mut frame = self.current.take()?;
        if self.offset >= frame.data.len() {
            self.offset = 0;
            return None;
        }
        if self.offset > 0 {
            frame.data.drain(..self.offset);
        }
        self.offset = 0;
        Some(frame)
    }

    /// Blocks until the next frame arrives or the FIFO is closed and empty (`None` on EOF).
    pub fn read_frame(&mut self) -> Option<VlcFrame> {
        if let Some(frame) = self.take_partial_current() {
            return Some(frame);
        }

        let mut state = self.shared.state.lock().ok()?;
        loop {
            if let Some(frame) = state.queue.pop_front() {
                state.queued_bytes = state.queued_bytes.saturating_sub(frame.data.len());
                return Some(frame);
            }
            if state.closed {
                return None;
            }
            state = self.shared.ready.wait(state).ok()?;
        }
    }

    /// Non-blocking attempt to pop the next queued frame.
    pub fn try_read_frame(&mut self) -> Option<VlcFrame> {
        if let Some(frame) = self.take_partial_current() {
            return Some(frame);
        }

        let mut state = self.shared.state.lock().ok()?;
        let frame = state.queue.pop_front()?;
        state.queued_bytes = state.queued_bytes.saturating_sub(frame.data.len());
        Some(frame)
    }

    /// Byte-oriented blocking read across queued FIFO frames (`vlc_stream_Read`).
    ///
    /// Returns `0` only when `dst` is empty or the FIFO has reached EOF.
    pub fn read_bytes(&mut self, dst: &mut [u8]) -> usize {
        if dst.is_empty() {
            return 0;
        }

        let mut total = 0;
        while total < dst.len() {
            if self.current.is_none() {
                match self.read_frame() {
                    Some(frame) => {
                        self.offset = 0;
                        if frame.data.is_empty() {
                            continue;
                        }
                        self.current = Some(frame);
                    }
                    None => break,
                }
            }

            if let Some(frame) = self.current.as_ref() {
                let avail = frame.data.len().saturating_sub(self.offset);
                let to_copy = avail.min(dst.len() - total);
                dst[total..total + to_copy]
                    .copy_from_slice(&frame.data[self.offset..self.offset + to_copy]);
                total += to_copy;
                self.offset += to_copy;
                if self.offset >= frame.data.len() {
                    self.current = None;
                    self.offset = 0;
                }
            }
        }
        total
    }

    /// Returns `true` if the FIFO is closed and all buffered bytes have been consumed.
    pub fn is_eof(&self) -> bool {
        if self
            .current
            .as_ref()
            .is_some_and(|frame| self.offset < frame.data.len())
        {
            return false;
        }
        match self.shared.state.lock() {
            Ok(state) => state.closed && state.queue.is_empty(),
            Err(_) => true,
        }
    }

    /// Returns the total unread bytes currently buffered in this reader and the FIFO.
    pub fn queued_bytes(&self) -> usize {
        let current_rem = self
            .current
            .as_ref()
            .map_or(0, |f| f.data.len().saturating_sub(self.offset));
        let fifo_bytes = self
            .shared
            .state
            .lock()
            .map(|s| s.queued_bytes)
            .unwrap_or(0);
        current_rem.saturating_add(fifo_bytes)
    }
}

/// Chained demultiplexer handle (`vlc_demux_chained_t`).
pub struct VlcDemuxChained {
    writer: StreamFifoWriter,
    thread: Option<JoinHandle<()>>,
    stats: Arc<Mutex<DemuxChainedStats>>,
    name: String,
}

impl VlcDemuxChained {
    /// Creates and starts a chained demuxer thread (`vlc_demux_chained_New`).
    ///
    /// Spawns `"vlc-demux-chain"`, constructs the inner demuxer with URL
    /// `"vlc://nop"`, calls `DEMUX_SET_GROUP_ALL`, and pumps `demux_Demux()`
    /// while refreshing stats every 250 ms or whenever update flags fire.
    pub fn new<F>(
        name: impl Into<String>,
        out: Arc<dyn EsOutSink>,
        factory: F,
    ) -> VlcResult<Self>
    where
        F: FnOnce(&str, &str, StreamFifoReader, Arc<dyn EsOutSink>) -> VlcResult<Box<dyn ChainedDemuxer>>
            + Send
            + 'static,
    {
        let name = name.into();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "chained demuxer name must not be empty".to_owned(),
            ));
        }

        let (mut writer, reader) = stream_fifo_new();
        let stats = Arc::new(Mutex::new(DemuxChainedStats::default()));
        let thread_stats = Arc::clone(&stats);
        let thread_name = name.clone();

        let builder = thread::Builder::new().name(DEMUX_CHAINED_THREAD_NAME.to_owned());
        let handle = builder
            .spawn(move || {
                demux_chained_thread(thread_name, reader, out, thread_stats, Box::new(factory));
            })
            .map_err(|err| {
                writer.close();
                VlcError::Io(format!("failed to spawn {DEMUX_CHAINED_THREAD_NAME}: {err}"))
            })?;

        Ok(Self {
            writer,
            thread: Some(handle),
            stats,
            name,
        })
    }

    /// Sends a data block into the chained demuxer's FIFO (`vlc_demux_chained_Send`).
    pub fn send(&self, block: VlcFrame) -> VlcResult<()> {
        self.writer.queue(block)
    }

    /// Executes a synchronous control query against cached demuxer stats
    /// (`vlc_demux_chained_ControlVa`).
    ///
    /// Only `GetPosition`, `GetLength`, and `GetTime` are supported; all other
    /// queries return `Err(VlcError::Unsupported(...))`, matching `VLC_EGENERIC`.
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::GetPosition => {
                let stats = self.stats.lock().map_err(|_| {
                    VlcError::Generic("demux chained stats lock poisoned".to_owned())
                })?;
                Ok(DemuxControlValue::Position(stats.position))
            }
            DemuxQuery::GetLength => {
                let stats = self.stats.lock().map_err(|_| {
                    VlcError::Generic("demux chained stats lock poisoned".to_owned())
                })?;
                Ok(DemuxControlValue::Tick(stats.length))
            }
            DemuxQuery::GetTime => {
                let stats = self.stats.lock().map_err(|_| {
                    VlcError::Generic("demux chained stats lock poisoned".to_owned())
                })?;
                Ok(DemuxControlValue::Tick(stats.time))
            }
            other => Err(VlcError::Unsupported(format!(
                "demux_chained does not support query {other:?}"
            ))),
        }
    }

    /// Convenience getter for `DEMUX_GET_POSITION`.
    pub fn position(&self) -> f64 {
        match self.control(DemuxQuery::GetPosition) {
            Ok(DemuxControlValue::Position(pos)) => pos,
            _ => 0.0,
        }
    }

    /// Convenience getter for `DEMUX_GET_LENGTH`.
    pub fn length(&self) -> VlcTick {
        match self.control(DemuxQuery::GetLength) {
            Ok(DemuxControlValue::Tick(len)) => len,
            _ => 0,
        }
    }

    /// Convenience getter for `DEMUX_GET_TIME`.
    pub fn time(&self) -> VlcTick {
        match self.control(DemuxQuery::GetTime) {
            Ok(DemuxControlValue::Tick(time)) => time,
            _ => 0,
        }
    }

    /// Returns a consistent snapshot of `(position, length, time)`.
    pub fn stats(&self) -> DemuxChainedStats {
        self.stats.lock().map(|s| *s).unwrap_or_default()
    }

    /// Returns the demuxer module name configured for this chain.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns `true` if the worker thread has not finished yet.
    pub fn is_running(&self) -> bool {
        self.thread.as_ref().is_some_and(|h| !h.is_finished())
    }

    /// Closes the input FIFO, signals EOF, and joins the worker thread
    /// (`vlc_demux_chained_Delete`).
    pub fn delete(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.writer.close();
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for VlcDemuxChained {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Worker thread entry point mirroring `vlc_demux_chained_Thread`.
fn demux_chained_thread(
    name: String,
    reader: StreamFifoReader,
    out: Arc<dyn EsOutSink>,
    stats: Arc<Mutex<DemuxChainedStats>>,
    factory: DemuxFactory,
) {
    let mut demux = match factory(&name, DEMUX_CHAINED_DEFAULT_URL, reader, out) {
        Ok(d) => d,
        Err(_) => {
            // `reader` is dropped with the factory error, matching `vlc_stream_Delete(dc->reader)`.
            return;
        }
    };

    // Stream FIFO cannot apply DVB filters.
    // Get all programs and let the E/S output sort them out.
    let _ = demux.control(DemuxQuery::SetGroupAll);

    let mut next_update: VlcTick = 0;

    loop {
        let flags_set = demux.test_and_clear_flags(u32::MAX) != 0;
        let now = vlc_tick_now();
        if flags_set || now >= next_update {
            let newpos = match demux.control(DemuxQuery::GetPosition) {
                Ok(DemuxControlValue::Position(p)) => p,
                _ => 0.0,
            };
            let newlen = match demux.control(DemuxQuery::GetLength) {
                Ok(DemuxControlValue::Tick(l)) => l,
                _ => 0,
            };
            let newtime = match demux.control(DemuxQuery::GetTime) {
                Ok(DemuxControlValue::Tick(t)) => t,
                _ => 0,
            };

            if let Ok(mut guard) = stats.lock() {
                guard.position = newpos;
                guard.length = newlen;
                guard.time = newtime;
            }

            next_update = vlc_tick_now().saturating_add(DEMUX_CHAINED_STATS_INTERVAL);
        }

        if !demux.demux().should_continue() {
            break;
        }
    }
}

/// C-style constructor wrapper matching `vlc_demux_chained_New`.
pub fn vlc_demux_chained_new<F>(
    name: &str,
    out: Arc<dyn EsOutSink>,
    factory: F,
) -> VlcResult<VlcDemuxChained>
where
    F: FnOnce(&str, &str, StreamFifoReader, Arc<dyn EsOutSink>) -> VlcResult<Box<dyn ChainedDemuxer>>
        + Send
        + 'static,
{
    VlcDemuxChained::new(name, out, factory)
}

/// C-style send wrapper matching `vlc_demux_chained_Send`.
pub fn vlc_demux_chained_send(dc: &VlcDemuxChained, block: VlcFrame) -> VlcResult<()> {
    dc.send(block)
}

/// C-style control wrapper matching `vlc_demux_chained_Control`.
pub fn vlc_demux_chained_control(
    dc: &VlcDemuxChained,
    query: DemuxQuery,
) -> VlcResult<DemuxControlValue> {
    dc.control(query)
}

/// C-style destructor wrapper matching `vlc_demux_chained_Delete`.
pub fn vlc_demux_chained_delete(dc: VlcDemuxChained) {
    dc.delete();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    struct MockEsOut {
        frames_received: AtomicUsize,
        group_all_called: AtomicBool,
    }

    impl MockEsOut {
        fn new() -> Self {
            Self {
                frames_received: AtomicUsize::new(0),
                group_all_called: AtomicBool::new(false),
            }
        }
    }

    impl EsOutSink for MockEsOut {
        fn send_frame(&self, _es_id: u32, _frame: VlcFrame) -> VlcResult<()> {
            self.frames_received.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn set_group_all(&self) -> VlcResult<()> {
            self.group_all_called.store(true, Ordering::SeqCst);
            Ok(())
        }
    }

    struct MockChainedDemuxer {
        reader: StreamFifoReader,
        out: Arc<dyn EsOutSink>,
        group_all_seen: Arc<AtomicBool>,
        flags: u32,
        position: f64,
        length: VlcTick,
        time: VlcTick,
        frames_demuxed: usize,
    }

    impl ChainedDemuxer for MockChainedDemuxer {
        fn demux(&mut self) -> DemuxStatus {
            match self.reader.read_frame() {
                Some(frame) => {
                    self.frames_demuxed += 1;
                    self.length = vlc_tick_from_sec(10);
                    self.time = vlc_tick_from_ms((self.frames_demuxed as i64) * 100);
                    self.position = (self.frames_demuxed as f64) * 0.25;
                    self.flags |= INPUT_UPDATE_META;
                    let _ = self.out.send_frame(1, frame);
                    DemuxStatus::Success
                }
                None => DemuxStatus::Eof,
            }
        }

        fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
            match query {
                DemuxQuery::SetGroupAll => {
                    self.group_all_seen.store(true, Ordering::SeqCst);
                    self.out.set_group_all()?;
                    Ok(DemuxControlValue::Unit)
                }
                DemuxQuery::GetPosition => Ok(DemuxControlValue::Position(self.position)),
                DemuxQuery::GetLength => Ok(DemuxControlValue::Tick(self.length)),
                DemuxQuery::GetTime => Ok(DemuxControlValue::Tick(self.time)),
                DemuxQuery::TestAndClearFlags(mask) => {
                    let prev = self.flags & mask;
                    self.flags &= !mask;
                    Ok(DemuxControlValue::Flags(prev))
                }
                DemuxQuery::Other(code) => Err(VlcError::Unsupported(format!("query {code}"))),
            }
        }
    }

    #[test]
    fn test_demux_status_and_constants() {
        assert_eq!(DEMUX_CHAINED_THREAD_NAME, "vlc-demux-chain");
        assert_eq!(DEMUX_CHAINED_DEFAULT_URL, "vlc://nop");
        assert_eq!(DEMUX_CHAINED_STATS_INTERVAL, 250_000);

        assert!(!DemuxStatus::Eof.should_continue());
        assert!(!DemuxStatus::GenericError.should_continue());
        assert!(DemuxStatus::Success.should_continue());
        assert!(DemuxStatus::Buffering.should_continue());
    }

    #[test]
    fn test_stream_fifo_partial_reads_and_eof() {
        let (mut writer, mut reader) = stream_fifo_new();
        writer.queue(VlcFrame::new(vec![1, 2, 3, 4, 5])).unwrap();
        writer.queue(VlcFrame::new(vec![6, 7])).unwrap();
        assert_eq!(reader.queued_bytes(), 7);

        let mut buf = [0u8; 3];
        assert_eq!(reader.read_bytes(&mut buf), 3);
        assert_eq!(buf, [1, 2, 3]);
        assert_eq!(reader.queued_bytes(), 4);

        writer.close();
        assert!(writer.is_closed());
        assert!(matches!(writer.queue(VlcFrame::new(vec![8])), Err(VlcError::Eof)));
        assert!(!reader.is_eof());

        let mut rest = [0u8; 8];
        assert_eq!(reader.read_bytes(&mut rest), 4);
        assert_eq!(&rest[..4], &[4, 5, 6, 7]);
        assert!(reader.is_eof());
        assert_eq!(reader.read_bytes(&mut rest), 0);
        assert!(reader.read_frame().is_none());
    }

    #[test]
    fn test_chained_demux_processes_blocks_and_updates_stats() {
        let out = Arc::new(MockEsOut::new());
        let group_all_seen = Arc::new(AtomicBool::new(false));
        let group_flag = Arc::clone(&group_all_seen);

        let dc = vlc_demux_chained_new("ts", out.clone(), move |name, url, reader, sink| {
            assert_eq!(name, "ts");
            assert_eq!(url, DEMUX_CHAINED_DEFAULT_URL);
            Ok(Box::new(MockChainedDemuxer {
                reader,
                out: sink,
                group_all_seen: group_flag,
                flags: 0,
                position: 0.0,
                length: 0,
                time: 0,
                frames_demuxed: 0,
            }))
        })
        .expect("chained demuxer should spawn");

        vlc_demux_chained_send(&dc, VlcFrame::new(vec![0x47, 0x00, 0x11])).unwrap();
        vlc_demux_chained_send(&dc, VlcFrame::new(vec![0x47, 0x00, 0x22])).unwrap();

        // Wait briefly for the worker thread to drain the two frames and refresh stats.
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if out.frames_received.load(Ordering::SeqCst) == 2
                && dc.stats().time >= vlc_tick_from_ms(200)
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }

        assert!(group_all_seen.load(Ordering::SeqCst));
        assert!(out.group_all_called.load(Ordering::SeqCst));
        assert_eq!(out.frames_received.load(Ordering::SeqCst), 2);

        let pos = match vlc_demux_chained_control(&dc, DemuxQuery::GetPosition).unwrap() {
            DemuxControlValue::Position(p) => p,
            other => panic!("unexpected control value: {other:?}"),
        };
        let len = match vlc_demux_chained_control(&dc, DemuxQuery::GetLength).unwrap() {
            DemuxControlValue::Tick(t) => t,
            other => panic!("unexpected control value: {other:?}"),
        };
        let time = match vlc_demux_chained_control(&dc, DemuxQuery::GetTime).unwrap() {
            DemuxControlValue::Tick(t) => t,
            other => panic!("unexpected control value: {other:?}"),
        };

        assert!((pos - 0.5).abs() < 1e-9);
        assert_eq!(len, vlc_tick_from_sec(10));
        assert_eq!(time, vlc_tick_from_ms(200));

        assert!(matches!(
            vlc_demux_chained_control(&dc, DemuxQuery::SetGroupAll),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            vlc_demux_chained_control(&dc, DemuxQuery::Other(999)),
            Err(VlcError::Unsupported(_))
        ));

        vlc_demux_chained_delete(dc);
    }

    #[test]
    fn test_chained_demux_factory_error_and_empty_name() {
        let out = Arc::new(NullEsOut);
        let invalid = VlcDemuxChained::new("", out.clone(), |_n, _u, _r, _o| {
            Err(VlcError::NotFound("unused".to_owned()))
        });
        assert!(matches!(invalid, Err(VlcError::InvalidArg(_))));

        let dc = VlcDemuxChained::new("missing-demux", out, |_n, _u, _r, _o| {
            Err(VlcError::NotFound("demux module missing".to_owned()))
        })
        .expect("spawn succeeds even when demux_New returns NULL inside worker");

        assert_eq!(dc.name(), "missing-demux");
        dc.delete();
    }
}
