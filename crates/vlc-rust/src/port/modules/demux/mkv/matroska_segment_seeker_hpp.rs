//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/matroska_segment_seeker.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mkv/matroska_segment_seeker.hpp`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Authors: Filip Roséen <filip@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later when combined with GPL VLC builds.

use std::collections::BTreeMap;
use std::ops::Bound;

use crate::prelude::*;

/// File byte offset (`SegmentSeeker::fptr_t`).
pub type Fptr = u64;

/// Matroska track identifier (`mkv_track_t::track_id_t`).
pub type TrackId = u32;

/// Ordered list of track identifiers (`SegmentSeeker::track_ids_t`).
pub type TrackIds = Vec<TrackId>;

/// Ordered list of byte ranges (`SegmentSeeker::ranges_t`).
pub type Ranges = Vec<Range>;

/// Ordered list of seekpoints (`SegmentSeeker::seekpoints_t`).
pub type Seekpoints = Vec<Seekpoint>;

/// Sorted list of known cluster file positions (`SegmentSeeker::cluster_positions_t`).
pub type ClusterPositions = Vec<Fptr>;

/// Map from track identifier to a single seekpoint (`SegmentSeeker::tracks_seekpoint_t`).
pub type TracksSeekpoint = BTreeMap<TrackId, Seekpoint>;

/// Map from track identifier to its sorted seekpoint list (`SegmentSeeker::tracks_seekpoints_t`).
pub type TracksSeekpoints = BTreeMap<TrackId, Seekpoints>;

/// Map from cluster PTS to cluster metadata (`SegmentSeeker::cluster_map_t`).
pub type ClusterMap = BTreeMap<VlcTick, Cluster>;

/// Pair of bracketing seekpoints (`SegmentSeeker::seekpoint_pair_t`).
pub type SeekpointPair = (Seekpoint, Seekpoint);

/// Converts a nanosecond Matroska timestamp to `VlcTick` (`VLC_TICK_FROM_NS`).
pub const fn vlc_tick_from_ns(ns: u64) -> VlcTick {
    let ticks = ns / 1_000;
    if ticks > i64::MAX as u64 {
        i64::MAX
    } else {
        ticks as VlcTick
    }
}

/// Half-open byte range `[start, end)` within a Matroska segment (`SegmentSeeker::Range`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Range {
    pub start: Fptr,
    pub end: Fptr,
}

impl Range {
    /// Constructs a new byte range `[start, end)`.
    pub const fn new(start: Fptr, end: Fptr) -> Self {
        Self { start, end }
    }
}

/// Confidence level associated with an indexed seekpoint (`SegmentSeeker::Seekpoint::TrustLevel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(i32)]
pub enum TrustLevel {
    Disabled = -1,
    Questionable = 2,
    Trusted = 3,
}

/// Indexed seekpoint pairing a byte offset, presentation timestamp, and trust level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Seekpoint {
    pub fpos: Fptr,
    pub pts: VlcTick,
    pub trust_level: TrustLevel,
}

impl Seekpoint {
    /// Constructs a seekpoint with an explicit trust level.
    pub const fn new(fpos: Fptr, pts: VlcTick, trust_level: TrustLevel) -> Self {
        Self {
            fpos,
            pts,
            trust_level,
        }
    }

    /// Constructs a `Trusted` seekpoint matching the C++ default parameter.
    pub const fn trusted(fpos: Fptr, pts: VlcTick) -> Self {
        Self::new(fpos, pts, TrustLevel::Trusted)
    }
}

impl Default for Seekpoint {
    fn default() -> Self {
        Self {
            fpos: Fptr::MAX,
            pts: -1,
            trust_level: TrustLevel::Disabled,
        }
    }
}

impl Ord for Seekpoint {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.pts
            .cmp(&other.pts)
            .then_with(|| self.fpos.cmp(&other.fpos))
            .then_with(|| self.trust_level.cmp(&other.trust_level))
    }
}

impl PartialOrd for Seekpoint {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Metadata recorded for a discovered Matroska cluster (`SegmentSeeker::Cluster`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cluster {
    pub fpos: Fptr,
    pub pts: VlcTick,
    pub duration: VlcTick,
    pub size: Fptr,
}

/// Lightweight descriptor mirroring the `KaxCluster` properties consumed by `SegmentSeeker::add_cluster`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClusterDescriptor {
    pub fpos: Fptr,
    pub global_timestamp_ns: u64,
    pub end_pos: Option<Fptr>,
}

impl ClusterDescriptor {
    /// Creates a new cluster descriptor (`end_pos == None` indicates an infinite-size cluster).
    pub const fn new(fpos: Fptr, global_timestamp_ns: u64, end_pos: Option<Fptr>) -> Self {
        Self {
            fpos,
            global_timestamp_ns,
            end_pos,
        }
    }

    /// Returns `true` when the cluster has a finite size (`IsFiniteSize()`).
    pub const fn is_finite(&self) -> bool {
        self.end_pos.is_some()
    }

    /// Returns the byte length of the cluster, or `Fptr::MAX` if unknown/infinite.
    pub const fn size(&self) -> Fptr {
        match self.end_pos {
            Some(end) => end.saturating_sub(self.fpos),
            None => Fptr::MAX,
        }
    }
}

/// Element yielded while scanning forward for a `KaxCluster`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClusterElement {
    Cluster(ClusterDescriptor),
    Other,
}

/// Parsed block summary yielded while indexing an unsearched segment range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedBlock {
    pub fpos: Fptr,
    pub pts: VlcTick,
    pub track_id: TrackId,
    pub is_key_picture: bool,
    pub valid_track: bool,
}

/// Abstract access surface to `matroska_segment_c` used by `SegmentSeeker` during active indexing/jumping.
pub trait MatroskaSegmentAccess {
    /// Whether the segment carries Matroska cues (`ms.b_cues`).
    fn has_cues(&self) -> bool;

    /// Current stream read offset (`ms.es.I_O().getFilePointer()`).
    fn file_pointer(&self) -> Fptr;

    /// Seeks the underlying stream to `pos` (`ms.es.I_O().setFilePointer(pos)`).
    fn set_file_pointer(&mut self, pos: Fptr);

    /// Resets the EBML parser at the current stream position (`ms.ep.reconstruct(...)`).
    fn reconstruct_parser(&mut self);

    /// Reads the next top-level EBML element while locating a cluster (`ms.ep.Get()`).
    fn next_cluster_element(&mut self) -> Option<ClusterElement>;

    /// Returns `true` if `ms.cluster` is currently active.
    fn has_current_cluster(&self) -> bool;

    /// Moves the file pointer to the start of the active cluster's payload (`ms.cluster->GetDataStart()`).
    fn jump_to_current_cluster_data_start(&mut self);

    /// Enters the active cluster element (`ms.ep.Down()`).
    fn parser_down(&mut self);

    /// Reads children inside the active cluster until `KaxClusterTimestamp`, returning its timestamp in nanoseconds.
    fn read_cluster_timestamp_ns(&mut self) -> Option<u64>;

    /// Returns the descriptor of the active cluster after timestamp initialization.
    fn current_cluster_descriptor(&self) -> Option<ClusterDescriptor>;

    /// Reads the next `KaxBlock` / `KaxSimpleBlock` during range indexing (`ms.BlockGet(...)`).
    fn next_block(&mut self) -> Option<IndexedBlock>;
}

/// Greatest-lower-bound index matching `greatest_lower_bound` in `matroska_segment_seeker.cpp`.
///
/// Assumes `slice` is sorted according to `is_le`. Returns `None` only when `slice` is empty;
/// if all elements are greater than the needle, returns `Some(0)`.
fn greatest_lower_bound_index<T, F>(slice: &[T], mut is_le: F) -> Option<usize>
where
    F: FnMut(&T) -> bool,
{
    if slice.is_empty() {
        return None;
    }
    let upper = slice.partition_point(|item| is_le(item));
    Some(upper.saturating_sub(1))
}

/// Matroska segment seekpoint, cluster, and searched-range index (`mkv::SegmentSeeker`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentSeeker {
    pub ranges_searched: Ranges,
    pub tracks_seekpoints: TracksSeekpoints,
    pub cluster_positions: ClusterPositions,
    pub clusters: ClusterMap,
}

impl SegmentSeeker {
    /// Creates an empty `SegmentSeeker`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or upgrades a seekpoint for `track_id`, keeping the list sorted by `pts`.
    pub fn add_seekpoint(&mut self, track_id: TrackId, sp: Seekpoint) {
        let seekpoints = self.tracks_seekpoints.entry(track_id).or_default();
        let idx = seekpoints.partition_point(|existing| existing.pts < sp.pts);

        if idx < seekpoints.len() && (seekpoints[idx].fpos == sp.fpos || seekpoints[idx].pts == sp.pts)
        {
            if sp.trust_level <= seekpoints[idx].trust_level {
                return;
            }
            seekpoints[idx] = sp;
        } else {
            seekpoints.insert(idx, sp);
        }
    }

    /// Returns the seekpoint pair `(before_or_at, after)` bracketing `pts` in `seekpoints`.
    pub fn get_seekpoints_around(&self, pts: VlcTick, seekpoints: &[Seekpoint]) -> SeekpointPair {
        let Some(idx_middle) = greatest_lower_bound_index(seekpoints, |sp| sp.pts <= pts) else {
            return (Seekpoint::default(), Seekpoint::default());
        };

        if seekpoints[idx_middle].pts > pts {
            return (seekpoints[0], Seekpoint::default());
        }

        let after = seekpoints
            .get(idx_middle + 1)
            .copied()
            .unwrap_or_default();
        (seekpoints[idx_middle], after)
    }

    /// Returns the first seekpoint at or before `pts` whose trust level is at least `trust_level`.
    pub fn get_first_seekpoint_around(
        &self,
        pts: VlcTick,
        seekpoints: &[Seekpoint],
        trust_level: TrustLevel,
    ) -> Seekpoint {
        let Some(idx_middle) = greatest_lower_bound_index(seekpoints, |sp| sp.pts <= pts) else {
            return Seekpoint::default();
        };

        for idx in (1..=idx_middle).rev() {
            if seekpoints[idx].trust_level >= trust_level {
                return seekpoints[idx];
            }
        }

        seekpoints[0]
    }

    /// Computes the combined bracketing seekpoint pair across `priority_tracks` and known clusters.
    pub fn get_seekpoints_around_tracks(
        &self,
        target_pts: VlcTick,
        priority_tracks: &[TrackId],
    ) -> SeekpointPair {
        let mut points = (Seekpoint::default(), Seekpoint::default());

        if self.tracks_seekpoints.is_empty() {
            return points;
        }

        for (idx, track_id) in priority_tracks.iter().enumerate() {
            let track_seekpoints = self
                .tracks_seekpoints
                .get(track_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let track_points = self.get_seekpoints_around(target_pts, track_seekpoints);

            if idx == 0 {
                points = track_points;
                continue;
            }

            if track_points.0.trust_level > TrustLevel::Disabled && points.0.fpos > track_points.0.fpos
            {
                points.0 = track_points.0;
            }

            if track_points.1.trust_level > TrustLevel::Disabled && points.1.fpos < track_points.1.fpos
            {
                points.1 = track_points.1;
            }
        }

        // Check if we have a cluster closer to `target_pts` than the discovered cue seekpoints.
        if let Some((_, cluster)) = self.clusters.range(..target_pts).next_back() {
            if cluster.fpos > points.0.fpos {
                points.0 = Seekpoint::trusted(cluster.fpos, cluster.pts);

                if points.1.fpos < points.0.fpos {
                    points.1 = Seekpoint::trusted(
                        cluster.fpos.saturating_add(cluster.size),
                        cluster.pts.saturating_add(cluster.duration),
                    );
                }
            }
        }

        points
    }

    /// Finds the greatest trusted seekpoint per filtered track within `[start_fpos, end_pts]`.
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

    /// Resolves seekpoints for all `filter_tracks`, indexing unsearched ranges as needed until `priority_tracks` are satisfied.
    pub fn get_seekpoints<S: MatroskaSegmentAccess>(
        &mut self,
        ms: &mut S,
        target_pts: VlcTick,
        priority_tracks: &[TrackId],
        filter_tracks: &[TrackId],
    ) -> TracksSeekpoint {
        let mut needle_pts = target_pts;

        loop {
            let (start, end) = self.get_seekpoints_around_tracks(needle_pts, priority_tracks);

            if start.fpos == Fptr::MAX {
                return TracksSeekpoint::new();
            }

            if (end.fpos != Fptr::MAX || !ms.has_cues())
                && (needle_pts != start.pts || start.trust_level < TrustLevel::Trusted)
            {
                self.index_range(ms, Range::new(start.fpos, end.fpos), needle_pts);
            }

            let tpoints =
                self.find_greatest_seekpoints_in_range(start.fpos, target_pts, filter_tracks);

            if priority_tracks.iter().all(|id| tpoints.contains_key(id)) {
                return tpoints;
            }

            let next_needle = start.pts.saturating_sub(1);
            if needle_pts == next_needle {
                return tpoints;
            }

            needle_pts = next_needle;
        }
    }

    /// Inserts `pos` into `cluster_positions` maintaining sorted order and returns the insertion index.
    pub fn add_cluster_position(&mut self, pos: Fptr) -> usize {
        let insertion_point = self.cluster_positions.partition_point(|&existing| existing <= pos);
        self.cluster_positions.insert(insertion_point, pos);
        insertion_point
    }

    /// Registers a cluster descriptor and backfills adjacent cluster durations when contiguous in file position.
    pub fn add_cluster(&mut self, cluster: ClusterDescriptor) -> VlcTick {
        let cinfo = Cluster {
            fpos: cluster.fpos,
            pts: vlc_tick_from_ns(cluster.global_timestamp_ns),
            duration: -1,
            size: cluster.size(),
        };

        self.add_cluster_position(cinfo.fpos);
        self.clusters.entry(cinfo.pts).or_insert(cinfo);

        let prev_key = self
            .clusters
            .range(..cinfo.pts)
            .next_back()
            .map(|(&k, _)| k);
        let next_key = self
            .clusters
            .range((Bound::Excluded(cinfo.pts), Bound::Unbounded))
            .next()
            .map(|(&k, _)| k);

        if let Some(pk) = prev_key {
            let cur = self.clusters[&cinfo.pts];
            if let Some(prev) = self.clusters.get_mut(&pk) {
                if prev.fpos.saturating_add(prev.size) == cur.fpos {
                    prev.duration = cur.pts - prev.pts;
                }
            }
        }

        if let Some(nk) = next_key {
            let next = self.clusters[&nk];
            if let Some(cur) = self.clusters.get_mut(&cinfo.pts) {
                if cur.fpos.saturating_add(cur.size) == next.fpos {
                    cur.duration = next.pts - cur.pts;
                }
            }
        }

        cinfo.pts
    }

    /// Jumps to `fpos` using indexed cluster positions, initializing the enclosing cluster and marking searched ranges.
    pub fn mkv_jump_to<S: MatroskaSegmentAccess>(&mut self, ms: &mut S, fpos: Fptr) {
        let mut i_cluster_pos: Fptr = Fptr::MAX;

        if fpos != Fptr::MAX {
            if let Some(cluster_idx) =
                greatest_lower_bound_index(&self.cluster_positions, |&pos| pos <= fpos)
            {
                let start_cluster_pos = self.cluster_positions[cluster_idx];
                ms.set_file_pointer(start_cluster_pos);
                ms.reconstruct_parser();

                loop {
                    let Some(el) = ms.next_cluster_element() else {
                        return;
                    };

                    let ClusterElement::Cluster(info) = el else {
                        continue;
                    };

                    i_cluster_pos = info.fpos;
                    self.add_cluster_position(i_cluster_pos);
                    self.mark_range_as_searched(Range::new(i_cluster_pos, ms.file_pointer()));

                    if !info.is_finite() || info.end_pos.unwrap_or(Fptr::MAX) >= fpos {
                        break;
                    }
                }
            }
        } else if ms.has_current_cluster() {
            ms.jump_to_current_cluster_data_start();
        }

        ms.parser_down();

        if ms.read_cluster_timestamp_ns().is_some() {
            if let Some(desc) = ms.current_cluster_descriptor() {
                self.add_cluster(desc);
            }
        }

        if i_cluster_pos != Fptr::MAX {
            self.mark_range_as_searched(Range::new(i_cluster_pos, ms.file_pointer()));
        }

        if fpos != Fptr::MAX {
            ms.set_file_pointer(fpos);
        }
    }

    /// Indexes all unsearched sub-ranges within `search_area` up to `max_pts`.
    pub fn index_range<S: MatroskaSegmentAccess>(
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

    /// Scans blocks in an unsearched `search_area` up to `max_pts` and records keyframe seekpoints.
    pub fn index_unsearched_range<S: MatroskaSegmentAccess>(
        &mut self,
        ms: &mut S,
        mut search_area: Range,
        max_pts: VlcTick,
    ) {
        self.mkv_jump_to(ms, search_area.start);
        search_area.start = ms.file_pointer();

        let mut block_pos = search_area.start;
        while block_pos < search_area.end {
            let Some(block) = ms.next_block() else {
                break;
            };

            block_pos = block.fpos;

            if block.valid_track {
                if block.is_key_picture {
                    self.add_seekpoint(block.track_id, Seekpoint::trusted(block.fpos, block.pts));
                }

                if max_pts < block.pts {
                    break;
                }
            }
        }

        search_area.end = ms.file_pointer();
        self.mark_range_as_searched(search_area);
    }

    /// Records `data` as searched and merges adjacent or overlapping intervals in `ranges_searched`.
    pub fn mark_range_as_searched(&mut self, data: Range) {
        let idx = self
            .ranges_searched
            .partition_point(|existing| existing.start <= data.start);
        self.ranges_searched.insert(idx, data);

        let mut merged = Ranges::with_capacity(self.ranges_searched.len());
        for range in &self.ranges_searched {
            if let Some(last_entry) = merged.last_mut() {
                if last_entry.end.saturating_add(1) >= range.start && last_entry.end < range.end {
                    last_entry.end = range.end;
                    continue;
                }

                if range.start >= last_entry.start && range.end <= last_entry.end {
                    last_entry.end = last_entry.end.max(range.end);
                    continue;
                }
            }

            merged.push(*range);
        }

        self.ranges_searched = merged;
    }

    /// Returns the list of unsearched sub-ranges covering `[start, end)`.
    pub fn get_search_areas(&self, start: Fptr, end: Fptr) -> Ranges {
        let mut areas_to_search = Ranges::new();
        let mut needle = Range::new(start, end);

        let mut idx = greatest_lower_bound_index(&self.ranges_searched, |r| r.start <= needle.start)
            .unwrap_or(0);

        while idx < self.ranges_searched.len() && needle.start < needle.end {
            let searched = self.ranges_searched[idx];

            if needle.start < searched.start {
                areas_to_search.push(Range::new(needle.start, searched.start));
            }

            if needle.start <= searched.end {
                needle.start = searched.end.saturating_add(1);
            }

            idx += 1;
        }

        needle.start = needle.start.max(start);
        if idx == self.ranges_searched.len() && needle.start < needle.end {
            areas_to_search.push(needle);
        }

        areas_to_search
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seekpoint_add_and_lookup() {
        let mut seeker = SegmentSeeker::new();

        seeker.add_seekpoint(1, Seekpoint::new(200, 2_000_000, TrustLevel::Questionable));
        seeker.add_seekpoint(1, Seekpoint::new(100, 1_000_000, TrustLevel::Trusted));
        seeker.add_seekpoint(1, Seekpoint::new(300, 3_000_000, TrustLevel::Trusted));

        // Lower or equal trust level at same fpos does not overwrite.
        seeker.add_seekpoint(1, Seekpoint::new(200, 2_000_000, TrustLevel::Disabled));
        assert_eq!(seeker.tracks_seekpoints[&1][1].trust_level, TrustLevel::Questionable);

        // Higher trust level upgrades existing seekpoint.
        seeker.add_seekpoint(1, Seekpoint::new(200, 2_000_000, TrustLevel::Trusted));
        assert_eq!(seeker.tracks_seekpoints[&1][1].trust_level, TrustLevel::Trusted);

        let sp_list = &seeker.tracks_seekpoints[&1];
        let (before, after) = seeker.get_seekpoints_around(2_500_000, sp_list);
        assert_eq!(before.fpos, 200);
        assert_eq!(after.fpos, 300);

        // Below earliest returns first element and disabled upper bound.
        let (first, none) = seeker.get_seekpoints_around(500_000, sp_list);
        assert_eq!(first.fpos, 100);
        assert_eq!(none.trust_level, TrustLevel::Disabled);

        // First trusted seekpoint skips questionable ones when walking backward.
        seeker.add_seekpoint(2, Seekpoint::new(100, 1_000_000, TrustLevel::Trusted));
        seeker.add_seekpoint(2, Seekpoint::new(200, 2_000_000, TrustLevel::Questionable));
        let found = seeker.get_first_seekpoint_around(
            2_500_000,
            &seeker.tracks_seekpoints[&2],
            TrustLevel::Trusted,
        );
        assert_eq!(found.fpos, 100);
    }

    #[test]
    fn test_range_merging_and_search_areas() {
        let mut seeker = SegmentSeeker::new();

        seeker.mark_range_as_searched(Range::new(100, 150));
        seeker.mark_range_as_searched(Range::new(200, 250));
        seeker.mark_range_as_searched(Range::new(151, 199)); // Bridges [100, 150] and [200, 250]
        seeker.mark_range_as_searched(Range::new(120, 180)); // Fully contained

        assert_eq!(seeker.ranges_searched, vec![Range::new(100, 250)]);

        let areas = seeker.get_search_areas(50, 300);
        assert_eq!(areas, vec![Range::new(50, 100), Range::new(251, 300)]);
        assert!(seeker.get_search_areas(110, 240).is_empty());
    }

    #[test]
    fn test_cluster_duration_backfill_and_track_bounds() {
        let mut seeker = SegmentSeeker::new();

        let pts0 = seeker.add_cluster(ClusterDescriptor::new(1000, 1_000_000_000, Some(1500)));
        let pts1 = seeker.add_cluster(ClusterDescriptor::new(1500, 2_500_000_000, Some(2200)));
        let pts2 = seeker.add_cluster(ClusterDescriptor::new(3000, 4_000_000_000, None));

        assert_eq!(seeker.cluster_positions, vec![1000, 1500, 3000]);
        assert_eq!(seeker.clusters[&pts0].duration, 1_500_000);
        assert_eq!(seeker.clusters[&pts1].duration, -1); // Non-contiguous gap to 3000
        assert_eq!(seeker.clusters[&pts2].size, Fptr::MAX);

        seeker.add_seekpoint(1, Seekpoint::trusted(900, 900_000));
        seeker.add_seekpoint(1, Seekpoint::trusted(4000, 5_000_000));

        // Cluster at fpos=1500, pts=2_500_000 is closer to target=2_700_000 than cue at fpos=900.
        let (start, end) = seeker.get_seekpoints_around_tracks(2_700_000, &[1]);
        assert_eq!(start.fpos, 1500);
        assert_eq!(start.pts, 2_500_000);
        assert_eq!(end.fpos, 4000);
    }

    struct MockSegment {
        cues: bool,
        fpos: Fptr,
        clusters: Vec<ClusterDescriptor>,
        cluster_idx: usize,
        active_cluster: Option<ClusterDescriptor>,
        blocks: Vec<IndexedBlock>,
        block_idx: usize,
    }

    impl MatroskaSegmentAccess for MockSegment {
        fn has_cues(&self) -> bool {
            self.cues
        }

        fn file_pointer(&self) -> Fptr {
            self.fpos
        }

        fn set_file_pointer(&mut self, pos: Fptr) {
            self.fpos = pos;
            self.block_idx = self
                .blocks
                .partition_point(|b| b.fpos < pos);
        }

        fn reconstruct_parser(&mut self) {
            self.cluster_idx = self
                .clusters
                .partition_point(|c| c.fpos < self.fpos);
        }

        fn next_cluster_element(&mut self) -> Option<ClusterElement> {
            let c = *self.clusters.get(self.cluster_idx)?;
            self.cluster_idx += 1;
            self.active_cluster = Some(c);
            self.fpos = c.fpos + 16;
            Some(ClusterElement::Cluster(c))
        }

        fn has_current_cluster(&self) -> bool {
            self.active_cluster.is_some()
        }

        fn jump_to_current_cluster_data_start(&mut self) {
            if let Some(c) = self.active_cluster {
                self.fpos = c.fpos + 12;
            }
        }

        fn parser_down(&mut self) {}

        fn read_cluster_timestamp_ns(&mut self) -> Option<u64> {
            let c = self.active_cluster?;
            self.fpos = c.fpos + 24;
            Some(c.global_timestamp_ns)
        }

        fn current_cluster_descriptor(&self) -> Option<ClusterDescriptor> {
            self.active_cluster
        }

        fn next_block(&mut self) -> Option<IndexedBlock> {
            let b = *self.blocks.get(self.block_idx)?;
            self.block_idx += 1;
            self.fpos = b.fpos + 32;
            Some(b)
        }
    }

    #[test]
    fn test_get_seekpoints_indexes_unsearched_range() {
        let mut seeker = SegmentSeeker::new();
        seeker.add_cluster_position(100);
        // Questionable cue at cluster start forces indexing when seeking to 1_500_000.
        seeker.add_seekpoint(1, Seekpoint::new(100, 1_000_000, TrustLevel::Questionable));
        seeker.add_seekpoint(1, Seekpoint::new(500, 3_000_000, TrustLevel::Trusted));

        let mut seg = MockSegment {
            cues: true,
            fpos: 0,
            clusters: vec![ClusterDescriptor::new(100, 1_000_000_000, Some(500))],
            cluster_idx: 0,
            active_cluster: None,
            blocks: vec![
                IndexedBlock {
                    fpos: 130,
                    pts: 1_100_000,
                    track_id: 1,
                    is_key_picture: true,
                    valid_track: true,
                },
                IndexedBlock {
                    fpos: 200,
                    pts: 1_400_000,
                    track_id: 1,
                    is_key_picture: true,
                    valid_track: true,
                },
                IndexedBlock {
                    fpos: 280,
                    pts: 1_700_000,
                    track_id: 1,
                    is_key_picture: true,
                    valid_track: true,
                },
            ],
            block_idx: 0,
        };

        let result = seeker.get_seekpoints(&mut seg, 1_500_000, &[1], &[1]);
        assert_eq!(result.get(&1).map(|sp| (sp.fpos, sp.pts)), Some((200, 1_400_000)));
        assert!(!seeker.ranges_searched.is_empty());
    }
}
