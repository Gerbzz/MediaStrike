//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/PlaylistManager.cpp`
//! (and its matching header declarations in `modules/demux/adaptive/PlaylistManager.h`).
//!
//! Copyright © 2010 - 2011 Klagenfurt University
//!           © 2015 VideoLAN and VLC Authors
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use crate::prelude::*;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Default demux advance increment (`DEMUX_INCREMENT = VLC_TICK_FROM_MS(50)`).
pub const DEMUX_INCREMENT: VlcTick = vlc_tick_from_ms(50);

/// Maximum consecutive failed live playlist updates before `needs_update` stops retrying.
pub const MAX_FAILED_PLAYLIST_UPDATES: i32 = 3;

/// PCR lead offset subtracted from continuous demux time (`VLC_TICK_FROM_MS(100)`).
pub const PCR_DISCONTINUITY_OFFSET: VlcTick = vlc_tick_from_ms(100);

/// Default buffering condition wait interval in milliseconds (`50 ms`).
pub const BUFFERING_WAIT_MS: u64 = 50;

/// Manager loop sleep intervals for buffering states.
pub const WAIT_ONGOING_MS: i64 = 10;
pub const WAIT_FULL_MS: i64 = 100;
pub const WAIT_END_SEC: i64 = 1;
pub const WAIT_SUSPENDED_MS: i64 = 250;

/// Default `DEMUX_GET_PTS_DELAY` return value (`1 s`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_sec(1);

/// Multiplier converting `adaptive-bw` (KiB/s-like VLC option) to bits/sec (`* 8192`).
pub const FIXED_RATE_BW_MULTIPLIER: usize = 8192;

/// Thread name set by `PlaylistManager::managerThread`.
pub const ADAPTIVE_MANAGER_THREAD_NAME: &str = "vlc-adapt-mngr";

/// Monotonic tick helper equivalent to `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO);
    let secs = i64::try_from(now.as_secs()).unwrap_or(i64::MAX / CLOCK_FREQ);
    VLC_TICK_0
        .saturating_add(secs.saturating_mul(CLOCK_FREQ))
        .saturating_add(i64::from(now.subsec_micros()))
}

/// Current Unix timestamp in whole seconds equivalent to `time(nullptr)`.
pub fn unix_time_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Segment-local timestamps (`adaptive::SegmentTimes`).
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
        Self {
            demux,
            media,
            display,
        }
    }

    pub fn offset_by(&mut self, v: VlcTick) {
        if v == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux += v;
        }
        if self.media != VLC_TICK_INVALID {
            self.media += v;
        }
        if self.display != VLC_TICK_INVALID {
            self.display += v;
        }
    }
}

/// Continuous + segment timestamp pair (`adaptive::Times`).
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
        Self {
            continuous,
            segment,
        }
    }

    pub fn offset_by(&mut self, v: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous += v;
        }
        self.segment.offset_by(v);
    }
}

/// Stream seek/resume position (`AbstractStream::StreamPosition`).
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
            number: 0,
            pos: 0.0,
        }
    }
}

/// Timestamp synchronization reference entry (`SynchronizationReference`).
pub type SynchronizationReference = (u64, Times);

/// Quarter-roll threshold for updating stale synchronization references.
const QUARTER_ROLL_TICKS: VlcTick = ((0x1FFF_FFFF_i64) * 100 / 9) >> 2;

/// Bounded FIFO/LRU-like table of synchronization references (`SynchronizationReferences`).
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
                if times.continuous - existing_times.continuous > QUARTER_ROLL_TICKS {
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

    pub fn get_reference(&self, seq: u64, _timeline: VlcTick) -> Option<SynchronizationReference> {
        self.refs.iter().find(|(s, _)| *s == seq).copied()
    }
}

/// Stream demux status (`AbstractStream::Status`), ordered by priority.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum StreamStatus {
    Eof = 0,
    Discontinuity = 1,
    Demuxed = 2,
    Buffering = 3,
}

/// Stream buffering status (`AbstractStream::BufferingStatus`), ordered by priority.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum BufferingStatus {
    End = 0,
    Suspended = 1,
    Full = 2,
    Ongoing = 3,
    Lessthanmin = 4,
}

/// Return codes from `do_demux` / `demux_callback` (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxerStatus {
    Eof = 0,
    Success = 1,
    Buffering = 2,
}

/// Adaptation logic selection (`AbstractAdaptationLogic::LogicType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// Demux PCR synchronization point (`PlaylistManager::TimestampSynchronizationPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TimestampSynchronizationPoint {
    #[default]
    RandomAccess,
    Discontinuity,
}

/// ES output control events emitted by `PlaylistManager`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum EsOutControl {
    ResetPcr,
    SetGroupPcr { group: i32, pcr: VlcTick },
    SetNextDisplayTime(VlcTick),
}

/// Sink receiving ES output control commands and diagnostic messages.
pub trait DemuxOutputSink: Send + Sync {
    fn es_out_control(&self, ctrl: EsOutControl);
    fn log_warn(&self, msg: &str);
    fn log_dbg(&self, msg: &str);
}

/// No-op / recording default sink for standalone or test usage.
#[derive(Debug, Default)]
pub struct RecordingDemuxOutput {
    pub controls: Mutex<Vec<EsOutControl>>,
    pub warnings: Mutex<Vec<String>>,
    pub debugs: Mutex<Vec<String>>,
}

impl RecordingDemuxOutput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn take_controls(&self) -> Vec<EsOutControl> {
        let mut guard = self.controls.lock().expect("controls lock poisoned");
        std::mem::take(&mut *guard)
    }
}

impl DemuxOutputSink for RecordingDemuxOutput {
    fn es_out_control(&self, ctrl: EsOutControl) {
        self.controls.lock().expect("controls lock poisoned").push(ctrl);
    }

    fn log_warn(&self, msg: &str) {
        self.warnings
            .lock()
            .expect("warnings lock poisoned")
            .push(msg.to_owned());
    }

    fn log_dbg(&self, msg: &str) {
        self.debugs
            .lock()
            .expect("debugs lock poisoned")
            .push(msg.to_owned());
    }
}

/// Inherited VLC configuration parameters read by `createLogic` and `createBufferingLogic`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveConfig {
    /// `"adaptive-bw"` (multiplied by 8192 to compute bits/sec).
    pub adaptive_bw: usize,
    /// `"adaptive-maxwidth"`.
    pub adaptive_max_width: i32,
    /// `"adaptive-maxheight"`.
    pub adaptive_max_height: i32,
    /// `"preferred-resolution"` (used when `adaptive_max_height == 0`).
    pub preferred_resolution: i32,
    /// `"adaptive-livedelay"` in milliseconds (0 = unset).
    pub adaptive_live_delay_ms: u32,
    /// `"adaptive-maxbuffer"` in milliseconds (0 = unset).
    pub adaptive_max_buffer_ms: u32,
}

impl Default for AdaptiveConfig {
    fn default() -> Self {
        Self {
            adaptive_bw: 0,
            adaptive_max_width: 0,
            adaptive_max_height: 0,
            preferred_resolution: -1,
            adaptive_live_delay_ms: 0,
            adaptive_max_buffer_ms: 0,
        }
    }
}

/// Adaptation logic configuration state (`AbstractAdaptationLogic`).
pub trait AdaptationLogic: Send + Sync {
    fn logic_type(&self) -> LogicType;
    fn fixed_rate_bps(&self) -> Option<usize> {
        None
    }
    fn uses_download_rate_observer(&self) -> bool {
        false
    }
    fn set_max_device_resolution(&mut self, max_width: i32, max_height: i32);
    fn max_device_resolution(&self) -> (i32, i32);
}

/// Standard adaptation logic implementation created by `PlaylistManager::create_logic`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandardAdaptationLogic {
    pub kind: LogicType,
    pub max_width: i32,
    pub max_height: i32,
    pub fixed_bps: Option<usize>,
    pub download_rate_observer_registered: bool,
}

impl StandardAdaptationLogic {
    pub fn new(kind: LogicType, fixed_bps: Option<usize>, observe_rate: bool) -> Self {
        Self {
            kind,
            max_width: 0,
            max_height: 0,
            fixed_bps,
            download_rate_observer_registered: observe_rate,
        }
    }
}

impl AdaptationLogic for StandardAdaptationLogic {
    fn logic_type(&self) -> LogicType {
        self.kind
    }

    fn fixed_rate_bps(&self) -> Option<usize> {
        self.fixed_bps
    }

    fn uses_download_rate_observer(&self) -> bool {
        self.download_rate_observer_registered
    }

    fn set_max_device_resolution(&mut self, max_width: i32, max_height: i32) {
        self.max_width = max_width;
        self.max_height = max_height;
    }

    fn max_device_resolution(&self) -> (i32, i32) {
        (self.max_width, self.max_height)
    }
}

/// Buffering thresholds logic (`AbstractBufferingLogic` / `DefaultBufferingLogic`).
pub trait BufferingLogic: Send + Sync {
    fn get_min_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick;
    fn get_max_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick;
    fn get_stable_buffering(&self, playlist: &dyn AdaptivePlaylist) -> VlcTick;
    fn set_user_live_delay(&mut self, delay: VlcTick);
    fn set_user_max_buffering(&mut self, max_buf: VlcTick);
    fn user_live_delay(&self) -> VlcTick;
    fn user_max_buffering(&self) -> VlcTick;
}

/// Default buffering logic matching `DefaultBufferingLogic`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultBufferingLogic {
    pub min_buffering: VlcTick,
    pub max_buffering: VlcTick,
    pub stable_buffering: VlcTick,
    pub user_live_delay: VlcTick,
    pub user_max_buffering: VlcTick,
}

impl Default for DefaultBufferingLogic {
    fn default() -> Self {
        Self {
            min_buffering: vlc_tick_from_sec(2),
            max_buffering: vlc_tick_from_sec(30),
            stable_buffering: vlc_tick_from_sec(6),
            user_live_delay: VLC_TICK_INVALID,
            user_max_buffering: VLC_TICK_INVALID,
        }
    }
}

impl BufferingLogic for DefaultBufferingLogic {
    fn get_min_buffering(&self, _playlist: &dyn AdaptivePlaylist) -> VlcTick {
        self.min_buffering
    }

    fn get_max_buffering(&self, _playlist: &dyn AdaptivePlaylist) -> VlcTick {
        if self.user_max_buffering != VLC_TICK_INVALID {
            self.user_max_buffering
        } else {
            self.max_buffering
        }
    }

    fn get_stable_buffering(&self, _playlist: &dyn AdaptivePlaylist) -> VlcTick {
        self.stable_buffering
    }

    fn set_user_live_delay(&mut self, delay: VlcTick) {
        self.user_live_delay = delay;
    }

    fn set_user_max_buffering(&mut self, max_buf: VlcTick) {
        self.user_max_buffering = max_buf;
    }

    fn user_live_delay(&self) -> VlcTick {
        self.user_live_delay
    }

    fn user_max_buffering(&self) -> VlcTick {
        self.user_max_buffering
    }
}

/// Descriptor for an adaptation set within a period (`BaseAdaptationSet`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AdaptationSetDescriptor {
    pub id: String,
    pub stream_format: String,
    pub language: String,
    pub description: String,
}

/// Period abstraction (`BasePeriod`).
pub trait AdaptivePeriod: Send + Sync {
    fn id(&self) -> &str;
    fn adaptation_sets(&self) -> &[AdaptationSetDescriptor];
}

/// Simple period descriptor implementation.
#[derive(Debug, Clone, Default)]
pub struct PeriodDescriptor {
    pub id: String,
    pub sets: Vec<AdaptationSetDescriptor>,
}

impl AdaptivePeriod for PeriodDescriptor {
    fn id(&self) -> &str {
        &self.id
    }

    fn adaptation_sets(&self) -> &[AdaptationSetDescriptor] {
        &self.sets
    }
}

/// Playlist abstraction (`BasePlaylist`).
pub trait AdaptivePlaylist: Send + Sync {
    fn first_period(&self) -> Option<Box<dyn AdaptivePeriod>>;
    fn next_period(&self, current: &dyn AdaptivePeriod) -> Option<Box<dyn AdaptivePeriod>>;
    fn needs_updates(&self) -> bool;
    fn is_live(&self) -> bool;
    fn duration(&self) -> VlcTick;
    fn set_playback_start(&mut self, epoch_sec: i64);
    fn playback_start(&self) -> i64;
}

/// Stream abstraction (`AbstractStream`).
pub trait AdaptiveStream: Send + Sync {
    fn set_language(&mut self, lang: &str);
    fn set_description(&mut self, desc: &str);
    fn get_min_ahead_time(&self) -> VlcTick;
    fn get_first_times(&self) -> Times;
    fn es_count(&self) -> usize;
    fn is_selected(&self) -> bool;
    fn is_disabled(&self) -> bool;
    fn is_valid(&self) -> bool;
    fn set_live_pause(&mut self, paused: bool);
    fn get_buffer_and_status(
        &mut self,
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
        last_active: bool,
    ) -> BufferingStatus;
    fn is_buffering_sufficient(&self, from: Times, minimum: VlcTick) -> bool;
    fn dequeue(&mut self, deadline: Times) -> (StreamStatus, Times);
    fn reactivate(&mut self, pos: StreamPosition) -> bool;
    fn set_position(&mut self, pos: StreamPosition, probe: bool) -> bool;
    /// Returns `(start, end, length)` when media playback times are available.
    fn get_media_playback_times(&self) -> Option<(VlcTick, VlcTick, VlcTick)>;
    fn run_updates(&mut self, force: bool) -> bool;
}

/// Factory creating stream instances for adaptation sets (`AbstractStreamFactory`).
pub trait AdaptiveStreamFactory: Send + Sync {
    fn create(&self, set: &AdaptationSetDescriptor) -> Option<Box<dyn AdaptiveStream>>;
}

/// Prioritized stream tuple used in `PlaylistManager::bufferize`.
struct PrioritizedStream {
    index: usize,
    status: BufferingStatus,
    demuxed_amount: VlcTick,
}

/// Ordering matching C++ `streamCompare`:
/// higher `BufferingStatus` comes first; ties broken by smaller `demuxed_amount`.
fn stream_compare(a: &PrioritizedStream, b: &PrioritizedStream) -> std::cmp::Ordering {
    if a.status > b.status {
        std::cmp::Ordering::Less
    } else if a.status < b.status {
        std::cmp::Ordering::Greater
    } else {
        a.demuxed_amount.cmp(&b.demuxed_amount)
    }
}

/// Shared demux/buffering synchronization state (`PlaylistManager::demux`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemuxState {
    pub pcr_syncpoint: TimestampSynchronizationPoint,
    pub times: Times,
    pub first_times: Times,
    pub rebuffering: bool,
}

impl Default for DemuxState {
    fn default() -> Self {
        Self {
            pcr_syncpoint: TimestampSynchronizationPoint::RandomAccess,
            times: Times::default(),
            first_times: Times::default(),
            rebuffering: false,
        }
    }
}

/// Cached UI/control position snapshot (`PlaylistManager::cached`).
#[derive(Debug, Clone, PartialEq)]
pub struct CachedControlsState {
    pub b_live: bool,
    pub i_time: VlcTick,
    pub i_normaltime: VlcTick,
    pub f_position: f64,
    pub playlist_start: VlcTick,
    pub playlist_end: VlcTick,
    pub playlist_length: VlcTick,
    pub last_update: i64,
}

impl Default for CachedControlsState {
    fn default() -> Self {
        Self {
            b_live: false,
            i_time: VLC_TICK_INVALID,
            i_normaltime: VLC_TICK_INVALID,
            f_position: 0.0,
            playlist_start: 0,
            playlist_end: 0,
            playlist_length: 0,
            last_update: 0,
        }
    }
}

/// Demux control queries handled by `PlaylistManager::do_control` (`DEMUX_*`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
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

/// Typed responses from `PlaylistManager::do_control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
    Length { length: VlcTick, live: bool },
    Position(f64),
    Ack,
}

#[derive(Debug, Default)]
struct RunSyncState {
    b_buffering: bool,
    b_canceled: bool,
}

struct ManagerRuntime {
    streams: Mutex<Vec<Box<dyn AdaptiveStream>>>,
    playlist: Mutex<Box<dyn AdaptivePlaylist>>,
    current_period: Mutex<Option<Box<dyn AdaptivePeriod>>>,
    logic: Mutex<Option<Box<dyn AdaptationLogic>>>,
    buffering_logic: Mutex<Option<Box<dyn BufferingLogic>>>,
    stream_factory: Box<dyn AdaptiveStreamFactory>,
    output: Arc<dyn DemuxOutputSink>,
    config: AdaptiveConfig,
    logic_type: LogicType,
    demux: Mutex<DemuxState>,
    demux_cond: Condvar,
    cached: Mutex<CachedControlsState>,
    run_lock: Mutex<RunSyncState>,
    wait_cond: Condvar,
    sync_refs: Mutex<SynchronizationReferences>,
    b_preparsing: AtomicBool,
    failed_updates: Mutex<i32>,
    next_playlist_update: Mutex<i64>,
    pause_start: Mutex<VlcTick>,
    wait_timeout: Duration,
}

/// Adaptive streaming playlist & multi-stream demux coordinator (`adaptive::PlaylistManager`).
pub struct PlaylistManager {
    runtime: Arc<ManagerRuntime>,
    thread: Option<JoinHandle<()>>,
    b_thread: bool,
}

impl PlaylistManager {
    /// Constructs a new `PlaylistManager`.
    pub fn new(
        playlist: Box<dyn AdaptivePlaylist>,
        stream_factory: Box<dyn AdaptiveStreamFactory>,
        logic_type: LogicType,
        config: AdaptiveConfig,
        output: Arc<dyn DemuxOutputSink>,
    ) -> Self {
        let first_period = playlist.first_period();
        Self {
            runtime: Arc::new(ManagerRuntime {
                streams: Mutex::new(Vec::new()),
                playlist: Mutex::new(playlist),
                current_period: Mutex::new(first_period),
                logic: Mutex::new(None),
                buffering_logic: Mutex::new(None),
                stream_factory,
                output,
                config,
                logic_type,
                demux: Mutex::new(DemuxState::default()),
                demux_cond: Condvar::new(),
                cached: Mutex::new(CachedControlsState::default()),
                run_lock: Mutex::new(RunSyncState::default()),
                wait_cond: Condvar::new(),
                sync_refs: Mutex::new(SynchronizationReferences::new()),
                b_preparsing: AtomicBool::new(false),
                failed_updates: Mutex::new(0),
                next_playlist_update: Mutex::new(0),
                pause_start: Mutex::new(VLC_TICK_INVALID),
                wait_timeout: Duration::from_millis(BUFFERING_WAIT_MS),
            }),
            thread: None,
            b_thread: false,
        }
    }

    /// Builder-style helper to set a custom condvar wait timeout.
    pub fn with_wait_timeout(mut self, timeout: Duration) -> Self {
        if let Some(rt) = Arc::get_mut(&mut self.runtime) {
            rt.wait_timeout = timeout;
        }
        self
    }

    /// Clears all streams for the active period (`PlaylistManager::unsetPeriod`).
    pub fn unset_period(&self) {
        self.runtime.unset_period();
    }

    /// Initializes adaptation logic, buffering logic, and period streams (`PlaylistManager::setupPeriod`).
    pub fn setup_period(&self) -> bool {
        self.runtime.setup_period()
    }

    /// Initializes the playlist manager (`PlaylistManager::init`).
    pub fn init(&self, b_preparsing: bool) -> bool {
        self.runtime.b_preparsing.store(b_preparsing, Ordering::Release);
        if !self.setup_period() {
            return false;
        }

        let start_epoch = unix_time_secs();
        {
            let mut pl = self.runtime.playlist.lock().expect("playlist lock poisoned");
            pl.set_playback_start(start_epoch);
        }
        *self
            .runtime
            .next_playlist_update
            .lock()
            .expect("next_playlist_update lock poisoned") = start_epoch;

        if b_preparsing {
            self.preparse_playlist();
        }
        self.update_controls_position_at(start_epoch);
        true
    }

    /// Starts the background buffering manager thread (`PlaylistManager::start`).
    pub fn start(&mut self) -> bool {
        if self.b_thread || self.runtime.b_preparsing.load(Ordering::Acquire) {
            return false;
        }

        {
            let mut run = self.runtime.run_lock.lock().expect("run_lock poisoned");
            run.b_canceled = false;
        }

        let rt = Arc::clone(&self.runtime);
        let handle = thread::Builder::new()
            .name(ADAPTIVE_MANAGER_THREAD_NAME.to_owned())
            .spawn(move || {
                rt.run_loop();
            });

        match handle {
            Ok(h) => {
                self.thread = Some(h);
                self.b_thread = true;
                self.set_buffering_run_state(true);
                true
            }
            Err(_) => false,
        }
    }

    /// Returns whether the background buffering thread is running (`PlaylistManager::started`).
    pub fn started(&self) -> bool {
        self.b_thread
    }

    /// Signals cancellation and joins the background buffering thread (`PlaylistManager::stop`).
    pub fn stop(&mut self) {
        if !self.b_thread {
            return;
        }
        {
            let mut run = self.runtime.run_lock.lock().expect("run_lock poisoned");
            run.b_canceled = true;
            self.runtime.wait_cond.notify_all();
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        self.b_thread = false;
    }

    /// Buffers streams in priority order (`PlaylistManager::bufferize`).
    pub fn bufferize(
        &self,
        deadline: Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
        target_buffering: VlcTick,
    ) -> BufferingStatus {
        self.runtime
            .bufferize(deadline, min_buffering, max_buffering, target_buffering)
    }

    /// Dequeues media up to `*barrier` across all streams (`PlaylistManager::dequeue`).
    pub fn dequeue(&self, floor: Times, barrier: &mut Times) -> StreamStatus {
        self.runtime.dequeue(floor, barrier)
    }

    /// Returns the current resume position (`PlaylistManager::getResumePosition`).
    pub fn get_resume_position(&self) -> StreamPosition {
        self.runtime.get_resume_position()
    }

    /// Returns the earliest valid `Times` across all streams (`PlaylistManager::getFirstTimes`).
    pub fn get_first_times(&self) -> Times {
        self.runtime.get_first_times()
    }

    /// Counts valid, non-disabled streams (`PlaylistManager::getActiveStreamsCount`).
    pub fn get_active_streams_count(&self) -> usize {
        self.runtime.get_active_streams_count()
    }

    /// Seeks all active streams via probe + commit passes (`PlaylistManager::setPosition`).
    pub fn set_position(&self, mediatime: VlcTick, pos: f64, accurate: bool) -> bool {
        self.runtime.set_position(mediatime, pos, accurate)
    }

    /// Toggles live pause on active streams (`PlaylistManager::setLivePause`).
    pub fn set_live_pause(&self, paused: bool) {
        if !self.started() {
            return;
        }
        self.runtime.set_live_pause(paused);
    }

    /// Checks whether a live playlist update is needed (`PlaylistManager::needsUpdate`).
    pub fn needs_update(&self) -> bool {
        self.runtime.needs_update()
    }

    /// Schedules the next playlist update (`PlaylistManager::scheduleNextUpdate`).
    pub fn schedule_next_update(&self) {
        self.runtime.schedule_next_update();
    }

    /// Runs updates across all streams and refreshes control positions (`PlaylistManager::updatePlaylist`).
    pub fn update_playlist(&self) -> bool {
        self.runtime.update_playlist()
    }

    /// Pre-parses playlist hook (`PlaylistManager::preparsePlaylist`).
    pub fn preparse_playlist(&self) {
        self.runtime.preparse_playlist();
    }

    /// Returns either `demux.first_times` (`first == true`) or `demux.times` (`PlaylistManager::getTimes`).
    pub fn get_times(&self, first: bool) -> Times {
        self.runtime.get_times(first)
    }

    /// Returns the minimum positive ahead buffering time among selected active streams (`PlaylistManager::getMinAheadTime`).
    pub fn get_min_ahead_time(&self) -> VlcTick {
        self.runtime.get_min_ahead_time()
    }

    /// Checks whether all selected streams satisfy `minimum` buffering from `from` (`PlaylistManager::isBufferingSufficient`).
    pub fn is_buffering_sufficient(&self, from: Times, minimum: VlcTick) -> bool {
        self.runtime.is_buffering_sufficient(from, minimum)
    }

    /// Static demux callback entrypoint (`PlaylistManager::demux_callback`).
    pub fn demux_callback(&mut self) -> DemuxerStatus {
        if !self.started() && !self.start() {
            return DemuxerStatus::Eof;
        }
        self.do_demux(DEMUX_INCREMENT)
    }

    /// Executes one demux step (`PlaylistManager::doDemux`).
    pub fn do_demux(&self, increment: VlcTick) -> DemuxerStatus {
        self.runtime.do_demux(increment, unix_time_secs())
    }

    /// Deterministic `do_demux` variant accepting an explicit Unix epoch timestamp.
    pub fn do_demux_at(&self, increment: VlcTick, now_epoch_sec: i64) -> DemuxerStatus {
        self.runtime.do_demux(increment, now_epoch_sec)
    }

    /// Static control callback entrypoint (`PlaylistManager::control_callback`).
    pub fn control_callback(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        self.do_control(query)
    }

    /// Handles demux control queries (`PlaylistManager::doControl`).
    pub fn do_control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        self.runtime.do_control(query, self.started(), vlc_tick_now())
    }

    /// Deterministic `do_control` variant accepting an explicit monotonic tick.
    pub fn do_control_at(&self, query: DemuxQuery, now_tick: VlcTick) -> VlcResult<DemuxControlValue> {
        self.runtime.do_control(query, self.started(), now_tick)
    }

    /// Updates buffering run flag (`PlaylistManager::setBufferingRunState`).
    pub fn set_buffering_run_state(&self, buffering: bool) {
        self.runtime.set_buffering_run_state(buffering);
    }

    /// Executes one non-blocking buffering iteration (`PlaylistManager::Run` body) for deterministic testing.
    pub fn run_step(&self, now_epoch_sec: i64) -> Option<BufferingStatus> {
        self.runtime.run_step(now_epoch_sec)
    }

    /// Updates cached position/time values (`PlaylistManager::updateControlsPosition`).
    pub fn update_controls_position(&self) {
        self.runtime.update_controls_position_at(unix_time_secs());
    }

    /// Deterministic `update_controls_position` accepting an explicit Unix epoch timestamp.
    pub fn update_controls_position_at(&self, now_epoch_sec: i64) {
        self.runtime.update_controls_position_at(now_epoch_sec);
    }

    /// Returns a snapshot of `demux` shared state.
    pub fn demux_snapshot(&self) -> DemuxState {
        self.runtime.demux.lock().expect("demux lock poisoned").clone()
    }

    /// Returns a snapshot of `cached` control state.
    pub fn cached_snapshot(&self) -> CachedControlsState {
        self.runtime.cached.lock().expect("cached lock poisoned").clone()
    }

    /// Returns the number of streams currently registered in the active period.
    pub fn stream_count(&self) -> usize {
        self.runtime.streams.lock().expect("streams lock poisoned").len()
    }

    /// Returns current failed playlist update counter.
    pub fn failed_updates(&self) -> i32 {
        *self
            .runtime
            .failed_updates
            .lock()
            .expect("failed_updates lock poisoned")
    }

    /// Returns the next scheduled playlist update Unix epoch timestamp.
    pub fn next_playlist_update(&self) -> i64 {
        *self
            .runtime
            .next_playlist_update
            .lock()
            .expect("next_playlist_update lock poisoned")
    }

    /// Registers a timestamp synchronization reference for a sequence number.
    pub fn add_sync_reference(&self, seq: u64, times: Times) {
        self.runtime
            .sync_refs
            .lock()
            .expect("sync_refs lock poisoned")
            .add_reference(seq, times);
    }

    /// Looks up a timestamp synchronization reference for a sequence number.
    pub fn get_sync_reference(&self, seq: u64, timeline: VlcTick) -> Option<SynchronizationReference> {
        self.runtime
            .sync_refs
            .lock()
            .expect("sync_refs lock poisoned")
            .get_reference(seq, timeline)
    }

    /// Returns the adaptation logic resolution cap if initialized.
    pub fn logic_max_resolution(&self) -> Option<(i32, i32)> {
        self.runtime
            .logic
            .lock()
            .expect("logic lock poisoned")
            .as_ref()
            .map(|l| l.max_device_resolution())
    }

    /// Returns the fixed-rate bps if `LogicType::FixedRate` was configured.
    pub fn logic_fixed_rate_bps(&self) -> Option<usize> {
        self.runtime
            .logic
            .lock()
            .expect("logic lock poisoned")
            .as_ref()
            .and_then(|l| l.fixed_rate_bps())
    }

    /// Creates adaptation logic (`PlaylistManager::createLogic`).
    pub fn create_logic(
        logic_type: LogicType,
        config: &AdaptiveConfig,
    ) -> Option<Box<dyn AdaptationLogic>> {
        create_logic_impl(logic_type, config)
    }

    /// Creates buffering logic (`PlaylistManager::createBufferingLogic`).
    pub fn create_buffering_logic(config: &AdaptiveConfig) -> Box<dyn BufferingLogic> {
        create_buffering_logic_impl(config)
    }
}

impl Drop for PlaylistManager {
    fn drop(&mut self) {
        self.stop();
        self.unset_period();
    }
}

impl ManagerRuntime {
    fn unset_period(&self) {
        let mut streams = self.streams.lock().expect("streams lock poisoned");
        streams.clear();
    }

    fn setup_period(&self) -> bool {
        let sets: Vec<AdaptationSetDescriptor> = {
            let period_guard = self
                .current_period
                .lock()
                .expect("current_period lock poisoned");
            match period_guard.as_ref() {
                Some(p) => p.adaptation_sets().to_vec(),
                None => return false,
            }
        };

        {
            let mut logic_guard = self.logic.lock().expect("logic lock poisoned");
            if logic_guard.is_none() {
                match create_logic_impl(self.logic_type, &self.config) {
                    Some(l) => *logic_guard = Some(l),
                    None => return false,
                }
            }
        }

        {
            let mut bl_guard = self
                .buffering_logic
                .lock()
                .expect("buffering_logic lock poisoned");
            if bl_guard.is_none() {
                *bl_guard = Some(create_buffering_logic_impl(&self.config));
            }
        }

        let mut streams = self.streams.lock().expect("streams lock poisoned");
        for set in &sets {
            if let Some(mut st) = self.stream_factory.create(set) {
                if !set.language.is_empty() {
                    st.set_language(&set.language);
                }
                if !set.description.is_empty() {
                    st.set_description(&set.description);
                }
                streams.push(st);
            }
        }
        true
    }

    fn bufferize(
        &self,
        deadline: Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
        target_buffering: VlcTick,
    ) -> BufferingStatus {
        let mut i_return = BufferingStatus::End;

        let resume_pos = self.get_resume_position();

        {
            let mut streams = self.streams.lock().expect("streams lock poisoned");
            let mut prioritized: Vec<PrioritizedStream> = Vec::with_capacity(streams.len());

            for (index, st) in streams.iter_mut().enumerate() {
                let (status, demuxed_amount) =
                    st.get_buffer_and_status(deadline, min_buffering, max_buffering);
                prioritized.push(PrioritizedStream {
                    index,
                    status,
                    demuxed_amount,
                });
            }
            prioritized.sort_by(stream_compare);

            let active_count = streams
                .iter()
                .filter(|st| st.is_valid() && !st.is_disabled())
                .count();
            let last_active = active_count <= 1;

            for pst in prioritized {
                let idx = pst.index;
                let (is_valid, es_count, is_disabled, is_selected) = {
                    let st = &streams[idx];
                    (
                        st.is_valid(),
                        st.es_count(),
                        st.is_disabled(),
                        st.is_selected(),
                    )
                };

                if !is_valid {
                    continue;
                }

                if es_count > 0 && is_disabled {
                    if !is_selected || !streams[idx].reactivate(resume_pos) {
                        continue;
                    }
                }

                let i_ret = streams[idx].bufferize(
                    deadline,
                    min_buffering,
                    max_buffering,
                    target_buffering,
                    last_active,
                );

                if i_return != BufferingStatus::Ongoing && i_ret > i_return {
                    i_return = i_ret;
                }

                if i_return == BufferingStatus::Lessthanmin {
                    break;
                }
            }
        }

        let first_times = self.get_first_times();
        let mut demux = self.demux.lock().expect("demux lock poisoned");
        if demux.times.continuous == VLC_TICK_INVALID
            && (demux.pcr_syncpoint == TimestampSynchronizationPoint::Discontinuity
                || i_return != BufferingStatus::Lessthanmin)
        {
            demux.times = first_times;
        }

        i_return
    }

    fn dequeue(&self, floor: Times, barrier: &mut Times) -> StreamStatus {
        let mut i_return = StreamStatus::Eof;
        let deadline = *barrier;
        let mut streams = self.streams.lock().expect("streams lock poisoned");

        for st in streams.iter_mut() {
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

    fn get_resume_position(&self) -> StreamPosition {
        let demux = self.demux.lock().expect("demux lock poisoned");
        StreamPosition {
            times: demux.times,
            number: 0,
            pos: 0.0,
        }
    }

    fn get_first_times(&self) -> Times {
        let streams = self.streams.lock().expect("streams lock poisoned");
        let mut mindts = Times::default();
        for st in streams.iter() {
            let dts = st.get_first_times();
            if mindts.continuous == VLC_TICK_INVALID {
                mindts = dts;
            } else if dts.continuous != VLC_TICK_INVALID && dts.continuous < mindts.continuous {
                mindts = dts;
            }
        }
        mindts
    }

    fn get_active_streams_count(&self) -> usize {
        let streams = self.streams.lock().expect("streams lock poisoned");
        streams
            .iter()
            .filter(|st| st.is_valid() && !st.is_disabled())
            .count()
    }

    fn set_position(&self, mediatime: VlcTick, pos: f64, accurate: bool) -> bool {
        let mut ret = true;
        let mut has_valid_stream = false;
        let mut streampos = StreamPosition {
            times: self.demux.lock().expect("demux lock poisoned").first_times,
            number: 0,
            pos,
        };
        if streampos.times.continuous != VLC_TICK_INVALID {
            let delta = mediatime - streampos.times.segment.media;
            streampos.times.offset_by(delta);
        } else {
            streampos.times.segment.media = mediatime;
        }

        {
            let mut streams = self.streams.lock().expect("streams lock poisoned");
            for real in 0..2 {
                let probe = real == 0;
                for st in streams.iter_mut() {
                    if st.is_valid() && !st.is_disabled() {
                        has_valid_stream = true;
                        ret &= st.set_position(streampos, probe);
                    }
                }
                if !ret {
                    break;
                }
            }
        }

        if !has_valid_stream {
            self.output.log_warn("there is no valid streams");
            ret = false;
        }

        if accurate && ret && streampos.times.continuous >= VLC_TICK_0 {
            self.output
                .es_out_control(EsOutControl::SetNextDisplayTime(streampos.times.continuous));
            self.output.log_dbg(&format!(
                "ES_OUT_SET_NEXT_DISPLAY_TIME to {}",
                streampos.times.continuous
            ));
        }

        ret
    }

    fn set_live_pause(&self, paused: bool) {
        let mut streams = self.streams.lock().expect("streams lock poisoned");
        for st in streams.iter_mut() {
            if st.is_valid() && !st.is_disabled() {
                st.set_live_pause(paused);
            }
        }
    }

    fn needs_update(&self) -> bool {
        let pl = self.playlist.lock().expect("playlist lock poisoned");
        let failed = *self
            .failed_updates
            .lock()
            .expect("failed_updates lock poisoned");
        pl.needs_updates() && pl.is_live() && failed < MAX_FAILED_PLAYLIST_UPDATES
    }

    fn schedule_next_update(&self) {}

    fn update_playlist(&self) -> bool {
        {
            let mut streams = self.streams.lock().expect("streams lock poisoned");
            for st in streams.iter_mut() {
                st.run_updates(false);
            }
        }
        self.update_controls_position_at(unix_time_secs());
        true
    }

    fn preparse_playlist(&self) {}

    fn get_times(&self, first: bool) -> Times {
        let demux = self.demux.lock().expect("demux lock poisoned");
        if first {
            demux.first_times
        } else {
            demux.times
        }
    }

    fn get_min_ahead_time(&self) -> VlcTick {
        let streams = self.streams.lock().expect("streams lock poisoned");
        let mut min_buffer: VlcTick = 0;
        for st in streams.iter() {
            if st.is_valid() && !st.is_disabled() && st.is_selected() {
                let m = st.get_min_ahead_time();
                if m > 0 && (m < min_buffer || min_buffer == 0) {
                    min_buffer = m;
                }
            }
        }
        min_buffer
    }

    fn is_buffering_sufficient(&self, from: Times, minimum: VlcTick) -> bool {
        let streams = self.streams.lock().expect("streams lock poisoned");
        streams
            .iter()
            .all(|st| !st.is_selected() || st.is_buffering_sufficient(from, minimum))
    }

    fn do_demux(&self, increment: VlcTick, now_epoch_sec: i64) -> DemuxerStatus {
        let floor = {
            let mut demux = self.demux.lock().expect("demux lock poisoned");
            if demux.times.continuous == VLC_TICK_INVALID {
                let (b_dead, b_all_disabled) = {
                    let streams = self.streams.lock().expect("streams lock poisoned");
                    let mut dead = true;
                    let mut all_disabled = true;
                    for st in streams.iter() {
                        dead &= !st.is_valid();
                        all_disabled &= st.is_disabled();
                    }
                    (dead, all_disabled)
                };
                if !b_dead && !self.wait_timeout.is_zero() {
                    let (guard, _) = self
                        .demux_cond
                        .wait_timeout(demux, self.wait_timeout)
                        .expect("demux lock poisoned");
                    demux = guard;
                }
                drop(demux);
                return if b_dead || b_all_disabled {
                    DemuxerStatus::Eof
                } else {
                    DemuxerStatus::Success
                };
            }

            let floor = demux.times;
            if demux.rebuffering {
                let minimum = {
                    let bl_guard = self
                        .buffering_logic
                        .lock()
                        .expect("buffering_logic lock poisoned");
                    let pl = self.playlist.lock().expect("playlist lock poisoned");
                    bl_guard
                        .as_ref()
                        .map(|bl| bl.get_min_buffering(&**pl))
                        .unwrap_or(0)
                };
                if !self.is_buffering_sufficient(floor, minimum) {
                    if !self.wait_timeout.is_zero() {
                        let (guard, _) = self
                            .demux_cond
                            .wait_timeout(demux, self.wait_timeout)
                            .expect("demux lock poisoned");
                        demux = guard;
                    }
                    drop(demux);
                    return DemuxerStatus::Buffering;
                }
                demux.rebuffering = false;
            }
            floor
        };

        let mut barrier = floor;
        barrier.offset_by(increment);

        let status = self.dequeue(floor, &mut barrier);

        {
            let mut demux = self.demux.lock().expect("demux lock poisoned");
            if demux.first_times.continuous == VLC_TICK_INVALID
                && barrier.continuous != VLC_TICK_INVALID
            {
                demux.first_times = barrier;
            }
        }

        self.update_controls_position_at(now_epoch_sec);

        match status {
            StreamStatus::Eof => {
                let has_current = self
                    .current_period
                    .lock()
                    .expect("current_period lock poisoned")
                    .is_some();
                if has_current {
                    self.set_buffering_run_state(false);
                    let next_period = {
                        let cur = self
                            .current_period
                            .lock()
                            .expect("current_period lock poisoned");
                        let pl = self.playlist.lock().expect("playlist lock poisoned");
                        cur.as_ref().and_then(|c| pl.next_period(&**c))
                    };
                    let Some(next) = next_period else {
                        return DemuxerStatus::Eof;
                    };
                    self.unset_period();
                    *self
                        .current_period
                        .lock()
                        .expect("current_period lock poisoned") = Some(next);
                    if !self.setup_period() {
                        return DemuxerStatus::Eof;
                    }
                    {
                        let mut demux = self.demux.lock().expect("demux lock poisoned");
                        demux.times = Times::default();
                        demux.first_times = Times::default();
                        demux.rebuffering = false;
                    }
                    self.output.es_out_control(EsOutControl::ResetPcr);
                    self.set_buffering_run_state(true);
                }
            }
            StreamStatus::Buffering => {
                let mut demux = self.demux.lock().expect("demux lock poisoned");
                demux.rebuffering = true;
                if !self.wait_timeout.is_zero() {
                    let _ = self
                        .demux_cond
                        .wait_timeout(demux, self.wait_timeout)
                        .expect("demux lock poisoned");
                }
                return DemuxerStatus::Buffering;
            }
            StreamStatus::Discontinuity => {
                let mut demux = self.demux.lock().expect("demux lock poisoned");
                demux.times = Times::default();
                demux.first_times = Times::default();
                demux.rebuffering = false;
                demux.pcr_syncpoint = TimestampSynchronizationPoint::Discontinuity;
                self.output.es_out_control(EsOutControl::ResetPcr);
            }
            StreamStatus::Demuxed => {
                let mut demux = self.demux.lock().expect("demux lock poisoned");
                if demux.times.continuous != VLC_TICK_INVALID
                    && barrier.continuous != demux.times.continuous
                {
                    demux.times = barrier;
                    let pcr = VLC_TICK_0
                        + (demux.times.continuous - PCR_DISCONTINUITY_OFFSET).max(0);
                    self.output
                        .es_out_control(EsOutControl::SetGroupPcr { group: 0, pcr });
                }
            }
        }

        DemuxerStatus::Success
    }

    fn do_control(
        &self,
        query: DemuxQuery,
        started: bool,
        now_tick: VlcTick,
    ) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanSeek | DemuxQuery::CanControlPace | DemuxQuery::CanPause => {
                Ok(DemuxControlValue::Bool(true))
            }
            DemuxQuery::SetPauseState(b_pause) => {
                self.set_buffering_run_state(false);
                let is_live = self
                    .playlist
                    .lock()
                    .expect("playlist lock poisoned")
                    .is_live();
                if is_live {
                    {
                        let mut demux = self.demux.lock().expect("demux lock poisoned");
                        demux.times = Times::default();
                        demux.rebuffering = false;
                    }
                    {
                        let mut cached = self.cached.lock().expect("cached lock poisoned");
                        cached.last_update = 0;
                    }
                    if b_pause {
                        if started {
                            self.set_live_pause(true);
                        }
                        *self.pause_start.lock().expect("pause_start lock poisoned") = now_tick;
                        self.output
                            .log_dbg("Buffering and playback paused. No timeshift support.");
                    } else {
                        if started {
                            self.set_live_pause(false);
                        }
                        let pause_start =
                            *self.pause_start.lock().expect("pause_start lock poisoned");
                        self.output.log_dbg(&format!(
                            "Resuming buffering/playback after {}ms",
                            ms_from_vlc_tick(now_tick - pause_start)
                        ));
                        self.output.es_out_control(EsOutControl::ResetPcr);
                        self.set_buffering_run_state(true);
                    }
                } else {
                    self.set_buffering_run_state(true);
                }
                Ok(DemuxControlValue::Ack)
            }
            DemuxQuery::GetTime => {
                let cached = self.cached.lock().expect("cached lock poisoned");
                Ok(DemuxControlValue::Tick(cached.i_time))
            }
            DemuxQuery::GetNormalTime => {
                let cached = self.cached.lock().expect("cached lock poisoned");
                if cached.i_normaltime == VLC_TICK_INVALID {
                    return Err(VlcError::Generic("normal time not yet available".into()));
                }
                Ok(DemuxControlValue::Tick(cached.i_normaltime))
            }
            DemuxQuery::GetLength => {
                let cached = self.cached.lock().expect("cached lock poisoned");
                if cached.b_live && cached.playlist_length == 0 {
                    return Err(VlcError::Generic("live playlist length unknown".into()));
                }
                Ok(DemuxControlValue::Length {
                    length: cached.playlist_length,
                    live: cached.b_live,
                })
            }
            DemuxQuery::GetPosition => {
                let cached = self.cached.lock().expect("cached lock poisoned");
                if cached.b_live && cached.playlist_length == 0 {
                    return Err(VlcError::Generic("live playlist position unknown".into()));
                }
                Ok(DemuxControlValue::Position(cached.f_position))
            }
            DemuxQuery::SetPosition { pos, accurate } => {
                self.set_buffering_run_state(false);
                let mut cached = self.cached.lock().expect("cached lock poisoned");
                if cached.playlist_length == 0 {
                    drop(cached);
                    self.set_buffering_run_state(true);
                    return Err(VlcError::Generic("cannot seek with zero playlist length".into()));
                }

                let seek_time =
                    cached.playlist_start + ((cached.playlist_length as f64) * pos) as VlcTick;
                self.output.log_dbg(&format!(
                    "Seek {} to {} plstart {} duration {}",
                    pos, seek_time, cached.playlist_end, cached.playlist_length
                ));

                if !self.set_position(seek_time, pos, accurate) {
                    drop(cached);
                    self.set_buffering_run_state(true);
                    return Err(VlcError::Generic("stream seek failed".into()));
                }

                {
                    let mut demux = self.demux.lock().expect("demux lock poisoned");
                    demux.pcr_syncpoint = TimestampSynchronizationPoint::RandomAccess;
                    demux.times = Times::default();
                    demux.first_times = Times::default();
                    demux.rebuffering = false;
                }
                cached.last_update = 0;
                cached.i_normaltime = VLC_TICK_INVALID;
                cached.i_time = VLC_TICK_INVALID;
                drop(cached);
                self.set_buffering_run_state(true);
                Ok(DemuxControlValue::Ack)
            }
            DemuxQuery::SetTime { time, accurate } => {
                self.set_buffering_run_state(false);
                if !self.set_position(time, -1.0, accurate) {
                    self.set_buffering_run_state(true);
                    return Err(VlcError::Generic("stream set_time failed".into()));
                }

                let mut cached = self.cached.lock().expect("cached lock poisoned");
                {
                    let mut demux = self.demux.lock().expect("demux lock poisoned");
                    demux.pcr_syncpoint = TimestampSynchronizationPoint::RandomAccess;
                    demux.times = Times::default();
                    demux.first_times = Times::default();
                    demux.rebuffering = false;
                }
                cached.last_update = 0;
                cached.i_normaltime = VLC_TICK_INVALID;
                cached.i_time = VLC_TICK_INVALID;
                drop(cached);
                self.set_buffering_run_state(true);
                Ok(DemuxControlValue::Ack)
            }
            DemuxQuery::GetPtsDelay => Ok(DemuxControlValue::Tick(DEFAULT_PTS_DELAY)),
        }
    }

    fn set_buffering_run_state(&self, buffering: bool) {
        let mut run = self.run_lock.lock().expect("run_lock poisoned");
        run.b_buffering = buffering;
        self.wait_cond.notify_all();
    }

    fn run_step(&self, now_epoch_sec: i64) -> Option<BufferingStatus> {
        let (min_buf, max_buf, target_buf) = {
            let bl_guard = self
                .buffering_logic
                .lock()
                .expect("buffering_logic lock poisoned");
            let bl = bl_guard.as_ref()?;
            let pl = self.playlist.lock().expect("playlist lock poisoned");
            (
                bl.get_min_buffering(&**pl),
                bl.get_max_buffering(&**pl),
                bl.get_stable_buffering(&**pl),
            )
        };

        if self.needs_update() {
            if self.update_playlist() {
                self.schedule_next_update();
            } else {
                let mut failed = self
                    .failed_updates
                    .lock()
                    .expect("failed_updates lock poisoned");
                *failed += 1;
            }
        }

        let pcr = self.demux.lock().expect("demux lock poisoned").times;
        let status = self.bufferize(pcr, min_buf, max_buf, target_buf);
        self.update_controls_position_at(now_epoch_sec);
        if status != BufferingStatus::Lessthanmin {
            self.demux_cond.notify_all();
        }
        Some(status)
    }

    fn run_loop(&self) {
        let (i_min_buffering, i_max_buffering, i_target_buffering) = {
            let bl_guard = self
                .buffering_logic
                .lock()
                .expect("buffering_logic lock poisoned");
            let pl = self.playlist.lock().expect("playlist lock poisoned");
            match bl_guard.as_ref() {
                Some(bl) => (
                    bl.get_min_buffering(&**pl),
                    bl.get_max_buffering(&**pl),
                    bl.get_stable_buffering(&**pl),
                ),
                None => return,
            }
        };

        let mut run = self.run_lock.lock().expect("run_lock poisoned");
        loop {
            while !run.b_buffering && !run.b_canceled {
                let (guard, _) = self
                    .wait_cond
                    .wait_timeout(run, self.wait_timeout)
                    .expect("run_lock poisoned");
                run = guard;
            }
            if run.b_canceled {
                break;
            }

            drop(run);

            if self.needs_update() {
                if self.update_playlist() {
                    self.schedule_next_update();
                } else {
                    let mut failed = self
                        .failed_updates
                        .lock()
                        .expect("failed_updates lock poisoned");
                    *failed += 1;
                }
            }

            let pcr = self.demux.lock().expect("demux lock poisoned").times;
            let i_return = self.bufferize(pcr, i_min_buffering, i_max_buffering, i_target_buffering);

            run = self.run_lock.lock().expect("run_lock poisoned");
            if i_return != BufferingStatus::Lessthanmin {
                let delay_ticks = match i_return {
                    BufferingStatus::Ongoing => vlc_tick_from_ms(WAIT_ONGOING_MS),
                    BufferingStatus::Full => vlc_tick_from_ms(WAIT_FULL_MS),
                    BufferingStatus::End => vlc_tick_from_sec(WAIT_END_SEC),
                    BufferingStatus::Suspended | BufferingStatus::Lessthanmin => {
                        vlc_tick_from_ms(WAIT_SUSPENDED_MS)
                    }
                };
                let i_deadline = vlc_tick_now() + delay_ticks;
                self.demux_cond.notify_all();

                while run.b_buffering && !run.b_canceled {
                    let remaining = i_deadline - vlc_tick_now();
                    if remaining <= 0 {
                        break;
                    }
                    let wait_dur = Duration::from_micros(remaining as u64).min(self.wait_timeout);
                    let (guard, _) = self
                        .wait_cond
                        .wait_timeout(run, wait_dur)
                        .expect("run_lock poisoned");
                    run = guard;
                }
                if run.b_canceled {
                    break;
                }
            }
        }
    }

    fn update_controls_position_at(&self, now_epoch_sec: i64) {
        let mut cached = self.cached.lock().expect("cached lock poisoned");
        if now_epoch_sec - cached.last_update < 1 {
            return;
        }
        cached.last_update = now_epoch_sec;

        {
            let streams = self.streams.lock().expect("streams lock poisoned");
            for st in streams.iter() {
                if st.is_valid() && !st.is_disabled() && st.is_selected() {
                    if let Some((start, end, length)) = st.get_media_playback_times() {
                        cached.playlist_start = start;
                        cached.playlist_end = end;
                        cached.playlist_length = length;
                        break;
                    }
                }
            }
        }

        let current_times = self.get_times(false);
        let start_times = self.get_times(true);
        let (is_live, pl_duration) = {
            let pl = self.playlist.lock().expect("playlist lock poisoned");
            (pl.is_live(), pl.duration())
        };
        cached.b_live = is_live;

        if cached.b_live {
            cached.i_time = current_times.segment.media;

            if cached.playlist_start != cached.playlist_end && cached.playlist_start < 0 {
                cached.playlist_end = vlc_tick_from_sec(now_epoch_sec);
                cached.playlist_start = cached.playlist_end - cached.playlist_length;
            }

            if cached.i_time > VLC_TICK_0 + cached.playlist_start
                && cached.i_time <= VLC_TICK_0 + cached.playlist_end
                && cached.playlist_length != 0
            {
                cached.f_position = (cached.i_time - VLC_TICK_0 - cached.playlist_start) as f64
                    / cached.playlist_length as f64;
            } else {
                cached.f_position = 0.0;
            }
        } else {
            cached.i_normaltime = start_times.continuous;
            cached.i_normaltime += VLC_TICK_0 + cached.playlist_start - start_times.segment.media;

            if pl_duration > cached.playlist_length {
                cached.playlist_length = pl_duration;
            }

            if cached.playlist_length != 0 && current_times.segment.media != VLC_TICK_INVALID {
                cached.i_time = current_times.segment.media;
                cached.f_position = (cached.i_time - VLC_TICK_0 - cached.playlist_start) as f64
                    / cached.playlist_length as f64;
            } else {
                cached.f_position = 0.0;
            }
        }
    }
}

fn create_logic_impl(
    logic_type: LogicType,
    config: &AdaptiveConfig,
) -> Option<Box<dyn AdaptationLogic>> {
    let mut logic: Option<Box<dyn AdaptationLogic>> = match logic_type {
        LogicType::FixedRate => {
            let bps = config.adaptive_bw.saturating_mul(FIXED_RATE_BW_MULTIPLIER);
            Some(Box::new(StandardAdaptationLogic::new(
                LogicType::FixedRate,
                Some(bps),
                false,
            )))
        }
        LogicType::AlwaysLowest => Some(Box::new(StandardAdaptationLogic::new(
            LogicType::AlwaysLowest,
            None,
            false,
        ))),
        LogicType::AlwaysBest => Some(Box::new(StandardAdaptationLogic::new(
            LogicType::AlwaysBest,
            None,
            false,
        ))),
        LogicType::RateBased => Some(Box::new(StandardAdaptationLogic::new(
            LogicType::RateBased,
            None,
            true,
        ))),
        LogicType::Default | LogicType::NearOptimal => Some(Box::new(StandardAdaptationLogic::new(
            LogicType::NearOptimal,
            None,
            true,
        ))),
        LogicType::Predictive => Some(Box::new(StandardAdaptationLogic::new(
            LogicType::Predictive,
            None,
            true,
        ))),
    };

    if let Some(ref mut l) = logic {
        let w = config.adaptive_max_width;
        let mut h = config.adaptive_max_height;
        if h == 0 {
            h = config.preferred_resolution;
            if h == -1 {
                h = 0;
            } else if h == 0 {
                h = 1;
            }
        }
        l.set_max_device_resolution(w, h);
    }

    logic
}

fn create_buffering_logic_impl(config: &AdaptiveConfig) -> Box<dyn BufferingLogic> {
    let mut bl = Box::new(DefaultBufferingLogic::default());
    if config.adaptive_live_delay_ms > 0 {
        bl.set_user_live_delay(vlc_tick_from_ms(i64::from(config.adaptive_live_delay_ms)));
    }
    if config.adaptive_max_buffer_ms > 0 {
        bl.set_user_max_buffering(vlc_tick_from_ms(i64::from(config.adaptive_max_buffer_ms)));
    }
    bl
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockPlaylist {
        live: bool,
        needs_updates: bool,
        duration: VlcTick,
        playback_start: i64,
        periods: Vec<PeriodDescriptor>,
    }

    impl AdaptivePlaylist for MockPlaylist {
        fn first_period(&self) -> Option<Box<dyn AdaptivePeriod>> {
            self.periods
                .first()
                .cloned()
                .map(|p| Box::new(p) as Box<dyn AdaptivePeriod>)
        }

        fn next_period(&self, current: &dyn AdaptivePeriod) -> Option<Box<dyn AdaptivePeriod>> {
            let idx = self.periods.iter().position(|p| p.id == current.id())?;
            self.periods
                .get(idx + 1)
                .cloned()
                .map(|p| Box::new(p) as Box<dyn AdaptivePeriod>)
        }

        fn needs_updates(&self) -> bool {
            self.needs_updates
        }

        fn is_live(&self) -> bool {
            self.live
        }

        fn duration(&self) -> VlcTick {
            self.duration
        }

        fn set_playback_start(&mut self, epoch_sec: i64) {
            self.playback_start = epoch_sec;
        }

        fn playback_start(&self) -> i64 {
            self.playback_start
        }
    }

    struct MockStream {
        valid: bool,
        disabled: bool,
        selected: bool,
        es_count: usize,
        buf_status: BufferingStatus,
        demuxed_amount: VlcTick,
        first_times: Times,
        dequeue_status: StreamStatus,
        dequeue_pcr: Times,
        playback_times: Option<(VlcTick, VlcTick, VlcTick)>,
        seek_ok: bool,
        language: String,
        description: String,
    }

    impl AdaptiveStream for MockStream {
        fn set_language(&mut self, lang: &str) {
            self.language = lang.to_owned();
        }
        fn set_description(&mut self, desc: &str) {
            self.description = desc.to_owned();
        }
        fn get_min_ahead_time(&self) -> VlcTick {
            self.demuxed_amount
        }
        fn get_first_times(&self) -> Times {
            self.first_times
        }
        fn es_count(&self) -> usize {
            self.es_count
        }
        fn is_selected(&self) -> bool {
            self.selected
        }
        fn is_disabled(&self) -> bool {
            self.disabled
        }
        fn is_valid(&self) -> bool {
            self.valid
        }
        fn set_live_pause(&mut self, _paused: bool) {}
        fn get_buffer_and_status(
            &mut self,
            _deadline: Times,
            _min: VlcTick,
            _max: VlcTick,
        ) -> (BufferingStatus, VlcTick) {
            (self.buf_status, self.demuxed_amount)
        }
        fn bufferize(
            &mut self,
            _deadline: Times,
            _min: VlcTick,
            _max: VlcTick,
            _target: VlcTick,
            _last_active: bool,
        ) -> BufferingStatus {
            self.buf_status
        }
        fn is_buffering_sufficient(&self, _from: Times, minimum: VlcTick) -> bool {
            self.demuxed_amount >= minimum
        }
        fn dequeue(&mut self, _deadline: Times) -> (StreamStatus, Times) {
            (self.dequeue_status, self.dequeue_pcr)
        }
        fn reactivate(&mut self, _pos: StreamPosition) -> bool {
            true
        }
        fn set_position(&mut self, _pos: StreamPosition, _probe: bool) -> bool {
            self.seek_ok
        }
        fn get_media_playback_times(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
            self.playback_times
        }
        fn run_updates(&mut self, _force: bool) -> bool {
            true
        }
    }

    struct MockFactory {
        stream_duration: VlcTick,
    }

    impl AdaptiveStreamFactory for MockFactory {
        fn create(&self, set: &AdaptationSetDescriptor) -> Option<Box<dyn AdaptiveStream>> {
            let amount = if set.id == "audio" {
                vlc_tick_from_ms(300)
            } else {
                vlc_tick_from_ms(900)
            };
            Some(Box::new(MockStream {
                valid: true,
                disabled: false,
                selected: true,
                es_count: 1,
                buf_status: BufferingStatus::Full,
                demuxed_amount: amount,
                first_times: Times::new(
                    SegmentTimes::new(VLC_TICK_0, VLC_TICK_0, VLC_TICK_0),
                    VLC_TICK_0 + vlc_tick_from_ms(500),
                ),
                dequeue_status: StreamStatus::Demuxed,
                dequeue_pcr: Times::new(
                    SegmentTimes::new(
                        VLC_TICK_0 + vlc_tick_from_ms(20),
                        VLC_TICK_0 + vlc_tick_from_ms(20),
                        VLC_TICK_0 + vlc_tick_from_ms(20),
                    ),
                    VLC_TICK_0 + vlc_tick_from_ms(520),
                ),
                playback_times: Some((0, self.stream_duration, self.stream_duration)),
                seek_ok: true,
                language: String::new(),
                description: String::new(),
            }))
        }
    }

    fn make_test_manager(live: bool) -> (PlaylistManager, Arc<RecordingDemuxOutput>) {
        let output = Arc::new(RecordingDemuxOutput::new());
        let playlist = Box::new(MockPlaylist {
            live,
            needs_updates: live,
            duration: vlc_tick_from_sec(120),
            playback_start: 0,
            periods: vec![
                PeriodDescriptor {
                    id: "p1".into(),
                    sets: vec![
                        AdaptationSetDescriptor {
                            id: "video".into(),
                            stream_format: "mp4".into(),
                            language: "en".into(),
                            description: "Main video".into(),
                        },
                        AdaptationSetDescriptor {
                            id: "audio".into(),
                            stream_format: "mp4".into(),
                            language: "en".into(),
                            description: "Main audio".into(),
                        },
                    ],
                },
                PeriodDescriptor {
                    id: "p2".into(),
                    sets: vec![AdaptationSetDescriptor {
                        id: "video2".into(),
                        stream_format: "mp4".into(),
                        language: "en".into(),
                        description: "Period 2".into(),
                    }],
                },
            ],
        });
        let factory = Box::new(MockFactory {
            stream_duration: vlc_tick_from_sec(120),
        });
        let config = AdaptiveConfig {
            adaptive_bw: 500,
            adaptive_max_width: 1920,
            adaptive_max_height: 0,
            preferred_resolution: -1,
            adaptive_live_delay_ms: 4000,
            adaptive_max_buffer_ms: 15000,
        };
        let mgr = PlaylistManager::new(
            playlist,
            factory,
            LogicType::FixedRate,
            config,
            output.clone(),
        )
        .with_wait_timeout(Duration::ZERO);
        (mgr, output)
    }

    #[test]
    fn test_logic_and_buffering_config_creation() {
        let cfg = AdaptiveConfig {
            adaptive_bw: 100,
            adaptive_max_width: 1280,
            adaptive_max_height: 0,
            preferred_resolution: 0,
            adaptive_live_delay_ms: 3500,
            adaptive_max_buffer_ms: 20000,
        };
        let logic = PlaylistManager::create_logic(LogicType::FixedRate, &cfg)
            .expect("fixed rate logic");
        assert_eq!(logic.fixed_rate_bps(), Some(100 * FIXED_RATE_BW_MULTIPLIER));
        assert_eq!(logic.max_device_resolution(), (1280, 1));

        let bl = PlaylistManager::create_buffering_logic(&cfg);
        assert_eq!(bl.user_live_delay(), vlc_tick_from_ms(3500));
        assert_eq!(bl.user_max_buffering(), vlc_tick_from_ms(20000));
    }

    #[test]
    fn test_init_bufferize_demux_and_seek_controls() {
        let (mgr, output) = make_test_manager(false);
        assert!(mgr.init(false));
        assert_eq!(mgr.stream_count(), 2);
        assert_eq!(mgr.get_active_streams_count(), 2);
        assert_eq!(mgr.get_min_ahead_time(), vlc_tick_from_ms(300));

        let status = mgr.bufferize(
            Times::default(),
            vlc_tick_from_sec(2),
            vlc_tick_from_sec(15),
            vlc_tick_from_sec(6),
        );
        assert_eq!(status, BufferingStatus::Full);
        assert_eq!(
            mgr.demux_snapshot().times.continuous,
            VLC_TICK_0 + vlc_tick_from_ms(500)
        );

        assert_eq!(mgr.do_demux_at(DEMUX_INCREMENT, 100), DemuxerStatus::Success);
        let controls = output.take_controls();
        assert!(matches!(
            controls.as_slice(),
            [EsOutControl::SetGroupPcr { group: 0, .. }]
        ));

        let len = mgr.do_control(DemuxQuery::GetLength).expect("get length");
        assert_eq!(
            len,
            DemuxControlValue::Length {
                length: vlc_tick_from_sec(120),
                live: false
            }
        );

        mgr.do_control(DemuxQuery::SetPosition {
            pos: 0.5,
            accurate: true,
        })
        .expect("seek by position");
        let seek_controls = output.take_controls();
        assert!(matches!(
            seek_controls.as_slice(),
            [EsOutControl::SetNextDisplayTime(_)]
        ));
    }

    #[test]
    fn test_sync_references_and_stream_priority_ordering() {
        let mut refs = SynchronizationReferences::new();
        let t1 = Times::new(SegmentTimes::new(10, 10, 10), 1000);
        refs.add_reference(1, t1);
        assert_eq!(refs.get_reference(1, 0), Some((1, t1)));

        let t2 = Times::new(SegmentTimes::new(20, 20, 20), 1000 + QUARTER_ROLL_TICKS + 1);
        refs.add_reference(1, t2);
        assert_eq!(refs.get_reference(1, 0), Some((1, t2)));

        let a = PrioritizedStream {
            index: 0,
            status: BufferingStatus::Lessthanmin,
            demuxed_amount: 500,
        };
        let b = PrioritizedStream {
            index: 1,
            status: BufferingStatus::Full,
            demuxed_amount: 100,
        };
        assert_eq!(stream_compare(&a, &b), std::cmp::Ordering::Less);
    }

    #[test]
    fn test_live_controls_and_run_step() {
        let (mgr, output) = make_test_manager(true);
        assert!(mgr.init(false));
        assert!(mgr.needs_update());
        assert_eq!(mgr.run_step(10_000), Some(BufferingStatus::Full));

        let cached = mgr.cached_snapshot();
        assert!(cached.b_live);
        assert_eq!(cached.playlist_length, vlc_tick_from_sec(120));

        mgr.do_control_at(DemuxQuery::SetPauseState(true), vlc_tick_from_sec(10))
            .expect("pause live");
        mgr.do_control_at(DemuxQuery::SetPauseState(false), vlc_tick_from_sec(12))
            .expect("resume live");
        let controls = output.take_controls();
        assert_eq!(controls, vec![EsOutControl::ResetPcr]);
    }
}
