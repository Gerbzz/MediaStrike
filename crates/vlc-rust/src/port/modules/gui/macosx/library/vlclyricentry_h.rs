//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLyricEntry.h`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/library/VLCLyricEntry.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB)
//!
//! Represents a single synchronized lyric entry (such as an ID3 SYLT frame line)
//! with a millisecond timestamp, VLC tick conversion, SYLT serialized parsing,
//! and incremental playback-time index lookup.

use crate::prelude::*;

/// Record separator used between serialized SYLT lyric entries (`0x1E`).
pub const VLC_LYRIC_ENTRY_SEPARATOR: char = '\x1E';

/// Unit/field separator used between timestamp and text within a SYLT entry (`0x1F`).
pub const VLC_LYRIC_FIELD_SEPARATOR: char = '\x1F';

/// Pure-Rust representation of `VLCLyricEntry` from `VLCLyricEntry.h`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VlcLyricEntry {
    time_ms: i64,
    text: String,
}

/// Alias matching the Objective-C class name in `VLCLyricEntry.h`.
pub type VLCLyricEntry = VlcLyricEntry;

impl VlcLyricEntry {
    /// Creates a lyric entry from a timestamp in milliseconds and lyric text.
    ///
    /// Mirrors `-[VLCLyricEntry initWithTimeMs:text:]` (the designated initializer).
    pub fn new(time_ms: i64, text: impl Into<String>) -> Self {
        Self {
            time_ms,
            text: text.into(),
        }
    }

    /// Creates a lyric entry from split SYLT field parts (`[time_ms, text, ...]`).
    ///
    /// Returns `None` if fewer than 2 parts are provided.
    /// Mirrors `-[VLCLyricEntry initWithParts:]`.
    pub fn from_parts<S: AsRef<str>>(parts: &[S]) -> Option<Self> {
        if parts.len() < 2 {
            return None;
        }
        let time_ms = parse_ns_long_long(parts[0].as_ref());
        Some(Self::new(time_ms, parts[1].as_ref()))
    }

    /// Timestamp of the lyric entry in milliseconds (`timeMs`).
    pub const fn time_ms(&self) -> i64 {
        self.time_ms
    }

    /// Timestamp of the lyric entry converted to VLC ticks (`VLC_TICK_FROM_MS(timeMs)`).
    pub const fn time(&self) -> VlcTick {
        vlc_tick_from_ms(self.time_ms)
    }

    /// Lyric line text (`text`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Parses serialized SYLT lyric data separated by `\x1E` (entries) and `\x1F` (fields).
    ///
    /// Returns an empty `Vec` when `data` is `None` or contains no valid entries.
    /// Mirrors `+[VLCLyricEntry entriesFromSYLTData:]`.
    pub fn entries_from_sylt_data(data: Option<&str>) -> Vec<Self> {
        let Some(raw) = data else {
            return Vec::new();
        };

        let mut entries = Vec::new();
        for raw_entry in raw.split(VLC_LYRIC_ENTRY_SEPARATOR) {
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

    /// Finds the active lyric at the given playback time.
    ///
    /// - `time`: Playback time in VLC ticks.
    /// - `entries`: Lyric entries in chronological order.
    /// - `current_index`: Previously active index in `entries`, or `None` if none was active.
    ///
    /// Returns the zero-based index of the active lyric, or `None` if `entries` is empty
    /// or `time` precedes the first entry.
    /// Mirrors `+[VLCLyricEntry indexForTime:inEntries:currentIndex:]`.
    pub fn index_for_time(
        time: VlcTick,
        entries: &[Self],
        current_index: Option<usize>,
    ) -> Option<usize> {
        let count = entries.len();
        if count == 0 {
            return None;
        }

        let time_ms = ms_from_vlc_tick(time);

        // Check the current and next lines first during normal sequential playback.
        if let Some(cur) = current_index {
            if cur < count {
                let next = cur + 1;
                let reached_next_line = next < count && entries[next].time_ms <= time_ms;
                if !reached_next_line && entries[cur].time_ms <= time_ms {
                    return Some(cur);
                }
                if reached_next_line && (next + 1 == count || entries[next + 1].time_ms > time_ms) {
                    return Some(next);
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

    /// Signed-index variant matching Objective-C `NSInteger` (`-1` for none/empty/before-first).
    pub fn index_for_time_signed(
        time: VlcTick,
        entries: &[Self],
        current_index: isize,
    ) -> isize {
        let cur = usize::try_from(current_index).ok();
        match Self::index_for_time(time, entries, cur) {
            Some(idx) => isize::try_from(idx).unwrap_or(-1),
            None => -1,
        }
    }
}

/// Parses leading decimal integer matching Foundation's `-[NSString longLongValue]`:
/// skips leading whitespace, reads optional sign and base-10 digits, clamps to
/// `i64::MIN..=i64::MAX`, and returns `0` when no digits are present.
fn parse_ns_long_long(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let negative = match chars.peek().copied() {
        Some('-') => {
            chars.next();
            true
        }
        Some('+') => {
            chars.next();
            false
        }
        _ => false,
    };

    let mut acc: i64 = 0;
    for ch in chars {
        let Some(digit) = ch.to_digit(10) else {
            break;
        };
        let d = digit as i64;
        acc = if negative {
            acc.checked_mul(10)
                .and_then(|v| v.checked_sub(d))
                .unwrap_or(i64::MIN)
        } else {
            acc.checked_mul(10)
                .and_then(|v| v.checked_add(d))
                .unwrap_or(i64::MAX)
        };
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construct_and_convert_time_to_ticks() {
        let entry = VlcLyricEntry::new(2_500, "Hello world");
        assert_eq!(entry.time_ms(), 2_500);
        assert_eq!(entry.time(), vlc_tick_from_ms(2_500));
        assert_eq!(entry.time(), 2_500_000);
        assert_eq!(entry.text(), "Hello world");

        assert!(VlcLyricEntry::from_parts(&["1000"]).is_none());
        let parsed = VlcLyricEntry::from_parts(&["  -150ms", "Intro"]).expect("valid parts");
        assert_eq!(parsed.time_ms(), -150);
        assert_eq!(parsed.text(), "Intro");
    }

    #[test]
    fn parse_sylt_data_handles_none_empty_and_malformed_segments() {
        assert!(VlcLyricEntry::entries_from_sylt_data(None).is_empty());
        assert!(VlcLyricEntry::entries_from_sylt_data(Some("")).is_empty());

        let sylt = "\x1E1000\x1FFirst line\x1Einvalid_no_sep\x1E2500\x1FSecond line\x1E";
        let entries = VlcLyricEntry::entries_from_sylt_data(Some(sylt));
        assert_eq!(
            entries,
            vec![
                VlcLyricEntry::new(1_000, "First line"),
                VlcLyricEntry::new(2_500, "Second line"),
            ]
        );
    }

    #[test]
    fn index_for_time_covers_initial_sequential_and_seek_paths() {
        let entries = vec![
            VlcLyricEntry::new(1_000, "Line 1"),
            VlcLyricEntry::new(3_000, "Line 2"),
            VlcLyricEntry::new(5_000, "Line 3"),
        ];

        // Empty list or playback before the first entry.
        assert_eq!(VlcLyricEntry::index_for_time(vlc_tick_from_ms(2_000), &[], None), None);
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(500), &entries, None),
            None
        );
        assert_eq!(
            VlcLyricEntry::index_for_time_signed(vlc_tick_from_ms(500), &entries, -1),
            -1
        );

        // Start playback at Line 1, stay on Line 1, then advance to Line 2.
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(1_000), &entries, None),
            Some(0)
        );
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(2_999), &entries, Some(0)),
            Some(0)
        );
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(3_000), &entries, Some(0)),
            Some(1)
        );

        // Seek forward past Line 2 directly to Line 3, then seek backward before Line 1.
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(6_000), &entries, Some(0)),
            Some(2)
        );
        assert_eq!(
            VlcLyricEntry::index_for_time_signed(vlc_tick_from_ms(200), &entries, 2),
            -1
        );
    }

    #[test]
    fn parse_ns_long_long_clamps_extremes() {
        assert_eq!(parse_ns_long_long("not-a-number"), 0);
        assert_eq!(parse_ns_long_long("-9223372036854775808"), i64::MIN);
        assert_eq!(parse_ns_long_long("-99999999999999999999999"), i64::MIN);
        assert_eq!(parse_ns_long_long("99999999999999999999999"), i64::MAX);
    }
}
