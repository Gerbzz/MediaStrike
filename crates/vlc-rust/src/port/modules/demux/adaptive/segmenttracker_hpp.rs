//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/SegmentTracker.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/SegmentTracker.hpp` (VideoLAN / VLC)
//! - Copyright (C) 2014 - VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines adaptive segment tracking positions, tracker event types and payloads,
//! listener interfaces, and the `SegmentTracker` state machine for selecting and
//! advancing media/init/index chunks across representations.

use crate::prelude::*;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

/// Scaled timestamp representation (`adaptive::stime_t`).
pub type ScaledTime = i64;

/// Rational timescale converter (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn scale(self) -> u64 {
        self.scale
    }

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    pub const fn to_time(self, t: ScaledTime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i64;
        if scale <= 0 {
            return 0;
        }
        let v = t / scale;
        let r = t % scale;
        v.saturating_mul(CLOCK_FREQ)
            .saturating_add(r.saturating_mul(CLOCK_FREQ) / scale)
    }

    pub const fn to_scaled(self, t: VlcTick) -> ScaledTime {
        let scale = self.scale as i64;
        let v = t / CLOCK_FREQ;
        let r = t % CLOCK_FREQ;
        v.saturating_mul(scale)
            .saturating_add(r.saturating_mul(scale) / CLOCK_FREQ)
    }
}

/// Demux, media, and display timestamps for a segment (`adaptive::SegmentTimes`).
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
            self.demux = self.demux.saturating_add(v);
        }
        if self.media != VLC_TICK_INVALID {
            self.media = self.media.saturating_add(v);
        }
        if self.display != VLC_TICK_INVALID {
            self.display = self.display.saturating_add(v);
        }
    }
}

/// Continuous timeline + segment timestamps (`adaptive::Times`).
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
            self.continuous = self.continuous.saturating_add(v);
        }
        self.segment.offset_by(v);
    }
}

/// Synchronization anchor pairing a discontinuity sequence number with `Times`.
pub type SynchronizationReference = (u64, Times);

/// Bounded ring of recent discontinuity synchronization references (`adaptive::SynchronizationReferences`).
#[derive(Debug, Clone, Default)]
pub struct SynchronizationReferences {
    refs: VecDeque<SynchronizationReference>,
}

impl SynchronizationReferences {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_reference(&mut self, seq: u64, t: Times) {
        const QUARTER_ROLL: VlcTick = (0x1_FFFF_FFFF_i64 * 100 / 9) >> 2;
        for (existing_seq, existing_times) in &mut self.refs {
            if *existing_seq == seq {
                if t.continuous.saturating_sub(existing_times.continuous) > QUARTER_ROLL {
                    *existing_times = t;
                }
                return;
            }
        }
        while self.refs.len() > 10 {
            self.refs.pop_back();
        }
        self.refs.push_front((seq, t));
    }

    pub fn get_reference(&self, seq: u64, _time: VlcTick) -> Option<SynchronizationReference> {
        self.refs.iter().find(|(s, _)| *s == seq).copied()
    }
}

/// Adaptive stream identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct AdaptiveId {
    id: String,
}

impl Default for AdaptiveId {
    fn default() -> Self {
        Self::from_u64(0)
    }
}

impl AdaptiveId {
    pub fn from_str(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    pub fn from_u64(id: u64) -> Self {
        Self { id: id.to_string() }
    }

    pub fn as_str(&self) -> &str {
        &self.id
    }

    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id)
    }
}

/// Container / elementary stream format variants (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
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

/// Detected media format for adaptive chunks (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl Default for StreamFormat {
    fn default() -> Self {
        Self {
            kind: StreamFormatType::Unsupported,
        }
    }
}

impl StreamFormat {
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.trim().to_ascii_lowercase();
        let kind = if lower.contains("mp2t") {
            StreamFormatType::Mpeg2Ts
        } else if lower.contains("mp4") {
            StreamFormatType::Mp4
        } else if lower.contains("webm") {
            StreamFormatType::WebM
        } else if lower.contains("ogg") {
            StreamFormatType::Ogg
        } else if lower.contains("vtt") {
            StreamFormatType::WebVtt
        } else if lower.contains("ttml") {
            StreamFormatType::Ttml
        } else if lower.contains("aac") {
            StreamFormatType::PackedAac
        } else if lower.contains("mpeg") || lower.contains("mp3") {
            StreamFormatType::PackedMp3
        } else if lower.contains("ac3") {
            StreamFormatType::PackedAc3
        } else {
            StreamFormatType::Unknown
        };
        Self { kind }
    }

    pub fn probe(data: &[u8]) -> Self {
        let kind = if data.len() >= 189 && data[0] == 0x47 && data[188] == 0x47
        {
            StreamFormatType::Mpeg2Ts
        } else if data.len() >= 8
            && matches!(&data[4..8], b"ftyp" | b"styp" | b"moof" | b"moov")
        {
            StreamFormatType::Mp4
        } else if data.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
            StreamFormatType::WebM
        } else if data.starts_with(b"OggS") {
            StreamFormatType::Ogg
        } else if data.starts_with(b"WEBVTT") {
            StreamFormatType::WebVtt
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

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

/// Adaptation set role (`adaptive::playlist::Role::Value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum RoleValue {
    #[default]
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Caption,
    Subtitle,
}

/// Stream selection role (`adaptive::playlist::Role`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Role {
    value: RoleValue,
}

impl Role {
    pub const fn new(value: RoleValue) -> Self {
        Self { value }
    }

    pub const fn value(self) -> RoleValue {
        self.value
    }

    pub const fn is_default(self) -> bool {
        matches!(self.value, RoleValue::Main)
    }

    pub const fn auto_selectable(self) -> bool {
        matches!(
            self.value,
            RoleValue::Main | RoleValue::Alternate | RoleValue::Dub
        )
    }
}

/// Elementary codec description (`adaptive::playlist::CodecDescription`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecDescription {
    pub codec: String,
    pub category: EsCategory,
    pub fourcc: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub description: String,
    pub language: String,
    pub channels: u32,
    pub frame_rate: VlcRational,
    pub sample_rate: VlcRational,
}

/// List of codec descriptions (`adaptive::playlist::CodecDescriptionList`).
pub type CodecDescriptionList = Vec<CodecDescription>;

/// Shared adaptive session resources (`adaptive::SharedResources`).
#[derive(Debug, Clone, Default)]
pub struct SharedResources {
    pub metadata: VlcMeta,
}

impl SharedResources {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Abstract media chunk interface (`adaptive::http::ChunkInterface`).
pub trait ChunkInterface: Send {
    fn get_stream_format(&self) -> StreamFormat;
    fn set_stream_format(&mut self, format: StreamFormat);
    fn get_content_type(&self) -> &str;
    fn peek(&mut self) -> &[u8];
    fn is_discontinuity(&self) -> bool;
    fn discontinuity_sequence_number(&self) -> u64;
}

/// Concrete adaptive segment chunk (`adaptive::playlist::SegmentChunk`).
#[derive(Debug, Clone, Default)]
pub struct SegmentChunk {
    pub format: StreamFormat,
    pub content_type: String,
    pub data: Vec<u8>,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
}

impl ChunkInterface for SegmentChunk {
    fn get_stream_format(&self) -> StreamFormat {
        self.format
    }

    fn set_stream_format(&mut self, format: StreamFormat) {
        self.format = format;
    }

    fn get_content_type(&self) -> &str {
        &self.content_type
    }

    fn peek(&mut self) -> &[u8] {
        let end = self.data.len().min(StreamFormat::PEEK_SIZE);
        &self.data[..end]
    }

    fn is_discontinuity(&self) -> bool {
        self.discontinuity
    }

    fn discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }
}

/// Result of preparing a segment chunk for a given tracker position.
#[derive(Debug, Clone)]
pub struct PreparedSegment {
    pub chunk: SegmentChunk,
    pub actual_number: u64,
    pub start_time: VlcTick,
    pub duration: VlcTick,
    pub display_time: VlcTick,
    pub gap: bool,
    pub is_init: bool,
    pub is_index: bool,
}

/// Representation playlist interface (`adaptive::playlist::BaseRepresentation`).
pub trait Representation: Send + Sync {
    fn id(&self) -> &AdaptiveId;
    fn get_codecs_desc(&self, descs: &mut CodecDescriptionList);
    fn needs_update(&self, number: u64) -> bool;
    fn run_local_updates(&self, resources: &SharedResources) -> bool;
    fn schedule_next_update(&self, number: u64, updated: bool);
    fn can_no_longer_update(&self) -> bool;
    fn needs_index(&self) -> bool;
    fn translate_segment_number(&self, number: u64, from: &dyn Representation) -> u64;
    fn get_min_ahead_time(&self, number: u64) -> VlcTick;
    fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)>;
    fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)>;
    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64>;
    fn prepare_chunk(
        &self,
        resources: &SharedResources,
        number: u64,
        init_sent: bool,
        index_sent: bool,
    ) -> Option<PreparedSegment>;
}

/// Adaptation set interface (`adaptive::playlist::BaseAdaptationSet`).
pub trait AdaptationSet: Send + Sync {
    fn id(&self) -> &AdaptiveId;
    fn role(&self) -> &Role;
    fn is_segment_aligned(&self) -> bool;
    fn is_live(&self) -> bool;
}

/// Adaptation selection logic (`adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic: SegmentTrackerListener + Send {
    fn get_next_representation(
        &self,
        adaptation_set: &dyn AdaptationSet,
        current: Option<&Arc<dyn Representation>>,
    ) -> Option<Arc<dyn Representation>>;
}

/// Buffering policy interface (`adaptive::logic::AbstractBufferingLogic`).
pub trait BufferingLogic: Send + Sync {
    fn get_start_segment_number(&self, rep: &dyn Representation) -> u64;
}

/// Event discriminant (`adaptive::TrackerEvent::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackerEventType {
    Discontinuity,
    SegmentGap,
    RepresentationSwitch,
    RepresentationUpdated,
    RepresentationUpdateFailed,
    FormatChange,
    SegmentChange,
    BufferingStateUpdate,
    BufferingLevelChange,
    PositionChange,
}

/// Discontinuity boundary notification (`adaptive::DiscontinuityEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DiscontinuityEvent {
    pub discontinuity_sequence_number: u64,
}

impl DiscontinuityEvent {
    pub const fn new(discontinuity_sequence_number: u64) -> Self {
        Self {
            discontinuity_sequence_number,
        }
    }
}

/// Gap in segment sequence notification (`adaptive::SegmentGapEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentGapEvent;

/// Representation switch notification (`adaptive::RepresentationSwitchEvent`).
#[derive(Clone)]
pub struct RepresentationSwitchEvent {
    pub prev: Option<Arc<dyn Representation>>,
    pub next: Option<Arc<dyn Representation>>,
}

impl RepresentationSwitchEvent {
    pub fn new(
        prev: Option<Arc<dyn Representation>>,
        next: Option<Arc<dyn Representation>>,
    ) -> Self {
        Self { prev, next }
    }
}

impl fmt::Debug for RepresentationSwitchEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RepresentationSwitchEvent")
            .field("prev", &self.prev.as_ref().map(|r| r.id()))
            .field("next", &self.next.as_ref().map(|r| r.id()))
            .finish()
    }
}

/// Representation playlist updated notification (`adaptive::RepresentationUpdatedEvent`).
#[derive(Clone)]
pub struct RepresentationUpdatedEvent {
    pub rep: Option<Arc<dyn Representation>>,
}

impl RepresentationUpdatedEvent {
    pub fn new(rep: Option<Arc<dyn Representation>>) -> Self {
        Self { rep }
    }
}

impl fmt::Debug for RepresentationUpdatedEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RepresentationUpdatedEvent")
            .field("rep", &self.rep.as_ref().map(|r| r.id()))
            .finish()
    }
}

/// Representation update failure notification (`adaptive::RepresentationUpdateFailedEvent`).
#[derive(Clone)]
pub struct RepresentationUpdateFailedEvent {
    pub rep: Option<Arc<dyn Representation>>,
}

impl RepresentationUpdateFailedEvent {
    pub fn new(rep: Option<Arc<dyn Representation>>) -> Self {
        Self { rep }
    }
}

impl fmt::Debug for RepresentationUpdateFailedEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RepresentationUpdateFailedEvent")
            .field("rep", &self.rep.as_ref().map(|r| r.id()))
            .finish()
    }
}

/// Stream container format change notification (`adaptive::FormatChangedEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FormatChangedEvent {
    pub format: StreamFormat,
}

impl FormatChangedEvent {
    pub const fn new(format: StreamFormat) -> Self {
        Self { format }
    }
}

/// Segment metadata change notification (`adaptive::SegmentChangedEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentChangedEvent {
    pub id: AdaptiveId,
    pub sequence: u64,
    pub displaytime: VlcTick,
    pub starttime: VlcTick,
    pub duration: VlcTick,
}

impl SegmentChangedEvent {
    pub fn new(
        id: AdaptiveId,
        sequence: u64,
        starttime: VlcTick,
        duration: VlcTick,
        displaytime: VlcTick,
    ) -> Self {
        Self {
            id,
            sequence,
            displaytime,
            starttime,
            duration,
        }
    }

    pub fn with_default_displaytime(
        id: AdaptiveId,
        sequence: u64,
        starttime: VlcTick,
        duration: VlcTick,
    ) -> Self {
        Self::new(id, sequence, starttime, duration, VLC_TICK_INVALID)
    }
}

/// Buffering state toggle notification (`adaptive::BufferingStateUpdatedEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BufferingStateUpdatedEvent {
    pub id: AdaptiveId,
    pub enabled: bool,
}

impl BufferingStateUpdatedEvent {
    pub fn new(id: AdaptiveId, enabled: bool) -> Self {
        Self { id, enabled }
    }
}

/// Buffering level thresholds notification (`adaptive::BufferingLevelChangedEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BufferingLevelChangedEvent {
    pub id: AdaptiveId,
    pub minimum: VlcTick,
    pub maximum: VlcTick,
    pub current: VlcTick,
    pub target: VlcTick,
}

impl BufferingLevelChangedEvent {
    pub fn new(
        id: AdaptiveId,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    ) -> Self {
        Self {
            id,
            minimum,
            maximum,
            current,
            target,
        }
    }
}

/// Seek / position resume notification (`adaptive::PositionChangedEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PositionChangedEvent {
    pub resume_time: VlcTick,
}

impl PositionChangedEvent {
    pub const fn new(resume_time: VlcTick) -> Self {
        Self { resume_time }
    }
}

/// Polymorphic event emitted by `SegmentTracker` (`adaptive::TrackerEvent`).
#[derive(Debug, Clone)]
pub enum TrackerEvent {
    Discontinuity(DiscontinuityEvent),
    SegmentGap(SegmentGapEvent),
    RepresentationSwitch(RepresentationSwitchEvent),
    RepresentationUpdated(RepresentationUpdatedEvent),
    RepresentationUpdateFailed(RepresentationUpdateFailedEvent),
    FormatChange(FormatChangedEvent),
    SegmentChange(SegmentChangedEvent),
    BufferingStateUpdate(BufferingStateUpdatedEvent),
    BufferingLevelChange(BufferingLevelChangedEvent),
    PositionChange(PositionChangedEvent),
}

impl TrackerEvent {
    pub const fn get_type(&self) -> TrackerEventType {
        match self {
            Self::Discontinuity(_) => TrackerEventType::Discontinuity,
            Self::SegmentGap(_) => TrackerEventType::SegmentGap,
            Self::RepresentationSwitch(_) => TrackerEventType::RepresentationSwitch,
            Self::RepresentationUpdated(_) => TrackerEventType::RepresentationUpdated,
            Self::RepresentationUpdateFailed(_) => TrackerEventType::RepresentationUpdateFailed,
            Self::FormatChange(_) => TrackerEventType::FormatChange,
            Self::SegmentChange(_) => TrackerEventType::SegmentChange,
            Self::BufferingStateUpdate(_) => TrackerEventType::BufferingStateUpdate,
            Self::BufferingLevelChange(_) => TrackerEventType::BufferingLevelChange,
            Self::PositionChange(_) => TrackerEventType::PositionChange,
        }
    }
}

impl From<DiscontinuityEvent> for TrackerEvent {
    fn from(e: DiscontinuityEvent) -> Self {
        Self::Discontinuity(e)
    }
}

impl From<SegmentGapEvent> for TrackerEvent {
    fn from(e: SegmentGapEvent) -> Self {
        Self::SegmentGap(e)
    }
}

impl From<RepresentationSwitchEvent> for TrackerEvent {
    fn from(e: RepresentationSwitchEvent) -> Self {
        Self::RepresentationSwitch(e)
    }
}

impl From<RepresentationUpdatedEvent> for TrackerEvent {
    fn from(e: RepresentationUpdatedEvent) -> Self {
        Self::RepresentationUpdated(e)
    }
}

impl From<RepresentationUpdateFailedEvent> for TrackerEvent {
    fn from(e: RepresentationUpdateFailedEvent) -> Self {
        Self::RepresentationUpdateFailed(e)
    }
}

impl From<FormatChangedEvent> for TrackerEvent {
    fn from(e: FormatChangedEvent) -> Self {
        Self::FormatChange(e)
    }
}

impl From<SegmentChangedEvent> for TrackerEvent {
    fn from(e: SegmentChangedEvent) -> Self {
        Self::SegmentChange(e)
    }
}

impl From<BufferingStateUpdatedEvent> for TrackerEvent {
    fn from(e: BufferingStateUpdatedEvent) -> Self {
        Self::BufferingStateUpdate(e)
    }
}

impl From<BufferingLevelChangedEvent> for TrackerEvent {
    fn from(e: BufferingLevelChangedEvent) -> Self {
        Self::BufferingLevelChange(e)
    }
}

impl From<PositionChangedEvent> for TrackerEvent {
    fn from(e: PositionChangedEvent) -> Self {
        Self::PositionChange(e)
    }
}

/// Listener interface for `SegmentTracker` notifications (`adaptive::SegmentTrackerListenerInterface`).
pub trait SegmentTrackerListener: Send {
    fn tracker_event(&mut self, event: &TrackerEvent);
}

/// Current/next playback cursor within a representation (`adaptive::SegmentTracker::Position`).
#[derive(Clone)]
pub struct Position {
    pub number: u64,
    pub rep: Option<Arc<dyn Representation>>,
    pub init_sent: bool,
    pub index_sent: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self::new()
    }
}

impl Position {
    pub fn new() -> Self {
        Self {
            number: u64::MAX,
            rep: None,
            init_sent: false,
            index_sent: false,
        }
    }

    pub fn with_rep(rep: Option<Arc<dyn Representation>>, number: u64) -> Self {
        Self {
            number,
            rep,
            init_sent: false,
            index_sent: false,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.number != u64::MAX && self.rep.is_some()
    }

    /// Advances the sub-segment state (`init_sent` -> `index_sent` -> `number + 1`),
    /// matching `SegmentTracker::Position::operator++()`.
    pub fn advance(&mut self) -> &mut Self {
        if self.is_valid() {
            if self.index_sent {
                self.number = self.number.saturating_add(1);
            } else if self.init_sent {
                self.index_sent = true;
            } else {
                self.init_sent = true;
            }
        }
        self
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(ref rep) = self.rep {
            if self.number != u64::MAX {
                return write!(
                    f,
                    "seg# {} {}:{} {}",
                    self.number,
                    u8::from(self.init_sent),
                    u8::from(self.index_sent),
                    rep.id()
                );
            }
        }
        f.write_str("invalid")
    }
}

impl fmt::Debug for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Position")
            .field("number", &self.number)
            .field("rep", &self.rep.as_ref().map(|r| r.id()))
            .field("init_sent", &self.init_sent)
            .field("index_sent", &self.index_sent)
            .finish()
    }
}

struct ChunkEntry {
    chunk: Option<SegmentChunk>,
    pos: Position,
    displaytime: VlcTick,
    starttime: VlcTick,
    duration: VlcTick,
}

impl ChunkEntry {
    fn empty() -> Self {
        Self {
            chunk: None,
            pos: Position::new(),
            displaytime: VLC_TICK_INVALID,
            starttime: VLC_TICK_INVALID,
            duration: 0,
        }
    }

    fn new(
        chunk: SegmentChunk,
        pos: Position,
        starttime: VlcTick,
        duration: VlcTick,
        displaytime: VlcTick,
    ) -> Self {
        Self {
            chunk: Some(chunk),
            pos,
            displaytime,
            starttime,
            duration,
        }
    }

    fn is_valid(&self) -> bool {
        self.chunk.is_some() && self.pos.is_valid()
    }
}

/// Adaptive segment state machine and representation switcher (`adaptive::SegmentTracker`).
pub struct SegmentTracker {
    chunkssequence: VecDeque<ChunkEntry>,
    first: bool,
    initializing: bool,
    current: Position,
    next: Position,
    format: StreamFormat,
    resources: Arc<SharedResources>,
    synchronization_references: Arc<Mutex<SynchronizationReferences>>,
    logic: Arc<Mutex<dyn AdaptationLogic>>,
    buffering_logic: Arc<dyn BufferingLogic>,
    adaptation_set: Arc<dyn AdaptationSet>,
    listeners: Vec<Arc<Mutex<dyn SegmentTrackerListener>>>,
}

impl SegmentTracker {
    pub fn new(
        resources: Arc<SharedResources>,
        logic: Arc<Mutex<dyn AdaptationLogic>>,
        buffering_logic: Arc<dyn BufferingLogic>,
        adaptation_set: Arc<dyn AdaptationSet>,
        synchronization_references: Arc<Mutex<SynchronizationReferences>>,
    ) -> Self {
        let mut tracker = Self {
            chunkssequence: VecDeque::new(),
            first: true,
            initializing: true,
            current: Position::new(),
            next: Position::new(),
            format: StreamFormat::new(StreamFormatType::Unknown),
            resources,
            synchronization_references,
            logic: Arc::clone(&logic),
            buffering_logic,
            adaptation_set,
            listeners: Vec::new(),
        };
        tracker.set_adaptation_logic(logic);
        tracker
    }

    fn set_adaptation_logic(&mut self, logic: Arc<Mutex<dyn AdaptationLogic>>) {
        self.logic = Arc::clone(&logic);
        let listener: Arc<Mutex<dyn SegmentTrackerListener>> = logic;
        self.register_listener(listener);
    }

    pub fn is_first(&self) -> bool {
        self.first
    }

    pub fn get_codecs_desc(&self, descs: &mut CodecDescriptionList) {
        let rep = match &self.current.rep {
            Some(rep) => Some(Arc::clone(rep)),
            None => self.select_representation(None),
        };
        if let Some(rep) = rep {
            rep.get_codecs_desc(descs);
        }
    }

    pub fn get_stream_role(&self) -> &Role {
        self.adaptation_set.role()
    }

    pub fn reset(&mut self) {
        self.notify(&TrackerEvent::RepresentationSwitch(
            RepresentationSwitchEvent::new(self.current.rep.clone(), None),
        ));
        self.current = Position::new();
        self.next = Position::new();
        self.reset_chunks_sequence();
        self.initializing = true;
        self.format = StreamFormat::new(StreamFormatType::Unknown);
    }

    pub fn get_next_chunk(&mut self, switch_allowed: bool) -> Option<Box<dyn ChunkInterface>> {
        if !self.next.is_valid() {
            return None;
        }

        if self.chunkssequence.is_empty() {
            let entry = self.prepare_chunk(switch_allowed, self.next.clone());
            self.chunkssequence.push_back(entry);
        }

        let valid = self
            .chunkssequence
            .front()
            .is_some_and(ChunkEntry::is_valid);
        if !valid {
            self.chunkssequence.pop_front();
            return None;
        }

        let entry_pos = self
            .chunkssequence
            .front()
            .map(|e| e.pos.clone())
            .unwrap_or_default();

        let mut b_gap = self.next.number != entry_pos.number;
        let b_switched = match (&self.current.rep, &entry_pos.rep) {
            (Some(cur), Some(next_rep)) => !Arc::ptr_eq(cur, next_rep),
            _ => true,
        };

        let (mut b_discontinuity, discontinuity_seq) = self
            .chunkssequence
            .front()
            .and_then(|e| e.chunk.as_ref())
            .map(|c| {
                (
                    c.is_discontinuity() && self.current.is_valid(),
                    c.discontinuity_sequence_number(),
                )
            })
            .unwrap_or((false, 0));

        if b_discontinuity && self.current.number == self.next.number {
            b_discontinuity = false;
        }

        if b_switched {
            self.notify(&TrackerEvent::RepresentationSwitch(
                RepresentationSwitchEvent::new(self.current.rep.clone(), entry_pos.rep.clone()),
            ));
            self.initializing = true;
        }

        self.current = entry_pos.clone();
        self.next = entry_pos;

        if self.format.kind() == StreamFormatType::Unsupported {
            return None;
        }

        let mut entry = self.chunkssequence.pop_front()?;
        let mut chunk = entry.chunk.take()?;

        let mut chunk_format = chunk.get_stream_format();
        if chunk_format.kind() == StreamFormatType::Unknown {
            let peeked = chunk.peek();
            chunk_format = StreamFormat::probe(peeked);
            if chunk_format.kind() == StreamFormatType::Unknown {
                chunk_format = StreamFormat::from_mime(chunk.get_content_type());
            }
            chunk.set_stream_format(chunk_format);
        }

        if chunk_format != self.format && chunk_format.kind() != StreamFormatType::Unknown {
            self.format = chunk_format;
            self.notify(&TrackerEvent::FormatChange(FormatChangedEvent::new(
                self.format,
            )));
        }

        if self.initializing {
            b_gap = false;
            self.initializing = false;
        }

        if b_gap {
            self.notify(&TrackerEvent::SegmentGap(SegmentGapEvent));
        }

        if b_discontinuity {
            self.notify(&TrackerEvent::Discontinuity(DiscontinuityEvent::new(
                discontinuity_seq,
            )));
        }

        self.notify(&TrackerEvent::SegmentChange(SegmentChangedEvent::new(
            self.adaptation_set.id().clone(),
            discontinuity_seq,
            entry.starttime,
            entry.duration,
            entry.displaytime,
        )));

        if !b_gap {
            self.next.advance();
        }

        Some(Box::new(chunk))
    }

    pub fn set_position_by_time(
        &mut self,
        time: VlcTick,
        restarted: bool,
        tryonly: bool,
    ) -> bool {
        let mut pos = Position::with_rep(self.current.rep.clone(), self.current.number);
        if !pos.is_valid() {
            pos.rep = self.select_representation(None);
        }

        let Some(ref rep) = pos.rep else {
            return false;
        };

        if rep.needs_update(pos.number) {
            if !rep.run_local_updates(&self.resources) {
                return false;
            }
            rep.schedule_next_update(pos.number, true);
            self.notify(&TrackerEvent::RepresentationUpdated(
                RepresentationUpdatedEvent::new(Some(Arc::clone(rep))),
            ));
        }

        if let Some(seg_num) = rep.get_segment_number_by_time(time) {
            pos.number = seg_num;
            if !tryonly {
                self.set_position(&pos, restarted);
            }
            return true;
        }

        false
    }

    pub fn set_position(&mut self, pos: &Position, restarted: bool) {
        if restarted {
            self.initializing = true;
        }
        self.current = Position::new();
        self.next = pos.clone();
        self.reset_chunks_sequence();
        let resume_time = self.get_playback_time(true);
        self.notify(&TrackerEvent::PositionChange(PositionChangedEvent::new(
            resume_time,
        )));
    }

    pub fn set_start_position(&mut self) -> bool {
        if self.next.is_valid() {
            return true;
        }
        let pos = self.get_start_position();
        if !pos.is_valid() {
            return false;
        }
        self.next = pos;
        true
    }

    pub fn get_start_position(&self) -> Position {
        let mut pos = Position::new();
        pos.rep = self.select_representation(None);
        if let Some(ref rep) = pos.rep {
            let updated =
                rep.needs_update(pos.number) && rep.run_local_updates(&self.resources);
            pos.number = self.buffering_logic.get_start_segment_number(rep.as_ref());
            rep.schedule_next_update(pos.number, updated);
            if updated {
                self.notify(&TrackerEvent::RepresentationUpdated(
                    RepresentationUpdatedEvent::new(Some(Arc::clone(rep))),
                ));
            }
        }
        pos
    }

    pub fn get_playback_time(&self, next: bool) -> VlcTick {
        let rep = match &self.current.rep {
            Some(rep) => Some(Arc::clone(rep)),
            None => self.select_representation(None),
        };
        let number = if next {
            self.next.number
        } else {
            self.current.number
        };
        if let Some(rep) = rep {
            if let Some((time, _duration)) =
                rep.get_playback_time_duration_by_segment_number(number)
            {
                return time;
            }
        }
        0
    }

    pub fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
        self.current
            .rep
            .as_ref()
            .and_then(|rep| rep.get_media_playback_range())
    }

    pub fn get_min_ahead_time(&self) -> VlcTick {
        let rep = match &self.current.rep {
            Some(rep) => Some(Arc::clone(rep)),
            None => self.select_representation(None),
        };
        if let Some(rep) = rep {
            if rep.needs_update(self.next.number) {
                let updated = rep.run_local_updates(&self.resources);
                rep.schedule_next_update(self.next.number, updated);
                if updated {
                    self.notify(&TrackerEvent::RepresentationUpdated(
                        RepresentationUpdatedEvent::new(Some(Arc::clone(&rep))),
                    ));
                }
            }
            let start_number = if self.current.number == u64::MAX {
                self.buffering_logic.get_start_segment_number(rep.as_ref())
            } else {
                self.current.number
            };
            if start_number != u64::MAX {
                return rep.get_min_ahead_time(start_number);
            }
        }
        0
    }

    pub fn get_synchronization_reference(
        &self,
        discontinuity_sequence: u64,
        time: VlcTick,
    ) -> Option<SynchronizationReference> {
        self.synchronization_references
            .lock()
            .ok()?
            .get_reference(discontinuity_sequence, time)
    }

    pub fn update_synchronization_reference(
        &mut self,
        discontinuity_sequence: u64,
        times: Times,
    ) {
        if let Ok(mut refs) = self.synchronization_references.lock() {
            refs.add_reference(discontinuity_sequence, times);
        }
    }

    pub fn notify_buffering_state(&self, enabled: bool) {
        self.notify(&TrackerEvent::BufferingStateUpdate(
            BufferingStateUpdatedEvent::new(self.adaptation_set.id().clone(), enabled),
        ));
    }

    pub fn notify_buffering_level(
        &self,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    ) {
        self.notify(&TrackerEvent::BufferingLevelChange(
            BufferingLevelChangedEvent::new(
                self.adaptation_set.id().clone(),
                minimum,
                maximum,
                current,
                target,
            ),
        ));
    }

    pub fn register_listener(&mut self, listener: Arc<Mutex<dyn SegmentTrackerListener>>) {
        self.listeners.push(listener);
    }

    pub fn update_selected(&mut self) -> bool {
        let Some(ref rep) = self.current.rep else {
            return false;
        };
        let updated = if rep.needs_update(self.next.number) {
            let ok = rep.run_local_updates(&self.resources);
            rep.schedule_next_update(self.current.number, ok);
            if ok {
                self.notify(&TrackerEvent::RepresentationUpdated(
                    RepresentationUpdatedEvent::new(Some(Arc::clone(rep))),
                ));
            }
            ok
        } else {
            false
        };

        if rep.can_no_longer_update() {
            self.notify(&TrackerEvent::RepresentationUpdateFailed(
                RepresentationUpdateFailedEvent::new(Some(Arc::clone(rep))),
            ));
        }

        updated
    }

    pub fn buffering_available(&self) -> bool {
        if self.adaptation_set.is_live() {
            self.get_min_ahead_time() > 0
        } else {
            true
        }
    }

    fn select_representation(
        &self,
        current: Option<&Arc<dyn Representation>>,
    ) -> Option<Arc<dyn Representation>> {
        self.logic
            .lock()
            .ok()
            .and_then(|logic| logic.get_next_representation(self.adaptation_set.as_ref(), current))
    }

    fn prepare_chunk(&self, mut switch_allowed: bool, mut pos: Position) -> ChunkEntry {
        if !pos.is_valid() {
            pos = self.get_start_position();
            if !pos.is_valid() {
                return ChunkEntry::empty();
            }
        } else {
            if !self.adaptation_set.is_segment_aligned() || !pos.init_sent || !pos.index_sent {
                switch_allowed = false;
            }

            if switch_allowed {
                if let Some(next_rep) = self.select_representation(pos.rep.as_ref()) {
                    let same_rep = pos
                        .rep
                        .as_ref()
                        .is_some_and(|cur| Arc::ptr_eq(cur, &next_rep));
                    if !same_rep {
                        let mut candidate = Position::new();
                        if let Some(ref cur_rep) = pos.rep {
                            candidate.number =
                                next_rep.translate_segment_number(pos.number, cur_rep.as_ref());
                        }
                        if next_rep.needs_update(candidate.number) {
                            let updated = next_rep.run_local_updates(&self.resources);
                            next_rep.schedule_next_update(candidate.number, updated);
                        }
                        candidate.rep = Some(Arc::clone(&next_rep));
                        if !candidate.is_valid() {
                            if let Some(ref cur_rep) = pos.rep {
                                candidate.number = next_rep
                                    .translate_segment_number(pos.number, cur_rep.as_ref());
                            }
                        }
                        if candidate.is_valid() && next_rep.get_min_ahead_time(candidate.number) == 0
                        {
                            candidate = Position::new();
                        }
                        if candidate.is_valid() {
                            pos = candidate;
                        }
                    }
                }
            }
        }

        let Some(ref rep) = pos.rep else {
            return ChunkEntry::empty();
        };

        let Some(prepared) =
            rep.prepare_chunk(&self.resources, pos.number, pos.init_sent, pos.index_sent)
        else {
            return ChunkEntry::empty();
        };

        pos.number = prepared.actual_number;
        if !pos.init_sent && !prepared.is_init {
            pos.advance();
        }
        if !prepared.is_init && !pos.index_sent && !prepared.is_index {
            pos.advance();
        }

        let start_time = if prepared.start_time != VLC_TICK_INVALID {
            prepared.start_time.saturating_add(VLC_TICK_0)
        } else {
            VLC_TICK_INVALID
        };

        ChunkEntry::new(
            prepared.chunk,
            pos,
            start_time,
            prepared.duration,
            prepared.display_time,
        )
    }

    fn reset_chunks_sequence(&mut self) {
        self.chunkssequence.clear();
    }

    fn notify(&self, event: &TrackerEvent) {
        for listener in &self.listeners {
            if let Ok(mut guard) = listener.lock() {
                guard.tracker_event(event);
            }
        }
    }
}

impl Drop for SegmentTracker {
    fn drop(&mut self) {
        self.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockRep {
        id: AdaptiveId,
        start_num: u64,
        needs_index: bool,
        media_range: (VlcTick, VlcTick, VlcTick),
    }

    impl Representation for MockRep {
        fn id(&self) -> &AdaptiveId {
            &self.id
        }

        fn get_codecs_desc(&self, descs: &mut CodecDescriptionList) {
            descs.push(CodecDescription {
                codec: "avc1".to_string(),
                category: EsCategory::Video,
                fourcc: VlcFourcc::from_bytes(*b"H264"),
                width: 1920,
                height: 1080,
                ..CodecDescription::default()
            });
        }

        fn needs_update(&self, _number: u64) -> bool {
            false
        }

        fn run_local_updates(&self, _resources: &SharedResources) -> bool {
            true
        }

        fn schedule_next_update(&self, _number: u64, _updated: bool) {}

        fn can_no_longer_update(&self) -> bool {
            false
        }

        fn needs_index(&self) -> bool {
            self.needs_index
        }

        fn translate_segment_number(&self, number: u64, _from: &dyn Representation) -> u64 {
            number
        }

        fn get_min_ahead_time(&self, number: u64) -> VlcTick {
            if number < self.start_num + 3 {
                vlc_tick_from_sec(4)
            } else {
                0
            }
        }

        fn get_playback_time_duration_by_segment_number(
            &self,
            number: u64,
        ) -> Option<(VlcTick, VlcTick)> {
            if number == u64::MAX || number < self.start_num {
                return None;
            }
            let offset = (number - self.start_num) as i64;
            let dur = vlc_tick_from_sec(2);
            Some((offset * dur, dur))
        }

        fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
            Some(self.media_range)
        }

        fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
            let dur = vlc_tick_from_sec(2);
            if time < 0 {
                return None;
            }
            Some(self.start_num + (time / dur) as u64)
        }

        fn prepare_chunk(
            &self,
            _resources: &SharedResources,
            number: u64,
            init_sent: bool,
            index_sent: bool,
        ) -> Option<PreparedSegment> {
            if number >= self.start_num + 3 {
                return None;
            }
            let (start, dur) = self
                .get_playback_time_duration_by_segment_number(number)
                .unwrap_or((VLC_TICK_INVALID, 0));
            if !init_sent {
                let mut data = vec![0u8; 16];
                data[4..8].copy_from_slice(b"ftyp");
                return Some(PreparedSegment {
                    chunk: SegmentChunk {
                        format: StreamFormat::new(StreamFormatType::Unknown),
                        content_type: "video/mp4".to_string(),
                        data,
                        discontinuity: false,
                        discontinuity_sequence_number: 1,
                    },
                    actual_number: number,
                    start_time: start,
                    duration: dur,
                    display_time: start,
                    gap: false,
                    is_init: true,
                    is_index: false,
                });
            }
            let _ = index_sent;
            Some(PreparedSegment {
                chunk: SegmentChunk {
                    format: StreamFormat::new(StreamFormatType::Mp4),
                    content_type: "video/mp4".to_string(),
                    data: vec![1, 2, 3, 4],
                    discontinuity: number > self.start_num,
                    discontinuity_sequence_number: number,
                },
                actual_number: number,
                start_time: start,
                duration: dur,
                display_time: start,
                gap: false,
                is_init: false,
                is_index: false,
            })
        }
    }

    struct MockAdaptationSet {
        id: AdaptiveId,
        role: Role,
        live: bool,
    }

    impl AdaptationSet for MockAdaptationSet {
        fn id(&self) -> &AdaptiveId {
            &self.id
        }

        fn role(&self) -> &Role {
            &self.role
        }

        fn is_segment_aligned(&self) -> bool {
            true
        }

        fn is_live(&self) -> bool {
            self.live
        }
    }

    struct MockLogic {
        rep: Arc<dyn Representation>,
        seen_events: Vec<TrackerEventType>,
    }

    impl SegmentTrackerListener for MockLogic {
        fn tracker_event(&mut self, event: &TrackerEvent) {
            self.seen_events.push(event.get_type());
        }
    }

    impl AdaptationLogic for MockLogic {
        fn get_next_representation(
            &self,
            _adaptation_set: &dyn AdaptationSet,
            _current: Option<&Arc<dyn Representation>>,
        ) -> Option<Arc<dyn Representation>> {
            Some(Arc::clone(&self.rep))
        }
    }

    struct MockBufferingLogic;

    impl BufferingLogic for MockBufferingLogic {
        fn get_start_segment_number(&self, _rep: &dyn Representation) -> u64 {
            10
        }
    }

    #[test]
    fn test_position_validation_and_advance() {
        let invalid = Position::new();
        assert!(!invalid.is_valid());
        assert_eq!(invalid.to_string(), "invalid");

        let rep: Arc<dyn Representation> = Arc::new(MockRep {
            id: AdaptiveId::from_str("rep-720p"),
            start_num: 10,
            needs_index: false,
            media_range: (0, vlc_tick_from_sec(6), vlc_tick_from_sec(6)),
        });

        let mut pos = Position::with_rep(Some(rep), 10);
        assert!(pos.is_valid());
        assert_eq!(pos.to_string(), "seg# 10 0:0 rep-720p");

        pos.advance();
        assert_eq!(pos.to_string(), "seg# 10 1:0 rep-720p");

        pos.advance();
        assert_eq!(pos.to_string(), "seg# 10 1:1 rep-720p");

        pos.advance();
        assert_eq!(pos.number, 11);
        assert_eq!(pos.to_string(), "seg# 11 1:1 rep-720p");
    }

    #[test]
    fn test_tracker_events_and_types() {
        let id = AdaptiveId::from_str("aset-1");
        let events: Vec<(TrackerEvent, TrackerEventType)> = vec![
            (
                DiscontinuityEvent::new(3).into(),
                TrackerEventType::Discontinuity,
            ),
            (SegmentGapEvent.into(), TrackerEventType::SegmentGap),
            (
                RepresentationSwitchEvent::new(None, None).into(),
                TrackerEventType::RepresentationSwitch,
            ),
            (
                RepresentationUpdatedEvent::new(None).into(),
                TrackerEventType::RepresentationUpdated,
            ),
            (
                RepresentationUpdateFailedEvent::new(None).into(),
                TrackerEventType::RepresentationUpdateFailed,
            ),
            (
                FormatChangedEvent::new(StreamFormat::new(StreamFormatType::Mp4)).into(),
                TrackerEventType::FormatChange,
            ),
            (
                SegmentChangedEvent::with_default_displaytime(
                    id.clone(),
                    4,
                    VLC_TICK_0,
                    vlc_tick_from_sec(2),
                )
                .into(),
                TrackerEventType::SegmentChange,
            ),
            (
                BufferingStateUpdatedEvent::new(id.clone(), true).into(),
                TrackerEventType::BufferingStateUpdate,
            ),
            (
                BufferingLevelChangedEvent::new(
                    id,
                    vlc_tick_from_ms(100),
                    vlc_tick_from_ms(500),
                    vlc_tick_from_ms(250),
                    vlc_tick_from_ms(400),
                )
                .into(),
                TrackerEventType::BufferingLevelChange,
            ),
            (
                PositionChangedEvent::new(vlc_tick_from_sec(5)).into(),
                TrackerEventType::PositionChange,
            ),
        ];

        for (event, expected_type) in events {
            assert_eq!(event.get_type(), expected_type);
        }
    }

    #[test]
    fn test_synchronization_references_and_timescale() {
        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(90_000), CLOCK_FREQ);
        assert_eq!(ts.to_scaled(CLOCK_FREQ), 90_000);

        let mut times = Times::new(
            SegmentTimes::new(VLC_TICK_0, VLC_TICK_INVALID, vlc_tick_from_sec(1)),
            vlc_tick_from_sec(10),
        );
        times.offset_by(vlc_tick_from_sec(2));
        assert_eq!(times.continuous, vlc_tick_from_sec(12));
        assert_eq!(times.segment.demux, VLC_TICK_0 + vlc_tick_from_sec(2));
        assert_eq!(times.segment.media, VLC_TICK_INVALID);
        assert_eq!(times.segment.display, vlc_tick_from_sec(3));

        let mut refs = SynchronizationReferences::new();
        for seq in 0..15 {
            refs.add_reference(seq, times);
        }
        assert!(refs.get_reference(14, 0).is_some());
        assert!(refs.get_reference(0, 0).is_none());
    }

    #[test]
    fn test_segment_tracker_chunk_lifecycle_and_notifications() {
        let rep: Arc<dyn Representation> = Arc::new(MockRep {
            id: AdaptiveId::from_str("video-1080p"),
            start_num: 10,
            needs_index: false,
            media_range: (0, vlc_tick_from_sec(6), vlc_tick_from_sec(6)),
        });
        let logic = Arc::new(Mutex::new(MockLogic {
            rep: Arc::clone(&rep),
            seen_events: Vec::new(),
        }));
        let aset: Arc<dyn AdaptationSet> = Arc::new(MockAdaptationSet {
            id: AdaptiveId::from_str("video"),
            role: Role::new(RoleValue::Main),
            live: false,
        });
        let buffering: Arc<dyn BufferingLogic> = Arc::new(MockBufferingLogic);
        let resources = Arc::new(SharedResources::new());
        let sync_refs = Arc::new(Mutex::new(SynchronizationReferences::new()));

        let mut tracker = SegmentTracker::new(
            resources,
            logic.clone(),
            buffering,
            aset,
            sync_refs,
        );

        assert!(tracker.is_first());
        assert!(tracker.get_stream_role().is_default());
        assert!(tracker.buffering_available());
        assert!(tracker.set_start_position());

        let init_chunk = tracker.get_next_chunk(true).expect("expected init chunk");
        assert_eq!(init_chunk.get_stream_format().kind(), StreamFormatType::Mp4);

        let media_chunk = tracker.get_next_chunk(true).expect("expected media chunk");
        assert_eq!(media_chunk.get_stream_format().kind(), StreamFormatType::Mp4);

        let mut codecs = CodecDescriptionList::new();
        tracker.get_codecs_desc(&mut codecs);
        assert_eq!(codecs.len(), 1);
        assert_eq!(codecs[0].codec, "avc1");

        assert!(tracker.set_position_by_time(vlc_tick_from_sec(4), true, false));
        assert_eq!(tracker.get_playback_time(true), vlc_tick_from_sec(4));

        tracker.notify_buffering_state(true);
        tracker.notify_buffering_level(0, vlc_tick_from_sec(10), vlc_tick_from_sec(2), vlc_tick_from_sec(4));
        tracker.reset();

        let seen = &logic.lock().expect("lock poisoned").seen_events;
        assert!(seen.contains(&TrackerEventType::RepresentationSwitch));
        assert!(seen.contains(&TrackerEventType::FormatChange));
        assert!(seen.contains(&TrackerEventType::SegmentChange));
        assert!(seen.contains(&TrackerEventType::PositionChange));
        assert!(seen.contains(&TrackerEventType::BufferingStateUpdate));
        assert!(seen.contains(&TrackerEventType::BufferingLevelChange));
    }
}
