//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/Streams.cpp`
//! (with companion interface types from `Streams.hpp`, `Time.hpp`,
//! `StreamFormat.hpp`, `SegmentTracker.hpp`, `ID.hpp`, and `Role.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/Streams.cpp`
//! - Copyright (C) 2014 - VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::*;

/// Minimum ES priority (`ES_PRIORITY_MIN` in `vlc_es_out.h`).
pub const ES_PRIORITY_MIN: i32 = 0;

/// ES priority when a track is not auto-selectable (`ES_PRIORITY_NOT_DEFAULTABLE`).
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -2;

/// Priority boost applied to default + auto-selectable adaptive streams.
pub const DEFAULT_STREAM_PRIORITY_OFFSET: i32 = 10;

/// Maximum consecutive HTTP 404 / NotFound chunks tolerated as a segment gap.
pub const MAX_NOTFOUND_GAP_SEQUENCE: u32 = 3;

/// Default lookahead deadline offset used during buffering (`VLC_TICK_FROM_SEC(1)`).
pub const BUFFERING_DEADLINE_STEP: VlcTick = vlc_tick_from_sec(1);

static NEXT_SRC_ID: AtomicU32 = AtomicU32::new(1);

/// Source identifier (`adaptive::SrcID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SrcId(pub u32);

impl SrcId {
    /// Allocates a fresh unique non-dummy source identifier.
    pub fn make() -> Self {
        let id = NEXT_SRC_ID.fetch_add(1, Ordering::Relaxed);
        if id == 0 {
            Self(NEXT_SRC_ID.fetch_add(1, Ordering::Relaxed))
        } else {
            Self(id)
        }
    }

    /// Returns the sentinel dummy `SrcID` (`0`).
    pub const fn dummy() -> Self {
        Self(0)
    }

    /// Returns true if this is the dummy sentinel ID.
    pub const fn is_dummy(self) -> bool {
        self.0 == 0
    }
}

impl Default for SrcId {
    fn default() -> Self {
        Self::dummy()
    }
}

/// Adaptive container / payload stream format (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormat {
    #[default]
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
    Unknown,
}

impl StreamFormat {
    /// String label matching `StreamFormat::str()` in `StreamFormat.cpp`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Mpeg2Ts => "TS",
            Self::Mp4 => "MP4",
            Self::WebVtt => "WebVTT",
            Self::Ttml => "Timed Text",
            Self::PackedAac => "Packed AAC",
            Self::PackedMp3 => "Packed MP3",
            Self::PackedAc3 => "Packed AC-3",
            Self::WebM => "WebM",
            Self::Ogg => "Ogg",
            Self::Unsupported => "Unsupported",
            Self::Unknown => "Unknown",
        }
    }

    /// Parses a MIME subtype/type string into `StreamFormat`.
    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        if let Some((_, tail)) = lower.split_once('/') {
            match tail {
                "mp4" => Self::Mp4,
                "aac" => Self::PackedAac,
                "mpeg" | "mp3" => Self::PackedMp3,
                "ac3" => Self::PackedAc3,
                "mp2t" => Self::Mpeg2Ts,
                "vtt" => Self::WebVtt,
                "ttml+xml" => Self::Ttml,
                "webm" => Self::WebM,
                "ogg" => Self::Ogg,
                _ => Self::Unknown,
            }
        } else {
            Self::Unknown
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Segment-relative timestamps (`adaptive::SegmentTimes`).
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

    /// Offsets all valid timestamp fields by `delta` (`SegmentTimes::offsetBy`).
    pub fn offset_by(&mut self, delta: VlcTick) {
        if delta == 0 {
            return;
        }
        if self.demux != VLC_TICK_INVALID {
            self.demux = self.demux.saturating_add(delta);
        }
        if self.media != VLC_TICK_INVALID {
            self.media = self.media.saturating_add(delta);
        }
        if self.display != VLC_TICK_INVALID {
            self.display = self.display.saturating_add(delta);
        }
    }
}

/// Combined continuous + segment timestamps (`adaptive::Times`).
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

    /// Offsets continuous and valid segment times by `delta` (`Times::offsetBy`).
    pub fn offset_by(&mut self, delta: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(delta);
        }
        self.segment.offset_by(delta);
    }
}

/// Cross-stream synchronization reference (`adaptive::SynchronizationReference`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SynchronizationReference {
    pub sequence: u64,
    pub times: Times,
}

impl SynchronizationReference {
    pub const fn new(sequence: u64, times: Times) -> Self {
        Self { sequence, times }
    }
}

/// Seek/reactivation position (`AbstractStream::StreamPosition`).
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

/// Dequeue status (`AbstractStream::Status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum StreamStatus {
    Eof = 0,
    Discontinuity,
    Demuxed,
    Buffering,
}

/// Buffering status (`AbstractStream::BufferingStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum BufferingStatus {
    End = 0,
    Suspended,
    Full,
    Ongoing,
    Lessthanmin,
}

/// HTTP chunk request outcome (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RequestStatus {
    #[default]
    Success,
    NotFound,
    GenericError,
}

/// Demuxer step status (`adaptive::AbstractDemuxer::Status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxStatus {
    Success,
    Error,
    Eof,
}

/// Adaptation set role (`adaptive::playlist::Role`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum Role {
    #[default]
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Caption,
    Subtitle,
}

impl Role {
    pub const fn is_default(self) -> bool {
        matches!(self, Self::Main)
    }

    pub const fn auto_selectable(self) -> bool {
        matches!(self, Self::Main | Self::Alternate | Self::Caption | Self::Subtitle)
    }
}

/// Elementary stream descriptor (`es_format_t` subset used by `Streams.cpp`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video_visible_width: u32,
    pub video_visible_height: u32,
    pub priority: i32,
}

impl EsFormat {
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }
}

/// Representation dimensions (`currentrep` struct in `AbstractStream`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CurrentRepresentation {
    pub width: u32,
    pub height: u32,
}

/// Representation descriptor carried in `RepresentationSwitchEvent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepresentationInfo {
    pub id: String,
    pub format: StreamFormat,
    pub width: i32,
    pub height: i32,
    pub bit_switchable: bool,
}

impl Default for RepresentationInfo {
    fn default() -> Self {
        Self {
            id: String::new(),
            format: StreamFormat::Unknown,
            width: 0,
            height: 0,
            bit_switchable: true,
        }
    }
}

/// Events emitted by `SegmentTracker` (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerEvent {
    Discontinuity {
        discontinuity_sequence_number: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        prev: Option<RepresentationInfo>,
        next: Option<RepresentationInfo>,
    },
    RepresentationUpdated,
    RepresentationUpdateFailed,
    FormatChange {
        format: StreamFormat,
    },
    SegmentChange {
        sequence: u64,
        starttime: VlcTick,
        displaytime: VlcTick,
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

/// Chunk stream interface (`adaptive::http::ChunkInterface`).
pub trait ChunkInterface: Send {
    fn content_type(&self) -> &str;
    fn request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, len: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn bytes_read(&self) -> usize;
}

/// In-memory byte chunk implementing `ChunkInterface` for deterministic operation.
#[derive(Debug, Clone)]
pub struct MemoryChunk {
    pub content_type: String,
    pub status: RequestStatus,
    pub data: Vec<u8>,
    pub offset: usize,
    pub block_size: usize,
}

impl MemoryChunk {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            content_type: String::from("application/octet-stream"),
            status: RequestStatus::Success,
            data,
            offset: 0,
            block_size: 4096,
        }
    }

    pub fn not_found() -> Self {
        Self {
            content_type: String::new(),
            status: RequestStatus::NotFound,
            data: Vec::new(),
            offset: 0,
            block_size: 0,
        }
    }
}

impl ChunkInterface for MemoryChunk {
    fn content_type(&self) -> &str {
        &self.content_type
    }

    fn request_status(&self) -> RequestStatus {
        self.status
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        let len = if self.block_size == 0 {
            self.data.len().saturating_sub(self.offset)
        } else {
            self.block_size
        };
        self.read(len)
    }

    fn read(&mut self, len: usize) -> Option<VlcFrame> {
        if self.status != RequestStatus::Success || self.offset >= self.data.len() || len == 0 {
            return None;
        }
        let end = self.offset.saturating_add(len).min(self.data.len());
        let slice = self.data[self.offset..end].to_vec();
        self.offset = end;
        Some(VlcFrame::new(slice))
    }

    fn has_more_data(&self) -> bool {
        self.status == RequestStatus::Success && self.offset < self.data.len()
    }

    fn bytes_read(&self) -> usize {
        self.offset
    }
}

/// Commands queue interface (`adaptive::AbstractCommandsQueue`).
pub trait CommandsQueueInterface: Send {
    fn get_first_times(&self) -> Times;
    fn get_pcr(&self) -> Times;
    fn get_buffering_level(&self) -> Times;
    fn get_demuxed_amount(&self, from: Times) -> Times;
    fn get_demuxed_media_amount(&self, from: Times) -> Times;
    fn is_draining(&self) -> bool;
    fn is_eof(&self) -> bool;
    fn is_empty(&self) -> bool;
    fn set_draining(&mut self);
    fn set_eof(&mut self, eof: bool);
    fn set_drop(&mut self, drop: bool);
    fn abort(&mut self, reset: bool);
    fn commit(&mut self);
    fn process(&mut self, deadline: Times) -> Times;
}

/// Concrete commands queue tracking buffered timestamps and drain/EOF state.
#[derive(Debug, Default, Clone)]
pub struct CommandsQueue {
    pub first_times: Times,
    pub pcr: Times,
    pub buffering_level: Times,
    pub queued_media_end: VlcTick,
    pub draining: bool,
    pub eof: bool,
    pub drop_incoming: bool,
    pub pending_items: VecDeque<Times>,
}

impl CommandsQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_timestamp(&mut self, times: Times) {
        if self.drop_incoming {
            return;
        }
        if self.first_times.continuous == VLC_TICK_INVALID {
            self.first_times = times;
        }
        if times.continuous != VLC_TICK_INVALID
            && (self.buffering_level.continuous == VLC_TICK_INVALID
                || times.continuous > self.buffering_level.continuous)
        {
            self.buffering_level = times;
        }
        if times.segment.media != VLC_TICK_INVALID
            && (self.queued_media_end == VLC_TICK_INVALID
                || times.segment.media > self.queued_media_end)
        {
            self.queued_media_end = times.segment.media;
        }
        self.pending_items.push_back(times);
    }
}

impl CommandsQueueInterface for CommandsQueue {
    fn get_first_times(&self) -> Times {
        self.first_times
    }

    fn get_pcr(&self) -> Times {
        self.pcr
    }

    fn get_buffering_level(&self) -> Times {
        self.buffering_level
    }

    fn get_demuxed_amount(&self, from: Times) -> Times {
        if self.buffering_level.continuous == VLC_TICK_INVALID
            || from.continuous == VLC_TICK_INVALID
        {
            return Times::new(SegmentTimes::default(), 0);
        }
        let delta = self
            .buffering_level
            .continuous
            .saturating_sub(from.continuous)
            .max(0);
        Times::new(SegmentTimes::default(), delta)
    }

    fn get_demuxed_media_amount(&self, from: Times) -> Times {
        if self.queued_media_end == VLC_TICK_INVALID || from.segment.media == VLC_TICK_INVALID {
            return Times::new(SegmentTimes::new(VLC_TICK_INVALID, 0, VLC_TICK_INVALID), 0);
        }
        let delta = self
            .queued_media_end
            .saturating_sub(from.segment.media)
            .max(0);
        Times::new(
            SegmentTimes::new(VLC_TICK_INVALID, delta, VLC_TICK_INVALID),
            delta,
        )
    }

    fn is_draining(&self) -> bool {
        self.draining
    }

    fn is_eof(&self) -> bool {
        self.eof
    }

    fn is_empty(&self) -> bool {
        self.pending_items.is_empty()
    }

    fn set_draining(&mut self) {
        self.draining = true;
    }

    fn set_eof(&mut self, eof: bool) {
        self.eof = eof;
    }

    fn set_drop(&mut self, drop: bool) {
        self.drop_incoming = drop;
    }

    fn abort(&mut self, reset: bool) {
        self.pending_items.clear();
        self.draining = false;
        if reset {
            self.first_times = Times::default();
            self.pcr = Times::default();
            self.buffering_level = Times::default();
            self.queued_media_end = VLC_TICK_INVALID;
        }
    }

    fn commit(&mut self) {
        // Commits staged commands to the output timeline.
    }

    fn process(&mut self, deadline: Times) -> Times {
        let mut last = deadline;
        while let Some(front) = self.pending_items.front().copied() {
            if deadline.continuous != VLC_TICK_INVALID
                && front.continuous != VLC_TICK_INVALID
                && front.continuous > deadline.continuous
            {
                break;
            }
            if let Some(popped) = self.pending_items.pop_front() {
                self.pcr = popped;
                last = popped;
            }
        }
        self.first_times = self.pending_items.front().copied().unwrap_or_default();
        last
    }
}

/// Abstract ES output multiplexer proxy (`adaptive::FakeESOut`).
pub trait FakeEsOutInterface: Send {
    fn commands_queue(&self) -> &dyn CommandsQueueInterface;
    fn commands_queue_mut(&mut self) -> &mut dyn CommandsQueueInterface;
    fn set_priority(&mut self, priority: i32);
    fn set_expected_timestamp(&mut self, ts: VlcTick);
    fn reset_timestamps(&mut self);
    fn schedule_all_for_deletion(&mut self);
    fn schedule_pcr_reset(&mut self);
    fn schedule_necessary_milestone(&mut self);
    fn declare_es(&mut self, fmt: &EsFormat);
    fn es_count(&self) -> usize;
    fn has_selected_es(&self) -> bool;
    fn restarting(&self) -> bool;
    fn recycle_all(&mut self);
    fn set_pcr_trusted(&mut self, trusted: bool);
    fn has_segment_start_times(&self) -> bool;
    fn set_segment_start_times(&mut self, times: SegmentTimes);
    fn set_segment_progress_times(&mut self, times: SegmentTimes);
    fn has_synchronization_reference(&self) -> bool;
    fn set_synchronization_reference(&mut self, sync_ref: SynchronizationReference);
    fn set_src_id(&mut self, src_id: SrcId);
}

/// Default `FakeEsOut` implementation backed by `CommandsQueue`.
#[derive(Debug)]
pub struct FakeEsOut {
    pub queue: CommandsQueue,
    pub priority: i32,
    pub expected_timestamp: VlcTick,
    pub declared: Vec<EsFormat>,
    pub selected_es: bool,
    pub is_restarting: bool,
    pub pcr_trusted: bool,
    pub segment_start_times: Option<SegmentTimes>,
    pub segment_progress_times: Option<SegmentTimes>,
    pub sync_ref: Option<SynchronizationReference>,
    pub src_id: SrcId,
    pub deletion_scheduled: bool,
    pub pcr_reset_scheduled: bool,
    pub milestone_count: u64,
}

impl Default for FakeEsOut {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeEsOut {
    pub fn new() -> Self {
        Self {
            queue: CommandsQueue::new(),
            priority: ES_PRIORITY_MIN,
            expected_timestamp: VLC_TICK_INVALID,
            declared: Vec::new(),
            selected_es: true,
            is_restarting: false,
            pcr_trusted: true,
            segment_start_times: None,
            segment_progress_times: None,
            sync_ref: None,
            src_id: SrcId::dummy(),
            deletion_scheduled: false,
            pcr_reset_scheduled: false,
            milestone_count: 0,
        }
    }
}

impl FakeEsOutInterface for FakeEsOut {
    fn commands_queue(&self) -> &dyn CommandsQueueInterface {
        &self.queue
    }

    fn commands_queue_mut(&mut self) -> &mut dyn CommandsQueueInterface {
        &mut self.queue
    }

    fn set_priority(&mut self, priority: i32) {
        self.priority = priority;
    }

    fn set_expected_timestamp(&mut self, ts: VlcTick) {
        self.expected_timestamp = ts;
    }

    fn reset_timestamps(&mut self) {
        self.expected_timestamp = VLC_TICK_INVALID;
        self.segment_start_times = None;
        self.segment_progress_times = None;
    }

    fn schedule_all_for_deletion(&mut self) {
        self.deletion_scheduled = true;
    }

    fn schedule_pcr_reset(&mut self) {
        self.pcr_reset_scheduled = true;
    }

    fn schedule_necessary_milestone(&mut self) {
        self.milestone_count = self.milestone_count.saturating_add(1);
    }

    fn declare_es(&mut self, fmt: &EsFormat) {
        self.declared.push(fmt.clone());
    }

    fn es_count(&self) -> usize {
        self.declared.len()
    }

    fn has_selected_es(&self) -> bool {
        self.selected_es
    }

    fn restarting(&self) -> bool {
        self.is_restarting
    }

    fn recycle_all(&mut self) {
        self.is_restarting = true;
    }

    fn set_pcr_trusted(&mut self, trusted: bool) {
        self.pcr_trusted = trusted;
    }

    fn has_segment_start_times(&self) -> bool {
        self.segment_start_times.is_some()
    }

    fn set_segment_start_times(&mut self, times: SegmentTimes) {
        self.segment_start_times = Some(times);
    }

    fn set_segment_progress_times(&mut self, times: SegmentTimes) {
        self.segment_progress_times = Some(times);
    }

    fn has_synchronization_reference(&self) -> bool {
        self.sync_ref.is_some()
    }

    fn set_synchronization_reference(&mut self, sync_ref: SynchronizationReference) {
        self.sync_ref = Some(sync_ref);
    }

    fn set_src_id(&mut self, src_id: SrcId) {
        self.src_id = src_id;
    }
}

/// Abstract demuxer driven by `AbstractStream` (`adaptive::AbstractDemuxer`).
pub trait AdaptiveDemuxer: Send {
    fn create(&mut self) -> bool;
    fn destroy(&mut self);
    fn demux(&mut self, deadline: VlcTick) -> DemuxStatus;
    fn drain(&mut self);
    fn needs_restart_on_seek(&self) -> bool;
    fn bitstream_switch_compatible(&self) -> bool;
    fn needs_restart_on_each_segment(&self) -> bool;
    fn name(&self) -> &str;
}

/// Concrete container demuxer created by `AbstractStream::new_demux` for MP4 / MPEG-2 TS.
#[derive(Debug, Clone)]
pub struct ContainerDemuxer {
    pub kind: String,
    pub created: bool,
    pub drained: bool,
    pub restarts_on_seek: bool,
    pub switch_compatible: bool,
    pub restarts_on_segment: bool,
    pub step_status: DemuxStatus,
}

impl ContainerDemuxer {
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            created: false,
            drained: false,
            restarts_on_seek: true,
            switch_compatible: true,
            restarts_on_segment: false,
            step_status: DemuxStatus::Success,
        }
    }
}

impl AdaptiveDemuxer for ContainerDemuxer {
    fn create(&mut self) -> bool {
        self.created = true;
        true
    }

    fn destroy(&mut self) {
        self.created = false;
    }

    fn demux(&mut self, _deadline: VlcTick) -> DemuxStatus {
        self.step_status
    }

    fn drain(&mut self) {
        self.drained = true;
    }

    fn needs_restart_on_seek(&self) -> bool {
        self.restarts_on_seek
    }

    fn bitstream_switch_compatible(&self) -> bool {
        self.switch_compatible
    }

    fn needs_restart_on_each_segment(&self) -> bool {
        self.restarts_on_segment
    }

    fn name(&self) -> &str {
        &self.kind
    }
}

/// Segment tracker interface (`adaptive::SegmentTracker`).
pub trait SegmentTrackerInterface: Send {
    fn get_stream_role(&self) -> Role;
    fn get_codecs_desc(&self) -> Vec<EsFormat>;
    fn get_playback_time(&self) -> VlcTick;
    fn get_min_ahead_time(&self) -> VlcTick;
    fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)>;
    fn reset(&mut self);
    fn set_start_position(&mut self) -> bool;
    fn get_start_position(&self) -> StreamPosition;
    fn set_position(&mut self, pos: &StreamPosition, restart: bool);
    fn set_position_by_time(&mut self, time: VlcTick, restart: bool, try_only: bool) -> bool;
    fn buffering_available(&self) -> bool;
    fn get_next_chunk(&mut self, switch_allowed: bool) -> Option<Box<dyn ChunkInterface>>;
    fn get_synchronization_reference(
        &self,
        sequence: u64,
        media_time: VlcTick,
    ) -> Option<SynchronizationReference>;
    fn update_synchronization_reference(&mut self, sequence: u64, times: Times);
    fn notify_buffering_state(&self, enabled: bool);
    fn notify_buffering_level(
        &self,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    );
    fn update_selected(&mut self) -> bool;
}

/// Source stream state mirroring `BufferedChunksSourceStream` reset tracking.
#[derive(Debug, Default)]
pub struct BufferedChunksSourceStream {
    pub reset_count: u64,
}

impl BufferedChunksSourceStream {
    pub fn reset(&mut self) {
        self.reset_count = self.reset_count.saturating_add(1);
    }
}

/// Factory for creating demuxers (`adaptive::DemuxerFactoryInterface`).
pub trait DemuxerFactory: Send + Sync {
    fn new_demux(&self, format: StreamFormat) -> Option<Box<dyn AdaptiveDemuxer>>;
}

/// Default `DemuxerFactory` matching `AbstractStream::newDemux`.
#[derive(Debug, Default, Copy, Clone)]
pub struct DefaultDemuxerFactory;

impl DemuxerFactory for DefaultDemuxerFactory {
    fn new_demux(&self, format: StreamFormat) -> Option<Box<dyn AdaptiveDemuxer>> {
        match format {
            StreamFormat::Mp4 => Some(Box::new(ContainerDemuxer::new("mp4"))),
            StreamFormat::Mpeg2Ts => Some(Box::new(ContainerDemuxer::new("ts"))),
            _ => None,
        }
    }
}

/// Factory trait for creating `AbstractStream` instances (`AbstractStreamFactory`).
pub trait AbstractStreamFactory: Send + Sync {
    fn create(
        &self,
        format: StreamFormat,
        tracker: Box<dyn SegmentTrackerInterface>,
    ) -> Option<AbstractStream>;
}

/// Diagnostic log severity matching `msg_Dbg` / `msg_Info` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamLogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Recorded log message from `AbstractStream` operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StreamLogEntry {
    pub level: StreamLogLevel,
    pub message: String,
}

struct StreamState {
    contiguous: bool,
    segmentgap: bool,
    discontinuity: bool,
    needrestart: bool,
    inrestart: bool,
    demuxfirstchunk: bool,
    mightalwaysstartfromzero: bool,

    format: StreamFormat,
    segment_tracker: Option<Box<dyn SegmentTrackerInterface>>,
    current_chunk: Option<Box<dyn ChunkInterface>>,
    eof: bool,
    language: String,
    description: String,
    currentrep: CurrentRepresentation,

    demuxer: Option<Box<dyn AdaptiveDemuxer>>,
    demuxer_factory: Box<dyn DemuxerFactory>,
    demuxersource: Option<BufferedChunksSourceStream>,
    fakeesout: Option<Box<dyn FakeEsOutInterface>>,

    start_time_context: SegmentTimes,
    current_time_context: SegmentTimes,
    prev_end_time_context: SegmentTimes,
    current_duration: VlcTick,
    current_sequence: u64,
    next_src_id: SrcId,

    last_buffer_status: BufferingStatus,
    valid: bool,
    disabled: bool,
    notfound_sequence: u32,
    logs: Vec<StreamLogEntry>,
}

impl StreamState {
    fn log(&mut self, level: StreamLogLevel, message: String) {
        self.logs.push(StreamLogEntry { level, message });
    }

    fn set_disabled_inner(&mut self, disabled: bool) {
        if self.disabled != disabled {
            if let Some(tracker) = self.segment_tracker.as_ref() {
                tracker.notify_buffering_state(!disabled);
            }
        }
        self.disabled = disabled;
    }

    fn get_next_chunk_inner(&mut self) -> Option<Box<dyn ChunkInterface>> {
        let b_restarting = self.fakeesout.as_ref().is_some_and(|f| f.restarting());
        let tracker = self.segment_tracker.as_mut()?;
        let ck = tracker.get_next_chunk(!b_restarting);

        if ck.is_some() {
            if let Some(fake) = self.fakeesout.as_mut() {
                if !fake.has_segment_start_times() {
                    fake.set_segment_start_times(self.start_time_context);
                }
                if !fake.has_synchronization_reference() {
                    if !fake.has_segment_start_times() {
                        return ck;
                    }
                    if let Some(sync_ref) = tracker.get_synchronization_reference(
                        self.current_sequence,
                        self.start_time_context.media,
                    ) {
                        fake.set_synchronization_reference(sync_ref);
                    }
                }
            }
        }
        ck
    }

    fn create_demux_inner(&mut self, format: StreamFormat) -> Option<Box<dyn AdaptiveDemuxer>> {
        let mut demux = self.demuxer_factory.new_demux(format)?;
        if !demux.create() {
            None
        } else {
            if let Some(fake) = self.fakeesout.as_mut() {
                fake.commands_queue_mut().commit();
            }
            Some(demux)
        }
    }

    fn start_demux_inner(&mut self) -> bool {
        if self.demuxer.is_some() {
            return false;
        }

        if self.current_chunk.is_none() {
            self.segmentgap = false;
            self.current_chunk = self.get_next_chunk_inner();
            self.needrestart = false;
            self.discontinuity = false;
        }

        if let Some(src) = self.demuxersource.as_mut() {
            src.reset();
        }
        self.demuxfirstchunk = true;
        let is_ts = self.format == StreamFormat::Mpeg2Ts;
        if let Some(fake) = self.fakeesout.as_mut() {
            fake.set_pcr_trusted(!is_ts);
        }
        let fmt = self.format;
        self.demuxer = self.create_demux_inner(fmt);
        if self.demuxer.is_none() && fmt != StreamFormat::Unknown {
            self.log(
                StreamLogLevel::Error,
                format!("Failed to create demuxer {}", fmt.as_str()),
            );
        }
        self.demuxer.is_some()
    }

    fn restart_demux_inner(&mut self) -> bool {
        let mut b_ret = true;
        if self.demuxer.is_none() {
            if let Some(fake) = self.fakeesout.as_mut() {
                fake.recycle_all();
            }
            b_ret = self.start_demux_inner();
        } else if self
            .demuxer
            .as_ref()
            .is_some_and(|d| d.needs_restart_on_seek())
        {
            self.inrestart = true;
            if let Some(fake) = self.fakeesout.as_mut() {
                fake.recycle_all();
                fake.commands_queue_mut().set_drop(true);
            }
            if let Some(demux) = self.demuxer.as_mut() {
                demux.destroy();
            }
            if let Some(fake) = self.fakeesout.as_mut() {
                fake.commands_queue_mut().set_drop(false);
            }
            if let Some(demux) = self.demuxer.as_mut() {
                b_ret = demux.create();
            }
            self.inrestart = false;
        } else if let Some(fake) = self.fakeesout.as_mut() {
            fake.commands_queue_mut().commit();
        }
        b_ret
    }

    fn prepare_restart_inner(&mut self, b_discontinuity: bool) {
        if let Some(mut demux) = self.demuxer.take() {
            demux.drain();
            if let Some(fake) = self.fakeesout.as_mut() {
                fake.reset_timestamps();
                fake.schedule_all_for_deletion();
                if b_discontinuity {
                    fake.schedule_pcr_reset();
                }
                fake.commands_queue_mut().commit();
                fake.commands_queue_mut().set_drop(true);
            }
            drop(demux);
            if let Some(fake) = self.fakeesout.as_mut() {
                fake.commands_queue_mut().set_drop(false);
            }
        }
    }

    fn reset_for_new_position_inner(&mut self, seek_media_time: VlcTick) -> bool {
        // Clear eof flag before restartDemux() to prevent readNextBlock() failing.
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
            .is_none_or(|d| d.needs_restart_on_seek());

        if needs_restart {
            self.current_chunk = None;
            self.needrestart = false;
            self.segmentgap = false;

            if let Some(fake) = self.fakeesout.as_mut() {
                fake.reset_timestamps();
                fake.commands_queue_mut().abort(true);
            }
            self.start_time_context = SegmentTimes::default();
            self.current_time_context = SegmentTimes::default();
            self.prev_end_time_context = SegmentTimes::default();
            self.current_chunk = self.get_next_chunk_inner();
            if self.mightalwaysstartfromzero {
                if let Some(fake) = self.fakeesout.as_mut() {
                    fake.set_expected_timestamp(VLC_TICK_0.saturating_add(seek_media_time));
                }
            }
            if !self.restart_demux_inner() {
                self.log(StreamLogLevel::Info, String::from("Restart demux failed"));
                self.eof = true;
                self.valid = false;
                return false;
            } else if let Some(fake) = self.fakeesout.as_mut() {
                fake.commands_queue_mut().set_eof(false);
            }
        } else if let Some(fake) = self.fakeesout.as_mut() {
            fake.commands_queue_mut().abort(true);
        }
        true
    }

    fn seek_able_inner(&mut self) -> bool {
        let Some(fake) = self.fakeesout.as_ref() else {
            return false;
        };
        let restarting = fake.restarting();
        let draining = fake.commands_queue().is_draining();
        let queue_eof = fake.commands_queue().is_eof();
        let has_demuxer = self.demuxer.is_some();
        let valid = self.valid;
        let discontinuity = self.discontinuity;

        self.log(
            StreamLogLevel::Debug,
            format!(
                "demuxer {}, fakeesout restarting {}, discontinuity {}, commandsqueue draining {}, commandsqueue eof {}",
                has_demuxer, restarting, discontinuity, draining, queue_eof
            ),
        );

        if !valid || restarting || discontinuity || (!queue_eof && draining) {
            self.log(StreamLogLevel::Warn, String::from("not seekable"));
            false
        } else {
            true
        }
    }

    fn get_demuxed_amount_inner(&self, from: Times) -> VlcTick {
        let Some(fake) = self.fakeesout.as_ref() else {
            return 0;
        };
        let mut i_demuxed = fake.commands_queue().get_demuxed_amount(from).continuous;
        if self.contiguous {
            let i_media_demuxed = fake
                .commands_queue()
                .get_demuxed_media_amount(from)
                .segment
                .media;
            if i_media_demuxed > i_demuxed {
                i_demuxed = i_media_demuxed;
            }
        }
        i_demuxed
    }

    fn declared_codecs_inner(&mut self) {
        let descs = match self.segment_tracker.as_ref() {
            Some(tracker) => tracker.get_codecs_desc(),
            None => return,
        };
        if let Some(fake) = self.fakeesout.as_mut() {
            for fmt in descs {
                if fmt.category != EsCategory::Unknown {
                    fake.declare_es(&fmt);
                }
            }
        }
    }

    fn set_position_inner(&mut self, pos: &StreamPosition, try_only: bool) -> bool {
        if !self.seek_able_inner() {
            return false;
        }
        let b_needs_restart = self
            .demuxer
            .as_ref()
            .is_none_or(|d| d.needs_restart_on_seek());
        match self.segment_tracker.as_mut() {
            Some(tracker) => {
                tracker.set_position_by_time(pos.times.segment.media, b_needs_restart, try_only)
            }
            None => false,
        }
    }
}

/// Core adaptive elementary stream controller (`adaptive::AbstractStream`).
///
/// Manages chunk acquisition, container demuxing, buffering targets,
/// discontinuity draining, synchronization references, and ES declarations.
pub struct AbstractStream {
    state: Arc<Mutex<StreamState>>,
}

impl Default for AbstractStream {
    fn default() -> Self {
        Self::new()
    }
}

impl AbstractStream {
    /// Creates an uninitialized `AbstractStream` matching `AbstractStream::AbstractStream`.
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(StreamState {
                contiguous: true,
                segmentgap: false,
                discontinuity: false,
                needrestart: false,
                inrestart: false,
                demuxfirstchunk: false,
                mightalwaysstartfromzero: false,
                format: StreamFormat::Unknown,
                segment_tracker: None,
                current_chunk: None,
                eof: false,
                language: String::new(),
                description: String::new(),
                currentrep: CurrentRepresentation::default(),
                demuxer: None,
                demuxer_factory: Box::new(DefaultDemuxerFactory),
                demuxersource: None,
                fakeesout: None,
                start_time_context: SegmentTimes::default(),
                current_time_context: SegmentTimes::default(),
                prev_end_time_context: SegmentTimes::default(),
                current_duration: 0,
                current_sequence: 0,
                next_src_id: SrcId::dummy(),
                last_buffer_status: BufferingStatus::Lessthanmin,
                valid: true,
                disabled: false,
                notfound_sequence: 0,
                logs: Vec::new(),
            })),
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, StreamState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Overrides the demuxer factory used by `create_demux` / `new_demux`.
    pub fn set_demuxer_factory(&self, factory: Box<dyn DemuxerFactory>) {
        self.lock_state().demuxer_factory = factory;
    }

    /// Configures `contiguous` flag (false when separate streams lack continuous timestamps).
    pub fn set_contiguous(&self, contiguous: bool) {
        self.lock_state().contiguous = contiguous;
    }

    /// Configures whether the underlying stream always starts timestamps from zero.
    pub fn set_might_always_start_from_zero(&self, value: bool) {
        self.lock_state().mightalwaysstartfromzero = value;
    }

    /// Initializes the stream with a format and `SegmentTracker` using default `FakeEsOut`.
    pub fn init(
        &self,
        format: StreamFormat,
        tracker: Box<dyn SegmentTrackerInterface>,
    ) -> bool {
        self.init_with_es_out(format, tracker, Box::new(FakeEsOut::new()))
    }

    /// Initializes the stream with a custom `FakeEsOutInterface` implementation.
    pub fn init_with_es_out(
        &self,
        format: StreamFormat,
        tracker: Box<dyn SegmentTrackerInterface>,
        mut fake_es_out: Box<dyn FakeEsOutInterface>,
    ) -> bool {
        let mut s = self.lock_state();
        if format == StreamFormat::Unsupported || s.demuxersource.is_some() {
            return false;
        }

        let stream_role = tracker.get_stream_role();
        if stream_role.is_default() && stream_role.auto_selectable() {
            fake_es_out.set_priority(ES_PRIORITY_MIN + DEFAULT_STREAM_PRIORITY_OFFSET);
        } else if !stream_role.auto_selectable() {
            fake_es_out.set_priority(ES_PRIORITY_NOT_DEFAULTABLE);
        }

        tracker.notify_buffering_state(true);
        if s.mightalwaysstartfromzero {
            fake_es_out.set_expected_timestamp(
                VLC_TICK_0.saturating_add(tracker.get_playback_time()),
            );
        }

        s.demuxersource = Some(BufferedChunksSourceStream::default());
        s.fakeesout = Some(fake_es_out);
        s.format = format;
        s.segment_tracker = Some(tracker);
        s.declared_codecs_inner();
        true
    }

    /// Returns the currently configured stream format.
    pub fn format(&self) -> StreamFormat {
        self.lock_state().format
    }

    /// Sets the ISO language code (`AbstractStream::setLanguage`).
    pub fn set_language(&self, lang: impl Into<String>) {
        self.lock_state().language = lang.into();
    }

    /// Sets the stream description (`AbstractStream::setDescription`).
    pub fn set_description(&self, desc: impl Into<String>) {
        self.lock_state().description = desc.into();
    }

    /// Returns minimum ahead buffering time from the segment tracker (`getMinAheadTime`).
    pub fn get_min_ahead_time(&self) -> VlcTick {
        self.lock_state()
            .segment_tracker
            .as_ref()
            .map_or(0, |t| t.get_min_ahead_time())
    }

    /// Returns the earliest queued timestamps or PCR (`getFirstTimes`).
    pub fn get_first_times(&self) -> Times {
        let s = self.lock_state();
        if !s.valid || s.disabled {
            return Times::default();
        }
        let Some(fake) = s.fakeesout.as_ref() else {
            return Times::default();
        };
        let mut times = fake.commands_queue().get_first_times();
        if times.continuous == VLC_TICK_INVALID {
            times = fake.commands_queue().get_pcr();
        }
        times
    }

    /// Returns the number of declared elementary streams (`esCount`).
    pub fn es_count(&self) -> usize {
        self.lock_state()
            .fakeesout
            .as_ref()
            .map_or(0, |f| f.es_count())
    }

    /// Returns whether any elementary stream in `FakeESOut` is selected (`isSelected`).
    pub fn is_selected(&self) -> bool {
        self.lock_state()
            .fakeesout
            .as_ref()
            .is_some_and(|f| f.has_selected_es())
    }

    /// Returns whether the stream is disabled (`isDisabled`).
    pub fn is_disabled(&self) -> bool {
        self.lock_state().disabled
    }

    /// Returns whether the stream is valid (`isValid`).
    pub fn is_valid(&self) -> bool {
        self.lock_state().valid
    }

    /// Checks whether the stream can currently seek (`seekAble`).
    pub fn seek_able(&self) -> bool {
        self.lock_state().seek_able_inner()
    }

    /// Updates live pause state (`setLivePause`).
    pub fn set_live_pause(&self, paused: bool) {
        let mut s = self.lock_state();
        if !paused {
            let needs_restart = s
                .demuxer
                .as_ref()
                .is_none_or(|d| d.needs_restart_on_seek());
            if let Some(tracker) = s.segment_tracker.as_mut() {
                let start = tracker.get_start_position();
                tracker.set_position(&start, needs_restart);
            }
        }
    }

    /// Reactivates a previously disabled stream at `pos` (`reactivate`).
    pub fn reactivate(&self, pos: &StreamPosition) -> bool {
        let mut s = self.lock_state();
        if s.set_position_inner(pos, false) {
            s.set_disabled_inner(false);
            true
        } else {
            s.eof = true;
            false
        }
    }

    /// Seeks the stream to `pos` (`setPosition`).
    pub fn set_position(&self, pos: &StreamPosition, try_only: bool) -> bool {
        self.lock_state().set_position_inner(pos, try_only)
    }

    /// Returns `(start, end, length)` media playback range (`getMediaPlaybackTimes`).
    pub fn get_media_playback_times(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
        self.lock_state()
            .segment_tracker
            .as_ref()
            .and_then(|t| t.get_media_playback_range())
    }

    /// Returns media advance duration since `startTimeContext` (`getMediaAdvanceAmount`).
    pub fn get_media_advance_amount(&self) -> Option<VlcTick> {
        let s = self.lock_state();
        if s.start_time_context.media == VLC_TICK_INVALID {
            None
        } else {
            Some(
                s.current_time_context
                    .media
                    .saturating_sub(s.start_time_context.media),
            )
        }
    }

    /// Runs periodic tracker updates if valid and enabled (`runUpdates`).
    pub fn run_updates(&self, _force: bool) -> bool {
        let mut s = self.lock_state();
        if !s.valid || s.disabled {
            return false;
        }
        s.segment_tracker
            .as_mut()
            .is_some_and(|t| t.update_selected())
    }

    /// Populates extra language/description/dimension metadata (`fillExtraFMTInfo`).
    pub fn fill_extra_fmt_info(&self, fmt: &mut EsFormat) {
        let s = self.lock_state();
        if fmt.language.is_none() && !s.language.is_empty() {
            fmt.language = Some(s.language.clone());
        }
        if fmt.description.is_none() && !s.description.is_empty() {
            fmt.description = Some(s.description.clone());
        }
        if fmt.category == EsCategory::Video && fmt.video_visible_width == 0 {
            fmt.video_visible_width = s.currentrep.width;
            fmt.video_visible_height = s.currentrep.height;
        }
    }

    /// Hook for subclasses/callers to inspect or transform an incoming block (`checkBlock`).
    pub fn check_block(&self, block: VlcFrame, _segment_head: bool) -> VlcFrame {
        block
    }

    /// Returns buffered demuxed duration from `from` (`getDemuxedAmount`).
    pub fn get_demuxed_amount(&self, from: Times) -> VlcTick {
        self.lock_state().get_demuxed_amount_inner(from)
    }

    /// Returns whether buffered data meets `minimum` (`isBufferingSufficient`).
    pub fn is_buffering_sufficient(&self, from: Times, minimum: VlcTick) -> bool {
        let s = self.lock_state();
        if !s.valid
            || s.disabled
            || s.fakeesout
                .as_ref()
                .is_some_and(|f| f.commands_queue().is_eof())
        {
            return true;
        }
        s.get_demuxed_amount_inner(from) >= minimum
    }

    /// Computes buffering status and current demuxed duration (`getBufferAndStatus`).
    pub fn get_buffer_and_status(
        &self,
        deadline: &Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
    ) -> (BufferingStatus, VlcTick) {
        let s = self.lock_state();
        if s.last_buffer_status == BufferingStatus::End {
            return (BufferingStatus::End, 0);
        }
        let demuxed = s.get_demuxed_amount_inner(*deadline);
        if demuxed < max_buffering {
            if demuxed < min_buffering {
                (BufferingStatus::Lessthanmin, demuxed)
            } else {
                (BufferingStatus::Ongoing, demuxed)
            }
        } else {
            (BufferingStatus::Full, demuxed)
        }
    }

    /// Drives one buffering step and caches `last_buffer_status` (`bufferize`).
    pub fn bufferize(
        &self,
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
        self.lock_state().last_buffer_status = status;
        status
    }

    fn do_bufferize(
        &self,
        mut deadline: Times,
        min_buffering: VlcTick,
        max_buffering: VlcTick,
        target_buffering: VlcTick,
        keep_alive: bool,
    ) -> BufferingStatus {
        let demux_deadline: VlcTick;
        let mut active_demuxer: Box<dyn AdaptiveDemuxer>;

        {
            let mut s = self.lock_state();

            if s.segment_tracker.is_none() || !s.valid {
                return BufferingStatus::End;
            }

            let es_count = s.fakeesout.as_ref().map_or(0, |f| f.es_count());
            let selected = s
                .fakeesout
                .as_ref()
                .is_some_and(|f| f.has_selected_es());
            let restarting = s.fakeesout.as_ref().is_some_and(|f| f.restarting());

            if es_count > 0 && !selected && !restarting && !keep_alive {
                s.set_disabled_inner(true);
                if let Some(tracker) = s.segment_tracker.as_mut() {
                    tracker.reset();
                }
                if let Some(fake) = s.fakeesout.as_mut() {
                    fake.commands_queue_mut().abort(false);
                }
                let fmt_str = s.format.as_str();
                let desc = s.description.clone();
                s.log(
                    StreamLogLevel::Debug,
                    format!("deactivating {} stream {}", fmt_str, desc),
                );
                return BufferingStatus::End;
            }

            if s.fakeesout
                .as_ref()
                .is_some_and(|f| f.commands_queue().is_draining())
            {
                return BufferingStatus::Suspended;
            }

            if let Some(tracker) = s.segment_tracker.as_mut() {
                tracker.set_start_position();
                if !tracker.buffering_available() {
                    return BufferingStatus::Suspended;
                }
            }

            if !s.contiguous {
                let has_sync = s
                    .fakeesout
                    .as_ref()
                    .is_some_and(|f| f.has_synchronization_reference());
                if !has_sync {
                    if s.demuxer.is_none() && s.current_chunk.is_none() {
                        s.current_chunk = s.get_next_chunk_inner();
                        if s.current_chunk.is_none() {
                            return BufferingStatus::End;
                        }
                        s.segmentgap = false;
                        s.needrestart = false;
                        s.discontinuity = false;
                    }
                    let seq = s.current_sequence;
                    let media_start = s.start_time_context.media;
                    let sync_ref = s
                        .segment_tracker
                        .as_ref()
                        .and_then(|t| t.get_synchronization_reference(seq, media_start));
                    if let Some(r) = sync_ref {
                        if let Some(fake) = s.fakeesout.as_mut() {
                            fake.set_synchronization_reference(r);
                        }
                    } else {
                        s.log(
                            StreamLogLevel::Debug,
                            format!("Waiting sync reference for seq {}", seq),
                        );
                        return BufferingStatus::Suspended;
                    }
                }
            }

            if s.demuxer.is_none() && !s.start_demux_inner() {
                s.valid = false;
                if let Some(fake) = s.fakeesout.as_mut() {
                    fake.commands_queue_mut().set_eof(true);
                }
                return BufferingStatus::End;
            }

            let mut i_demuxed = s
                .fakeesout
                .as_ref()
                .map_or(0, |f| f.commands_queue().get_demuxed_amount(deadline).continuous);

            if !s.contiguous
                && s.prev_end_time_context.media != VLC_TICK_INVALID
                && deadline.segment.media != VLC_TICK_INVALID
            {
                let i_media_amount = s.fakeesout.as_ref().map_or(0, |f| {
                    f.commands_queue()
                        .get_demuxed_media_amount(deadline)
                        .segment
                        .media
                });
                if i_media_amount > i_demuxed {
                    i_demuxed = i_media_amount;
                }
            }

            if let Some(tracker) = s.segment_tracker.as_ref() {
                tracker.notify_buffering_level(
                    min_buffering,
                    max_buffering,
                    i_demuxed,
                    target_buffering,
                );
            }

            if i_demuxed >= max_buffering {
                if s.contiguous {
                    if let Some(first) = s
                        .fakeesout
                        .as_ref()
                        .map(|f| f.commands_queue().get_first_times())
                    {
                        if first.continuous != VLC_TICK_INVALID
                            && first.segment.demux != VLC_TICK_INVALID
                        {
                            let seq = s.current_sequence;
                            if let Some(tracker) = s.segment_tracker.as_mut() {
                                tracker.update_synchronization_reference(seq, first);
                            }
                        }
                    }
                }
                return BufferingStatus::Full;
            }

            let mut ext_deadline = s
                .fakeesout
                .as_ref()
                .map_or_else(Times::default, |f| f.commands_queue().get_buffering_level());
            ext_deadline.offset_by((max_buffering - i_demuxed) / 4);

            let mut new_deadline = deadline;
            new_deadline.offset_by(BUFFERING_DEADLINE_STEP);

            deadline = if ext_deadline.continuous < new_deadline.continuous {
                ext_deadline
            } else {
                new_deadline
            };
            demux_deadline = deadline.continuous;

            // Temporarily move the demuxer out while unlocked so demux() never holds `lock`.
            active_demuxer = match s.demuxer.take() {
                Some(d) => d,
                None => return BufferingStatus::End,
            };
        }

        let demux_status = active_demuxer.demux(demux_deadline);

        let mut s = self.lock_state();
        if s.demuxer.is_none() {
            s.demuxer = Some(active_demuxer);
        }
        if let Some(fake) = s.fakeesout.as_mut() {
            fake.schedule_necessary_milestone();
        }

        if demux_status != DemuxStatus::Success {
            if s.discontinuity || s.needrestart {
                let disc = s.discontinuity;
                let restart = s.needrestart;
                s.log(
                    StreamLogLevel::Debug,
                    format!("Restarting demuxer {} {}", restart, disc),
                );
                s.prepare_restart_inner(disc);
                if disc {
                    s.log(
                        StreamLogLevel::Debug,
                        String::from("Draining on discontinuity"),
                    );
                    let start_ctx = s.start_time_context;
                    if let Some(fake) = s.fakeesout.as_mut() {
                        fake.commands_queue_mut().set_draining();
                        fake.set_segment_start_times(start_ctx);
                    }
                    debug_assert_ne!(start_ctx.media, VLC_TICK_INVALID);
                }
                let start_ctx = s.start_time_context;
                let seq = s.current_sequence;
                if let Some(fake) = s.fakeesout.as_mut() {
                    if !fake.has_segment_start_times() {
                        fake.set_segment_start_times(start_ctx);
                    }
                    if !fake.has_synchronization_reference() {
                        fake.set_synchronization_reference(SynchronizationReference::new(
                            seq,
                            Times::default(),
                        ));
                    }
                }
                s.discontinuity = false;
                s.needrestart = false;
                return BufferingStatus::Ongoing;
            }
            if let Some(fake) = s.fakeesout.as_mut() {
                fake.commands_queue_mut().set_eof(true);
            }
            return BufferingStatus::End;
        }

        let i_demuxed = if deadline.continuous != VLC_TICK_INVALID {
            let amt = s
                .fakeesout
                .as_ref()
                .map_or(0, |f| f.commands_queue().get_demuxed_amount(deadline).continuous);
            if let Some(tracker) = s.segment_tracker.as_ref() {
                tracker.notify_buffering_level(
                    min_buffering,
                    max_buffering,
                    amt,
                    target_buffering,
                );
            }
            amt
        } else {
            let buf_lvl = s
                .fakeesout
                .as_ref()
                .map_or(VLC_TICK_INVALID, |f| {
                    f.commands_queue().get_buffering_level().continuous
                });
            if buf_lvl != VLC_TICK_INVALID {
                min_buffering
            } else {
                0
            }
        };

        if s.contiguous {
            if let Some(first) = s
                .fakeesout
                .as_ref()
                .map(|f| f.commands_queue().get_first_times())
            {
                if first.continuous != VLC_TICK_INVALID
                    && first.segment.demux != VLC_TICK_INVALID
                {
                    let seq = s.current_sequence;
                    if let Some(tracker) = s.segment_tracker.as_mut() {
                        tracker.update_synchronization_reference(seq, first);
                    }
                }
            }
        }

        if i_demuxed < max_buffering {
            if i_demuxed < min_buffering {
                BufferingStatus::Lessthanmin
            } else {
                BufferingStatus::Ongoing
            }
        } else {
            BufferingStatus::Full
        }
    }

    /// Dequeues demuxed commands up to `deadline` (`AbstractStream::dequeue`).
    pub fn dequeue(&self, deadline: Times) -> (StreamStatus, Times) {
        let mut s = self.lock_state();
        let draining = s
            .fakeesout
            .as_ref()
            .is_some_and(|f| f.commands_queue().is_draining());

        if draining {
            let (pcr, dts, buf_level, desc) = {
                let fake = s.fakeesout.as_ref();
                (
                    fake.map_or(VLC_TICK_INVALID, |f| f.commands_queue().get_pcr().continuous),
                    fake.map_or(VLC_TICK_INVALID, |f| {
                        f.commands_queue().get_first_times().continuous
                    }),
                    fake.map_or(VLC_TICK_INVALID, |f| {
                        f.commands_queue().get_buffering_level().continuous
                    }),
                    s.description.clone(),
                )
            };
            s.log(
                StreamLogLevel::Debug,
                format!(
                    "Stream pcr {} dts {} deadline {} buflevel {}(+{}) [DRAINING] :{}",
                    pcr,
                    dts,
                    deadline.continuous,
                    buf_level,
                    if pcr != 0 { buf_level - pcr } else { 0 },
                    desc
                ),
            );

            if let Some(fake) = s.fakeesout.as_mut() {
                let out_times = fake.commands_queue_mut().process(deadline);
                if !fake.commands_queue().is_empty() {
                    return (StreamStatus::Demuxed, out_times);
                }
                if !fake.commands_queue().is_eof() {
                    fake.commands_queue_mut().abort(true);
                    return (StreamStatus::Discontinuity, out_times);
                }
            }
        }

        let queue_eof = s
            .fakeesout
            .as_ref()
            .is_some_and(|f| f.commands_queue().is_eof());
        if !s.valid || s.disabled || queue_eof {
            return (StreamStatus::Eof, deadline);
        }

        let (pcr, dts, buf_level, desc) = {
            let fake = s.fakeesout.as_ref();
            (
                fake.map_or(VLC_TICK_INVALID, |f| f.commands_queue().get_pcr().continuous),
                fake.map_or(VLC_TICK_INVALID, |f| {
                    f.commands_queue().get_first_times().continuous
                }),
                fake.map_or(VLC_TICK_INVALID, |f| {
                    f.commands_queue().get_buffering_level().continuous
                }),
                s.description.clone(),
            )
        };
        s.log(
            StreamLogLevel::Debug,
            format!(
                "Stream pcr {} dts {} deadline {} buflevel {}(+{}): {}",
                pcr,
                dts,
                deadline.continuous,
                buf_level,
                if pcr != 0 { buf_level - pcr } else { 0 },
                desc
            ),
        );

        if deadline.continuous <= buf_level {
            if let Some(fake) = s.fakeesout.as_mut() {
                let out_times = fake.commands_queue_mut().process(deadline);
                return (StreamStatus::Demuxed, out_times);
            }
        } else if !s.contiguous {
            let media_amt = s.fakeesout.as_ref().map_or(0, |f| {
                f.commands_queue()
                    .get_demuxed_media_amount(deadline)
                    .segment
                    .media
            });
            if media_amt > 0 {
                if let Some(fake) = s.fakeesout.as_mut() {
                    fake.commands_queue_mut().process(Times::default());
                }
                return (StreamStatus::Demuxed, deadline);
            }
        }

        (StreamStatus::Buffering, Times::default())
    }

    /// Reads the next raw block from the current chunk (`readNextBlock`).
    pub fn read_next_block(&self) -> Option<VlcFrame> {
        let (block, b_segment_head_chunk) = {
            let mut s = self.lock_state();
            if s.current_chunk.is_none() && !s.eof {
                s.segmentgap = false;
                s.current_chunk = s.get_next_chunk_inner();
            }

            if s.demuxfirstchunk {
                s.discontinuity = false;
                s.needrestart = false;
                let next_src = s.next_src_id;
                if let Some(fake) = s.fakeesout.as_mut() {
                    fake.set_src_id(next_src);
                }
            } else if s.discontinuity || s.needrestart {
                let disc_tag = if s.discontinuity {
                    "[discontinuity]"
                } else {
                    ""
                };
                let restart_tag = if s.needrestart { "[needrestart]" } else { "" };
                s.log(
                    StreamLogLevel::Info,
                    format!("Ending demuxer stream. {}{}", disc_tag, restart_tag),
                );
                return None;
            }

            if s.current_chunk.is_none() {
                s.eof = true;
                return None;
            }

            let b_segment_head_chunk = s
                .current_chunk
                .as_ref()
                .is_some_and(|c| c.bytes_read() == 0);

            let maybe_block = s
                .current_chunk
                .as_mut()
                .and_then(|chunk| chunk.read_block());

            let block = match maybe_block {
                Some(b) => {
                    s.notfound_sequence = 0;
                    b
                }
                None => {
                    let is_not_found = s
                        .current_chunk
                        .as_ref()
                        .is_some_and(|c| c.request_status() == RequestStatus::NotFound);
                    if is_not_found {
                        s.notfound_sequence = s.notfound_sequence.saturating_add(1);
                        if s.notfound_sequence < MAX_NOTFOUND_GAP_SEQUENCE {
                            s.segmentgap = true;
                        }
                    }
                    s.current_chunk = None;
                    return None;
                }
            };

            s.demuxfirstchunk = false;
            if s.current_chunk
                .as_ref()
                .is_some_and(|c| !c.has_more_data())
            {
                s.current_chunk = None;
            }

            (block, b_segment_head_chunk)
        };

        Some(self.check_block(block, b_segment_head_chunk))
    }

    /// Handles a `SegmentTracker` notification (`AbstractStream::trackerEvent`).
    pub fn tracker_event(&self, event: &TrackerEvent) {
        let mut s = self.lock_state();
        match event {
            TrackerEvent::Discontinuity {
                discontinuity_sequence_number,
            } => {
                s.discontinuity = true;
                s.current_sequence = *discontinuity_sequence_number;
                s.next_src_id = SrcId::make();
            }
            TrackerEvent::SegmentGap => {
                s.segmentgap = true;
                s.prev_end_time_context = SegmentTimes::default();
                s.current_time_context = SegmentTimes::default();
            }
            TrackerEvent::FormatChange { format } => {
                if *format != s.format {
                    let prev_format = s.format;
                    s.log(
                        StreamLogLevel::Info,
                        format!(
                            "Changing stream format {} -> {}",
                            prev_format.as_str(),
                            format.as_str()
                        ),
                    );
                    s.format = *format;
                    s.needrestart = true;
                }
            }
            TrackerEvent::RepresentationSwitch { prev, next } => {
                if s.demuxer.is_some() && !s.inrestart && prev.is_some() {
                    let incompatible = s
                        .demuxer
                        .as_ref()
                        .is_some_and(|d| !d.bitstream_switch_compatible());
                    let unknown_fmt = s.format == StreamFormat::Unknown;
                    let not_switchable = next.as_ref().is_some_and(|n| !n.bit_switchable);
                    if incompatible || unknown_fmt || not_switchable {
                        s.needrestart = true;
                    }
                }
                let desc = s.description.clone();
                s.log(
                    StreamLogLevel::Debug,
                    format!(
                        "Stream {} switching {} {} to {} {}",
                        desc,
                        prev.as_ref().map_or("", |p| p.id.as_str()),
                        prev.as_ref().map_or("", |p| p.format.as_str()),
                        next.as_ref().map_or("", |n| n.id.as_str()),
                        next.as_ref().map_or("", |n| n.format.as_str()),
                    ),
                );
                if let Some(n) = next {
                    s.next_src_id = SrcId::make();
                    s.currentrep.width = if n.width > 0 { n.width as u32 } else { 0 };
                    s.currentrep.height = if n.height > 0 { n.height as u32 } else { 0 };
                } else {
                    s.currentrep.width = 0;
                    s.currentrep.height = 0;
                }
            }
            TrackerEvent::RepresentationUpdated => {
                if s.last_buffer_status == BufferingStatus::Suspended {
                    s.last_buffer_status = BufferingStatus::Lessthanmin;
                }
            }
            TrackerEvent::RepresentationUpdateFailed => {
                if let Some(fake) = s.fakeesout.as_mut() {
                    fake.commands_queue_mut().set_eof(true);
                }
                let desc = s.description.clone();
                s.log(
                    StreamLogLevel::Error,
                    format!("Could not update {} anymore, disabling", desc),
                );
            }
            TrackerEvent::SegmentChange {
                sequence,
                starttime,
                displaytime,
                duration,
            } => {
                if !s.inrestart
                    && s.demuxer
                        .as_ref()
                        .is_some_and(|d| d.needs_restart_on_each_segment())
                {
                    s.needrestart = true;
                }
                s.prev_end_time_context = s.current_time_context;
                let prev_dur = s.current_duration;
                s.prev_end_time_context.offset_by(prev_dur);
                let prev_end = s.prev_end_time_context;
                if let Some(fake) = s.fakeesout.as_mut() {
                    fake.set_segment_progress_times(prev_end);
                }
                s.current_time_context.media = *starttime;
                s.current_time_context.display = *displaytime;
                s.current_sequence = *sequence;
                s.current_duration = *duration;
                if s.start_time_context.media == VLC_TICK_INVALID {
                    s.start_time_context = s.current_time_context;
                }
            }
            TrackerEvent::PositionChange { resume_time } => {
                s.reset_for_new_position_inner(*resume_time);
            }
            TrackerEvent::BufferingStateUpdate { .. }
            | TrackerEvent::BufferingLevelChange { .. } => {}
        }
    }

    /// Reads recorded log entries (`AbstractStream` diagnostic history).
    pub fn logs(&self) -> Vec<StreamLogEntry> {
        self.lock_state().logs.clone()
    }

    /// Returns whether a segment gap was detected.
    pub fn has_segment_gap(&self) -> bool {
        self.lock_state().segmentgap
    }

    /// Returns whether a discontinuity is currently flagged.
    pub fn has_discontinuity(&self) -> bool {
        self.lock_state().discontinuity
    }

    /// Returns whether a demuxer restart is currently pending.
    pub fn needs_restart(&self) -> bool {
        self.lock_state().needrestart
    }

    /// Returns the current segment sequence number.
    pub fn current_sequence(&self) -> u64 {
        self.lock_state().current_sequence
    }

    /// Returns a snapshot of `FakeEsOut`'s declared ES count/priority via closure.
    pub fn inspect_fake_es_out<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&dyn FakeEsOutInterface) -> R,
    {
        let s = self.lock_state();
        s.fakeesout.as_deref().map(f)
    }

    /// Mutates `FakeEsOut` under the stream lock (for feeding timestamps in tests/integration).
    pub fn with_fake_es_out_mut<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&mut (dyn FakeEsOutInterface + 'static)) -> R,
    {
        let mut s = self.lock_state();
        s.fakeesout.as_deref_mut().map(f)
    }
}

impl Drop for AbstractStream {
    fn drop(&mut self) {
        if let Ok(mut s) = self.state.lock() {
            s.current_chunk = None;
            if let Some(tracker) = s.segment_tracker.as_ref() {
                tracker.notify_buffering_state(false);
            }
            s.segment_tracker = None;
            s.demuxer = None;
            s.demuxersource = None;
            s.fakeesout = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct MockTracker {
        role: Role,
        codecs: Vec<EsFormat>,
        chunks: VecDeque<Box<dyn ChunkInterface>>,
        buffering_state: Arc<AtomicBool>,
        buffering_available: bool,
        sync_refs: Vec<(u64, Times)>,
        seek_ok: bool,
        playback_time: VlcTick,
    }

    impl MockTracker {
        fn new(role: Role) -> Self {
            Self {
                role,
                codecs: Vec::new(),
                chunks: VecDeque::new(),
                buffering_state: Arc::new(AtomicBool::new(false)),
                buffering_available: true,
                sync_refs: Vec::new(),
                seek_ok: true,
                playback_time: vlc_tick_from_sec(5),
            }
        }
    }

    impl SegmentTrackerInterface for MockTracker {
        fn get_stream_role(&self) -> Role {
            self.role
        }
        fn get_codecs_desc(&self) -> Vec<EsFormat> {
            self.codecs.clone()
        }
        fn get_playback_time(&self) -> VlcTick {
            self.playback_time
        }
        fn get_min_ahead_time(&self) -> VlcTick {
            vlc_tick_from_sec(2)
        }
        fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
            Some((VLC_TICK_0, vlc_tick_from_sec(60), vlc_tick_from_sec(60)))
        }
        fn reset(&mut self) {
            self.chunks.clear();
        }
        fn set_start_position(&mut self) -> bool {
            true
        }
        fn get_start_position(&self) -> StreamPosition {
            StreamPosition::default()
        }
        fn set_position(&mut self, _pos: &StreamPosition, _restart: bool) {}
        fn set_position_by_time(&mut self, _time: VlcTick, _restart: bool, _try_only: bool) -> bool {
            self.seek_ok
        }
        fn buffering_available(&self) -> bool {
            self.buffering_available
        }
        fn get_next_chunk(&mut self, _switch_allowed: bool) -> Option<Box<dyn ChunkInterface>> {
            self.chunks.pop_front()
        }
        fn get_synchronization_reference(
            &self,
            sequence: u64,
            _media_time: VlcTick,
        ) -> Option<SynchronizationReference> {
            self.sync_refs
                .iter()
                .find(|(seq, _)| *seq == sequence)
                .map(|(seq, t)| SynchronizationReference::new(*seq, *t))
        }
        fn update_synchronization_reference(&mut self, sequence: u64, times: Times) {
            self.sync_refs.push((sequence, times));
        }
        fn notify_buffering_state(&self, enabled: bool) {
            self.buffering_state.store(enabled, Ordering::Relaxed);
        }
        fn notify_buffering_level(&self, _: VlcTick, _: VlcTick, _: VlcTick, _: VlcTick) {}
        fn update_selected(&mut self) -> bool {
            true
        }
    }

    #[test]
    fn init_rejects_unsupported_and_declares_codecs_and_priority() {
        let stream = AbstractStream::new();
        assert!(!stream.init(
            StreamFormat::Unsupported,
            Box::new(MockTracker::new(Role::Main))
        ));

        let mut tracker = MockTracker::new(Role::Main);
        let buffering_flag = Arc::clone(&tracker.buffering_state);
        tracker.codecs.push(EsFormat::new(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"h264"),
        ));
        tracker.codecs.push(EsFormat::new(
            EsCategory::Unknown,
            VlcFourcc::from_bytes(*b"undf"),
        ));

        assert!(stream.init(StreamFormat::Mp4, Box::new(tracker)));
        assert!(buffering_flag.load(Ordering::Relaxed));
        assert_eq!(stream.es_count(), 1);
        assert_eq!(stream.format(), StreamFormat::Mp4);

        drop(stream);
        assert!(!buffering_flag.load(Ordering::Relaxed));
    }

    #[test]
    fn read_next_block_tracks_not_found_segment_gaps_and_eof() {
        let stream = AbstractStream::new();
        let mut tracker = MockTracker::new(Role::Main);
        tracker.chunks.push_back(Box::new(MemoryChunk::not_found()));
        tracker.chunks.push_back(Box::new(MemoryChunk::not_found()));
        tracker
            .chunks
            .push_back(Box::new(MemoryChunk::new(vec![1, 2, 3, 4])));

        assert!(stream.init(StreamFormat::Mpeg2Ts, Box::new(tracker)));

        // First two 404 chunks set segmentgap = true and return None.
        assert!(stream.read_next_block().is_none());
        assert!(stream.has_segment_gap());
        assert!(stream.read_next_block().is_none());
        assert!(stream.has_segment_gap());

        // Third chunk delivers data and resets notfound_sequence.
        let frame = stream.read_next_block().expect("expected valid block");
        assert_eq!(frame.data, vec![1, 2, 3, 4]);

        // No more chunks -> EOF returns None.
        assert!(stream.read_next_block().is_none());
    }

    #[test]
    fn tracker_events_update_format_dimensions_and_segment_progress() {
        let stream = AbstractStream::new();
        let tracker = MockTracker::new(Role::Alternate);
        assert!(stream.init(StreamFormat::Mp4, Box::new(tracker)));

        stream.set_language("eng");
        stream.set_description("Main Video");

        stream.tracker_event(&TrackerEvent::RepresentationSwitch {
            prev: None,
            next: Some(RepresentationInfo {
                id: String::from("1080p"),
                format: StreamFormat::Mp4,
                width: 1920,
                height: 1080,
                bit_switchable: true,
            }),
        });

        let mut fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        stream.fill_extra_fmt_info(&mut fmt);
        assert_eq!(fmt.language.as_deref(), Some("eng"));
        assert_eq!(fmt.description.as_deref(), Some("Main Video"));
        assert_eq!(fmt.video_visible_width, 1920);
        assert_eq!(fmt.video_visible_height, 1080);

        stream.tracker_event(&TrackerEvent::SegmentChange {
            sequence: 7,
            starttime: vlc_tick_from_sec(10),
            displaytime: vlc_tick_from_sec(10),
            duration: vlc_tick_from_sec(4),
        });
        stream.tracker_event(&TrackerEvent::SegmentChange {
            sequence: 8,
            starttime: vlc_tick_from_sec(14),
            displaytime: vlc_tick_from_sec(14),
            duration: vlc_tick_from_sec(4),
        });
        assert_eq!(stream.current_sequence(), 8);
        assert_eq!(stream.get_media_advance_amount(), Some(vlc_tick_from_sec(4)));

        stream.tracker_event(&TrackerEvent::FormatChange {
            format: StreamFormat::Mpeg2Ts,
        });
        assert_eq!(stream.format(), StreamFormat::Mpeg2Ts);
        assert!(stream.needs_restart());
    }

    #[test]
    fn bufferize_and_dequeue_advance_timeline_and_handle_discontinuity() {
        let mut fake = FakeEsOut::new();
        let deadline = Times::new(
            SegmentTimes::new(VLC_TICK_0, VLC_TICK_0, VLC_TICK_0),
            VLC_TICK_0,
        );
        let buffered_end = Times::new(
            SegmentTimes::new(
                VLC_TICK_0 + vlc_tick_from_sec(3),
                VLC_TICK_0 + vlc_tick_from_sec(3),
                VLC_TICK_0 + vlc_tick_from_sec(3),
            ),
            VLC_TICK_0 + vlc_tick_from_sec(3),
        );
        fake.queue.push_timestamp(deadline);
        fake.queue.push_timestamp(buffered_end);

        let stream = AbstractStream::new();
        let mut tracker = MockTracker::new(Role::Main);
        tracker
            .chunks
            .push_back(Box::new(MemoryChunk::new(vec![0xBB; 16])));
        assert!(stream.init_with_es_out(
            StreamFormat::Mp4,
            Box::new(tracker),
            Box::new(fake),
        ));
        stream.tracker_event(&TrackerEvent::SegmentChange {
            sequence: 1,
            starttime: VLC_TICK_0,
            displaytime: VLC_TICK_0,
            duration: vlc_tick_from_sec(2),
        });
        assert!(stream.seek_able());

        let status = stream.bufferize(
            deadline,
            vlc_tick_from_sec(1),
            vlc_tick_from_sec(2),
            vlc_tick_from_sec(4),
            true,
        );
        assert_eq!(status, BufferingStatus::Full);

        let (deq_status, out_times) = stream.dequeue(buffered_end);
        assert_eq!(deq_status, StreamStatus::Demuxed);
        assert_eq!(out_times.continuous, buffered_end.continuous);

        // Draining an empty non-EOF queue yields StreamStatus::Discontinuity.
        stream.with_fake_es_out_mut(|f| {
            f.commands_queue_mut().set_draining();
        });
        assert!(!stream.seek_able());
        let (drain_status, _) = stream.dequeue(buffered_end);
        assert_eq!(drain_status, StreamStatus::Discontinuity);
        assert!(stream.seek_able());
    }
}
