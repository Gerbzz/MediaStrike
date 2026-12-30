//! Pure-Rust port of `videolan/vlc` `modules/packetizer/flac.h` (FLAC audio headers).
//!
//! Upstream source: `modules/packetizer/flac.h`
//! Copyright (C) 2001-2018 VLC authors, VideoLabs and VideoLAN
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

use crate::prelude::*;

/// Minimum FLAC frame header size in bytes (`FLAC_HEADER_SIZE_MIN`).
pub const FLAC_HEADER_SIZE_MIN: usize = 9;

/// Maximum FLAC frame header size in bytes (`FLAC_HEADER_SIZE_MAX`).
pub const FLAC_HEADER_SIZE_MAX: usize = 16;

/// Size of a FLAC `STREAMINFO` metadata block payload in bytes (`FLAC_STREAMINFO_SIZE`).
pub const FLAC_STREAMINFO_SIZE: usize = 34;

/// Minimum FLAC frame size in bytes (`FLAC_FRAME_SIZE_MIN`).
pub const FLAC_FRAME_SIZE_MIN: u32 = (48 + (8 + 4 + 1 * 4) + FLAC_HEADER_SIZE_MAX as u32) / 8;

/// Bitmask of physical audio channels (`vlc_channel_mask` from `include/vlc_es.h`).
pub type VlcChannelMask = u16;

pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_1_MIDDLE: VlcChannelMask =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// FLAC sample-rate lookup table for header hint values `0..12`.
const FLAC_SAMPLERATE: [u32; 12] = [
    0, 88_200, 176_400, 192_000, 8_000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000,
];

/// FLAC channel assignment lookup table per RFC 9639 Section 9.1.3.
const FLAC_CHANNEL_MASK: [VlcChannelMask; 16] = [
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_6_1_MIDDLE,
    AOUT_CHANS_7_1,
    AOUT_CHANS_2_0, // left-side stereo
    AOUT_CHANS_2_0, // side-right stereo
    AOUT_CHANS_2_0, // mid-side stereo
    0,              // reserved
    0,              // reserved
    0,              // reserved
    0,              // reserved
    0,              // reserved
];

/// FLAC bits-per-sample lookup table (`0` = inherit from STREAMINFO, `-1` = reserved).
const FLAC_BITS_PER_SAMPLE: [i8; 8] = [0, 8, 12, -1, 16, 20, 24, 32];

/// Parsed fields from a FLAC `STREAMINFO` metadata block (`struct flac_stream_info`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FlacStreamInfo {
    pub min_blocksize: u32,
    pub max_blocksize: u32,
    pub min_framesize: u32,
    pub max_framesize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub total_samples: u64,
}

/// Parsed fields from a FLAC frame header (`struct flac_header_info`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacHeaderInfo {
    pub i_pts: VlcTick,
    pub i_rate: u32,
    pub channel_mask: VlcChannelMask,
    pub i_bits_per_sample: u32,
    pub i_frame_length: u32,
}

impl Default for FlacHeaderInfo {
    fn default() -> Self {
        Self {
            i_pts: VLC_TICK_INVALID,
            i_rate: 0,
            channel_mask: 0,
            i_bits_per_sample: 0,
            i_frame_length: 0,
        }
    }
}

/// Result status returned by [`flac_parse_sync_info`].
///
/// Mirrors the tri-state `int` return of C `FLAC_ParseSyncInfo`:
/// `1` (`Valid`), `0` (`Invalid`), and `-1` (`Uncertain`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlacSyncResult {
    /// Header parsed cleanly (`1`).
    Valid,
    /// Header is malformed, truncated, or failed CRC (`0`).
    Invalid,
    /// Header used `stream_info` fallback for reserved blocksize and could be incorrect (`-1`).
    Uncertain,
}

impl FlacSyncResult {
    /// Converts to the upstream C integer convention (`1`, `0`, or `-1`).
    #[inline]
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::Valid => 1,
            Self::Invalid => 0,
            Self::Uncertain => -1,
        }
    }

    /// Returns `true` when the sync header was parsed (`Valid` or `Uncertain`).
    #[inline]
    pub const fn is_valid_or_uncertain(self) -> bool {
        !matches!(self, Self::Invalid)
    }
}

#[inline]
fn get_wbe(buf: &[u8]) -> u32 {
    u16::from_be_bytes([buf[0], buf[1]]) as u32
}

#[inline]
fn get_dwbe(buf: &[u8]) -> u32 {
    u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]])
}

#[inline]
fn get_qwbe(buf: &[u8]) -> u64 {
    u64::from_be_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ])
}

#[inline]
fn vlc_tick_from_samples(samples: u64, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        return VLC_TICK_INVALID;
    }
    let ticks = (CLOCK_FREQ as i128) * (samples as i128) / (sample_rate as i128);
    ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
}

/// Parses a FLAC `STREAMINFO` block (`FLAC_ParseStreamInfo`).
///
/// Requires at least 18 bytes in `buf` (the full `STREAMINFO` block is [`FLAC_STREAMINFO_SIZE`] = 34 bytes).
pub fn flac_parse_stream_info(buf: &[u8]) -> VlcResult<FlacStreamInfo> {
    if buf.len() < 18 {
        return Err(VlcError::InvalidArg(format!(
            "FLAC STREAMINFO requires at least 18 bytes, got {}",
            buf.len()
        )));
    }

    let min_blocksize = get_wbe(&buf[0..2]).clamp(16, 65_535);
    let max_blocksize = get_wbe(&buf[2..4]).clamp(16, 65_535);

    let min_framesize = (get_dwbe(&buf[3..7]) & 0x00FF_FFFF).max(FLAC_FRAME_SIZE_MIN);
    let max_framesize = get_dwbe(&buf[6..10]) & 0x00FF_FFFF;

    let sample_rate = get_dwbe(&buf[10..14]) >> 12;
    let channels = (((buf[12] >> 1) & 0x07) as u32) + 1;
    let bits_per_sample = ((((buf[12] & 0x01) << 4) | (buf[13] >> 4)) as u32) + 1;

    let total_samples = get_qwbe(&buf[10..18]) & ((1_u64 << 36) - 1);

    Ok(FlacStreamInfo {
        min_blocksize,
        max_blocksize,
        min_framesize,
        max_framesize,
        sample_rate,
        channels,
        bits_per_sample,
        total_samples,
    })
}

/// Decodes a FLAC UTF-8-coded sample/frame number (`read_utf8`).
///
/// Max coding precision is 36 bits (1 to 7 bytes). Returns `Some((value, bytes_consumed))`
/// on success, or `None` for an invalid or truncated UTF-8 sequence.
pub fn read_utf8(buf: &[u8]) -> Option<(u64, usize)> {
    if buf.is_empty() {
        return None;
    }

    let b0 = buf[0];
    let (mut result, extra): (u64, usize) = if (b0 & 0x80) == 0 {
        // 0xxxxxxx
        (b0 as u64, 0)
    } else if (b0 & 0xE0) == 0xC0 {
        // 110xxxxx
        ((b0 & 0x1F) as u64, 1)
    } else if (b0 & 0xF0) == 0xE0 {
        // 1110xxxx
        ((b0 & 0x0F) as u64, 2)
    } else if (b0 & 0xF8) == 0xF0 {
        // 11110xxx
        ((b0 & 0x07) as u64, 3)
    } else if (b0 & 0xFC) == 0xF8 {
        // 111110xx
        ((b0 & 0x03) as u64, 4)
    } else if (b0 & 0xFE) == 0xFC {
        // 1111110x
        ((b0 & 0x01) as u64, 5)
    } else if b0 == 0xFE {
        // 11111110
        (0, 6)
    } else {
        return None;
    };

    if buf.len() < extra + 1 {
        return None;
    }

    for &cont in &buf[1..=extra] {
        if (cont & 0xC0) != 0x80 {
            return None;
        }
        result <<= 6;
        result |= (cont & 0x3F) as u64;
    }

    Some((result, extra + 1))
}

/// Validates parsed frame header fields against an optional `STREAMINFO` (`FLAC_CheckFrameInfo`).
pub fn flac_check_frame_info(
    stream_info: Option<&FlacStreamInfo>,
    header: &FlacHeaderInfo,
) -> bool {
    if let Some(si) = stream_info {
        if (si.min_blocksize != si.max_blocksize && header.i_frame_length < si.min_blocksize)
            || header.i_frame_length > si.max_blocksize
        {
            return false;
        }
        if si.max_framesize != 0 && si.min_framesize > si.max_framesize {
            return false;
        }
        if header.i_bits_per_sample != si.bits_per_sample {
            return false;
        }
        if header.i_rate != si.sample_rate {
            return false;
        }
    }
    true
}

/// Parses a FLAC frame sync header (`FLAC_ParseSyncInfo`).
///
/// - `stream_info` may be `None`.
/// - `crc8_fn` may be `None` to skip the header CRC-8 check.
/// - On `FlacSyncResult::Valid` or `FlacSyncResult::Uncertain`, `header` is populated.
pub fn flac_parse_sync_info(
    buf: &[u8],
    stream_info: Option<&FlacStreamInfo>,
    crc8_fn: Option<fn(&[u8]) -> u8>,
    header: &mut FlacHeaderInfo,
) -> FlacSyncResult {
    let mut guessing = false;

    if buf.len() < FLAC_HEADER_SIZE_MIN {
        return FlacSyncResult::Invalid;
    }

    // Check syncword
    if buf[0] != 0xFF || (buf[1] & 0xFE) != 0xF8 {
        return FlacSyncResult::Invalid;
    }

    // Check there is no emulated sync code in the rest of the fixed header
    if buf[2] == 0xFF || buf[3] == 0xFF {
        return FlacSyncResult::Invalid;
    }

    // Find blocksize (frame length)
    let mut blocksize_hint = 0_u8;
    let blocksize_code = buf[2] >> 4;
    let mut blocksize: u32 = if blocksize_code >= 8 {
        256 << (blocksize_code - 8)
    } else if blocksize_code == 0 {
        guessing = true;
        match stream_info {
            Some(si) if si.min_blocksize == si.max_blocksize => si.min_blocksize,
            _ => return FlacSyncResult::Invalid,
        }
    } else if blocksize_code == 1 {
        192
    } else if blocksize_code == 6 || blocksize_code == 7 {
        blocksize_hint = blocksize_code;
        0
    } else {
        // 2, 3, 4, 5
        576 << (blocksize_code - 2)
    };

    if blocksize_hint == 0 {
        if let Some(si) = stream_info {
            if blocksize < si.min_blocksize || blocksize > si.max_blocksize {
                return FlacSyncResult::Invalid;
            }
        }
    }

    // Find samplerate
    let samplerate_hint = buf[2] & 0x0F;
    let mut samplerate: u32 = if samplerate_hint == 0 {
        match stream_info {
            Some(si) => si.sample_rate,
            None => return FlacSyncResult::Invalid,
        }
    } else if samplerate_hint == 15 {
        return FlacSyncResult::Invalid;
    } else if (samplerate_hint as usize) < FLAC_SAMPLERATE.len() {
        FLAC_SAMPLERATE[samplerate_hint as usize]
    } else {
        0 // stored at end of header
    };

    // Find channels
    let channels = (buf[3] >> 4) as usize;
    let channel_mask = FLAC_CHANNEL_MASK[channels];
    if channel_mask == 0 {
        return FlacSyncResult::Invalid;
    }

    // Find bits per sample
    let bps_idx = ((buf[3] & 0x0E) >> 1) as usize;
    let bits_per_sample: u32 = match FLAC_BITS_PER_SAMPLE[bps_idx] {
        0 => match stream_info {
            Some(si) => si.bits_per_sample,
            None => return FlacSyncResult::Invalid,
        },
        v if v < 0 => return FlacSyncResult::Invalid,
        v => v as u32,
    };

    // Reserved for future use
    if (buf[3] & 0x01) != 0 {
        return FlacSyncResult::Invalid;
    }

    // End of fixed size header (4 bytes)
    // Check Sample/Frame number
    let Some((fsnumber, utf8_len)) = read_utf8(&buf[4..]) else {
        return FlacSyncResult::Invalid;
    };

    if let Some(si) = stream_info {
        if si.total_samples != 0 && fsnumber > si.total_samples {
            return FlacSyncResult::Invalid;
        }
    }

    let mut header_len = 4 + utf8_len;

    // Read trailing blocksize
    if blocksize_hint != 0 {
        if header_len >= buf.len() {
            return FlacSyncResult::Invalid;
        }
        blocksize = buf[header_len] as u32;
        header_len += 1;
        if blocksize_hint == 7 {
            if header_len >= buf.len() {
                return FlacSyncResult::Invalid;
            }
            blocksize = (blocksize << 8) | (buf[header_len] as u32);
            header_len += 1;
        }
        blocksize += 1;
    }

    // Read trailing sample rate
    if samplerate == 0 {
        if header_len >= buf.len() {
            return FlacSyncResult::Invalid;
        }
        samplerate = buf[header_len] as u32;
        header_len += 1;
        if samplerate_hint != 12 {
            // 16 bits
            if header_len >= buf.len() {
                return FlacSyncResult::Invalid;
            }
            samplerate = (samplerate << 8) | (buf[header_len] as u32);
            header_len += 1;
        }

        if samplerate_hint == 12 {
            samplerate *= 1000;
        } else if samplerate_hint == 14 {
            samplerate *= 10;
        }
    }

    if samplerate == 0 {
        return FlacSyncResult::Invalid;
    }

    // Ensure CRC-8 byte is present
    if header_len >= buf.len() {
        return FlacSyncResult::Invalid;
    }

    if let Some(crc8) = crc8_fn {
        if crc8(&buf[..header_len]) != buf[header_len] {
            return FlacSyncResult::Invalid;
        }
    }

    // Compute PTS from frame absolute time
    let sample_offset = if (buf[1] & 0x01) == 0 {
        // Fixed blocksize stream / Frames
        let fixed_blocksize = stream_info.map_or(blocksize, |si| si.min_blocksize);
        (fixed_blocksize as u64).saturating_mul(fsnumber)
    } else {
        // Variable blocksize stream / Samples
        fsnumber
    };

    header.i_pts = VLC_TICK_0.saturating_add(vlc_tick_from_samples(sample_offset, samplerate));
    header.i_bits_per_sample = bits_per_sample;
    header.i_rate = samplerate;
    header.channel_mask = channel_mask;
    header.i_frame_length = blocksize;

    if guessing {
        FlacSyncResult::Uncertain
    } else {
        FlacSyncResult::Valid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_flac_crc8(data: &[u8]) -> u8 {
        let mut crc: u8 = 0;
        for &b in data {
            crc ^= b;
            for _ in 0..8 {
                if (crc & 0x80) != 0 {
                    crc = (crc << 1) ^ 0x07;
                } else {
                    crc <<= 1;
                }
            }
        }
        crc
    }

    #[test]
    fn constants_and_stream_info_parsing() {
        assert_eq!(FLAC_HEADER_SIZE_MIN, 9);
        assert_eq!(FLAC_HEADER_SIZE_MAX, 16);
        assert_eq!(FLAC_STREAMINFO_SIZE, 34);
        assert_eq!(FLAC_FRAME_SIZE_MIN, 10);

        // Build a 34-byte STREAMINFO payload:
        // min_blocksize = 8 (clamped to 16), max_blocksize = 4096
        // min_framesize = 4 (clamped to FLAC_FRAME_SIZE_MIN = 10), max_framesize = 8192
        // sample_rate = 44100, channels = 2, bits_per_sample = 16, total_samples = 441000
        let mut raw = [0u8; FLAC_STREAMINFO_SIZE];
        raw[0..2].copy_from_slice(&8u16.to_be_bytes());
        raw[2..4].copy_from_slice(&4096u16.to_be_bytes());
        raw[4..7].copy_from_slice(&[0x00, 0x00, 0x04]);
        raw[7..10].copy_from_slice(&[0x00, 0x20, 0x00]); // 8192

        // Pack 20-bit rate (44100), 3-bit (channels-1=1), 5-bit (bps-1=15), 36-bit total_samples
        let sr: u64 = 44_100;
        let ch: u64 = 1; // 2 channels
        let bps: u64 = 15; // 16 bits
        let total: u64 = 441_000;
        let packed: u64 = (sr << 44) | (ch << 41) | (bps << 36) | total;
        raw[10..18].copy_from_slice(&packed.to_be_bytes());

        let si = flac_parse_stream_info(&raw).expect("valid STREAMINFO");
        assert_eq!(si.min_blocksize, 16);
        assert_eq!(si.max_blocksize, 4096);
        assert_eq!(si.min_framesize, FLAC_FRAME_SIZE_MIN);
        assert_eq!(si.max_framesize, 8192);
        assert_eq!(si.sample_rate, 44_100);
        assert_eq!(si.channels, 2);
        assert_eq!(si.bits_per_sample, 16);
        assert_eq!(si.total_samples, 441_000);

        assert!(flac_parse_stream_info(&raw[..17]).is_err());
    }

    #[test]
    fn read_utf8_valid_and_invalid_sequences() {
        assert_eq!(read_utf8(&[0x00]), Some((0, 1)));
        assert_eq!(read_utf8(&[0x7F]), Some((127, 1)));
        assert_eq!(read_utf8(&[0xC2, 0x80]), Some((128, 2)));
        assert_eq!(
            read_utf8(&[0xFE, 0xBF, 0xBF, 0xBF, 0xBF, 0xBF, 0xBF]),
            Some(((1_u64 << 36) - 1, 7))
        );

        assert_eq!(read_utf8(&[]), None);
        assert_eq!(read_utf8(&[0xC2]), None);
        assert_eq!(read_utf8(&[0xC2, 0x00]), None);
        assert_eq!(read_utf8(&[0x80, 0x80]), None);
        assert_eq!(read_utf8(&[0xFF]), None);
    }

    #[test]
    fn parse_sync_info_fixed_and_variable_headers() {
        // Fixed blocksize (4096), 44100 Hz, 2ch, 16-bit, frame #2
        let mut frame = [0u8; FLAC_HEADER_SIZE_MIN];
        frame[0] = 0xFF;
        frame[1] = 0xF8;
        frame[2] = 0xC9; // blocksize=12 (4096), rate=9 (44100)
        frame[3] = 0x18; // channels=1 (2ch), bps=4 (16-bit), reserved=0
        frame[4] = 0x02; // frame number = 2
        frame[5] = test_flac_crc8(&frame[..5]);

        let mut hdr = FlacHeaderInfo::default();
        let res = flac_parse_sync_info(&frame, None, Some(test_flac_crc8), &mut hdr);
        assert_eq!(res, FlacSyncResult::Valid);
        assert_eq!(hdr.i_rate, 44_100);
        assert_eq!(hdr.channel_mask, AOUT_CHANS_2_0);
        assert_eq!(hdr.i_bits_per_sample, 16);
        assert_eq!(hdr.i_frame_length, 4096);
        assert_eq!(hdr.i_pts, VLC_TICK_0 + vlc_tick_from_samples(8192, 44_100));

        // Corrupt CRC-8
        frame[5] ^= 0x01;
        assert_eq!(
            flac_parse_sync_info(&frame, None, Some(test_flac_crc8), &mut hdr),
            FlacSyncResult::Invalid
        );

        // Variable blocksize with 16-bit blocksize (hint=7) and 16-bit sample rate (hint=13 -> Hz)
        let mut var_frame = [0u8; 11];
        var_frame[0] = 0xFF;
        var_frame[1] = 0xF9; // variable blocksize
        var_frame[2] = 0x7D; // blocksize_hint=7, samplerate_hint=13
        var_frame[3] = 0x5A; // channels=5 (5.1), bps=5 (20-bit)
        var_frame[4] = 0xC3; // sample number = 0xE8 (232)
        var_frame[5] = 0xA8;
        var_frame[6] = 0x04; // blocksize - 1 = 1234 -> 1235
        var_frame[7] = 0xD2;
        var_frame[8] = 0xBB; // sample rate = 48000 (0xBB80)
        var_frame[9] = 0x80;
        var_frame[10] = test_flac_crc8(&var_frame[..10]);

        let res_var = flac_parse_sync_info(&var_frame, None, Some(test_flac_crc8), &mut hdr);
        assert_eq!(res_var, FlacSyncResult::Valid);
        assert_eq!(hdr.i_frame_length, 1235);
        assert_eq!(hdr.i_rate, 48_000);
        assert_eq!(hdr.channel_mask, AOUT_CHANS_5_1);
        assert_eq!(hdr.i_bits_per_sample, 20);
        assert_eq!(hdr.i_pts, VLC_TICK_0 + vlc_tick_from_samples(232, 48_000));
    }

    #[test]
    fn check_frame_info_and_reserved_blocksize_guessing() {
        let fixed_si = FlacStreamInfo {
            min_blocksize: 4096,
            max_blocksize: 4096,
            min_framesize: 10,
            max_framesize: 8192,
            sample_rate: 48_000,
            channels: 2,
            bits_per_sample: 24,
            total_samples: 100_000,
        };

        // Reserved blocksize (0) with fixed stream_info triggers Uncertain (-1)
        let mut frame = [0u8; FLAC_HEADER_SIZE_MIN];
        frame[0] = 0xFF;
        frame[1] = 0xF8;
        frame[2] = 0x00; // reserved blocksize, samplerate from streaminfo
        frame[3] = 0x10; // 2ch, bps from streaminfo
        frame[4] = 0x01; // frame 1
        frame[5] = test_flac_crc8(&frame[..5]);

        let mut hdr = FlacHeaderInfo::default();
        let res = flac_parse_sync_info(&frame, Some(&fixed_si), Some(test_flac_crc8), &mut hdr);
        assert_eq!(res, FlacSyncResult::Uncertain);
        assert_eq!(res.as_i32(), -1);
        assert_eq!(hdr.i_frame_length, 4096);
        assert_eq!(hdr.i_rate, 48_000);
        assert_eq!(hdr.i_bits_per_sample, 24);
        assert!(flac_check_frame_info(Some(&fixed_si), &hdr));

        // Shorter last frame is allowed when min_blocksize == max_blocksize
        let short_last = FlacHeaderInfo {
            i_frame_length: 1024,
            ..hdr
        };
        assert!(flac_check_frame_info(Some(&fixed_si), &short_last));

        // Shorter frame is rejected when min_blocksize != max_blocksize
        let var_si = FlacStreamInfo {
            min_blocksize: 2048,
            ..fixed_si
        };
        assert!(!flac_check_frame_info(Some(&var_si), &short_last));
    }
}
