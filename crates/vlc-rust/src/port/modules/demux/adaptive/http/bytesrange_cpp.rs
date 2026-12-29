//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/BytesRange.cpp`
//! (with class interface from `modules/demux/adaptive/http/BytesRange.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/http/BytesRange.cpp`
//! - Copyright (C) 2015 - VideoLAN Authors
//! - License: LGPL-2.1-or-later (GNU Lesser General Public License v2.1 or later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Represents an HTTP byte range (`adaptive::http::BytesRange`).
///
/// A default-constructed `BytesRange` initializes `bytes_start = 2` and
/// `bytes_end = 1`, which is invalid (`is_valid() == false`).
/// An open-ended range from a non-zero start offset is encoded with
/// `bytes_end == 0` (`is_valid() == true` when `bytes_end == 0`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
    /// Constructs an invalid byte range (`start = 2, end = 1`), matching
    /// `BytesRange::BytesRange()` in `BytesRange.cpp`.
    fn default() -> Self {
        Self::invalid()
    }
}

impl BytesRange {
    /// Constructs an invalid byte range (`start = 2, end = 1`), matching
    /// `BytesRange::BytesRange()`.
    pub const fn invalid() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }

    /// Constructs a byte range `[start, end]`, matching
    /// `BytesRange::BytesRange(size_t start, size_t end)`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    /// Returns `true` if the byte range is valid, matching `BytesRange::isValid()`.
    ///
    /// When `bytes_end < bytes_start`, the range is only valid if `bytes_end == 0`
    /// (representing an open-ended range starting at `bytes_start`).
    pub const fn is_valid(&self) -> bool {
        if self.bytes_end < self.bytes_start {
            self.bytes_end == 0
        } else {
            true
        }
    }

    /// Returns the starting byte offset, matching `BytesRange::getStartByte()`.
    pub const fn get_start_byte(&self) -> usize {
        self.bytes_start
    }

    /// Returns the ending byte offset, matching `BytesRange::getEndByte()`.
    pub const fn get_end_byte(&self) -> usize {
        self.bytes_end
    }
}

#[cfg(test)]
mod tests {
    use super::BytesRange;

    #[test]
    fn default_range_is_invalid_with_expected_sentinel_bounds() {
        let range = BytesRange::default();
        assert!(!range.is_valid());
        assert_eq!(range.get_start_byte(), 2);
        assert_eq!(range.get_end_byte(), 1);
        assert_eq!(range, BytesRange::invalid());
    }

    #[test]
    fn closed_and_single_byte_ranges_are_valid() {
        let single_zero = BytesRange::new(0, 0);
        assert!(single_zero.is_valid());
        assert_eq!(single_zero.get_start_byte(), 0);
        assert_eq!(single_zero.get_end_byte(), 0);

        let closed = BytesRange::new(1024, 2047);
        assert!(closed.is_valid());
        assert_eq!(closed.get_start_byte(), 1024);
        assert_eq!(closed.get_end_byte(), 2047);

        let single_nonzero = BytesRange::new(512, 512);
        assert!(single_nonzero.is_valid());
    }

    #[test]
    fn open_ended_zero_end_is_valid_while_other_inverted_ranges_are_invalid() {
        let open_ended = BytesRange::new(100, 0);
        assert!(open_ended.is_valid());
        assert_eq!(open_ended.get_start_byte(), 100);
        assert_eq!(open_ended.get_end_byte(), 0);

        let inverted = BytesRange::new(100, 99);
        assert!(!inverted.is_valid());
        assert_eq!(inverted.get_start_byte(), 100);
        assert_eq!(inverted.get_end_byte(), 99);
    }
}
