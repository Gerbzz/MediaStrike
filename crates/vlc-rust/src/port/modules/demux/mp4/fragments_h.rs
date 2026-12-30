//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/fragments.h` (MP4 fragments index).
//!
//! Upstream provenance: `modules/demux/mp4/fragments.h` (and its inline/companion
//! index operations in `modules/demux/mp4/fragments.c`),
//! Copyright (C) 2001-2015 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::fmt::Write as _;

use crate::prelude::*;

/// Movie/track scaled time alias (`stime_t` from `modules/demux/mp4/libmp4.h`).
pub type stime_t = i64;

/// Index of MP4 `moof` fragments mapping byte offsets to per-track movie-scaled start times.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct mp4_fragments_index_t {
    /// Byte offsets of each indexed `moof` fragment (`pi_pos`, length `i_entries`).
    pub pi_pos: Vec<u64>,
    /// Movie-scaled start timestamps per fragment and track (`p_times`, length `i_entries * i_tracks`).
    pub p_times: Vec<stime_t>,
    /// Number of fragment entries (`i_entries`).
    pub i_entries: u32,
    /// Movie-scaled end time / total duration across indexed fragments (`i_last_time`).
    pub i_last_time: stime_t,
    /// Number of tracks per fragment entry (`i_tracks`).
    pub i_tracks: u32,
}

impl mp4_fragments_index_t {
    /// Allocates a zero-initialized fragments index for `i_tracks` tracks and `i_num` entries.
    ///
    /// Returns `None` if `i_tracks == 0`, `i_num == 0`, or `i_tracks * i_num` overflows `usize`.
    pub fn new(i_tracks: u32, i_num: u32) -> Option<Self> {
        MP4_Fragments_Index_New(i_tracks, i_num)
    }

    /// Returns the movie-scaled start time for `i_track_index` at the first fragment
    /// whose offset is `>= i_moof_pos`, or `0` if none matches or the track index is invalid.
    pub fn track_start_time(&self, i_track_index: u32, i_moof_pos: u64) -> stime_t {
        MP4_Fragment_Index_GetTrackStartTime(self, i_track_index, i_moof_pos)
    }

    /// Returns the total movie-scaled duration recorded in `i_last_time`.
    pub fn tracks_duration(&self) -> stime_t {
        MP4_Fragment_Index_GetTracksDuration(self)
    }

    /// Looks up the fragment containing `*pi_time` for `i_track_index`.
    ///
    /// On success, updates `pi_time` to that fragment's start time and `pi_pos` to its
    /// byte offset, returning `true`. Returns `false` if `*pi_time >= self.i_last_time`,
    /// the index is empty, or `i_track_index >= self.i_tracks`.
    pub fn lookup(&self, pi_time: &mut stime_t, pi_pos: &mut u64, i_track_index: u32) -> bool {
        MP4_Fragments_Index_Lookup(self, pi_time, pi_pos, i_track_index)
    }

    /// Formats diagnostic dump lines matching `MP4_Fragments_Index_Dump` (`MP4_VERBOSE`).
    pub fn dump_lines(&self, i_movie_timescale: u32) -> Vec<String> {
        MP4_Fragments_Index_Dump(self, i_movie_timescale)
    }
}

/// Releases an optional `mp4_fragments_index_t` (`MP4_Fragments_Index_Delete`).
pub fn MP4_Fragments_Index_Delete(_p_index: Option<mp4_fragments_index_t>) {}

/// Allocates a new `mp4_fragments_index_t` (`MP4_Fragments_Index_New`).
pub fn MP4_Fragments_Index_New(i_tracks: u32, i_num: u32) -> Option<mp4_fragments_index_t> {
    if i_tracks == 0 || i_num == 0 {
        return None;
    }
    let tracks = i_tracks as usize;
    let num = i_num as usize;
    let total_times = num.checked_mul(tracks)?;
    let total_bytes = total_times.checked_mul(std::mem::size_of::<stime_t>())?;
    if total_bytes > isize::MAX as usize {
        return None;
    }

    let mut pi_pos = Vec::new();
    pi_pos.try_reserve_exact(num).ok()?;
    pi_pos.resize(num, 0);

    let mut p_times = Vec::new();
    p_times.try_reserve_exact(total_times).ok()?;
    p_times.resize(total_times, 0);

    Some(mp4_fragments_index_t {
        pi_pos,
        p_times,
        i_entries: i_num,
        i_last_time: 0,
        i_tracks,
    })
}

/// Returns the start time of `i_track_index` at the first fragment with `pi_pos[i] >= i_moof_pos`
/// (`MP4_Fragment_Index_GetTrackStartTime`).
pub fn MP4_Fragment_Index_GetTrackStartTime(
    p_index: &mp4_fragments_index_t,
    i_track_index: u32,
    i_moof_pos: u64,
) -> stime_t {
    if i_track_index >= p_index.i_tracks {
        return 0;
    }
    let entries = p_index.i_entries as usize;
    let tracks = p_index.i_tracks as usize;
    let track = i_track_index as usize;
    let usable_entries = entries.min(p_index.pi_pos.len());

    for i in 0..usable_entries {
        if p_index.pi_pos[i] >= i_moof_pos {
            if let Some(idx) = i.checked_mul(tracks).and_then(|base| base.checked_add(track)) {
                if let Some(&time) = p_index.p_times.get(idx) {
                    return time;
                }
            }
            return 0;
        }
    }
    0
}

/// Returns the movie-scaled tracks duration (`MP4_Fragment_Index_GetTracksDuration`).
pub fn MP4_Fragment_Index_GetTracksDuration(p_index: &mp4_fragments_index_t) -> stime_t {
    p_index.i_last_time
}

/// Finds the fragment corresponding to `*pi_time` on `i_track_index` (`MP4_Fragments_Index_Lookup`).
pub fn MP4_Fragments_Index_Lookup(
    p_index: &mp4_fragments_index_t,
    pi_time: &mut stime_t,
    pi_pos: &mut u64,
    i_track_index: u32,
) -> bool {
    if *pi_time >= p_index.i_last_time || p_index.i_entries < 1 || i_track_index >= p_index.i_tracks
    {
        return false;
    }

    let entries = p_index.i_entries as usize;
    let tracks = p_index.i_tracks as usize;
    let track = i_track_index as usize;

    let Some(required_times) = entries.checked_mul(tracks) else {
        return false;
    };
    if p_index.pi_pos.len() < entries || p_index.p_times.len() < required_times {
        return false;
    }

    for i in 1..entries {
        let cur_idx = i * tracks + track;
        if p_index.p_times[cur_idx] > *pi_time {
            *pi_time = p_index.p_times[(i - 1) * tracks + track];
            *pi_pos = p_index.pi_pos[i - 1];
            return true;
        }
    }

    *pi_time = p_index.p_times[(entries - 1) * tracks];
    *pi_pos = p_index.pi_pos[entries - 1];
    true
}

/// Converts a movie-scaled timestamp (`stime_t`) to milliseconds without intermediate 64-bit overflow.
pub fn movietime_to_ms(time: stime_t, i_movie_timescale: u32) -> i64 {
    if i_movie_timescale == 0 {
        return 0;
    }
    if i_movie_timescale == 1000 {
        return time;
    }
    let scale = i64::from(i_movie_timescale);
    if let Some(scaled) = time.checked_mul(1000) {
        return scaled / scale;
    }

    let q = time / scale;
    let r = time % scale;
    q.saturating_mul(1000).saturating_add(r * 1000 / scale)
}

/// Formats per-fragment debug dump lines (`MP4_Fragments_Index_Dump` under `MP4_VERBOSE`).
pub fn MP4_Fragments_Index_Dump(
    p_index: &mp4_fragments_index_t,
    i_movie_timescale: u32,
) -> Vec<String> {
    let entries = p_index.i_entries as usize;
    let tracks = p_index.i_tracks as usize;
    let Some(required_times) = entries.checked_mul(tracks) else {
        return Vec::new();
    };
    if p_index.pi_pos.len() < entries || p_index.p_times.len() < required_times {
        return Vec::new();
    }

    let mut lines = Vec::with_capacity(entries);
    for i in 0..entries {
        let i_end = if i + 1 == entries {
            p_index.i_last_time
        } else {
            p_index.p_times[(i + 1) * tracks]
        };

        let mut starts = String::new();
        for j in 0..tracks {
            let ms = movietime_to_ms(p_index.p_times[i * tracks + j], i_movie_timescale);
            let _ = write!(starts, " [{j}]{ms}ms ");
        }

        let end_ms = movietime_to_ms(i_end, i_movie_timescale);
        lines.push(format!(
            "fragment offset @{} {}ms, start {}",
            p_index.pi_pos[i], end_ms, starts
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_delete_validation() {
        assert!(MP4_Fragments_Index_New(0, 4).is_none());
        assert!(MP4_Fragments_Index_New(2, 0).is_none());
        assert!(MP4_Fragments_Index_New(u32::MAX, u32::MAX).is_none());

        let idx = MP4_Fragments_Index_New(2, 3).expect("valid index allocation");
        assert_eq!(idx.i_tracks, 2);
        assert_eq!(idx.i_entries, 3);
        assert_eq!(idx.pi_pos.len(), 3);
        assert_eq!(idx.p_times.len(), 6);
        assert_eq!(MP4_Fragment_Index_GetTracksDuration(&idx), 0);
        MP4_Fragments_Index_Delete(Some(idx));
        MP4_Fragments_Index_Delete(None);
    }

    #[test]
    fn lookup_and_track_start_time() {
        let mut idx = MP4_Fragments_Index_New(2, 3).unwrap();
        idx.pi_pos = vec![1024, 4096, 8192];
        idx.p_times = vec![
            0, 10, // frag 0: track 0 = 0, track 1 = 10
            1000, 1010, // frag 1
            2000, 2010, // frag 2
        ];
        idx.i_last_time = 3000;

        assert_eq!(MP4_Fragment_Index_GetTracksDuration(&idx), 3000);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 1, 2000), 1010);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 0, 9999), 0);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 5, 1024), 0);

        let mut time = 1500;
        let mut pos = 0;
        assert!(MP4_Fragments_Index_Lookup(&idx, &mut time, &mut pos, 0));
        assert_eq!(time, 1000);
        assert_eq!(pos, 4096);

        let mut tail_time = 2500;
        let mut tail_pos = 0;
        assert!(MP4_Fragments_Index_Lookup(&idx, &mut tail_time, &mut tail_pos, 1));
        assert_eq!(tail_time, 2000);
        assert_eq!(tail_pos, 8192);

        let mut out_of_range = 3000;
        assert!(!MP4_Fragments_Index_Lookup(&idx, &mut out_of_range, &mut pos, 0));
        assert!(!MP4_Fragments_Index_Lookup(&idx, &mut time, &mut pos, 2));
    }

    #[test]
    fn movietime_overflow_and_dump() {
        assert_eq!(movietime_to_ms(1234, 1000), 1234);
        assert_eq!(movietime_to_ms(90_000, 90_000), 1000);
        assert_eq!(movietime_to_ms(100, 0), 0);

        // Large timestamp exceeding i64::MAX / 1000 should not overflow.
        let large_time = (i64::MAX / 1000) + 500;
        let expected = (large_time / 90_000) * 1000 + ((large_time % 90_000) * 1000) / 90_000;
        assert_eq!(movietime_to_ms(large_time, 90_000), expected);

        let mut idx = MP4_Fragments_Index_New(1, 2).unwrap();
        idx.pi_pos = vec![512, 2048];
        idx.p_times = vec![0, 90_000];
        idx.i_last_time = 180_000;

        let lines = MP4_Fragments_Index_Dump(&idx, 90_000);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("fragment offset @512 1000ms"));
        assert!(lines[0].contains("[0]0ms"));
        assert!(lines[1].contains("fragment offset @2048 2000ms"));
        assert!(lines[1].contains("[0]1000ms"));
    }
}
