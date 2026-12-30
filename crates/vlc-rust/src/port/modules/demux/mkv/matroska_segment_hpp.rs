//! Pure-Rust port of `modules/demux/mkv/matroska_segment.hpp` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/matroska_segment.hpp` (~213 LOC)
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module defines Matroska segment metadata, tag hierarchy (`TagTargetType`,
//! `SimpleTag`, `Tag`), EBML master reading, chapter/track/cue state, and the
//! `MatroskaSegment` (`matroska_segment_c`) container interface in 100% safe Rust.

use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Default Matroska tag target type level (`50`, corresponding to track/album/episode).
pub const DEFAULT_TAG_TARGET_TYPE: u64 = 50;

/// Default recursion depth limit for `SimpleTag` parsing (`level = 50` in upstream).
pub const DEFAULT_SIMPLE_TAG_LEVEL: i32 = 50;

/// Default Matroska timecode scale in nanoseconds (`1_000_000` ns = 1 ms).
pub const DEFAULT_MATROSKA_TIMESCALE: u64 = 1_000_000;

/// Unset EBML element file position sentinel.
pub const UNSET_ELEMENT_POSITION: i64 = -1;

/// Target scope of a Matroska `<Tag>` element (`tag_target_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TagTargetType {
    #[default]
    WholeSegment,
    TrackUid,
    EditionUid,
    ChapterUid,
    AttachmentUid,
}

/// Recursive key/value metadata entry inside a Matroska `<Tag>` (`SimpleTag`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SimpleTag {
    pub tag_name: String,
    pub lang: String,
    pub value: String,
    pub sub_tags: Vec<SimpleTag>,
}

/// Type alias mirroring `SimpleTag::sub_tags_t`.
pub type SubTags = Vec<SimpleTag>;

impl SimpleTag {
    /// Creates an empty `SimpleTag`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `SimpleTag` with name, language, and value.
    pub fn with_value(
        tag_name: impl Into<String>,
        lang: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            tag_name: tag_name.into(),
            lang: lang.into(),
            value: value.into(),
            sub_tags: Vec::new(),
        }
    }
}

/// Matroska `<Tag>` container binding target UIDs to `SimpleTag` entries (`Tag`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub tag_type: TagTargetType,
    pub target_type: u64,
    pub uid: u64,
    pub simple_tags: Vec<SimpleTag>,
}

/// Type alias mirroring `Tag::simple_tags_t`.
pub type SimpleTags = Vec<SimpleTag>;

impl Default for Tag {
    fn default() -> Self {
        Self {
            tag_type: TagTargetType::WholeSegment,
            target_type: DEFAULT_TAG_TARGET_TYPE,
            uid: 0,
            simple_tags: Vec::new(),
        }
    }
}

impl Tag {
    /// Creates a `Tag` initialized identically to upstream `Tag::Tag()`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// EBML read scope corresponding to `libebml::ScopeMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ScopeMode {
    #[default]
    AllData,
    PartialData,
    NoData,
}

/// Unique track identifier within a Matroska segment (`mkv_track_t::track_id_t`).
pub type TrackId = u64;

/// Map of track IDs to track descriptors (`matroska_segment_c::tracks_map_t`).
pub type TracksMap = BTreeMap<TrackId, MkvTrack>;

/// List of segment tags (`matroska_segment_c::tags_t`).
pub type Tags = Vec<Tag>;

/// Matroska block lacing mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LacingMode {
    #[default]
    None,
    Xiph,
    FixedSize,
    Ebml,
}

/// Elementary stream descriptor for a Matroska track (`mkv_track_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MkvTrack {
    pub track_id: TrackId,
    pub track_number: u64,
    pub uid: u64,
    pub category: EsCategory,
    pub codec_id: String,
    pub language: String,
    pub name: String,
    pub default_duration: VlcTick,
    pub enabled: bool,
    pub default_flag: bool,
    pub forced: bool,
    pub es_created: bool,
    pub extra_data: Vec<u8>,
}

impl Default for MkvTrack {
    fn default() -> Self {
        Self {
            track_id: 0,
            track_number: 0,
            uid: 0,
            category: EsCategory::Unknown,
            codec_id: String::new(),
            language: String::from("eng"),
            name: String::new(),
            default_duration: VLC_TICK_INVALID,
            enabled: true,
            default_flag: true,
            forced: false,
            es_created: false,
            extra_data: Vec::new(),
        }
    }
}

impl MkvTrack {
    /// Creates a new track descriptor with the given track ID and category.
    pub fn new(track_id: TrackId, category: EsCategory) -> Self {
        Self {
            track_id,
            track_number: track_id,
            category,
            ..Self::default()
        }
    }
}

/// Matroska chapter atom (`chapter_item_c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChapterItem {
    pub uid: u64,
    pub start_time: VlcTick,
    pub end_time: Option<VlcTick>,
    pub name: String,
    pub hidden: bool,
    pub enabled: bool,
    pub sub_chapters: Vec<ChapterItem>,
}

/// Matroska chapter edition (`chapter_edition_c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChapterEdition {
    pub uid: u64,
    pub is_default: bool,
    pub is_ordered: bool,
    pub is_hidden: bool,
    pub chapters: Vec<ChapterItem>,
}

/// Matroska chapter codec translation (`chapter_translation_c`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChapterTranslation {
    pub codec_id: u64,
    pub edition_uids: Vec<u64>,
    pub id: Vec<u8>,
}

/// Parsed Matroska attachment metadata.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MkvAttachment {
    pub uid: u64,
    pub file_name: String,
    pub mime_type: String,
    pub description: String,
    pub data_offset: u64,
    pub data_size: u64,
}

/// Parsed Matroska SeekHead entry.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SeekHeadEntry {
    pub element_id: u32,
    pub position: i64,
}

/// Known Matroska top-level element identifiers for SeekHead dispatch.
pub mod ebml_ids {
    pub const SEEK_HEAD: u32 = 0x114D_9B74;
    pub const INFO: u32 = 0x1549_A966;
    pub const CLUSTER: u32 = 0x1F43_B675;
    pub const TRACKS: u32 = 0x1654_AE6B;
    pub const CUES: u32 = 0x1C53_BB6B;
    pub const ATTACHMENTS: u32 = 0x1941_A469;
    pub const CHAPTERS: u32 = 0x1043_A770;
    pub const TAGS: u32 = 0x1254_C367;
}

/// Matroska cue point mapping a media timestamp to cluster/block offsets.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CuePoint {
    pub time: VlcTick,
    pub track_id: TrackId,
    pub cluster_position: u64,
    pub relative_position: Option<u64>,
    pub block_number: Option<u64>,
}

/// Lightweight seeker index corresponding to `SegmentSeeker`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentSeeker {
    pub seekpoints: Vec<CuePoint>,
    pub indexed_ranges: Vec<(u64, u64)>,
    pub priority_tracks: Vec<TrackId>,
}

impl SegmentSeeker {
    /// Creates an empty segment seeker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a cue point while preserving monotonic timestamp order.
    pub fn add_seekpoint(&mut self, cue: CuePoint) {
        let pos = self
            .seekpoints
            .binary_search_by_key(&cue.time, |entry| entry.time)
            .unwrap_or_else(|idx| idx);
        self.seekpoints.insert(pos, cue);
    }

    /// Finds the latest seek point at or before `target_time`.
    pub fn find_seekpoint(&self, target_time: VlcTick, track_id: Option<TrackId>) -> Option<CuePoint> {
        let mut best: Option<CuePoint> = None;
        for &point in &self.seekpoints {
            if point.time > target_time {
                break;
            }
            if let Some(tid) = track_id {
                if point.track_id != tid {
                    continue;
                }
            }
            best = Some(point);
        }
        best
    }

    /// Marks `[start, end)` byte range as scanned/indexed.
    pub fn mark_range_indexed(&mut self, start: u64, end: u64) {
        if start < end {
            self.indexed_ranges.push((start, end));
        }
    }
}

/// Result returned by [`MatroskaSegment::seek`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SeekResult {
    pub target_time: VlcTick,
    pub cluster_position: u64,
    pub accurate: bool,
}

/// Block header and payload frames for `KaxBlock`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxBlock {
    pub track_number: u64,
    pub timecode_offset: i16,
    pub invisible: bool,
    pub lacing: LacingMode,
    pub frames: Vec<Vec<u8>>,
    pub duration: Option<u64>,
}

/// SimpleBlock header and payload frames for `KaxSimpleBlock`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxSimpleBlock {
    pub track_number: u64,
    pub timecode_offset: i16,
    pub keyframe: bool,
    pub invisible: bool,
    pub discardable: bool,
    pub lacing: LacingMode,
    pub frames: Vec<Vec<u8>>,
}

/// Additional block data (`KaxBlockAdditions`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxBlockAdditions {
    pub additions: Vec<(u64, Vec<u8>)>,
}

/// Cluster entry representing either a `KaxBlock` (with optional additions) or a `KaxSimpleBlock`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClusterBlockEntry {
    Block {
        block: KaxBlock,
        additions: Option<KaxBlockAdditions>,
        duration: u64,
        file_pos: u64,
    },
    SimpleBlock {
        block: KaxSimpleBlock,
        file_pos: u64,
    },
}

/// Output of [`MatroskaSegment::block_get`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockOutput {
    pub block: Option<KaxBlock>,
    pub simple_block: Option<KaxSimpleBlock>,
    pub additions: Option<KaxBlockAdditions>,
    pub is_keyframe: bool,
    pub is_discardable: bool,
    pub block_duration: u64,
}

/// Parsed Matroska `<Cluster>` container (`KaxCluster`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxCluster {
    pub file_position: u64,
    pub timecode: u64,
    pub prev_size: Option<u64>,
    pub blocks: Vec<ClusterBlockEntry>,
    pub cursor: usize,
}

/// In-memory / abstract EBML master element used by [`MatroskaSegment::read_master`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EbmlMaster {
    pub name: String,
    pub element_id: u32,
    pub finite_size: bool,
    pub size: u64,
    pub payload: Vec<u8>,
    pub children: Vec<EbmlMaster>,
}

impl Default for EbmlMaster {
    fn default() -> Self {
        Self {
            name: String::from("EbmlMaster"),
            element_id: 0,
            finite_size: true,
            size: 0,
            payload: Vec::new(),
            children: Vec::new(),
        }
    }
}

impl EbmlMaster {
    /// Creates a new EBML master element descriptor.
    pub fn new(name: impl Into<String>, element_id: u32, size: u64, finite_size: bool) -> Self {
        Self {
            name: name.into(),
            element_id,
            finite_size,
            size,
            payload: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Reads master data from `stream` up to `size` according to `scope`.
    pub fn read(
        &mut self,
        stream: &mut dyn MatroskaStream,
        scope: ScopeMode,
    ) -> VlcResult<usize> {
        match scope {
            ScopeMode::NoData => Ok(0),
            ScopeMode::PartialData | ScopeMode::AllData => {
                if !self.finite_size {
                    let mut buf = Vec::new();
                    stream
                        .read_to_end(&mut buf)
                        .map_err(|e| VlcError::Io(e.to_string()))?;
                    let read_len = buf.len();
                    self.payload = buf;
                    Ok(read_len)
                } else {
                    let to_read = usize::try_from(self.size).map_err(|_| {
                        VlcError::InvalidArg(format!("{} size {} exceeds usize", self.name, self.size))
                    })?;
                    let mut buf = vec![0u8; to_read];
                    stream
                        .read_exact(&mut buf)
                        .map_err(|e| VlcError::Io(e.to_string()))?;
                    self.payload = buf;
                    Ok(to_read)
                }
            }
        }
    }
}

/// Abstract seekable byte stream trait mirroring `matroska_iostream_c`.
pub trait MatroskaStream: Read + Seek {}

impl<T: Read + Seek> MatroskaStream for T {}

/// Lightweight EBML traversal stack state mirroring `EbmlParser`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EbmlParser {
    pub level: usize,
    pub current_offset: u64,
    pub eof: bool,
}

impl EbmlParser {
    /// Creates a parser positioned at the segment start.
    pub fn new(start_offset: u64) -> Self {
        Self {
            level: 0,
            current_offset: start_offset,
            eof: false,
        }
    }

    /// Resets the parser level and seeks to `offset`.
    pub fn reset(&mut self, offset: u64) {
        self.level = 0;
        self.current_offset = offset;
        self.eof = false;
    }
}

/// Parsed `<Info>` metadata passed to internal segment info parsing.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KaxInfo {
    pub timescale: Option<u64>,
    pub duration_ticks: Option<f64>,
    pub title: Option<String>,
    pub muxing_app: Option<String>,
    pub writing_app: Option<String>,
    pub segment_uid: Option<Vec<u8>>,
    pub prev_uid: Option<Vec<u8>>,
    pub next_uid: Option<Vec<u8>>,
    pub families: Vec<Vec<u8>>,
}

/// Parsed `<Tracks>` container passed to internal track parsing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxTracks {
    pub entries: Vec<KaxTrackEntry>,
}

/// Single `<TrackEntry>` element.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxTrackEntry {
    pub track_number: u64,
    pub track_uid: u64,
    pub track_type: u8,
    pub codec_id: String,
    pub language: Option<String>,
    pub name: Option<String>,
    pub default_duration_ns: Option<u64>,
    pub flag_enabled: bool,
    pub flag_default: bool,
    pub flag_forced: bool,
    pub codec_private: Vec<u8>,
}

/// Parsed `<ChapterAtom>` element.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxChapterAtom {
    pub uid: u64,
    pub time_start_ns: u64,
    pub time_end_ns: Option<u64>,
    pub display_name: String,
    pub flag_hidden: bool,
    pub flag_enabled: bool,
    pub children: Vec<KaxChapterAtom>,
}

/// Parsed `<Chapters>` container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxChapters {
    pub editions: Vec<ChapterEdition>,
}

/// Parsed `<TagSimple>` element.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxTagSimple {
    pub name: String,
    pub language: String,
    pub value: String,
    pub children: Vec<KaxTagSimple>,
}

/// Parsed `<Tags>` container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxTags {
    pub tags: Vec<Tag>,
}

/// Parsed `<Cues>` container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxCues {
    pub points: Vec<CuePoint>,
}

/// Parsed `<Attachments>` container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxAttachments {
    pub attachments: Vec<MkvAttachment>,
}

/// Parsed `<SeekHead>` container.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KaxSeekHead {
    pub entries: Vec<SeekHeadEntry>,
}

/// State and operations for a single Matroska segment (`matroska_segment_c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatroskaSegment {
    /// Byte offset of the parent `KaxSegment` in the stream.
    pub segment_position: u64,
    /// Optional finite size of the segment payload.
    pub segment_size: Option<u64>,

    /// Matroska timecode scale in nanoseconds (`i_timescale`).
    pub timescale: u64,

    /// Duration of the segment in VLC ticks (`i_duration`).
    pub duration: VlcTick,
    /// Segment start timestamp (`i_mk_start_time`).
    pub mk_start_time: VlcTick,

    /// All parsed tracks (`tracks`).
    pub tracks: TracksMap,
    /// Prioritized track IDs for seeking (`priority_tracks`).
    pub priority_tracks: Vec<TrackId>,
    /// PCR offset applied during playback (`pcr_shift`).
    pub pcr_shift: VlcTick,

    /// SeekHead tracking positions (`i_seekhead_*` and `i_*_position`).
    pub seekhead_count: i32,
    pub seekhead_position: i64,
    pub cues_position: i64,
    pub tracks_position: i64,
    pub info_position: i64,
    pub chapters_position: i64,
    pub attachments_position: i64,

    /// Currently active cluster (`cluster`) and last block byte offset (`i_block_pos`).
    pub cluster: Option<KaxCluster>,
    pub block_pos: u64,

    /// Segment linking UIDs (`p_segment_uid`, `p_prev_segment_uid`, `p_next_segment_uid`).
    pub segment_uid: Option<Vec<u8>>,
    pub prev_segment_uid: Option<Vec<u8>>,
    pub next_segment_uid: Option<Vec<u8>>,

    /// Whether cues have been loaded (`b_cues`).
    pub cues_loaded: bool,

    /// Segment info strings (`psz_muxing_application`, `psz_writing_application`, `psz_title`).
    pub muxing_application: Option<String>,
    pub writing_application: Option<String>,
    pub title: Option<String>,

    /// Parsed chapter editions (`stored_editions`) and default edition index (`i_default_edition`).
    pub stored_editions: Vec<ChapterEdition>,
    pub default_edition: usize,

    /// Chapter codec translations (`translations`), segment families (`families`), and metadata (`tags`).
    pub translations: Vec<ChapterTranslation>,
    pub families: Vec<Vec<u8>>,
    pub tags: Tags,

    /// Parsed attachments stored for the segment.
    pub attachments: Vec<MkvAttachment>,

    /// EBML parser state (`ep`).
    pub ep: EbmlParser,
    /// Whether the segment has completed initial preloading (`b_preloaded`).
    pub preloaded: bool,
    /// Whether external segments may be referenced (`b_ref_external_segments`).
    pub ref_external_segments: bool,

    /// Internal segment seeker index (`_seeker`).
    seeker: SegmentSeeker,
}

impl Default for MatroskaSegment {
    fn default() -> Self {
        Self::new(0, None)
    }
}

impl MatroskaSegment {
    /// Creates a new `MatroskaSegment` for a segment element at `segment_position`.
    pub fn new(segment_position: u64, segment_size: Option<u64>) -> Self {
        Self {
            segment_position,
            segment_size,
            timescale: DEFAULT_MATROSKA_TIMESCALE,
            duration: VLC_TICK_INVALID,
            mk_start_time: VLC_TICK_0,
            tracks: TracksMap::new(),
            priority_tracks: Vec::new(),
            pcr_shift: 0,
            seekhead_count: 0,
            seekhead_position: UNSET_ELEMENT_POSITION,
            cues_position: UNSET_ELEMENT_POSITION,
            tracks_position: UNSET_ELEMENT_POSITION,
            info_position: UNSET_ELEMENT_POSITION,
            chapters_position: UNSET_ELEMENT_POSITION,
            attachments_position: UNSET_ELEMENT_POSITION,
            cluster: None,
            block_pos: 0,
            segment_uid: None,
            prev_segment_uid: None,
            next_segment_uid: None,
            cues_loaded: false,
            muxing_application: None,
            writing_application: None,
            title: None,
            stored_editions: Vec::new(),
            default_edition: 0,
            translations: Vec::new(),
            families: Vec::new(),
            tags: Vec::new(),
            attachments: Vec::new(),
            ep: EbmlParser::new(segment_position),
            preloaded: false,
            ref_external_segments: false,
            seeker: SegmentSeeker::new(),
        }
    }

    /// Preloads segment headers and validates core segment state (`Preload`).
    pub fn preload(&mut self, stream: &mut dyn MatroskaStream) -> VlcResult<bool> {
        if self.preloaded {
            return Ok(true);
        }
        stream
            .seek(SeekFrom::Start(self.segment_position))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.ep.reset(self.segment_position);
        self.compute_track_priority();
        self.preloaded = true;
        Ok(true)
    }

    /// Preloads linked family metadata from a sibling segment (`PreloadFamily`).
    pub fn preload_family(&mut self, segment: &MatroskaSegment) -> bool {
        if !self.same_family(segment) {
            return false;
        }
        for uid in &segment.families {
            if !self.families.contains(uid) {
                self.families.push(uid.clone());
            }
        }
        true
    }

    /// Indexes cluster seek points starting at `cluster_position` (`PreloadClusters`).
    pub fn preload_clusters(&mut self, cluster_position: u64) -> bool {
        if let Some(cluster) = &self.cluster {
            if cluster.file_position == cluster_position {
                let cluster_time = self.matroska_ticks_to_vlc_tick(cluster.timecode);
                for &track_id in &self.priority_tracks {
                    self.seeker.add_seekpoint(CuePoint {
                        time: cluster_time,
                        track_id,
                        cluster_position,
                        relative_position: None,
                        block_number: None,
                    });
                }
                self.seeker
                    .mark_range_indexed(cluster_position, cluster_position.saturating_add(1));
                return true;
            }
        }
        self.seeker
            .mark_range_indexed(cluster_position, cluster_position.saturating_add(1));
        true
    }

    /// Builds a `VlcMeta` snapshot from segment info and `WholeSegment` tags (`InformationCreate`).
    pub fn information_create(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if let Some(title) = &self.title {
            meta.set("title", title);
        }
        if let Some(muxer) = &self.muxing_application {
            meta.set("encoded_by", muxer);
        }
        if let Some(writer) = &self.writing_application {
            meta.set("writing_application", writer);
        }
        for tag in &self.tags {
            if tag.tag_type == TagTargetType::WholeSegment {
                for simple in &tag.simple_tags {
                    if !simple.tag_name.is_empty() && !simple.value.is_empty() {
                        meta.set(simple.tag_name.as_str(), simple.value.as_str());
                    }
                }
            }
        }
        meta
    }

    /// Seeks to `mk_date` using `mk_time_offset` and indexed cue/seek points (`Seek`).
    pub fn seek(
        &mut self,
        mk_date: VlcTick,
        mk_time_offset: VlcTick,
        accurate: bool,
    ) -> Option<SeekResult> {
        let adjusted_target = mk_date.saturating_sub(mk_time_offset).max(0);
        let preferred_track = self.priority_tracks.first().copied();
        let cue = self
            .seeker
            .find_seekpoint(adjusted_target, preferred_track)
            .or_else(|| self.seeker.find_seekpoint(adjusted_target, None))?;

        self.ep.reset(cue.cluster_position);
        self.block_pos = cue.cluster_position;

        Some(SeekResult {
            target_time: cue.time,
            cluster_position: cue.cluster_position,
            accurate,
        })
    }

    /// Reads the next block or simple block from the active cluster (`BlockGet`).
    pub fn block_get(&mut self) -> VlcResult<Option<BlockOutput>> {
        let Some(cluster) = &mut self.cluster else {
            return Ok(None);
        };
        if cluster.cursor >= cluster.blocks.len() {
            return Ok(None);
        }

        let entry = cluster.blocks[cluster.cursor].clone();
        cluster.cursor += 1;

        match entry {
            ClusterBlockEntry::Block {
                block,
                additions,
                duration,
                file_pos,
            } => {
                self.block_pos = file_pos;
                let track = self.find_track_by_block(Some(&block), None);
                let is_keyframe = track
                    .map(|t| t.category == EsCategory::Audio)
                    .unwrap_or(false);
                Ok(Some(BlockOutput {
                    block: Some(block),
                    simple_block: None,
                    additions,
                    is_keyframe,
                    is_discardable: false,
                    block_duration: duration,
                }))
            }
            ClusterBlockEntry::SimpleBlock { block, file_pos } => {
                self.block_pos = file_pos;
                let is_keyframe = block.keyframe;
                let is_discardable = block.discardable;
                Ok(Some(BlockOutput {
                    block: None,
                    simple_block: Some(block),
                    additions: None,
                    is_keyframe,
                    is_discardable,
                    block_duration: 0,
                }))
            }
        }
    }

    /// Finds the track referenced by either a `KaxBlock` or `KaxSimpleBlock` (`FindTrackByBlock`).
    pub fn find_track_by_block(
        &self,
        block: Option<&KaxBlock>,
        simple_block: Option<&KaxSimpleBlock>,
    ) -> Option<&MkvTrack> {
        let track_num = block
            .map(|b| b.track_number)
            .or_else(|| simple_block.map(|sb| sb.track_number))?;

        self.tracks
            .values()
            .find(|track| track.track_number == track_num)
    }

    /// Mutable lookup counterpart to [`Self::find_track_by_block`].
    pub fn find_track_by_block_mut(
        &mut self,
        block: Option<&KaxBlock>,
        simple_block: Option<&KaxSimpleBlock>,
    ) -> Option<&mut MkvTrack> {
        let track_num = block
            .map(|b| b.track_number)
            .or_else(|| simple_block.map(|sb| sb.track_number))?;

        self.tracks
            .values_mut()
            .find(|track| track.track_number == track_num)
    }

    /// Creates elementary stream descriptors for all tracks (`ESCreate`).
    pub fn es_create(&mut self) -> bool {
        if self.tracks.is_empty() {
            return false;
        }
        let ids: Vec<TrackId> = self.tracks.keys().copied().collect();
        let mut any_created = false;
        for id in ids {
            if let Some(mut track) = self.tracks.remove(&id) {
                let ok = self.track_init(&mut track);
                track.es_created = ok;
                if ok {
                    any_created = true;
                }
                self.tracks.insert(id, track);
            }
        }
        self.compute_track_priority();
        any_created
    }

    /// Destroys active elementary stream state for all tracks (`ESDestroy`).
    pub fn es_destroy(&mut self) {
        for track in self.tracks.values_mut() {
            track.es_created = false;
        }
    }

    /// Compares two optional segments by their `segment_uid` (`CompareSegmentUIDs`).
    pub fn compare_segment_uids(
        item_a: Option<&MatroskaSegment>,
        item_b: Option<&MatroskaSegment>,
    ) -> bool {
        let (Some(a), Some(b)) = (item_a, item_b) else {
            return false;
        };
        let (Some(uid_a), Some(uid_b)) = (&a.segment_uid, &b.segment_uid) else {
            return false;
        };
        !uid_a.is_empty() && uid_a == uid_b
    }

    /// Checks whether `self` and `of_segment` share at least one segment family UID (`SameFamily`).
    pub fn same_family(&self, of_segment: &MatroskaSegment) -> bool {
        self.families.iter().any(|fam| {
            !fam.is_empty()
                && of_segment
                    .families
                    .iter()
                    .any(|other_fam| fam == other_fam)
        })
    }

    /// Reads an entire EBML master element while guarding against oversized payloads (`ReadMaster`).
    pub fn read_master(
        &self,
        stream: &mut dyn MatroskaStream,
        master: &mut EbmlMaster,
        scope: ScopeMode,
    ) -> bool {
        if master.finite_size && master.size >= usize::MAX as u64 {
            return false;
        }
        master.read(stream, scope).is_ok()
    }

    /// Returns read-only access to the segment seeker state.
    pub fn seeker(&self) -> &SegmentSeeker {
        &self.seeker
    }

    /// Converts Matroska timecode ticks into VLC microsecond ticks using `self.timescale`.
    pub fn matroska_ticks_to_vlc_tick(&self, mk_ticks: u64) -> VlcTick {
        let scale = if self.timescale == 0 {
            DEFAULT_MATROSKA_TIMESCALE
        } else {
            self.timescale
        };
        let nanos = (mk_ticks as u128).saturating_mul(scale as u128);
        let micros = nanos / 1_000;
        let clamped = micros.min(i64::MAX as u128) as i64;
        VLC_TICK_0.saturating_add(clamped)
    }

    /// Loads cue points into the seeker index (`LoadCues`).
    pub fn load_cues(&mut self, cues: &KaxCues) {
        for &point in &cues.points {
            self.seeker.add_seekpoint(point);
        }
        if !cues.points.is_empty() {
            self.cues_loaded = true;
        }
    }

    /// Appends parsed tags to the segment tag collection (`LoadTags`).
    pub fn load_tags(&mut self, tags: &KaxTags) {
        self.tags.extend(tags.tags.iter().cloned());
    }

    /// Dispatches a SeekHead element reference to the matching segment position field (`LoadSeekHeadItem`).
    pub fn load_seek_head_item(&mut self, element_id: u32, element_position: i64) -> bool {
        if element_position < 0 {
            return false;
        }
        match element_id {
            ebml_ids::SEEK_HEAD => {
                self.seekhead_position = element_position;
                self.seekhead_count += 1;
                true
            }
            ebml_ids::CUES => {
                self.cues_position = element_position;
                true
            }
            ebml_ids::TRACKS => {
                self.tracks_position = element_position;
                true
            }
            ebml_ids::INFO => {
                self.info_position = element_position;
                true
            }
            ebml_ids::CHAPTERS => {
                self.chapters_position = element_position;
                true
            }
            ebml_ids::ATTACHMENTS => {
                self.attachments_position = element_position;
                true
            }
            _ => false,
        }
    }

    /// Applies `<Info>` metadata to this segment (`ParseInfo`).
    pub fn parse_info(&mut self, info: &KaxInfo) {
        if let Some(ts) = info.timescale {
            if ts > 0 {
                self.timescale = ts;
            }
        }
        if let Some(dur_ticks) = info.duration_ticks {
            if dur_ticks >= 0.0 {
                let nanos = dur_ticks * (self.timescale as f64);
                let micros = (nanos / 1_000.0).round();
                if micros.is_finite() && micros >= 0.0 {
                    self.duration = micros.min(i64::MAX as f64) as VlcTick;
                }
            }
        }
        if let Some(title) = &info.title {
            self.title = Some(title.clone());
        }
        if let Some(muxer) = &info.muxing_app {
            self.muxing_application = Some(muxer.clone());
        }
        if let Some(writer) = &info.writing_app {
            self.writing_application = Some(writer.clone());
        }
        if let Some(uid) = &info.segment_uid {
            self.segment_uid = Some(uid.clone());
        }
        if let Some(prev) = &info.prev_uid {
            self.prev_segment_uid = Some(prev.clone());
        }
        if let Some(next) = &info.next_uid {
            self.next_segment_uid = Some(next.clone());
        }
        self.families.extend(info.families.iter().cloned());
    }

    /// Stores parsed attachments (`ParseAttachments`).
    pub fn parse_attachments(&mut self, attachments: &KaxAttachments) {
        self.attachments
            .extend(attachments.attachments.iter().cloned());
    }

    /// Stores parsed chapter editions and updates the default edition index (`ParseChapters`).
    pub fn parse_chapters(&mut self, chapters: &KaxChapters) {
        for edition in &chapters.editions {
            let idx = self.stored_editions.len();
            if edition.is_default {
                self.default_edition = idx;
            }
            self.stored_editions.push(edition.clone());
        }
    }

    /// Processes all entries from a SeekHead table (`ParseSeekHead`).
    pub fn parse_seek_head(&mut self, seekhead: &KaxSeekHead) {
        for entry in &seekhead.entries {
            let _ = self.load_seek_head_item(entry.element_id, entry.position);
        }
    }

    /// Parses all track entries in a `<Tracks>` element (`ParseTracks`).
    pub fn parse_tracks(&mut self, tracks: &KaxTracks) {
        for entry in &tracks.entries {
            self.parse_track_entry(entry);
        }
        self.compute_track_priority();
    }

    /// Recursively parses a `<ChapterAtom>` into a `ChapterItem` (`ParseChapterAtom`).
    pub fn parse_chapter_atom(
        &self,
        level: i32,
        ca: &KaxChapterAtom,
        chapter: &mut ChapterItem,
    ) {
        if level <= 0 {
            return;
        }
        chapter.uid = ca.uid;
        chapter.start_time =
            VLC_TICK_0.saturating_add((ca.time_start_ns / 1_000).min(i64::MAX as u64) as VlcTick);
        chapter.end_time = ca
            .time_end_ns
            .map(|ns| VLC_TICK_0.saturating_add((ns / 1_000).min(i64::MAX as u64) as VlcTick));
        chapter.name = ca.display_name.clone();
        chapter.hidden = ca.flag_hidden;
        chapter.enabled = ca.flag_enabled;
        chapter.sub_chapters.clear();
        for child_atom in &ca.children {
            let mut child = ChapterItem::default();
            self.parse_chapter_atom(level - 1, child_atom, &mut child);
            chapter.sub_chapters.push(child);
        }
    }

    /// Converts a single `<TrackEntry>` into an `MkvTrack` and inserts it (`ParseTrackEntry`).
    pub fn parse_track_entry(&mut self, entry: &KaxTrackEntry) {
        let category = match entry.track_type {
            0x01 => EsCategory::Video,
            0x02 => EsCategory::Audio,
            0x11 => EsCategory::Spu,
            0x03 | 0x10 | 0x12 | 0x20 => EsCategory::Data,
            _ => EsCategory::Unknown,
        };
        let default_duration = entry
            .default_duration_ns
            .map(|ns| (ns / 1_000).min(i64::MAX as u64) as VlcTick)
            .unwrap_or(VLC_TICK_INVALID);

        let track = MkvTrack {
            track_id: entry.track_number,
            track_number: entry.track_number,
            uid: entry.track_uid,
            category,
            codec_id: entry.codec_id.clone(),
            language: entry
                .language
                .clone()
                .unwrap_or_else(|| String::from("eng")),
            name: entry.name.clone().unwrap_or_default(),
            default_duration,
            enabled: entry.flag_enabled,
            default_flag: entry.flag_default,
            forced: entry.flag_forced,
            es_created: false,
            extra_data: entry.codec_private.clone(),
        };
        self.tracks.insert(track.track_id, track);
    }

    /// Loads and optionally updates segment start time / duration from a cluster (`ParseCluster`).
    pub fn parse_cluster(
        &mut self,
        mut cluster: KaxCluster,
        update_start_time: bool,
        _read_fully: ScopeMode,
    ) -> bool {
        if update_start_time {
            let cluster_start = self.matroska_ticks_to_vlc_tick(cluster.timecode);
            if self.mk_start_time == VLC_TICK_INVALID || cluster_start < self.mk_start_time {
                self.mk_start_time = cluster_start;
            }
        }
        cluster.cursor = 0;
        let _ = self.ensure_duration(&cluster);
        self.cluster = Some(cluster);
        true
    }

    /// Recursively extracts `<SimpleTag>` trees bounded by `level` (`ParseSimpleTags`).
    pub fn parse_simple_tags(
        &self,
        out: &mut SimpleTag,
        tag: &KaxTagSimple,
        level: i32,
    ) -> bool {
        if level <= 0 {
            return false;
        }
        out.tag_name = tag.name.clone();
        out.lang = tag.language.clone();
        out.value = tag.value.clone();
        out.sub_tags.clear();
        for child in &tag.children {
            let mut sub = SimpleTag::new();
            if !self.parse_simple_tags(&mut sub, child, level - 1) {
                return false;
            }
            out.sub_tags.push(sub);
        }
        true
    }

    /// Validates and initializes a track for ES output (`TrackInit`).
    pub fn track_init(&self, track: &mut MkvTrack) -> bool {
        if !track.enabled || track.codec_id.is_empty() {
            return false;
        }
        track.es_created = true;
        true
    }

    /// Computes seek priority track ordering (`ComputeTrackPriority`).
    pub fn compute_track_priority(&mut self) {
        let mut prioritized: Vec<(u8, TrackId)> = self
            .tracks
            .values()
            .filter(|t| t.enabled)
            .map(|t| {
                let rank = match t.category {
                    EsCategory::Video => 0,
                    EsCategory::Audio => 1,
                    EsCategory::Spu => 2,
                    EsCategory::Data => 3,
                    EsCategory::Unknown => 4,
                };
                (rank, t.track_id)
            })
            .collect();
        prioritized.sort();

        let mut seen = HashSet::new();
        self.priority_tracks.clear();
        for (_, tid) in prioritized {
            if seen.insert(tid) {
                self.priority_tracks.push(tid);
            }
        }
        self.seeker.priority_tracks = self.priority_tracks.clone();
    }

    /// Extends segment duration if the cluster ends beyond the current duration (`EnsureDuration`).
    pub fn ensure_duration(&mut self, cluster: &KaxCluster) -> bool {
        let mut max_offset: i64 = 0;
        for entry in &cluster.blocks {
            let offset = match entry {
                ClusterBlockEntry::Block { block, .. } => block.timecode_offset as i64,
                ClusterBlockEntry::SimpleBlock { block, .. } => block.timecode_offset as i64,
            };
            if offset > max_offset {
                max_offset = offset;
            }
        }
        let end_mk_ticks = cluster.timecode.saturating_add(max_offset.max(0) as u64);
        let end_tick = self.matroska_ticks_to_vlc_tick(end_mk_ticks);
        let rel_duration = end_tick.saturating_sub(VLC_TICK_0);
        if rel_duration > self.duration {
            self.duration = rel_duration;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn tag_defaults_and_simple_tag_recursion() {
        let tag = Tag::new();
        assert_eq!(tag.tag_type, TagTargetType::WholeSegment);
        assert_eq!(tag.target_type, 50);
        assert_eq!(tag.uid, 0);
        assert!(tag.simple_tags.is_empty());

        let seg = MatroskaSegment::default();
        let src = KaxTagSimple {
            name: "ARTIST".into(),
            language: "eng".into(),
            value: "VideoLAN".into(),
            children: vec![KaxTagSimple {
                name: "ROLE".into(),
                language: "eng".into(),
                value: "Composer".into(),
                children: Vec::new(),
            }],
        };
        let mut out = SimpleTag::new();
        assert!(seg.parse_simple_tags(&mut out, &src, DEFAULT_SIMPLE_TAG_LEVEL));
        assert_eq!(out.tag_name, "ARTIST");
        assert_eq!(out.sub_tags.len(), 1);
        assert_eq!(out.sub_tags[0].value, "Composer");
        assert!(!seg.parse_simple_tags(&mut out, &src, 0));
    }

    #[test]
    fn segment_uid_comparison_and_family_matching() {
        let mut seg_a = MatroskaSegment::new(0, Some(4096));
        let mut seg_b = MatroskaSegment::new(4096, Some(4096));
        assert!(!MatroskaSegment::compare_segment_uids(
            Some(&seg_a),
            Some(&seg_b)
        ));

        seg_a.segment_uid = Some(vec![1, 2, 3, 4]);
        seg_b.segment_uid = Some(vec![1, 2, 3, 4]);
        assert!(MatroskaSegment::compare_segment_uids(
            Some(&seg_a),
            Some(&seg_b)
        ));

        seg_a.families.push(vec![0xAA, 0xBB]);
        assert!(!seg_a.same_family(&seg_b));
        seg_b.families.push(vec![0xAA, 0xBB]);
        assert!(seg_a.same_family(&seg_b));
        assert!(seg_a.preload_family(&seg_b));
    }

    #[test]
    fn read_master_guards_oversized_and_reads_exact_payload() {
        let seg = MatroskaSegment::default();
        let mut stream = Cursor::new(vec![0x10_u8, 0x20, 0x30, 0x40]);

        let mut oversized = EbmlMaster::new("TooBig", ebml_ids::CLUSTER, usize::MAX as u64, true);
        assert!(!seg.read_master(&mut stream, &mut oversized, ScopeMode::AllData));

        let mut valid = EbmlMaster::new("Info", ebml_ids::INFO, 4, true);
        assert!(seg.read_master(&mut stream, &mut valid, ScopeMode::AllData));
        assert_eq!(valid.payload, vec![0x10, 0x20, 0x30, 0x40]);
    }

    #[test]
    fn tracks_seek_and_block_get_lifecycle() {
        let mut seg = MatroskaSegment::new(0, None);
        seg.parse_tracks(&KaxTracks {
            entries: vec![
                KaxTrackEntry {
                    track_number: 2,
                    track_uid: 200,
                    track_type: 0x02,
                    codec_id: "A_OPUS".into(),
                    flag_enabled: true,
                    flag_default: true,
                    ..Default::default()
                },
                KaxTrackEntry {
                    track_number: 1,
                    track_uid: 100,
                    track_type: 0x01,
                    codec_id: "V_VP9".into(),
                    flag_enabled: true,
                    flag_default: true,
                    ..Default::default()
                },
            ],
        });
        assert!(seg.es_create());
        assert_eq!(seg.priority_tracks, vec![1, 2]);

        seg.load_cues(&KaxCues {
            points: vec![
                CuePoint {
                    time: VLC_TICK_0 + vlc_tick_from_sec(0),
                    track_id: 1,
                    cluster_position: 1024,
                    relative_position: None,
                    block_number: None,
                },
                CuePoint {
                    time: VLC_TICK_0 + vlc_tick_from_sec(5),
                    track_id: 1,
                    cluster_position: 8192,
                    relative_position: None,
                    block_number: None,
                },
            ],
        });
        let seek_res = seg
            .seek(VLC_TICK_0 + vlc_tick_from_sec(6), 0, true)
            .expect("seekpoint should resolve");
        assert_eq!(seek_res.cluster_position, 8192);

        let cluster = KaxCluster {
            file_position: 8192,
            timecode: 5_000,
            prev_size: None,
            blocks: vec![ClusterBlockEntry::SimpleBlock {
                block: KaxSimpleBlock {
                    track_number: 1,
                    timecode_offset: 33,
                    keyframe: true,
                    invisible: false,
                    discardable: false,
                    lacing: LacingMode::None,
                    frames: vec![vec![0xDE, 0xAD, 0xBE, 0xEF]],
                },
                file_pos: 8220,
            }],
            cursor: 0,
        };
        assert!(seg.parse_cluster(cluster, true, ScopeMode::AllData));
        assert!(seg.duration >= vlc_tick_from_ms(5_033));

        let out = seg.block_get().expect("block_get ok").expect("one block");
        assert!(out.is_keyframe);
        let matched = seg
            .find_track_by_block(out.block.as_ref(), out.simple_block.as_ref())
            .expect("track found");
        assert_eq!(matched.codec_id, "V_VP9");
        assert!(seg.block_get().expect("eof ok").is_none());

        seg.es_destroy();
        assert!(!seg.tracks[&1].es_created);
    }
}
