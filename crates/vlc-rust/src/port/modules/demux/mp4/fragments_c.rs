//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/fragments.c` (and `fragments.h`).
//!
//! Copyright (C) 2001-2015 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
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

use crate::prelude::*;

/// Alias for movie-scaled MP4 time (`stime_t` in `libmp4.h`).
pub type Stime = i64;

/// Index of MP4 movie fragments (`moof` offsets and per-track movie-scaled timestamps).
///
/// Mirrors `mp4_fragments_index_t` from `modules/demux/mp4/fragments.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4FragmentsIndex {
    /// Byte offsets of each `moof` fragment in the stream (`i_entries` elements).
    pub pi_pos: Vec<u64>,
    /// Movie-scaled start times laid out in row-major `[entry * i_tracks + track]` order.
    pub p_times: Vec<Stime>,
    /// Number of indexed fragment entries.
    pub i_entries: usize,
    /// Movie-scaled end time / total duration across indexed fragments.
    pub i_last_time: Stime,
    /// Number of tracks per fragment entry.
    pub i_tracks: usize,
}

impl Mp4FragmentsIndex {
    /// Allocates a zero-initialized fragment index for `i_tracks` tracks and `i_num` entries.
    ///
    /// Returns `None` if `i_tracks == 0`, `i_num == 0`, `i_num * i_tracks` overflows,
    /// or allocation fails (mirroring `MP4_Fragments_Index_New`).
    pub fn new(i_tracks: usize, i_num: usize) -> Option<Self> {
        Self::try_new(i_tracks, i_num).ok()
    }

    /// Fallible constructor returning a structured `VlcError` on invalid arguments or OOM.
    pub fn try_new(i_tracks: usize, i_num: usize) -> VlcResult<Self> {
        if i_tracks == 0 || i_num == 0 {
            return Err(VlcError::InvalidArg(
                "i_tracks and i_num must both be non-zero".to_string(),
            ));
        }
        let total_times = i_num.checked_mul(i_tracks).ok_or(VlcError::NoMem)?;

        let mut p_times = Vec::new();
        p_times
            .try_reserve_exact(total_times)
            .map_err(|_| VlcError::NoMem)?;
        p_times.resize(total_times, 0);

        let mut pi_pos = Vec::new();
        pi_pos
            .try_reserve_exact(i_num)
            .map_err(|_| VlcError::NoMem)?;
        pi_pos.resize(i_num, 0);

        Ok(Self {
            pi_pos,
            p_times,
            i_entries: i_num,
            i_last_time: 0,
            i_tracks,
        })
    }

    /// Returns the movie-scaled start time for `i_track_index` at the first fragment
    /// whose byte position is `>= i_moof_pos`, or `0` if none matches.
    pub fn get_track_start_time(&self, i_track_index: usize, i_moof_pos: u64) -> Stime {
        if i_track_index >= self.i_tracks {
            return 0;
        }
        for i in 0..self.i_entries {
            if let Some(&pos) = self.pi_pos.get(i) {
                if pos >= i_moof_pos {
                    return i
                        .checked_mul(self.i_tracks)
                        .and_then(|base| base.checked_add(i_track_index))
                        .and_then(|idx| self.p_times.get(idx))
                        .copied()
                        .unwrap_or(0);
                }
            }
        }
        0
    }

    /// Returns the total movie-scaled duration (`i_last_time`) of the indexed fragments.
    pub fn get_tracks_duration(&self) -> Stime {
        self.i_last_time
    }

    /// Looks up the fragment containing `*pi_time` for `i_track_index`.
    ///
    /// On success, updates `*pi_time` and `*pi_pos` to the matching fragment's start time
    /// and byte offset and returns `true`. Returns `false` if `*pi_time >= i_last_time`,
    /// the index is empty, or `i_track_index >= i_tracks`.
    pub fn lookup(&self, pi_time: &mut Stime, pi_pos: &mut u64, i_track_index: usize) -> bool {
        if *pi_time >= self.i_last_time || self.i_entries < 1 || i_track_index >= self.i_tracks {
            return false;
        }

        for i in 1..self.i_entries {
            let cur_idx = match i
                .checked_mul(self.i_tracks)
                .and_then(|base| base.checked_add(i_track_index))
            {
                Some(idx) => idx,
                None => return false,
            };
            let Some(&cur_time) = self.p_times.get(cur_idx) else {
                return false;
            };
            if cur_time > *pi_time {
                let prev_idx = (i - 1) * self.i_tracks + i_track_index;
                if let (Some(&t), Some(&p)) = (self.p_times.get(prev_idx), self.pi_pos.get(i - 1)) {
                    *pi_time = t;
                    *pi_pos = p;
                    return true;
                }
                return false;
            }
        }

        let last_entry = self.i_entries - 1;
        let last_base = match last_entry.checked_mul(self.i_tracks) {
            Some(idx) => idx,
            None => return false,
        };
        if let (Some(&t), Some(&p)) = (self.p_times.get(last_base), self.pi_pos.get(last_entry)) {
            *pi_time = t;
            *pi_pos = p;
            return true;
        }
        false
    }

    /// Formats per-fragment debug lines equivalent to `MP4_Fragments_Index_Dump`.
    pub fn dump_lines(&self, i_movie_timescale: u32) -> Vec<String> {
        let mut lines = Vec::with_capacity(self.i_entries);
        for i in 0..self.i_entries {
            let i_end = if i + 1 == self.i_entries {
                self.i_last_time
            } else {
                (i + 1)
                    .checked_mul(self.i_tracks)
                    .and_then(|idx| self.p_times.get(idx))
                    .copied()
                    .unwrap_or(self.i_last_time)
            };

            let mut starts = String::new();
            for j in 0..self.i_tracks {
                let time = i
                    .checked_mul(self.i_tracks)
                    .and_then(|base| base.checked_add(j))
                    .and_then(|idx| self.p_times.get(idx))
                    .copied()
                    .unwrap_or(0);
                let ms = movietime_to_ms(time, i_movie_timescale);
                starts.push_str(&format!(" [{j}]{ms}ms "));
            }

            let pos = self.pi_pos.get(i).copied().unwrap_or(0);
            let end_ms = movietime_to_ms(i_end, i_movie_timescale);
            lines.push(format!("fragment offset @{pos} {end_ms}ms, start {starts}"));
        }
        lines
    }
}

/// Frees an `Mp4FragmentsIndex` (`MP4_Fragments_Index_Delete`).
pub fn MP4_Fragments_Index_Delete(_p_index: Option<Mp4FragmentsIndex>) {}

/// Allocates a new `Mp4FragmentsIndex` (`MP4_Fragments_Index_New`).
pub fn MP4_Fragments_Index_New(i_tracks: usize, i_num: usize) -> Option<Mp4FragmentsIndex> {
    Mp4FragmentsIndex::new(i_tracks, i_num)
}

/// Returns the start time of `i_track_index` at the first fragment `>= i_moof_pos`
/// (`MP4_Fragment_Index_GetTrackStartTime`).
pub fn MP4_Fragment_Index_GetTrackStartTime(
    p_index: &Mp4FragmentsIndex,
    i_track_index: usize,
    i_moof_pos: u64,
) -> Stime {
    p_index.get_track_start_time(i_track_index, i_moof_pos)
}

/// Returns total tracks duration from the index (`MP4_Fragment_Index_GetTracksDuration`).
pub fn MP4_Fragment_Index_GetTracksDuration(p_index: &Mp4FragmentsIndex) -> Stime {
    p_index.get_tracks_duration()
}

/// Looks up the fragment position and start time for `*pi_time` (`MP4_Fragments_Index_Lookup`).
pub fn MP4_Fragments_Index_Lookup(
    p_index: &Mp4FragmentsIndex,
    pi_time: &mut Stime,
    pi_pos: &mut u64,
    i_track_index: usize,
) -> bool {
    p_index.lookup(pi_time, pi_pos, i_track_index)
}

/// Converts a movie-timescale timestamp to milliseconds without intermediate 64-bit overflow.
pub fn movietime_to_ms(time: Stime, i_movie_timescale: u32) -> i64 {
    if i_movie_timescale == 0 {
        return 0;
    }
    let scale = i_movie_timescale as i64;
    if scale == 1_000 {
        return time;
    }
    if (i64::MIN / 1_000..=i64::MAX / 1_000).contains(&time) {
        return time * 1_000 / scale;
    }
    // Overflow-safe decomposition matching upstream C.
    let q = time / scale;
    let r = time % scale;
    q.saturating_mul(1_000)
        .saturating_add(r.saturating_mul(1_000) / scale)
}

/// Formats debug dump lines for an `Mp4FragmentsIndex` (`MP4_Fragments_Index_Dump`).
pub fn MP4_Fragments_Index_Dump(
    p_index: &Mp4FragmentsIndex,
    i_movie_timescale: u32,
) -> Vec<String> {
    p_index.dump_lines(i_movie_timescale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_and_delete_validation() {
        assert!(MP4_Fragments_Index_New(0, 4).is_none());
        assert!(MP4_Fragments_Index_New(2, 0).is_none());
        assert!(MP4_Fragments_Index_New(usize::MAX, 2).is_none());

        let idx = MP4_Fragments_Index_New(2, 3).expect("valid index");
        assert_eq!(idx.i_tracks, 2);
        assert_eq!(idx.i_entries, 3);
        assert_eq!(idx.i_last_time, 0);
        assert_eq!(idx.pi_pos, vec![0, 0, 0]);
        assert_eq!(idx.p_times, vec![0; 6]);

        MP4_Fragments_Index_Delete(Some(idx));
        MP4_Fragments_Index_Delete(None);
    }

    #[test]
    fn get_track_start_time_and_duration() {
        let mut idx = MP4_Fragments_Index_New(2, 3).unwrap();
        idx.pi_pos = vec![100, 500, 1200];
        idx.p_times = vec![
            0, 10, // entry 0: track 0 = 0, track 1 = 10
            1000, 1020, // entry 1
            2000, 2040, // entry 2
        ];
        idx.i_last_time = 3000;

        assert_eq!(MP4_Fragment_Index_GetTracksDuration(&idx), 3000);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 0, 50), 0);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 1, 500), 1020);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 0, 900), 2000);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 0, 1500), 0);
        assert_eq!(MP4_Fragment_Index_GetTrackStartTime(&idx, 2, 100), 0);
    }

    #[test]
    fn lookup_fragments() {
        let mut idx = MP4_Fragments_Index_New(2, 3).unwrap();
        idx.pi_pos = vec![100, 500, 1200];
        idx.p_times = vec![0, 10, 1000, 1020, 2000, 2040];
        idx.i_last_time = 3000;

        // Within first fragment on track 1
        let mut t = 500;
        let mut pos = 0;
        assert!(MP4_Fragments_Index_Lookup(&idx, &mut t, &mut pos, 1));
        assert_eq!((t, pos), (10, 100));

        // Exact boundary on entry 1 (track 0) -> entry 1 itself
        t = 1000;
        assert!(MP4_Fragments_Index_Lookup(&idx, &mut t, &mut pos, 0));
        assert_eq!((t, pos), (1000, 500));

        // Past last entry start time but before i_last_time
        t = 2500;
        assert!(MP4_Fragments_Index_Lookup(&idx, &mut t, &mut pos, 1));
        assert_eq!((t, pos), (2000, 1200));

        // At or past i_last_time -> false
        t = 3000;
        assert!(!MP4_Fragments_Index_Lookup(&idx, &mut t, &mut pos, 0));

        // Invalid track -> false
        t = 100;
        assert!(!MP4_Fragments_Index_Lookup(&idx, &mut t, &mut pos, 2));

        // Single-entry index
        let mut single = MP4_Fragments_Index_New(1, 1).unwrap();
        single.pi_pos[0] = 64;
        single.p_times[0] = 50;
        single.i_last_time = 500;
        t = 200;
        assert!(MP4_Fragments_Index_Lookup(&single, &mut t, &mut pos, 0));
        assert_eq!((t, pos), (50, 64));
    }

    #[test]
    fn movietime_to_ms_scaling_and_overflow() {
        assert_eq!(movietime_to_ms(12_345, 1_000), 12_345);
        assert_eq!(movietime_to_ms(90_000, 90_000), 1_000);
        assert_eq!(movietime_to_ms(45_000, 90_000), 500);
        assert_eq!(movietime_to_ms(1_000, 0), 0);

        // Large timestamp exceeding i64::MAX / 1000
        let scale = 1_000_000_u32;
        let big_time = i64::MAX / 500; // > i64::MAX / 1000
        let expected = (big_time / scale as i64) * 1_000 + (big_time % scale as i64) * 1_000 / scale as i64;
        assert_eq!(movietime_to_ms(big_time, scale), expected);

        // Negative large timestamp
        let neg_big = i64::MIN / 500;
        let expected_neg =
            (neg_big / scale as i64) * 1_000 + (neg_big % scale as i64) * 1_000 / scale as i64;
        assert_eq!(movietime_to_ms(neg_big, scale), expected_neg);
    }

    #[test]
    fn dump_formats_expected_lines() {
        let mut idx = MP4_Fragments_Index_New(2, 2).unwrap();
        idx.pi_pos = vec![1024, 4096];
        idx.p_times = vec![0, 500, 1000, 1500];
        idx.i_last_time = 2000;

        let lines = MP4_Fragments_Index_Dump(&idx, 1_000);
        assert_eq!(
            lines,
            vec![
                "fragment offset @1024 1000ms, start  [0]0ms  [1]500ms ".to_string(),
                "fragment offset @4096 2000ms, start  [0]1000ms  [1]1500ms ".to_string(),
            ]
        );
    }
}
