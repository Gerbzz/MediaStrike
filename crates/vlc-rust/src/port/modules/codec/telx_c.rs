//! Pure-Rust port of `videolan/vlc` `modules/codec/telx.c` — Minimalistic Teletext subtitles decoder.
//!
//! Upstream source: `modules/codec/telx.c`
//! Copyright (C) 2007 Vincent Penne
//! Some code converted from ProjectX java dvb decoder (c) 2001-2005 by dvb.matt
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).

#![allow(dead_code)]

use crate::prelude::*;

/// FourCC for Teletext subtitle streams (`VLC_CODEC_TELETEXT`).
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");

/// Subpicture bottom alignment flag (`SUBPICTURE_ALIGN_BOTTOM`).
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x08;

/// Module option keys and descriptions from `modules/codec/telx.c`.
pub const CFG_OVERRIDE_PAGE: &str = "telx-override-page";
pub const OVERRIDE_PAGE_TEXT: &str = "Override page";
pub const OVERRIDE_PAGE_LONGTEXT: &str = "Override the indicated page, try this if your subtitles don't appear (-1 = autodetect from TS, 0 = autodetect from teletext, >0 = actual page number, usually 888 or 889).";

pub const CFG_IGNORE_SUB_FLAG: &str = "telx-ignore-subtitle-flag";
pub const IGNORE_SUB_FLAG_TEXT: &str = "Ignore subtitle flag";
pub const IGNORE_SUB_FLAG_LONGTEXT: &str =
    "Ignore the subtitle flag, try this if your subtitles don't appear.";

pub const CFG_FRENCH_WORKAROUND: &str = "telx-french-workaround";
pub const FRENCH_WORKAROUND_TEXT: &str = "Workaround for France";
pub const FRENCH_WORKAROUND_LONGTEXT: &str = "Some French channels do not flag their subtitling pages correctly due to a historical interpretation mistake. Try using this wrong interpretation if your subtitles don't appear.";

/// Teletext page header control flags (EN 300 706).
pub const FLAG_ERASE_PAGE: u32 = 0x000080;
pub const FLAG_NEWSFLASH: u32 = 0x004000;
pub const FLAG_SUBTITLE: u32 = 0x008000;
pub const FLAG_SUPPRESS_HEADER: u32 = 0x010000;
pub const FLAG_UPDATE: u32 = 0x020000;
pub const FLAG_INTERRUPTED: u32 = 0x040000;
pub const FLAG_INHIBIT_DISPLAY: u32 = 0x080000;
pub const FLAG_MAGAZINE_SERIAL: u32 = 0x100000;
pub const FLAG_FRAGMENT: u32 = 0x200000;
pub const FLAG_PARTIAL_PAGE: u32 = 0x400000;

/// National character replacement tables indexed by character set bits and
/// empirical extended slots (`0x23, 0x24, 0x40, 0x5b..=0x60, 0x7b..=0x7e`,
/// followed by `0x08..=0x0f`).
pub const PPI_NATIONAL_SUBSETS: [[u16; 20]; 13] = [
    // english, 000
    [
        0x00a3, 0x0024, 0x0040, 0x00ab, 0x00bd, 0x00bb, 0x005e, 0x0023, 0x002d, 0x00bc, 0x00a6,
        0x00be, 0x00f7, 0, 0, 0, 0, 0, 0, 0,
    ],
    // french, 001
    [
        0x00e9, 0x00ef, 0x00e0, 0x00eb, 0x00ea, 0x00f9, 0x00ee, 0x0023, 0x00e8, 0x00e2, 0x00f4,
        0x00fb, 0x00e7, 0, 0x00eb, 0, 0x00ef, 0, 0, 0,
    ],
    // swedish, finnish, hungarian, 010
    [
        0x0023, 0x00a4, 0x00c9, 0x00c4, 0x00d6, 0x00c5, 0x00dc, 0x005f, 0x00e9, 0x00e4, 0x00f6,
        0x00e5, 0x00fc, 0, 0, 0, 0, 0, 0, 0,
    ],
    // czech, slovak, 011
    [
        0x0023, 0x016f, 0x010d, 0x0165, 0x017e, 0x00fd, 0x00ed, 0x0159, 0x00e9, 0x00e1, 0x011b,
        0x00fa, 0x0161, 0, 0, 0, 0, 0, 0, 0,
    ],
    // german, 100
    [
        0x0023, 0x0024, 0x00a7, 0x00c4, 0x00d6, 0x00dc, 0x005e, 0x005f, 0x00b0, 0x00e4, 0x00f6,
        0x00fc, 0x00df, 0, 0, 0, 0, 0, 0, 0,
    ],
    // portuguese, spanish, 101
    [
        0x00e7, 0x0024, 0x00a1, 0x00e1, 0x00e9, 0x00ed, 0x00f3, 0x00fa, 0x00bf, 0x00fc, 0x00f1,
        0x00e8, 0x00e0, 0, 0, 0, 0, 0, 0, 0,
    ],
    // italian, 110
    [
        0x00a3, 0x0024, 0x00e9, 0x00b0, 0x00e7, 0x00bb, 0x005e, 0x0023, 0x00f9, 0x00e0, 0x00f2,
        0x00e8, 0x00ec, 0, 0, 0, 0, 0, 0, 0,
    ],
    // rumanian, 111
    [
        0x0023, 0x00a4, 0x0162, 0x00c2, 0x015e, 0x0102, 0x00ce, 0x0131, 0x0163, 0x00e2, 0x015f,
        0x0103, 0x00ee, 0, 0, 0, 0, 0, 0, 0,
    ],
    // lettish, lithuanian, 1000
    [
        0x0023, 0x0024, 0x0160, 0x0117, 0x0119, 0x017d, 0x010d, 0x016b, 0x0161, 0x0105, 0x0173,
        0x017e, 0x012f, 0, 0, 0, 0, 0, 0, 0,
    ],
    // polish, 1001
    [
        0x0023, 0x0144, 0x0105, 0x005a, 0x015a, 0x0141, 0x0107, 0x00f3, 0x0119, 0x017c, 0x015b,
        0x0142, 0x017a, 0, 0, 0, 0, 0, 0, 0,
    ],
    // serbian, croatian, slovenian, 1010
    [
        0x0023, 0x00cb, 0x010c, 0x0106, 0x017d, 0x0110, 0x0160, 0x00eb, 0x010d, 0x0107, 0x017e,
        0x0111, 0x0161, 0, 0, 0, 0, 0, 0, 0,
    ],
    // estonian, 1011
    [
        0x0023, 0x00f5, 0x0160, 0x00c4, 0x00d6, 0x017e, 0x00dc, 0x00d5, 0x0161, 0x00e4, 0x00f6,
        0x017e, 0x00fc, 0, 0, 0, 0, 0, 0, 0,
    ],
    // turkish, 1100
    [
        0x0054, 0x011f, 0x0130, 0x015e, 0x00d6, 0x00c7, 0x00dc, 0x011e, 0x0131, 0x015f, 0x00f6,
        0x00e7, 0x00fc, 0, 0, 0, 0, 0, 0, 0,
    ],
];

/// Teletext elementary stream descriptor passed into [`TelxDecoder::open`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelxFormatIn {
    pub codec: VlcFourcc,
    pub magazine: i32,
    pub page: i32,
}

impl Default for TelxFormatIn {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_TELETEXT,
            magazine: 8,
            page: 0x88,
        }
    }
}

/// Configuration options for the Teletext subtitle decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TelxConfig {
    pub override_page: i32,
    pub ignore_sub_flag: bool,
    pub french_workaround: bool,
}

impl Default for TelxConfig {
    fn default() -> Self {
        Self {
            override_page: -1,
            ignore_sub_flag: false,
            french_workaround: false,
        }
    }
}

/// Decoded subpicture text region (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelxSubpictureRegion {
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub i_align: i32,
    pub i_x: i32,
    pub i_y: i32,
    pub text: String,
}

/// Decoded Teletext subpicture unit (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelxSubpicture {
    pub regions: Vec<TelxSubpictureRegion>,
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemer: bool,
}

/// Reverse the bit order of the low 8 bits (`bytereverse` in `telx.c`).
#[inline]
pub const fn bytereverse(n: i32) -> u8 {
    let mut b = (n & 0xff) as u8;
    b = ((b >> 1) & 0x55) | ((b << 1) & 0xaa);
    b = ((b >> 2) & 0x33) | ((b << 2) & 0xcc);
    b = ((b >> 4) & 0x0f) | ((b << 4) & 0xf0);
    b
}

/// Decode a Hamming 8/4 encoded byte, returning `0..=15` or `-1` on error.
#[inline]
pub const fn hamming_8_4(a: u8) -> i32 {
    match a {
        0xA8 => 0,
        0x0B => 1,
        0x26 => 2,
        0x85 => 3,
        0x92 => 4,
        0x31 => 5,
        0x1C => 6,
        0xBF => 7,
        0x40 => 8,
        0xE3 => 9,
        0xCE => 10,
        0x6D => 11,
        0x7A => 12,
        0xD9 => 13,
        0xF4 => 14,
        0x57 => 15,
        _ => -1,
    }
}

/// Convert a UCS-2 codepoint into UTF-8 bytes, returning `(buffer, len)`.
#[inline]
pub fn to_utf8(ch: u16) -> ([u8; 4], usize) {
    let mut res = [0u8; 4];
    if ch >= 0x80 {
        if ch >= 0x800 {
            res[0] = ((ch >> 12) | 0xE0) as u8;
            res[1] = (((ch >> 6) & 0x3F) | 0x80) as u8;
            res[2] = ((ch & 0x3F) | 0x80) as u8;
            (res, 3)
        } else {
            res[0] = ((ch >> 6) | 0xC0) as u8;
            res[1] = ((ch & 0x3F) | 0x80) as u8;
            (res, 2)
        }
    } else {
        res[0] = ch as u8;
        (res, 1)
    }
}

fn truncate_to_c_buf(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_owned();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

/// Teletext subtitle decoder state (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct TelxDecoder {
    pub i_align: i32,
    pub b_is_subtitle: [bool; 9],
    pub lines: [String; 32],
    pub prev_text: String,
    pub prev_pts: VlcTick,
    pub i_page: [i32; 9],
    pub b_erase: [bool; 9],
    pub active_national_set: [usize; 9],
    pub i_wanted_page: i32,
    pub i_wanted_magazine: i32,
    pub b_ignore_sub_flag: bool,
}

impl TelxDecoder {
    /// Open and configure the Teletext decoder (`Open` in `telx.c`).
    pub fn open(fmt_in: &TelxFormatIn, config: &TelxConfig) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_TELETEXT {
            return Err(VlcError::Generic(format!(
                "unsupported codec {}, expected telx",
                fmt_in.codec
            )));
        }

        let i_val = config.override_page;
        let (i_wanted_magazine, i_wanted_page) = if i_val == -1
            && (0..9).contains(&fmt_in.magazine)
            && (fmt_in.magazine != 1 || fmt_in.page != 0)
        {
            let mag = fmt_in.magazine;
            let mut page = fmt_in.page;
            if page < 100 && (config.french_workaround || (page % 16) >= 10) {
                page = (page / 10) * 16 + (page % 10);
            }
            (mag, page)
        } else if i_val <= 0 {
            (-1, -1)
        } else {
            let mag = i_val / 100;
            let page = (((i_val % 100) / 10) << 4) | ((i_val % 100) % 10);
            (mag, page)
        };

        Ok(Self {
            i_align: 0,
            b_is_subtitle: [false; 9],
            lines: std::array::from_fn(|_| String::new()),
            prev_text: String::new(),
            prev_pts: VLC_TICK_INVALID,
            i_page: [0; 9],
            b_erase: [false; 9],
            active_national_set: [1; 9],
            i_wanted_page,
            i_wanted_magazine,
            b_ignore_sub_flag: config.ignore_sub_flag,
        })
    }

    /// Decode a Teletext packet byte slice into a UTF-8 `String` (`decode_string`).
    ///
    /// Mirrors the `res_len` buffer bound from C: writes at most `res_len - 2` bytes.
    pub fn decode_string(&self, res_len: usize, magazine: usize, packet: &[u8]) -> String {
        let mut out_bytes = Vec::with_capacity(res_len.min(packet.len().saturating_mul(3)));
        let national_idx = self.active_national_set.get(magazine).copied().unwrap_or(1);
        let national = &PPI_NATIONAL_SUBSETS[national_idx.min(PPI_NATIONAL_SUBSETS.len() - 1)];
        let max_bytes = res_len.saturating_sub(1);

        let mut i = 0usize;
        while i < packet.len() {
            let input = bytereverse(packet[i] as i32) & 0x7f;
            let mut out: u16 = 32;

            match input {
                0x23 => out = national[0],
                0x24 => out = national[1],
                0x40 => out = national[2],
                0x5b => out = national[3],
                0x5c => out = national[4],
                0x5d => out = national[5],
                0x5e => out = national[6],
                0x5f => out = national[7],
                0x60 => out = national[8],
                0x7b => out = national[9],
                0x7c => out = national[10],
                0x7d => out = national[11],
                0x7e => out = national[12],
                0x0d => {
                    while i + 1 < packet.len() && (bytereverse(packet[i + 1] as i32) & 0x7f) != 0x0b
                    {
                        i += 1;
                    }
                    i += 2;
                }
                0x08..=0x0f => {
                    out = national[13 + (input as usize) - 8];
                }
                33..=0x7e => {
                    out = input as u16;
                }
                _ => {}
            }

            if out == 0 {
                out = 32;
            }

            let (utf8, l) = to_utf8(out);
            if out_bytes.len() + l < max_bytes {
                out_bytes.extend_from_slice(&utf8[..l]);
            }

            i += 1;
        }

        String::from_utf8(out_bytes).unwrap_or_default()
    }

    fn decode_page_header_packet(&mut self, packet: &[u8], magazine: usize) -> bool {
        if packet.len() < 40 || magazine >= 9 {
            return false;
        }

        let mut flag: u32 = 0;
        for a in 0..6 {
            let nibble = 0xF & (bytereverse(hamming_8_4(packet[8 + a])) >> 4);
            flag |= (nibble as u32) << (a * 4);
        }

        self.i_page[magazine] = ((0xF0 & bytereverse(hamming_8_4(packet[7])))
            | (0x0F & (bytereverse(hamming_8_4(packet[6])) >> 4)))
            as i32;

        let line = self.decode_string((40 - 14) * 3 + 1, magazine, &packet[14..40]);

        self.active_national_set[magazine] = (7 & (flag >> 21)) as usize;

        let mut subtitles_flags = FLAG_SUBTITLE;
        if !self.b_ignore_sub_flag && self.i_wanted_magazine != 0x07 {
            subtitles_flags |= FLAG_SUPPRESS_HEADER;
        }

        self.b_is_subtitle[magazine] = (flag & subtitles_flags) == subtitles_flags;

        if (self.i_wanted_page != -1 && self.i_page[magazine] != self.i_wanted_page)
            || !self.b_is_subtitle[magazine]
        {
            return false;
        }

        self.b_erase[magazine] = (flag & FLAG_ERASE_PAGE) != 0;

        if self.b_erase[magazine] {
            self.b_erase[magazine] = false;
            for i in 1..32 {
                if !self.lines[i].is_empty() {
                    self.lines[i].clear();
                }
            }
        }

        if line != self.lines[0] {
            self.lines[0] = truncate_to_c_buf(&line, 127);
        }

        true
    }

    fn decode_packet_x1_x23(
        &mut self,
        packet: &[u8],
        magazine: usize,
        row: usize,
        pts: VlcTick,
    ) -> bool {
        if packet.len() < 46 || magazine >= 9 || row >= 32 {
            return false;
        }

        let mut b_update = false;

        if self.i_wanted_page == -1 && self.i_page[magazine] > 0x99 {
            return false;
        }

        let line = self.decode_string(40 * 3 + 1, magazine, &packet[6..46]);
        let trimmed = line.trim_matches(' ');

        if trimmed != self.lines[row] {
            self.lines[row] = truncate_to_c_buf(trimmed, 127);
            b_update = true;
        }

        if !trimmed.is_empty() {
            self.prev_pts = pts;
        }

        b_update
    }

    fn decode_packet_x25(&mut self, packet: &[u8], magazine: usize) -> bool {
        if packet.len() < 46 || magazine >= 9 {
            return false;
        }

        let line = self.decode_string(40 * 3 + 1, magazine, &packet[6..46]);
        if line != self.lines[0] {
            self.lines[0] = truncate_to_c_buf(&line, 127);
        }

        false
    }

    fn decode_normal_packet(
        &mut self,
        packet: &[u8],
        magazine: usize,
        row: usize,
        pts: VlcTick,
    ) -> bool {
        if magazine >= 9 {
            return false;
        }

        if (self.i_wanted_page != -1 && self.i_page[magazine] != self.i_wanted_page)
            || !self.b_is_subtitle[magazine]
        {
            return false;
        }

        if row < 24 {
            self.decode_packet_x1_x23(packet, magazine, row, pts)
        } else if row == 25 {
            self.decode_packet_x25(packet, magazine)
        } else {
            false
        }
    }

    /// Decode a Teletext `VlcFrame` into an optional [`TelxSubpicture`] (`Decode` in `telx.c`).
    pub fn decode(&mut self, frame: Option<&VlcFrame>) -> VlcResult<Option<TelxSubpicture>> {
        let Some(block) = frame else {
            return Ok(None);
        };

        let mut b_update = false;
        let mut offset = 1usize;
        while offset + 46 <= block.data.len() {
            let packet = &block.data[offset..offset + 46];
            offset += 46;

            if packet[0] == 0xFF {
                continue;
            }

            let mpag = (hamming_8_4(packet[4]) << 4) | hamming_8_4(packet[5]);
            if mpag < 0 {
                continue;
            }

            let row_byte = bytereverse(mpag);
            let magazine = if (7 & row_byte) == 0 {
                8
            } else {
                (7 & row_byte) as usize
            };
            let row = (row_byte >> 3) as usize;

            if self.i_wanted_page != -1 && (magazine as i32) != self.i_wanted_magazine {
                continue;
            }

            if row == 0 {
                b_update |= self.decode_page_header_packet(packet, magazine);
            } else if row < 26 {
                b_update |= self.decode_normal_packet(packet, magazine, row, block.pts);
            }
        }

        if !b_update {
            return Ok(None);
        }

        const MAX_TEXT_BYTES: usize = 511;
        let mut text = String::new();
        for i in 1..24 {
            let line = &self.lines[i];
            let avail = MAX_TEXT_BYTES.saturating_sub(text.len());
            let mut l = line.len().min(avail);
            while l > 0 && !line.is_char_boundary(l) {
                l -= 1;
            }
            if l > 0 {
                text.push_str(&line[..l]);
                if MAX_TEXT_BYTES.saturating_sub(text.len()) > 0 {
                    text.push('\n');
                }
            }
        }

        if text == self.prev_text {
            return Ok(None);
        }

        self.prev_text = text.clone();

        let region = TelxSubpictureRegion {
            b_absolute: false,
            b_in_window: false,
            i_align: SUBPICTURE_ALIGN_BOTTOM | self.i_align,
            i_x: if self.i_align != 0 { 20 } else { 0 },
            i_y: 10,
            text,
        };

        Ok(Some(TelxSubpicture {
            regions: vec![region],
            i_start: block.pts,
            i_stop: block.pts.saturating_add(block.length),
            b_ephemer: block.length == 0,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HAMMING_TABLE: [u8; 16] = [
        0xA8, 0x0B, 0x26, 0x85, 0x92, 0x31, 0x1C, 0xBF, 0x40, 0xE3, 0xCE, 0x6D, 0x7A, 0xD9, 0xF4,
        0x57,
    ];

    fn encode_teletext_byte(ascii: u8) -> u8 {
        bytereverse((ascii & 0x7f) as i32)
    }

    fn make_mpag_bytes(magazine: u8, row: u8) -> (u8, u8) {
        let mag_bits = magazine & 0x07;
        let mpag_raw = (row << 3) | mag_bits;
        let mpag = bytereverse(mpag_raw as i32);
        let hi = HAMMING_TABLE[((mpag >> 4) & 0x0f) as usize];
        let lo = HAMMING_TABLE[(mpag & 0x0f) as usize];
        (hi, lo)
    }

    fn make_header_packet(magazine: u8, page: u8, flags: u32) -> [u8; 46] {
        let mut pkt = [encode_teletext_byte(b' '); 46];
        pkt[0] = 0x02;
        pkt[1] = 0x2C;
        pkt[2] = 0x00;
        pkt[3] = 0x00;
        let (b4, b5) = make_mpag_bytes(magazine, 0);
        pkt[4] = b4;
        pkt[5] = b5;

        let units_nib = bytereverse((page & 0x0f) as i32) >> 4;
        let tens_nib = bytereverse(((page >> 4) & 0x0f) as i32) >> 4;
        pkt[6] = HAMMING_TABLE[units_nib as usize];
        pkt[7] = HAMMING_TABLE[tens_nib as usize];

        for a in 0..6 {
            let val = ((flags >> (a * 4)) & 0x0f) as u8;
            let nib = bytereverse(val as i32) >> 4;
            pkt[8 + a] = HAMMING_TABLE[nib as usize];
        }
        pkt
    }

    fn make_text_packet(magazine: u8, row: u8, text: &[u8]) -> [u8; 46] {
        let mut pkt = [encode_teletext_byte(b' '); 46];
        pkt[0] = 0x02;
        pkt[1] = 0x2C;
        pkt[2] = 0x00;
        pkt[3] = 0x00;
        let (b4, b5) = make_mpag_bytes(magazine, row);
        pkt[4] = b4;
        pkt[5] = b5;
        for (idx, &ch) in text.iter().take(40).enumerate() {
            pkt[6 + idx] = encode_teletext_byte(ch);
        }
        pkt
    }

    #[test]
    fn test_bytereverse_and_hamming() {
        assert_eq!(bytereverse(0x00), 0x00);
        assert_eq!(bytereverse(0xFF), 0xFF);
        assert_eq!(bytereverse(0x01), 0x80);
        assert_eq!(bytereverse(-1), 0xFF);

        for (expected, &code) in HAMMING_TABLE.iter().enumerate() {
            assert_eq!(hamming_8_4(code), expected as i32);
        }
        assert_eq!(hamming_8_4(0x00), -1);
        assert_eq!(hamming_8_4(0xFF), -1);
    }

    #[test]
    fn test_to_utf8_and_decode_string() {
        assert_eq!(to_utf8(b'A' as u16), ([b'A', 0, 0, 0], 1));
        assert_eq!(to_utf8(0x00e9), ([0xC3, 0xA9, 0, 0], 2));
        assert_eq!(to_utf8(0x20AC), ([0xE2, 0x82, 0xAC, 0], 3));

        let dec = TelxDecoder::open(&TelxFormatIn::default(), &TelxConfig::default()).unwrap();
        // Magazine 1..8 defaults to French subset (index 1):
        // 0x23 -> U+00E9 ('é'), 0x09 -> U+00EB ('ë'), 0x0d ... 0x0b 0x0b -> skipped as single space
        let raw = [
            encode_teletext_byte(0x23),
            encode_teletext_byte(0x09),
            encode_teletext_byte(0x0d),
            encode_teletext_byte(b'X'),
            encode_teletext_byte(0x0b),
            encode_teletext_byte(0x0b),
            encode_teletext_byte(b'Z'),
        ];
        let s = dec.decode_string(40 * 3 + 1, 8, &raw);
        assert_eq!(s, "éë Z");
    }

    #[test]
    fn test_open_page_selection_and_french_workaround() {
        let bad_fmt = TelxFormatIn {
            codec: VlcFourcc::from_bytes(*b"subt"),
            magazine: 8,
            page: 0x88,
        };
        assert!(TelxDecoder::open(&bad_fmt, &TelxConfig::default()).is_err());

        let dec_override = TelxDecoder::open(
            &TelxFormatIn::default(),
            &TelxConfig {
                override_page: 888,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(dec_override.i_wanted_magazine, 8);
        assert_eq!(dec_override.i_wanted_page, 0x88);

        let dec_auto = TelxDecoder::open(
            &TelxFormatIn::default(),
            &TelxConfig {
                override_page: 0,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(dec_auto.i_wanted_magazine, -1);
        assert_eq!(dec_auto.i_wanted_page, -1);

        let dec_french = TelxDecoder::open(
            &TelxFormatIn {
                codec: VLC_CODEC_TELETEXT,
                magazine: 8,
                page: 89,
            },
            &TelxConfig {
                override_page: -1,
                ignore_sub_flag: false,
                french_workaround: true,
            },
        )
        .unwrap();
        assert_eq!(dec_french.i_wanted_magazine, 8);
        assert_eq!(dec_french.i_wanted_page, 0x89);
    }

    #[test]
    fn test_decode_header_and_subtitle_packet() {
        let mut dec = TelxDecoder::open(&TelxFormatIn::default(), &TelxConfig::default()).unwrap();

        let header = make_header_packet(
            8,
            0x88,
            FLAG_SUBTITLE | FLAG_SUPPRESS_HEADER | FLAG_ERASE_PAGE,
        );
        let row1 = make_text_packet(8, 1, b"   Hello World   ");

        let mut data = vec![0x10]; // data_identifier byte at offset 0
        data.extend_from_slice(&header);
        data.extend_from_slice(&row1);

        let mut frame = VlcFrame::new(data);
        frame.pts = vlc_tick_from_sec(10);
        frame.length = vlc_tick_from_ms(2000);

        let spu = dec
            .decode(Some(&frame))
            .expect("decode succeeds")
            .expect("subpicture emitted");
        assert_eq!(spu.i_start, vlc_tick_from_sec(10));
        assert_eq!(spu.i_stop, vlc_tick_from_sec(12));
        assert!(!spu.b_ephemer);
        assert_eq!(spu.regions.len(), 1);
        assert_eq!(spu.regions[0].i_align, SUBPICTURE_ALIGN_BOTTOM);
        assert_eq!(spu.regions[0].text, "Hello World\n");

        // Identical frame should not re-emit duplicate subpicture.
        assert!(dec.decode(Some(&frame)).unwrap().is_none());

        // Drain call (None) returns Ok(None).
        assert!(dec.decode(None).unwrap().is_none());
    }
}
