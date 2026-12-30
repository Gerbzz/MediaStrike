//! Pure-Rust port of `modules/gui/macosx/tests/VLCLyricEntryTest.m` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/tests/VLCLyricEntryTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later (compatible with crate LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! This module provides a self-contained pure-Rust implementation of the
//! `VLCLyricEntryTest` XCTest suite and the `VLCLyricEntry` synchronized-lyrics
//! parsing and lookup contract it verifies.

use crate::prelude::*;

/// Record separator (`0x1E`) delimiting SYLT lyric entries.
pub const VLC_LYRIC_ENTRY_SEPARATOR: char = '\x1E';

/// Unit separator (`0x1F`) delimiting timestamp and text fields within an entry.
pub const VLC_LYRIC_FIELD_SEPARATOR: char = '\x1F';

/// Pure-Rust counterpart of `VLCLyricEntry` exercised by `VLCLyricEntryTest`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLyricEntry {
    pub time_ms: i64,
    pub text: String,
}

impl VlcLyricEntry {
    /// Creates a new lyric entry from a millisecond timestamp and text,
    /// copying the text into owned storage (`-[VLCLyricEntry initWithTimeMs:text:]`).
    pub fn new(time_ms: i64, text: impl Into<String>) -> Self {
        Self {
            time_ms,
            text: text.into(),
        }
    }

    /// Creates a lyric entry from split field parts (`-[VLCLyricEntry initWithParts:]`).
    ///
    /// Returns `None` when fewer than 2 parts are provided. Invalid or empty
    /// leading timestamps resolve to `0`, matching `NSString::longLongValue`.
    pub fn from_parts(parts: &[&str]) -> Option<Self> {
        if parts.len() < 2 {
            return None;
        }
        Some(Self::new(parse_ns_long_long(parts[0]), parts[1]))
    }

    /// Returns the entry timestamp in milliseconds.
    pub const fn time_ms(&self) -> i64 {
        self.time_ms
    }

    /// Returns the entry timestamp converted to [`VlcTick`] (`VLC_TICK_FROM_MS`).
    pub const fn time(&self) -> VlcTick {
        vlc_tick_from_ms(self.time_ms)
    }

    /// Returns the lyric line text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Parses synchronized lyric entries from serialized SYLT data
    /// (`+[VLCLyricEntry entriesFromSYLTData:]`).
    ///
    /// Entries are delimited by `'\x1E'` and fields by `'\x1F'`. Empty raw
    /// entries and entries missing the field separator are skipped.
    pub fn entries_from_sylt_data(data: Option<&str>) -> Vec<Self> {
        let Some(data) = data else {
            return Vec::new();
        };
        if data.is_empty() {
            return Vec::new();
        }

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

    /// Finds the active lyric index at the given playback `time`
    /// (`+[VLCLyricEntry indexForTime:inEntries:currentIndex:]`).
    ///
    /// Expects `entries` in chronological order and returns `-1` when `entries`
    /// is empty or `time` precedes the first entry.
    pub fn index_for_time(time: VlcTick, entries: &[Self], current_index: isize) -> isize {
        let count = entries.len() as isize;
        let time_ms = ms_from_vlc_tick(time);

        // Check the current and next lines first during normal playback.
        if current_index >= 0 && current_index < count {
            let next_index = current_index + 1;
            let reached_next_line =
                next_index < count && entries[next_index as usize].time_ms <= time_ms;
            if !reached_next_line && entries[current_index as usize].time_ms <= time_ms {
                return current_index;
            }
            if reached_next_line
                && (next_index + 1 == count
                    || entries[(next_index + 1) as usize].time_ms > time_ms)
            {
                return next_index;
            }
        }

        // Scan from the beginning after a seek or when starting playback.
        let mut index: isize = 0;
        while index < count && entries[index as usize].time_ms <= time_ms {
            index += 1;
        }
        index - 1
    }
}

/// Parses a signed base-10 integer prefix in the manner of `NSString::longLongValue`.
fn parse_ns_long_long(input: &str) -> i64 {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return 0;
    }

    let bytes = trimmed.as_bytes();
    let (negative, rest) = match bytes[0] {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };

    let mut digits_consumed = 0usize;
    let mut acc: i64 = 0;

    for &byte in rest {
        if !byte.is_ascii_digit() {
            break;
        }
        let digit = (byte - b'0') as i64;
        acc = if negative {
            acc.saturating_mul(10).saturating_sub(digit)
        } else {
            acc.saturating_mul(10).saturating_add(digit)
        };
        digits_consumed += 1;
    }

    if digits_consumed == 0 { 0 } else { acc }
}

/// Pure-Rust port of the `VLCLyricEntryTest` (`XCTestCase`) test suite.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct VlcLyricEntryTest;

impl VlcLyricEntryTest {
    /// Creates a new `VlcLyricEntryTest` runner instance.
    pub const fn new() -> Self {
        Self
    }

    /// Port of `-[VLCLyricEntryTest testParsesEntriesInOrder]`.
    pub fn test_parses_entries_in_order(&self) {
        let entries = VlcLyricEntry::entries_from_sylt_data(Some(
            "1234\x1FFirst line\x1E5678\x1FSecond line",
        ));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].time_ms(), 1234);
        assert_eq!(entries[0].time(), vlc_tick_from_ms(1234));
        assert_eq!(entries[0].text(), "First line");
        assert_eq!(entries[1].time_ms(), 5678);
        assert_eq!(entries[1].text(), "Second line");
    }

    /// Port of `-[VLCLyricEntryTest testEmptyAndMalformedEntries]`.
    pub fn test_empty_and_malformed_entries(&self) {
        assert_eq!(VlcLyricEntry::entries_from_sylt_data(None).len(), 0);
        assert_eq!(VlcLyricEntry::entries_from_sylt_data(Some("")).len(), 0);

        let entries = VlcLyricEntry::entries_from_sylt_data(Some(
            "\x1Emissing separator\x1Ebad\x1Ftext\x1Fignored\x1E9\x1F",
        ));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].time_ms(), 0);
        assert_eq!(entries[0].text(), "text");
        assert_eq!(entries[1].time_ms(), 9);
        assert_eq!(entries[1].text(), "");
    }

    /// Port of `-[VLCLyricEntryTest testInitWithParts]`.
    pub fn test_init_with_parts(&self) {
        assert_eq!(VlcLyricEntry::from_parts(&[]), None);
        assert_eq!(VlcLyricEntry::from_parts(&["12"]), None);

        let entry = VlcLyricEntry::from_parts(&["123", "line", "ignored"])
            .expect("valid parts should produce a VlcLyricEntry");
        assert_eq!(entry.time_ms(), 123);
        assert_eq!(entry.text(), "line");

        let invalid_time = VlcLyricEntry::from_parts(&["bad", "line"])
            .expect("two parts with invalid timestamp should default time_ms to 0");
        assert_eq!(invalid_time.time_ms(), 0);
    }

    /// Port of `-[VLCLyricEntryTest testSynchronizedLyricIndexForPlaybackAndSeeks]`.
    pub fn test_synchronized_lyric_index_for_playback_and_seeks(&self) {
        let entries = VlcLyricEntry::entries_from_sylt_data(Some(
            "1000\x1FFirst\x1E2000\x1FSecond\x1E2000\x1FThird\x1E4000\x1FLast",
        ));

        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(1000), &entries, -1),
            0
        );
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(1999), &entries, 0),
            0
        );
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(2000), &entries, 0),
            2
        );
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(4000), &entries, 2),
            3
        );
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(1500), &entries, 3),
            0
        );
        assert_eq!(
            VlcLyricEntry::index_for_time(vlc_tick_from_ms(999), &entries, 0),
            -1
        );
    }

    /// Port of `-[VLCLyricEntryTest testEntryCopiesText]`.
    pub fn test_entry_copies_text(&self) {
        let mut text = String::from("line");
        let entry = VlcLyricEntry::new(42, &text);
        text.push_str(" changed");
        assert_eq!(entry.time_ms(), 42);
        assert_eq!(entry.text(), "line");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parses_entries_in_order() {
        VlcLyricEntryTest::new().test_parses_entries_in_order();
    }

    #[test]
    fn test_empty_and_malformed_entries() {
        VlcLyricEntryTest::new().test_empty_and_malformed_entries();
    }

    #[test]
    fn test_init_with_parts() {
        VlcLyricEntryTest::new().test_init_with_parts();
    }

    #[test]
    fn test_synchronized_lyric_index_for_playback_and_seeks() {
        VlcLyricEntryTest::new().test_synchronized_lyric_index_for_playback_and_seeks();
    }

    #[test]
    fn test_entry_copies_text() {
        VlcLyricEntryTest::new().test_entry_copies_text();
    }
}
