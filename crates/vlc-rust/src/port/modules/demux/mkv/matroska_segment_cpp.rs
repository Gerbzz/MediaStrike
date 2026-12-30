//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/matroska_segment.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/mkv/matroska_segment.cpp` (paired with `matroska_segment.hpp`)
//! - Copyright (C) 2003-2010 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module implements the Matroska segment demuxer core in 100% safe,
//! self-contained pure Rust: cues loading, tag/metadata mapping, segment
//! preloading, seekhead item loading, track priority computation, duration
//! probing, ES creation/teardown, seeking, and cluster/block iteration.

use std::collections::{BTreeMap, HashSet};

use crate::prelude::*;

/// Default Matroska TimecodeScale in nanoseconds (1,000,000 ns = 1 ms).
pub const MKVD_TIMECODESCALE: u64 = 1_000_000;

/// Maximum SeekHead recursion/count limit enforced during segment preload.
pub const MAX_SEEKHEAD_COUNT: usize = 10;

/// VLC ES priority constants mirroring `include/vlc_es.h`.
pub const ES_PRIORITY_NOT_SELECTABLE: i32 = -2;
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

/// FourCC for Theora video (`VLC_CODEC_THEORA`).
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");

/// Convert nanoseconds to `VlcTick` (microseconds), mirroring `VLC_TICK_FROM_NS`.
#[inline]
pub const fn vlc_tick_from_ns(ns: u64) -> VlcTick {
    let us = ns / 1_000;
    if us > i64::MAX as u64 {
        i64::MAX
    } else {
        us as i64
    }
}

/// Convert `VlcTick` (microseconds) to nanoseconds.
#[inline]
pub const fn ns_from_vlc_tick(tick: VlcTick) -> u64 {
    if tick <= 0 {
        0
    } else {
        (tick as u64).saturating_mul(1_000)
    }
}

/// Matroska track identifier (`mkv_track_t::track_id_t`).
pub type TrackId = u32;

/// Scope mode used when reading EBML master elements.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ScopeMode {
    AllData,
    PartialData,
}

/// Metadata tag target scope (`tag_target_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TagTargetType {
    #[default]
    WholeSegment,
    TrackUid,
    EditionUid,
    ChapterUid,
    AttachmentUid,
}

/// VLC metadata field kind mapped from Matroska SimpleTag keys.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcMetaType {
    ShowName,
    Album,
    Title,
    DiscNumber,
    Season,
    Episode,
    TrackNumber,
    DiscTotal,
    TrackTotal,
    Setting,
    AlbumArtist,
    Artist,
    Director,
    Actors,
    Genre,
    Copyright,
    Description,
    Rating,
    Date,
    Url,
    Publisher,
    EncodedBy,
}

impl VlcMetaType {
    /// Canonical key string stored in `VlcMeta`.
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::ShowName => "show_name",
            Self::Album => "album",
            Self::Title => "title",
            Self::DiscNumber => "disc_number",
            Self::Season => "season",
            Self::Episode => "episode",
            Self::TrackNumber => "track_number",
            Self::DiscTotal => "disc_total",
            Self::TrackTotal => "track_total",
            Self::Setting => "setting",
            Self::AlbumArtist => "album_artist",
            Self::Artist => "artist",
            Self::Director => "director",
            Self::Actors => "actors",
            Self::Genre => "genre",
            Self::Copyright => "copyright",
            Self::Description => "description",
            Self::Rating => "rating",
            Self::Date => "date",
            Self::Url => "url",
            Self::Publisher => "publisher",
            Self::EncodedBy => "encoded_by",
        }
    }
}

/// Entry in upstream `metadata_map[]`.
#[derive(Debug, Copy, Clone)]
pub struct MetadataMapEntry {
    pub meta_type: VlcMetaType,
    pub key: &'static str,
    /// `0` is valid for all target types.
    pub target_type: i32,
}

/// Upstream `metadata_map[]` mapping Matroska tag names + target types to VLC meta types.
pub const METADATA_MAP: &[MetadataMapEntry] = &[
    MetadataMapEntry { meta_type: VlcMetaType::ShowName, key: "TITLE", target_type: 70 },
    MetadataMapEntry { meta_type: VlcMetaType::Album, key: "TITLE", target_type: 50 },
    MetadataMapEntry { meta_type: VlcMetaType::Title, key: "TITLE", target_type: 30 },
    MetadataMapEntry { meta_type: VlcMetaType::DiscNumber, key: "PART_NUMBER", target_type: 60 },
    MetadataMapEntry { meta_type: VlcMetaType::Season, key: "PART_NUMBER", target_type: 60 },
    MetadataMapEntry { meta_type: VlcMetaType::Episode, key: "PART_NUMBER", target_type: 50 },
    MetadataMapEntry { meta_type: VlcMetaType::TrackNumber, key: "PART_NUMBER", target_type: 30 },
    MetadataMapEntry { meta_type: VlcMetaType::DiscTotal, key: "TOTAL_PARTS", target_type: 70 },
    MetadataMapEntry { meta_type: VlcMetaType::TrackTotal, key: "TOTAL_PARTS", target_type: 30 },
    MetadataMapEntry { meta_type: VlcMetaType::Setting, key: "ENCODER_SETTINGS", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::AlbumArtist, key: "ARTIST", target_type: 50 },
    MetadataMapEntry { meta_type: VlcMetaType::Artist, key: "ARTIST", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Director, key: "DIRECTOR", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Actors, key: "ACTOR", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Genre, key: "GENRE", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Copyright, key: "COPYRIGHT", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Description, key: "DESCRIPTION", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Description, key: "COMMENT", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Rating, key: "RATING", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Date, key: "DATE_RELEASED", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Date, key: "DATE_RELEASE", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Date, key: "DATE_RECORDED", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Url, key: "URL", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Publisher, key: "PUBLISHER", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::EncodedBy, key: "ENCODED_BY", target_type: 0 },
    MetadataMapEntry { meta_type: VlcMetaType::Album, key: "ALBUM", target_type: 0 },
];

/// Matroska `SimpleTag` representation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SimpleTag {
    pub tag_name: String,
    pub lang: String,
    pub value: String,
    pub sub_tags: Vec<SimpleTag>,
}

/// Matroska `Tag` representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub i_tag_type: TagTargetType,
    pub i_target_type: u64,
    pub i_uid: u64,
    pub simple_tags: Vec<SimpleTag>,
}

impl Default for Tag {
    fn default() -> Self {
        Self {
            i_tag_type: TagTargetType::WholeSegment,
            i_target_type: 50,
            i_uid: 0,
            simple_tags: Vec::new(),
        }
    }
}

/// Seekpoint trust level (`SegmentSeeker::Seekpoint::TrustLevel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
pub enum TrustLevel {
    Disabled = -1,
    Questionable = 2,
    Trusted = 3,
}

/// A seekpoint indexed for a Matroska track (`SegmentSeeker::Seekpoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Seekpoint {
    pub fpos: u64,
    pub pts: VlcTick,
    pub trust_level: TrustLevel,
}

impl Seekpoint {
    pub const fn new(fpos: u64, pts: VlcTick, trust_level: TrustLevel) -> Self {
        Self {
            fpos,
            pts,
            trust_level,
        }
    }
}

impl Default for Seekpoint {
    fn default() -> Self {
        Self {
            fpos: u64::MAX,
            pts: -1,
            trust_level: TrustLevel::Disabled,
        }
    }
}

/// Recorded cluster descriptor (`SegmentSeeker::Cluster`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClusterIndexEntry {
    pub fpos: u64,
    pub pts: VlcTick,
    pub duration: VlcTick,
    pub size: u64,
}

/// Seeker state tracking clusters, cluster positions, and per-track seekpoints.
#[derive(Debug, Clone, Default)]
pub struct SegmentSeeker {
    pub tracks_seekpoints: BTreeMap<TrackId, Vec<Seekpoint>>,
    pub cluster_positions: Vec<u64>,
    pub clusters: BTreeMap<VlcTick, ClusterIndexEntry>,
}

impl SegmentSeeker {
    pub fn add_cluster_position(&mut self, pos: u64) {
        if let Err(idx) = self.cluster_positions.binary_search(&pos) {
            self.cluster_positions.insert(idx, pos);
        }
    }

    pub fn add_cluster(&mut self, cluster: ClusterIndexEntry) {
        self.add_cluster_position(cluster.fpos);
        self.clusters.insert(cluster.pts, cluster);
    }

    pub fn add_seekpoint(&mut self, track_id: TrackId, seekpoint: Seekpoint) {
        let list = self.tracks_seekpoints.entry(track_id).or_default();
        if let Some(existing) = list.iter_mut().find(|sp| sp.fpos == seekpoint.fpos) {
            if seekpoint.trust_level > existing.trust_level {
                *existing = seekpoint;
            }
            return;
        }
        let idx = list.partition_point(|sp| sp.pts <= seekpoint.pts);
        list.insert(idx, seekpoint);
    }

    /// Find the closest seekpoint at or before `target_pts` for each selected track,
    /// mirroring `SegmentSeeker::get_seekpoints` used by `matroska_segment_c::Seek`.
    pub fn get_seekpoints(
        &self,
        target_pts: VlcTick,
        priority_tracks: &[TrackId],
        selected_tracks: &[TrackId],
    ) -> VlcResult<BTreeMap<TrackId, Seekpoint>> {
        let mut result = BTreeMap::new();
        let mut anchor_pts = target_pts;

        for &tid in priority_tracks {
            if let Some(sp) = self.find_seekpoint_before(tid, target_pts) {
                if sp.pts >= 0 && sp.pts < anchor_pts {
                    anchor_pts = sp.pts;
                }
                result.insert(tid, sp);
            }
        }

        for &tid in selected_tracks {
            if result.contains_key(&tid) {
                continue;
            }
            if let Some(sp) = self.find_seekpoint_before(tid, anchor_pts) {
                result.insert(tid, sp);
            }
        }

        if result.is_empty() && !self.cluster_positions.is_empty() {
            for &tid in selected_tracks {
                result.insert(
                    tid,
                    Seekpoint::new(self.cluster_positions[0], 0, TrustLevel::Questionable),
                );
            }
        }

        Ok(result)
    }

    fn find_seekpoint_before(&self, track_id: TrackId, target_pts: VlcTick) -> Option<Seekpoint> {
        let list = self.tracks_seekpoints.get(&track_id)?;
        let mut best: Option<Seekpoint> = None;
        for &sp in list {
            if sp.trust_level == TrustLevel::Disabled {
                continue;
            }
            if sp.pts <= target_pts {
                best = Some(sp);
            } else if best.is_none() {
                best = Some(sp);
            }
        }
        best
    }
}

/// Elementary stream output handle ID.
pub type EsOutId = usize;

/// Track descriptor (`mkv_track_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MkvTrack {
    pub b_default: bool,
    pub b_enabled: bool,
    pub b_forced: bool,
    pub i_number: TrackId,
    pub codec: String,
    pub cat: EsCategory,
    pub codec_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_priority: i32,
    pub i_last_dts: VlcTick,
    pub i_skip_until_fpos: u64,
    pub b_discontinuity: bool,
    pub p_es: Option<EsOutId>,
}

impl MkvTrack {
    pub fn new(i_number: TrackId, cat: EsCategory, codec: impl Into<String>) -> Self {
        Self {
            b_default: false,
            b_enabled: true,
            b_forced: false,
            i_number,
            codec: codec.into(),
            cat,
            codec_fourcc: VlcFourcc::default(),
            i_id: 0,
            i_priority: ES_PRIORITY_SELECTABLE_MIN,
            i_last_dts: VLC_TICK_INVALID,
            i_skip_until_fpos: u64::MAX,
            b_discontinuity: false,
            p_es: None,
        }
    }
}

/// Mockable ES output state mirroring `es_out_Add`, `es_out_Del`, `es_out_Control`.
#[derive(Debug, Clone, Default)]
pub struct EsOutState {
    next_id: usize,
    pub active_es: BTreeMap<EsOutId, bool>,
    pub default_es: Vec<EsOutId>,
    pub next_display_time: VlcTick,
    pub registered_event_tracks: HashSet<TrackId>,
    pub events_aborted: bool,
}

impl EsOutState {
    pub fn add(&mut self, track: &MkvTrack) -> EsOutId {
        self.next_id += 1;
        let id = self.next_id;
        let selected = track.b_enabled && (track.b_default || track.b_forced);
        self.active_es.insert(id, selected);
        id
    }

    pub fn del(&mut self, es_id: EsOutId) {
        self.active_es.remove(&es_id);
    }

    pub fn get_es_state(&self, es_id: EsOutId) -> bool {
        self.active_es.get(&es_id).copied().unwrap_or(false)
    }

    pub fn set_es_state(&mut self, es_id: EsOutId, selected: bool) {
        if let Some(entry) = self.active_es.get_mut(&es_id) {
            *entry = selected;
        }
    }

    pub fn set_es_default(&mut self, es_id: EsOutId) {
        if !self.default_es.contains(&es_id) {
            self.default_es.push(es_id);
        }
    }

    pub fn set_next_display_time(&mut self, pts: VlcTick) {
        self.next_display_time = pts;
    }
}

/// Demuxer-wide runtime state (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct DemuxSys {
    pub b_seekable: bool,
    pub b_fastseekable: bool,
    pub trust_cues: bool,
    pub preload_clusters: bool,
    pub i_pcr: VlcTick,
    pub i_pts: VlcTick,
    pub i_start_pts: VlcTick,
    pub meta: Option<VlcMeta>,
    pub es_out: EsOutState,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            b_seekable: true,
            b_fastseekable: true,
            trust_cues: true,
            preload_clusters: false,
            i_pcr: VLC_TICK_INVALID,
            i_pts: VLC_TICK_INVALID,
            i_start_pts: VLC_TICK_INVALID,
            meta: None,
            es_out: EsOutState::default(),
            warnings: Vec::new(),
            errors: Vec::new(),
        }
    }
}

/// Parsed Matroska `Block` or `SimpleBlock` payload (`KaxBlock` / `KaxSimpleBlock`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MkvBlock {
    pub fpos: u64,
    pub size: u64,
    pub track_num: TrackId,
    /// Relative timecode within cluster (ticks in `i_timescale` units).
    pub relative_timecode: i64,
    /// Computed global timestamp in nanoseconds (`GlobalTimestamp()`).
    pub global_timestamp_ns: u64,
    pub frames: Vec<Vec<u8>>,
    pub keyframe: bool,
    pub discardable: bool,
    pub is_simple_block: bool,
    pub read_error: bool,
}

impl MkvBlock {
    pub fn simple(track_num: TrackId, fpos: u64, global_timestamp_ns: u64, frames: Vec<Vec<u8>>) -> Self {
        Self {
            fpos,
            size: frames.iter().map(|f| f.len() as u64).sum(),
            track_num,
            relative_timecode: 0,
            global_timestamp_ns,
            frames,
            keyframe: true,
            discardable: false,
            is_simple_block: true,
            read_error: false,
        }
    }

    pub fn block(track_num: TrackId, fpos: u64, global_timestamp_ns: u64, frames: Vec<Vec<u8>>) -> Self {
        Self {
            fpos,
            size: frames.iter().map(|f| f.len() as u64).sum(),
            track_num,
            relative_timecode: 0,
            global_timestamp_ns,
            frames,
            keyframe: true,
            discardable: false,
            is_simple_block: false,
            read_error: false,
        }
    }

    pub fn number_frames(&self) -> usize {
        self.frames.len()
    }

    pub fn first_buffer(&self) -> Option<&[u8]> {
        self.frames.first().map(|v| v.as_slice())
    }
}

/// Optional `KaxBlockAdditions` container.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MkvBlockAdditions {
    pub items: Vec<(u64, Vec<u8>)>,
}

/// Matroska cluster state (`KaxCluster`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MkvCluster {
    pub fpos: u64,
    pub size: u64,
    pub finite_size: bool,
    pub timestamp_ns: u64,
    pub has_timestamp: bool,
    pub children: Vec<EbmlElement>,
}

impl Default for MkvCluster {
    fn default() -> Self {
        Self {
            fpos: 0,
            size: 0,
            finite_size: true,
            timestamp_ns: 0,
            has_timestamp: false,
            children: Vec::new(),
        }
    }
}

/// EBML element ID class used for `LoadSeekHeadItem` lookups.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EbmlClassId {
    SeekHead,
    Info,
    Tracks,
    Cues,
    Attachments,
    Chapters,
    Tags,
    Cluster,
}

/// Cue point entry (`KaxCuePoint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuePointData {
    pub fpos: u64,
    pub cue_time: Option<u64>,
    pub track_positions: Vec<CueTrackPositionData>,
    pub invalid: bool,
}

/// Cue track position entry (`KaxCueTrackPositions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrackPositionData {
    pub track_id: Option<TrackId>,
    pub cluster_rel_pos: Option<u64>,
    pub block_number: Option<u64>,
    pub relative_position: Option<u64>,
    pub duration: Option<u64>,
    pub invalid: bool,
}

/// `KaxTagTargets` parsed fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagTargetsData {
    pub target_type_value: Option<u32>,
    pub target_type_name: Option<String>,
    pub track_uid: Option<u64>,
    pub edition_uid: Option<u64>,
    pub chapter_uid: Option<u64>,
    pub attachment_uid: Option<u64>,
}

/// `KaxTag` parsed fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RawTagData {
    pub targets: Option<TagTargetsData>,
    pub simple_tags: Vec<SimpleTag>,
}

/// Track entry metadata used when parsing `KaxTracks`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTrackEntry {
    pub track: MkvTrack,
}

/// EBML element variants representing the Matroska segment tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EbmlElement {
    SeekHead {
        fpos: u64,
        entries: Vec<(EbmlClassId, u64)>,
    },
    Info {
        fpos: u64,
        timescale: u64,
        duration_ticks: Option<u64>,
        title: Option<String>,
        muxing_app: Option<String>,
        writing_app: Option<String>,
        segment_uid: Option<Vec<u8>>,
        prev_uid: Option<Vec<u8>>,
        next_uid: Option<Vec<u8>>,
        families: Vec<Vec<u8>>,
    },
    Tracks {
        fpos: u64,
        entries: Vec<RawTrackEntry>,
    },
    Cues {
        fpos: u64,
        points: Vec<CuePointData>,
    },
    Cluster(MkvCluster),
    ClusterTimestamp {
        fpos: u64,
        value: u64,
    },
    ClusterSilentTracks {
        fpos: u64,
        track_numbers: Vec<TrackId>,
    },
    ClusterSilentTrackNumber {
        fpos: u64,
        value: TrackId,
    },
    BlockGroup {
        fpos: u64,
        children: Vec<EbmlElement>,
    },
    Block(MkvBlock),
    SimpleBlock(MkvBlock),
    BlockAdditions {
        fpos: u64,
        size: u64,
        finite_size: bool,
        read_ok: bool,
        additions: MkvBlockAdditions,
    },
    BlockDuration {
        fpos: u64,
        value: u64,
    },
    ReferenceBlock {
        fpos: u64,
        value: i64,
    },
    DiscardPadding {
        fpos: u64,
        value: i64,
    },
    Attachments {
        fpos: u64,
        count: usize,
    },
    Chapters {
        fpos: u64,
        edition_count: usize,
    },
    Tags {
        fpos: u64,
        size: u64,
        finite_size: bool,
        read_ok: bool,
        entries: Vec<RawTagData>,
    },
    Void {
        fpos: u64,
    },
    Unknown {
        fpos: u64,
        name: String,
        finite_size: bool,
        valid_size: bool,
        size: u64,
    },
}

impl EbmlElement {
    pub fn position(&self) -> u64 {
        match self {
            Self::SeekHead { fpos, .. }
            | Self::Info { fpos, .. }
            | Self::Tracks { fpos, .. }
            | Self::Cues { fpos, .. }
            | Self::ClusterTimestamp { fpos, .. }
            | Self::ClusterSilentTracks { fpos, .. }
            | Self::ClusterSilentTrackNumber { fpos, .. }
            | Self::BlockGroup { fpos, .. }
            | Self::BlockAdditions { fpos, .. }
            | Self::BlockDuration { fpos, .. }
            | Self::ReferenceBlock { fpos, .. }
            | Self::DiscardPadding { fpos, .. }
            | Self::Attachments { fpos, .. }
            | Self::Chapters { fpos, .. }
            | Self::Tags { fpos, .. }
            | Self::Void { fpos }
            | Self::Unknown { fpos, .. } => *fpos,
            Self::Cluster(c) => c.fpos,
            Self::Block(b) | Self::SimpleBlock(b) => b.fpos,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::SeekHead { .. } => "SeekHead",
            Self::Info { .. } => "Info",
            Self::Tracks { .. } => "Tracks",
            Self::Cues { .. } => "Cues",
            Self::Cluster(_) => "Cluster",
            Self::ClusterTimestamp { .. } => "ClusterTimestamp",
            Self::ClusterSilentTracks { .. } => "ClusterSilentTracks",
            Self::ClusterSilentTrackNumber { .. } => "ClusterSilentTrackNumber",
            Self::BlockGroup { .. } => "BlockGroup",
            Self::Block(_) => "Block",
            Self::SimpleBlock(_) => "SimpleBlock",
            Self::BlockAdditions { .. } => "BlockAdditions",
            Self::BlockDuration { .. } => "BlockDuration",
            Self::ReferenceBlock { .. } => "ReferenceBlock",
            Self::DiscardPadding { .. } => "DiscardPadding",
            Self::Attachments { .. } => "Attachments",
            Self::Chapters { .. } => "Chapters",
            Self::Tags { .. } => "Tags",
            Self::Void { .. } => "EbmlVoid",
            Self::Unknown { name, .. } => name.as_str(),
        }
    }

    pub fn is_finite_size(&self) -> bool {
        match self {
            Self::Cluster(c) => c.finite_size,
            Self::BlockAdditions { finite_size, .. } | Self::Tags { finite_size, .. } => *finite_size,
            Self::Unknown { finite_size, .. } => *finite_size,
            _ => true,
        }
    }

    pub fn validate_size(&self) -> bool {
        match self {
            Self::Unknown { valid_size, .. } => *valid_size,
            _ => true,
        }
    }

    pub fn size(&self) -> u64 {
        match self {
            Self::Cluster(c) => c.size,
            Self::Block(b) | Self::SimpleBlock(b) => b.size,
            Self::BlockAdditions { size, .. } | Self::Tags { size, .. } | Self::Unknown { size, .. } => *size,
            _ => 0,
        }
    }

    pub fn class_id(&self) -> Option<EbmlClassId> {
        match self {
            Self::SeekHead { .. } => Some(EbmlClassId::SeekHead),
            Self::Info { .. } => Some(EbmlClassId::Info),
            Self::Tracks { .. } => Some(EbmlClassId::Tracks),
            Self::Cues { .. } => Some(EbmlClassId::Cues),
            Self::Attachments { .. } => Some(EbmlClassId::Attachments),
            Self::Chapters { .. } => Some(EbmlClassId::Chapters),
            Self::Tags { .. } => Some(EbmlClassId::Tags),
            Self::Cluster(_) => Some(EbmlClassId::Cluster),
            _ => None,
        }
    }
}

/// In-memory Matroska segment stream (`matroska_iostream_c` + `KaxSegment` backing).
#[derive(Debug, Clone, Default)]
pub struct MatroskaIoStream {
    pub segment_data_offset: u64,
    pub file_pointer: u64,
    pub top_elements: Vec<EbmlElement>,
}

impl MatroskaIoStream {
    pub fn new(segment_data_offset: u64, top_elements: Vec<EbmlElement>) -> Self {
        Self {
            segment_data_offset,
            file_pointer: 0,
            top_elements,
        }
    }

    pub fn get_file_pointer(&self) -> u64 {
        self.file_pointer
    }

    pub fn set_file_pointer(&mut self, pos: u64) {
        self.file_pointer = pos;
    }

    /// Mirrors `KaxSegment::GetGlobalPosition(rel_pos)`.
    pub fn get_global_position(&self, rel_pos: u64) -> u64 {
        self.segment_data_offset.saturating_add(rel_pos)
    }

    /// Mirrors `es.FindNextID(ClassInfos, ...)`.
    pub fn find_at(&self, class_id: EbmlClassId, pos: u64) -> Option<EbmlElement> {
        self.top_elements
            .iter()
            .find(|el| el.position() == pos && el.class_id() == Some(class_id))
            .cloned()
    }
}

#[derive(Debug, Clone)]
struct ParserFrame {
    elements: Vec<EbmlElement>,
    cursor: usize,
    active_fpos: Option<u64>,
}

/// Hierarchical EBML parser mirroring `EbmlParser` (`Get`, `Down`, `Up`, `Keep`, `Unkeep`, `GetLevel`, `IsTopPresent`, `Reset`).
#[derive(Debug, Clone)]
pub struct EbmlParser {
    stack: Vec<ParserFrame>,
    kept: Vec<EbmlElement>,
}

impl EbmlParser {
    pub fn new(top_elements: Vec<EbmlElement>) -> Self {
        Self {
            stack: vec![ParserFrame {
                elements: top_elements,
                cursor: 0,
                active_fpos: None,
            }],
            kept: Vec::new(),
        }
    }

    /// Reset parser positioned at or after `file_pos`.
    pub fn reset_at(&mut self, top_elements: Vec<EbmlElement>, file_pos: u64) {
        let idx = top_elements
            .iter()
            .position(|el| el.position() >= file_pos)
            .unwrap_or(top_elements.len());
        self.stack.clear();
        self.stack.push(ParserFrame {
            elements: top_elements,
            cursor: idx,
            active_fpos: None,
        });
        self.kept.clear();
    }

    /// Current 1-based nesting level (1 = segment children, 2 = cluster children, 3 = blockgroup children).
    pub fn get_level(&self) -> usize {
        self.stack.len()
    }

    pub fn get(&mut self) -> Option<EbmlElement> {
        let frame = self.stack.last_mut()?;
        if frame.cursor >= frame.elements.len() {
            frame.active_fpos = None;
            return None;
        }
        let el = frame.elements[frame.cursor].clone();
        frame.active_fpos = Some(el.position());
        frame.cursor += 1;
        Some(el)
    }

    pub fn down(&mut self) -> bool {
        let children = {
            let Some(frame) = self.stack.last() else {
                return false;
            };
            if frame.cursor == 0 || frame.cursor > frame.elements.len() {
                return false;
            }
            match &frame.elements[frame.cursor - 1] {
                EbmlElement::Cluster(c) => c.children.clone(),
                EbmlElement::BlockGroup { children, .. } => children.clone(),
                EbmlElement::ClusterSilentTracks {
                    fpos,
                    track_numbers,
                } => track_numbers
                    .iter()
                    .enumerate()
                    .map(|(i, &val)| EbmlElement::ClusterSilentTrackNumber {
                        fpos: fpos + 1 + i as u64,
                        value: val,
                    })
                    .collect(),
                _ => return false,
            }
        };
        self.stack.push(ParserFrame {
            elements: children,
            cursor: 0,
            active_fpos: None,
        });
        true
    }

    pub fn up(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
    }

    pub fn keep(&mut self, el: EbmlElement) {
        self.kept.push(el);
    }

    pub fn unkeep(&mut self) {
        self.kept.clear();
    }

    pub fn is_top_present(&self, cluster_fpos: u64) -> bool {
        self.stack
            .first()
            .and_then(|f| f.active_fpos)
            .is_some_and(|p| p == cluster_fpos)
    }
}

/// Output of `MatroskaSegment::block_get`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockGetResult {
    pub block: Option<MkvBlock>,
    pub simple_block: Option<MkvBlock>,
    pub additions: Option<MkvBlockAdditions>,
    pub key_picture: bool,
    pub discardable_picture: bool,
    pub duration: u64,
}

/// Pure-Rust port of `mkv::matroska_segment_c`.
#[derive(Debug, Clone)]
pub struct MatroskaSegment {
    pub es: MatroskaIoStream,
    /// Time scale in nanoseconds per Matroska tick (`i_timescale`).
    pub i_timescale: u64,
    /// Segment duration (`i_duration`), `-1` when unknown.
    pub i_duration: VlcTick,
    pub i_mk_start_time: VlcTick,
    pub tracks: BTreeMap<TrackId, MkvTrack>,
    pub priority_tracks: Vec<TrackId>,
    pub pcr_shift: VlcTick,

    pub i_seekhead_count: usize,
    pub i_seekhead_position: i64,
    pub i_cues_position: i64,
    pub i_tracks_position: i64,
    pub i_info_position: i64,
    pub i_chapters_position: i64,
    pub i_attachments_position: i64,

    pub cluster: Option<MkvCluster>,
    pub i_block_pos: u64,
    pub segment_uid: Option<Vec<u8>>,
    pub prev_segment_uid: Option<Vec<u8>>,
    pub next_segment_uid: Option<Vec<u8>>,

    pub b_cues: bool,
    pub psz_muxing_application: Option<String>,
    pub psz_writing_application: Option<String>,
    pub psz_title: Option<String>,

    pub stored_editions_count: usize,
    pub i_default_edition: usize,
    pub translations_count: usize,
    pub families: Vec<Vec<u8>>,
    pub tags: Vec<Tag>,

    pub sys: DemuxSys,
    pub ep: EbmlParser,
    pub b_preloaded: bool,
    pub b_ref_external_segments: bool,

    pub seeker: SegmentSeeker,
}

impl MatroskaSegment {
    /// Construct a new segment matching `matroska_segment_c::matroska_segment_c`.
    pub fn new(sys: DemuxSys, es: MatroskaIoStream) -> Self {
        let ep = EbmlParser::new(es.top_elements.clone());
        Self {
            es,
            i_timescale: MKVD_TIMECODESCALE,
            i_duration: -1,
            i_mk_start_time: 0,
            tracks: BTreeMap::new(),
            priority_tracks: Vec::new(),
            pcr_shift: 0,
            i_seekhead_count: 0,
            i_seekhead_position: -1,
            i_cues_position: -1,
            i_tracks_position: -1,
            i_info_position: -1,
            i_chapters_position: -1,
            i_attachments_position: -1,
            cluster: None,
            i_block_pos: 0,
            segment_uid: None,
            prev_segment_uid: None,
            next_segment_uid: None,
            b_cues: false,
            psz_muxing_application: None,
            psz_writing_application: None,
            psz_title: None,
            stored_editions_count: 0,
            i_default_edition: 0,
            translations_count: 0,
            families: Vec::new(),
            tags: Vec::new(),
            sys,
            ep,
            b_preloaded: false,
            b_ref_external_segments: false,
            seeker: SegmentSeeker::default(),
        }
    }

    /// Mirrors `matroska_segment_c::LoadCues`.
    pub fn load_cues(&mut self, points: &[CuePointData]) {
        if self.b_cues {
            self.sys
                .warnings
                .push("There can be only 1 Cues per section.".to_string());
            return;
        }

        for point in points {
            let mut cue_position: Option<u64> = None;
            let mut cue_mk_time: VlcTick = -1;
            let mut track_id: TrackId = 0;
            let mut b_invalid_cue = point.invalid;

            if let Some(t) = point.cue_time {
                cue_mk_time = vlc_tick_from_ns(t.saturating_mul(self.i_timescale));
            }

            for tp in &point.track_positions {
                if tp.invalid {
                    b_invalid_cue = true;
                    break;
                }
                if let Some(tid) = tp.track_id {
                    track_id = tid;
                }
                if let Some(rel_pos) = tp.cluster_rel_pos {
                    let gpos = self.es.get_global_position(rel_pos);
                    cue_position = Some(gpos);
                    self.seeker.add_cluster_position(gpos);
                }
            }

            if track_id != 0 && cue_mk_time != -1 {
                if let Some(pos) = cue_position {
                    let level = if !b_invalid_cue && self.tracks.contains_key(&track_id) {
                        if self.sys.trust_cues {
                            TrustLevel::Trusted
                        } else {
                            TrustLevel::Questionable
                        }
                    } else {
                        TrustLevel::Disabled
                    };
                    self.seeker
                        .add_seekpoint(track_id, Seekpoint::new(pos, cue_mk_time, level));
                }
            }
        }

        self.b_cues = true;
    }

    /// Mirrors `matroska_segment_c::ParseSimpleTags`.
    pub fn parse_simple_tags(&mut self, tag: &SimpleTag, target_type: i32) -> Option<SimpleTag> {
        let mut out = SimpleTag {
            tag_name: tag.tag_name.clone(),
            lang: tag.lang.clone(),
            value: tag.value.clone(),
            sub_tags: Vec::new(),
        };

        for sub in &tag.sub_tags {
            if let Some(parsed_sub) = self.parse_simple_tags(sub, target_type) {
                out.sub_tags.push(parsed_sub);
            }
        }

        if out.tag_name.is_empty() {
            self.sys
                .warnings
                .push("Invalid MKV SimpleTag found.".to_string());
            return None;
        }

        let meta = self.sys.meta.get_or_insert_with(VlcMeta::new);
        let mut matched = false;
        for entry in METADATA_MAP {
            if out.tag_name == entry.key
                && (entry.target_type == 0 || target_type == entry.target_type)
            {
                meta.set(entry.meta_type.as_key(), out.value.as_str());
                matched = true;
                break;
            }
        }

        if !matched {
            meta.set(out.tag_name.as_str(), out.value.as_str());
        }

        Some(out)
    }

    /// Mirrors `matroska_segment_c::LoadTags`.
    pub fn load_tags(&mut self, entries: &[RawTagData], read_ok: bool, finite_size: bool, size: u64) {
        if !self.read_master_check("Tags", read_ok, finite_size, size) {
            return;
        }

        for raw_tag in entries {
            let mut tag = Tag::default();
            let mut target_type: i32 = 50;

            if let Some(targets) = &raw_tag.targets {
                if let Some(tv) = targets.target_type_value {
                    target_type = tv as i32;
                    tag.i_target_type = tv as u64;
                }
                if let Some(uid) = targets.track_uid {
                    tag.i_tag_type = TagTargetType::TrackUid;
                    tag.i_uid = uid;
                } else if let Some(uid) = targets.edition_uid {
                    tag.i_tag_type = TagTargetType::EditionUid;
                    tag.i_uid = uid;
                } else if let Some(uid) = targets.chapter_uid {
                    tag.i_tag_type = TagTargetType::ChapterUid;
                    tag.i_uid = uid;
                } else if let Some(uid) = targets.attachment_uid {
                    tag.i_tag_type = TagTargetType::AttachmentUid;
                    tag.i_uid = uid;
                }
            }

            for simple in &raw_tag.simple_tags {
                if let Some(parsed) = self.parse_simple_tags(simple, target_type) {
                    tag.simple_tags.push(parsed);
                }
            }

            self.tags.push(tag);
        }
    }

    /// Mirrors `matroska_segment_c::InformationCreate`.
    pub fn information_create(&mut self) {
        let meta = self.sys.meta.get_or_insert_with(VlcMeta::new);
        if let Some(title) = &self.psz_title {
            meta.set(VlcMetaType::Title.as_key(), title.as_str());
        }
    }

    /// Mirrors `matroska_segment_c::PreloadClusters`.
    pub fn preload_clusters(&mut self, cluster_pos: u64) -> bool {
        self.es.set_file_pointer(cluster_pos);
        let mut parser = EbmlParser::new(self.es.top_elements.clone());
        parser.reset_at(self.es.top_elements.clone(), cluster_pos);

        while let Some(el) = parser.get() {
            match el {
                EbmlElement::Cluster(mut cluster) => {
                    let _ = self.parse_cluster(&mut cluster, false, ScopeMode::AllData);
                }
                _ => break,
            }
        }
        true
    }

    /// Mirrors `matroska_segment_c::PreloadFamily`.
    pub fn preload_family(&mut self, of_segment: &MatroskaSegment) -> bool {
        if self.b_preloaded {
            return false;
        }
        if self.same_family(of_segment) {
            return self.preload();
        }
        false
    }

    /// Mirrors `matroska_segment_c::CompareSegmentUIDs`.
    pub fn compare_segment_uids(item_a: Option<&MatroskaSegment>, item_b: Option<&MatroskaSegment>) -> bool {
        let (Some(a), Some(b)) = (item_a, item_b) else {
            return false;
        };

        let Some(a_uid) = a.segment_uid.as_ref() else {
            return false;
        };
        if b.prev_segment_uid.as_ref() == Some(a_uid) {
            return true;
        }

        let Some(a_next) = a.next_segment_uid.as_ref() else {
            return false;
        };
        if b.segment_uid.as_ref() == Some(a_next) {
            return true;
        }
        if b.prev_segment_uid.as_ref() == Some(a_next) {
            return true;
        }

        false
    }

    /// Mirrors `matroska_segment_c::SameFamily`.
    pub fn same_family(&self, of_segment: &MatroskaSegment) -> bool {
        for fam_a in &self.families {
            for fam_b in &of_segment.families {
                if fam_a == fam_b {
                    return true;
                }
            }
        }
        false
    }

    /// Mirrors `matroska_segment_c::Preload`.
    pub fn preload(&mut self) -> bool {
        if self.b_preloaded {
            return false;
        }

        self.ep.reset_at(self.es.top_elements.clone(), 0);

        while let Some(el) = self.ep.get() {
            match el {
                EbmlElement::SeekHead { fpos, entries } => {
                    if self.i_seekhead_count < MAX_SEEKHEAD_COUNT {
                        self.i_seekhead_position = fpos as i64;
                        self.parse_seek_head(&entries);
                    }
                }
                EbmlElement::Info {
                    fpos,
                    timescale,
                    duration_ticks,
                    title,
                    muxing_app,
                    writing_app,
                    segment_uid,
                    prev_uid,
                    next_uid,
                    families,
                } => {
                    if self.i_info_position < 0 {
                        self.apply_info(
                            timescale,
                            duration_ticks,
                            title,
                            muxing_app,
                            writing_app,
                            segment_uid,
                            prev_uid,
                            next_uid,
                            families,
                        );
                        self.i_info_position = fpos as i64;
                    }
                }
                EbmlElement::Tracks { fpos, entries } => {
                    if self.i_tracks_position < 0 {
                        self.apply_tracks(entries);
                    }
                    if self.tracks.is_empty() {
                        self.sys.errors.push("No tracks supported".to_string());
                    }
                    self.i_tracks_position = fpos as i64;
                }
                EbmlElement::Cues { fpos, points } => {
                    if self.i_cues_position < 0 {
                        self.load_cues(&points);
                        self.i_cues_position = fpos as i64;
                    }
                }
                EbmlElement::Cluster(mut cluster) => {
                    let cluster_pos = cluster.fpos;
                    if self.sys.b_seekable && self.sys.preload_clusters {
                        self.preload_clusters(cluster_pos);
                        self.es.set_file_pointer(cluster_pos);
                    }

                    if self.ensure_duration(&mut cluster) {
                        self.cluster = Some(cluster);
                        let track_ids: Vec<TrackId> = self.tracks.keys().copied().collect();
                        for tid in track_ids {
                            self.seeker.add_seekpoint(
                                tid,
                                Seekpoint::new(cluster_pos, -1, TrustLevel::Questionable),
                            );
                        }
                        break;
                    }
                }
                EbmlElement::Attachments { fpos, .. } => {
                    if self.i_attachments_position < 0 {
                        self.i_attachments_position = fpos as i64;
                    }
                }
                EbmlElement::Chapters { fpos, edition_count } => {
                    if self.i_chapters_position < 0 {
                        self.stored_editions_count = edition_count;
                        self.i_chapters_position = fpos as i64;
                    }
                }
                EbmlElement::Tags {
                    entries,
                    read_ok,
                    finite_size,
                    size,
                    ..
                } => {
                    if self.tags.is_empty() {
                        self.load_tags(&entries, read_ok, finite_size, size);
                    }
                }
                EbmlElement::Void { .. } => {}
                _ => {}
            }
        }

        self.compute_track_priority();
        self.b_preloaded = true;
        true
    }

    /// Mirrors `matroska_segment_c::LoadSeekHeadItem`.
    pub fn load_seek_head_item(&mut self, class_id: EbmlClassId, element_position: i64) -> bool {
        if element_position < 0 {
            return false;
        }
        let pos = element_position as u64;
        let saved_pos = self.es.get_file_pointer();
        self.es.set_file_pointer(pos);

        let Some(el) = self.es.find_at(class_id, pos) else {
            self.sys.errors.push(
                "cannot load some cues/chapters/tags etc. (broken seekhead or file)".to_string(),
            );
            self.es.set_file_pointer(saved_pos);
            return false;
        };

        match el {
            EbmlElement::SeekHead { entries, .. } => {
                if self.i_seekhead_count < MAX_SEEKHEAD_COUNT
                    && self.i_seekhead_position != element_position
                {
                    self.i_seekhead_position = element_position;
                    self.parse_seek_head(&entries);
                }
            }
            EbmlElement::Info {
                timescale,
                duration_ticks,
                title,
                muxing_app,
                writing_app,
                segment_uid,
                prev_uid,
                next_uid,
                families,
                ..
            } => {
                if self.i_info_position < 0 {
                    self.apply_info(
                        timescale,
                        duration_ticks,
                        title,
                        muxing_app,
                        writing_app,
                        segment_uid,
                        prev_uid,
                        next_uid,
                        families,
                    );
                    self.i_info_position = element_position;
                }
            }
            EbmlElement::Tracks { entries, .. } => {
                if self.i_tracks_position < 0 {
                    self.apply_tracks(entries);
                }
                if self.tracks.is_empty() {
                    self.sys.errors.push("No tracks supported".to_string());
                    self.es.set_file_pointer(saved_pos);
                    return false;
                }
                self.i_tracks_position = element_position;
            }
            EbmlElement::Cues { points, .. } => {
                if self.i_cues_position < 0 {
                    self.load_cues(&points);
                    self.i_cues_position = element_position;
                }
            }
            EbmlElement::Attachments { .. } => {
                if self.i_attachments_position < 0 {
                    self.i_attachments_position = element_position;
                }
            }
            EbmlElement::Chapters { edition_count, .. } => {
                if self.i_chapters_position < 0 {
                    self.stored_editions_count = edition_count;
                    self.i_chapters_position = element_position;
                }
            }
            EbmlElement::Tags {
                entries,
                read_ok,
                finite_size,
                size,
                ..
            } => {
                if self.tags.is_empty() {
                    self.load_tags(&entries, read_ok, finite_size, size);
                }
            }
            _ => {}
        }

        self.es.set_file_pointer(saved_pos);
        true
    }

    /// Mirrors `matroska_segment_c::Seek`.
    pub fn seek(
        &mut self,
        i_absolute_mk_date: VlcTick,
        i_mk_time_offset: VlcTick,
        b_accurate: bool,
    ) -> bool {
        let mut seek_position: u64 = u64::MAX;
        let mut mk_seek_time: VlcTick = -1;
        let mk_date = i_absolute_mk_date.saturating_sub(i_mk_time_offset);
        let mut selected_tracks: Vec<TrackId> = Vec::new();

        for track in self.tracks.values_mut() {
            track.i_skip_until_fpos = u64::MAX;
            if track.i_last_dts != VLC_TICK_INVALID {
                track.b_discontinuity = true;
            }
            track.i_last_dts = VLC_TICK_INVALID;

            let selected = track
                .p_es
                .is_some_and(|es_id| self.sys.es_out.get_es_state(es_id));
            if selected {
                selected_tracks.push(track.i_number);
            }
        }

        let priority: Vec<TrackId> = if selected_tracks.is_empty() {
            selected_tracks = self.priority_tracks.clone();
            self.priority_tracks.clone()
        } else {
            let intersection: Vec<TrackId> = self
                .priority_tracks
                .iter()
                .copied()
                .filter(|tid| selected_tracks.contains(tid))
                .collect();
            if intersection.is_empty() {
                selected_tracks.clone()
            } else {
                intersection
            }
        };

        let Ok(seekpoints) = self
            .seeker
            .get_seekpoints(mk_date, &priority, &selected_tracks)
        else {
            self.sys
                .errors
                .push("error during seek, aborting!".to_string());
            return false;
        };

        for (tid, sp) in seekpoints {
            let Some(track) = self.tracks.get_mut(&tid) else {
                continue;
            };
            if seek_position > sp.fpos {
                seek_position = sp.fpos;
                mk_seek_time = sp.pts;
            }
            track.i_skip_until_fpos = if b_accurate { sp.fpos } else { u64::MAX };
            if sp.pts != -1 {
                track.i_last_dts = sp.pts.saturating_add(i_mk_time_offset);
            }
        }

        if seek_position == u64::MAX {
            return false;
        }

        self.sys.i_pcr = VLC_TICK_INVALID;
        self.sys.i_pts = VLC_TICK_0
            .saturating_add(mk_seek_time)
            .saturating_add(i_mk_time_offset);
        self.sys.i_start_pts = if b_accurate {
            VLC_TICK_0.saturating_add(i_absolute_mk_date)
        } else {
            self.sys.i_pts
        };

        self.mkv_jump_to(seek_position);
        self.sys.es_out.set_next_display_time(self.sys.i_start_pts);
        true
    }

    /// Mirrors `matroska_segment_c::FindTrackByBlock`.
    pub fn find_track_by_block(
        &self,
        block: Option<&MkvBlock>,
        simple_block: Option<&MkvBlock>,
    ) -> Option<&MkvTrack> {
        let track_num = if let Some(b) = block {
            b.track_num
        } else if let Some(sb) = simple_block {
            sb.track_num
        } else {
            return None;
        };
        self.tracks.get(&track_num)
    }

    /// Mirrors `matroska_segment_c::ComputeTrackPriority`.
    pub fn compute_track_priority(&mut self) {
        let mut has_default_video = false;
        let mut has_default_audio = false;

        for track in self.tracks.values() {
            let flag = track.b_enabled && (track.b_default || track.b_forced);
            match track.cat {
                EsCategory::Video => has_default_video |= flag,
                EsCategory::Audio => has_default_audio |= flag,
                _ => {}
            }
        }

        for (&track_id, track) in &mut self.tracks {
            if track.cat == EsCategory::Unknown || track.codec.is_empty() {
                self.sys
                    .warnings
                    .push(format!("invalid track[{track_id}]"));
                track.p_es = None;
                continue;
            } else if !has_default_video && track.cat == EsCategory::Video {
                track.b_default = true;
                has_default_video = true;
            } else if !has_default_audio && track.cat == EsCategory::Audio {
                track.b_default = true;
                has_default_audio = true;
            }

            if !track.b_enabled {
                track.i_priority = ES_PRIORITY_NOT_SELECTABLE;
            } else if track.b_forced {
                track.i_priority = ES_PRIORITY_SELECTABLE_MIN + 2;
            } else if track.b_default {
                track.i_priority = ES_PRIORITY_SELECTABLE_MIN + 1;
            } else {
                track.i_priority = ES_PRIORITY_SELECTABLE_MIN;
            }

            if track.cat == EsCategory::Video {
                track.i_priority -= 1;
            }
        }

        self.priority_tracks.clear();
        let mut best_score = -1i32;
        let mut best_cat: Option<EsCategory> = None;

        for track in self.tracks.values() {
            let track_score = match track.cat {
                EsCategory::Video => 2,
                EsCategory::Audio => 1,
                EsCategory::Spu => 0,
                EsCategory::Unknown | EsCategory::Data => -1,
            };
            if best_score < track_score {
                best_cat = Some(track.cat);
                best_score = track_score;
            }
        }

        if let Some(target_cat) = best_cat {
            for (&tid, track) in &self.tracks {
                if track.cat == target_cat {
                    self.priority_tracks.push(tid);
                }
            }
        }
    }

    /// Mirrors `matroska_segment_c::EnsureDuration`.
    pub fn ensure_duration(&mut self, from_cluster: &mut MkvCluster) -> bool {
        if self.i_duration > 0 {
            return true;
        }
        self.i_duration = -1;

        if !self.sys.b_fastseekable {
            self.sys
                .warnings
                .push("could not look for the segment duration".to_string());
            return true;
        }

        let current_pos = self.es.get_file_pointer();
        let mut last_cluster_pos = from_cluster.fpos;

        if self.b_cues && !self.seeker.cluster_positions.is_empty() {
            last_cluster_pos = *self.seeker.cluster_positions.last().unwrap();
        } else if !from_cluster.finite_size {
            return self.parse_cluster(from_cluster, false, ScopeMode::PartialData);
        }

        self.es.set_file_pointer(last_cluster_pos);
        let mut parser = EbmlParser::new(self.es.top_elements.clone());
        parser.reset_at(self.es.top_elements.clone(), last_cluster_pos);

        while let Some(el) = parser.get() {
            if !el.is_finite_size() && el.position() != last_cluster_pos {
                self.es.set_file_pointer(current_pos);
                return true;
            }
            if let EbmlElement::Cluster(c) = el {
                last_cluster_pos = c.fpos;
                if last_cluster_pos == from_cluster.fpos {
                    if !self.parse_cluster(from_cluster, true, ScopeMode::PartialData) {
                        return false;
                    }
                }
            }
        }

        parser.reset_at(self.es.top_elements.clone(), last_cluster_pos);
        self.es.set_file_pointer(last_cluster_pos);

        if let Some(EbmlElement::Cluster(mut last_cluster)) = parser.get() {
            if self.parse_cluster(&mut last_cluster, false, ScopeMode::PartialData) {
                let mut last_timecode = last_cluster.timestamp_ns;
                for child in &last_cluster.children {
                    match child {
                        EbmlElement::SimpleBlock(sb) => {
                            if sb.number_frames() == 0 {
                                continue;
                            }
                            let ts = if sb.global_timestamp_ns != 0 {
                                sb.global_timestamp_ns
                            } else {
                                last_cluster.timestamp_ns.saturating_add(
                                    (sb.relative_timecode.max(0) as u64)
                                        .saturating_mul(self.i_timescale),
                                )
                            };
                            last_timecode = last_timecode.max(ts);
                        }
                        EbmlElement::BlockGroup { children, .. } => {
                            let mut group_timecode: u64 = 0;
                            for g in children {
                                match g {
                                    EbmlElement::Block(b) => {
                                        if b.number_frames() == 0 {
                                            continue;
                                        }
                                        let ts = if b.global_timestamp_ns != 0 {
                                            b.global_timestamp_ns
                                        } else {
                                            last_cluster.timestamp_ns.saturating_add(
                                                (b.relative_timecode.max(0) as u64)
                                                    .saturating_mul(self.i_timescale),
                                            )
                                        };
                                        group_timecode = group_timecode.saturating_add(ts);
                                    }
                                    EbmlElement::BlockDuration { value, .. } => {
                                        group_timecode = group_timecode.saturating_add(*value);
                                    }
                                    _ => {}
                                }
                            }
                            last_timecode = last_timecode.max(group_timecode);
                        }
                        _ => {}
                    }
                }

                let diff_ns = last_timecode.saturating_sub(from_cluster.timestamp_ns);
                self.i_duration = vlc_tick_from_ns(diff_ns);
            }
        }

        self.es.set_file_pointer(current_pos);
        true
    }

    /// Mirrors `matroska_segment_c::ESCreate`.
    pub fn es_create(&mut self) -> bool {
        let mut default_video: Option<EsOutId> = None;
        let mut default_audio: Option<EsOutId> = None;
        let mut default_spu: Option<EsOutId> = None;
        let mut default_data: Option<EsOutId> = None;

        let mut default_video_is_def = false;
        let mut default_audio_is_def = false;
        let mut default_spu_is_def = false;
        let mut default_data_is_def = false;

        for (&track_id, track) in &mut self.tracks {
            if track.cat == EsCategory::Unknown || track.codec.is_empty() {
                self.sys
                    .warnings
                    .push(format!("invalid track[{track_id}]"));
                track.p_es = None;
                continue;
            }
            track.i_id = track_id as i32;

            if track.p_es.is_none() {
                let es_id = self.sys.es_out.add(track);
                track.p_es = Some(es_id);
                self.sys.es_out.registered_event_tracks.insert(track_id);
            }

            if track.b_default || track.b_forced {
                if let Some(es_id) = track.p_es {
                    match track.cat {
                        EsCategory::Video => {
                            if default_video.is_none() || (!default_video_is_def && track.b_default) {
                                default_video = Some(es_id);
                                default_video_is_def = track.b_default;
                            }
                        }
                        EsCategory::Audio => {
                            if default_audio.is_none() || (!default_audio_is_def && track.b_default) {
                                default_audio = Some(es_id);
                                default_audio_is_def = track.b_default;
                            }
                        }
                        EsCategory::Spu => {
                            if default_spu.is_none() || (!default_spu_is_def && track.b_default) {
                                default_spu = Some(es_id);
                                default_spu_is_def = track.b_default;
                            }
                        }
                        EsCategory::Data => {
                            if default_data.is_none() || (!default_data_is_def && track.b_default) {
                                default_data = Some(es_id);
                                default_data_is_def = track.b_default;
                            }
                        }
                        EsCategory::Unknown => {}
                    }
                }
            }
        }

        for maybe_es in [default_video, default_audio, default_spu, default_data] {
            if let Some(es_id) = maybe_es {
                self.sys.es_out.set_es_default(es_id);
            }
        }

        true
    }

    /// Mirrors `matroska_segment_c::ESDestroy`.
    pub fn es_destroy(&mut self) {
        self.sys.es_out.events_aborted = true;
        for (&track_id, track) in &mut self.tracks {
            if let Some(es_id) = track.p_es.take() {
                self.sys.es_out.del(es_id);
                self.sys.es_out.registered_event_tracks.remove(&track_id);
            }
        }
    }

    /// Mirrors `matroska_segment_c::BlockGet`.
    pub fn block_get(&mut self) -> VlcResult<BlockGetResult> {
        let mut out_block: Option<MkvBlock> = None;
        let mut out_simpleblock: Option<MkvBlock> = None;
        let mut out_additions: Option<MkvBlockAdditions> = None;

        let mut b_key_picture = true;
        let mut b_discardable_picture = false;
        let mut duration: u64 = 0;
        let mut duration_padding: i64 = 0;
        let mut b_cluster_timecode = true;

        loop {
            let mut next_el: Option<EbmlElement> = None;
            let got_block_end = out_simpleblock.is_some() || {
                next_el = self.ep.get();
                next_el.is_none() && out_block.is_some()
            };

            if got_block_end {
                let p_track = self.find_track_by_block(out_block.as_ref(), out_simpleblock.as_ref());
                let Some(track) = p_track else {
                    self.ep.unkeep();
                    out_simpleblock = None;
                    out_block = None;
                    continue;
                };

                if let Some(sb) = &out_simpleblock {
                    b_key_picture = sb.keyframe;
                    b_discardable_picture = sb.discardable;
                } else if b_key_picture && track.codec_fourcc == VLC_CODEC_THEORA {
                    if let Some(blk) = &out_block {
                        if let Some(buf) = blk.first_buffer() {
                            if !buf.is_empty() {
                                if (buf[0] & 0x40) != 0 {
                                    b_key_picture = false;
                                }
                            } else {
                                b_key_picture = false;
                            }
                        } else {
                            b_key_picture = false;
                        }
                    }
                }

                let final_duration = if duration_padding < 0 {
                    self.sys.warnings.push(format!(
                        "ignoring negative DiscardPadding ({duration_padding})"
                    ));
                    duration
                } else if duration < duration_padding as u64 {
                    0
                } else {
                    duration - duration_padding as u64
                };

                return Ok(BlockGetResult {
                    block: out_block,
                    simple_block: out_simpleblock,
                    additions: out_additions,
                    key_picture: b_key_picture,
                    discardable_picture: b_discardable_picture,
                    duration: final_duration,
                });
            }

            let i_level = self.ep.get_level();
            let Some(el) = next_el else {
                if i_level > 1 {
                    self.ep.up();
                    continue;
                }
                self.sys.warnings.push("EOF".to_string());
                return Err(VlcError::Eof);
            };

            if i_level > 1 {
                if let Some(c) = &self.cluster {
                    if !self.ep.is_top_present(c.fpos) {
                        self.sys
                            .warnings
                            .push("Unexpected escape from current cluster".to_string());
                        self.cluster = None;
                    }
                }
                if self.cluster.is_none() {
                    continue;
                }
            }

            if (i_level == 2 || i_level == 3)
                && (!el.validate_size() || (el.is_finite_size() && el.size() == u64::MAX))
            {
                self.sys.errors.push(format!(
                    "Error while reading {}... upping level",
                    el.name()
                ));
                self.ep.up();
                if i_level == 3 {
                    self.ep.unkeep();
                    out_simpleblock = None;
                    out_block = None;
                }
                continue;
            }

            match i_level {
                1 => match el {
                    EbmlElement::Cluster(c) => {
                        self.cluster = Some(c);
                        b_cluster_timecode = false;
                        self.ep.down();
                    }
                    EbmlElement::Cues { .. } => {
                        self.sys.warnings.push("find KaxCues FIXME".to_string());
                    }
                    _ => {}
                },
                2 => match el {
                    EbmlElement::ClusterTimestamp { value, .. } => {
                        let ts_ns = value.saturating_mul(self.i_timescale);
                        if let Some(c) = &mut self.cluster {
                            c.timestamp_ns = ts_ns;
                            c.has_timestamp = true;
                            let entry = ClusterIndexEntry {
                                fpos: c.fpos,
                                pts: vlc_tick_from_ns(ts_ns),
                                duration: -1,
                                size: c.size,
                            };
                            self.seeker.add_cluster(entry);
                        }
                        b_cluster_timecode = true;
                    }
                    EbmlElement::ClusterSilentTracks { .. } => {
                        self.ep.down();
                    }
                    EbmlElement::BlockGroup { fpos, .. } => {
                        if !b_cluster_timecode {
                            self.sys.warnings.push(
                                "ignoring KaxBlockGroup prior to mandatory Timecode".to_string(),
                            );
                            continue;
                        }
                        self.i_block_pos = fpos;
                        self.ep.down();
                    }
                    EbmlElement::SimpleBlock(mut sb) => {
                        if !b_cluster_timecode {
                            self.sys.warnings.push(
                                "ignoring SimpleBlock prior to mandatory Timecode".to_string(),
                            );
                            continue;
                        }
                        if sb.read_error {
                            self.sys
                                .errors
                                .push("Error while reading SimpleBlock".to_string());
                            continue;
                        }
                        if sb.global_timestamp_ns == 0 {
                            if let Some(c) = &self.cluster {
                                let offset_ns = (sb.relative_timecode as i128)
                                    .saturating_mul(self.i_timescale as i128);
                                let global = (c.timestamp_ns as i128).saturating_add(offset_ns);
                                sb.global_timestamp_ns = global.max(0) as u64;
                            }
                        }
                        if sb.keyframe && self.find_track_by_block(None, Some(&sb)).is_some() {
                            self.seeker.add_seekpoint(
                                sb.track_num,
                                Seekpoint::new(
                                    sb.fpos,
                                    vlc_tick_from_ns(sb.global_timestamp_ns),
                                    TrustLevel::Trusted,
                                ),
                            );
                        }
                        out_simpleblock = Some(sb);
                    }
                    _ => {}
                },
                3 => match el {
                    EbmlElement::Block(mut blk) => {
                        if blk.read_error {
                            self.sys
                                .errors
                                .push("Error while reading Block".to_string());
                            continue;
                        }
                        if blk.global_timestamp_ns == 0 {
                            if let Some(c) = &self.cluster {
                                let offset_ns = (blk.relative_timecode as i128)
                                    .saturating_mul(self.i_timescale as i128);
                                let global = (c.timestamp_ns as i128).saturating_add(offset_ns);
                                blk.global_timestamp_ns = global.max(0) as u64;
                            }
                        }
                        let is_spu = self
                            .find_track_by_block(Some(&blk), None)
                            .is_some_and(|t| t.cat == EsCategory::Spu);
                        if is_spu {
                            self.seeker.add_seekpoint(
                                blk.track_num,
                                Seekpoint::new(
                                    blk.fpos,
                                    vlc_tick_from_ns(blk.global_timestamp_ns),
                                    TrustLevel::Trusted,
                                ),
                            );
                        }
                        self.ep.keep(EbmlElement::Block(blk.clone()));
                        out_block = Some(blk);
                    }
                    EbmlElement::BlockAdditions {
                        fpos,
                        size,
                        finite_size,
                        read_ok,
                        additions,
                    } => {
                        if self.read_master_check("BlockAdditions", read_ok, finite_size, size) {
                            let el_copy = EbmlElement::BlockAdditions {
                                fpos,
                                size,
                                finite_size,
                                read_ok,
                                additions: additions.clone(),
                            };
                            self.ep.keep(el_copy);
                            out_additions = Some(additions);
                        }
                    }
                    EbmlElement::BlockDuration { value, .. } => {
                        duration = value;
                    }
                    EbmlElement::ReferenceBlock { value, .. } => {
                        if b_key_picture {
                            b_key_picture = false;
                        } else if value != 0 {
                            b_discardable_picture = true;
                        }
                    }
                    EbmlElement::DiscardPadding { value, .. } => {
                        duration_padding = value;
                    }
                    EbmlElement::ClusterSilentTrackNumber { .. } => {}
                    other => {
                        self.sys.warnings.push(format!(
                            "unknown element at {{ fpos: {}, '{}' }}",
                            other.position(),
                            other.name()
                        ));
                    }
                },
                _ => {
                    self.sys
                        .errors
                        .push(format!("invalid level = {i_level}"));
                    return Err(VlcError::Generic(format!("invalid level = {i_level}")));
                }
            }
        }
    }

    fn read_master_check(&mut self, name: &str, read_ok: bool, finite_size: bool, size: u64) -> bool {
        if finite_size && size == u64::MAX {
            self.sys
                .errors
                .push(format!("{name} too big, aborting"));
            return false;
        }
        if !read_ok {
            self.sys.errors.push(format!("Couldn't read {name}"));
            return false;
        }
        true
    }

    fn parse_seek_head(&mut self, entries: &[(EbmlClassId, u64)]) {
        self.i_seekhead_count += 1;
        for &(class_id, rel_pos) in entries {
            let abs_pos = self.es.get_global_position(rel_pos) as i64;
            let _ = self.load_seek_head_item(class_id, abs_pos);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn apply_info(
        &mut self,
        timescale: u64,
        duration_ticks: Option<u64>,
        title: Option<String>,
        muxing_app: Option<String>,
        writing_app: Option<String>,
        segment_uid: Option<Vec<u8>>,
        prev_uid: Option<Vec<u8>>,
        next_uid: Option<Vec<u8>>,
        families: Vec<Vec<u8>>,
    ) {
        if timescale > 0 {
            self.i_timescale = timescale;
        }
        if let Some(d) = duration_ticks {
            self.i_duration = vlc_tick_from_ns(d.saturating_mul(self.i_timescale));
        }
        if title.is_some() {
            self.psz_title = title;
        }
        if muxing_app.is_some() {
            self.psz_muxing_application = muxing_app;
        }
        if writing_app.is_some() {
            self.psz_writing_application = writing_app;
        }
        if segment_uid.is_some() {
            self.segment_uid = segment_uid;
        }
        if prev_uid.is_some() {
            self.prev_segment_uid = prev_uid;
        }
        if next_uid.is_some() {
            self.next_segment_uid = next_uid;
        }
        if !families.is_empty() {
            self.families.extend(families);
        }
    }

    fn apply_tracks(&mut self, entries: Vec<RawTrackEntry>) {
        for entry in entries {
            self.tracks.insert(entry.track.i_number, entry.track);
        }
    }

    fn parse_cluster(
        &mut self,
        cluster: &mut MkvCluster,
        b_update_start_time: bool,
        _scope: ScopeMode,
    ) -> bool {
        for child in &cluster.children {
            if let EbmlElement::ClusterTimestamp { value, .. } = child {
                let ts_ns = value.saturating_mul(self.i_timescale);
                cluster.timestamp_ns = ts_ns;
                cluster.has_timestamp = true;
                if b_update_start_time && self.i_mk_start_time == 0 {
                    self.i_mk_start_time = vlc_tick_from_ns(ts_ns);
                }
                return true;
            }
        }
        cluster.has_timestamp
    }

    fn mkv_jump_to(&mut self, fpos: u64) {
        self.es.set_file_pointer(fpos);
        self.ep.reset_at(self.es.top_elements.clone(), fpos);
        self.cluster = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_tag_metadata_mapping_and_extra() {
        let mut seg = MatroskaSegment::new(DemuxSys::default(), MatroskaIoStream::default());

        let show_tag = SimpleTag {
            tag_name: "TITLE".to_string(),
            lang: "eng".to_string(),
            value: "My Series".to_string(),
            sub_tags: vec![],
        };
        let track_num_tag = SimpleTag {
            tag_name: "PART_NUMBER".to_string(),
            lang: "und".to_string(),
            value: "04".to_string(),
            sub_tags: vec![],
        };
        let custom_tag = SimpleTag {
            tag_name: "CUSTOM_KEY".to_string(),
            lang: "und".to_string(),
            value: "custom_val".to_string(),
            sub_tags: vec![],
        };

        assert!(seg.parse_simple_tags(&show_tag, 70).is_some());
        assert!(seg.parse_simple_tags(&track_num_tag, 30).is_some());
        assert!(seg.parse_simple_tags(&custom_tag, 50).is_some());

        let meta = seg.sys.meta.as_ref().expect("meta should be initialized");
        assert_eq!(meta.get("show_name"), Some("My Series"));
        assert_eq!(meta.get("track_number"), Some("04"));
        assert_eq!(meta.get("CUSTOM_KEY"), Some("custom_val"));

        // Empty tag_name is rejected with warning.
        let bad = SimpleTag::default();
        assert!(seg.parse_simple_tags(&bad, 50).is_none());
        assert!(!seg.sys.warnings.is_empty());
    }

    #[test]
    fn track_priority_and_es_lifecycle() {
        let mut seg = MatroskaSegment::new(DemuxSys::default(), MatroskaIoStream::default());

        let mut v1 = MkvTrack::new(1, EsCategory::Video, "V_MPEG4/ISO/AVC");
        v1.b_enabled = true;
        let mut a1 = MkvTrack::new(2, EsCategory::Audio, "A_OPUS");
        a1.b_enabled = true;
        a1.b_forced = true;
        let invalid = MkvTrack::new(3, EsCategory::Unknown, "");

        seg.tracks.insert(1, v1);
        seg.tracks.insert(2, a1);
        seg.tracks.insert(3, invalid);

        seg.compute_track_priority();
        // Video beats Audio in priority_tracks.
        assert_eq!(seg.priority_tracks, vec![1]);
        // First video gets auto-marked default and priority decremented by 1.
        assert!(seg.tracks[&1].b_default);
        assert_eq!(seg.tracks[&1].i_priority, ES_PRIORITY_SELECTABLE_MIN);
        assert_eq!(seg.tracks[&2].i_priority, ES_PRIORITY_SELECTABLE_MIN + 2);

        assert!(seg.es_create());
        assert!(seg.tracks[&1].p_es.is_some());
        assert!(seg.tracks[&2].p_es.is_some());
        assert!(seg.tracks[&3].p_es.is_none());
        assert_eq!(seg.sys.es_out.default_es.len(), 2);

        seg.es_destroy();
        assert!(seg.sys.es_out.events_aborted);
        assert!(seg.tracks[&1].p_es.is_none());
        assert!(seg.tracks[&2].p_es.is_none());
    }

    #[test]
    fn preload_cues_duration_and_seek() {
        let mut track = MkvTrack::new(1, EsCategory::Video, "V_VP9");
        track.b_default = true;

        let elements = vec![
            EbmlElement::Info {
                fpos: 100,
                timescale: 1_000_000,
                duration_ticks: None,
                title: Some("Sample MKV".to_string()),
                muxing_app: None,
                writing_app: None,
                segment_uid: Some(vec![1, 2, 3, 4]),
                prev_uid: None,
                next_uid: None,
                families: vec![vec![9, 9]],
            },
            EbmlElement::Tracks {
                fpos: 200,
                entries: vec![RawTrackEntry { track }],
            },
            EbmlElement::Cues {
                fpos: 300,
                points: vec![
                    CuePointData {
                        fpos: 310,
                        cue_time: Some(0),
                        track_positions: vec![CueTrackPositionData {
                            track_id: Some(1),
                            cluster_rel_pos: Some(1000),
                            block_number: None,
                            relative_position: None,
                            duration: None,
                            invalid: false,
                        }],
                        invalid: false,
                    },
                    CuePointData {
                        fpos: 330,
                        cue_time: Some(5_000),
                        track_positions: vec![CueTrackPositionData {
                            track_id: Some(1),
                            cluster_rel_pos: Some(5000),
                            block_number: None,
                            relative_position: None,
                            duration: None,
                            invalid: false,
                        }],
                        invalid: false,
                    },
                ],
            },
            EbmlElement::Cluster(MkvCluster {
                fpos: 1050,
                size: 500,
                finite_size: true,
                timestamp_ns: 0,
                has_timestamp: false,
                children: vec![EbmlElement::ClusterTimestamp {
                    fpos: 1060,
                    value: 0,
                }],
            }),
            EbmlElement::Cluster(MkvCluster {
                fpos: 5050,
                size: 400,
                finite_size: true,
                timestamp_ns: 5_000_000_000,
                has_timestamp: true,
                children: vec![
                    EbmlElement::ClusterTimestamp {
                        fpos: 5060,
                        value: 5_000,
                    },
                    EbmlElement::SimpleBlock(MkvBlock::simple(
                        1,
                        5080,
                        8_000_000_000,
                        vec![vec![0xaa, 0xbb]],
                    )),
                ],
            }),
        ];

        let es = MatroskaIoStream::new(50, elements);
        let mut seg = MatroskaSegment::new(DemuxSys::default(), es);
        assert!(seg.preload());
        assert!(seg.b_cues);
        assert_eq!(seg.i_duration, vlc_tick_from_sec(8));
        assert!(seg.es_create());

        let es_id = seg.tracks[&1].p_es.unwrap();
        seg.sys.es_out.set_es_state(es_id, true);

        let target = vlc_tick_from_sec(6);
        assert!(seg.seek(target, 0, true));
        assert_eq!(seg.tracks[&1].i_skip_until_fpos, 5050);
        assert_eq!(seg.sys.i_start_pts, VLC_TICK_0 + target);
        assert_eq!(seg.es.get_file_pointer(), 5050);
    }

    #[test]
    fn block_get_theora_keyframe_and_discard_padding() {
        let mut theo = MkvTrack::new(1, EsCategory::Video, "V_THEORA");
        theo.codec_fourcc = VLC_CODEC_THEORA;

        let mut audio = MkvTrack::new(2, EsCategory::Audio, "A_OPUS");
        audio.b_default = true;

        let cluster = MkvCluster {
            fpos: 100,
            size: 500,
            finite_size: true,
            timestamp_ns: 0,
            has_timestamp: false,
            children: vec![
                EbmlElement::ClusterTimestamp {
                    fpos: 110,
                    value: 100,
                },
                EbmlElement::BlockGroup {
                    fpos: 120,
                    children: vec![
                        // First bit 0x40 set => inter-frame (not keyframe) for Theora.
                        EbmlElement::Block(MkvBlock::block(1, 125, 0, vec![vec![0x40, 0x01]])),
                        EbmlElement::BlockDuration {
                            fpos: 130,
                            value: 1_000_000,
                        },
                        EbmlElement::DiscardPadding {
                            fpos: 135,
                            value: 250_000,
                        },
                    ],
                },
                EbmlElement::BlockGroup {
                    fpos: 200,
                    children: vec![
                        EbmlElement::Block(MkvBlock::block(2, 205, 0, vec![vec![0x01, 0x02]])),
                        EbmlElement::ReferenceBlock {
                            fpos: 210,
                            value: -10,
                        },
                        EbmlElement::ReferenceBlock {
                            fpos: 215,
                            value: 10,
                        },
                        EbmlElement::BlockDuration {
                            fpos: 220,
                            value: 500,
                        },
                        EbmlElement::DiscardPadding {
                            fpos: 225,
                            value: -100,
                        },
                    ],
                },
            ],
        };

        let es = MatroskaIoStream::new(0, vec![EbmlElement::Cluster(cluster)]);
        let mut seg = MatroskaSegment::new(DemuxSys::default(), es);
        seg.tracks.insert(1, theo);
        seg.tracks.insert(2, audio);

        let r1 = seg.block_get().expect("first block group");
        assert!(!r1.key_picture);
        assert!(!r1.discardable_picture);
        assert_eq!(r1.duration, 750_000);
        assert_eq!(
            r1.block.as_ref().unwrap().global_timestamp_ns,
            100 * MKVD_TIMECODESCALE
        );

        let r2 = seg.block_get().expect("second block group");
        assert!(!r2.key_picture);
        assert!(r2.discardable_picture);
        // Negative DiscardPadding must not extend duration.
        assert_eq!(r2.duration, 500);

        assert_eq!(seg.block_get(), Err(VlcError::Eof));
    }

    #[test]
    fn compare_segment_uids_and_families() {
        let mut seg_a = MatroskaSegment::new(DemuxSys::default(), MatroskaIoStream::default());
        let mut seg_b = MatroskaSegment::new(DemuxSys::default(), MatroskaIoStream::default());

        seg_a.segment_uid = Some(vec![10, 20, 30]);
        seg_b.prev_segment_uid = Some(vec![10, 20, 30]);
        assert!(MatroskaSegment::compare_segment_uids(
            Some(&seg_a),
            Some(&seg_b)
        ));

        seg_b.prev_segment_uid = None;
        seg_a.next_segment_uid = Some(vec![40, 50]);
        seg_b.segment_uid = Some(vec![40, 50]);
        assert!(MatroskaSegment::compare_segment_uids(
            Some(&seg_a),
            Some(&seg_b)
        ));

        seg_a.families.push(vec![1, 2, 3]);
        seg_b.families.push(vec![1, 2, 3]);
        assert!(seg_a.same_family(&seg_b));
        assert!(seg_a.preload_family(&seg_b));
        assert!(seg_a.b_preloaded);
        assert!(!seg_a.preload_family(&seg_b));

        let mut seg_c = MatroskaSegment::new(DemuxSys::default(), MatroskaIoStream::default());
        seg_c.families.push(vec![9, 9, 9]);
        assert!(!seg_c.same_family(&seg_b));
        assert!(!seg_c.preload_family(&seg_b));
    }
}
