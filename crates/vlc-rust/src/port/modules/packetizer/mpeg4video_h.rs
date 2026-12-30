//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpeg4video.h`.
//!
//! MPEG-4 Part 2 video stream definitions.
//!
//! Upstream provenance:
//! - Original file: `modules/packetizer/mpeg4video.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Felix Paul Kühne <fkuehne # videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// MPEG-4 Simple Profile identifier (`PROFILE_MPEG4_SIMPLE`).
pub const PROFILE_MPEG4_SIMPLE: i32 = 0;

/// MPEG-4 Part 2 `visual_object_sequence_start_code` (`0x000001B0`).
pub const VISUAL_OBJECT_SEQUENCE_START_CODE: u32 = 0x0000_01b0;

/// Scans `buf` for an MPEG-4 `visual_object_sequence_start_code` (`0x000001B0`)
/// followed by a `profile_and_level_indication` byte, returning the 4-bit
/// profile code (`profile_and_level_indication >> 4`) if found.
///
/// Mirrors `mpeg4video_get_profile` from `modules/packetizer/mpeg4video.h`.
#[inline]
pub fn mpeg4video_get_profile(buf: &[u8]) -> Option<i32> {
    for window in buf.windows(5) {
        let start_code = u32::from_be_bytes([window[0], window[1], window[2], window[3]]);
        if start_code == VISUAL_OBJECT_SEQUENCE_START_CODE {
            return Some((window[4] >> 4) as i32);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_constants() {
        assert_eq!(PROFILE_MPEG4_SIMPLE, 0);
        assert_eq!(VISUAL_OBJECT_SEQUENCE_START_CODE, 0x1b0);
    }

    #[test]
    fn test_get_profile_at_start_and_offset() {
        // Simple Profile @ L1 (0x01 -> profile 0) at start of buffer
        let vos_simple = [0x00, 0x00, 0x01, 0xb0, 0x01];
        assert_eq!(mpeg4video_get_profile(&vos_simple), Some(PROFILE_MPEG4_SIMPLE));

        // Advanced Simple Profile @ L5 (0xf5 -> profile 0x0f = 15) after prefix bytes
        let prefixed = [0xff, 0x00, 0x00, 0x01, 0xb5, 0x00, 0x00, 0x01, 0xb0, 0xf5, 0x00];
        assert_eq!(mpeg4video_get_profile(&prefixed), Some(0x0f));
    }

    #[test]
    fn test_get_profile_too_short_or_missing() {
        assert_eq!(mpeg4video_get_profile(&[]), None);
        // Exactly 4 bytes matching start code but missing profile_and_level_indication byte
        assert_eq!(mpeg4video_get_profile(&[0x00, 0x00, 0x01, 0xb0]), None);
        // Different MPEG-4 start code (e.g., 0x000001B6 VOP start code)
        assert_eq!(mpeg4video_get_profile(&[0x00, 0x00, 0x01, 0xb6, 0x50]), None);
    }

    #[test]
    fn test_get_profile_first_match_wins() {
        let data = [
            0x00, 0x00, 0x01, 0xb0, 0x32, // profile = 3
            0x00, 0x00, 0x01, 0xb0, 0xf5, // profile = 15
        ];
        assert_eq!(mpeg4video_get_profile(&data), Some(3));
    }
}
