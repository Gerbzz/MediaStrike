//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/SegmentTracker.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/test/SegmentTracker.cpp` (and matching contracts from
//!   `modules/demux/adaptive/SegmentTracker.{hpp,cpp}`, `StreamFormat.{hpp,cpp}`, `Time.hpp`,
//!   `playlist/BaseRepresentation.cpp`, `playlist/SegmentList.cpp`, `playlist/SegmentBaseType.cpp`,
//!   `logic/BufferingLogic.cpp`, and `modules/demux/hls/playlist/HLSRepresentation.cpp`).
//! - Copyright (C) 2022 VideoLabs, VideoLAN and VLC Authors.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Scaled time (`stime_t` in `adaptive`).
pub type Stime = i64;

/// Sentinel invalid segment sequence number (`std::numeric_limits<uint64_t>::max()`).
pub const INVALID_SEGMENT_NUMBER: u64 = u64::MAX;

static NEXT_REP_INSTANCE_ID: AtomicUsize = AtomicUsize::new(1);

fn alloc_rep_instance_id() -> usize {
    NEXT_REP_INSTANCE_ID.fetch_add(1, Ordering::Relaxed)
}

/// Rational timescale converter (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Timescale {
    pub scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    pub fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i64;
        let v = t / scale;
        let r = t % scale;
        v * CLOCK_FREQ + r * CLOCK_FREQ / scale
    }

    pub fn to_scaled(self, t: VlcTick) -> Stime {
        let scale = self.scale as i64;
        let v = t / CLOCK_FREQ;
        let r = t % CLOCK_FREQ;
        v * scale + r * scale / CLOCK_FREQ
    }
}

/// Identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId(pub String);

impl AdaptiveId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Stream format classification (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct StreamFormat {
    pub kind: StreamFormatType,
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

    pub fn from_mime(mimetype: &str) -> Self {
        let lower = mimetype.to_ascii_lowercase();
        let kind = match lower.split_once('/') {
            Some((_, "mp4")) => StreamFormatType::Mp4,
            Some((_, "aac")) => StreamFormatType::PackedAac,
            Some((_, "mpeg")) | Some((_, "mp3")) => StreamFormatType::PackedMp3,
            Some((_, "ac3")) => StreamFormatType::PackedAc3,
            Some((_, "mp2t")) => StreamFormatType::Mpeg2Ts,
            Some((_, "vtt")) => StreamFormatType::WebVtt,
            Some((_, "ttml+xml")) => StreamFormatType::Ttml,
            Some((_, "webm")) => StreamFormatType::WebM,
            _ => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    pub fn from_bytes(mut data: &[u8]) -> Self {
        // Skip PNG junk if present.
        if data.len() >= 20 && &data[..8] == b"\x89PNG\x0D\x0A\x1A\x0A" {
            data = &data[8..];
            while data.len() >= 12 {
                let chunk_len = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
                let cktype = VlcFourcc::from_bytes([data[4], data[5], data[6], data[7]]);
                if chunk_len > data.len() - 12 {
                    break;
                }
                data = &data[12 + chunk_len..];
                if cktype == VlcFourcc::from_bytes(*b"IEND") {
                    break;
                }
            }
        }

        // Skip leading ID3v2 tags if present.
        while data.len() >= 10 && &data[..3] == b"ID3" {
            let b6 = data[6];
            let b7 = data[7];
            let b8 = data[8];
            let b9 = data[9];
            if (b6 | b7 | b8 | b9) & 0x80 != 0 {
                break;
            }
            let body_size = ((b6 as usize) << 21)
                | ((b7 as usize) << 14)
                | ((b8 as usize) << 7)
                | (b9 as usize);
            let total = 10 + body_size + if (data[5] & 0x10) != 0 { 10 } else { 0 };
            if total >= data.len() || total == 0 {
                return Self::new(StreamFormatType::Unknown);
            }
            data = &data[total..];
        }

        let kind = if data.len() > 188 && data[0] == 0x47 && data[188] == 0x47 {
            StreamFormatType::Mpeg2Ts
        } else if data.len() > 8
            && matches!(&data[4..8], b"ftyp" | b"moov" | b"moof" | b"emsg")
        {
            StreamFormatType::Mp4
        } else if is_webvtt(data) {
            StreamFormatType::WebVtt
        } else if data.len() > 4 && data[..4] == [0x1A, 0x45, 0xDF, 0xA3] {
            StreamFormatType::WebM
        } else if data.len() > 4 && &data[..4] == b"OggS" {
            StreamFormatType::Ogg
        } else if data.len() > 3 && (&data[..2] == b"\xFF\xF1" || &data[..2] == b"\xFF\xF9") {
            StreamFormatType::PackedAac
        } else if data.len() > 4 && data[0] == 0xFF && (data[1] & 0xE6) > 0xE0 {
            StreamFormatType::PackedMp3
        } else if data.len() > 4 && data[0] == 0x0b && data[1] == 0x77 {
            StreamFormatType::PackedAc3
        } else {
            StreamFormatType::Unknown
        };

        Self { kind }
    }

    pub const fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::Mpeg2Ts => "TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "Timed Text",
            StreamFormatType::PackedAac => "Packed AAC",
            StreamFormatType::PackedMp3 => "Packed MP3",
            StreamFormatType::PackedAc3 => "Packed AC-3",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

fn is_webvtt(data: &[u8]) -> bool {
    const WEBVTT_WITH_BOM: [u8; 9] = [0xEF, 0xBB, 0xBF, b'W', b'E', b'B', b'V', b'T', b'T'];
    for offset in [3usize, 0usize] {
        let sig = &WEBVTT_WITH_BOM[offset..];
        if data.len() > sig.len() && &data[..sig.len()] == sig {
            let next = data[sig.len()];
            if matches!(next, b'\n' | b'\r' | b' ' | b'\t') {
                return true;
            }
        }
    }
    false
}

/// Byte range (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BytesRange {
    pub start: usize,
    pub end: Option<usize>,
}

/// Chunk type (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ChunkType {
    #[default]
    Segment,
    Init,
    Index,
}

/// HTTP request status (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RequestStatus {
    Success,
    GenericError,
}

/// Chunk source interface (`adaptive::http::AbstractChunkSource`).
pub trait ChunkSource {
    fn get_content_type(&self) -> &str;
    fn get_request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, sz: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn get_bytes_read(&self) -> usize;
}

/// In-memory mock chunk source (`DummyChunkSource` in `test/SegmentTracker.cpp`).
#[derive(Debug, Clone)]
pub struct DummyChunkSource {
    pub chunk_type: ChunkType,
    pub range: BytesRange,
    data: Vec<u8>,
    offset: usize,
    content_type: String,
}

impl DummyChunkSource {
    pub fn new(
        chunk_type: ChunkType,
        range: BytesRange,
        data: Vec<u8>,
        content_type: impl Into<String>,
    ) -> Self {
        Self {
            chunk_type,
            range,
            data,
            offset: 0,
            content_type: content_type.into(),
        }
    }
}

impl ChunkSource for DummyChunkSource {
    fn get_content_type(&self) -> &str {
        &self.content_type
    }

    fn get_request_status(&self) -> RequestStatus {
        if !self.data.is_empty() {
            RequestStatus::Success
        } else {
            RequestStatus::GenericError
        }
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        let remain = self.data.len().saturating_sub(self.offset);
        let slice = self.data[self.offset..self.offset + remain].to_vec();
        self.offset += remain;
        Some(VlcFrame::new(slice))
    }

    fn read(&mut self, mut sz: usize) -> Option<VlcFrame> {
        let remain = self.data.len().saturating_sub(self.offset);
        if remain < sz {
            sz = remain;
        }
        let slice = self.data[self.offset..self.offset + sz].to_vec();
        self.offset += sz;
        Some(VlcFrame::new(slice))
    }

    fn has_more_data(&self) -> bool {
        self.offset < self.data.len()
    }

    fn get_bytes_read(&self) -> usize {
        self.offset
    }
}

/// Mock HTTP connection manager (`DummyConnectionManager` in `test/SegmentTracker.cpp`).
#[derive(Debug, Default, Clone)]
pub struct DummyConnectionManager {
    pub data: BTreeMap<String, Vec<u8>>,
}

impl DummyConnectionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn make_source(
        &self,
        uri: &str,
        _id: &AdaptiveId,
        chunk_type: ChunkType,
        range: BytesRange,
    ) -> DummyChunkSource {
        let bytes = self.data.get(uri).cloned().unwrap_or_default();
        DummyChunkSource::new(chunk_type, range, bytes, uri)
    }
}

/// Shared resources passed to segment/playlist updaters (`adaptive::SharedResources`).
#[derive(Debug, Default)]
pub struct SharedResources {
    pub conn_manager: DummyConnectionManager,
}

impl SharedResources {
    pub fn new(conn_manager: DummyConnectionManager) -> Self {
        Self { conn_manager }
    }
}

/// Synchronization reference timestamp pair (`adaptive::SegmentTimes`, `Times`,
/// `SynchronizationReferences`).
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

#[derive(Debug, Default)]
pub struct SynchronizationReferences {
    refs: VecDeque<(u64, Times)>,
}

impl SynchronizationReferences {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_reference(&mut self, seq: u64, t: Times) {
        const QUARTER_ROLL: VlcTick = (0x1FFF_FFFF_i64 * 100 / 9) >> 2;
        for (existing_seq, existing_times) in &mut self.refs {
            if *existing_seq == seq {
                if t.continuous - existing_times.continuous > QUARTER_ROLL {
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

    pub fn get_reference(&self, seq: u64, _time: VlcTick) -> Option<(u64, Times)> {
        self.refs.iter().find(|(s, _)| *s == seq).copied()
    }
}

/// Segment representation (`adaptive::playlist::Segment` / `InitSegment`).
#[derive(Debug, Clone)]
pub struct Segment {
    pub sequence_number: u64,
    pub discontinuity_sequence_number: u64,
    pub discontinuity: bool,
    pub start_time: Stime,
    pub duration: Stime,
    pub display_time: VlcTick,
    pub source_url: String,
    pub chunk_type: ChunkType,
}

impl Segment {
    pub fn new_media() -> Self {
        Self {
            sequence_number: 0,
            discontinuity_sequence_number: 0,
            discontinuity: false,
            start_time: 0,
            duration: 0,
            display_time: VLC_TICK_INVALID,
            source_url: String::new(),
            chunk_type: ChunkType::Segment,
        }
    }

    pub fn new_init(source_url: impl Into<String>) -> Self {
        Self {
            sequence_number: 0,
            discontinuity_sequence_number: 0,
            discontinuity: false,
            start_time: 0,
            duration: 0,
            display_time: VLC_TICK_INVALID,
            source_url: source_url.into(),
            chunk_type: ChunkType::Init,
        }
    }

    pub fn to_chunk(
        &self,
        resources: &SharedResources,
        id: &AdaptiveId,
    ) -> Option<SegmentChunk> {
        let source = resources.conn_manager.make_source(
            &self.source_url,
            id,
            self.chunk_type,
            BytesRange::default(),
        );
        Some(SegmentChunk {
            source,
            stream_format: StreamFormat::new(StreamFormatType::Unknown),
            discontinuity: self.discontinuity,
            discontinuity_sequence_number: self.discontinuity_sequence_number,
        })
    }
}

/// Segment chunk (`adaptive::playlist::SegmentChunk` + `ProbeableChunk`).
#[derive(Debug, Clone)]
pub struct SegmentChunk {
    pub source: DummyChunkSource,
    pub stream_format: StreamFormat,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
}

impl SegmentChunk {
    pub fn get_content_type(&self) -> &str {
        self.source.get_content_type()
    }

    pub fn get_stream_format(&self) -> StreamFormat {
        self.stream_format
    }

    pub fn set_stream_format(&mut self, fmt: StreamFormat) {
        self.stream_format = fmt;
    }

    pub fn peek_bytes(&self) -> &[u8] {
        let end = self.source.data.len().min(StreamFormat::PEEK_SIZE);
        &self.source.data[..end]
    }
}

/// Segment list (`adaptive::playlist::SegmentList`).
#[derive(Debug, Clone, Default)]
pub struct SegmentList {
    pub timescale: Timescale,
    pub segments: Vec<Segment>,
    pub initialisation_segment: Option<Segment>,
    pub index_segment: Option<Segment>,
    pub relative_mediatimes: bool,
    pub total_length: Stime,
    pub inherited_duration: Stime,
    pub inherited_start_number: u64,
}

impl SegmentList {
    pub fn new(timescale: Timescale) -> Self {
        Self {
            timescale,
            ..Self::default()
        }
    }

    pub fn add_segment(&mut self, seg: Segment) {
        self.total_length += seg.duration;
        self.segments.push(seg);
    }

    pub fn get_media_segment(&self, number: u64) -> Option<&Segment> {
        for seg in &self.segments {
            if seg.sequence_number == number {
                return Some(seg);
            } else if seg.sequence_number > number {
                break;
            }
        }
        None
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)> {
        for seg in &self.segments {
            if seg.sequence_number >= pos {
                let new_pos = seg.sequence_number;
                let gap = new_pos != pos;
                return Some((seg, new_pos, gap));
            }
        }
        None
    }

    pub fn get_start_segment_number(&self) -> u64 {
        self.segments
            .first()
            .map(|s| s.sequence_number)
            .unwrap_or(self.inherited_start_number)
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == INVALID_SEGMENT_NUMBER || self.segments.is_empty() {
            return None;
        }
        let first = self.segments.first()?;
        if first.sequence_number > number {
            return None;
        }
        let mut stime = first.start_time;
        let mut sduration = 0;
        let mut found = false;
        for seg in &self.segments {
            sduration = if seg.duration != 0 {
                seg.duration
            } else {
                self.inherited_duration
            };
            if seg.sequence_number == number {
                found = true;
                break;
            }
            stime += sduration;
        }
        if !found {
            return None;
        }
        Some((self.timescale.to_time(stime), self.timescale.to_time(sduration)))
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if !self.timescale.is_valid() {
            return None;
        }
        let scaled = self.timescale.to_scaled(time);
        find_segment_number_by_scaled_time(&self.segments, scaled)
    }

    pub fn get_min_ahead_time(&self, cur_num: u64) -> VlcTick {
        let mut min_time = 0;
        for seg in &self.segments {
            if seg.sequence_number > cur_num {
                min_time += self.timescale.to_time(seg.duration);
            }
        }
        min_time
    }
}

/// Matches `AbstractSegmentBaseType::findSegmentByScaledTime`.
pub fn find_segment_by_scaled_time(segments: &[Segment], time: Stime) -> Option<&Segment> {
    if segments.is_empty() || (segments.len() > 1 && segments[1].start_time == 0) {
        return None;
    }
    let mut ret = None;
    for (idx, seg) in segments.iter().enumerate() {
        if seg.start_time > time {
            if idx == 0 {
                return None;
            }
            break;
        }
        ret = Some(seg);
    }
    ret
}

/// Matches `AbstractSegmentBaseType::findSegmentNumberByScaledTime`.
pub fn find_segment_number_by_scaled_time(segments: &[Segment], time: Stime) -> Option<u64> {
    find_segment_by_scaled_time(segments, time).map(|s| s.sequence_number)
}

/// Representation flavor (`DummyRepresentation` vs `DummyHLSRepresentation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RepresentationKind {
    Base,
    Hls { target_duration: i64 },
}

/// Adaptive representation (`BaseRepresentation` / `DummyRepresentation` / `DummyHLSRepresentation`).
#[derive(Debug, Clone)]
pub struct Representation {
    pub instance_id: usize,
    pub id: AdaptiveId,
    pub bandwidth: u64,
    pub kind: RepresentationKind,
    pub segment_list: Option<SegmentList>,
}

impl Representation {
    pub fn new_dummy(id: impl Into<String>) -> Self {
        Self {
            instance_id: alloc_rep_instance_id(),
            id: AdaptiveId::new(id),
            bandwidth: 0,
            kind: RepresentationKind::Base,
            segment_list: None,
        }
    }

    pub fn new_dummy_hls(id: impl Into<String>, target_duration: i64) -> Self {
        Self {
            instance_id: alloc_rep_instance_id(),
            id: AdaptiveId::new(id),
            bandwidth: 0,
            kind: RepresentationKind::Hls { target_duration },
            segment_list: None,
        }
    }

    pub fn get_stream_format(&self) -> StreamFormat {
        StreamFormat::new(StreamFormatType::Unknown)
    }

    pub fn needs_update(&self, _number: u64) -> bool {
        false
    }

    pub fn run_local_updates(&mut self, _resources: &SharedResources) -> bool {
        false
    }

    pub fn schedule_next_update(&mut self, _number: u64, _updated: bool) {}

    pub fn can_no_longer_update(&self) -> bool {
        false
    }

    pub fn needs_index(&self) -> bool {
        false
    }

    pub fn get_init_segment(&self) -> Option<&Segment> {
        self.segment_list
            .as_ref()
            .and_then(|sl| sl.initialisation_segment.as_ref())
    }

    pub fn get_index_segment(&self) -> Option<&Segment> {
        self.segment_list
            .as_ref()
            .and_then(|sl| sl.index_segment.as_ref())
    }

    pub fn get_media_segment(&self, number: u64) -> Option<&Segment> {
        self.segment_list
            .as_ref()
            .and_then(|sl| sl.get_media_segment(number))
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(&Segment, u64, bool)> {
        self.segment_list
            .as_ref()
            .and_then(|sl| sl.get_next_media_segment(pos))
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        self.segment_list
            .as_ref()
            .and_then(|sl| sl.get_playback_time_duration_by_segment_number(number))
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        self.segment_list
            .as_ref()
            .and_then(|sl| sl.get_segment_number_by_time(time))
    }

    pub fn get_min_ahead_time(&self, cur_num: u64) -> VlcTick {
        self.segment_list
            .as_ref()
            .map(|sl| sl.get_min_ahead_time(cur_num))
            .unwrap_or(0)
    }

    /// Mirrors `BaseRepresentation::translateSegmentNumber` and
    /// `HLSRepresentation::translateSegmentNumber`.
    pub fn translate_segment_number(&self, num: u64, from: &Representation) -> u64 {
        let target_duration = match self.kind {
            RepresentationKind::Base => return num,
            RepresentationKind::Hls { target_duration } => target_duration,
        };
        if let RepresentationKind::Hls {
            target_duration: from_target_duration,
        } = from.kind
        {
            if target_duration == from_target_duration {
                return num;
            }
        }

        let Some(from_seg) = from.get_media_segment(num) else {
            return INVALID_SEGMENT_NUMBER;
        };
        let Some(segment_list) = &self.segment_list else {
            return INVALID_SEGMENT_NUMBER;
        };
        let discontinuity_seq = from_seg.discontinuity_sequence_number;

        if !segment_list.relative_mediatimes {
            let wanted_in = from_seg.start_time;
            let wanted_out = wanted_in + from_seg.duration;
            for seg in &segment_list.segments {
                if seg.discontinuity_sequence_number < discontinuity_seq {
                    continue;
                }
                let seg_in = seg.start_time;
                let seg_out = seg_in + seg.duration;
                if wanted_in >= seg_in && wanted_in < seg_out {
                    return seg.sequence_number;
                }
                if wanted_out >= seg_in && wanted_out < seg_out {
                    return seg.sequence_number;
                }
            }
        } else if segment_list.total_length != 0 {
            if let Some(first_from) = segment_list.segments.first() {
                let length = segment_list.total_length;
                let relpos = (from_seg.start_time - first_from.start_time) as f64 / length as f64;
                let lookup =
                    first_from.start_time + (segment_list.total_length as f64 * relpos) as Stime;
                for seg in &segment_list.segments {
                    if seg.discontinuity_sequence_number < discontinuity_seq {
                        continue;
                    }
                    let seg_in = seg.start_time;
                    let seg_out = seg_in + seg.duration;
                    if lookup >= seg_in && lookup < seg_out {
                        return seg.sequence_number;
                    }
                }
            }
        }

        INVALID_SEGMENT_NUMBER
    }
}

pub type RepHandle = Rc<RefCell<Representation>>;

/// Adaptation set (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Default)]
pub struct BaseAdaptationSet {
    pub id: AdaptiveId,
    pub representations: Vec<RepHandle>,
    pub segment_aligned: Option<bool>,
    pub live: bool,
    pub presentation_start_offset: VlcTick,
}

impl BaseAdaptationSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_representation(&mut self, rep: RepHandle) {
        let bw = rep.borrow().bandwidth;
        let idx = self
            .representations
            .partition_point(|r| r.borrow().bandwidth <= bw);
        self.representations.insert(idx, rep);
    }

    pub fn is_segment_aligned(&self) -> bool {
        self.segment_aligned.unwrap_or(true)
    }

    pub fn get_representations(&self) -> &[RepHandle] {
        &self.representations
    }
}

/// Adaptation logic (`DummyLogic` in `test/SegmentTracker.cpp`).
#[derive(Debug, Default)]
pub struct DummyLogic {
    pub repindex: usize,
}

impl DummyLogic {
    pub fn new() -> Self {
        Self { repindex: 0 }
    }

    pub fn get_next_representation(
        &self,
        set: &BaseAdaptationSet,
        _current: Option<&RepHandle>,
    ) -> Option<RepHandle> {
        set.get_representations().get(self.repindex).cloned()
    }
}

/// Buffering logic (`DefaultBufferingLogic`).
#[derive(Debug, Default)]
pub struct DefaultBufferingLogic;

impl DefaultBufferingLogic {
    pub fn get_start_segment_number(&self, adapt_set: &BaseAdaptationSet, rep: &RepHandle) -> u64 {
        let rep_b = rep.borrow();
        let Some(sl) = &rep_b.segment_list else {
            return 0;
        };
        let mut num = sl.get_start_segment_number();
        let offset = adapt_set.presentation_start_offset;
        if offset > 0 {
            if let Some((start_time, _)) = sl.get_playback_time_duration_by_segment_number(num) {
                if let Some(found) = sl.get_segment_number_by_time(start_time + offset) {
                    num = found;
                }
            }
        }
        num
    }
}

/// Tracker event types (`TrackerEvent::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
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

/// Tracker event payload (`TrackerEvent` hierarchy).
#[derive(Debug, Clone)]
pub enum TrackerEvent {
    Discontinuity {
        discontinuity_sequence_number: u64,
    },
    SegmentGap,
    RepresentationSwitch {
        prev: Option<usize>,
        next: Option<usize>,
    },
    RepresentationUpdated {
        rep_id: usize,
    },
    RepresentationUpdateFailed {
        rep_id: usize,
    },
    FormatChange {
        format: StreamFormat,
    },
    SegmentChange {
        id: AdaptiveId,
        sequence: u64,
        starttime: VlcTick,
        duration: VlcTick,
        displaytime: VlcTick,
    },
    PositionChange {
        resume_time: VlcTick,
    },
}

impl TrackerEvent {
    pub const fn event_type(&self) -> TrackerEventType {
        match self {
            Self::Discontinuity { .. } => TrackerEventType::Discontinuity,
            Self::SegmentGap => TrackerEventType::SegmentGap,
            Self::RepresentationSwitch { .. } => TrackerEventType::RepresentationSwitch,
            Self::RepresentationUpdated { .. } => TrackerEventType::RepresentationUpdated,
            Self::RepresentationUpdateFailed { .. } => TrackerEventType::RepresentationUpdateFailed,
            Self::FormatChange { .. } => TrackerEventType::FormatChange,
            Self::SegmentChange { .. } => TrackerEventType::SegmentChange,
            Self::PositionChange { .. } => TrackerEventType::PositionChange,
        }
    }
}

/// Representation pointer sentinel matching `SegmentTrackerListener`'s `0xdeadbeef` / `nullptr`
/// checks without unsafe pointer casts.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RepRef {
    Sentinel,
    Null,
    Rep(usize),
}

/// Listener interface (`SegmentTrackerListenerInterface`).
pub trait SegmentTrackerListenerInterface {
    fn tracker_event(&mut self, event: &TrackerEvent);
}

/// Event recorder (`SegmentTrackerListener` in `test/SegmentTracker.cpp`).
#[derive(Debug)]
pub struct SegmentTrackerListener {
    pub events: BTreeSet<TrackerEventType>,
    pub segment_sequence: u64,
    pub segment_displaytime: VlcTick,
    pub segment_starttime: VlcTick,
    pub segment_duration: VlcTick,
    pub format: StreamFormat,
    pub rep_prev: RepRef,
    pub rep_next: RepRef,
    pub discontinuity: bool,
    pub resume_time: VlcTick,
}

impl Default for SegmentTrackerListener {
    fn default() -> Self {
        let mut s = Self {
            events: BTreeSet::new(),
            segment_sequence: u64::MAX - 1,
            segment_displaytime: -1,
            segment_starttime: -1,
            segment_duration: -1,
            format: StreamFormat::default(),
            rep_prev: RepRef::Sentinel,
            rep_next: RepRef::Sentinel,
            discontinuity: false,
            resume_time: -1,
        };
        s.reset();
        s
    }
}

impl SegmentTrackerListener {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn occured(&self, t: TrackerEventType) -> bool {
        self.events.contains(&t)
    }

    pub fn reset(&mut self) {
        self.events.clear();
        self.segment_sequence = u64::MAX - 1;
        self.segment_displaytime = -1;
        self.segment_starttime = -1;
        self.segment_duration = -1;
        self.format = StreamFormat::default();
        self.rep_prev = RepRef::Sentinel;
        self.rep_next = RepRef::Sentinel;
        self.discontinuity = false;
        self.resume_time = -1;
    }
}

impl SegmentTrackerListenerInterface for SegmentTrackerListener {
    fn tracker_event(&mut self, event: &TrackerEvent) {
        match event {
            TrackerEvent::SegmentChange {
                sequence,
                displaytime,
                starttime,
                duration,
                ..
            } => {
                self.segment_displaytime = *displaytime;
                self.segment_duration = *duration;
                self.segment_sequence = *sequence;
                self.segment_starttime = *starttime;
            }
            TrackerEvent::FormatChange { format } => {
                self.format = *format;
            }
            TrackerEvent::RepresentationSwitch { prev, next } => {
                self.rep_prev = prev.map_or(RepRef::Null, RepRef::Rep);
                self.rep_next = next.map_or(RepRef::Null, RepRef::Rep);
            }
            TrackerEvent::Discontinuity { .. } => {
                self.discontinuity = true;
            }
            TrackerEvent::PositionChange { resume_time } => {
                self.resume_time = *resume_time;
            }
            _ => return,
        }
        self.events.insert(event.event_type());
    }
}

/// Segment tracker position (`SegmentTracker::Position`).
#[derive(Debug, Clone)]
pub struct Position {
    pub number: u64,
    pub rep: Option<RepHandle>,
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
    pub fn with_rep(rep: RepHandle, number: u64) -> Self {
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

    pub fn advance(&mut self) {
        if self.is_valid() {
            if self.index_sent {
                self.number += 1;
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
        if let Some(rep) = &self.rep {
            if self.number != INVALID_SEGMENT_NUMBER {
                return write!(
                    f,
                    "seg# {} {}:{} {}",
                    self.number,
                    self.init_sent as u8,
                    self.index_sent as u8,
                    rep.borrow().id
                );
            }
        }
        f.write_str("invalid")
    }
}

#[derive(Debug, Clone)]
struct ChunkEntry {
    chunk: Option<SegmentChunk>,
    pos: Position,
    displaytime: VlcTick,
    starttime: VlcTick,
    duration: VlcTick,
}

impl ChunkEntry {
    fn invalid() -> Self {
        Self {
            chunk: None,
            pos: Position::default(),
            displaytime: VLC_TICK_INVALID,
            starttime: VLC_TICK_INVALID,
            duration: 0,
        }
    }

    fn is_valid(&self) -> bool {
        self.chunk.is_some() && self.pos.is_valid()
    }
}

/// Core segment tracker state machine (`adaptive::SegmentTracker`).
pub struct SegmentTracker {
    initializing: bool,
    current: Position,
    next: Position,
    format: StreamFormat,
    chunks_sequence: VecDeque<ChunkEntry>,
    pub resources: SharedResources,
    pub synchronization_references: SynchronizationReferences,
    pub logic: Rc<RefCell<DummyLogic>>,
    pub buffering_logic: DefaultBufferingLogic,
    pub adaptation_set: Rc<RefCell<BaseAdaptationSet>>,
    listeners: Vec<Rc<RefCell<SegmentTrackerListener>>>,
}

impl SegmentTracker {
    pub fn new(
        resources: SharedResources,
        logic: Rc<RefCell<DummyLogic>>,
        buffering_logic: DefaultBufferingLogic,
        adaptation_set: Rc<RefCell<BaseAdaptationSet>>,
        synchronization_references: SynchronizationReferences,
    ) -> Self {
        Self {
            initializing: true,
            current: Position::default(),
            next: Position::default(),
            format: StreamFormat::new(StreamFormatType::Unknown),
            chunks_sequence: VecDeque::new(),
            resources,
            synchronization_references,
            logic,
            buffering_logic,
            adaptation_set,
            listeners: Vec::new(),
        }
    }

    pub fn register_listener(&mut self, listener: Rc<RefCell<SegmentTrackerListener>>) {
        self.listeners.push(listener);
    }

    fn notify(&self, event: &TrackerEvent) {
        for listener in &self.listeners {
            listener.borrow_mut().tracker_event(event);
        }
    }

    pub fn reset(&mut self) {
        let prev = self.current.rep.as_ref().map(|r| r.borrow().instance_id);
        self.notify(&TrackerEvent::RepresentationSwitch { prev, next: None });
        self.current = Position::default();
        self.next = Position::default();
        self.chunks_sequence.clear();
        self.initializing = true;
        self.format = StreamFormat::new(StreamFormatType::Unknown);
    }

    pub fn get_start_position(&self) -> Position {
        let mut pos = Position::default();
        let adapt_set = self.adaptation_set.borrow();
        let Some(rep) = self.logic.borrow().get_next_representation(&adapt_set, None) else {
            return pos;
        };
        let updated = {
            let mut rep_mut = rep.borrow_mut();
            rep_mut.needs_update(pos.number) && rep_mut.run_local_updates(&self.resources)
        };
        pos.number = self
            .buffering_logic
            .get_start_segment_number(&adapt_set, &rep);
        rep.borrow_mut().schedule_next_update(pos.number, updated);
        pos.rep = Some(rep.clone());
        if updated {
            self.notify(&TrackerEvent::RepresentationUpdated {
                rep_id: rep.borrow().instance_id,
            });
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

    pub fn set_position(&mut self, pos: Position, restarted: bool) {
        if restarted {
            self.initializing = true;
        }
        self.current = Position::default();
        self.next = pos;
        self.chunks_sequence.clear();
        let resume_time = self.get_playback_time(true);
        self.notify(&TrackerEvent::PositionChange { resume_time });
    }

    pub fn set_position_by_time(
        &mut self,
        time: VlcTick,
        restarted: bool,
        try_only: bool,
    ) -> bool {
        let mut pos = Position {
            number: self.current.number,
            rep: self.current.rep.clone(),
            init_sent: false,
            index_sent: false,
        };
        if !pos.is_valid() {
            let adapt_set = self.adaptation_set.borrow();
            pos.rep = self.logic.borrow().get_next_representation(&adapt_set, None);
        }
        let Some(rep) = pos.rep.clone() else {
            return false;
        };

        let (updated, found_num) = {
            let mut rep_mut = rep.borrow_mut();
            let mut did_update = false;
            if rep_mut.needs_update(pos.number) {
                if !rep_mut.run_local_updates(&self.resources) {
                    return false;
                }
                rep_mut.schedule_next_update(pos.number, true);
                did_update = true;
            }
            let found = rep_mut.get_segment_number_by_time(time);
            (did_update, found)
        };
        if updated {
            self.notify(&TrackerEvent::RepresentationUpdated {
                rep_id: rep.borrow().instance_id,
            });
        }

        if let Some(num) = found_num {
            pos.number = num;
            if !try_only {
                self.set_position(pos, restarted);
            }
            true
        } else {
            false
        }
    }

    pub fn get_playback_time(&self, use_next: bool) -> VlcTick {
        let adapt_set = self.adaptation_set.borrow();
        let rep = self
            .current
            .rep
            .clone()
            .or_else(|| self.logic.borrow().get_next_representation(&adapt_set, None));
        let number = if use_next {
            self.next.number
        } else {
            self.current.number
        };
        if let Some(r) = rep {
            if let Some((time, _dur)) = r
                .borrow()
                .get_playback_time_duration_by_segment_number(number)
            {
                return time;
            }
        }
        0
    }

    fn prepare_chunk(&self, mut switch_allowed: bool, mut pos: Position) -> ChunkEntry {
        if !pos.is_valid() {
            pos = self.get_start_position();
            if !pos.is_valid() {
                return ChunkEntry::invalid();
            }
        } else {
            let adapt_set = self.adaptation_set.borrow();
            if !adapt_set.is_segment_aligned() || !pos.init_sent || !pos.index_sent {
                switch_allowed = false;
            }

            if switch_allowed {
                let mut temp = Position::default();
                temp.rep = self
                    .logic
                    .borrow()
                    .get_next_representation(&adapt_set, pos.rep.as_ref());
                if let (Some(temp_rep), Some(pos_rep)) = (&temp.rep, &pos.rep) {
                    if !Rc::ptr_eq(temp_rep, pos_rep) {
                        let mut tr = temp_rep.borrow_mut();
                        let pr = pos_rep.borrow();
                        temp.number = tr.translate_segment_number(pos.number, &pr);
                        if tr.needs_update(temp.number) {
                            let ok = tr.run_local_updates(&self.resources);
                            tr.schedule_next_update(temp.number, ok);
                        }
                        if temp.number == INVALID_SEGMENT_NUMBER {
                            temp.number = tr.translate_segment_number(pos.number, &pr);
                        }
                        if temp.number != INVALID_SEGMENT_NUMBER
                            && tr.get_min_ahead_time(temp.number) == 0
                        {
                            temp.number = INVALID_SEGMENT_NUMBER;
                            drop(tr);
                            drop(pr);
                            temp.rep = None;
                        }
                    }
                }
                if temp.is_valid() {
                    pos = temp;
                }
            }
        }

        let Some(rep_rc) = pos.rep.clone() else {
            return ChunkEntry::invalid();
        };

        let rep = rep_rc.borrow();
        let data_seg_info = rep.get_next_media_segment(pos.number);
        if let Some((_, new_pos, _)) = data_seg_info {
            pos.number = new_pos;
        } else if !rep.needs_index() || pos.index_sent {
            return ChunkEntry::invalid();
        }

        let mut selected_seg: Option<&Segment> = None;
        if !pos.init_sent {
            selected_seg = rep.get_init_segment();
            if selected_seg.is_none() {
                pos.advance();
            }
        }
        if selected_seg.is_none() && !pos.index_sent {
            if rep.needs_index() {
                selected_seg = rep.get_index_segment();
            }
            if selected_seg.is_none() {
                pos.advance();
            }
        }

        let data_seg = data_seg_info.map(|(s, _, _)| s);
        let is_non_data = selected_seg.is_some();
        let segment = match selected_seg.or(data_seg) {
            Some(s) => s,
            None => return ChunkEntry::invalid(),
        };

        let Some(mut segment_chunk) = segment.to_chunk(&self.resources, &rep.id) else {
            return ChunkEntry::invalid();
        };

        if is_non_data {
            if let Some(ds) = data_seg {
                segment_chunk.discontinuity_sequence_number = ds.discontinuity_sequence_number;
            }
        }

        let displaytime = data_seg
            .map(|ds| ds.display_time)
            .unwrap_or(VLC_TICK_INVALID);
        let (starttime, duration) =
            match rep.get_playback_time_duration_by_segment_number(pos.number) {
                Some((t, d)) => (t + VLC_TICK_0, d),
                None => (VLC_TICK_INVALID, 0),
            };
        drop(rep);

        ChunkEntry {
            chunk: Some(segment_chunk),
            pos,
            displaytime,
            starttime,
            duration,
        }
    }

    pub fn get_next_chunk(&mut self, switch_allowed: bool) -> Option<SegmentChunk> {
        if !self.next.is_valid() {
            return None;
        }

        if self.chunks_sequence.is_empty() {
            let entry = self.prepare_chunk(switch_allowed, self.next.clone());
            self.chunks_sequence.push_back(entry);
        }

        let mut entry = self.chunks_sequence.front().cloned()?;
        if !entry.is_valid() {
            self.chunks_sequence.pop_front();
            return None;
        }

        let mut b_gap = self.next.number != entry.pos.number;
        let current_id = self.current.rep.as_ref().map(|r| r.borrow().instance_id);
        let entry_id = entry.pos.rep.as_ref().map(|r| r.borrow().instance_id);
        let b_switched = current_id != entry_id || current_id.is_none();

        let mut chunk = entry.chunk.take()?;
        let mut b_discontinuity = chunk.discontinuity && self.current.is_valid();
        if b_discontinuity && self.current.number == self.next.number {
            b_discontinuity = false;
        }
        let discontinuity_seq = chunk.discontinuity_sequence_number;

        if b_switched {
            self.notify(&TrackerEvent::RepresentationSwitch {
                prev: current_id,
                next: entry_id,
            });
            self.initializing = true;
        }

        self.current = entry.pos.clone();
        self.next = entry.pos;

        if self.format.kind == StreamFormatType::Unsupported {
            return None;
        }

        let mut chunk_format = chunk.get_stream_format();
        if chunk_format.kind == StreamFormatType::Unknown {
            chunk_format = StreamFormat::from_bytes(chunk.peek_bytes());
            if chunk_format.kind == StreamFormatType::Unknown {
                chunk_format = StreamFormat::from_mime(chunk.get_content_type());
            }
            chunk.set_stream_format(chunk_format);
        }

        if chunk_format != self.format && chunk_format.kind != StreamFormatType::Unknown {
            self.format = chunk_format;
            self.notify(&TrackerEvent::FormatChange {
                format: self.format,
            });
        }

        self.chunks_sequence.pop_front();

        if self.initializing {
            b_gap = false;
            self.initializing = false;
        }

        if b_gap {
            self.notify(&TrackerEvent::SegmentGap);
        }
        if b_discontinuity {
            self.notify(&TrackerEvent::Discontinuity {
                discontinuity_sequence_number: discontinuity_seq,
            });
        }

        let adapt_id = self.adaptation_set.borrow().id.clone();
        self.notify(&TrackerEvent::SegmentChange {
            id: adapt_id,
            sequence: discontinuity_seq,
            starttime: entry.starttime,
            duration: entry.duration,
            displaytime: entry.displaytime,
        });

        if !b_gap {
            self.next.advance();
        }

        Some(chunk)
    }
}

/// Builds a fresh `BaseAdaptationSet` (`CreatePlaylistPeriodAdaptationSet` in upstream test).
pub fn create_playlist_period_adaptation_set() -> Rc<RefCell<BaseAdaptationSet>> {
    Rc::new(RefCell::new(BaseAdaptationSet::new()))
}

/// Verifies format detection transitions across packed AAC and AC-3 segments.
pub fn segment_tracker_check_formats(
    adapt_set: &Rc<RefCell<BaseAdaptationSet>>,
    _logic: &Rc<RefCell<DummyLogic>>,
    tracker: &mut SegmentTracker,
    events: &Rc<RefCell<SegmentTrackerListener>>,
) -> Result<(), &'static str> {
    const START: Stime = 1337;
    let timescale = Timescale::new(100);

    let mut rep0 = Representation::new_dummy("0");
    let mut seg_list = SegmentList::new(timescale);
    for i in 0..3u64 {
        let mut seg = Segment::new_media();
        seg.sequence_number = 123 + i;
        seg.discontinuity_sequence_number = 456;
        seg.start_time = START + 100 * i as Stime;
        seg.duration = 100;
        seg.source_url = if i < 2 {
            "sample/aac".to_owned()
        } else {
            "sample/ac3".to_owned()
        };
        seg_list.add_segment(seg);
    }
    rep0.segment_list = Some(seg_list);
    adapt_set
        .borrow_mut()
        .add_representation(Rc::new(RefCell::new(rep0)));

    let pos = tracker.get_start_position();
    if !pos.is_valid() || pos.number != 123 {
        return Err("invalid start position");
    }
    if tracker.get_next_chunk(true).is_some() {
        return Err("expected None before set_start_position");
    }

    events.borrow_mut().reset();
    if !tracker.set_start_position() {
        return Err("set_start_position failed");
    }
    let _c0 = tracker.get_next_chunk(true).ok_or("missing chunk 0")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::SegmentChange)
            || !ev.occured(TrackerEventType::FormatChange)
            || ev.segment_starttime != timescale.to_time(START) + VLC_TICK_0
            || ev.segment_duration != timescale.to_time(100)
            || ev.segment_sequence != 456
            || ev.format != StreamFormat::new(StreamFormatType::PackedAac)
        {
            return Err("chunk 0 assertions failed");
        }
    }

    events.borrow_mut().reset();
    let _c1 = tracker.get_next_chunk(true).ok_or("missing chunk 1")?;
    {
        let ev = events.borrow();
        if ev.segment_starttime != timescale.to_time(START + 100) + VLC_TICK_0
            || ev.segment_duration != timescale.to_time(100)
            || ev.occured(TrackerEventType::FormatChange)
            || !ev.occured(TrackerEventType::SegmentChange)
        {
            return Err("chunk 1 assertions failed");
        }
    }

    events.borrow_mut().reset();
    let _c2 = tracker.get_next_chunk(true).ok_or("missing chunk 2")?;
    {
        let ev = events.borrow();
        if ev.segment_starttime != timescale.to_time(START + 200) + VLC_TICK_0
            || ev.segment_duration != timescale.to_time(100)
            || !ev.occured(TrackerEventType::FormatChange)
            || !ev.occured(TrackerEventType::SegmentChange)
            || ev.format != StreamFormat::new(StreamFormatType::PackedAc3)
        {
            return Err("chunk 2 assertions failed");
        }
    }

    events.borrow_mut().reset();
    if tracker.get_next_chunk(true).is_some() || events.borrow().occured(TrackerEventType::SegmentChange)
    {
        return Err("expected EOF after chunk 2");
    }

    Ok(())
}

/// Verifies position/alignment seeks (`SegmentTracker_check_seeks`).
pub fn segment_tracker_check_seeks(
    adapt_set: &Rc<RefCell<BaseAdaptationSet>>,
    _logic: &Rc<RefCell<DummyLogic>>,
    tracker: &mut SegmentTracker,
    events: &Rc<RefCell<SegmentTrackerListener>>,
) -> Result<(), &'static str> {
    const START: Stime = 1337;
    let timescale = Timescale::new(100);

    let mut rep0 = Representation::new_dummy("0");
    let mut seg_list = SegmentList::new(timescale);
    for i in 0..10u64 {
        let mut seg = Segment::new_media();
        seg.sequence_number = 123 + i;
        seg.discontinuity_sequence_number = 456;
        seg.start_time = START + 100 * i as Stime;
        seg.duration = 100;
        seg.source_url = "sample/aac".to_owned();
        seg_list.add_segment(seg);
    }
    rep0.segment_list = Some(seg_list);
    adapt_set
        .borrow_mut()
        .add_representation(Rc::new(RefCell::new(rep0)));

    events.borrow_mut().reset();
    if !tracker.set_position_by_time(VLC_TICK_0 + timescale.to_time(START + 250), false, true)
        || events.borrow().occured(TrackerEventType::PositionChange)
        || tracker.get_playback_time(false) != 0
    {
        return Err("tryonly seek failed");
    }

    events.borrow_mut().reset();
    if !tracker.set_position_by_time(VLC_TICK_0 + timescale.to_time(START + 250), false, false) {
        return Err("seek failed");
    }
    let _c0 = tracker.get_next_chunk(true).ok_or("missing seek chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::PositionChange)
            || ev.resume_time != timescale.to_time(START + 200)
            || tracker.get_playback_time(false) != timescale.to_time(START + 200)
        {
            return Err("seek playback time mismatch");
        }
    }

    // Past playlist, align to end.
    events.borrow_mut().reset();
    if !tracker.set_position_by_time(VLC_TICK_0 + timescale.to_time(START + 9999), false, false) {
        return Err("past-end seek failed");
    }
    let _c1 = tracker
        .get_next_chunk(true)
        .ok_or("missing end-aligned chunk")?;
    if !events.borrow().occured(TrackerEventType::PositionChange) {
        return Err("missing PositionChange on end-align");
    }

    // Out of playlist before start must fail.
    if tracker.set_position_by_time(VLC_TICK_0 + timescale.to_time(START / 2), false, true)
        || tracker.set_position_by_time(VLC_TICK_0 + timescale.to_time(START / 2), false, false)
    {
        return Err("before-start seek should fail");
    }

    // Restart playlist from startpos.
    events.borrow_mut().reset();
    let startpos = tracker.get_start_position();
    if !startpos.is_valid() {
        return Err("invalid startpos");
    }
    tracker.set_position(startpos, false);
    let _c2 = tracker.get_next_chunk(true).ok_or("missing restart chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::PositionChange)
            || ev.resume_time != timescale.to_time(START)
            || tracker.get_playback_time(false) != timescale.to_time(START)
        {
            return Err("restart position mismatch");
        }
    }

    // Go to unaligned pos.
    events.borrow_mut().reset();
    if !tracker.set_position_by_time(VLC_TICK_0 + timescale.to_time(START + 250), false, false) {
        return Err("unaligned seek failed");
    }
    let _c3 = tracker
        .get_next_chunk(true)
        .ok_or("missing unaligned chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::PositionChange)
            || ev.resume_time != timescale.to_time(START + 2 * 100)
            || tracker.get_playback_time(false) != timescale.to_time(START + 2 * 100)
        {
            return Err("unaligned playback time mismatch");
        }
    }

    Ok(())
}

/// Verifies variant switches, init segments, and discontinuity handling (`SegmentTracker_check_switches`).
pub fn segment_tracker_check_switches(
    adapt_set: &Rc<RefCell<BaseAdaptationSet>>,
    logic: &Rc<RefCell<DummyLogic>>,
    tracker: &mut SegmentTracker,
    events: &Rc<RefCell<SegmentTrackerListener>>,
) -> Result<(), &'static str> {
    const START: Stime = 1337;
    let timescale = Timescale::new(100);

    let mut rep0 = Representation::new_dummy("0");
    let mut sl0 = SegmentList::new(timescale);
    for i in 0..5u64 {
        let mut seg = Segment::new_media();
        seg.sequence_number = 123 + i;
        seg.discontinuity_sequence_number = 456;
        seg.start_time = START + 100 * i as Stime;
        seg.duration = 100;
        seg.source_url = "sample/aac".to_owned();
        sl0.add_segment(seg);
    }
    sl0.segments[4].discontinuity = true;
    sl0.segments[4].discontinuity_sequence_number = 457;
    rep0.segment_list = Some(sl0);
    let rep0_id = rep0.instance_id;
    adapt_set
        .borrow_mut()
        .add_representation(Rc::new(RefCell::new(rep0)));

    let mut rep1 = Representation::new_dummy("1");
    let mut sl1 = SegmentList::new(timescale);
    for i in 0..5u64 {
        let mut seg = Segment::new_media();
        seg.sequence_number = 123 + i;
        seg.discontinuity_sequence_number = 456;
        seg.start_time = START + 100 * i as Stime;
        seg.duration = 100;
        seg.source_url = "sample/aac".to_owned();
        sl1.add_segment(seg);
    }
    sl1.initialisation_segment = Some(Segment::new_init("sample/aacinit"));
    rep1.segment_list = Some(sl1);
    let rep1_id = rep1.instance_id;
    adapt_set
        .borrow_mut()
        .add_representation(Rc::new(RefCell::new(rep1)));

    if !adapt_set.borrow().is_segment_aligned()
        || adapt_set.borrow().get_representations().len() != 2
    {
        return Err("adaptation set setup invalid");
    }

    // Initial switch notification.
    events.borrow_mut().reset();
    if !tracker.set_start_position() {
        return Err("set_start_position failed");
    }
    let _c0 = tracker.get_next_chunk(true).ok_or("missing initial chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::RepresentationSwitch)
            || ev.rep_prev != RepRef::Null
            || ev.rep_next != RepRef::Rep(rep0_id)
        {
            return Err("initial switch mismatch");
        }
    }

    // Ask logic to switch, but disallow switch on next call.
    logic.borrow_mut().repindex = 1;
    events.borrow_mut().reset();
    let _c1 = tracker
        .get_next_chunk(false)
        .ok_or("missing non-switch chunk")?;
    if events
        .borrow()
        .occured(TrackerEventType::RepresentationSwitch)
    {
        return Err("unexpected switch when switch_allowed=false");
    }

    // Now allow switch -> emits init segment of rep1.
    events.borrow_mut().reset();
    let c2 = tracker.get_next_chunk(true).ok_or("missing init chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::RepresentationSwitch)
            || ev.rep_prev != RepRef::Rep(rep0_id)
            || ev.rep_next != RepRef::Rep(rep1_id)
            || c2.get_content_type() != "sample/aacinit"
            || ev.segment_starttime != timescale.to_time(START + 100 * 2) + VLC_TICK_0
            || ev.segment_duration != timescale.to_time(100)
            || ev.segment_sequence != 456
        {
            return Err("switch to rep1 init mismatch");
        }
    }

    // Check segment after init.
    events.borrow_mut().reset();
    let c3 = tracker
        .get_next_chunk(true)
        .ok_or("missing post-init segment")?;
    {
        let ev = events.borrow();
        if ev.occured(TrackerEventType::RepresentationSwitch)
            || c3.get_content_type() != "sample/aac"
            || ev.segment_starttime != timescale.to_time(START + 100 * 2) + VLC_TICK_0
            || ev.segment_duration != timescale.to_time(100)
            || ev.segment_sequence != 456
        {
            return Err("post-init segment mismatch");
        }
    }

    // Ask logic to switch back to rep0.
    logic.borrow_mut().repindex = 0;
    events.borrow_mut().reset();
    let _c4 = tracker
        .get_next_chunk(true)
        .ok_or("missing switch-back chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::RepresentationSwitch)
            || ev.rep_prev != RepRef::Rep(rep1_id)
            || ev.rep_next != RepRef::Rep(rep0_id)
        {
            return Err("switch-back mismatch");
        }
    }

    // Check continuity & sequence handling on segment 4.
    events.borrow_mut().reset();
    let _c5 = tracker
        .get_next_chunk(true)
        .ok_or("missing discontinuity chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::Discontinuity)
            || ev.segment_sequence != 457
            || !ev.discontinuity
        {
            return Err("discontinuity mismatch");
        }
    }

    // Reset playlist to rep1.
    logic.borrow_mut().repindex = 1;
    events.borrow_mut().reset();
    let startpos = tracker.get_start_position();
    if !startpos.is_valid() {
        return Err("invalid startpos on reset");
    }
    tracker.set_position(startpos, false);
    let c6 = tracker
        .get_next_chunk(true)
        .ok_or("missing rep1 reset init")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::RepresentationSwitch)
            || ev.rep_prev != RepRef::Null
            || ev.rep_next != RepRef::Rep(rep1_id)
            || c6.get_content_type() != "sample/aacinit"
        {
            return Err("reset to rep1 init mismatch");
        }
    }

    // Must not allow repA init to unmatched repB media segment.
    logic.borrow_mut().repindex = 0;
    events.borrow_mut().reset();
    let c7 = tracker
        .get_next_chunk(true)
        .ok_or("missing rep1 guarded media chunk")?;
    {
        let ev = events.borrow();
        if ev.occured(TrackerEventType::RepresentationSwitch)
            || c7.get_content_type() != "sample/aac"
        {
            return Err("guarded media switch should be blocked");
        }
    }

    // Should now allow switch on next segment.
    events.borrow_mut().reset();
    let _c8 = tracker
        .get_next_chunk(true)
        .ok_or("missing allowed post-init switch")?;
    if !events
        .borrow()
        .occured(TrackerEventType::RepresentationSwitch)
    {
        return Err("expected RepresentationSwitch on next segment");
    }

    Ok(())
}

/// Verifies position/alignment with HLS segment translation (`SegmentTracker_check_HLSseeks`).
pub fn segment_tracker_check_hls_seeks(
    adapt_set: &Rc<RefCell<BaseAdaptationSet>>,
    logic: &Rc<RefCell<DummyLogic>>,
    tracker: &mut SegmentTracker,
    events: &Rc<RefCell<SegmentTrackerListener>>,
) -> Result<(), &'static str> {
    const START: Stime = 1337;
    let timescale = Timescale::new(100);

    let mut rep0 = Representation::new_dummy_hls("0", 1);
    let mut sl0 = SegmentList::new(timescale);
    for i in 0..10u64 {
        let mut seg = Segment::new_media();
        seg.sequence_number = 123 + i;
        seg.start_time = START + 100 * i as Stime;
        seg.duration = 100;
        seg.source_url = "sample/aac".to_owned();
        sl0.add_segment(seg);
    }
    rep0.segment_list = Some(sl0);
    adapt_set
        .borrow_mut()
        .add_representation(Rc::new(RefCell::new(rep0)));

    let mut rep1 = Representation::new_dummy_hls("1", 3);
    let mut sl1 = SegmentList::new(timescale);
    for i in 0..4u64 {
        let mut seg = Segment::new_media();
        seg.sequence_number = 123 + i;
        seg.start_time = START + 250 * i as Stime;
        seg.duration = 250;
        seg.source_url = "sample/aac".to_owned();
        sl1.add_segment(seg);
    }
    rep1.segment_list = Some(sl1);
    adapt_set
        .borrow_mut()
        .add_representation(Rc::new(RefCell::new(rep1)));

    // On rep0:
    if !tracker.set_position_by_time(VLC_TICK_0 + timescale.to_time(START + 300), false, false) {
        return Err("HLS seek on rep0 failed");
    }
    let _c0 = tracker.get_next_chunk(true).ok_or("missing HLS rep0 chunk")?;
    {
        let ev = events.borrow();
        if !ev.occured(TrackerEventType::PositionChange)
            || ev.resume_time != timescale.to_time(START + 300)
            || tracker.get_playback_time(false) != timescale.to_time(START + 300)
        {
            return Err("HLS rep0 seek mismatch");
        }
    }

    // Switch to rep1:
    logic.borrow_mut().repindex = 1;
    events.borrow_mut().reset();
    let _c1 = tracker.get_next_chunk(true).ok_or("missing HLS rep1 chunk")?;
    if !events
        .borrow()
        .occured(TrackerEventType::RepresentationSwitch)
        || tracker.get_playback_time(false) != timescale.to_time(START + 250)
    {
        return Err("HLS rep1 translated switch mismatch");
    }

    Ok(())
}

type TestFn = fn(
    &Rc<RefCell<BaseAdaptationSet>>,
    &Rc<RefCell<DummyLogic>>,
    &mut SegmentTracker,
    &Rc<RefCell<SegmentTrackerListener>>,
) -> Result<(), &'static str>;

/// Prepares shared mock fixtures and runs a single test scenario (`Prepare_test`).
pub fn prepare_test(func: TestFn) -> Result<(), &'static str> {
    let mut conn_manager = DummyConnectionManager::new();
    conn_manager
        .data
        .insert("sample/aac".to_owned(), vec![0xFF, 0xF1, 0, 0]);
    conn_manager
        .data
        .insert("sample/ac3".to_owned(), vec![0x0b, 0x77, 0, 0, 0, 0]);
    conn_manager
        .data
        .insert("sample/aacinit".to_owned(), vec![0xFF, 0xF1, 0, 0]);

    let shared_res = SharedResources::new(conn_manager);
    let adapt_set = create_playlist_period_adaptation_set();
    let logic = Rc::new(RefCell::new(DummyLogic::new()));
    let mut tracker = SegmentTracker::new(
        shared_res,
        logic.clone(),
        DefaultBufferingLogic,
        adapt_set.clone(),
        SynchronizationReferences::new(),
    );
    let events = Rc::new(RefCell::new(SegmentTrackerListener::new()));
    tracker.register_listener(events.clone());

    func(&adapt_set, &logic, &mut tracker, &events)
}

/// Entrypoint running all 4 upstream `SegmentTracker_test` scenarios.
pub fn segment_tracker_test() -> Result<(), &'static str> {
    prepare_test(segment_tracker_check_formats)?;
    prepare_test(segment_tracker_check_seeks)?;
    prepare_test(segment_tracker_check_switches)?;
    prepare_test(segment_tracker_check_hls_seeks)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_formats_transitions() {
        prepare_test(segment_tracker_check_formats).expect("format checks should pass");
    }

    #[test]
    fn check_seeks_and_alignment() {
        prepare_test(segment_tracker_check_seeks).expect("seek checks should pass");
    }

    #[test]
    fn check_variant_switches_and_discontinuity() {
        prepare_test(segment_tracker_check_switches).expect("switch checks should pass");
    }

    #[test]
    fn check_hls_seeks_and_translation() {
        prepare_test(segment_tracker_check_hls_seeks).expect("HLS seek checks should pass");
    }

    #[test]
    fn check_timescale_and_stream_format_probes() {
        let ts = Timescale::new(100);
        assert_eq!(ts.to_time(250), vlc_tick_from_sec(2) + CLOCK_FREQ / 2);
        assert_eq!(ts.to_scaled(VLC_TICK_0 + ts.to_time(1637)), 1637);

        assert_eq!(
            StreamFormat::from_bytes(&[0xFF, 0xF1, 0, 0]).kind,
            StreamFormatType::PackedAac
        );
        assert_eq!(
            StreamFormat::from_bytes(&[0x0b, 0x77, 0, 0, 0, 0]).kind,
            StreamFormatType::PackedAc3
        );
        assert_eq!(
            StreamFormat::from_mime("audio/mp4").kind,
            StreamFormatType::Mp4
        );
    }
}
