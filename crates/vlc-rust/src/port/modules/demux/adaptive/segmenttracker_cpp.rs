//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/SegmentTracker.cpp`
//! (and its interface definitions from `SegmentTracker.hpp`).
//!
//! Copyright (C) 2014 VideoLAN and VLC authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Sentinel segment number indicating an invalid or uninitialized [`Position`].
pub const INVALID_SEGMENT_NUMBER: u64 = u64::MAX;

/// Quarter of a 33-bit PCR roll period in VLC ticks (`(0x1FFFFFFFF * 100 / 9) >> 2`),
/// matching `SynchronizationReferences::addReference` in `adaptive/Time.hpp`.
const QUARTER_ROLL_TICKS: VlcTick = (0x1FFF_FFFFFi64 * 100 / 9) >> 2;

/// Maximum number of retained synchronization reference entries.
const MAX_SYNC_REFERENCES: usize = 10;

/// Identifier for an adaptive playlist element (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId {
    id: String,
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

impl From<&str> for AdaptiveId {
    fn from(value: &str) -> Self {
        Self::from_str(value)
    }
}

impl From<String> for AdaptiveId {
    fn from(value: String) -> Self {
        Self::from_str(value)
    }
}

impl From<u64> for AdaptiveId {
    fn from(value: u64) -> Self {
        Self::from_u64(value)
    }
}

/// Adaptive stream role (`adaptive::playlist::Role`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum StreamRole {
    #[default]
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Caption,
    Subtitle,
}

impl StreamRole {
    pub const fn is_default(self) -> bool {
        matches!(self, Self::Main | Self::Alternate)
    }

    pub const fn auto_selectable(self) -> bool {
        matches!(self, Self::Main | Self::Alternate | Self::Subtitle | Self::Caption)
    }
}

/// Codec description entry (`adaptive::playlist::CodecDescription`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CodecDescription {
    pub codec: String,
    pub fourcc: VlcFourcc,
}

pub type CodecDescriptionList = Vec<CodecDescription>;

/// Detected container/elementary format (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
    Unsupported,
    MPEG2TS,
    MP4,
    WebM,
    Ogg,
    WebVTT,
    TTML,
    PackedAAC,
    PackedMP3,
    PackedAC3,
    #[default]
    Unknown,
}

/// Container / stream format wrapper (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl Default for StreamFormat {
    fn default() -> Self {
        Self { kind: StreamFormatType::Unsupported }
    }
}

impl StreamFormat {
    pub const PEEK_SIZE: usize = 4096;

    pub const fn from_type(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    pub fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::MPEG2TS => "TS",
            StreamFormatType::MP4 => "MP4",
            StreamFormatType::WebVTT => "WebVTT",
            StreamFormatType::TTML => "Timed Text",
            StreamFormatType::PackedAAC => "Packed AAC",
            StreamFormatType::PackedMP3 => "Packed MP3",
            StreamFormatType::PackedAC3 => "Packed AC-3",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Unknown => "Unknown",
        }
    }

    /// Parses a MIME type string (e.g. `"video/mp4"`, `"audio/aac"`).
    pub fn from_mime(mimetype: &str) -> Self {
        let lower = mimetype.to_ascii_lowercase();
        let kind = match lower.split_once('/') {
            Some((_, tail)) => match tail {
                "mp4" => StreamFormatType::MP4,
                "aac" => StreamFormatType::PackedAAC,
                "mpeg" | "mp3" => StreamFormatType::PackedMP3,
                "ac3" => StreamFormatType::PackedAC3,
                "mp2t" => StreamFormatType::MPEG2TS,
                "vtt" => StreamFormatType::WebVTT,
                "ttml+xml" => StreamFormatType::TTML,
                "webm" => StreamFormatType::WebM,
                _ => StreamFormatType::Unknown,
            },
            None => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    /// Probes raw chunk bytes for a recognized adaptive stream format.
    pub fn probe(mut data: &[u8]) -> Self {
        // Skip leading PNG junk if present.
        if data.len() >= 20 && data.starts_with(b"\x89PNG\r\n\x1a\n") {
            data = &data[8..];
            while data.len() >= 12 {
                let chunk_len =
                    u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                let chunk_type = [data[4], data[5], data[6], data[7]];
                if chunk_len > data.len() - 12 {
                    break;
                }
                data = &data[chunk_len + 12..];
                if &chunk_type == b"IEND" {
                    break;
                }
            }
        }

        // Skip leading ID3v2 tags if present.
        while data.len() >= 10 && data.starts_with(b"ID3") {
            let syncsafe = ((data[6] as usize & 0x7f) << 21)
                | ((data[7] as usize & 0x7f) << 14)
                | ((data[8] as usize & 0x7f) << 7)
                | (data[9] as usize & 0x7f);
            let footer = if (data[5] & 0x10) != 0 { 10 } else { 0 };
            let tag_size = 10usize.saturating_add(syncsafe).saturating_add(footer);
            if tag_size >= data.len() || tag_size == 0 {
                return Self::from_type(StreamFormatType::Unknown);
            }
            data = &data[tag_size..];
        }

        let kind = if data.len() > 188 && data[0] == 0x47 && data[188] == 0x47 {
            StreamFormatType::MPEG2TS
        } else if data.len() > 8
            && matches!(&data[4..8], b"ftyp" | b"moov" | b"moof" | b"emsg")
        {
            StreamFormatType::MP4
        } else if is_webvtt(data) {
            StreamFormatType::WebVTT
        } else if data.len() > 4 && data.starts_with(b"\x1A\x45\xDF\xA3") {
            StreamFormatType::WebM
        } else if data.len() > 4 && data.starts_with(b"OggS") {
            StreamFormatType::Ogg
        } else if data.len() > 3 && (data.starts_with(b"\xFF\xF1") || data.starts_with(b"\xFF\xF9"))
        {
            StreamFormatType::PackedAAC
        } else if data.len() > 4 && data[0] == 0xFF && (data[1] & 0xE6) > 0xE0 {
            StreamFormatType::PackedMP3
        } else if data.len() > 4 && data[0] == 0x0B && data[1] == 0x77 {
            StreamFormatType::PackedAC3
        } else {
            StreamFormatType::Unknown
        };

        Self { kind }
    }
}

fn is_webvtt(data: &[u8]) -> bool {
    const WEBVTT_WITH_BOM: [u8; 9] = [0xEF, 0xBB, 0xBF, b'W', b'E', b'B', b'V', b'T', b'T'];
    for offset in [3usize, 0usize] {
        let prefix = &WEBVTT_WITH_BOM[offset..];
        if data.len() > prefix.len()
            && data.starts_with(prefix)
            && matches!(data[prefix.len()], b'\n' | b'\r' | b' ' | b'\t')
        {
            return true;
        }
    }
    false
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::from_type(kind)
    }
}

impl PartialEq<StreamFormatType> for StreamFormat {
    fn eq(&self, other: &StreamFormatType) -> bool {
        self.kind == *other
    }
}

/// Segment timing tuple (`adaptive::SegmentTimes`).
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
        Self { continuous, segment }
    }

    pub fn offset_by(&mut self, delta: VlcTick) {
        if self.continuous != VLC_TICK_INVALID {
            self.continuous = self.continuous.saturating_add(delta);
        }
        self.segment.offset_by(delta);
    }
}

/// `(discontinuity_sequence, Times)` synchronization anchor.
pub type SynchronizationReference = (u64, Times);

/// Bounded ring-like list of synchronization anchors per discontinuity sequence.
#[derive(Debug, Clone, Default)]
pub struct SynchronizationReferences {
    refs: VecDeque<SynchronizationReference>,
}

impl SynchronizationReferences {
    pub fn new() -> Self {
        Self { refs: VecDeque::new() }
    }

    pub fn add_reference(&mut self, seq: u64, t: &Times) {
        for (existing_seq, existing_times) in &mut self.refs {
            if *existing_seq == seq {
                if t.continuous.saturating_sub(existing_times.continuous) > QUARTER_ROLL_TICKS {
                    *existing_times = *t;
                }
                return;
            }
        }
        while self.refs.len() > MAX_SYNC_REFERENCES {
            self.refs.pop_back();
        }
        self.refs.push_front((seq, *t));
    }

    pub fn get_reference(&self, seq: u64, _time: VlcTick) -> Option<SynchronizationReference> {
        self.refs.iter().find(|(s, _)| *s == seq).copied()
    }
}

/// Event discriminator (`TrackerEvent::Type`).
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

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DiscontinuityEvent {
    pub discontinuity_sequence_number: u64,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentGapEvent;

#[derive(Clone)]
pub struct RepresentationSwitchEvent {
    pub prev: Option<RepresentationRef>,
    pub next: Option<RepresentationRef>,
}

#[derive(Clone)]
pub struct RepresentationUpdatedEvent {
    pub rep: RepresentationRef,
}

#[derive(Clone)]
pub struct RepresentationUpdateFailedEvent {
    pub rep: RepresentationRef,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FormatChangedEvent {
    pub format: StreamFormat,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentChangedEvent {
    pub id: AdaptiveId,
    pub sequence: u64,
    pub starttime: VlcTick,
    pub duration: VlcTick,
    pub displaytime: VlcTick,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BufferingStateUpdatedEvent {
    pub id: AdaptiveId,
    pub enabled: bool,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BufferingLevelChangedEvent {
    pub id: AdaptiveId,
    pub minimum: VlcTick,
    pub maximum: VlcTick,
    pub current: VlcTick,
    pub target: VlcTick,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PositionChangedEvent {
    pub resume_time: VlcTick,
}

/// Polymorphic tracker notification (`adaptive::TrackerEvent`).
#[derive(Clone)]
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

impl fmt::Debug for TrackerEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discontinuity(e) => f.debug_tuple("Discontinuity").field(e).finish(),
            Self::SegmentGap(e) => f.debug_tuple("SegmentGap").field(e).finish(),
            Self::RepresentationSwitch(e) => f
                .debug_struct("RepresentationSwitch")
                .field("has_prev", &e.prev.is_some())
                .field("has_next", &e.next.is_some())
                .finish(),
            Self::RepresentationUpdated(_) => f.write_str("RepresentationUpdated(..)"),
            Self::RepresentationUpdateFailed(_) => f.write_str("RepresentationUpdateFailed(..)"),
            Self::FormatChange(e) => f.debug_tuple("FormatChange").field(e).finish(),
            Self::SegmentChange(e) => f.debug_tuple("SegmentChange").field(e).finish(),
            Self::BufferingStateUpdate(e) => f.debug_tuple("BufferingStateUpdate").field(e).finish(),
            Self::BufferingLevelChange(e) => f.debug_tuple("BufferingLevelChange").field(e).finish(),
            Self::PositionChange(e) => f.debug_tuple("PositionChange").field(e).finish(),
        }
    }
}

/// Listener interface (`adaptive::SegmentTrackerListenerInterface`).
pub trait SegmentTrackerListener: Send {
    fn tracker_event(&mut self, event: &TrackerEvent);
}

/// Shared downloader/connection resources handle (`adaptive::SharedResources`).
pub trait SharedResources: Send {}

/// Default empty [`SharedResources`] implementation.
#[derive(Debug, Default)]
pub struct DefaultSharedResources;
impl SharedResources for DefaultSharedResources {}

/// Abstract chunk interface returned to the demuxer (`adaptive::http::ChunkInterface`).
pub trait ChunkInterface: Send {
    fn content_type(&self) -> &str;
    fn stream_format(&self) -> StreamFormat;
    fn set_stream_format(&mut self, format: StreamFormat);
    fn read_bytes(&mut self, max_len: usize) -> Vec<u8>;
    fn has_more_data(&self) -> bool;
}

/// Concrete segment chunk returned by `ISegment::to_chunk` (`adaptive::playlist::SegmentChunk`).
pub trait SegmentChunk: ChunkInterface {
    fn is_discontinuity(&self) -> bool;
    fn discontinuity_sequence_number(&self) -> u64;
    fn set_discontinuity_sequence_number(&mut self, seq: u64);
    fn into_chunk_interface(self: Box<Self>) -> Box<dyn ChunkInterface>;
}

/// Wrapper that buffers peeked bytes for format probing before forwarding reads.
pub struct ProbeableChunk {
    inner: Box<dyn SegmentChunk>,
    peek_buffer: Vec<u8>,
    peek_offset: usize,
    probed: bool,
}

impl ProbeableChunk {
    pub fn new(inner: Box<dyn SegmentChunk>) -> Self {
        Self {
            inner,
            peek_buffer: Vec::new(),
            peek_offset: 0,
            probed: false,
        }
    }

    pub fn peek(&mut self) -> &[u8] {
        if !self.probed {
            self.peek_buffer = self.inner.read_bytes(StreamFormat::PEEK_SIZE);
            self.peek_offset = 0;
            self.probed = true;
        }
        &self.peek_buffer[self.peek_offset..]
    }
}

impl ChunkInterface for ProbeableChunk {
    fn content_type(&self) -> &str {
        self.inner.content_type()
    }

    fn stream_format(&self) -> StreamFormat {
        self.inner.stream_format()
    }

    fn set_stream_format(&mut self, format: StreamFormat) {
        self.inner.set_stream_format(format);
    }

    fn read_bytes(&mut self, max_len: usize) -> Vec<u8> {
        let mut out = Vec::new();
        if self.peek_offset < self.peek_buffer.len() {
            let avail = self.peek_buffer.len() - self.peek_offset;
            let take = avail.min(max_len);
            out.extend_from_slice(&self.peek_buffer[self.peek_offset..self.peek_offset + take]);
            self.peek_offset += take;
            if out.len() == max_len {
                return out;
            }
        }
        let rem = max_len - out.len();
        out.extend_from_slice(&self.inner.read_bytes(rem));
        out
    }

    fn has_more_data(&self) -> bool {
        self.peek_offset < self.peek_buffer.len() || self.inner.has_more_data()
    }
}

/// Abstract media/init/index segment (`adaptive::playlist::ISegment`).
pub trait ISegment: Send + Sync {
    fn get_discontinuity_sequence_number(&self) -> u64;
    fn get_display_time(&self) -> VlcTick;
    fn to_chunk(
        &self,
        resources: &Arc<Mutex<dyn SharedResources>>,
        number: u64,
        rep: &RepresentationRef,
    ) -> Option<Box<dyn SegmentChunk>>;
}

/// Shared mutable handle to a representation (`BaseRepresentation *`).
pub type RepresentationRef = Arc<Mutex<dyn BaseRepresentation>>;

/// Representation abstraction (`adaptive::playlist::BaseRepresentation`).
pub trait BaseRepresentation: Send {
    fn get_id(&self) -> AdaptiveId;
    fn get_codecs_desc(&self) -> CodecDescriptionList;
    fn translate_segment_number(&self, number: u64, from_rep: Option<&RepresentationRef>) -> u64;
    fn needs_update(&self, number: u64) -> bool;
    fn run_local_updates(&mut self, resources: &Arc<Mutex<dyn SharedResources>>) -> bool;
    fn schedule_next_update(&mut self, number: u64, updated: bool);
    fn get_min_ahead_time(&self, number: u64) -> VlcTick;
    /// Returns `(segment, resolved_number, is_gap)` matching `getNextMediaSegment`.
    fn get_next_media_segment(&self, number: u64) -> (Option<Arc<dyn ISegment>>, u64, bool);
    fn needs_index(&self) -> bool;
    fn get_init_segment(&self) -> Option<Arc<dyn ISegment>>;
    fn get_index_segment(&self) -> Option<Arc<dyn ISegment>>;
    fn get_playback_time_duration_by_segment_number(&self, number: u64)
        -> Option<(VlcTick, VlcTick)>;
    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64>;
    fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)>;
    fn can_no_longer_update(&self) -> bool;
}

/// Adaptation set abstraction (`adaptive::playlist::BaseAdaptationSet`).
pub trait BaseAdaptationSet: Send + Sync {
    fn get_id(&self) -> AdaptiveId;
    fn get_role(&self) -> StreamRole;
    fn is_segment_aligned(&self) -> bool;
    fn is_live(&self) -> bool;
}

/// Adaptation logic interface (`adaptive::logic::AbstractAdaptationLogic`).
pub trait AdaptationLogic: SegmentTrackerListener {
    fn get_next_representation(
        &mut self,
        adaptation_set: &dyn BaseAdaptationSet,
        current: Option<&RepresentationRef>,
    ) -> Option<RepresentationRef>;
}

/// Buffering logic interface (`adaptive::logic::AbstractBufferingLogic`).
pub trait BufferingLogic: Send + Sync {
    fn get_start_segment_number(&self, rep: &RepresentationRef) -> u64;
}

#[derive(Clone)]
enum ListenerTarget {
    Listener(Arc<Mutex<dyn SegmentTrackerListener>>),
    Logic(Arc<Mutex<dyn AdaptationLogic>>),
}

impl ListenerTarget {
    fn notify(&self, event: &TrackerEvent) {
        match self {
            Self::Listener(l) => {
                if let Ok(mut guard) = l.lock() {
                    guard.tracker_event(event);
                }
            }
            Self::Logic(l) => {
                if let Ok(mut guard) = l.lock() {
                    guard.tracker_event(event);
                }
            }
        }
    }
}

/// Tracks the current representation, segment number, and init/index progression.
#[derive(Clone)]
pub struct Position {
    pub number: u64,
    pub rep: Option<RepresentationRef>,
    pub init_sent: bool,
    pub index_sent: bool,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            number: INVALID_SEGMENT_NUMBER,
            rep: None,
            init_sent: false,
            index_sent: false,
        }
    }
}

impl Position {
    pub fn new(rep: RepresentationRef, number: u64) -> Self {
        Self {
            number,
            rep: Some(rep),
            init_sent: false,
            index_sent: false,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.number != INVALID_SEGMENT_NUMBER && self.rep.is_some()
    }

    /// Advances `(init_sent -> index_sent -> number += 1)` matching `Position::operator++()`.
    pub fn advance(&mut self) {
        if self.is_valid() {
            if self.index_sent {
                self.number = self.number.saturating_add(1);
            } else if self.init_sent {
                self.index_sent = true;
            } else {
                self.init_sent = true;
            }
        }
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_valid() {
            let rep_id = self
                .rep
                .as_ref()
                .and_then(|r| r.lock().ok().map(|g| g.get_id()))
                .unwrap_or_default();
            write!(
                f,
                "seg# {} {}:{} {}",
                self.number, self.init_sent as u8, self.index_sent as u8, rep_id
            )
        } else {
            f.write_str("invalid")
        }
    }
}

struct ChunkEntry {
    chunk: Option<Box<dyn SegmentChunk>>,
    pos: Position,
    displaytime: VlcTick,
    starttime: VlcTick,
    duration: VlcTick,
}

impl Default for ChunkEntry {
    fn default() -> Self {
        Self {
            chunk: None,
            pos: Position::default(),
            displaytime: VLC_TICK_INVALID,
            starttime: VLC_TICK_INVALID,
            duration: 0,
        }
    }
}

impl ChunkEntry {
    fn new(
        chunk: Box<dyn SegmentChunk>,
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

fn rep_ptr_eq(a: &Option<RepresentationRef>, b: &Option<RepresentationRef>) -> bool {
    match (a, b) {
        (Some(ra), Some(rb)) => Arc::ptr_eq(ra, rb),
        (None, None) => true,
        _ => false,
    }
}

/// Stateful segment sequencer and adaptation coordinator (`adaptive::SegmentTracker`).
pub struct SegmentTracker {
    chunks_sequence: VecDeque<ChunkEntry>,
    first: bool,
    initializing: bool,
    current: Position,
    next: Position,
    format: StreamFormat,
    resources: Arc<Mutex<dyn SharedResources>>,
    synchronization_references: Arc<Mutex<SynchronizationReferences>>,
    logic: Arc<Mutex<dyn AdaptationLogic>>,
    buffering_logic: Arc<dyn BufferingLogic>,
    adaptation_set: Option<Arc<dyn BaseAdaptationSet>>,
    listeners: Vec<ListenerTarget>,
    last_error: Option<String>,
}

impl SegmentTracker {
    pub fn new(
        resources: Arc<Mutex<dyn SharedResources>>,
        logic: Arc<Mutex<dyn AdaptationLogic>>,
        buffering_logic: Arc<dyn BufferingLogic>,
        adaptation_set: Option<Arc<dyn BaseAdaptationSet>>,
        synchronization_references: Arc<Mutex<SynchronizationReferences>>,
    ) -> Self {
        let mut tracker = Self {
            chunks_sequence: VecDeque::new(),
            first: true,
            initializing: true,
            current: Position::default(),
            next: Position::default(),
            format: StreamFormat::from_type(StreamFormatType::Unknown),
            resources,
            synchronization_references,
            logic: Arc::clone(&logic),
            buffering_logic,
            adaptation_set,
            listeners: Vec::new(),
            last_error: None,
        };
        tracker.set_adaptation_logic(logic);
        tracker
    }

    fn set_adaptation_logic(&mut self, logic: Arc<Mutex<dyn AdaptationLogic>>) {
        self.logic = Arc::clone(&logic);
        self.listeners.push(ListenerTarget::Logic(logic));
    }

    fn logic_next_rep(&self, current: Option<&RepresentationRef>) -> Option<RepresentationRef> {
        let adapt_set = self.adaptation_set.as_ref()?;
        self.logic
            .lock()
            .ok()
            .and_then(|mut g| g.get_next_representation(adapt_set.as_ref(), current))
    }

    pub fn get_codecs_desc(&self) -> CodecDescriptionList {
        let rep = self.current.rep.clone().or_else(|| self.logic_next_rep(None));
        rep.and_then(|r| r.lock().ok().map(|g| g.get_codecs_desc()))
            .unwrap_or_default()
    }

    pub fn get_stream_role(&self) -> StreamRole {
        self.adaptation_set
            .as_ref()
            .map(|a| a.get_role())
            .unwrap_or_default()
    }

    pub fn reset(&mut self) {
        self.notify(&TrackerEvent::RepresentationSwitch(
            RepresentationSwitchEvent {
                prev: self.current.rep.clone(),
                next: None,
            },
        ));
        self.current = Position::default();
        self.next = Position::default();
        self.reset_chunks_sequence();
        self.initializing = true;
        self.format = StreamFormat::from_type(StreamFormatType::Unknown);
    }

    fn reset_chunks_sequence(&mut self) {
        self.chunks_sequence.clear();
    }

    fn prepare_chunk(&self, mut switch_allowed: bool, mut pos: Position) -> ChunkEntry {
        let Some(adapt_set) = self.adaptation_set.as_ref() else {
            return ChunkEntry::default();
        };

        // Starting
        if !pos.is_valid() {
            pos = self.get_start_position();
            if !pos.is_valid() {
                return ChunkEntry::default();
            }
        } else {
            // Continuing or seek
            if !adapt_set.is_segment_aligned() || !pos.init_sent || !pos.index_sent {
                switch_allowed = false;
            }

            if switch_allowed {
                let mut temp = Position::default();
                temp.rep = self.logic_next_rep(pos.rep.as_ref());
                if let Some(ref temp_rep) = temp.rep {
                    if !rep_ptr_eq(&temp.rep, &pos.rep) {
                        // Convert segment number when switching representations.
                        temp.number = {
                            if let Ok(guard) = temp_rep.lock() {
                                guard.translate_segment_number(pos.number, pos.rep.as_ref())
                            } else {
                                INVALID_SEGMENT_NUMBER
                            }
                        };

                        // Ensure ephemeral content is updated/loaded.
                        let needs_upd = temp_rep
                            .lock()
                            .map(|g| g.needs_update(temp.number))
                            .unwrap_or(false);
                        if needs_upd {
                            if let Ok(mut guard) = temp_rep.lock() {
                                let updated = guard.run_local_updates(&self.resources);
                                guard.schedule_next_update(temp.number, updated);
                            }
                        }

                        // Retry translation if initial lookup returned invalid sentinel.
                        if !temp.is_valid() {
                            temp.number = temp_rep
                                .lock()
                                .map(|g| g.translate_segment_number(pos.number, pos.rep.as_ref()))
                                .unwrap_or(INVALID_SEGMENT_NUMBER);
                        }

                        // Cancel switch that would go past playlist.
                        if temp.is_valid() {
                            let min_ahead = temp_rep
                                .lock()
                                .map(|g| g.get_min_ahead_time(temp.number))
                                .unwrap_or(0);
                            if min_ahead == 0 {
                                temp = Position::default();
                            }
                        }
                    }
                }
                if temp.is_valid() {
                    pos = temp;
                }
            }
        }

        let Some(rep_ref) = pos.rep.clone() else {
            return ChunkEntry::default();
        };

        let (datasegment, resolved_number, _b_gap, needs_index, init_seg, index_seg) = {
            let Ok(rep) = rep_ref.lock() else {
                return ChunkEntry::default();
            };
            let (ds, num, gap) = rep.get_next_media_segment(pos.number);
            let needs_idx = rep.needs_index();
            let init_s = if !pos.init_sent { rep.get_init_segment() } else { None };
            let idx_s = if needs_idx && !pos.index_sent {
                rep.get_index_segment()
            } else {
                None
            };
            (ds, num, gap, needs_idx, init_s, idx_s)
        };
        pos.number = resolved_number;

        if datasegment.is_none() && (!needs_index || pos.index_sent) {
            return ChunkEntry::default();
        }

        let mut segment: Option<Arc<dyn ISegment>> = None;
        let mut used_data_segment = false;

        if !pos.init_sent {
            segment = init_seg;
            if segment.is_none() {
                pos.advance();
            }
        }

        if segment.is_none() && !pos.index_sent {
            if needs_index {
                segment = index_seg;
            }
            if segment.is_none() {
                pos.advance();
            }
        }

        if segment.is_none() {
            segment = datasegment.clone();
            used_data_segment = true;
        }

        let Some(seg) = segment else {
            return ChunkEntry::default();
        };

        let Some(mut segment_chunk) = seg.to_chunk(&self.resources, pos.number, &rep_ref) else {
            return ChunkEntry::default();
        };

        if !used_data_segment {
            if let Some(ref ds) = datasegment {
                segment_chunk
                    .set_discontinuity_sequence_number(ds.get_discontinuity_sequence_number());
            }
        }

        let mut start_time = VLC_TICK_INVALID;
        let mut duration = 0;
        let display_time = datasegment
            .as_ref()
            .map_or(VLC_TICK_INVALID, |ds| ds.get_display_time());

        if let Ok(rep) = rep_ref.lock() {
            if let Some((st, dur)) = rep.get_playback_time_duration_by_segment_number(pos.number) {
                start_time = st.saturating_add(VLC_TICK_0);
                duration = dur;
            }
        }

        ChunkEntry::new(segment_chunk, pos, start_time, duration, display_time)
    }

    pub fn get_next_chunk(&mut self, switch_allowed: bool) -> Option<Box<dyn ChunkInterface>> {
        if self.adaptation_set.is_none() || !self.next.is_valid() {
            return None;
        }

        if self.chunks_sequence.is_empty() {
            let chunk = self.prepare_chunk(switch_allowed, self.next.clone());
            self.chunks_sequence.push_back(chunk);
        }

        let front_valid = self.chunks_sequence.front().is_some_and(ChunkEntry::is_valid);
        if !front_valid {
            self.chunks_sequence.pop_front();
            return None;
        }

        let (chunk_pos, chunk_discontinuity, discontinuity_sequence_number) = {
            let front = self.chunks_sequence.front()?;
            let ck = front.chunk.as_ref()?;
            (
                front.pos.clone(),
                ck.is_discontinuity(),
                ck.discontinuity_sequence_number(),
            )
        };

        // `next` == wanted chunk pos
        let mut b_gap = self.next.number != chunk_pos.number;
        let b_switched = !rep_ptr_eq(&self.current.rep, &chunk_pos.rep) || self.current.rep.is_none();
        let mut b_discontinuity = chunk_discontinuity && self.current.is_valid();
        if b_discontinuity && self.current.number == self.next.number {
            // Same segment and indexes already sent -> discontinuity was already handled.
            b_discontinuity = false;
        }

        if b_switched {
            self.notify(&TrackerEvent::RepresentationSwitch(
                RepresentationSwitchEvent {
                    prev: self.current.rep.clone(),
                    next: chunk_pos.rep.clone(),
                },
            ));
            self.initializing = true;
        }

        // Advance or suppress duplicate events.
        self.current = chunk_pos.clone();
        self.next = chunk_pos;

        if self.format == StreamFormatType::Unsupported {
            // Cannot return chunk because no demux will be created.
            return None;
        }

        let mut chunk = self.chunks_sequence.pop_front()?;
        let raw_chunk = chunk.chunk.take()?;
        let mut chunk_format = raw_chunk.stream_format();

        let returned_chunk: Box<dyn ChunkInterface> = if chunk_format == StreamFormatType::Unknown {
            let mut wrapped = ProbeableChunk::new(raw_chunk);
            let peeked = wrapped.peek();
            chunk_format = StreamFormat::probe(peeked);
            if chunk_format == StreamFormatType::Unknown {
                chunk_format = StreamFormat::from_mime(wrapped.content_type());
            }
            wrapped.set_stream_format(chunk_format);
            Box::new(wrapped)
        } else {
            raw_chunk.into_chunk_interface()
        };

        if chunk_format != self.format && chunk_format != StreamFormatType::Unknown {
            self.format = chunk_format;
            self.notify(&TrackerEvent::FormatChange(FormatChangedEvent {
                format: self.format,
            }));
        }

        if self.initializing {
            b_gap = false;
            self.initializing = false;
        }

        if b_gap {
            self.notify(&TrackerEvent::SegmentGap(SegmentGapEvent));
        }

        if b_discontinuity {
            self.notify(&TrackerEvent::Discontinuity(DiscontinuityEvent {
                discontinuity_sequence_number,
            }));
        }

        if let Some(ref adapt_set) = self.adaptation_set {
            self.notify(&TrackerEvent::SegmentChange(SegmentChangedEvent {
                id: adapt_set.get_id(),
                sequence: discontinuity_sequence_number,
                starttime: chunk.starttime,
                duration: chunk.duration,
                displaytime: chunk.displaytime,
            }));
        }

        if !b_gap {
            self.next.advance();
        }

        Some(returned_chunk)
    }

    pub fn set_position_by_time(
        &mut self,
        time: VlcTick,
        restarted: bool,
        tryonly: bool,
    ) -> bool {
        let mut pos = match self.current.rep.clone() {
            Some(rep) => Position::new(rep, self.current.number),
            None => Position::default(),
        };
        if !pos.is_valid() {
            pos.rep = self.logic_next_rep(None);
        }

        let Some(rep_ref) = pos.rep.clone() else {
            return false;
        };

        // Stream might not have been loaded at all (HLS) or expired.
        let needs_upd = rep_ref
            .lock()
            .map(|g| g.needs_update(pos.number))
            .unwrap_or(false);
        if needs_upd {
            let (updated, rep_id) = match rep_ref.lock() {
                Ok(mut guard) => {
                    let ok = guard.run_local_updates(&self.resources);
                    if ok {
                        guard.schedule_next_update(pos.number, true);
                    }
                    (ok, guard.get_id())
                }
                Err(_) => (false, AdaptiveId::default()),
            };
            if !updated {
                self.last_error = Some(format!("Failed to update Representation {rep_id}"));
                return false;
            }
            self.notify(&TrackerEvent::RepresentationUpdated(
                RepresentationUpdatedEvent { rep: Arc::clone(&rep_ref) },
            ));
        }

        let found_num = rep_ref
            .lock()
            .ok()
            .and_then(|g| g.get_segment_number_by_time(time));
        if let Some(num) = found_num {
            pos.number = num;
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
        self.current = Position::default();
        self.next = pos.clone();
        self.reset_chunks_sequence();
        let resume_time = self.get_playback_time(true);
        self.notify(&TrackerEvent::PositionChange(PositionChangedEvent {
            resume_time,
        }));
    }

    pub fn get_start_position(&self) -> Position {
        let mut pos = Position::default();
        pos.rep = self.logic_next_rep(None);
        if let Some(ref rep_ref) = pos.rep {
            let b_updated = {
                let Ok(mut rep) = rep_ref.lock() else {
                    return pos;
                };
                rep.needs_update(pos.number) && rep.run_local_updates(&self.resources)
            };
            pos.number = self.buffering_logic.get_start_segment_number(rep_ref);
            if let Ok(mut rep) = rep_ref.lock() {
                rep.schedule_next_update(pos.number, b_updated);
            }
            if b_updated {
                self.notify(&TrackerEvent::RepresentationUpdated(
                    RepresentationUpdatedEvent { rep: Arc::clone(rep_ref) },
                ));
            }
        }
        pos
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

    pub fn get_playback_time(&self, b_next: bool) -> VlcTick {
        let rep = self.current.rep.clone().or_else(|| self.logic_next_rep(None));
        if let Some(rep_ref) = rep {
            let seg_num = if b_next { self.next.number } else { self.current.number };
            if let Ok(guard) = rep_ref.lock() {
                if let Some((time, _duration)) =
                    guard.get_playback_time_duration_by_segment_number(seg_num)
                {
                    return time;
                }
            }
        }
        0
    }

    pub fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
        let rep_ref = self.current.rep.as_ref()?;
        rep_ref
            .lock()
            .ok()
            .and_then(|g| g.get_media_playback_range())
    }

    pub fn get_min_ahead_time(&self) -> VlcTick {
        let rep = self.current.rep.clone().or_else(|| self.logic_next_rep(None));
        if let Some(rep_ref) = rep {
            let needs_upd = rep_ref
                .lock()
                .map(|g| g.needs_update(self.next.number))
                .unwrap_or(false);
            if needs_upd {
                let b_updated = rep_ref
                    .lock()
                    .map(|mut g| {
                        let updated = g.run_local_updates(&self.resources);
                        g.schedule_next_update(self.next.number, updated);
                        updated
                    })
                    .unwrap_or(false);
                if b_updated {
                    self.notify(&TrackerEvent::RepresentationUpdated(
                        RepresentationUpdatedEvent { rep: Arc::clone(&rep_ref) },
                    ));
                }
            }
            let mut start_number = self.current.number;
            if start_number == INVALID_SEGMENT_NUMBER {
                start_number = self.buffering_logic.get_start_segment_number(&rep_ref);
            }
            if start_number != INVALID_SEGMENT_NUMBER {
                return rep_ref
                    .lock()
                    .map(|g| g.get_min_ahead_time(start_number))
                    .unwrap_or(0);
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
            .ok()
            .and_then(|g| g.get_reference(discontinuity_sequence, time))
    }

    pub fn update_synchronization_reference(&self, discontinuity_sequence: u64, t: &Times) {
        if let Ok(mut guard) = self.synchronization_references.lock() {
            guard.add_reference(discontinuity_sequence, t);
        }
    }

    pub fn notify_buffering_state(&self, enabled: bool) {
        if let Some(ref adapt_set) = self.adaptation_set {
            self.notify(&TrackerEvent::BufferingStateUpdate(
                BufferingStateUpdatedEvent {
                    id: adapt_set.get_id(),
                    enabled,
                },
            ));
        }
    }

    pub fn notify_buffering_level(
        &self,
        minimum: VlcTick,
        maximum: VlcTick,
        current: VlcTick,
        target: VlcTick,
    ) {
        if let Some(ref adapt_set) = self.adaptation_set {
            self.notify(&TrackerEvent::BufferingLevelChange(
                BufferingLevelChangedEvent {
                    id: adapt_set.get_id(),
                    minimum,
                    maximum,
                    current,
                    target,
                },
            ));
        }
    }

    pub fn register_listener(&mut self, listener: Arc<Mutex<dyn SegmentTrackerListener>>) {
        self.listeners.push(ListenerTarget::Listener(listener));
    }

    pub fn buffering_available(&self) -> bool {
        if let Some(ref adapt_set) = self.adaptation_set {
            if adapt_set.is_live() {
                return self.get_min_ahead_time() > 0;
            }
        }
        true
    }

    pub fn update_selected(&mut self) -> bool {
        let mut b_updated = false;
        if let Some(ref rep_ref) = self.current.rep.clone() {
            let needs_upd = rep_ref
                .lock()
                .map(|g| g.needs_update(self.next.number))
                .unwrap_or(false);
            if needs_upd {
                b_updated = rep_ref
                    .lock()
                    .map(|mut g| {
                        let updated = g.run_local_updates(&self.resources);
                        g.schedule_next_update(self.current.number, updated);
                        updated
                    })
                    .unwrap_or(false);
                if b_updated {
                    self.notify(&TrackerEvent::RepresentationUpdated(
                        RepresentationUpdatedEvent { rep: Arc::clone(rep_ref) },
                    ));
                }
            }

            let cannot_update = rep_ref
                .lock()
                .map(|g| g.can_no_longer_update())
                .unwrap_or(false);
            if cannot_update {
                self.notify(&TrackerEvent::RepresentationUpdateFailed(
                    RepresentationUpdateFailedEvent { rep: Arc::clone(rep_ref) },
                ));
            }
        }
        b_updated
    }

    pub fn current_format(&self) -> StreamFormat {
        self.format
    }

    pub fn is_initializing(&self) -> bool {
        self.initializing
    }

    pub fn current_position(&self) -> &Position {
        &self.current
    }

    pub fn next_position(&self) -> &Position {
        &self.next
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    fn notify(&self, event: &TrackerEvent) {
        for listener in &self.listeners {
            listener.notify(event);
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

    struct MockChunk {
        data: Vec<u8>,
        read_pos: usize,
        content_type: String,
        format: StreamFormat,
        discontinuity: bool,
        discontinuity_seq: u64,
    }

    impl MockChunk {
        fn new(data: Vec<u8>, content_type: &str, discontinuity: bool, seq: u64) -> Self {
            Self {
                data,
                read_pos: 0,
                content_type: content_type.to_string(),
                format: StreamFormat::from_type(StreamFormatType::Unknown),
                discontinuity,
                discontinuity_seq: seq,
            }
        }
    }

    impl ChunkInterface for MockChunk {
        fn content_type(&self) -> &str {
            &self.content_type
        }

        fn stream_format(&self) -> StreamFormat {
            self.format
        }

        fn set_stream_format(&mut self, format: StreamFormat) {
            self.format = format;
        }

        fn read_bytes(&mut self, max_len: usize) -> Vec<u8> {
            let avail = self.data.len().saturating_sub(self.read_pos);
            let take = avail.min(max_len);
            let slice = self.data[self.read_pos..self.read_pos + take].to_vec();
            self.read_pos += take;
            slice
        }

        fn has_more_data(&self) -> bool {
            self.read_pos < self.data.len()
        }
    }

    impl SegmentChunk for MockChunk {
        fn is_discontinuity(&self) -> bool {
            self.discontinuity
        }

        fn discontinuity_sequence_number(&self) -> u64 {
            self.discontinuity_seq
        }

        fn set_discontinuity_sequence_number(&mut self, seq: u64) {
            self.discontinuity_seq = seq;
        }

        fn into_chunk_interface(self: Box<Self>) -> Box<dyn ChunkInterface> {
            self
        }
    }

    struct MockSegment {
        payload: Vec<u8>,
        content_type: String,
        discontinuity: bool,
        discontinuity_seq: u64,
        display_time: VlcTick,
    }

    impl ISegment for MockSegment {
        fn get_discontinuity_sequence_number(&self) -> u64 {
            self.discontinuity_seq
        }

        fn get_display_time(&self) -> VlcTick {
            self.display_time
        }

        fn to_chunk(
            &self,
            _resources: &Arc<Mutex<dyn SharedResources>>,
            _number: u64,
            _rep: &RepresentationRef,
        ) -> Option<Box<dyn SegmentChunk>> {
            Some(Box::new(MockChunk::new(
                self.payload.clone(),
                &self.content_type,
                self.discontinuity,
                self.discontinuity_seq,
            )))
        }
    }

    struct MockRep {
        id: AdaptiveId,
        init_seg: Option<Arc<dyn ISegment>>,
        index_seg: Option<Arc<dyn ISegment>>,
        media_segs: Vec<(u64, Arc<dyn ISegment>)>,
        needs_update_flag: bool,
        update_succeeds: bool,
        cannot_update: bool,
        min_ahead: VlcTick,
        scheduled_updates: Vec<(u64, bool)>,
    }

    impl BaseRepresentation for MockRep {
        fn get_id(&self) -> AdaptiveId {
            self.id.clone()
        }

        fn get_codecs_desc(&self) -> CodecDescriptionList {
            vec![CodecDescription {
                codec: "avc1".to_string(),
                fourcc: VlcFourcc::from_bytes(*b"H264"),
            }]
        }

        fn translate_segment_number(&self, number: u64, _from_rep: Option<&RepresentationRef>) -> u64 {
            number
        }

        fn needs_update(&self, _number: u64) -> bool {
            self.needs_update_flag
        }

        fn run_local_updates(&mut self, _resources: &Arc<Mutex<dyn SharedResources>>) -> bool {
            if self.update_succeeds {
                self.needs_update_flag = false;
                true
            } else {
                false
            }
        }

        fn schedule_next_update(&mut self, number: u64, updated: bool) {
            self.scheduled_updates.push((number, updated));
        }

        fn get_min_ahead_time(&self, _number: u64) -> VlcTick {
            self.min_ahead
        }

        fn get_next_media_segment(&self, number: u64) -> (Option<Arc<dyn ISegment>>, u64, bool) {
            for (seg_no, seg) in &self.media_segs {
                if *seg_no >= number {
                    return (Some(Arc::clone(seg)), *seg_no, *seg_no != number);
                }
            }
            (None, number, true)
        }

        fn needs_index(&self) -> bool {
            self.index_seg.is_some()
        }

        fn get_init_segment(&self) -> Option<Arc<dyn ISegment>> {
            self.init_seg.clone()
        }

        fn get_index_segment(&self) -> Option<Arc<dyn ISegment>> {
            self.index_seg.clone()
        }

        fn get_playback_time_duration_by_segment_number(
            &self,
            number: u64,
        ) -> Option<(VlcTick, VlcTick)> {
            let dur = vlc_tick_from_sec(2);
            Some(((number as VlcTick).saturating_mul(dur), dur))
        }

        fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
            let dur = vlc_tick_from_sec(2);
            if time < 0 { None } else { Some((time / dur) as u64) }
        }

        fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
            Some((0, vlc_tick_from_sec(20), vlc_tick_from_sec(20)))
        }

        fn can_no_longer_update(&self) -> bool {
            self.cannot_update
        }
    }

    struct MockAdaptSet {
        id: AdaptiveId,
        aligned: bool,
        live: bool,
    }

    impl BaseAdaptationSet for MockAdaptSet {
        fn get_id(&self) -> AdaptiveId {
            self.id.clone()
        }

        fn get_role(&self) -> StreamRole {
            StreamRole::Main
        }

        fn is_segment_aligned(&self) -> bool {
            self.aligned
        }

        fn is_live(&self) -> bool {
            self.live
        }
    }

    struct MockLogic {
        reps: Vec<RepresentationRef>,
        idx: usize,
        events: Vec<TrackerEventType>,
    }

    impl SegmentTrackerListener for MockLogic {
        fn tracker_event(&mut self, event: &TrackerEvent) {
            self.events.push(event.get_type());
        }
    }

    impl AdaptationLogic for MockLogic {
        fn get_next_representation(
            &mut self,
            _adaptation_set: &dyn BaseAdaptationSet,
            current: Option<&RepresentationRef>,
        ) -> Option<RepresentationRef> {
            if current.is_some() && self.idx + 1 < self.reps.len() {
                self.idx += 1;
            }
            self.reps.get(self.idx).cloned()
        }
    }

    struct FixedBufferingLogic(u64);
    impl BufferingLogic for FixedBufferingLogic {
        fn get_start_segment_number(&self, _rep: &RepresentationRef) -> u64 {
            self.0
        }
    }

    #[derive(Default)]
    struct EventLog {
        events: Vec<TrackerEvent>,
    }

    impl SegmentTrackerListener for EventLog {
        fn tracker_event(&mut self, event: &TrackerEvent) {
            self.events.push(event.clone());
        }
    }

    fn mp4_payload(tag: &[u8; 4]) -> Vec<u8> {
        let mut buf = vec![0, 0, 0, 12];
        buf.extend_from_slice(tag);
        buf.extend_from_slice(b"isom");
        buf
    }

    #[test]
    fn position_validity_advance_and_display() {
        let invalid = Position::default();
        assert!(!invalid.is_valid());
        assert_eq!(invalid.to_string(), "invalid");

        let rep: RepresentationRef = Arc::new(Mutex::new(MockRep {
            id: AdaptiveId::from("rep0"),
            init_seg: None,
            index_seg: None,
            media_segs: Vec::new(),
            needs_update_flag: false,
            update_succeeds: true,
            cannot_update: false,
            min_ahead: vlc_tick_from_sec(4),
            scheduled_updates: Vec::new(),
        }));

        let mut pos = Position::new(rep, 42);
        assert!(pos.is_valid());
        assert_eq!(pos.to_string(), "seg# 42 0:0 rep0");

        pos.advance();
        assert_eq!(pos.to_string(), "seg# 42 1:0 rep0");

        pos.advance();
        assert_eq!(pos.to_string(), "seg# 42 1:1 rep0");

        pos.advance();
        assert_eq!(pos.to_string(), "seg# 43 1:1 rep0");
    }

    #[test]
    fn stream_format_probe_and_mime() {
        let mut ts = vec![0u8; 200];
        ts[0] = 0x47;
        ts[188] = 0x47;
        assert_eq!(StreamFormat::probe(&ts), StreamFormatType::MPEG2TS);

        assert_eq!(StreamFormat::probe(&mp4_payload(b"ftyp")), StreamFormatType::MP4);
        assert_eq!(StreamFormat::probe(b"\xEF\xBB\xBFWEBVTT\n"), StreamFormatType::WebVTT);
        assert_eq!(StreamFormat::probe(b"\x1A\x45\xDF\xA3\x9F"), StreamFormatType::WebM);
        assert_eq!(StreamFormat::probe(b"OggS\x00"), StreamFormatType::Ogg);
        assert_eq!(StreamFormat::probe(b"\xFF\xF1\x50\x80"), StreamFormatType::PackedAAC);
        assert_eq!(StreamFormat::probe(b"\xFF\xFB\x90\x00\x00"), StreamFormatType::PackedMP3);
        assert_eq!(StreamFormat::probe(b"\x0B\x77\x00\x00\x00"), StreamFormatType::PackedAC3);

        assert_eq!(StreamFormat::from_mime("video/mp4"), StreamFormatType::MP4);
        assert_eq!(StreamFormat::from_mime("audio/mp2t"), StreamFormatType::MPEG2TS);
        assert_eq!(StreamFormat::from_mime("application/ttml+xml"), StreamFormatType::TTML);
        assert_eq!(StreamFormat::from_mime("text/vtt"), StreamFormatType::WebVTT);
    }

    #[test]
    fn segment_tracker_init_media_progression_and_reset() {
        let init_seg: Arc<dyn ISegment> = Arc::new(MockSegment {
            payload: mp4_payload(b"ftyp"),
            content_type: "video/mp4".to_string(),
            discontinuity: false,
            discontinuity_seq: 3,
            display_time: VLC_TICK_INVALID,
        });
        let media_seg: Arc<dyn ISegment> = Arc::new(MockSegment {
            payload: mp4_payload(b"moof"),
            content_type: "video/mp4".to_string(),
            discontinuity: false,
            discontinuity_seq: 3,
            display_time: vlc_tick_from_sec(10),
        });
        let rep: RepresentationRef = Arc::new(Mutex::new(MockRep {
            id: AdaptiveId::from("v720"),
            init_seg: Some(init_seg),
            index_seg: None,
            media_segs: vec![(0, media_seg)],
            needs_update_flag: false,
            update_succeeds: true,
            cannot_update: false,
            min_ahead: vlc_tick_from_sec(6),
            scheduled_updates: Vec::new(),
        }));

        let resources: Arc<Mutex<dyn SharedResources>> =
            Arc::new(Mutex::new(DefaultSharedResources));
        let logic = Arc::new(Mutex::new(MockLogic {
            reps: vec![Arc::clone(&rep)],
            idx: 0,
            events: Vec::new(),
        }));
        let buffering: Arc<dyn BufferingLogic> = Arc::new(FixedBufferingLogic(0));
        let adapt_set: Arc<dyn BaseAdaptationSet> = Arc::new(MockAdaptSet {
            id: AdaptiveId::from("adapt0"),
            aligned: true,
            live: false,
        });
        let sync_refs = Arc::new(Mutex::new(SynchronizationReferences::new()));
        let event_log = Arc::new(Mutex::new(EventLog::default()));

        let mut tracker = SegmentTracker::new(
            resources,
            Arc::clone(&logic) as Arc<Mutex<dyn AdaptationLogic>>,
            buffering,
            Some(adapt_set),
            sync_refs,
        );
        tracker.register_listener(Arc::clone(&event_log) as Arc<Mutex<dyn SegmentTrackerListener>>);

        assert!(tracker.set_start_position());
        assert_eq!(tracker.get_stream_role(), StreamRole::Main);
        assert_eq!(tracker.get_codecs_desc().len(), 1);

        // First chunk should be init segment wrapped & probed as MP4.
        let mut c1 = tracker.get_next_chunk(false).expect("init chunk");
        assert_eq!(c1.stream_format(), StreamFormatType::MP4);
        assert_eq!(&c1.read_bytes(8)[4..8], b"ftyp");
        assert_eq!(tracker.current_format(), StreamFormatType::MP4);
        assert!(!tracker.is_initializing());

        // Second chunk should be media segment 0 (init_sent=true, index_sent=true).
        let mut c2 = tracker.get_next_chunk(false).expect("media chunk");
        assert_eq!(&c2.read_bytes(8)[4..8], b"moof");
        assert_eq!(tracker.next_position().number, 1);

        // No segment 1 -> returns None.
        assert!(tracker.get_next_chunk(false).is_none());

        tracker.reset();
        assert!(!tracker.current_position().is_valid());
        assert_eq!(tracker.current_format(), StreamFormatType::Unknown);

        let types: Vec<TrackerEventType> = event_log
            .lock()
            .unwrap()
            .events
            .iter()
            .map(TrackerEvent::get_type)
            .collect();
        assert_eq!(
            types,
            vec![
                TrackerEventType::RepresentationSwitch,
                TrackerEventType::FormatChange,
                TrackerEventType::SegmentChange,
                TrackerEventType::SegmentChange,
                TrackerEventType::RepresentationSwitch,
            ]
        );
    }

    #[test]
    fn segment_tracker_switch_discontinuity_and_gap() {
        let seg0: Arc<dyn ISegment> = Arc::new(MockSegment {
            payload: mp4_payload(b"moof"),
            content_type: "video/mp4".to_string(),
            discontinuity: false,
            discontinuity_seq: 1,
            display_time: VLC_TICK_INVALID,
        });
        // Segment 2 leaves a gap from expected segment 1 and signals a discontinuity.
        let seg2_hi: Arc<dyn ISegment> = Arc::new(MockSegment {
            payload: mp4_payload(b"moof"),
            content_type: "video/mp4".to_string(),
            discontinuity: true,
            discontinuity_seq: 2,
            display_time: VLC_TICK_INVALID,
        });

        let rep_lo: RepresentationRef = Arc::new(Mutex::new(MockRep {
            id: AdaptiveId::from("lo"),
            init_seg: None,
            index_seg: None,
            media_segs: vec![(0, seg0)],
            needs_update_flag: false,
            update_succeeds: true,
            cannot_update: false,
            min_ahead: vlc_tick_from_sec(4),
            scheduled_updates: Vec::new(),
        }));
        let rep_hi: RepresentationRef = Arc::new(Mutex::new(MockRep {
            id: AdaptiveId::from("hi"),
            init_seg: None,
            index_seg: None,
            media_segs: vec![(2, seg2_hi)],
            needs_update_flag: false,
            update_succeeds: true,
            cannot_update: false,
            min_ahead: vlc_tick_from_sec(4),
            scheduled_updates: Vec::new(),
        }));

        let resources: Arc<Mutex<dyn SharedResources>> =
            Arc::new(Mutex::new(DefaultSharedResources));
        let logic = Arc::new(Mutex::new(MockLogic {
            reps: vec![rep_lo, rep_hi],
            idx: 0,
            events: Vec::new(),
        }));
        let buffering: Arc<dyn BufferingLogic> = Arc::new(FixedBufferingLogic(0));
        let adapt_set: Arc<dyn BaseAdaptationSet> = Arc::new(MockAdaptSet {
            id: AdaptiveId::from("v"),
            aligned: true,
            live: false,
        });
        let sync_refs = Arc::new(Mutex::new(SynchronizationReferences::new()));
        let event_log = Arc::new(Mutex::new(EventLog::default()));

        let mut tracker =
            SegmentTracker::new(resources, logic, buffering, Some(adapt_set), sync_refs);
        tracker.register_listener(Arc::clone(&event_log) as Arc<Mutex<dyn SegmentTrackerListener>>);

        assert!(tracker.set_start_position());
        assert!(tracker.get_next_chunk(false).is_some());
        assert!(tracker.get_next_chunk(true).is_some());

        let log = event_log.lock().unwrap();
        let has_switch_to_hi = log.events.iter().any(|e| {
            matches!(
                e,
                TrackerEvent::RepresentationSwitch(RepresentationSwitchEvent {
                    prev: Some(_),
                    next: Some(_),
                })
            )
        });
        let has_discontinuity = log.events.iter().any(|e| {
            matches!(
                e,
                TrackerEvent::Discontinuity(DiscontinuityEvent {
                    discontinuity_sequence_number: 2
                })
            )
        });
        assert!(has_switch_to_hi);
        assert!(has_discontinuity);
    }

    #[test]
    fn segment_tracker_seek_buffering_and_sync_references() {
        let seg1: Arc<dyn ISegment> = Arc::new(MockSegment {
            payload: mp4_payload(b"moof"),
            content_type: "video/mp4".to_string(),
            discontinuity: false,
            discontinuity_seq: 0,
            display_time: VLC_TICK_INVALID,
        });
        let rep: RepresentationRef = Arc::new(Mutex::new(MockRep {
            id: AdaptiveId::from("live0"),
            init_seg: None,
            index_seg: None,
            media_segs: vec![(1, seg1)],
            needs_update_flag: true,
            update_succeeds: true,
            cannot_update: true,
            min_ahead: vlc_tick_from_sec(4),
            scheduled_updates: Vec::new(),
        }));

        let resources: Arc<Mutex<dyn SharedResources>> =
            Arc::new(Mutex::new(DefaultSharedResources));
        let logic = Arc::new(Mutex::new(MockLogic {
            reps: vec![Arc::clone(&rep)],
            idx: 0,
            events: Vec::new(),
        }));
        let buffering: Arc<dyn BufferingLogic> = Arc::new(FixedBufferingLogic(1));
        let adapt_set: Arc<dyn BaseAdaptationSet> = Arc::new(MockAdaptSet {
            id: AdaptiveId::from("live"),
            aligned: true,
            live: true,
        });
        let sync_refs = Arc::new(Mutex::new(SynchronizationReferences::new()));
        let event_log = Arc::new(Mutex::new(EventLog::default()));

        let mut tracker =
            SegmentTracker::new(resources, logic, buffering, Some(adapt_set), sync_refs);
        tracker.register_listener(Arc::clone(&event_log) as Arc<Mutex<dyn SegmentTrackerListener>>);

        assert!(tracker.buffering_available());
        assert!(tracker.set_position_by_time(vlc_tick_from_sec(2), true, true));
        assert!(!tracker.next_position().is_valid());

        assert!(tracker.set_position_by_time(vlc_tick_from_sec(2), true, false));
        assert_eq!(tracker.next_position().number, 1);
        assert_eq!(tracker.get_playback_time(true), vlc_tick_from_sec(2));

        assert!(tracker.get_next_chunk(false).is_some());
        assert_eq!(
            tracker.get_media_playback_range(),
            Some((0, vlc_tick_from_sec(20), vlc_tick_from_sec(20)))
        );

        tracker.update_selected();
        tracker.notify_buffering_state(true);
        tracker.notify_buffering_level(0, vlc_tick_from_sec(10), vlc_tick_from_sec(4), vlc_tick_from_sec(6));

        let times = Times::new(SegmentTimes::new(100, 200, 300), 400);
        tracker.update_synchronization_reference(7, &times);
        assert_eq!(tracker.get_synchronization_reference(7, 0), Some((7, times)));

        let log = event_log.lock().unwrap();
        assert!(log
            .events
            .iter()
            .any(|e| matches!(e, TrackerEvent::RepresentationUpdateFailed(_))));
        assert!(log
            .events
            .iter()
            .any(|e| matches!(e, TrackerEvent::BufferingStateUpdate(_))));
        assert!(log
            .events
            .iter()
            .any(|e| matches!(e, TrackerEvent::BufferingLevelChange(_))));
    }
}
