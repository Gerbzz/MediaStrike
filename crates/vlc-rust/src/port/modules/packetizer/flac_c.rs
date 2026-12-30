//! Pure-Rust port of `videolan/vlc` `modules/packetizer/flac.c` (and inline
//! protocol definitions from `modules/packetizer/flac.h`).
//!
//! Copyright (C) 1999-2017 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>,
//!          Sigmund Augdal Helberg <dnumgis@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC identifier for FLAC audio (`VLC_CODEC_FLAC`).
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");

/// Frame discontinuity flag (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame corrupted flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Audio channel bitmask constants from `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHAN_FRONT_LEFT | AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_FRONT_LFE_LEFT;
pub const AOUT_CHANS_6_1_MIDDLE: u32 = AOUT_CHANS_2_0
    | AOUT_CHAN_SIDE_LEFT
    | AOUT_CHAN_SIDE_RIGHT
    | AOUT_CHAN_FRONT_CENTER
    | AOUT_CHAN_REARCENTER
    | AOUT_CHAN_FRONT_LFE_LEFT;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_SIDE_LEFT | AOUT_CHAN_SIDE_RIGHT;

/// Minimum FLAC frame header size in bytes (`FLAC_HEADER_SIZE_MIN`).
pub const FLAC_HEADER_SIZE_MIN: usize = 9;
/// Maximum FLAC frame header size in bytes (`FLAC_HEADER_SIZE_MAX`).
pub const FLAC_HEADER_SIZE_MAX: usize = 16;
/// FLAC STREAMINFO metadata block payload size in bytes (`FLAC_STREAMINFO_SIZE`).
pub const FLAC_STREAMINFO_SIZE: usize = 34;
/// Minimum valid FLAC frame size in bytes (`FLAC_FRAME_SIZE_MIN`).
pub const FLAC_FRAME_SIZE_MIN: usize = (48 + (8 + 4 + 1 * 4) + FLAC_HEADER_SIZE_MAX) / 8;

/// CRC-8 lookup table (`poly = x^8 + x^2 + x^1 + x^0`, `init = 0`).
pub const FLAC_CRC8_TABLE: [u8; 256] = [
    0x00, 0x07, 0x0E, 0x09, 0x1C, 0x1B, 0x12, 0x15,
    0x38, 0x3F, 0x36, 0x31, 0x24, 0x23, 0x2A, 0x2D,
    0x70, 0x77, 0x7E, 0x79, 0x6C, 0x6B, 0x62, 0x65,
    0x48, 0x4F, 0x46, 0x41, 0x54, 0x53, 0x5A, 0x5D,
    0xE0, 0xE7, 0xEE, 0xE9, 0xFC, 0xFB, 0xF2, 0xF5,
    0xD8, 0xDF, 0xD6, 0xD1, 0xC4, 0xC3, 0xCA, 0xCD,
    0x90, 0x97, 0x9E, 0x99, 0x8C, 0x8B, 0x82, 0x85,
    0xA8, 0xAF, 0xA6, 0xA1, 0xB4, 0xB3, 0xBA, 0xBD,
    0xC7, 0xC0, 0xC9, 0xCE, 0xDB, 0xDC, 0xD5, 0xD2,
    0xFF, 0xF8, 0xF1, 0xF6, 0xE3, 0xE4, 0xED, 0xEA,
    0xB7, 0xB0, 0xB9, 0xBE, 0xAB, 0xAC, 0xA5, 0xA2,
    0x8F, 0x88, 0x81, 0x86, 0x93, 0x94, 0x9D, 0x9A,
    0x27, 0x20, 0x29, 0x2E, 0x3B, 0x3C, 0x35, 0x32,
    0x1F, 0x18, 0x11, 0x16, 0x03, 0x04, 0x0D, 0x0A,
    0x57, 0x50, 0x59, 0x5E, 0x4B, 0x4C, 0x45, 0x42,
    0x6F, 0x68, 0x61, 0x66, 0x73, 0x74, 0x7D, 0x7A,
    0x89, 0x8E, 0x87, 0x80, 0x95, 0x92, 0x9B, 0x9C,
    0xB1, 0xB6, 0xBF, 0xB8, 0xAD, 0xAA, 0xA3, 0xA4,
    0xF9, 0xFE, 0xF7, 0xF0, 0xE5, 0xE2, 0xEB, 0xEC,
    0xC1, 0xC6, 0xCF, 0xC8, 0xDD, 0xDA, 0xD3, 0xD4,
    0x69, 0x6E, 0x67, 0x60, 0x75, 0x72, 0x7B, 0x7C,
    0x51, 0x56, 0x5F, 0x58, 0x4D, 0x4A, 0x43, 0x44,
    0x19, 0x1E, 0x17, 0x10, 0x05, 0x02, 0x0B, 0x0C,
    0x21, 0x26, 0x2F, 0x28, 0x3D, 0x3A, 0x33, 0x34,
    0x4E, 0x49, 0x40, 0x47, 0x52, 0x55, 0x5C, 0x5B,
    0x76, 0x71, 0x78, 0x7F, 0x6A, 0x6D, 0x64, 0x63,
    0x3E, 0x39, 0x30, 0x37, 0x22, 0x25, 0x2C, 0x2B,
    0x06, 0x01, 0x08, 0x0F, 0x1A, 0x1D, 0x14, 0x13,
    0xAE, 0xA9, 0xA0, 0xA7, 0xB2, 0xB5, 0xBC, 0xBB,
    0x96, 0x91, 0x98, 0x9F, 0x8A, 0x8D, 0x84, 0x83,
    0xDE, 0xD9, 0xD0, 0xD7, 0xC2, 0xC5, 0xCC, 0xCB,
    0xE6, 0xE1, 0xE8, 0xEF, 0xFA, 0xFD, 0xF4, 0xF3,
];

/// CRC-16 lookup table (`poly = x^16 + x^15 + x^2 + x^0`, `init = 0`).
pub const FLAC_CRC16_TABLE: [u16; 256] = [
    0x0000, 0x8005, 0x800f, 0x000a, 0x801b, 0x001e, 0x0014, 0x8011,
    0x8033, 0x0036, 0x003c, 0x8039, 0x0028, 0x802d, 0x8027, 0x0022,
    0x8063, 0x0066, 0x006c, 0x8069, 0x0078, 0x807d, 0x8077, 0x0072,
    0x0050, 0x8055, 0x805f, 0x005a, 0x804b, 0x004e, 0x0044, 0x8041,
    0x80c3, 0x00c6, 0x00cc, 0x80c9, 0x00d8, 0x80dd, 0x80d7, 0x00d2,
    0x00f0, 0x80f5, 0x80ff, 0x00fa, 0x80eb, 0x00ee, 0x00e4, 0x80e1,
    0x00a0, 0x80a5, 0x80af, 0x00aa, 0x80bb, 0x00be, 0x00b4, 0x80b1,
    0x8093, 0x0096, 0x009c, 0x8099, 0x0088, 0x808d, 0x8087, 0x0082,
    0x8183, 0x0186, 0x018c, 0x8189, 0x0198, 0x819d, 0x8197, 0x0192,
    0x01b0, 0x81b5, 0x81bf, 0x01ba, 0x81ab, 0x01ae, 0x01a4, 0x81a1,
    0x01e0, 0x81e5, 0x81ef, 0x01ea, 0x81fb, 0x01fe, 0x01f4, 0x81f1,
    0x81d3, 0x01d6, 0x01dc, 0x81d9, 0x01c8, 0x81cd, 0x81c7, 0x01c2,
    0x0140, 0x8145, 0x814f, 0x014a, 0x815b, 0x015e, 0x0154, 0x8151,
    0x8173, 0x0176, 0x017c, 0x8179, 0x0168, 0x816d, 0x8167, 0x0162,
    0x8123, 0x0126, 0x012c, 0x8129, 0x0138, 0x813d, 0x8137, 0x0132,
    0x0110, 0x8115, 0x811f, 0x011a, 0x810b, 0x010e, 0x0104, 0x8101,
    0x8303, 0x0306, 0x030c, 0x8309, 0x0318, 0x831d, 0x8317, 0x0312,
    0x0330, 0x8335, 0x833f, 0x033a, 0x832b, 0x032e, 0x0324, 0x8321,
    0x0360, 0x8365, 0x836f, 0x036a, 0x837b, 0x037e, 0x0374, 0x8371,
    0x8353, 0x0356, 0x035c, 0x8359, 0x0348, 0x834d, 0x8347, 0x0342,
    0x03c0, 0x83c5, 0x83cf, 0x03ca, 0x83db, 0x03de, 0x03d4, 0x83d1,
    0x83f3, 0x03f6, 0x03fc, 0x83f9, 0x03e8, 0x83ed, 0x83e7, 0x03e2,
    0x83a3, 0x03a6, 0x03ac, 0x83a9, 0x03b8, 0x83bd, 0x83b7, 0x03b2,
    0x0390, 0x8395, 0x839f, 0x039a, 0x838b, 0x038e, 0x0384, 0x8381,
    0x0280, 0x8285, 0x828f, 0x028a, 0x829b, 0x029e, 0x0294, 0x8291,
    0x82b3, 0x02b6, 0x02bc, 0x82b9, 0x02a8, 0x82ad, 0x82a7, 0x02a2,
    0x82e3, 0x02e6, 0x02ec, 0x82e9, 0x02f8, 0x82fd, 0x82f7, 0x02f2,
    0x02d0, 0x82d5, 0x82df, 0x02da, 0x82cb, 0x02ce, 0x02c4, 0x82c1,
    0x8243, 0x0246, 0x024c, 0x8249, 0x0258, 0x825d, 0x8257, 0x0252,
    0x0270, 0x8275, 0x827f, 0x027a, 0x826b, 0x026e, 0x0264, 0x8261,
    0x0220, 0x8225, 0x822f, 0x022a, 0x823b, 0x023e, 0x0234, 0x8231,
    0x8213, 0x0216, 0x021c, 0x8219, 0x0208, 0x820d, 0x8207, 0x0202,
];

/// Packetizer state machine states (`enum vlc_packetizer_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PacketizerState {
    #[default]
    NoSync,
    Sync,
    Header,
    NextSync,
    GetData,
    SendData,
    CustomFirst,
}

/// Parsed FLAC STREAMINFO block (`struct flac_stream_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

/// Parsed FLAC frame header (`struct flac_header_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FlacHeaderInfo {
    pub pts: VlcTick,
    pub rate: u32,
    pub channel_mask: u32,
    pub bits_per_sample: u32,
    pub frame_length: u32,
}

impl Default for FlacHeaderInfo {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            rate: 0,
            channel_mask: 0,
            bits_per_sample: 0,
            frame_length: 0,
        }
    }
}

/// Elementary stream format descriptor subset used by the FLAC packetizer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FlacEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub audio_rate: u32,
    pub audio_channels: u32,
    pub audio_physical_channels: u32,
}

impl Default for FlacEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_FLAC,
            packetized: false,
            extra: Vec::new(),
            audio_rate: 0,
            audio_channels: 0,
            audio_physical_channels: 0,
        }
    }
}

/// Error-free fractional sample timestamp accumulator (`date_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateTs {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for DateTs {
    fn default() -> Self {
        Self::new(1, 1)
    }
}

impl DateTs {
    /// Initializes a `DateTs` (`date_Init`).
    pub const fn new(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        }
    }

    /// Re-initializes the divider (`date_Init`).
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num;
        self.divider_den = den;
        self.remainder = 0;
    }

    /// Sets the exact timestamp (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `count` samples (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128)
            + (self.remainder as u128);
        let den = self.divider_num as u128;
        self.date += (num / den) as i64;
        self.remainder = (num % den) as u32;
        self.date
    }
}

/// Computes the FLAC CRC-8 checksum over `data` (`flac_crc8`).
pub fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &b in data {
        crc = FLAC_CRC8_TABLE[(crc ^ b) as usize];
    }
    crc
}

/// Updates a FLAC CRC-16 checksum with one byte (`flac_crc16`).
#[inline]
pub const fn flac_crc16(crc: u16, byte: u8) -> u16 {
    (crc << 8) ^ FLAC_CRC16_TABLE[((crc >> 8) as u8 ^ byte) as usize]
}

/// Updates a FLAC CRC-16 checksum across a byte slice.
pub fn flac_crc16_slice(mut crc: u16, data: &[u8]) -> u16 {
    for &b in data {
        crc = flac_crc16(crc, b);
    }
    crc
}

/// Parses a 34-byte FLAC STREAMINFO block (`FLAC_ParseStreamInfo`).
pub fn flac_parse_stream_info(buf: &[u8]) -> Option<FlacStreamInfo> {
    if buf.len() < FLAC_STREAMINFO_SIZE {
        return None;
    }

    let min_blocksize = (u16::from_be_bytes([buf[0], buf[1]]) as u32).clamp(16, 65535);
    let max_blocksize = (u16::from_be_bytes([buf[2], buf[3]]) as u32).clamp(16, 65535);

    let min_framesize =
        (u32::from_be_bytes([buf[3], buf[4], buf[5], buf[6]]) & 0x00FF_FFFF)
            .max(FLAC_FRAME_SIZE_MIN as u32);
    let max_framesize = u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]) & 0x00FF_FFFF;

    let sample_rate = u32::from_be_bytes([buf[10], buf[11], buf[12], buf[13]]) >> 12;
    let channels = (((buf[12] >> 1) & 0x07) + 1) as u32;
    let bits_per_sample = ((((buf[12] & 0x01) << 4) | (buf[13] >> 4)) + 1) as u32;

    let total_samples = u64::from_be_bytes([
        buf[10], buf[11], buf[12], buf[13], buf[14], buf[15], buf[16], buf[17],
    ]) & ((1u64 << 36) - 1);

    Some(FlacStreamInfo {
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

/// Decodes a FLAC UTF-8-like variable-length integer (`read_utf8`), returning
/// `(value, bytes_consumed)` or `None` on invalid input.
pub fn flac_read_utf8(buf: &[u8]) -> Option<(u64, usize)> {
    let &b0 = buf.first()?;
    let (mut result, cont_bytes) = if (b0 & 0x80) == 0 {
        (b0 as u64, 0usize)
    } else if (b0 & 0xE0) == 0xC0 {
        ((b0 & 0x1F) as u64, 1)
    } else if (b0 & 0xF0) == 0xE0 {
        ((b0 & 0x0F) as u64, 2)
    } else if (b0 & 0xF8) == 0xF0 {
        ((b0 & 0x07) as u64, 3)
    } else if (b0 & 0xFC) == 0xF8 {
        ((b0 & 0x03) as u64, 4)
    } else if (b0 & 0xFE) == 0xFC {
        ((b0 & 0x01) as u64, 5)
    } else if b0 == 0xFE {
        (0u64, 6)
    } else {
        return None;
    };

    if buf.len() < cont_bytes + 1 {
        return None;
    }

    for &b in &buf[1..=cont_bytes] {
        if (b & 0xC0) != 0x80 {
            return None;
        }
        result = (result << 6) | ((b & 0x3F) as u64);
    }

    Some((result, cont_bytes + 1))
}

/// Sanity-checks a parsed frame header against optional STREAMINFO (`FLAC_CheckFrameInfo`).
pub fn flac_check_frame_info(stream_info: Option<&FlacStreamInfo>, h: &FlacHeaderInfo) -> bool {
    if let Some(si) = stream_info {
        if (si.min_blocksize != si.max_blocksize && h.frame_length < si.min_blocksize)
            || h.frame_length > si.max_blocksize
        {
            return false;
        }
        if si.max_framesize != 0 && si.min_framesize > si.max_framesize {
            return false;
        }
        if h.bits_per_sample != si.bits_per_sample {
            return false;
        }
        if h.rate != si.sample_rate {
            return false;
        }
    }
    true
}

#[inline]
fn vlc_tick_from_samples(samples: u64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / (samp_rate as i128)) as VlcTick
}

/// Parses a FLAC frame sync header (`FLAC_ParseSyncInfo`).
///
/// Returns `(status, Some(header))` where `status` is `1` on certainty, `-1`
/// when guessing reserved blocksize from constant STREAMINFO, or `(0, None)` on
/// invalid header.
pub fn flac_parse_sync_info(
    buf: &[u8],
    stream_info: Option<&FlacStreamInfo>,
    check_crc8: bool,
) -> (i32, Option<FlacHeaderInfo>) {
    const FLAC_SAMPLERATE: [u32; 12] = [
        0, 88200, 176400, 192000, 8000, 16000, 22050, 24000, 32000, 44100, 48000, 96000,
    ];
    const FLAC_CHANNEL_MASK: [u32; 16] = [
        AOUT_CHANS_MONO,
        AOUT_CHANS_2_0,
        AOUT_CHANS_3_0,
        AOUT_CHANS_4_0,
        AOUT_CHANS_5_0,
        AOUT_CHANS_5_1,
        AOUT_CHANS_6_1_MIDDLE,
        AOUT_CHANS_7_1,
        AOUT_CHANS_2_0,
        AOUT_CHANS_2_0,
        AOUT_CHANS_2_0,
        0,
        0,
        0,
        0,
        0,
    ];
    const FLAC_BITS_PER_SAMPLE: [i8; 8] = [0, 8, 12, -1, 16, 20, 24, 32];

    if buf.len() < FLAC_HEADER_SIZE_MIN {
        return (0, None);
    }

    // Check syncword: 11111111 111110xx
    if buf[0] != 0xFF || (buf[1] & 0xFE) != 0xF8 {
        return (0, None);
    }

    // Reject emulated sync code inside fixed header
    if buf[2] == 0xFF || buf[3] == 0xFF {
        return (0, None);
    }

    // Blocksize (frame length)
    let mut guessing = false;
    let mut blocksize_hint = 0u8;
    let bs_code = buf[2] >> 4;
    let mut blocksize: u32 = if bs_code >= 8 {
        256u32 << (bs_code - 8)
    } else if bs_code == 0 {
        guessing = true;
        match stream_info {
            Some(si) if si.min_blocksize == si.max_blocksize => si.min_blocksize,
            _ => return (0, None),
        }
    } else if bs_code == 1 {
        192
    } else if bs_code == 6 || bs_code == 7 {
        blocksize_hint = bs_code;
        0
    } else {
        576u32 << (bs_code - 2)
    };

    if let Some(si) = stream_info {
        if blocksize_hint == 0 && (blocksize < si.min_blocksize || blocksize > si.max_blocksize) {
            return (0, None);
        }
    }

    // Sample rate
    let samplerate_hint = buf[2] & 0x0F;
    let mut samplerate: u32 = if samplerate_hint == 0 {
        match stream_info {
            Some(si) => si.sample_rate,
            None => return (0, None),
        }
    } else if samplerate_hint == 15 {
        return (0, None);
    } else if (samplerate_hint as usize) < FLAC_SAMPLERATE.len() {
        FLAC_SAMPLERATE[samplerate_hint as usize]
    } else {
        0
    };

    // Channels
    let channels_idx = (buf[3] >> 4) as usize;
    let channel_mask = FLAC_CHANNEL_MASK[channels_idx];
    if channel_mask == 0 {
        return (0, None);
    }

    // Bits per sample
    let bps_raw = FLAC_BITS_PER_SAMPLE[((buf[3] & 0x0E) >> 1) as usize];
    let bits_per_sample: u32 = if bps_raw == 0 {
        match stream_info {
            Some(si) => si.bits_per_sample,
            None => return (0, None),
        }
    } else if bps_raw < 0 {
        return (0, None);
    } else {
        bps_raw as u32
    };

    // Reserved bit must be zero
    if (buf[3] & 0x01) != 0 {
        return (0, None);
    }

    let mut header_pos = 4usize;

    // Sample / frame number
    let Some((fsnumber, utf8_len)) = flac_read_utf8(&buf[header_pos..]) else {
        return (0, None);
    };
    if let Some(si) = stream_info {
        if si.total_samples != 0 && fsnumber > si.total_samples {
            return (0, None);
        }
    }
    header_pos += utf8_len;

    // Extended blocksize
    if blocksize_hint != 0 {
        if header_pos >= buf.len() {
            return (0, None);
        }
        blocksize = buf[header_pos] as u32;
        header_pos += 1;
        if blocksize_hint == 7 {
            if header_pos >= buf.len() {
                return (0, None);
            }
            blocksize = (blocksize << 8) | (buf[header_pos] as u32);
            header_pos += 1;
        }
        blocksize += 1;
    }

    // Extended sample rate
    if samplerate == 0 {
        if header_pos >= buf.len() {
            return (0, None);
        }
        samplerate = buf[header_pos] as u32;
        header_pos += 1;
        if samplerate_hint != 12 {
            if header_pos >= buf.len() {
                return (0, None);
            }
            samplerate = (samplerate << 8) | (buf[header_pos] as u32);
            header_pos += 1;
        }
        if samplerate_hint == 12 {
            samplerate *= 1000;
        } else if samplerate_hint == 14 {
            samplerate *= 10;
        }
    }

    if samplerate == 0 || header_pos >= buf.len() {
        return (0, None);
    }

    if check_crc8 && flac_crc8(&buf[..header_pos]) != buf[header_pos] {
        return (0, None);
    }

    let pts = if (buf[1] & 0x01) == 0 {
        // Fixed blocksize stream -> frame number
        let fixed_blocksize = stream_info.map_or(blocksize, |si| si.min_blocksize) as u64;
        VLC_TICK_0 + vlc_tick_from_samples(fixed_blocksize.saturating_mul(fsnumber), samplerate)
    } else {
        // Variable blocksize stream -> sample number
        VLC_TICK_0 + vlc_tick_from_samples(fsnumber, samplerate)
    };

    let info = FlacHeaderInfo {
        pts,
        rate: samplerate,
        channel_mask,
        bits_per_sample,
        frame_length: blocksize,
    };

    (if guessing { -1 } else { 1 }, Some(info))
}

/// Fast slice helper locating the next `0xFF 0xF8..0xF9` FLAC syncword (`FLACStartcodeHelper`).
pub fn flac_startcode_helper(data: &[u8]) -> Option<usize> {
    let mut pos = 0usize;
    while pos < data.len() {
        let rel = data[pos..].iter().position(|&b| b == 0xFF)?;
        pos += rel;
        if data.len() - pos > 1 && (data[pos + 1] & 0xFE) == 0xF8 {
            return Some(pos);
        }
        pos += 1;
    }
    None
}

/// Byte-by-byte startcode matcher for boundary crossings (`FLACStartcodeMatcher`).
#[inline]
pub const fn flac_startcode_matcher(byte: u8, pos: usize) -> bool {
    if pos == 0 {
        byte == 0xFF
    } else {
        (byte & 0xFE) == 0xF8
    }
}

/// Multi-chunk bytestream matching `block_bytestream_t` semantics.
#[derive(Debug, Clone, Default)]
pub struct FlacBytestream {
    chunks: VecDeque<VlcFrame>,
    read_idx: usize,
    block_offset: usize,
    base_offset: usize,
    total: usize,
}

impl FlacBytestream {
    /// Creates an empty bytestream (`block_BytestreamInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all queued frames (`block_BytestreamEmpty`).
    pub fn empty(&mut self) {
        self.chunks.clear();
        self.read_idx = 0;
        self.block_offset = 0;
        self.base_offset = 0;
        self.total = 0;
    }

    /// Pushes a frame onto the tail of the bytestream (`block_BytestreamPush`).
    pub fn push(&mut self, frame: VlcFrame) {
        self.total += frame.data.len();
        self.chunks.push_back(frame);
    }

    /// Returns the number of unread bytes remaining (`block_BytestreamRemaining`).
    pub fn remaining(&self) -> usize {
        self.total
            .saturating_sub(self.base_offset + self.block_offset)
    }

    /// Drops already-consumed head frames (`block_BytestreamFlush`).
    pub fn flush(&mut self) {
        while self.read_idx > 0 {
            if let Some(front) = self.chunks.pop_front() {
                self.total -= front.data.len();
                self.base_offset -= front.data.len();
            }
            self.read_idx -= 1;
        }

        while let Some(front) = self.chunks.front() {
            if front.data.len() == self.block_offset {
                self.total -= front.data.len();
                self.chunks.pop_front();
                self.block_offset = 0;
            } else {
                break;
            }
        }
    }

    /// Pops the trailing unconsumed block for caller re-entry (`block_BytestreamPop`).
    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();
        let len = self.chunks.len();
        if len == 0 {
            None
        } else if len == 1 {
            let mut frame = self.chunks.pop_front()?;
            if self.block_offset > 0 {
                frame.data.drain(..self.block_offset);
            }
            self.block_offset = 0;
            self.base_offset = 0;
            self.total = 0;
            self.read_idx = 0;
            Some(frame)
        } else {
            let frame = self.chunks.pop_back()?;
            self.total -= frame.data.len();
            Some(frame)
        }
    }

    /// Returns a mutable reference to the active read-head frame, if any.
    pub fn head_mut(&mut self) -> Option<&mut VlcFrame> {
        self.chunks.get_mut(self.read_idx)
    }

    /// Peeks `dst.len()` bytes starting at `offset` beyond the current read cursor
    /// (`block_PeekBytes` / `block_PeekOffsetBytes`).
    pub fn peek_offset_bytes(&self, offset: usize, dst: &mut [u8]) -> bool {
        if self.remaining() < offset.saturating_add(dst.len()) {
            return false;
        }

        let mut idx = self.read_idx;
        let mut chunk_off = self.block_offset;
        let mut to_skip = offset;

        while idx < self.chunks.len() {
            let buf_len = self.chunks[idx].data.len();
            let avail = buf_len.saturating_sub(chunk_off);
            if to_skip < avail {
                chunk_off += to_skip;
                break;
            }
            to_skip -= avail;
            chunk_off = 0;
            idx += 1;
        }

        let mut written = 0usize;
        while idx < self.chunks.len() && written < dst.len() {
            let src = &self.chunks[idx].data[chunk_off..];
            let copy = (dst.len() - written).min(src.len());
            dst[written..written + copy].copy_from_slice(&src[..copy]);
            written += copy;
            chunk_off = 0;
            idx += 1;
        }

        written == dst.len()
    }

    /// Advances the read cursor by `count` bytes (`block_SkipBytes` / `block_SkipByte`).
    pub fn skip_bytes(&mut self, count: usize) -> bool {
        if count == 0 {
            return true;
        }
        if self.remaining() < count {
            return false;
        }

        let mut size = count;
        let mut offset = self.block_offset;
        let mut idx = self.read_idx;
        while idx < self.chunks.len() {
            let buf_len = self.chunks[idx].data.len();
            let avail = buf_len - offset;
            let step = size.min(avail);
            size -= step;
            if size == 0 {
                self.read_idx = idx;
                self.block_offset = offset + step;
                return true;
            }
            self.base_offset += buf_len;
            offset = 0;
            idx += 1;
        }
        false
    }

    /// Finds the next 2-byte FLAC syncword starting at `*offset`
    /// (`block_FindStartcodeFromOffset` specialized for FLAC).
    pub fn find_startcode_from_offset(&self, offset: &mut usize) -> bool {
        const STARTCODE_LEN: usize = 2;

        let mut rem = (*offset).saturating_add(self.block_offset);
        let mut idx = self.read_idx;
        while idx < self.chunks.len() {
            let len = self.chunks[idx].data.len();
            if rem < len {
                break;
            }
            rem -= len;
            idx += 1;
        }

        if idx >= self.chunks.len() {
            return false;
        }

        let mut base: isize = (*offset as isize) - (rem as isize);
        let mut i_match = 0usize;
        let mut backup_idx = 0usize;
        let mut backup_pos = 0usize;
        let mut backup_base = 0isize;
        let mut pos = rem;

        while idx < self.chunks.len() {
            let buf = &self.chunks[idx].data;
            while pos < buf.len() {
                if i_match == 0 && (buf.len() - pos + 1) > STARTCODE_LEN {
                    if let Some(rel) = flac_startcode_helper(&buf[pos..]) {
                        *offset = (base + (pos + rel) as isize) as usize;
                        return true;
                    }
                    pos = buf.len() + 1 - STARTCODE_LEN;
                }

                if flac_startcode_matcher(buf[pos], i_match) {
                    if i_match == 0 {
                        backup_idx = idx;
                        backup_pos = pos;
                        backup_base = base;
                    }
                    if i_match + 1 == STARTCODE_LEN {
                        *offset = (base + pos as isize - i_match as isize) as usize;
                        return true;
                    }
                    i_match += 1;
                } else if i_match != 0 {
                    idx = backup_idx;
                    pos = backup_pos;
                    base = backup_base;
                    i_match = 0;
                    // Advance past failed first-byte candidate
                    pos += 1;
                    continue;
                }
                pos += 1;
            }
            base += buf.len() as isize;
            pos = 0;
            idx += 1;
        }

        *offset = (base - i_match as isize) as usize;
        false
    }
}

/// Pure-Rust FLAC audio packetizer (`decoder_sys_t` + `Open`/`Packetize`/`Flush`/`Close`).
#[derive(Debug, Clone)]
pub struct FlacPacketizer {
    state: PacketizerState,
    bytestream: FlacBytestream,
    offset: usize,

    stream_info: FlacStreamInfo,
    b_stream_info: bool,

    pts: DateTs,
    header_info: FlacHeaderInfo,

    last_frame_size: usize,
    crc: u16,
    buf_offset: usize,
    buf: Vec<u8>,

    next_block_flags: u32,

    fmt_in: FlacEsFormat,
    fmt_out: FlacEsFormat,
}

impl FlacPacketizer {
    /// Initializes a FLAC packetizer (`Open`).
    pub fn open(fmt_in: &FlacEsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_FLAC {
            return Err(VlcError::Generic("expected FLAC codec".to_string()));
        }

        let mut fmt_out = fmt_in.clone();
        fmt_out.codec = VLC_CODEC_FLAC;
        fmt_out.packetized = true;

        Ok(Self {
            state: PacketizerState::NoSync,
            bytestream: FlacBytestream::new(),
            offset: 0,
            stream_info: FlacStreamInfo::default(),
            b_stream_info: false,
            pts: DateTs::new(1, 1),
            header_info: FlacHeaderInfo::default(),
            last_frame_size: FLAC_FRAME_SIZE_MIN,
            crc: 0,
            buf_offset: 0,
            buf: Vec::new(),
            next_block_flags: 0,
            fmt_in: fmt_in.clone(),
            fmt_out,
        })
    }

    /// Resets synchronization and flushes buffered input (`Flush`).
    pub fn flush(&mut self) {
        self.state = PacketizerState::NoSync;
        self.offset = 0;
        self.pts.set(VLC_TICK_INVALID);
        self.bytestream.empty();
        self.buf_offset = 0;
        self.crc = 0;
        self.buf.clear();
    }

    /// Parses STREAMINFO from `fmt_in.extra` if present (`ProcessHeader`).
    pub fn process_header(&mut self) {
        let extra = if self.fmt_in.extra.len() > 8 && &self.fmt_in.extra[..4] == b"fLaC" {
            &self.fmt_in.extra[8..]
        } else {
            &self.fmt_in.extra[..]
        };

        if extra.len() < FLAC_STREAMINFO_SIZE {
            return;
        }

        if let Some(si) = flac_parse_stream_info(extra) {
            self.stream_info = si;
            self.b_stream_info = true;
            self.fmt_out.extra = extra.to_vec();
        }
    }

    /// Runs one step of the FLAC packetizer (`Packetize`).
    ///
    /// Pass `Some(&mut slot)` to feed an optional input frame and receive any
    /// unconsumed remainder back in `slot`, or pass `None` to drain at EOF.
    pub fn packetize(&mut self, mut block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let is_drain = block.is_none();
        let mut incoming: Option<VlcFrame> = None;

        if let Some(slot) = block.as_deref_mut() {
            if let Some(frame) = slot.take() {
                if (frame.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                    self.flush();
                    self.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                    if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                        return None;
                    }
                }
                incoming = Some(frame);
            }
        }

        if !self.b_stream_info {
            self.process_header();
        }

        if let Some(frame) = incoming {
            self.bytestream.push(frame);
        }

        loop {
            match self.state {
                PacketizerState::NoSync => {
                    if self.bytestream.find_startcode_from_offset(&mut self.offset) {
                        self.state = PacketizerState::Sync;
                    }

                    // First sync is now at bytestream head, offset == 0
                    self.bytestream.skip_bytes(self.offset);
                    self.bytestream.flush();
                    self.offset = 0;

                    if self.state != PacketizerState::Sync {
                        return None;
                    }
                    self.state = PacketizerState::Header;
                }

                PacketizerState::Sync => {
                    self.state = PacketizerState::Header;
                }

                PacketizerState::Header => {
                    let mut header = [0u8; FLAC_HEADER_SIZE_MAX];
                    if !self.bytestream.peek_offset_bytes(0, &mut header) {
                        return None;
                    }

                    let stream_info = self.b_stream_info.then_some(&self.stream_info);
                    let (ret, parsed) = flac_parse_sync_info(&header, stream_info, true);
                    let Some(header_info) = parsed else {
                        self.bytestream.skip_bytes(1);
                        self.offset = 0;
                        self.state = PacketizerState::NoSync;
                        continue;
                    };

                    if ret == 0 || !flac_check_frame_info(stream_info, &header_info) {
                        self.bytestream.skip_bytes(1);
                        self.offset = 0;
                        self.state = PacketizerState::NoSync;
                        continue;
                    }

                    self.header_info = header_info;
                    self.state = PacketizerState::NextSync;
                    self.offset = FLAC_FRAME_SIZE_MIN;
                    self.buf_offset = 0;
                    self.crc = 0;
                }

                PacketizerState::NextSync => {
                    if !self.bytestream.find_startcode_from_offset(&mut self.offset) {
                        let remain = self.bytestream.remaining();
                        if is_drain && remain > FLAC_FRAME_SIZE_MIN {
                            self.offset = remain;
                            self.state = PacketizerState::GetData;
                            continue;
                        }
                        return None;
                    }

                    let mut next_header = [0u8; FLAC_HEADER_SIZE_MAX];
                    if !self
                        .bytestream
                        .peek_offset_bytes(self.offset, &mut next_header)
                    {
                        return None;
                    }

                    let stream_info = self.b_stream_info.then_some(&self.stream_info);
                    let (ret, parsed) = flac_parse_sync_info(&next_header, stream_info, false);
                    let valid = ret != 0
                        && parsed
                            .as_ref()
                            .is_some_and(|h| flac_check_frame_info(stream_info, h));
                    if !valid {
                        self.offset += 1;
                        continue;
                    }

                    self.state = PacketizerState::GetData;
                }

                PacketizerState::GetData => {
                    if !is_drain
                        && self.b_stream_info
                        && (self.stream_info.min_framesize as usize) > self.offset
                    {
                        self.offset += 1;
                        self.state = PacketizerState::NextSync;
                        continue;
                    }

                    if self.b_stream_info
                        && (self.stream_info.max_framesize as usize) > FLAC_FRAME_SIZE_MIN
                        && (self.stream_info.max_framesize as usize) < self.offset
                    {
                        if !self.bytestream.skip_bytes(FLAC_HEADER_SIZE_MAX + 2) {
                            return None;
                        }
                        self.bytestream.flush();
                        self.crc = 0;
                        self.buf_offset = 0;
                        self.offset = 0;
                        self.state = PacketizerState::NoSync;
                        self.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                        continue;
                    }

                    if self.offset > self.buf.len() {
                        let min_alloc = self.last_frame_size.max(self.offset);
                        self.buf.resize(min_alloc, 0);
                    }

                    if !self.bytestream.peek_offset_bytes(
                        self.buf_offset,
                        &mut self.buf[self.buf_offset..self.offset],
                    ) {
                        return None;
                    }

                    self.crc = flac_crc16_slice(
                        self.crc,
                        &self.buf[self.buf_offset..self.offset - 2],
                    );

                    let stream_crc =
                        u16::from_be_bytes([self.buf[self.offset - 2], self.buf[self.offset - 1]]);
                    if stream_crc != self.crc {
                        self.crc = flac_crc16(self.crc, self.buf[self.offset - 2]);
                        self.crc = flac_crc16(self.crc, self.buf[self.offset - 1]);
                        self.buf_offset = self.offset;
                        self.offset += 1;
                        self.state = if is_drain {
                            PacketizerState::NoSync
                        } else {
                            PacketizerState::NextSync
                        };
                        continue;
                    }

                    self.buf.truncate(self.offset);
                    self.last_frame_size = self.offset;

                    self.bytestream.skip_bytes(self.offset);
                    self.bytestream.flush();
                    self.offset = 0;
                    self.crc = 0;
                    self.buf_offset = 0;

                    if self.bytestream.remaining() > 0 || is_drain {
                        self.state = PacketizerState::SendData;
                    } else {
                        self.state = PacketizerState::NoSync;
                        return None;
                    }
                }

                PacketizerState::SendData => {
                    self.fmt_out.audio_rate = self.header_info.rate;
                    self.fmt_out.audio_channels = self.header_info.channel_mask.count_ones();
                    self.fmt_out.audio_physical_channels = self.header_info.channel_mask;

                    if let Some(head) = self.bytestream.head_mut() {
                        if head.pts > self.pts.get() && head.pts != VLC_TICK_INVALID {
                            self.pts.init(self.header_info.rate, 1);
                            self.pts.set(head.pts);
                            head.pts = VLC_TICK_INVALID;
                        }
                    }

                    let data = std::mem::take(&mut self.buf);
                    let mut out = VlcFrame::new(data);
                    out.pts = self.pts.get();
                    out.dts = out.pts;
                    out.flags = self.next_block_flags;
                    self.next_block_flags = 0;

                    self.pts.increment(self.header_info.frame_length);
                    out.length = self.pts.get() - out.pts;

                    self.buf_offset = 0;
                    self.offset = 0;
                    self.state = PacketizerState::NoSync;

                    if let Some(slot) = block.as_deref_mut() {
                        *slot = self.bytestream.pop();
                    }

                    return Some(out);
                }

                PacketizerState::CustomFirst => {
                    return None;
                }
            }
        }
    }

    /// Convenience helper: drains all currently complete frames from an optional
    /// input block, leaving any partial tail buffered.
    pub fn push_and_collect(&mut self, block: VlcFrame) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        let mut slot = Some(block);
        while let Some(frame) = self.packetize(Some(&mut slot)) {
            out.push(frame);
            if slot.is_none() {
                break;
            }
        }
        out
    }

    /// Convenience helper: drains remaining buffered frames at EOF (`pp_block == NULL`).
    pub fn drain_all(&mut self) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        while let Some(frame) = self.packetize(None) {
            out.push(frame);
        }
        out
    }

    /// Returns the output elementary stream format.
    pub fn fmt_out(&self) -> &FlacEsFormat {
        &self.fmt_out
    }

    /// Returns parsed STREAMINFO if available.
    pub fn stream_info(&self) -> Option<&FlacStreamInfo> {
        self.b_stream_info.then_some(&self.stream_info)
    }

    /// Returns the most recently parsed frame header info.
    pub fn header_info(&self) -> &FlacHeaderInfo {
        &self.header_info
    }

    /// Returns the current packetizer state.
    pub fn state(&self) -> PacketizerState {
        self.state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_test_frame(frame_number: u8, payload: &[u8]) -> Vec<u8> {
        // Fixed blocksize (0), 192 samples (code 1), 44100 Hz (code 9),
        // stereo (code 1), 16-bit (code 4), reserved = 0.
        let mut frame = Vec::with_capacity(6 + payload.len() + 2);
        frame.push(0xFF);
        frame.push(0xF8);
        frame.push(0x19);
        frame.push(0x18);
        frame.push(frame_number & 0x7F);
        let crc8 = flac_crc8(&frame);
        frame.push(crc8);
        frame.extend_from_slice(payload);
        let crc16 = flac_crc16_slice(0, &frame);
        frame.extend_from_slice(&crc16.to_be_bytes());
        frame
    }

    #[test]
    fn test_crc_and_utf8() {
        let header = [0xFF, 0xF8, 0x19, 0x18, 0x00];
        let c8 = flac_crc8(&header);
        assert_ne!(c8, 0);
        // Appending CRC-8 to the message yields CRC-8 == 0
        let mut with_crc = header.to_vec();
        with_crc.push(c8);
        assert_eq!(flac_crc8(&with_crc), 0);

        let frame = build_test_frame(3, &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);
        assert_eq!(flac_crc16_slice(0, &frame), 0);

        assert_eq!(flac_read_utf8(&[0x7F]), Some((0x7F, 1)));
        assert_eq!(flac_read_utf8(&[0xC2, 0x80]), Some((0x80, 2)));
        assert_eq!(flac_read_utf8(&[0x80]), None);
    }

    #[test]
    fn test_stream_info_and_header_parsing() {
        // 34-byte STREAMINFO: min=192, max=192, min_frame=16, max_frame=4096,
        // rate=44100, channels=2, bps=16, total_samples=441000
        let mut si = [0u8; FLAC_STREAMINFO_SIZE];
        si[0..2].copy_from_slice(&192u16.to_be_bytes());
        si[2..4].copy_from_slice(&192u16.to_be_bytes());
        si[4..7].copy_from_slice(&[0x00, 0x00, 0x10]); // min_framesize = 16
        si[7..10].copy_from_slice(&[0x00, 0x10, 0x00]); // max_framesize = 4096
        // 20-bit rate (44100 = 0x0AC44), 3-bit (channels-1 = 1), 5-bit (bps-1 = 15), 36-bit total (441000)
        // [10..14]: 0x0A, 0xC4, 0x42, 0xF0
        si[10] = 0x0A;
        si[11] = 0xC4;
        si[12] = 0x42; // (4 << 4) | ((2-1) << 1) | 0
        si[13] = 0xF0; // (15 << 4) | 0
        si[14..18].copy_from_slice(&441_000u32.to_be_bytes());

        let parsed_si = flac_parse_stream_info(&si).expect("valid streaminfo");
        assert_eq!(parsed_si.min_blocksize, 192);
        assert_eq!(parsed_si.max_blocksize, 192);
        assert_eq!(parsed_si.sample_rate, 44_100);
        assert_eq!(parsed_si.channels, 2);
        assert_eq!(parsed_si.bits_per_sample, 16);
        assert_eq!(parsed_si.total_samples, 441_000);

        let frame = build_test_frame(0, &[0; 12]);
        let (status, hdr) = flac_parse_sync_info(&frame, Some(&parsed_si), true);
        assert_eq!(status, 1);
        let hdr = hdr.expect("valid header");
        assert_eq!(hdr.rate, 44_100);
        assert_eq!(hdr.channel_mask, AOUT_CHANS_2_0);
        assert_eq!(hdr.bits_per_sample, 16);
        assert_eq!(hdr.frame_length, 192);
        assert!(flac_check_frame_info(Some(&parsed_si), &hdr));
    }

    #[test]
    fn test_packetize_with_emulated_sync_and_drain() {
        let fmt_in = FlacEsFormat::default();
        let mut pkt = FlacPacketizer::open(&fmt_in).expect("open flac packetizer");

        // Frame 0 embeds an emulated sync header inside its payload so NEXT_SYNC
        // finds it and GET_DATA rejects it via CRC-16 before finding Frame 1.
        let mut payload0 = vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06];
        payload0.extend_from_slice(&[0xFF, 0xF8, 0x19, 0x18, 0x01, 0x00, 0x00, 0x00]);
        payload0.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
        let frame0 = build_test_frame(0, &payload0);
        let frame1 = build_test_frame(1, &[0x10; 16]);

        let mut combined = vec![0x00, 0x12, 0x34]; // leading garbage before sync
        combined.extend_from_slice(&frame0);
        combined.extend_from_slice(&frame1);

        let mut input = VlcFrame::new(combined);
        input.pts = VLC_TICK_0 + 5_000;

        let mut emitted = pkt.push_and_collect(input);
        emitted.extend(pkt.drain_all());

        assert_eq!(emitted.len(), 2);
        assert_eq!(emitted[0].data, frame0);
        assert_eq!(emitted[1].data, frame1);
        assert_eq!(emitted[0].pts, VLC_TICK_0 + 5_000);
        assert!(emitted[1].pts > emitted[0].pts);
        assert!(emitted[0].length > 0);
        assert_eq!(pkt.fmt_out().audio_rate, 44_100);
        assert_eq!(pkt.fmt_out().audio_channels, 2);
        assert!(pkt.fmt_out().packetized);
    }

    #[test]
    fn test_open_rejects_wrong_codec_and_flush_resets() {
        let mut bad_fmt = FlacEsFormat::default();
        bad_fmt.codec = VlcFourcc::from_bytes(*b"mp4a");
        assert!(FlacPacketizer::open(&bad_fmt).is_err());

        let mut pkt = FlacPacketizer::open(&FlacEsFormat::default()).expect("open");
        let mut corrupted = VlcFrame::new(vec![0xFF, 0xF8, 0x19, 0x18]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        let mut slot = Some(corrupted);
        assert!(pkt.packetize(Some(&mut slot)).is_none());
        assert_eq!(pkt.state(), PacketizerState::NoSync);
    }
}
