//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/BytesRange.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/http/BytesRange.hpp`
//! - Copyright (C) 2015 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Represents an HTTP byte range `[bytes_start, bytes_end]` used by adaptive
/// streaming (`adaptive::http::BytesRange`).
///
/// Mirrors the C++ `adaptive::http::BytesRange` contract:
/// - Default-constructed ranges are invalid (`start = 2, end = 1`).
/// - A range with `end < start` is only valid when `end == 0` (representing an
///   open-ended range starting at `start`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
    /// Constructs an invalid byte range (`bytes_start = 2`, `bytes_end = 1`),
    /// matching `BytesRange::BytesRange()`.
    fn default() -> Self {
        Self::invalid()
    }
}

impl BytesRange {
    /// Constructs an invalid byte range (`bytes_start = 2`, `bytes_end = 1`).
    pub const fn invalid() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }

    /// Constructs a byte range from `start` and `end` byte offsets,
    /// matching `BytesRange::BytesRange(size_t start, size_t end)`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    /// Returns `true` if this byte range is valid, matching `BytesRange::isValid() const`.
    ///
    /// When `bytes_end < bytes_start`, the range is valid only if `bytes_end == 0`
    /// (open-ended range from `bytes_start`).
    pub const fn is_valid(&self) -> bool {
        if self.bytes_end < self.bytes_start {
            self.bytes_end == 0
        } else {
            true
        }
    }

    /// Returns the inclusive start byte offset (`BytesRange::getStartByte() const`).
    pub const fn get_start_byte(&self) -> usize {
        self.bytes_start
    }

    /// Returns the end byte offset (`BytesRange::getEndByte() const`).
    pub const fn get_end_byte(&self) -> usize {
        self.bytes_end
    }
}

#[cfg(test)]
mod tests {
    use super::BytesRange;

    #[test]
    fn default_range_is_invalid_with_sentinel_bounds() {
        let range = BytesRange::default();
        assert!(!range.is_valid());
        assert_eq!(range.get_start_byte(), 2);
        assert_eq!(range.get_end_byte(), 1);
    }

    #[test]
    fn bounded_and_single_byte_ranges_are_valid() {
        let zero = BytesRange::new(0, 0);
        assert!(zero.is_valid());
        assert_eq!(zero.get_start_byte(), 0);
        assert_eq!(zero.get_end_byte(), 0);

        let span = BytesRange::new(1024, 4095);
        assert!(span.is_valid());
        assert_eq!(span.get_start_byte(), 1024);
        assert_eq!(span.get_end_byte(), 4095);
    }

    #[test]
    fn open_ended_and_inverted_ranges_match_upstream_validity() {
        // Open-ended range starting at 512 (end == 0) is valid.
        let open_ended = BytesRange::new(512, 0);
        assert!(open_ended.is_valid());
        assert_eq!(open_ended.get_start_byte(), 512);
        assert_eq!(open_ended.get_end_byte(), 0);

        // Inverted range with non-zero end is invalid.
        let inverted = BytesRange::new(512, 256);
        assert!(!inverted.is_valid());
    }
}
