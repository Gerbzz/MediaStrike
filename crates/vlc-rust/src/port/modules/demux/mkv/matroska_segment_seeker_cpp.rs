//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/matroska_segment_seeker.cpp`
//! (with associated declarations from `modules/demux/mkv/matroska_segment_seeker.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2016 VLC authors and VideoLAN (Authors: Filip Roséen)
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Implements Matroska segment seekpoint indexing, cluster position tracking,
//! searched byte-range coalescing, and cluster/block seeking logic.

use std::collections::BTreeMap;
use std::ops::Bound;

use crate::prelude::*;

/// File byte offset type (`SegmentSeeker::fptr_t`).
pub type Fptr = u64;

/// Matroska track number / identifier (`mkv_track_t::track_id_t`).
pub type TrackId = u32;

/// Sentinel file offset representing an unknown/unbounded position (`UINT64_MAX`).
pub const INVALID_FPTR: Fptr = u64::MAX;

/// Nanoseconds per VLC tick (`1_000_000_000 / CLOCK_FREQ`).
const NS_PER_VLC_TICK: u64 = 1_000_000_000 / (CLOCK_FREQ as u64);

/// Converts a Matroska nanosecond timestamp to a microsecond [`VlcTick`] (`VLC_TICK_FROM_NS`).
#[inline]
pub const fn vlc_tick_from_ns(ns: u64) -> VlcTick {
    (ns / NS_PER_VLC_TICK) as VlcTick
}

/// Ordered byte range `[start, end]` within the Matroska stream (`SegmentSeeker::Range`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Range {
    pub start: Fptr,
    pub end: Fptr,
}

impl Range {
    /// Creates a new byte range `[start, end]`.
    #[inline]
    pub const fn new(start: Fptr, end: Fptr) -> Self {
        Self { start, end }
    }
}

/// Reliability level of a discovered [`Seekpoint`] (`SegmentSeeker::Seekpoint::TrustLevel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd)]
#[repr(i32)]
pub enum TrustLevel {
    Disabled = -1,
    Questionable = 2,
    Trusted = 3,
}

/// A seekable anchor point mapping a stream byte offset to a presentation timestamp.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Seekpoint {
    pub fpos: Fptr,
    pub pts: VlcTick,
    pub trust_level: TrustLevel,
}

impl Seekpoint {
    /// Creates a [`Seekpoint`] with [`TrustLevel::Trusted`].
    #[inline]
    pub const fn new(fpos: Fptr, pts: VlcTick) -> Self {
        Self {
            fpos,
            pts,
            trust_level: TrustLevel::Trusted,
        }
    }

    /// Creates a [`Seekpoint`] with an explicit [`TrustLevel`].
    #[inline]
    pub const fn with_trust(fpos: Fptr, pts: VlcTick, trust_level: TrustLevel) -> Self {
        Self {
            fpos,
            pts,
            trust_level,
        }
    }
}

impl Default for Seekpoint {
    #[inline]
    fn default() -> Self {
        Self {
            fpos: INVALID_FPTR,
            pts: -1,
            trust_level: TrustLevel::Disabled,
        }
    }
}

/// Indexed Matroska cluster metadata (`SegmentSeeker::Cluster`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Cluster {
    pub fpos: Fptr,
    pub pts: VlcTick,
    pub duration: VlcTick,
    pub size: Fptr,
}

/// Representation of a `KaxCluster` EBML element used by [`SegmentSeeker`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClusterElement {
    pub element_position: Fptr,
    pub data_start: Fptr,
    pub end_position: Fptr,
    pub is_finite_size: bool,
    pub global_timestamp_ns: u64,
}

impl ClusterElement {
    /// Initializes `global_timestamp_ns` from raw cluster timecode and segment timescale.
    #[inline]
    pub fn init_timestamp(&mut self, timecode: u64, timescale: u64) {
        self.global_timestamp_ns = timecode.saturating_mul(timescale);
    }
}

/// Top-level EBML element yielded while locating a `KaxCluster`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SegmentElement {
    Cluster(ClusterElement),
    Other,
}

/// Level-2 child element yielded inside a cluster while initializing its timestamp.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ClusterChildElement {
    Timestamp(u64),
    Crc32,
    Other,
    Error { element_name: String },
}

/// Block metadata returned by [`MatroskaSegment::block_get`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SegmentBlock {
    pub element_position: Fptr,
    pub global_timestamp_ns: u64,
    pub track_num: TrackId,
    pub is_key_picture: bool,
    pub is_discardable_picture: bool,
    pub block_duration: u64,
    pub is_valid_track: bool,
}

/// Abstract Matroska segment operations required by [`SegmentSeeker`].
pub trait MatroskaSegment {
    fn has_cues(&self) -> bool;
    fn timescale(&self) -> u64;
    fn file_pointer(&self) -> Fptr;
    fn set_file_pointer(&mut self, pos: Fptr);
    fn reconstruct_parser(&mut self);
    fn parser_level(&self) -> i32;
    fn parser_down(&mut self);
    fn current_cluster(&self) -> Option<&ClusterElement>;
    fn current_cluster_mut(&mut self) -> Option<&mut ClusterElement>;
    fn set_current_cluster(&mut self, cluster: Option<ClusterElement>);
    fn next_top_level_element(&mut self) -> Option<SegmentElement>;
    fn next_cluster_child_element(&mut self) -> Option<ClusterChildElement>;
    fn block_get(&mut self) -> Option<SegmentBlock>;
    fn log_error(&mut self, message: &str);
}

pub type TrackIds = Vec<TrackId>;
pub type Ranges = Vec<Range>;
pub type Seekpoints = Vec<Seekpoint>;
pub type ClusterPositions = Vec<Fptr>;
pub type TracksSeekpoint = BTreeMap<TrackId, Seekpoint>;
pub type TracksSeekpoints = BTreeMap<TrackId, Seekpoints>;
pub type ClusterMap = BTreeMap<VlcTick, Cluster>;
pub type SeekpointPair = (Seekpoint, Seekpoint);

/// Returns the index corresponding to C++ `greatest_lower_bound`:
/// the last element satisfying `le_pred`, or `Some(0)` if `slice` is non-empty
/// and all elements fail `le_pred`, or `None` if `slice` is empty.
fn greatest_lower_bound_idx<T, F>(slice: &[T], mut le_pred: F) -> Option<usize>
where
    F: FnMut(&T) -> bool,
{
    if slice.is_empty() {
        return None;
    }
    let upper = slice.partition_point(|x| le_pred(x));
    if upper > 0 {
        Some(upper - 1)
    } else {
        Some(0)
    }
}

fn contains_all_of(haystack: &TracksSeekpoint, track_ids: &[TrackId]) -> bool {
    track_ids.iter().all(|id| haystack.contains_key(id))
}

/// Seeker and progressive block/cluster indexer for a Matroska segment.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentSeeker {
    pub ranges_searched: Ranges,
    pub tracks_seekpoints: TracksSeekpoints,
    pub cluster_positions: ClusterPositions,
    pub clusters: ClusterMap,
}

impl SegmentSeeker {
    /// Creates an empty [`SegmentSeeker`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts `fpos` into the sorted list of known cluster offsets and returns its index.
    pub fn add_cluster_position(&mut self, fpos: Fptr) -> usize {
        let insertion_point = self.cluster_positions.partition_point(|&p| p <= fpos);
        self.cluster_positions.insert(insertion_point, fpos);
        insertion_point
    }

    /// Registers a `KaxCluster` in both `cluster_positions` and `clusters`, and updates
    /// adjacent cluster durations when file byte ranges meet seamlessly.
    pub fn add_cluster(&mut self, p_cluster: &ClusterElement) -> VlcTick {
        let size = if p_cluster.is_finite_size {
            p_cluster
                .end_position
                .saturating_sub(p_cluster.element_position)
        } else {
            INVALID_FPTR
        };

        let cinfo = Cluster {
            fpos: p_cluster.element_position,
            pts: vlc_tick_from_ns(p_cluster.global_timestamp_ns),
            duration: -1,
            size,
        };

        self.add_cluster_position(cinfo.fpos);

        self.clusters.entry(cinfo.pts).or_insert(cinfo);

        let curr_pts = cinfo.pts;
        let curr_fpos = self.clusters[&curr_pts].fpos;

        // If we have two adjacent clusters, update duration where applicable.
        if let Some((_, prev_cluster)) = self.clusters.range_mut(..curr_pts).next_back() {
            if prev_cluster.fpos.checked_add(prev_cluster.size) == Some(curr_fpos) {
                prev_cluster.duration = curr_pts - prev_cluster.pts;
            }
        }

        let next_info = self
            .clusters
            .range((Bound::Excluded(curr_pts), Bound::Unbounded))
            .next()
            .map(|(_, next_c)| (next_c.fpos, next_c.pts));

        if let Some((next_fpos, next_pts)) = next_info {
            if let Some(curr_cluster) = self.clusters.get_mut(&curr_pts) {
                if curr_cluster.fpos.checked_add(curr_cluster.size) == Some(next_fpos) {
                    curr_cluster.duration = next_pts - curr_cluster.pts;
                }
            }
        }

        curr_pts
    }

    /// Inserts or upgrades a [`Seekpoint`] for `track_id`, ordered by `pts`.
    pub fn add_seekpoint(&mut self, track_id: TrackId, sp: Seekpoint) {
        let seekpoints = self.tracks_seekpoints.entry(track_id).or_default();
        let idx = seekpoints.partition_point(|existing| existing.pts < sp.pts);

        if idx < seekpoints.len() && seekpoints[idx].fpos == sp.fpos {
            if sp.trust_level <= seekpoints[idx].trust_level {
                return;
            }
            seekpoints[idx] = sp;
        } else if idx < seekpoints.len() && seekpoints[idx].pts == sp.pts {
            if sp.trust_level <= seekpoints[idx].trust_level {
                return;
            }
            seekpoints[idx] = sp;
        } else {
            seekpoints.insert(idx, sp);
        }
    }

    /// Finds the greatest seekpoint for each track in `filter_tracks` starting at or after
    /// `start_fpos` and not exceeding `end_pts` (falling back to a later `pts` if none qualify).
    pub fn find_greatest_seekpoints_in_range(
        &self,
        start_fpos: Fptr,
        end_pts: VlcTick,
        filter_tracks: &[TrackId],
    ) -> TracksSeekpoint {
        let mut tpoints = TracksSeekpoint::new();

        for (&track_id, seekpoints) in &self.tracks_seekpoints {
            if !filter_tracks.contains(&track_id) {
                continue;
            }

            let sp = self.get_first_seekpoint_around(end_pts, seekpoints, TrustLevel::Trusted);
            if sp.fpos < start_fpos || sp.pts > end_pts {
                continue;
            }

            tpoints.insert(track_id, sp);
        }

        if tpoints.is_empty() {
            // Try a further pts.
            for (&track_id, seekpoints) in &self.tracks_seekpoints {
                if !filter_tracks.contains(&track_id) {
                    continue;
                }

                let sp = self.get_first_seekpoint_around(end_pts, seekpoints, TrustLevel::Trusted);
                if sp.fpos < start_fpos {
                    continue;
                }

                tpoints.insert(track_id, sp);
            }
        }

        tpoints
    }

    /// Returns the first seekpoint at or before `pts` meeting `trust_level`,
    /// or the earliest available seekpoint in `seekpoints` if none precede it.
    pub fn get_first_seekpoint_around(
        &self,
        pts: VlcTick,
        seekpoints: &[Seekpoint],
        trust_level: TrustLevel,
    ) -> Seekpoint {
        let Some(idx_middle) = greatest_lower_bound_idx(seekpoints, |s| s.pts <= pts) else {
            return Seekpoint::default();
        };

        // Rewind to previous seekpoint with appropriate trust.
        for i in (1..=idx_middle).rev() {
            if seekpoints[i].trust_level >= trust_level {
                return seekpoints[i];
            }
        }

        seekpoints[0]
    }

    /// Returns the bounding `(before, after)` seekpoints around `pts` within `seekpoints`.
    pub fn get_seekpoints_around(
        &self,
        pts: VlcTick,
        seekpoints: &[Seekpoint],
    ) -> SeekpointPair {
        let Some(idx_middle) = greatest_lower_bound_idx(seekpoints, |s| s.pts <= pts) else {
            return (Seekpoint::default(), Seekpoint::default());
        };

        if seekpoints[idx_middle].pts > pts {
            // Found nothing low enough; use the first one.
            return (seekpoints[0], Seekpoint::default());
        }

        let after = seekpoints
            .get(idx_middle + 1)
            .copied()
            .unwrap_or_default();

        (seekpoints[idx_middle], after)
    }

    /// Computes the enclosing `(start, end)` seekpoint bounds across `priority_tracks`
    /// and tightens them using any closer known cluster in `clusters`.
    pub fn get_seekpoints_around_tracks(
        &self,
        target_pts: VlcTick,
        priority_tracks: &[TrackId],
    ) -> SeekpointPair {
        let mut points = (Seekpoint::default(), Seekpoint::default());

        if self.tracks_seekpoints.is_empty() {
            return points;
        }

        // Locate the min/max seekpoints across priority_tracks.
        for (i, track_id) in priority_tracks.iter().enumerate() {
            let track_list = self
                .tracks_seekpoints
                .get(track_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let track_points = self.get_seekpoints_around(target_pts, track_list);

            if i == 0 {
                points = track_points;
                continue;
            }

            if track_points.0.trust_level > TrustLevel::Disabled
                && points.0.fpos > track_points.0.fpos
            {
                points.0 = track_points.0;
            }

            if track_points.1.trust_level > TrustLevel::Disabled
                && points.1.fpos < track_points.1.fpos
            {
                points.1 = track_points.1;
            }
        }

        // Check if we have a cluster closer to target_pts than the found cues.
        if let Some((_, cluster)) = self.clusters.range(..target_pts).next_back() {
            if cluster.fpos > points.0.fpos {
                points.0 = Seekpoint::new(cluster.fpos, cluster.pts);

                // Update max point if it fell behind the chosen cluster start.
                if points.1.fpos < points.0.fpos {
                    points.1 = Seekpoint::new(
                        cluster.fpos.saturating_add(cluster.size),
                        cluster.pts.saturating_add(cluster.duration),
                    );
                }
            }
        }

        points
    }

    /// Resolves seekpoints for `filter_tracks` targeting `target_pts`, incrementally
    /// indexing unsearched cluster ranges until all `priority_tracks` are satisfied.
    pub fn get_seekpoints<S: MatroskaSegment>(
        &mut self,
        ms: &mut S,
        target_pts: VlcTick,
        priority_tracks: &[TrackId],
        filter_tracks: &[TrackId],
    ) -> TracksSeekpoint {
        let mut needle_pts = target_pts;

        loop {
            let (start, end) = self.get_seekpoints_around_tracks(needle_pts, priority_tracks);

            if start.fpos == INVALID_FPTR {
                return TracksSeekpoint::new();
            }

            if (end.fpos != INVALID_FPTR || !ms.has_cues())
                && (needle_pts != start.pts || start.trust_level < TrustLevel::Trusted)
            {
                // Do not read the whole (potentially infinite) file to build seek indexes,
                // and do not re-index if we already have the exact trusted seekpoint.
                self.index_range(ms, Range::new(start.fpos, end.fpos), needle_pts);
            }

            let tpoints =
                self.find_greatest_seekpoints_in_range(start.fpos, target_pts, filter_tracks);

            if contains_all_of(&tpoints, priority_tracks) {
                return tpoints;
            }

            // Avoid busy-looping on the same seekpoint.
            let next_needle = start.pts.saturating_sub(1);
            if needle_pts == next_needle {
                return tpoints;
            }

            needle_pts = next_needle;
        }
    }

    /// Indexes all unsearched sub-ranges within `search_area` up to `max_pts`.
    pub fn index_range<S: MatroskaSegment>(
        &mut self,
        ms: &mut S,
        search_area: Range,
        max_pts: VlcTick,
    ) {
        let areas_to_search = self.get_search_areas(search_area.start, search_area.end);
        for area in areas_to_search {
            self.index_unsearched_range(ms, area, max_pts);
        }
    }

    /// Jumps to `search_area.start` and reads blocks up to `search_area.end` (or `max_pts`),
    /// recording keyframe seekpoints and marking the traversed byte range as searched.
    pub fn index_unsearched_range<S: MatroskaSegment>(
        &mut self,
        ms: &mut S,
        mut search_area: Range,
        max_pts: VlcTick,
    ) {
        self.mkv_jump_to(ms, search_area.start);

        search_area.start = ms.file_pointer();
        let mut block_pos = search_area.start;

        while block_pos < search_area.end {
            let Some(block) = ms.block_get() else {
                break;
            };

            block_pos = block.element_position;
            let block_pts = vlc_tick_from_ns(block.global_timestamp_ns);
            let track_id = block.track_num;

            if block.is_valid_track {
                if block.is_key_picture {
                    self.add_seekpoint(track_id, Seekpoint::new(block_pos, block_pts));
                }

                if max_pts < block_pts {
                    break;
                }
            }
        }

        search_area.end = ms.file_pointer();
        self.mark_range_as_searched(search_area);
    }

    /// Inserts `data` into `ranges_searched` and coalesces overlapping or adjacent intervals.
    pub fn mark_range_as_searched(&mut self, data: Range) {
        let idx = self
            .ranges_searched
            .partition_point(|r| r.start <= data.start);
        self.ranges_searched.insert(idx, data);

        let mut merged: Ranges = Vec::with_capacity(self.ranges_searched.len());

        for r in self.ranges_searched.drain(..) {
            if let Some(last_entry) = merged.last_mut() {
                if last_entry.end.saturating_add(1) >= r.start && last_entry.end < r.end {
                    last_entry.end = r.end;
                    continue;
                }

                if r.start >= last_entry.start && r.end <= last_entry.end {
                    last_entry.end = last_entry.end.max(r.end);
                    continue;
                }
            }

            merged.push(r);
        }

        self.ranges_searched = merged;
    }

    /// Computes the sub-ranges of `[start, end)` that have not yet been searched.
    pub fn get_search_areas(&self, start: Fptr, end: Fptr) -> Ranges {
        let mut areas_to_search = Ranges::new();
        let mut needle = Range::new(start, end);

        let mut idx = greatest_lower_bound_idx(&self.ranges_searched, |r| r.start <= needle.start)
            .unwrap_or(self.ranges_searched.len());

        while idx < self.ranges_searched.len() && needle.start < needle.end {
            let r = self.ranges_searched[idx];

            if needle.start < r.start {
                areas_to_search.push(Range::new(needle.start, r.start));
            }

            if needle.start <= r.end {
                needle.start = r.end.saturating_add(1);
            }

            idx += 1;
        }

        needle.start = needle.start.max(start);
        if idx == self.ranges_searched.len() && needle.start < needle.end {
            areas_to_search.push(needle);
        }

        areas_to_search
    }

    /// Seeks the stream and EBML parser to `fpos`, locating and initializing the enclosing
    /// `KaxCluster` and its `KaxClusterTimestamp`.
    pub fn mkv_jump_to<S: MatroskaSegment>(&mut self, ms: &mut S, fpos: Fptr) {
        let mut i_cluster_pos: Fptr = INVALID_FPTR;

        if fpos != INVALID_FPTR {
            if let Some(cluster_idx) =
                greatest_lower_bound_idx(&self.cluster_positions, |&p| p <= fpos)
            {
                let cluster_hint = self.cluster_positions[cluster_idx];
                ms.set_file_pointer(cluster_hint);
                ms.reconstruct_parser();

                loop {
                    ms.set_current_cluster(None);
                    let Some(el) = ms.next_top_level_element() else {
                        ms.log_error("unable to read KaxCluster during seek, giving up");
                        return;
                    };

                    let SegmentElement::Cluster(cluster) = el else {
                        ms.set_current_cluster(None);
                        continue;
                    };

                    i_cluster_pos = cluster.element_position;
                    let is_finite = cluster.is_finite_size;
                    let end_pos = cluster.end_position;
                    ms.set_current_cluster(Some(cluster));

                    self.add_cluster_position(i_cluster_pos);
                    self.mark_range_as_searched(Range::new(i_cluster_pos, ms.file_pointer()));

                    if !is_finite || end_pos >= fpos {
                        break;
                    }
                }
            }
        } else if let Some(cluster) = ms.current_cluster().copied() {
            // Make sure we start reading after the Cluster start.
            ms.set_file_pointer(cluster.data_start);
        }

        assert_eq!(ms.parser_level(), 1);
        ms.parser_down();

        // Read until cluster/timecode to initialize cluster.
        while let Some(el) = ms.next_cluster_child_element() {
            match el {
                ClusterChildElement::Timestamp(tc) => {
                    let timescale = ms.timescale();
                    if let Some(cluster) = ms.current_cluster_mut() {
                        cluster.init_timestamp(tc, timescale);
                        let cluster_copy = *cluster;
                        self.add_cluster(&cluster_copy);
                    }
                    break;
                }
                ClusterChildElement::Crc32 | ClusterChildElement::Other => {}
                ClusterChildElement::Error { element_name } => {
                    ms.log_error(&format!("Error while reading {element_name}"));
                }
            }
        }

        self.mark_range_as_searched(Range::new(i_cluster_pos, ms.file_pointer()));

        // Jump to desired position.
        if fpos != INVALID_FPTR {
            ms.set_file_pointer(fpos);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockSegment {
        cues: bool,
        timescale: u64,
        file_pos: Fptr,
        level: i32,
        cluster: Option<ClusterElement>,
        top_elements: VecDeque<(SegmentElement, Fptr)>,
        child_elements: VecDeque<(ClusterChildElement, Fptr)>,
        blocks: VecDeque<(SegmentBlock, Fptr)>,
        errors: Vec<String>,
    }

    impl Default for MockSegment {
        fn default() -> Self {
            Self {
                cues: false,
                timescale: 1_000_000,
                file_pos: 0,
                level: 1,
                cluster: None,
                top_elements: VecDeque::new(),
                child_elements: VecDeque::new(),
                blocks: VecDeque::new(),
                errors: Vec::new(),
            }
        }
    }

    impl MatroskaSegment for MockSegment {
        fn has_cues(&self) -> bool {
            self.cues
        }
        fn timescale(&self) -> u64 {
            self.timescale
        }
        fn file_pointer(&self) -> Fptr {
            self.file_pos
        }
        fn set_file_pointer(&mut self, pos: Fptr) {
            self.file_pos = pos;
        }
        fn reconstruct_parser(&mut self) {
            self.level = 1;
        }
        fn parser_level(&self) -> i32 {
            self.level
        }
        fn parser_down(&mut self) {
            self.level += 1;
        }
        fn current_cluster(&self) -> Option<&ClusterElement> {
            self.cluster.as_ref()
        }
        fn current_cluster_mut(&mut self) -> Option<&mut ClusterElement> {
            self.cluster.as_mut()
        }
        fn set_current_cluster(&mut self, cluster: Option<ClusterElement>) {
            self.cluster = cluster;
        }
        fn next_top_level_element(&mut self) -> Option<SegmentElement> {
            let (el, next_pos) = self.top_elements.pop_front()?;
            self.file_pos = next_pos;
            Some(el)
        }
        fn next_cluster_child_element(&mut self) -> Option<ClusterChildElement> {
            let (el, next_pos) = self.child_elements.pop_front()?;
            self.file_pos = next_pos;
            Some(el)
        }
        fn block_get(&mut self) -> Option<SegmentBlock> {
            let (blk, next_pos) = self.blocks.pop_front()?;
            self.file_pos = next_pos;
            Some(blk)
        }
        fn log_error(&mut self, message: &str) {
            self.errors.push(message.to_string());
        }
    }

    #[test]
    fn test_add_cluster_duration_and_position_ordering() {
        let mut seeker = SegmentSeeker::new();

        let c2 = ClusterElement {
            element_position: 300,
            data_start: 312,
            end_position: 450,
            is_finite_size: true,
            global_timestamp_ns: 3_500_000_000,
        };
        let c1 = ClusterElement {
            element_position: 100,
            data_start: 112,
            end_position: 300,
            is_finite_size: true,
            global_timestamp_ns: 1_000_000_000,
        };
        let c3 = ClusterElement {
            element_position: 600,
            data_start: 612,
            end_position: 800,
            is_finite_size: false,
            global_timestamp_ns: 5_000_000_000,
        };

        seeker.add_cluster(&c2);
        seeker.add_cluster(&c1);
        seeker.add_cluster(&c3);

        assert_eq!(seeker.cluster_positions, vec![100, 300, 600]);
        assert_eq!(seeker.clusters[&1_000_000].duration, 2_500_000);
        assert_eq!(seeker.clusters[&3_500_000].duration, -1);
        assert_eq!(seeker.clusters[&5_000_000].size, INVALID_FPTR);
    }

    #[test]
    fn test_seekpoint_trust_upgrade_and_lookup() {
        let mut seeker = SegmentSeeker::new();
        seeker.add_seekpoint(1, Seekpoint::with_trust(100, 1_000, TrustLevel::Trusted));
        seeker.add_seekpoint(1, Seekpoint::with_trust(200, 2_000, TrustLevel::Questionable));
        // Lower trust at same fpos must not overwrite Trusted.
        seeker.add_seekpoint(1, Seekpoint::with_trust(100, 1_000, TrustLevel::Questionable));
        // Higher trust at same pts must upgrade Questionable -> Trusted.
        seeker.add_seekpoint(1, Seekpoint::with_trust(300, 3_000, TrustLevel::Questionable));
        seeker.add_seekpoint(1, Seekpoint::with_trust(300, 3_000, TrustLevel::Trusted));

        let sps = &seeker.tracks_seekpoints[&1];
        assert_eq!(sps.len(), 3);
        assert_eq!(sps[0].trust_level, TrustLevel::Trusted);
        assert_eq!(sps[2].trust_level, TrustLevel::Trusted);

        // At pts 2_500, index 1 is Questionable so get_first_seekpoint_around rewinds to 1_000.
        let sp = seeker.get_first_seekpoint_around(2_500, sps, TrustLevel::Trusted);
        assert_eq!(sp.pts, 1_000);

        let (before, after) = seeker.get_seekpoints_around(2_500, sps);
        assert_eq!(before.pts, 2_000);
        assert_eq!(after.pts, 3_000);

        let (first, second) = seeker.get_seekpoints_around(500, sps);
        assert_eq!(first.pts, 1_000);
        assert_eq!(second, Seekpoint::default());
    }

    #[test]
    fn test_mark_range_and_get_search_areas() {
        let mut seeker = SegmentSeeker::new();
        seeker.mark_range_as_searched(Range::new(100, 200));
        seeker.mark_range_as_searched(Range::new(201, 300)); // adjacent: merges to [100, 300]
        seeker.mark_range_as_searched(Range::new(150, 250)); // contained: stays [100, 300]
        seeker.mark_range_as_searched(Range::new(400, 500));

        assert_eq!(
            seeker.ranges_searched,
            vec![Range::new(100, 300), Range::new(400, 500)]
        );

        let areas = seeker.get_search_areas(50, 550);
        assert_eq!(
            areas,
            vec![
                Range::new(50, 100),
                Range::new(301, 400),
                Range::new(501, 550),
            ]
        );

        assert!(seeker.get_search_areas(120, 280).is_empty());
    }

    #[test]
    fn test_get_seekpoints_indexes_blocks_and_jumps() {
        let mut seeker = SegmentSeeker::new();
        seeker.add_cluster_position(100);
        seeker.add_seekpoint(1, Seekpoint::with_trust(100, 0, TrustLevel::Questionable));
        seeker.add_seekpoint(1, Seekpoint::with_trust(500, 5_000_000, TrustLevel::Trusted));
        seeker.add_seekpoint(2, Seekpoint::with_trust(100, 0, TrustLevel::Questionable));

        let cluster = ClusterElement {
            element_position: 100,
            data_start: 112,
            end_position: 500,
            is_finite_size: true,
            global_timestamp_ns: 0,
        };

        let mut ms = MockSegment {
            cues: false,
            timescale: 1_000_000,
            ..Default::default()
        };
        ms.top_elements
            .push_back((SegmentElement::Other, 100));
        ms.top_elements
            .push_back((SegmentElement::Cluster(cluster), 112));
        ms.child_elements
            .push_back((ClusterChildElement::Crc32, 118));
        ms.child_elements
            .push_back((ClusterChildElement::Timestamp(0), 124));
        ms.blocks.push_back((
            SegmentBlock {
                element_position: 124,
                global_timestamp_ns: 1_000_000_000,
                track_num: 1,
                is_key_picture: true,
                is_discardable_picture: false,
                block_duration: 40,
                is_valid_track: true,
            },
            200,
        ));
        ms.blocks.push_back((
            SegmentBlock {
                element_position: 200,
                global_timestamp_ns: 1_500_000_000,
                track_num: 2,
                is_key_picture: true,
                is_discardable_picture: false,
                block_duration: 20,
                is_valid_track: true,
            },
            280,
        ));
        ms.blocks.push_back((
            SegmentBlock {
                element_position: 280,
                global_timestamp_ns: 2_600_000_000,
                track_num: 1,
                is_key_picture: false,
                is_discardable_picture: false,
                block_duration: 40,
                is_valid_track: true,
            },
            340,
        ));

        let result = seeker.get_seekpoints(&mut ms, 2_000_000, &[1, 2], &[1, 2]);
        assert_eq!(result[&1].pts, 1_000_000);
        assert_eq!(result[&1].fpos, 124);
        assert_eq!(result[&2].pts, 1_500_000);
        assert_eq!(result[&2].fpos, 200);
        assert!(ms.errors.is_empty());
    }

    #[test]
    fn test_mkv_jump_to_missing_cluster_logs_error() {
        let mut seeker = SegmentSeeker::new();
        seeker.add_cluster_position(64);
        let mut ms = MockSegment::default();

        seeker.mkv_jump_to(&mut ms, 128);

        assert_eq!(
            ms.errors,
            vec!["unable to read KaxCluster during seek, giving up".to_string()]
        );
    }
}
