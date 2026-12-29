//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/Streams.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/Streams.hpp` (and supporting state machine
//!   contracts from `Streams.cpp`, `Time.hpp`, `StreamFormat.hpp`, `ID.hpp`,
//!   `SegmentTracker.hpp`, `plumbing/Demuxer.hpp`, and `plumbing/FakeESOut.hpp`)
//! - Copyright (C) 2014-2019 VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::prelude::{
    EsCategory, VLC_TICK_0, VLC_TICK_INVALID, VlcError, VlcFourcc, VlcFrame, VlcResult, VlcTick,
    vlc_tick_from_sec,
};

/// Default ES priority offset for default auto-selectable adaptive streams.
pub const ES_PRIORITY_MIN: i32 = 0;
/// Priority value for non-auto-selectable adaptive streams.
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -2;
/// Maximum consecutive HTTP 404 / NotFound chunk failures tolerated as a segment gap.
pub const MAX_NOTFOUND_GAP_SEQUENCE: u32 = 3;

static NEXT_SRC_ID: AtomicU32 = AtomicU32::new(1);

/// Adaptive container / elementary stream format (`adaptive::StreamFormat::Type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StreamFormatType {
    Unsupported,
    Mpeg2Ts,
    Mp4,
    WebM,
    Ogg,
    WebVtt,
    Ttml,
    PackedAac,
    PackedMp3,
    PackedAc3,
    #[default]
    Unknown,
}

/// Stream format wrapper (`adaptive::StreamFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Minimum peek buffer size required for format probing (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        let kind = if lower.contains("mp2t") || lower.contains("mpegurl") {
            StreamFormatType::Mpeg2Ts
        } else if lower.contains("mp4") || lower.contains("m4a") || lower.contains("m4v") {
            StreamFormatType::Mp4
        } else if lower.contains("webm") {
            StreamFormatType::WebM
        } else if lower.contains("ogg") {
            StreamFormatType::Ogg
        } else if lower.contains("vtt") {
            StreamFormatType::WebVtt
        } else if lower.contains("ttml") || lower.contains("xml") {
            StreamFormatType::Ttml
        } else if lower.contains("aac") {
            StreamFormatType::PackedAac
        } else if lower.contains("mpeg") || lower.contains("mp3") {
            StreamFormatType::PackedMp3
        } else if lower.contains("ac3") || lower.contains("ac-3") {
            StreamFormatType::PackedAc3
        } else {
            StreamFormatType::Unknown
        };
        Self { kind }
    }

    pub const fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Mpeg2Ts => "MPEG-2 TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "TTML",
            StreamFormatType::PackedAac => "Packed AAC",
            StreamFormatType::PackedMp3 => "Packed MP3",
            StreamFormatType::PackedAc3 => "Packed AC3",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

/// Segment timestamps across demux, media, and display domains (`adaptive::SegmentTimes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// Continuous + segment timestamp pair (`adaptive::Times`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Times {
    pub segment: SegmentTimes,
    pub continuous: VlcTick,
}

impl Default for Times {
    fn default() -> Self {
        Self {
            segment: SegmentTimes::default(),
            continuous: VLC_TICK_INVALID,
        }
    }
}

impl Times {
    pub const fn new(segment: SegmentTimes, continuous: VlcTick) -> Self {
        Self {
            segment,
            continuous,
        }
    }

    pub fn offset_by(&mut self, offset: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(offset);
        }
        self.segment.offset_by(offset);
    }
}

/// Synchronization reference `(sequence, Times)` (`adaptive::SynchronizationReference`).
pub type SynchronizationReference = (u64, Times);

/// Unique source identifier (`adaptive::SrcID`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SrcId(u32);

impl SrcId {
    pub const fn dummy() -> Self {
        Self(0)
    }

    pub fn make() -> Self {
        let id = NEXT_SRC_ID.fetch_add(1, Ordering::Relaxed).max(1);
        Self(id)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

/// Representation video dimensions stored on `AbstractStream::currentrep`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RepresentationDimensions {
    pub width: u32,
    pub height: u32,
}

/// Stream dequeue status (`AbstractStream::Status`, ordered by priority).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    Eof = 0,
    Discontinuity = 1,
    Demuxed = 2,
    Buffering = 3,
}

/// Stream buffering status (`AbstractStream::BufferingStatus`, ordered by priority).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferingStatus {
    End = 0,
    Suspended = 1,
    Full = 2,
    Ongoing = 3,
    Lessthanmin = 4,
}

/// Stream seek / resume position (`AbstractStream::StreamPosition`).
#[derive(Debug, Clone, Copy, PartialEq)]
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

impl StreamPosition {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Minimal elementary stream format metadata (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video_visible_width: u32,
    pub video_visible_height: u32,
}

/// Demux step result (`AbstractDemuxer::Status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemuxerStatus {
    Success,
    Error,
    Eof,
}

/// Chunk HTTP/transport status for gap handling in `read_next_block`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChunkRequestStatus {
    #[default]
    Ok,
    NotFound,
    OtherError,
}

/// A downloaded segment chunk unit (`http::ChunkInterface`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamChunk {
    pub data: Vec<u8>,
    pub bytes_read: usize,
    pub request_status: ChunkRequestStatus,
}

impl StreamChunk {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            bytes_read: 0,
            request_status: ChunkRequestStatus::Ok,
        }
    }

    pub fn not_found() -> Self {
        Self {
            data: Vec::new(),
            bytes_read: 0,
            request_status: ChunkRequestStatus::NotFound,
        }
    }

    pub fn has_more_data(&self) -> bool {
        self.bytes_read < self.data.len()
    }

    pub fn read_block(&mut self) -> Option<VlcFrame> {
        if self.bytes_read >= self.data.len() {
            return None;
        }
        let slice = self.data[self.bytes_read..].to_vec();
        self.bytes_read = self.data.len();
        Some(VlcFrame::new(slice))
    }
}

/// Tracker event variants (`adaptive::TrackerEvent` hierarchy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerEvent {
    Discontinuity {
        discontinuity_sequence_number: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        has_prev: bool,
        prev_id: String,
        prev_format: StreamFormat,
        has_next: bool,
        next_id: String,
        next_format: StreamFormat,
        next_width: u32,
        next_height: u32,
        adaptation_set_bit_switchable: bool,
    },
    RepresentationUpdated,
    RepresentationUpdateFailed,
    FormatChange(StreamFormat),
    SegmentChange {
        sequence: u64,
        displaytime: VlcTick,
        starttime: VlcTick,
        duration: VlcTick,
    },
    BufferingStateUpdate {
        enabled: bool,
    },
    BufferingLevelChange {
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    },
    PositionChange {
        resume_time: VlcTick,
    },
}

/// Interface for reading block frames (`adaptive::BlockStreamInterface`).
pub trait BlockStreamInterface {
    fn read_next_block(&mut self) -> Option<VlcFrame>;
}

/// Interface for enriching ES format descriptions (`adaptive::ExtraFMTInfoInterface`).
pub trait ExtraFmtInfoInterface {
    fn fill_extra_fmt_info(&self, fmt: &mut EsFormat);
}

/// Listener for segment tracker events (`adaptive::SegmentTrackerListenerInterface`).
pub trait SegmentTrackerListenerInterface {
    fn tracker_event(&mut self, event: &TrackerEvent);
}

/// Demuxer instance abstraction (`adaptive::AbstractDemuxer`).
pub trait AbstractDemuxer: Send {
    fn demux(&mut self, deadline: VlcTick) -> DemuxerStatus;
    fn drain(&mut self);
    fn create(&mut self) -> bool;
    fn destroy(&mut self);
    fn always_starts_from_zero(&self) -> bool {
        false
    }
    fn needs_restart_on_seek(&self) -> bool {
        false
    }
    fn bitstream_switch_compatible(&self) -> bool {
        true
    }
    fn needs_restart_on_each_segment(&self) -> bool {
        false
    }
}

/// Factory interface for creating demuxers (`adaptive::DemuxerFactoryInterface`).
pub trait DemuxerFactoryInterface {
    fn new_demux(&self, format: StreamFormat) -> Option<Box<dyn AbstractDemuxer>>;
}

/// Built-in container demuxer (`adaptive::Demuxer`).
#[derive(Debug, Clone)]
pub struct BuiltinDemuxer {
    pub name: &'static str,
    pub starts_from_zero: bool,
    pub reinits_on_seek: bool,
    pub always_restarts: bool,
    pub can_detect_switches: bool,
    pub eof: bool,
    pub active: bool,
}

impl BuiltinDemuxer {
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            starts_from_zero: false,
            reinits_on_seek: false,
            always_restarts: false,
            can_detect_switches: true,
            eof: false,
            active: false,
        }
    }
}

impl AbstractDemuxer for BuiltinDemuxer {
    fn demux(&mut self, _deadline: VlcTick) -> DemuxerStatus {
        if !self.active {
            return DemuxerStatus::Error;
        }
        if self.eof {
            return DemuxerStatus::Eof;
        }
        DemuxerStatus::Success
    }

    fn drain(&mut self) {
        self.eof = true;
    }

    fn create(&mut self) -> bool {
        self.active = true;
        self.eof = false;
        true
    }

    fn destroy(&mut self) {
        self.active = false;
    }

    fn always_starts_from_zero(&self) -> bool {
        self.starts_from_zero
    }

    fn needs_restart_on_seek(&self) -> bool {
        self.reinits_on_seek
    }

    fn bitstream_switch_compatible(&self) -> bool {
        self.can_detect_switches
    }

    fn needs_restart_on_each_segment(&self) -> bool {
        self.always_restarts
    }
}

/// Segment tracker interface required by `AbstractStream`.
pub trait SegmentTrackerPort: Send {
    fn get_codecs_desc(&self) -> Vec<EsFormat>;
    fn stream_role_default_auto_selectable(&self) -> (bool, bool);
    fn reset(&mut self);
    fn get_next_chunk(&mut self, switch_allowed: bool) -> Option<StreamChunk>;
    fn set_position_by_time(
        &mut self,
        time: VlcTick,
        restart_demux: bool,
        try_only: bool,
    ) -> bool;
    fn set_start_position(&mut self) -> bool;
    fn rewind_to_start_position(&mut self, restart_demux: bool);
    fn get_playback_time(&self) -> VlcTick;
    fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)>;
    fn get_min_ahead_time(&self) -> VlcTick;
    fn get_synchronization_reference(
        &self,
        seq: u64,
        media_time: VlcTick,
    ) -> Option<SynchronizationReference>;
    fn update_synchronization_reference(&mut self, seq: u64, times: Times);
    fn notify_buffering_state(&mut self, enabled: bool);
    fn notify_buffering_level(
        &mut self,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    );
    fn update_selected(&mut self) -> bool;
    fn buffering_available(&self) -> bool;
}

/// Queued command and ES-out state (`FakeESOut` + `AbstractCommandsQueue`).
#[derive(Debug, Clone)]
pub struct FakeEsOutState {
    pub es_count: usize,
    pub selected_es_count: usize,
    pub declared_codecs: Vec<EsFormat>,
    pub priority: i32,
    pub pcr_trusted: bool,
    pub restarting: bool,
    pub draining: bool,
    pub eof: bool,
    pub drop_commands: bool,
    pub queued_commands: VecDeque<Times>,
    pub pcr: Times,
    pub buffering_level: Times,
    pub expected_timestamp: Option<VlcTick>,
    pub segment_start_times: Option<SegmentTimes>,
    pub segment_progress_times: Option<SegmentTimes>,
    pub synchronization_reference: Option<SynchronizationReference>,
    pub src_id: SrcId,
}

impl Default for FakeEsOutState {
    fn default() -> Self {
        Self {
            es_count: 0,
            selected_es_count: 0,
            declared_codecs: Vec::new(),
            priority: ES_PRIORITY_MIN,
            pcr_trusted: true,
            restarting: false,
            draining: false,
            eof: false,
            drop_commands: false,
            queued_commands: VecDeque::new(),
            pcr: Times::default(),
            buffering_level: Times::default(),
            expected_timestamp: None,
            segment_start_times: None,
            segment_progress_times: None,
            synchronization_reference: None,
            src_id: SrcId::dummy(),
        }
    }
}

impl FakeEsOutState {
    pub fn get_first_times(&self) -> Times {
        self.queued_commands.front().copied().unwrap_or_default()
    }

    pub fn get_demuxed_amount(&self, from: Times) -> Times {
        if self.buffering_level.continuous == VLC_TICK_INVALID
            || from.continuous == VLC_TICK_INVALID
        {
            return Times::new(SegmentTimes::default(), 0);
        }
        let delta = self.buffering_level.continuous.saturating_sub(from.continuous).max(0);
        Times::new(SegmentTimes::default(), delta)
    }

    pub fn get_demuxed_media_amount(&self, from: Times) -> Times {
        if self.buffering_level.segment.media == VLC_TICK_INVALID
            || from.segment.media == VLC_TICK_INVALID
        {
            return Times::new(SegmentTimes::new(VLC_TICK_INVALID, 0, VLC_TICK_INVALID), 0);
        }
        let delta = self
            .buffering_level
            .segment
            .media
            .saturating_sub(from.segment.media)
            .max(0);
        Times::new(SegmentTimes::new(VLC_TICK_INVALID, delta, VLC_TICK_INVALID), 0)
    }

    pub fn process(&mut self, deadline: Times) -> Times {
        if deadline.continuous == VLC_TICK_INVALID {
            return deadline;
        }
        let mut last = self.pcr;
        while let Some(&front) = self.queued_commands.front() {
            if front.continuous == VLC_TICK_INVALID || front.continuous <= deadline.continuous {
                if let Some(cmd) = self.queued_commands.pop_front() {
                    last = cmd;
                    if cmd.continuous != VLC_TICK_INVALID {
                        self.pcr = cmd;
                    }
                }
            } else {
                break;
            }
        }
        last
    }

    pub fn abort(&mut self, reset_eof: bool) {
        self.queued_commands.clear();
        self.draining = false;
        self.buffering_level = Times::default();
        self.pcr = Times::default();
        if reset_eof {
            self.eof = false;
        }
    }

    pub fn reset_timestamps(&mut self) {
        self.expected_timestamp = None;
        self.segment_start_times = None;
        self.segment_progress_times = None;
    }

    pub fn recycle_all(&mut self) {
        self.queued_commands.clear();
        self.restarting = true;
    }
}

/// Abstract adaptive elementary stream (`adaptive::AbstractStream`).
pub struct AbstractStream {
    pub contiguous: bool,
    pub segmentgap: bool,
    pub discontinuity: bool,
    pub needrestart: bool,
    pub inrestart: bool,
    pub demuxfirstchunk: bool,
    pub mightalwaysstartfromzero: bool,

    pub format: StreamFormat,
    pub eof: bool,
    pub language: String,
    pub description: String,
    pub currentrep: RepresentationDimensions,

    pub start_time_context: SegmentTimes,
    pub current_time_context: SegmentTimes,
    pub prev_end_time_context: SegmentTimes,
    pub current_duration: VlcTick,
    pub current_sequence: u64,
    pub next_src_id: SrcId,

    segment_tracker: Option<Box<dyn SegmentTrackerPort>>,
    current_chunk: Option<StreamChunk>,
    demuxer: Option<Box<dyn AbstractDemuxer>>,
    demuxer_factory: Option<Box<dyn DemuxerFactoryInterface + Send>>,
    fake_es_out: Mutex<FakeEsOutState>,

    last_buffer_status: BufferingStatus,
    valid: AtomicBool,
    disabled: AtomicBool,
    notfound_sequence: u32,
}

impl Default for AbstractStream {
    fn default() -> Self {
        Self::new()
    }
}

impl AbstractStream {
    pub fn new() -> Self {
        Self {
            contiguous: true,
            segmentgap: false,
            discontinuity: false,
            needrestart: false,
            inrestart: false,
            demuxfirstchunk: false,
            mightalwaysstartfromzero: false,
            format: StreamFormat::new(StreamFormatType::Unknown),
            eof: false,
            language: String::new(),
            description: String::new(),
            currentrep: RepresentationDimensions::default(),
            start_time_context: SegmentTimes::default(),
            current_time_context: SegmentTimes::default(),
            prev_end_time_context: SegmentTimes::default(),
            current_duration: VLC_TICK_INVALID,
            current_sequence: 0,
            next_src_id: SrcId::dummy(),
            segment_tracker: None,
            current_chunk: None,
            demuxer: None,
            demuxer_factory: None,
            fake_es_out: Mutex::new(FakeEsOutState::default()),
            last_buffer_status: BufferingStatus::Lessthanmin,
            valid: AtomicBool::new(true),
            disabled: AtomicBool::new(false),
            notfound_sequence: 0,
        }
    }

    pub fn set_demuxer_factory(&mut self, factory: Box<dyn DemuxerFactoryInterface + Send>) {
        self.demuxer_factory = Some(factory);
    }

    pub fn init(
        &mut self,
        format: StreamFormat,
        mut tracker: Box<dyn SegmentTrackerPort>,
    ) -> bool {
        if format.kind() == StreamFormatType::Unsupported || self.segment_tracker.is_some() {
            return false;
        }

        let (is_default, auto_selectable) = tracker.stream_role_default_auto_selectable();
        let priority = if is_default && auto_selectable {
            ES_PRIORITY_MIN + 10
        } else if !auto_selectable {
            ES_PRIORITY_NOT_DEFAULTABLE
        } else {
            ES_PRIORITY_MIN
        };

        let playback_time = tracker.get_playback_time();
        let codecs = tracker.get_codecs_desc();
        tracker.notify_buffering_state(true);

        if let Ok(mut es_out) = self.fake_es_out.lock() {
            es_out.priority = priority;
            if self.mightalwaysstartfromzero {
                es_out.expected_timestamp = Some(VLC_TICK_0.saturating_add(playback_time));
            }
            for fmt in codecs {
                if fmt.category != EsCategory::Unknown {
                    es_out.declared_codecs.push(fmt);
                }
            }
        }

        self.format = format;
        self.segment_tracker = Some(tracker);
        true
    }

    pub fn set_language(&mut self, language: impl Into<String>) {
        self.language = language.into();
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    pub fn get_min_ahead_time(&self) -> VlcTick {
        self.segment_tracker
            .as_ref()
            .map_or(0, |tracker| tracker.get_min_ahead_time())
    }

    pub fn get_first_times(&self) -> Times {
        if !self.is_valid() || self.is_disabled() {
            return Times::default();
        }
        let Ok(es_out) = self.fake_es_out.lock() else {
            return Times::default();
        };
        let mut times = es_out.get_first_times();
        if times.continuous == VLC_TICK_INVALID {
            times = es_out.pcr;
        }
        times
    }

    pub fn es_count(&self) -> usize {
        self.fake_es_out
            .lock()
            .map(|es_out| es_out.es_count)
            .unwrap_or(0)
    }

    pub fn is_selected(&self) -> bool {
        self.fake_es_out
            .lock()
            .map(|es_out| es_out.selected_es_count > 0)
            .unwrap_or(false)
    }

    pub fn is_disabled(&self) -> bool {
        self.disabled.load(Ordering::Acquire)
    }

    pub fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Acquire)
    }

    pub fn set_live_pause(&mut self, paused: bool) {
        if !paused {
            let restart = self
                .demuxer
                .as_ref()
                .map_or(true, |d| d.needs_restart_on_seek());
            if let Some(tracker) = self.segment_tracker.as_mut() {
                tracker.rewind_to_start_position(restart);
            }
        }
    }

    pub fn get_demuxed_amount(&self, from: Times) -> VlcTick {
        let Ok(es_out) = self.fake_es_out.lock() else {
            return 0;
        };
        let mut demuxed = es_out.get_demuxed_amount(from).continuous;
        if self.contiguous {
            let media_demuxed = es_out.get_demuxed_media_amount(from).segment.media;
            if media_demuxed > demuxed {
                demuxed = media_demuxed;
            }
        }
        demuxed
    }

    pub fn is_buffering_sufficient(&self, from: Times, minimum: VlcTick) -> bool {
        if !self.is_valid() || self.is_disabled() {
            return true;
        }
        let is_eof = self
            .fake_es_out
            .lock()
            .map(|es_out| es_out.eof)
            .unwrap_or(true);
        if is_eof {
            return true;
        }
        self.get_demuxed_amount(from) >= minimum
    }

    pub fn get_buffer_and_status(
        &self,
        deadline: &Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
    ) -> (BufferingStatus, VlcTick) {
        if self.last_buffer_status == BufferingStatus::End {
            return (BufferingStatus::End, 0);
        }
        let demuxed = self.get_demuxed_amount(*deadline);
        let status = if demuxed < max_buffering {
            if demuxed < min_buffering {
                BufferingStatus::Lessthanmin
            } else {
                BufferingStatus::Ongoing
            }
        } else {
            BufferingStatus::Full
        };
        (status, demuxed)
    }

    pub fn bufferize(
        &mut self,
        deadline: Times,
        min_buffering: VlcTick,
        extra_buffering: VlcTick,
        target_buffering: VlcTick,
        keep_alive: bool,
    ) -> BufferingStatus {
        let status = self.do_bufferize(
            deadline,
            min_buffering,
            extra_buffering,
            target_buffering,
            keep_alive,
        );
        self.last_buffer_status = status;
        status
    }

    fn do_bufferize(
        &mut self,
        mut deadline: Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
        target_buffering: VlcTick,
        keep_alive: bool,
    ) -> BufferingStatus {
        if self.segment_tracker.is_none() || !self.is_valid() {
            return BufferingStatus::End;
        }

        let (es_count, selected, restarting, draining) = match self.fake_es_out.lock() {
            Ok(es_out) => (
                es_out.es_count,
                es_out.selected_es_count > 0,
                es_out.restarting,
                es_out.draining,
            ),
            Err(_) => return BufferingStatus::End,
        };

        if es_count > 0 && !selected && !restarting && !keep_alive {
            self.set_disabled(true);
            if let Some(tracker) = self.segment_tracker.as_mut() {
                tracker.reset();
            }
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.abort(false);
            }
            return BufferingStatus::End;
        }

        if draining {
            return BufferingStatus::Suspended;
        }

        let buffering_available = {
            let tracker = match self.segment_tracker.as_mut() {
                Some(t) => t,
                None => return BufferingStatus::End,
            };
            tracker.set_start_position();
            tracker.buffering_available()
        };

        if !buffering_available {
            return BufferingStatus::Suspended;
        }

        if !self.contiguous {
            let has_sync = self
                .fake_es_out
                .lock()
                .map(|es_out| es_out.synchronization_reference.is_some())
                .unwrap_or(false);
            if !has_sync {
                if self.demuxer.is_none() && self.current_chunk.is_none() {
                    self.current_chunk = self.get_next_chunk();
                    if self.current_chunk.is_none() {
                        return BufferingStatus::End;
                    }
                    self.segmentgap = false;
                    self.needrestart = false;
                    self.discontinuity = false;
                }
                let sync_ref = self.segment_tracker.as_ref().and_then(|t| {
                    t.get_synchronization_reference(
                        self.current_sequence,
                        self.start_time_context.media,
                    )
                });
                if let Some(r) = sync_ref {
                    if let Ok(mut es_out) = self.fake_es_out.lock() {
                        es_out.synchronization_reference = Some(r);
                    }
                } else {
                    return BufferingStatus::Suspended;
                }
            }
        }

        if self.demuxer.is_none() && !self.start_demux() {
            self.valid.store(false, Ordering::Release);
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.eof = true;
            }
            return BufferingStatus::End;
        }

        let mut demuxed = self.compute_current_demuxed(deadline);
        if let Some(tracker) = self.segment_tracker.as_mut() {
            tracker.notify_buffering_level(min_buffering, max_buffering, demuxed, target_buffering);
        }

        if demuxed < max_buffering {
            let mut ext_deadline = self
                .fake_es_out
                .lock()
                .map(|es_out| es_out.buffering_level)
                .unwrap_or_default();
            ext_deadline.offset_by((max_buffering - demuxed) / 4);

            let mut new_deadline = deadline;
            new_deadline.offset_by(vlc_tick_from_sec(1));

            deadline = if ext_deadline.continuous < new_deadline.continuous {
                ext_deadline
            } else {
                new_deadline
            };

            let demux_status = match self.demuxer.as_mut() {
                Some(d) => d.demux(deadline.continuous),
                None => DemuxerStatus::Error,
            };

            if demux_status != DemuxerStatus::Success {
                if self.discontinuity || self.needrestart {
                    let is_disc = self.discontinuity;
                    self.prepare_restart(is_disc);
                    if let Ok(mut es_out) = self.fake_es_out.lock() {
                        if is_disc {
                            es_out.draining = true;
                            es_out.segment_start_times = Some(self.start_time_context);
                        }
                        if es_out.segment_start_times.is_none() {
                            es_out.segment_start_times = Some(self.start_time_context);
                        }
                        if es_out.synchronization_reference.is_none() {
                            es_out.synchronization_reference =
                                Some((self.current_sequence, Times::default()));
                        }
                    }
                    self.discontinuity = false;
                    self.needrestart = false;
                    return BufferingStatus::Ongoing;
                }
                if let Ok(mut es_out) = self.fake_es_out.lock() {
                    es_out.eof = true;
                }
                return BufferingStatus::End;
            }

            if deadline.continuous != VLC_TICK_INVALID {
                demuxed = self
                    .fake_es_out
                    .lock()
                    .map(|es_out| es_out.get_demuxed_amount(deadline).continuous)
                    .unwrap_or(0);
                if let Some(tracker) = self.segment_tracker.as_mut() {
                    tracker.notify_buffering_level(
                        min_buffering,
                        max_buffering,
                        demuxed,
                        target_buffering,
                    );
                }
            } else if self
                .fake_es_out
                .lock()
                .map(|es_out| es_out.buffering_level.continuous != VLC_TICK_INVALID)
                .unwrap_or(false)
            {
                demuxed = min_buffering;
            }
        }

        let first = self
            .fake_es_out
            .lock()
            .map(|es_out| es_out.get_first_times())
            .unwrap_or_default();
        if self.contiguous
            && first.continuous != VLC_TICK_INVALID
            && first.segment.demux != VLC_TICK_INVALID
        {
            if let Some(tracker) = self.segment_tracker.as_mut() {
                tracker.update_synchronization_reference(self.current_sequence, first);
            }
        }

        if demuxed < max_buffering {
            if demuxed < min_buffering {
                BufferingStatus::Lessthanmin
            } else {
                BufferingStatus::Ongoing
            }
        } else {
            BufferingStatus::Full
        }
    }

    fn compute_current_demuxed(&self, deadline: Times) -> VlcTick {
        let Ok(es_out) = self.fake_es_out.lock() else {
            return 0;
        };
        let mut demuxed = es_out.get_demuxed_amount(deadline).continuous;
        if !self.contiguous
            && self.prev_end_time_context.media != VLC_TICK_INVALID
            && deadline.segment.media != VLC_TICK_INVALID
        {
            let media_amount = es_out.get_demuxed_media_amount(deadline).segment.media;
            if media_amount > demuxed {
                demuxed = media_amount;
            }
        }
        demuxed
    }

    pub fn dequeue(&mut self, deadline: Times) -> (Status, Times) {
        let Ok(mut es_out) = self.fake_es_out.lock() else {
            return (Status::Eof, deadline);
        };

        if es_out.draining {
            let times = es_out.process(deadline);
            if !es_out.queued_commands.is_empty() {
                return (Status::Demuxed, times);
            }
            if !es_out.eof {
                es_out.abort(true);
                return (Status::Discontinuity, times);
            }
        }

        if !self.is_valid() || self.is_disabled() || es_out.eof {
            return (Status::Eof, deadline);
        }

        let buffering_level = es_out.buffering_level.continuous;
        if deadline.continuous != VLC_TICK_INVALID && deadline.continuous <= buffering_level {
            let times = es_out.process(deadline);
            return (Status::Demuxed, times);
        } else if !self.contiguous && es_out.get_demuxed_media_amount(deadline).segment.media > 0 {
            es_out.process(Times::default());
            return (Status::Demuxed, deadline);
        }

        (Status::Buffering, Times::default())
    }

    /// Pushes a demuxed command timestamp into the stream's queue (helper for tests/drivers).
    pub fn push_demuxed_command(&mut self, times: Times) {
        if let Ok(mut es_out) = self.fake_es_out.lock() {
            if !es_out.drop_commands {
                es_out.queued_commands.push_back(times);
                es_out.buffering_level = times;
            }
        }
    }

    /// Configures simulated ES count / selected count in the fake ES-out.
    pub fn set_es_counts(&mut self, total: usize, selected: usize) {
        if let Ok(mut es_out) = self.fake_es_out.lock() {
            es_out.es_count = total;
            es_out.selected_es_count = selected;
        }
    }

    pub fn reactivate(&mut self, pos: &StreamPosition) -> bool {
        if self.set_position(pos, false) {
            self.set_disabled(false);
            true
        } else {
            self.eof = true;
            false
        }
    }

    pub fn set_position(&mut self, pos: &StreamPosition, try_only: bool) -> bool {
        if !self.seek_able() {
            return false;
        }
        let needs_restart = self
            .demuxer
            .as_ref()
            .map_or(true, |d| d.needs_restart_on_seek());
        self.segment_tracker.as_mut().map_or(false, |tracker| {
            tracker.set_position_by_time(pos.times.segment.media, needs_restart, try_only)
        })
    }

    pub fn get_media_playback_times(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
        self.segment_tracker
            .as_ref()
            .and_then(|tracker| tracker.get_media_playback_range())
    }

    pub fn get_media_advance_amount(&self) -> Option<VlcTick> {
        if self.start_time_context.media == VLC_TICK_INVALID
            || self.current_time_context.media == VLC_TICK_INVALID
        {
            return None;
        }
        Some(self.current_time_context.media - self.start_time_context.media)
    }

    pub fn run_updates(&mut self, _force: bool) -> bool {
        if !self.is_valid() || self.is_disabled() {
            return false;
        }
        self.segment_tracker
            .as_mut()
            .map_or(false, |tracker| tracker.update_selected())
    }

    pub fn seek_able(&self) -> bool {
        let Ok(es_out) = self.fake_es_out.lock() else {
            return false;
        };
        if !self.is_valid()
            || es_out.restarting
            || self.discontinuity
            || (!es_out.eof && es_out.draining)
        {
            return false;
        }
        true
    }

    pub fn set_disabled(&mut self, disabled: bool) {
        let prev = self.disabled.swap(disabled, Ordering::AcqRel);
        if prev != disabled {
            if let Some(tracker) = self.segment_tracker.as_mut() {
                tracker.notify_buffering_state(!disabled);
            }
        }
    }

    pub fn check_block(&mut self, block: VlcFrame, _segment_head: bool) -> Option<VlcFrame> {
        Some(block)
    }

    pub fn create_demux(&mut self, format: StreamFormat) -> Option<Box<dyn AbstractDemuxer>> {
        let mut demux = self.new_demux(format)?;
        if !demux.create() {
            return None;
        }
        Some(demux)
    }

    pub fn start_demux(&mut self) -> bool {
        if self.demuxer.is_some() {
            return false;
        }
        if self.current_chunk.is_none() {
            self.segmentgap = false;
            self.current_chunk = self.get_next_chunk();
            self.needrestart = false;
            self.discontinuity = false;
        }
        self.demuxfirstchunk = true;
        if let Ok(mut es_out) = self.fake_es_out.lock() {
            es_out.pcr_trusted = self.format.kind() != StreamFormatType::Mpeg2Ts;
        }
        self.demuxer = self.create_demux(self.format);
        self.demuxer.is_some()
    }

    pub fn restart_demux(&mut self) -> bool {
        if self.demuxer.is_none() {
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.recycle_all();
            }
            return self.start_demux();
        }
        let needs_restart = self
            .demuxer
            .as_ref()
            .map_or(false, |d| d.needs_restart_on_seek());
        if needs_restart {
            self.inrestart = true;
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.recycle_all();
                es_out.drop_commands = true;
            }
            if let Some(demuxer) = self.demuxer.as_mut() {
                demuxer.destroy();
            }
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.drop_commands = false;
            }
            let ok = self.demuxer.as_mut().map_or(false, |d| d.create());
            self.inrestart = false;
            return ok;
        }
        true
    }

    pub fn prepare_restart(&mut self, discontinuity: bool) {
        if let Some(mut demuxer) = self.demuxer.take() {
            demuxer.drain();
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.reset_timestamps();
                if discontinuity {
                    es_out.draining = true;
                }
                es_out.drop_commands = true;
            }
            demuxer.destroy();
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.drop_commands = false;
            }
        }
    }

    pub fn reset_for_new_position(&mut self, seek_media_time: VlcTick) -> bool {
        self.eof = false;
        self.demuxfirstchunk = true;
        self.notfound_sequence = 0;
        self.last_buffer_status = BufferingStatus::Lessthanmin;
        self.inrestart = false;
        self.needrestart = false;
        self.discontinuity = false;

        let needs_restart = self
            .demuxer
            .as_ref()
            .map_or(true, |d| d.needs_restart_on_seek());

        if needs_restart {
            self.current_chunk = None;
            self.needrestart = false;
            self.segmentgap = false;

            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.reset_timestamps();
                es_out.abort(true);
            }
            self.start_time_context = SegmentTimes::default();
            self.current_time_context = SegmentTimes::default();
            self.prev_end_time_context = SegmentTimes::default();
            self.current_chunk = self.get_next_chunk();

            if self.mightalwaysstartfromzero {
                if let Ok(mut es_out) = self.fake_es_out.lock() {
                    es_out.expected_timestamp =
                        Some(VLC_TICK_0.saturating_add(seek_media_time));
                }
            }

            if !self.restart_demux() {
                self.eof = true;
                self.valid.store(false, Ordering::Release);
                return false;
            }
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.eof = false;
            }
        } else if let Ok(mut es_out) = self.fake_es_out.lock() {
            es_out.abort(true);
        }

        true
    }

    pub fn get_next_chunk(&mut self) -> Option<StreamChunk> {
        let restarting = self
            .fake_es_out
            .lock()
            .map(|es_out| es_out.restarting)
            .unwrap_or(false);
        let chunk = self
            .segment_tracker
            .as_mut()?
            .get_next_chunk(!restarting)?;

        let (has_start, has_sync) = self
            .fake_es_out
            .lock()
            .map(|es_out| {
                (
                    es_out.segment_start_times.is_some(),
                    es_out.synchronization_reference.is_some(),
                )
            })
            .unwrap_or((false, false));

        if !has_start {
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.segment_start_times = Some(self.start_time_context);
            }
        }

        if !has_sync {
            if let Some(r) = self.segment_tracker.as_ref().and_then(|t| {
                t.get_synchronization_reference(
                    self.current_sequence,
                    self.start_time_context.media,
                )
            }) {
                if let Ok(mut es_out) = self.fake_es_out.lock() {
                    es_out.synchronization_reference = Some(r);
                }
            }
        }

        Some(chunk)
    }
}

impl BlockStreamInterface for AbstractStream {
    fn read_next_block(&mut self) -> Option<VlcFrame> {
        if self.current_chunk.is_none() && !self.eof {
            self.segmentgap = false;
            self.current_chunk = self.get_next_chunk();
        }

        if self.demuxfirstchunk {
            self.discontinuity = false;
            self.needrestart = false;
            if let Ok(mut es_out) = self.fake_es_out.lock() {
                es_out.src_id = self.next_src_id;
            }
        } else if self.discontinuity || self.needrestart {
            return None;
        }

        let mut chunk = match self.current_chunk.take() {
            Some(c) => c,
            None => {
                self.eof = true;
                return None;
            }
        };

        let segment_head_chunk = chunk.bytes_read == 0;
        let block = match chunk.read_block() {
            Some(b) => b,
            None => {
                if chunk.request_status == ChunkRequestStatus::NotFound {
                    self.notfound_sequence = self.notfound_sequence.saturating_add(1);
                    if self.notfound_sequence < MAX_NOTFOUND_GAP_SEQUENCE {
                        self.segmentgap = true;
                    }
                }
                return None;
            }
        };

        self.notfound_sequence = 0;
        self.demuxfirstchunk = false;

        if chunk.has_more_data() {
            self.current_chunk = Some(chunk);
        }

        self.check_block(block, segment_head_chunk)
    }
}

impl ExtraFmtInfoInterface for AbstractStream {
    fn fill_extra_fmt_info(&self, fmt: &mut EsFormat) {
        if fmt.language.is_none() && !self.language.is_empty() {
            fmt.language = Some(self.language.clone());
        }
        if fmt.description.is_none() && !self.description.is_empty() {
            fmt.description = Some(self.description.clone());
        }
        if fmt.category == EsCategory::Video && fmt.video_visible_width == 0 {
            fmt.video_visible_width = self.currentrep.width;
            fmt.video_visible_height = self.currentrep.height;
        }
    }
}

impl SegmentTrackerListenerInterface for AbstractStream {
    fn tracker_event(&mut self, event: &TrackerEvent) {
        match event {
            TrackerEvent::Discontinuity {
                discontinuity_sequence_number,
            } => {
                self.discontinuity = true;
                self.current_sequence = *discontinuity_sequence_number;
                self.next_src_id = SrcId::make();
            }
            TrackerEvent::SegmentGap => {
                self.segmentgap = true;
                self.prev_end_time_context = SegmentTimes::default();
                self.current_time_context = SegmentTimes::default();
            }
            TrackerEvent::FormatChange(new_format) => {
                if *new_format != self.format {
                    self.format = *new_format;
                    self.needrestart = true;
                }
            }
            TrackerEvent::RepresentationSwitch {
                has_prev,
                has_next,
                next_width,
                next_height,
                adaptation_set_bit_switchable,
                ..
            } => {
                if self.demuxer.is_some() && !self.inrestart && *has_prev {
                    let compat = self
                        .demuxer
                        .as_ref()
                        .map_or(false, |d| d.bitstream_switch_compatible());
                    if !compat
                        || self.format.kind() == StreamFormatType::Unknown
                        || (*has_next && !*adaptation_set_bit_switchable)
                    {
                        self.needrestart = true;
                    }
                }
                if *has_next {
                    self.next_src_id = SrcId::make();
                    self.currentrep.width = *next_width;
                    self.currentrep.height = *next_height;
                } else {
                    self.currentrep = RepresentationDimensions::default();
                }
            }
            TrackerEvent::RepresentationUpdated => {
                if self.last_buffer_status == BufferingStatus::Suspended {
                    self.last_buffer_status = BufferingStatus::Lessthanmin;
                }
            }
            TrackerEvent::RepresentationUpdateFailed => {
                if let Ok(mut es_out) = self.fake_es_out.lock() {
                    es_out.eof = true;
                }
            }
            TrackerEvent::SegmentChange {
                sequence,
                displaytime,
                starttime,
                duration,
            } => {
                if let Some(demuxer) = self.demuxer.as_ref() {
                    if demuxer.needs_restart_on_each_segment() && !self.inrestart {
                        self.needrestart = true;
                    }
                }
                self.prev_end_time_context = self.current_time_context;
                if self.current_duration != VLC_TICK_INVALID {
                    self.prev_end_time_context.offset_by(self.current_duration);
                }
                if let Ok(mut es_out) = self.fake_es_out.lock() {
                    es_out.segment_progress_times = Some(self.prev_end_time_context);
                }
                self.current_time_context.media = *starttime;
                self.current_time_context.display = *displaytime;
                self.current_sequence = *sequence;
                self.current_duration = *duration;
                if self.start_time_context.media == VLC_TICK_INVALID {
                    self.start_time_context = self.current_time_context;
                }
            }
            TrackerEvent::PositionChange { resume_time } => {
                self.reset_for_new_position(*resume_time);
            }
            TrackerEvent::BufferingStateUpdate { .. }
            | TrackerEvent::BufferingLevelChange { .. } => {}
        }
    }
}

impl DemuxerFactoryInterface for AbstractStream {
    fn new_demux(&self, format: StreamFormat) -> Option<Box<dyn AbstractDemuxer>> {
        if let Some(factory) = self.demuxer_factory.as_ref() {
            return factory.new_demux(format);
        }
        match format.kind() {
            StreamFormatType::Mp4 => Some(Box::new(BuiltinDemuxer::new("mp4"))),
            StreamFormatType::Mpeg2Ts => Some(Box::new(BuiltinDemuxer::new("ts"))),
            _ => None,
        }
    }
}

/// Abstract stream factory (`adaptive::AbstractStreamFactory`).
pub trait AbstractStreamFactory {
    fn create(
        &self,
        format: StreamFormat,
        tracker: Box<dyn SegmentTrackerPort>,
    ) -> VlcResult<AbstractStream>;
}

/// Default stream factory instantiating and initializing an `AbstractStream`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DefaultStreamFactory;

impl AbstractStreamFactory for DefaultStreamFactory {
    fn create(
        &self,
        format: StreamFormat,
        tracker: Box<dyn SegmentTrackerPort>,
    ) -> VlcResult<AbstractStream> {
        let mut stream = AbstractStream::new();
        if stream.init(format, tracker) {
            Ok(stream)
        } else {
            Err(VlcError::Unsupported(format!(
                "unsupported adaptive stream format: {format}"
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSegmentTracker {
        chunks: VecDeque<StreamChunk>,
        min_ahead: VlcTick,
        playback_time: VlcTick,
        buffering_ok: bool,
        sync_ref: Option<SynchronizationReference>,
        buffering_enabled: bool,
    }

    impl MockSegmentTracker {
        fn new() -> Self {
            Self {
                chunks: VecDeque::new(),
                min_ahead: vlc_tick_from_sec(2),
                playback_time: vlc_tick_from_sec(10),
                buffering_ok: true,
                sync_ref: Some((0, Times::default())),
                buffering_enabled: false,
            }
        }
    }

    impl SegmentTrackerPort for MockSegmentTracker {
        fn get_codecs_desc(&self) -> Vec<EsFormat> {
            vec![EsFormat {
                category: EsCategory::Video,
                codec: VlcFourcc::from_bytes(*b"h264"),
                ..EsFormat::default()
            }]
        }

        fn stream_role_default_auto_selectable(&self) -> (bool, bool) {
            (true, true)
        }

        fn reset(&mut self) {
            self.chunks.clear();
        }

        fn get_next_chunk(&mut self, _switch_allowed: bool) -> Option<StreamChunk> {
            self.chunks.pop_front()
        }

        fn set_position_by_time(
            &mut self,
            time: VlcTick,
            _restart_demux: bool,
            try_only: bool,
        ) -> bool {
            if !try_only {
                self.playback_time = time;
            }
            true
        }

        fn set_start_position(&mut self) -> bool {
            true
        }

        fn rewind_to_start_position(&mut self, _restart_demux: bool) {
            self.playback_time = 0;
        }

        fn get_playback_time(&self) -> VlcTick {
            self.playback_time
        }

        fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
            Some((0, vlc_tick_from_sec(60), vlc_tick_from_sec(60)))
        }

        fn get_min_ahead_time(&self) -> VlcTick {
            self.min_ahead
        }

        fn get_synchronization_reference(
            &self,
            _seq: u64,
            _media_time: VlcTick,
        ) -> Option<SynchronizationReference> {
            self.sync_ref
        }

        fn update_synchronization_reference(&mut self, seq: u64, times: Times) {
            self.sync_ref = Some((seq, times));
        }

        fn notify_buffering_state(&mut self, enabled: bool) {
            self.buffering_enabled = enabled;
        }

        fn notify_buffering_level(
            &mut self,
            _minimum: VlcTick,
            _maximum: VlcTick,
            _current: VlcTick,
            _target: VlcTick,
        ) {
        }

        fn update_selected(&mut self) -> bool {
            true
        }

        fn buffering_available(&self) -> bool {
            self.buffering_ok
        }
    }

    #[test]
    fn status_priorities_and_position_defaults() {
        assert!(Status::Eof < Status::Discontinuity);
        assert!(Status::Discontinuity < Status::Demuxed);
        assert!(Status::Demuxed < Status::Buffering);

        assert!(BufferingStatus::End < BufferingStatus::Suspended);
        assert!(BufferingStatus::Suspended < BufferingStatus::Full);
        assert!(BufferingStatus::Full < BufferingStatus::Ongoing);
        assert!(BufferingStatus::Ongoing < BufferingStatus::Lessthanmin);

        let pos = StreamPosition::new();
        assert_eq!(pos.number, u64::MAX);
        assert_eq!(pos.pos, -1.0);
        assert_eq!(pos.times.continuous, VLC_TICK_INVALID);
    }

    #[test]
    fn factory_init_and_extra_fmt_info() {
        let mut tracker = Box::new(MockSegmentTracker::new());
        tracker.chunks.push_back(StreamChunk::new(vec![1, 2, 3, 4]));

        let factory = DefaultStreamFactory;
        let unsupported = factory.create(
            StreamFormat::new(StreamFormatType::Unsupported),
            Box::new(MockSegmentTracker::new()),
        );
        assert!(unsupported.is_err());

        let mut stream = factory
            .create(StreamFormat::new(StreamFormatType::Mp4), tracker)
            .expect("mp4 stream should initialize");
        stream.set_language("eng");
        stream.set_description("Main Video");
        stream.tracker_event(&TrackerEvent::RepresentationSwitch {
            has_prev: false,
            prev_id: String::new(),
            prev_format: StreamFormat::default(),
            has_next: true,
            next_id: "rep1080".to_string(),
            next_format: StreamFormat::new(StreamFormatType::Mp4),
            next_width: 1920,
            next_height: 1080,
            adaptation_set_bit_switchable: true,
        });

        let mut fmt = EsFormat {
            category: EsCategory::Video,
            ..EsFormat::default()
        };
        stream.fill_extra_fmt_info(&mut fmt);
        assert_eq!(fmt.language.as_deref(), Some("eng"));
        assert_eq!(fmt.description.as_deref(), Some("Main Video"));
        assert_eq!(fmt.video_visible_width, 1920);
        assert_eq!(fmt.video_visible_height, 1080);
    }

    #[test]
    fn buffering_and_dequeue_state_transitions() {
        let mut tracker = Box::new(MockSegmentTracker::new());
        tracker.chunks.push_back(StreamChunk::new(vec![0xAA; 16]));

        let mut stream = DefaultStreamFactory
            .create(StreamFormat::new(StreamFormatType::Mpeg2Ts), tracker)
            .expect("ts stream should initialize");
        stream.set_es_counts(1, 1);

        let t0 = Times::new(
            SegmentTimes::new(vlc_tick_from_sec(1), vlc_tick_from_sec(1), VLC_TICK_INVALID),
            vlc_tick_from_sec(1),
        );
        let t5 = Times::new(
            SegmentTimes::new(vlc_tick_from_sec(5), vlc_tick_from_sec(5), VLC_TICK_INVALID),
            vlc_tick_from_sec(5),
        );
        stream.push_demuxed_command(t5);

        let (buf_status, amount) =
            stream.get_buffer_and_status(&t0, vlc_tick_from_sec(2), vlc_tick_from_sec(6));
        assert_eq!(amount, vlc_tick_from_sec(4));
        assert_eq!(buf_status, BufferingStatus::Ongoing);
        assert!(stream.is_buffering_sufficient(t0, vlc_tick_from_sec(4)));

        let (dq_status, out_times) = stream.dequeue(t5);
        assert_eq!(dq_status, Status::Demuxed);
        assert_eq!(out_times.continuous, vlc_tick_from_sec(5));

        let buf_after = stream.bufferize(
            t0,
            vlc_tick_from_sec(2),
            vlc_tick_from_sec(6),
            vlc_tick_from_sec(4),
            false,
        );
        assert_eq!(buf_after, BufferingStatus::Ongoing);
    }

    #[test]
    fn tracker_events_and_segment_gap_handling() {
        let mut tracker = Box::new(MockSegmentTracker::new());
        tracker.chunks.push_back(StreamChunk::not_found());
        tracker.chunks.push_back(StreamChunk::new(vec![1, 2, 3]));

        let mut stream = DefaultStreamFactory
            .create(StreamFormat::new(StreamFormatType::Mp4), tracker)
            .expect("mp4 stream should initialize");

        assert!(stream.read_next_block().is_none());
        assert!(stream.segmentgap);
        assert_eq!(stream.notfound_sequence, 1);

        let frame = stream
            .read_next_block()
            .expect("second chunk should yield frame");
        assert_eq!(frame.data, vec![1, 2, 3]);
        assert!(!stream.segmentgap);
        assert_eq!(stream.notfound_sequence, 0);

        stream.tracker_event(&TrackerEvent::SegmentChange {
            sequence: 7,
            displaytime: vlc_tick_from_sec(12),
            starttime: vlc_tick_from_sec(10),
            duration: vlc_tick_from_sec(2),
        });
        stream.tracker_event(&TrackerEvent::SegmentChange {
            sequence: 8,
            displaytime: vlc_tick_from_sec(14),
            starttime: vlc_tick_from_sec(12),
            duration: vlc_tick_from_sec(2),
        });
        assert_eq!(stream.get_media_advance_amount(), Some(vlc_tick_from_sec(2)));

        stream.tracker_event(&TrackerEvent::FormatChange(StreamFormat::new(
            StreamFormatType::Mpeg2Ts,
        )));
        assert!(stream.needrestart);
        assert_eq!(stream.format.kind(), StreamFormatType::Mpeg2Ts);
    }
}
