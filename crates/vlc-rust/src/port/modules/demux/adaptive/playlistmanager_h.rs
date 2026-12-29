//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/PlaylistManager.h`.
//!
//! Upstream source: `modules/demux/adaptive/PlaylistManager.h`
//! Copyright (C) 2010 - 2011 Klagenfurt University
//!           (C) 2015 VideoLAN and VLC Authors
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Quarter of a 33-bit MPEG-TS PCR rollover interval in VLC ticks, matching
/// `quarterroll` in `modules/demux/adaptive/Time.hpp`.
const QUARTER_PCR_ROLL: VlcTick = ((0x1_FFFF_FFFF_i64 * 100) / 9) >> 2;

/// Default demux dequeue increment (`DEMUX_INCREMENT = VLC_TICK_FROM_MS(50)`).
pub const DEMUX_INCREMENT: VlcTick = vlc_tick_from_ms(50);

/// Maximum consecutive failed live playlist updates before `needs_update` stops retrying.
pub const MAX_FAILED_PLAYLIST_UPDATES: i32 = 3;

/// Adaptation logic algorithm selector (`adaptive::logic::AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum LogicType {
    #[default]
    Default = 0,
    AlwaysBest = 1,
    AlwaysLowest = 2,
    RateBased = 3,
    FixedRate = 4,
    Predictive = 5,
    NearOptimal = 6,
}

/// Demuxer status returned by stream/manager `dequeue` (`adaptive::AbstractStream::Status`).
///
/// Variant ordering reflects priority (`Buffering > Demuxed > Discontinuity > Eof`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(u8)]
pub enum StreamStatus {
    #[default]
    Eof = 0,
    Discontinuity = 1,
    Demuxed = 2,
    Buffering = 3,
}

/// Buffering progress status (`adaptive::AbstractStream::BufferingStatus`).
///
/// Variant ordering reflects priority (`Lessthanmin > Ongoing > Full > Suspended > End`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(u8)]
pub enum BufferingStatus {
    #[default]
    End = 0,
    Suspended = 1,
    Full = 2,
    Ongoing = 3,
    Lessthanmin = 4,
}

/// Demux step return status (`VLC_DEMUXER_SUCCESS`, `VLC_DEMUXER_EOF`, `VLC_DEMUXER_BUFFERING`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxStepStatus {
    Success,
    Eof,
    Buffering,
}

/// Segment-relative timestamps (`adaptive::SegmentTimes` in `Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SegmentTimes {
    pub demux: VlcTick,
    pub media: VlcTick,
    pub display: VlcTick,
}

impl Default for SegmentTimes {
    fn default() -> Self {
        Self {
            demux: VLC_TICK_INVALID,
            media: VLC_TICK_INVALID,
            display: VLC_TICK_INVALID,
        }
    }
}

impl SegmentTimes {
    pub const fn new(demux: VlcTick, media: VlcTick, display: VlcTick) -> Self {
        Self { demux, media, display }
    }

    pub fn offset_by(&mut self, offset: VlcTick) {
        if offset == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux = self.demux.saturating_add(offset);
        }
        if self.media != VLC_TICK_INVALID {
            self.media = self.media.saturating_add(offset);
        }
        if self.display != VLC_TICK_INVALID {
            self.display = self.display.saturating_add(offset);
        }
    }
}

/// Continuous timeline + segment timestamp pair (`adaptive::Times` in `Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Times {
    pub continuous: VlcTick,
    pub segment: SegmentTimes,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            continuous: VLC_TICK_INVALID,
            segment: SegmentTimes::default(),
        }
    }
}

impl Times {
    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self { continuous, segment }
    }

    pub fn offset_by(&mut self, offset: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(offset);
        }
        self.segment.offset_by(offset);
    }
}

/// Resume / seek position descriptor (`adaptive::AbstractStream::StreamPosition`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct StreamPosition {
    pub times: Times,
    pub number: u64,
    pub pos: f64,
}

impl Default for StreamPosition {
    fn default() -> Self {
        Self {
            times: Times::default(),
            number: u64::MAX,
            pos: -1.0,
        }
    }
}

/// Discontinuity sequence to timestamp synchronization pair (`adaptive::SynchronizationReference`).
pub type SynchronizationReference = (u64, Times);

/// Bounded LRU-like table of synchronization references (`adaptive::SynchronizationReferences`).
#[derive(Debug, Clone, Default)]
pub struct SynchronizationReferences {
    refs: VecDeque<SynchronizationReference>,
}

impl SynchronizationReferences {
    pub fn new() -> Self {
        Self {
            refs: VecDeque::new(),
        }
    }

    pub fn add_reference(&mut self, seq: u64, times: Times) {
        for (existing_seq, existing_times) in &mut self.refs {
            if *existing_seq == seq {
                if times.continuous != VLC_TICK_INVALID
                    && existing_times.continuous != VLC_TICK_INVALID
                    && times.continuous.saturating_sub(existing_times.continuous) > QUARTER_PCR_ROLL
                {
                    *existing_times = times;
                }
                return;
            }
        }
        while self.refs.len() > 10 {
            self.refs.pop_back();
        }
        self.refs.push_front((seq, times));
    }

    pub fn get_reference(&self, seq: u64, _ref_time: VlcTick) -> Option<SynchronizationReference> {
        self.refs.iter().copied().find(|(s, _)| *s == seq)
    }

    pub fn len(&self) -> usize {
        self.refs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.refs.is_empty()
    }
}

/// Synchronization point classification (`PlaylistManager::TimestampSynchronizationPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TimestampSynchronizationPoint {
    #[default]
    RandomAccess,
    Discontinuity,
}

/// Shared demux/buffering timeline state (`PlaylistManager::demux`).
#[derive(Debug, Clone)]
pub struct DemuxState {
    pub pcr_syncpoint: TimestampSynchronizationPoint,
    pub times: Times,
    pub firsttimes: Times,
    pub rebuffering: bool,
}

impl Default for DemuxState {
    fn default() -> Self {
        Self {
            pcr_syncpoint: TimestampSynchronizationPoint::RandomAccess,
            times: Times::default(),
            firsttimes: Times::default(),
            rebuffering: false,
        }
    }
}

/// Cached playback control metrics (`PlaylistManager::cached`).
#[derive(Debug, Clone, PartialEq)]
pub struct CachedControls {
    pub b_live: bool,
    pub i_time: VlcTick,
    pub i_normaltime: VlcTick,
    pub f_position: f64,
    pub playlist_start: VlcTick,
    pub playlist_end: VlcTick,
    pub playlist_length: VlcTick,
    pub lastupdate: i64,
}

impl Default for CachedControls {
    fn default() -> Self {
        Self {
            b_live: false,
            i_time: VLC_TICK_INVALID,
            i_normaltime: VLC_TICK_INVALID,
            f_position: 0.0,
            playlist_start: 0,
            playlist_end: 0,
            playlist_length: 0,
            lastupdate: 0,
        }
    }
}

/// Control queries handled by `PlaylistManager::do_control` / `control_callback`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    CanControlPace,
    CanPause,
    SetPauseState(bool),
    GetTime,
    GetNormalTime,
    GetLength,
    GetPosition,
    SetPosition { pos: f64, accurate: bool },
    SetTime { time: VlcTick, accurate: bool },
    GetPtsDelay,
}

/// Typed responses produced by `PlaylistManager::do_control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ack,
    Bool(bool),
    Tick(VlcTick),
    Length { length: VlcTick, is_live: bool },
    Position(f64),
}

/// Abstraction over a single adaptive elementary stream (`adaptive::AbstractStream`).
pub trait AdaptiveStream: Send {
    fn is_valid(&self) -> bool;
    fn is_disabled(&self) -> bool;
    fn is_selected(&self) -> bool;
    fn es_count(&self) -> usize;
    fn get_min_ahead_time(&self) -> VlcTick;
    fn get_first_times(&self) -> Times;
    fn is_buffering_sufficient(&self, from: Times, minimum: VlcTick) -> bool;
    fn get_buffer_and_status(
        &self,
        deadline: Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
    ) -> (BufferingStatus, VlcTick);
    fn bufferize(
        &mut self,
        deadline: Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
        target_buffering: VlcTick,
        single_active: bool,
    ) -> BufferingStatus;
    fn dequeue(&mut self, deadline: Times) -> (StreamStatus, Times);
    fn reactivate(&mut self, pos: &StreamPosition) -> bool;
    fn set_position(&mut self, pos: &StreamPosition, probe_only: bool) -> bool;
    fn set_live_pause(&mut self, paused: bool);
    fn run_updates(&mut self, force: bool) -> bool;
    fn get_media_playback_times(&self) -> Option<(VlcTick, VlcTick, VlcTick)>;
}

/// Abstraction over a playlist period (`adaptive::playlist::BasePeriod`).
pub trait AdaptivePeriod: Send + Sync {
    fn period_id(&self) -> &str;
}

/// Abstraction over the parsed adaptive playlist (`adaptive::playlist::BasePlaylist`).
pub trait AdaptivePlaylist: Send + Sync {
    fn is_live(&self) -> bool;
    fn needs_updates(&self) -> bool;
    fn min_buffering(&self) -> VlcTick;
    fn max_buffering(&self) -> VlcTick;
    fn set_playback_start(&mut self, timestamp_secs: i64);
    fn current_period_index(&self) -> usize;
    fn period_count(&self) -> usize;
    fn advance_period(&mut self) -> bool;
    fn media_times_window(&self) -> (VlcTick, VlcTick, VlcTick);
}

/// Adaptation logic factory / strategy trait (`adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic: Send + Sync {
    fn logic_type(&self) -> LogicType;
}

/// Buffering policy trait (`adaptive::logic::AbstractBufferingLogic`).
pub trait BufferingLogic: Send + Sync {
    fn get_min_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick;
    fn get_max_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick;
    fn get_stable_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick;
}

/// Default buffering logic matching standard adaptive defaults.
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultBufferingLogic;

impl BufferingLogic for DefaultBufferingLogic {
    fn get_min_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick {
        let min = playlist.min_buffering();
        if min > 0 { min } else { vlc_tick_from_sec(4) }
    }

    fn get_max_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick {
        let max = playlist.max_buffering();
        if max > 0 { max } else { vlc_tick_from_sec(10) }
    }

    fn get_stable_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick {
        let min = self.get_min_buffering(playlist);
        let max = self.get_max_buffering(playlist);
        min + (max.saturating_sub(min)) / 2
    }
}

/// Factory for creating streams when entering a period (`adaptive::AbstractStreamFactory`).
pub trait AdaptiveStreamFactory: Send + Sync {
    fn create_streams_for_period(
        &self,
        period_index: usize,
        sync_refs: &SynchronizationReferences,
    ) -> Vec<Box<dyn AdaptiveStream>>;
}

/// Default adaptation logic wrapper implementing `AdaptationLogic`.
#[derive(Debug, Copy, Clone)]
pub struct BasicAdaptationLogic {
    kind: LogicType,
}

impl BasicAdaptationLogic {
    pub const fn new(kind: LogicType) -> Self {
        Self { kind }
    }
}

impl AdaptationLogic for BasicAdaptationLogic {
    fn logic_type(&self) -> LogicType {
        self.kind
    }
}

#[derive(Debug, Copy, Clone, Default)]
struct ThreadControlState {
    b_thread: bool,
    b_buffering: bool,
    b_canceled: bool,
    pause_start: VlcTick,
}

struct PrioritizedStream {
    status: BufferingStatus,
    demuxed_amount: VlcTick,
    index: usize,
}

/// Pure-Rust port of `adaptive::PlaylistManager` from `modules/demux/adaptive/PlaylistManager.h`.
pub struct PlaylistManager {
    logic_type: LogicType,
    logic: Option<Box<dyn AdaptationLogic>>,
    buffering_logic: Option<Box<dyn BufferingLogic>>,
    playlist: Box<dyn AdaptivePlaylist>,
    stream_factory: Option<Box<dyn AdaptiveStreamFactory>>,
    streams: Vec<Box<dyn AdaptiveStream>>,
    has_current_period: bool,
    b_preparsing: bool,

    demux_lock: Mutex<DemuxState>,
    demux_cond: Condvar,

    next_playlist_update: i64,
    failed_updates: i32,

    cached_lock: Mutex<CachedControls>,
    synchronization_references: SynchronizationReferences,

    thread_lock: Mutex<ThreadControlState>,
    wait_cond: Condvar,
    clock_now_fn: fn() -> VlcTick,
    wall_time_fn: fn() -> i64,
    last_reset_pcr_count: u64,
    last_group_pcr: Option<VlcTick>,
    last_next_display_time: Option<VlcTick>,
}

fn default_clock_now() -> VlcTick {
    VLC_TICK_0
}

fn default_wall_time() -> i64 {
    0
}

impl PlaylistManager {
    /// Construct a new `PlaylistManager` matching `PlaylistManager::PlaylistManager(...)`.
    pub fn new(
        playlist: Box<dyn AdaptivePlaylist>,
        stream_factory: Option<Box<dyn AdaptiveStreamFactory>>,
        logic_type: LogicType,
    ) -> Self {
        let has_period = playlist.period_count() > 0;
        Self {
            logic_type,
            logic: None,
            buffering_logic: None,
            playlist,
            stream_factory,
            streams: Vec::new(),
            has_current_period: has_period,
            b_preparsing: false,
            demux_lock: Mutex::new(DemuxState::default()),
            demux_cond: Condvar::new(),
            next_playlist_update: 0,
            failed_updates: 0,
            cached_lock: Mutex::new(CachedControls::default()),
            synchronization_references: SynchronizationReferences::new(),
            thread_lock: Mutex::new(ThreadControlState::default()),
            wait_cond: Condvar::new(),
            clock_now_fn: default_clock_now,
            wall_time_fn: default_wall_time,
            last_reset_pcr_count: 0,
            last_group_pcr: None,
            last_next_display_time: None,
        }
    }

    /// Override monotonic/wall clocks for deterministic testing.
    pub fn with_clocks(mut self, clock_now: fn() -> VlcTick, wall_time: fn() -> i64) -> Self {
        self.clock_now_fn = clock_now;
        self.wall_time_fn = wall_time;
        self
    }

    /// Attach a custom buffering logic implementation.
    pub fn set_buffering_logic(&mut self, logic: Box<dyn BufferingLogic>) {
        self.buffering_logic = Some(logic);
    }

    /// Push a stream directly (useful when streams are constructed externally).
    pub fn add_stream(&mut self, stream: Box<dyn AdaptiveStream>) {
        self.streams.push(stream);
    }

    /// Initialize manager state and current period (`PlaylistManager::init`).
    pub fn init(&mut self, b_preparsing: bool) -> bool {
        self.b_preparsing = b_preparsing;
        if !self.setup_period() {
            return false;
        }
        let now_secs = (self.wall_time_fn)();
        self.playlist.set_playback_start(now_secs);
        self.next_playlist_update = now_secs;

        if b_preparsing {
            self.preparse_playlist();
        }
        self.update_controls_position();
        true
    }

    /// Start the manager state machine (`PlaylistManager::start`).
    ///
    /// Returns `false` if already started or in preparsing mode.
    pub fn start(&mut self) -> bool {
        {
            let mut state = self.thread_lock.lock().unwrap_or_else(|e| e.into_inner());
            if state.b_thread || self.b_preparsing {
                return false;
            }
            state.b_thread = true;
            state.b_canceled = false;
        }
        self.set_buffering_run_state(true);
        true
    }

    /// Whether the manager has been started (`PlaylistManager::started`).
    pub fn started(&self) -> bool {
        self.thread_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .b_thread
    }

    /// Stop the manager (`PlaylistManager::stop`).
    pub fn stop(&mut self) {
        let mut state = self.thread_lock.lock().unwrap_or_else(|e| e.into_inner());
        if !state.b_thread {
            return;
        }
        state.b_canceled = true;
        state.b_buffering = false;
        state.b_thread = false;
        self.wait_cond.notify_all();
    }

    /// Prioritized multi-stream buffering pass (`PlaylistManager::bufferize`).
    pub fn bufferize(
        &mut self,
        deadline: Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
        target_buffering: VlcTick,
    ) -> BufferingStatus {
        let mut i_return = BufferingStatus::End;

        let mut prioritized: Vec<PrioritizedStream> = self
            .streams
            .iter()
            .enumerate()
            .map(|(index, stream)| {
                let (status, demuxed_amount) =
                    stream.get_buffer_and_status(deadline, min_buffering, max_buffering);
                PrioritizedStream {
                    status,
                    demuxed_amount,
                    index,
                }
            })
            .collect();

        // Highest priority: higher enum value, then lower demuxed amount.
        prioritized.sort_by(|a, b| {
            b.status
                .cmp(&a.status)
                .then_with(|| a.demuxed_amount.cmp(&b.demuxed_amount))
        });

        let single_active = self.get_active_streams_count() <= 1;
        for pst in prioritized {
            let valid = self.streams[pst.index].is_valid();
            if !valid {
                continue;
            }
            let es_count = self.streams[pst.index].es_count();
            if es_count > 0 {
                let disabled = self.streams[pst.index].is_disabled();
                let selected = self.streams[pst.index].is_selected();
                if disabled && (!selected || !self.reactivate_stream_index(pst.index)) {
                    continue;
                }
            }

            let i_ret = self.streams[pst.index].bufferize(
                deadline,
                min_buffering,
                max_buffering,
                target_buffering,
                single_active,
            );
            if i_return != BufferingStatus::Ongoing && i_ret > i_return {
                i_return = i_ret;
            }
            if i_return == BufferingStatus::Lessthanmin {
                break;
            }
        }

        let first_times = self.get_first_times();
        let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
        if demux.times.continuous == VLC_TICK_INVALID
            && (demux.pcr_syncpoint == TimestampSynchronizationPoint::Discontinuity
                || i_return != BufferingStatus::Lessthanmin)
        {
            demux.times = first_times;
        }
        self.demux_cond.notify_all();
        i_return
    }

    /// Dequeue across all streams up to `barrier` (`PlaylistManager::dequeue`).
    pub fn dequeue(&mut self, floor: Times, barrier: &mut Times) -> StreamStatus {
        let mut i_return = StreamStatus::Eof;
        let deadline = *barrier;

        for st in &mut self.streams {
            let (i_ret, pcr) = st.dequeue(deadline);
            if i_ret > i_return {
                i_return = i_ret;
            }
            if pcr.continuous > floor.continuous && barrier.continuous > pcr.continuous {
                *barrier = pcr;
            }
        }

        i_return
    }

    /// Whether live playlist update should be performed (`PlaylistManager::needsUpdate`).
    pub fn needs_update(&self) -> bool {
        self.playlist.needs_updates()
            && self.playlist.is_live()
            && self.failed_updates < MAX_FAILED_PLAYLIST_UPDATES
    }

    /// Refresh playlist and active streams (`PlaylistManager::updatePlaylist`).
    pub fn update_playlist(&mut self) -> bool {
        for st in &mut self.streams {
            st.run_updates(false);
        }
        self.update_controls_position();
        true
    }

    /// Schedule next live playlist update (`PlaylistManager::scheduleNextUpdate`).
    pub fn schedule_next_update(&mut self) {
        // Base implementation intentionally leaves scheduling to subclasses.
    }

    /// Preparse playlist hook (`PlaylistManager::preparsePlaylist`).
    pub fn preparse_playlist(&mut self) {
        // Base implementation intentionally leaves preparsing to subclasses.
    }

    /// Static-style demux callback (`PlaylistManager::demux_callback`).
    pub fn demux_callback(manager: &mut Self) -> DemuxStepStatus {
        if !manager.started() && !manager.start() {
            return DemuxStepStatus::Eof;
        }
        manager.do_demux(DEMUX_INCREMENT)
    }

    /// Static-style control callback (`PlaylistManager::control_callback`).
    pub fn control_callback(
        manager: &mut Self,
        query: DemuxControlQuery,
    ) -> VlcResult<DemuxControlReply> {
        manager.do_control(query)
    }

    /// Handle demuxer control query (`PlaylistManager::doControl`).
    pub fn do_control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanSeek
            | DemuxControlQuery::CanControlPace
            | DemuxControlQuery::CanPause => Ok(DemuxControlReply::Bool(true)),
            DemuxControlQuery::SetPauseState(b_pause) => {
                self.set_buffering_run_state(false);
                if self.playlist.is_live() {
                    let now = (self.clock_now_fn)();
                    {
                        let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
                        demux.times = Times::default();
                        demux.rebuffering = false;
                    }
                    {
                        let mut cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
                        cached.lastupdate = 0;
                    }
                    if b_pause {
                        self.set_live_pause(true);
                        let mut t = self.thread_lock.lock().unwrap_or_else(|e| e.into_inner());
                        t.pause_start = now;
                    } else {
                        self.set_live_pause(false);
                        self.last_reset_pcr_count += 1;
                        self.set_buffering_run_state(true);
                    }
                } else {
                    self.set_buffering_run_state(true);
                }
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::GetTime => {
                let cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
                Ok(DemuxControlReply::Tick(cached.i_time))
            }
            DemuxControlQuery::GetNormalTime => {
                let cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
                if cached.i_normaltime == VLC_TICK_INVALID {
                    return Err(VlcError::Generic(
                        "normal time is currently invalid".to_string(),
                    ));
                }
                Ok(DemuxControlReply::Tick(cached.i_normaltime))
            }
            DemuxControlQuery::GetLength => {
                let cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
                if cached.b_live && cached.playlist_length == 0 {
                    return Err(VlcError::Generic(
                        "live playlist length is unknown".to_string(),
                    ));
                }
                Ok(DemuxControlReply::Length {
                    length: cached.playlist_length,
                    is_live: cached.b_live,
                })
            }
            DemuxControlQuery::GetPosition => {
                let cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
                if cached.b_live && cached.playlist_length == 0 {
                    return Err(VlcError::Generic(
                        "live playlist position is unknown".to_string(),
                    ));
                }
                Ok(DemuxControlReply::Position(cached.f_position))
            }
            DemuxControlQuery::SetPosition { pos, accurate } => {
                self.set_buffering_run_state(false);
                let (playlist_start, playlist_length) = {
                    let cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
                    (cached.playlist_start, cached.playlist_length)
                };
                if playlist_length == 0 {
                    self.set_buffering_run_state(true);
                    return Err(VlcError::Generic(
                        "cannot seek with zero playlist length".to_string(),
                    ));
                }
                let seek_time = playlist_start
                    .saturating_add(((playlist_length as f64) * pos) as VlcTick);
                if !self.set_position(seek_time, pos, accurate) {
                    self.set_buffering_run_state(true);
                    return Err(VlcError::Generic("set_position failed".to_string()));
                }
                self.reset_seek_state();
                self.set_buffering_run_state(true);
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::SetTime { time, accurate } => {
                self.set_buffering_run_state(false);
                if !self.set_position(time, -1.0, accurate) {
                    self.set_buffering_run_state(true);
                    return Err(VlcError::Generic("set_position failed".to_string()));
                }
                self.reset_seek_state();
                self.set_buffering_run_state(true);
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::GetPtsDelay => Ok(DemuxControlReply::Tick(vlc_tick_from_sec(1))),
        }
    }

    fn reset_seek_state(&self) {
        {
            let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
            demux.pcr_syncpoint = TimestampSynchronizationPoint::RandomAccess;
            demux.times = Times::default();
            demux.firsttimes = Times::default();
            demux.rebuffering = false;
        }
        let mut cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
        cached.lastupdate = 0;
        cached.i_normaltime = VLC_TICK_INVALID;
        cached.i_time = VLC_TICK_INVALID;
    }

    /// Execute one demux tick (`PlaylistManager::doDemux`).
    pub fn do_demux(&mut self, increment: VlcTick) -> DemuxStepStatus {
        let (floor, rebuffering) = {
            let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
            if demux.times.continuous == VLC_TICK_INVALID {
                let mut b_dead = true;
                let mut b_all_disabled = true;
                for st in &self.streams {
                    b_dead &= !st.is_valid();
                    b_all_disabled &= st.is_disabled();
                }
                return if b_dead || b_all_disabled {
                    DemuxStepStatus::Eof
                } else {
                    DemuxStepStatus::Success
                };
            }

            let floor = demux.times;
            let rebuffering = demux.rebuffering;
            if rebuffering {
                let minimum = self
                    .buffering_logic
                    .as_ref()
                    .map(|bl| bl.get_min_buffering(self.playlist.as_ref()))
                    .unwrap_or_else(|| DefaultBufferingLogic.get_min_buffering(self.playlist.as_ref()));
                if !self.is_buffering_sufficient(floor, minimum) {
                    return DemuxStepStatus::Buffering;
                }
                demux.rebuffering = false;
            }
            (floor, rebuffering)
        };
        let _ = rebuffering;

        let mut barrier = floor;
        barrier.offset_by(increment);

        let status = self.dequeue(floor, &mut barrier);

        {
            let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
            if demux.firsttimes.continuous == VLC_TICK_INVALID
                && barrier.continuous != VLC_TICK_INVALID
            {
                demux.firsttimes = barrier;
            }
        }

        self.update_controls_position();

        match status {
            StreamStatus::Eof => {
                if self.has_current_period {
                    self.set_buffering_run_state(false);
                    if !self.playlist.advance_period() {
                        self.has_current_period = false;
                        return DemuxStepStatus::Eof;
                    }
                    self.unset_period();
                    if !self.setup_period() {
                        return DemuxStepStatus::Eof;
                    }
                    {
                        let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
                        demux.times = Times::default();
                        demux.firsttimes = Times::default();
                        demux.rebuffering = false;
                    }
                    self.last_reset_pcr_count += 1;
                    self.set_buffering_run_state(true);
                }
            }
            StreamStatus::Buffering => {
                let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
                demux.rebuffering = true;
                return DemuxStepStatus::Buffering;
            }
            StreamStatus::Discontinuity => {
                let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
                demux.times = Times::default();
                demux.firsttimes = Times::default();
                demux.rebuffering = false;
                demux.pcr_syncpoint = TimestampSynchronizationPoint::Discontinuity;
                self.last_reset_pcr_count += 1;
            }
            StreamStatus::Demuxed => {
                let mut demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
                if demux.times.continuous != VLC_TICK_INVALID
                    && barrier.continuous != demux.times.continuous
                {
                    demux.times = barrier;
                    let pcr = VLC_TICK_0
                        + 0_i64.max(demux.times.continuous.saturating_sub(vlc_tick_from_ms(100)));
                    self.last_group_pcr = Some(pcr);
                }
            }
        }

        DemuxStepStatus::Success
    }

    /// Propagate live pause state to all valid active streams (`PlaylistManager::setLivePause`).
    pub fn set_live_pause(&mut self, paused: bool) {
        if !self.started() {
            return;
        }
        for st in &mut self.streams {
            if st.is_valid() && !st.is_disabled() {
                st.set_live_pause(paused);
            }
        }
    }

    /// Seek active streams to `mediatime` / normalized `pos` (`PlaylistManager::setPosition`).
    pub fn set_position(&mut self, mediatime: VlcTick, pos: f64, accurate: bool) -> bool {
        let mut ret = true;
        let mut has_valid_stream = false;
        let mut streampos = StreamPosition {
            times: self
                .demux_lock
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .firsttimes,
            number: u64::MAX,
            pos,
        };

        if streampos.times.continuous != VLC_TICK_INVALID {
            let offset = mediatime.saturating_sub(streampos.times.segment.media);
            streampos.times.offset_by(offset);
        } else {
            streampos.times.segment.media = mediatime;
        }

        for real in 0..2 {
            let probe_only = real == 0;
            for st in &mut self.streams {
                if st.is_valid() && !st.is_disabled() {
                    has_valid_stream = true;
                    ret &= st.set_position(&streampos, probe_only);
                }
            }
            if !ret {
                break;
            }
        }

        if !has_valid_stream {
            ret = false;
        }
        if accurate && ret && streampos.times.continuous >= VLC_TICK_0 {
            self.last_next_display_time = Some(streampos.times.continuous);
        }
        ret
    }

    /// Current resume position (`PlaylistManager::getResumePosition`).
    pub fn get_resume_position(&self) -> StreamPosition {
        let demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
        StreamPosition {
            times: demux.times,
            ..StreamPosition::default()
        }
    }

    /// Earliest valid continuous timestamp across all streams (`PlaylistManager::getFirstTimes`).
    pub fn get_first_times(&self) -> Times {
        let mut mindts = Times::default();
        for stream in &self.streams {
            let dts = stream.get_first_times();
            if mindts.continuous == VLC_TICK_INVALID {
                mindts = dts;
            } else if dts.continuous != VLC_TICK_INVALID && dts.continuous < mindts.continuous {
                mindts = dts;
            }
        }
        mindts
    }

    /// Count of valid non-disabled streams (`PlaylistManager::getActiveStreamsCount`).
    pub fn get_active_streams_count(&self) -> usize {
        self.streams
            .iter()
            .filter(|st| st.is_valid() && !st.is_disabled())
            .count()
    }

    /// Snapshot `demux.firsttimes` (if `first == true`) or `demux.times` (`PlaylistManager::getTimes`).
    pub fn get_times(&self, first: bool) -> Times {
        let demux = self.demux_lock.lock().unwrap_or_else(|e| e.into_inner());
        if first { demux.firsttimes } else { demux.times }
    }

    /// Minimum ahead buffer duration across selected valid active streams (`PlaylistManager::getMinAheadTime`).
    pub fn get_min_ahead_time(&self) -> VlcTick {
        let mut minbuffer: VlcTick = 0;
        for st in &self.streams {
            if st.is_valid() && !st.is_disabled() && st.is_selected() {
                let m = st.get_min_ahead_time();
                if m > 0 && (m < minbuffer || minbuffer == 0) {
                    minbuffer = m;
                }
            }
        }
        minbuffer
    }

    /// Whether all selected streams meet minimum buffering threshold (`PlaylistManager::isBufferingSufficient`).
    pub fn is_buffering_sufficient(&self, from: Times, minimum: VlcTick) -> bool {
        self.streams
            .iter()
            .all(|st| !st.is_selected() || st.is_buffering_sufficient(from, minimum))
    }

    /// Reactivate a stream at the current resume position (`PlaylistManager::reactivateStream`).
    pub fn reactivate_stream(&mut self, stream: &mut dyn AdaptiveStream) -> bool {
        let pos = self.get_resume_position();
        stream.reactivate(&pos)
    }

    fn reactivate_stream_index(&mut self, index: usize) -> bool {
        let pos = self.get_resume_position();
        self.streams[index].reactivate(&pos)
    }

    /// Initialize logic, buffering logic, and period streams (`PlaylistManager::setupPeriod`).
    pub fn setup_period(&mut self) -> bool {
        if !self.has_current_period {
            return false;
        }
        if self.logic.is_none() {
            self.logic = Some(self.create_logic(self.logic_type));
        }
        if self.buffering_logic.is_none() {
            self.buffering_logic = Some(self.create_buffering_logic());
        }
        if let Some(factory) = &self.stream_factory {
            let period_idx = self.playlist.current_period_index();
            self.streams =
                factory.create_streams_for_period(period_idx, &self.synchronization_references);
        }
        true
    }

    /// Tear down streams for the current period (`PlaylistManager::unsetPeriod`).
    pub fn unset_period(&mut self) {
        self.streams.clear();
    }

    /// Recompute cached playback time, position, and playlist bounds (`PlaylistManager::updateControlsPosition`).
    pub fn update_controls_position(&mut self) {
        let (start, end, length) = self.playlist.media_times_window();
        let is_live = self.playlist.is_live();

        let mut media_time = VLC_TICK_INVALID;
        let mut normal_time = VLC_TICK_INVALID;
        for st in &self.streams {
            if st.is_valid() && !st.is_disabled() {
                if let Some((m, _d, n)) = st.get_media_playback_times() {
                    media_time = m;
                    normal_time = n;
                    break;
                }
            }
        }

        let mut cached = self.cached_lock.lock().unwrap_or_else(|e| e.into_inner());
        cached.b_live = is_live;
        cached.playlist_start = start;
        cached.playlist_end = end;
        cached.playlist_length = length;
        cached.i_time = media_time;
        cached.i_normaltime = normal_time;
        cached.f_position = if length > 0 && media_time != VLC_TICK_INVALID {
            ((media_time.saturating_sub(start)) as f64 / length as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        cached.lastupdate = (self.wall_time_fn)();
    }

    /// Local adaptation logic factory (`PlaylistManager::createLogic`).
    pub fn create_logic(&self, kind: LogicType) -> Box<dyn AdaptationLogic> {
        Box::new(BasicAdaptationLogic::new(kind))
    }

    /// Local buffering logic factory (`PlaylistManager::createBufferingLogic`).
    pub fn create_buffering_logic(&self) -> Box<dyn BufferingLogic> {
        Box::new(DefaultBufferingLogic)
    }

    /// Update buffering thread run state (`PlaylistManager::setBufferingRunState`).
    pub fn set_buffering_run_state(&self, running: bool) {
        let mut state = self.thread_lock.lock().unwrap_or_else(|e| e.into_inner());
        state.b_buffering = running;
        self.wait_cond.notify_all();
    }

    /// Query whether buffering is currently enabled.
    pub fn is_buffering_running(&self) -> bool {
        self.thread_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .b_buffering
    }

    /// Query whether the manager has been canceled.
    pub fn is_canceled(&self) -> bool {
        self.thread_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .b_canceled
    }

    /// Read current cached control values snapshot.
    pub fn cached_controls(&self) -> CachedControls {
        self.cached_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Read current demux state snapshot.
    pub fn demux_state(&self) -> DemuxState {
        self.demux_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Access synchronization references table.
    pub fn synchronization_references(&self) -> &SynchronizationReferences {
        &self.synchronization_references
    }

    /// Mutably access synchronization references table.
    pub fn synchronization_references_mut(&mut self) -> &mut SynchronizationReferences {
        &mut self.synchronization_references
    }

    /// Configured adaptation logic type.
    pub fn logic_type(&self) -> LogicType {
        self.logic_type
    }

    /// Record a failed live playlist update (`failedupdates`).
    pub fn record_failed_update(&mut self) {
        self.failed_updates = self.failed_updates.saturating_add(1);
    }

    /// Reset failed update counter on successful refresh.
    pub fn clear_failed_updates(&mut self) {
        self.failed_updates = 0;
    }

    /// Scheduled next update timestamp in seconds.
    pub fn next_playlist_update(&self) -> i64 {
        self.next_playlist_update
    }

    /// Last group PCR emitted during `Demuxed` processing.
    pub fn last_group_pcr(&self) -> Option<VlcTick> {
        self.last_group_pcr
    }

    /// Number of PCR resets triggered across discontinuities/period transitions.
    pub fn reset_pcr_count(&self) -> u64 {
        self.last_reset_pcr_count
    }

    /// Next display time emitted on accurate seek.
    pub fn last_next_display_time(&self) -> Option<VlcTick> {
        self.last_next_display_time
    }
}

/// Shared thread-safe handle wrapper for `PlaylistManager`.
pub type SharedPlaylistManager = Arc<Mutex<PlaylistManager>>;

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPlaylist {
        live: bool,
        needs_upd: bool,
        periods: usize,
        current: usize,
        start: VlcTick,
        end: VlcTick,
        playback_start: i64,
    }

    impl AdaptivePlaylist for MockPlaylist {
        fn is_live(&self) -> bool {
            self.live
        }
        fn needs_updates(&self) -> bool {
            self.needs_upd
        }
        fn min_buffering(&self) -> VlcTick {
            vlc_tick_from_sec(2)
        }
        fn max_buffering(&self) -> VlcTick {
            vlc_tick_from_sec(8)
        }
        fn set_playback_start(&mut self, ts: i64) {
            self.playback_start = ts;
        }
        fn current_period_index(&self) -> usize {
            self.current
        }
        fn period_count(&self) -> usize {
            self.periods
        }
        fn advance_period(&mut self) -> bool {
            if self.current + 1 < self.periods {
                self.current += 1;
                true
            } else {
                false
            }
        }
        fn media_times_window(&self) -> (VlcTick, VlcTick, VlcTick) {
            (self.start, self.end, self.end.saturating_sub(self.start))
        }
    }

    struct MockStream {
        valid: bool,
        disabled: bool,
        selected: bool,
        first_times: Times,
        ahead: VlcTick,
        buf_status: BufferingStatus,
        dequeue_status: StreamStatus,
        dequeue_step: VlcTick,
        live_paused: bool,
        last_seek: Option<StreamPosition>,
        media_time: VlcTick,
    }

    impl AdaptiveStream for MockStream {
        fn is_valid(&self) -> bool {
            self.valid
        }
        fn is_disabled(&self) -> bool {
            self.disabled
        }
        fn is_selected(&self) -> bool {
            self.selected
        }
        fn es_count(&self) -> usize {
            1
        }
        fn get_min_ahead_time(&self) -> VlcTick {
            self.ahead
        }
        fn get_first_times(&self) -> Times {
            self.first_times
        }
        fn is_buffering_sufficient(&self, _from: Times, minimum: VlcTick) -> bool {
            self.ahead >= minimum
        }
        fn get_buffer_and_status(
            &self,
            _deadline: Times,
            _min: VlcTick,
            _max: VlcTick,
        ) -> (BufferingStatus, VlcTick) {
            (self.buf_status, self.ahead)
        }
        fn bufferize(
            &mut self,
            _deadline: Times,
            _min: VlcTick,
            _max: VlcTick,
            _target: VlcTick,
            _single: bool,
        ) -> BufferingStatus {
            self.buf_status
        }
        fn dequeue(&mut self, deadline: Times) -> (StreamStatus, Times) {
            let mut out = self.first_times;
            if out.continuous == VLC_TICK_INVALID {
                out.continuous = VLC_TICK_0;
            }
            let target = out.continuous.saturating_add(self.dequeue_step);
            out.continuous = target.min(deadline.continuous);
            (self.dequeue_status, out)
        }
        fn reactivate(&mut self, _pos: &StreamPosition) -> bool {
            self.disabled = false;
            true
        }
        fn set_position(&mut self, pos: &StreamPosition, probe_only: bool) -> bool {
            if !probe_only {
                self.last_seek = Some(*pos);
            }
            true
        }
        fn set_live_pause(&mut self, paused: bool) {
            self.live_paused = paused;
        }
        fn run_updates(&mut self, _force: bool) -> bool {
            true
        }
        fn get_media_playback_times(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
            Some((self.media_time, self.media_time, self.media_time))
        }
    }

    fn make_stream(first_cont: VlcTick, ahead: VlcTick, buf_status: BufferingStatus) -> MockStream {
        MockStream {
            valid: true,
            disabled: false,
            selected: true,
            first_times: Times::new(
                SegmentTimes::new(first_cont, first_cont, first_cont),
                first_cont,
            ),
            ahead,
            buf_status,
            dequeue_status: StreamStatus::Demuxed,
            dequeue_step: vlc_tick_from_ms(25),
            live_paused: false,
            last_seek: None,
            media_time: first_cont,
        }
    }

    #[test]
    fn times_and_sync_references_roundtrip() {
        let mut t = Times::new(SegmentTimes::new(1_000, 2_000, VLC_TICK_INVALID), 5_000);
        t.offset_by(500);
        assert_eq!(t.continuous, 5_500);
        assert_eq!(t.segment.demux, 1_500);
        assert_eq!(t.segment.media, 2_500);
        assert_eq!(t.segment.display, VLC_TICK_INVALID);

        let mut refs = SynchronizationReferences::new();
        for seq in 0..14u64 {
            refs.add_reference(seq, Times::new(SegmentTimes::default(), 100 + seq as i64));
        }
        assert_eq!(refs.len(), 11);
        assert!(refs.get_reference(13, 0).is_some());
        assert!(refs.get_reference(0, 0).is_none());
    }

    #[test]
    fn lifecycle_buffering_and_demux_progression() {
        let pl = Box::new(MockPlaylist {
            live: false,
            needs_upd: false,
            periods: 1,
            current: 0,
            start: VLC_TICK_0,
            end: vlc_tick_from_sec(20),
            playback_start: 0,
        });
        let mut mgr = PlaylistManager::new(pl, None, LogicType::RateBased);
        mgr.add_stream(Box::new(make_stream(
            vlc_tick_from_sec(2),
            vlc_tick_from_sec(5),
            BufferingStatus::Full,
        )));
        mgr.add_stream(Box::new(make_stream(
            vlc_tick_from_sec(1),
            vlc_tick_from_sec(3),
            BufferingStatus::Ongoing,
        )));

        assert!(mgr.init(false));
        assert!(!mgr.started());
        assert!(mgr.start());
        assert!(mgr.started());
        assert!(mgr.is_buffering_running());

        assert_eq!(mgr.get_active_streams_count(), 2);
        assert_eq!(mgr.get_min_ahead_time(), vlc_tick_from_sec(3));

        let status = mgr.bufferize(
            Times::default(),
            vlc_tick_from_sec(2),
            vlc_tick_from_sec(8),
            vlc_tick_from_sec(5),
        );
        assert_eq!(status, BufferingStatus::Ongoing);
        assert_eq!(mgr.get_times(false).continuous, vlc_tick_from_sec(1));

        let step = PlaylistManager::demux_callback(&mut mgr);
        assert_eq!(step, DemuxStepStatus::Success);
        assert_eq!(mgr.get_times(false).continuous, vlc_tick_from_sec(1) + vlc_tick_from_ms(25));
        assert!(mgr.last_group_pcr().is_some());

        mgr.stop();
        assert!(!mgr.started());
        assert!(mgr.is_canceled());
    }

    #[test]
    fn controls_seek_and_live_update_limits() {
        let pl = Box::new(MockPlaylist {
            live: true,
            needs_upd: true,
            periods: 1,
            current: 0,
            start: VLC_TICK_0,
            end: vlc_tick_from_sec(100) + VLC_TICK_0,
            playback_start: 0,
        });
        let mut mgr = PlaylistManager::new(pl, None, LogicType::Default);
        mgr.add_stream(Box::new(make_stream(
            vlc_tick_from_sec(10),
            vlc_tick_from_sec(4),
            BufferingStatus::Full,
        )));
        assert!(mgr.init(false));
        assert!(mgr.start());

        assert!(mgr.needs_update());
        mgr.record_failed_update();
        mgr.record_failed_update();
        mgr.record_failed_update();
        assert!(!mgr.needs_update());
        mgr.clear_failed_updates();
        assert!(mgr.needs_update());

        let len = PlaylistManager::control_callback(&mut mgr, DemuxControlQuery::GetLength)
            .expect("length query succeeds");
        assert_eq!(
            len,
            DemuxControlReply::Length {
                length: vlc_tick_from_sec(100),
                is_live: true
            }
        );

        let _ = mgr.bufferize(
            Times::default(),
            vlc_tick_from_sec(2),
            vlc_tick_from_sec(8),
            vlc_tick_from_sec(5),
        );
        assert_eq!(
            PlaylistManager::demux_callback(&mut mgr),
            DemuxStepStatus::Success
        );

        let seek = PlaylistManager::control_callback(
            &mut mgr,
            DemuxControlQuery::SetPosition {
                pos: 0.5,
                accurate: true,
            },
        );
        assert_eq!(seek, Ok(DemuxControlReply::Ack));
        assert!(mgr.last_next_display_time().is_some());
        assert!(PlaylistManager::control_callback(&mut mgr, DemuxControlQuery::GetNormalTime).is_err());
    }
}
