//! Pure-Rust port of `videolan/vlc` `modules/demux/opus.h` (Opus demux helpers).
//!
//! Upstream provenance:
//! - File: `modules/demux/opus.h`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - Authors: Timothy B. Terriberry <tterribe@xiph.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Opus nominal sampling rate used for packet duration calculation (48 kHz).
const OPUS_SAMPLE_RATE: u32 = 48_000;

/// Frame-duration divisors for SILK-only TOC configurations (10, 20, 40, 60 ms).
const SILK_FS_DIV: [u32; 4] = [6000, 3000, 1500, 1000];

/// Returns the duration of an Opus packet in 48 kHz samples (`opus_frame_duration`),
/// or `0` if the packet header is truncated or exceeds the 120 ms RFC 6716 limit.
pub const fn opus_frame_duration(data: &[u8]) -> u32 {
    if data.is_empty() {
        return 0;
    }

    let toc = data[0];
    let nframes: u32 = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => {
            if data.len() < 2 {
                return 0;
            }
            (data[1] & 0x3F) as u32
        }
    };

    let frame_size: u32 = if (toc & 0x80) != 0 {
        (OPUS_SAMPLE_RATE << ((toc >> 3) & 3)) / 400
    } else if (toc & 0x60) == 0x60 {
        OPUS_SAMPLE_RATE / (100 >> ((toc >> 3) & 1))
    } else {
        (OPUS_SAMPLE_RATE * 60) / SILK_FS_DIV[((toc >> 3) & 3) as usize]
    };

    let nsamples = nframes * frame_size;
    if nsamples * 25 > OPUS_SAMPLE_RATE * 3 {
        return 0;
    }

    nsamples
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_truncated_packets_return_zero() {
        assert_eq!(opus_frame_duration(&[]), 0);
        assert_eq!(opus_frame_duration(&[0x03]), 0);
        assert_eq!(opus_frame_duration(&[0xFF]), 0);
        assert_eq!(opus_frame_duration(&[0x03, 0x00]), 0);
    }

    #[test]
    fn silk_frame_durations() {
        assert_eq!(opus_frame_duration(&[0x00]), 480);
        assert_eq!(opus_frame_duration(&[0x08]), 960);
        assert_eq!(opus_frame_duration(&[0x10]), 1920);
        assert_eq!(opus_frame_duration(&[0x18]), 2880);
        assert_eq!(opus_frame_duration(&[0x09]), 1920);
        assert_eq!(opus_frame_duration(&[0x12]), 3840);
    }

    #[test]
    fn hybrid_and_celt_frame_durations() {
        assert_eq!(opus_frame_duration(&[0x60]), 480);
        assert_eq!(opus_frame_duration(&[0x68]), 960);
        assert_eq!(opus_frame_duration(&[0x80]), 120);
        assert_eq!(opus_frame_duration(&[0x88]), 240);
        assert_eq!(opus_frame_duration(&[0x90]), 480);
        assert_eq!(opus_frame_duration(&[0x98]), 960);
        assert_eq!(opus_frame_duration(&[0xFC]), 960);
    }

    #[test]
    fn code3_and_max_120ms_limit() {
        assert_eq!(opus_frame_duration(&[0x1B, 0x02]), 5760);
        assert_eq!(opus_frame_duration(&[0x1B, 0x03]), 0);
        assert_eq!(opus_frame_duration(&[0x83, 0x30]), 5760);
        assert_eq!(opus_frame_duration(&[0x83, 0x31]), 0);
        assert_eq!(opus_frame_duration(&[0x83, 0x3F]), 0);
    }
}
