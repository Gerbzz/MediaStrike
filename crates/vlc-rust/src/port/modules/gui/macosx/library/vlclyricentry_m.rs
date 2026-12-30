//! Synchronized lyric entry (`VLCLyricEntry`).
//!
//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLyricEntry.m`
//! (and its interface in `modules/gui/macosx/library/VLCLyricEntry.h`).
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//!
//! Upstream authors:
//! - Serhii Bykov <esphynox@gmail.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;

/// Record separator (`\x1E`) delimiting individual SYLT lyric entries.
pub const VLC_LYRIC_ENTRY_SEPARATOR: &str = "\x1E";

/// Unit separator (`\x1F`) delimiting fields (`timeMs`, `text`) within a SYLT lyric entry.
pub const VLC_LYRIC_FIELD_SEPARATOR: &str = "\x1F";

/// A single synchronized lyric line with a millisecond timestamp and text.
///
/// Mirrors `VLCLyricEntry` from `modules/gui/macosx/library/VLCLyricEntry.m`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLyricEntry {
    pub time_ms: i64,
    pub text: String,
}

impl VlcLyricEntry {
    /// Designated initializer equivalent to `-[VLCLyricEntry initWithTimeMs:text:]`.
    pub fn new(time_ms: i64, text: impl Into<String>) -> Self {
        Self {
            time_ms,
            text: text.into(),
        }
    }

    /// Parses a lyric entry from split field parts (`[time_ms, text, ...]`).
    ///
    /// Equivalent to `-[VLCLyricEntry initWithParts:]`. Returns `None` if `parts.len() < 2`.
    pub fn from_parts<S: AsRef<str>>(parts: &[S]) -> Option<Self> {
        if parts.len() < 2 {
            return None;
        }
        let time_ms = parse_ns_long_long(parts[0].as_ref());
        Some(Self::new(time_ms, parts[1].as_ref()))
    }

    /// Returns the lyric timestamp in milliseconds (`timeMs`).
    pub fn time_ms(&self) -> i64 {
        self.time_ms
    }

    /// Returns the lyric text (`text`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Returns the lyric timestamp in VLC ticks (`VLC_TICK_FROM_MS(self.timeMs)`).
    pub fn time(&self) -> VlcTick {
        vlc_tick_from_ms(self.time_ms)
    }

    /// Parses synchronized lyric entries from serialized SYLT data.
    ///
    /// Equivalent to `+[VLCLyricEntry entriesFromSYLTData:]`.
    /// Entries are separated by [`VLC_LYRIC_ENTRY_SEPARATOR`] (`\x1E`), and each
    /// entry's fields are separated by [`VLC_LYRIC_FIELD_SEPARATOR`] (`\x1F`).
    /// Empty raw entries and entries with fewer than two fields are skipped.
    pub fn entries_from_sylt_data(data: Option<&str>) -> Vec<Self> {
        let Some(data) = data else {
            return Vec::new();
        };

        let mut entries = Vec::new();
        for raw_entry in data.split(VLC_LYRIC_ENTRY_SEPARATOR) {
            if raw_entry.is_empty() {
                continue;
            }
            let parts: Vec<&str> = raw_entry.split(VLC_LYRIC_FIELD_SEPARATOR).collect();
            if let Some(entry) = Self::from_parts(&parts) {
                entries.push(entry);
            }
        }
        entries
    }

    /// Finds the active lyric index at the given playback `time`.
    ///
    /// Equivalent to `+[VLCLyricEntry indexForTime:inEntries:currentIndex:]`.
    ///
    /// - `time`: Playback time in VLC ticks.
    /// - `entries`: Lyric entries in chronological order.
    /// - `current_index`: Previously active index in `entries`, or `None` if none was active.
    ///
    /// Returns the zero-based index of the active lyric, or `None` if `entries` is empty
    /// or `time` precedes the first entry.
    pub fn index_for_time(
        time: VlcTick,
        entries: &[Self],
        current_index: Option<usize>,
    ) -> Option<usize> {
        let count = entries.len();
        let time_ms = ms_from_vlc_tick(time);

        // Check the current and next lines first during normal playback.
        if let Some(cur) = current_index {
            if cur < count {
                let next_index = cur + 1;
                let reached_next_line =
                    next_index < count && entries[next_index].time_ms <= time_ms;
                if !reached_next_line && entries[cur].time_ms <= time_ms {
                    return Some(cur);
                }
                if reached_next_line
                    && (next_index + 1 == count || entries[next_index + 1].time_ms > time_ms)
                {
                    return Some(next_index);
                }
            }
        }

        // Scan from the beginning after a seek or when starting playback.
        let mut index = 0;
        while index < count && entries[index].time_ms <= time_ms {
            index += 1;
        }
        index.checked_sub(1)
    }

    /// Signed-index wrapper matching the exact Objective-C `NSInteger` contract (`-1` for none).
    pub fn index_for_time_signed(
        time: VlcTick,
        entries: &[Self],
        current_index: isize,
    ) -> isize {
        let cur = usize::try_from(current_index).ok();
        Self::index_for_time(time, entries, cur).map_or(-1, |idx| idx as isize)
    }
}

/// Parses a `long long` prefix in the style of Cocoa's `-[NSString longLongValue]`:
/// skips leading whitespace, reads optional `+`/`-` and base-10 digits, clamps
/// overflow to `i64::MIN`/`i64::MAX`, and returns `0` if no digits are present.
fn parse_ns_long_long(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let (negative, digits_src) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    let mut acc: i64 = 0;
    for byte in digits_src.bytes() {
        if !byte.is_ascii_digit() {
            break;
        }
        let digit = (byte - b'0') as i64;
        if negative {
            acc = acc.saturating_mul(10).saturating_sub(digit);
        } else {
            acc = acc.saturating_mul(10).saturating_add(digit);
        }
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_entries_from_sylt_data_and_skips_malformed() {
        let data = concat!(
            "\x1E",
            "0\x1FFirst line\x1E",
            "\x1E",
            "invalid_only_one_part\x1E",
            "1500\x1FSecond line\x1Fextra_ignored\x1E",
            "3200\x1F\x1E",
        );

        let entries = VlcLyricEntry::entries_from_sylt_data(Some(data));
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0], VlcLyricEntry::new(0, "First line"));
        assert_eq!(entries[0].time(), 0);
        assert_eq!(entries[1], VlcLyricEntry::new(1500, "Second line"));
        assert_eq!(entries[1].time(), vlc_tick_from_ms(1500));
        assert_eq!(entries[2], VlcLyricEntry::new(3200, ""));

        assert!(VlcLyricEntry::entries_from_sylt_data(None).is_empty());
        assert!(VlcLyricEntry::entries_from_sylt_data(Some("")).is_empty());
    }

    #[test]
    fn from_parts_and_long_long_parsing_match_cocoa_behavior() {
        assert!(VlcLyricEntry::from_parts(&["only_one"]).is_none());

        let parsed = VlcLyricEntry::from_parts(&["  +2500ms", "Line"]).unwrap();
        assert_eq!(parsed.time_ms(), 2500);
        assert_eq!(parsed.text(), "Line");

        let non_numeric = VlcLyricEntry::from_parts(&["abc", "Fallback"]).unwrap();
        assert_eq!(non_numeric.time_ms(), 0);

        let negative = VlcLyricEntry::from_parts(&["-42", "Pre"]).unwrap();
        assert_eq!(negative.time_ms(), -42);
    }

    #[test]
    fn index_for_time_handles_playback_advance_and_seeks() {
        let entries = vec![
            VlcLyricEntry::new(1000, "One"),
            VlcLyricEntry::new(2000, "Two"),
            VlcLyricEntry::new(3500, "Three"),
        ];

        // Before first lyric -> None (-1)
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(500), &entries, None),
            None
        );
        assert_eq!(
            VlcLyricEntry::index_for_time_signed(vlc_tick_from_ms(500), &entries, -1),
            -1
        );

        // Starting playback at 1000ms -> index 0
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(1000), &entries, None),
            Some(0)
        );
        // Stay on current line at 1999ms
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(1999), &entries, Some(0)),
            Some(0)
        );
        // Advance to next line at 2000ms
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(2000), &entries, Some(0)),
            Some(1)
        );
        // Seek forward across multiple lines to 4000ms -> index 2
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(4000), &entries, Some(0)),
            Some(2)
        );
        // Seek backward before first line -> None
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(0), &entries, Some(2)),
            None
        );
        // Empty entries -> None
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(1000), &[], Some(0)),
            None
        );
    }
}
