//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/pes.h` (PES Packet helpers).
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/pes.h`
//! - Copyright (C) 2004-2015 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// 90 kHz MPEG-TS/PS timestamp type (`ts_90khz_t` from `modules/demux/mpeg/timestamps.h`).
pub type Ts90Khz = i64;

/// Invalid 90 kHz timestamp sentinel (`TS_90KHZ_INVALID` from `modules/demux/mpeg/timestamps.h`).
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

pub const STREAM_ID_PROGRAM_STREAM_MAP: u8 = 0xBC;
pub const STREAM_ID_PRIVATE_STREAM_1: u8 = 0xBD;
pub const STREAM_ID_PADDING: u8 = 0xBE;
pub const STREAM_ID_PRIVATE_STREAM_2: u8 = 0xBF;
pub const STREAM_ID_AUDIO_STREAM_0: u8 = 0xC0;
pub const STREAM_ID_VIDEO_STREAM_0: u8 = 0xE0;
pub const STREAM_ID_ECM: u8 = 0xF0;
pub const STREAM_ID_EMM: u8 = 0xF1;
pub const STREAM_ID_DSM_CC: u8 = 0xF2;
pub const STREAM_ID_H222_1_TYPE_E: u8 = 0xF8;
pub const STREAM_ID_METADATA_STREAM: u8 = 0xFC;
pub const STREAM_ID_EXTENDED_STREAM_ID: u8 = 0xFD;
pub const STREAM_ID_PROGRAM_STREAM_DIRECTORY: u8 = 0xFF;

/// Decodes a 33-bit MPEG-2 PTS/DTS timestamp from a 5-byte PES timestamp field (`GetPESTimestamp`).
///
/// The 5-byte field is expected to be prefixed by 4 bits (`0010` or `0011`).
/// Returns `TS_90KHZ_INVALID` if `data.len() < 5`.
#[inline]
pub fn get_pes_timestamp(data: &[u8]) -> Ts90Khz {
    if data.len() < 5 {
        return TS_90KHZ_INVALID;
    }

    (((data[0] & 0x0e) as Ts90Khz) << 29)
        | ((data[1] as Ts90Khz) << 22)
        | (((data[2] & 0xfe) as Ts90Khz) << 14)
        | ((data[3] as Ts90Khz) << 7)
        | ((data[4] >> 1) as Ts90Khz)
}

/// Validates marker bits and prefix flags, then extracts a 33-bit PES timestamp (`ExtractPESTimestamp`).
///
/// `flags` corresponds to `0b0010`, `0b0011`, or `0b0001`.
#[inline]
pub fn extract_pes_timestamp(data: &[u8], flags: u8) -> Option<Ts90Khz> {
    if data.len() < 5 {
        return None;
    }

    // !warn broken muxers set incorrect flags. see #17773 and #19140
    // check marker bits, and flags = b 0010, 0011 or 0001
    if (data[0] & 0xC1) != 0x01
        || (data[2] & 0x01) != 0x01
        || (data[4] & 0x01) != 0x01
        || (data[0] & 0x30) == 0 // at least needs one bit
        || (data[0] >> 5) > flags // needs flags 1x => 1x or flags 01 => 01
    {
        return None;
    }

    Some(get_pes_timestamp(data))
}

/// Decodes a Program Stream SCR timestamp as defined in H.222 2.5.3.2 (`ExtractPackHeaderTimestamp`).
///
/// The 5-byte field is expected to be prefixed by 2 bits `01`.
/// Returns `TS_90KHZ_INVALID` if `data.len() < 5`.
#[inline]
pub fn extract_pack_header_timestamp(data: &[u8]) -> Ts90Khz {
    if data.len() < 5 {
        return TS_90KHZ_INVALID;
    }

    (((data[0] & 0x38) as Ts90Khz) << 27)
        | (((data[0] & 0x03) as Ts90Khz) << 28)
        | ((data[1] as Ts90Khz) << 20)
        | (((data[2] & 0xf8) as Ts90Khz) << 12)
        | (((data[2] & 0x03) as Ts90Khz) << 13)
        | ((data[3] as Ts90Khz) << 5)
        | ((data[4] >> 3) as Ts90Khz)
}

/// Parsed MPEG PES header fields (`ts_pes_header_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TsPesHeader {
    pub dts: Ts90Khz,
    pub pts: Ts90Khz,
    pub stream_id: u8,
    pub scrambling: bool,
    pub size: usize,
}

impl Default for TsPesHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl TsPesHeader {
    /// Creates an initialized `TsPesHeader` with invalid timestamps and zeroed fields.
    #[inline]
    pub const fn new() -> Self {
        Self {
            dts: TS_90KHZ_INVALID,
            pts: TS_90KHZ_INVALID,
            stream_id: 0,
            scrambling: false,
            size: 0,
        }
    }

    /// Resets all header fields to their initial state (`ts_pes_header_init`).
    #[inline]
    pub fn init(&mut self) {
        *self = Self::new();
    }
}

/// Parses an MPEG-1 or MPEG-2 PES header into a newly initialized [`TsPesHeader`].
#[inline]
pub fn parse_pes_header(header: &[u8]) -> VlcResult<TsPesHeader> {
    let mut out = TsPesHeader::new();
    parse_pes_header_into(header, &mut out)?;
    Ok(out)
}

/// Parses an MPEG-1 or MPEG-2 PES header into an existing [`TsPesHeader`] (`ParsePESHeader`).
///
/// Callers expecting clean defaults should initialize `out` via [`TsPesHeader::init`] beforehand.
pub fn parse_pes_header_into(header: &[u8], h: &mut TsPesHeader) -> VlcResult<()> {
    let i_header = header.len();
    let mut i_skip: usize;

    if i_header < 9 {
        return Err(VlcError::Generic("PES header shorter than 9 bytes".to_owned()));
    }

    if header[0] != 0 || header[1] != 0 || header[2] != 1 {
        return Err(VlcError::Generic("invalid PES start code prefix".to_owned()));
    }

    h.stream_id = header[3];

    match header[3] {
        STREAM_ID_PROGRAM_STREAM_MAP
        | STREAM_ID_PADDING
        | STREAM_ID_PRIVATE_STREAM_2
        | STREAM_ID_ECM
        | STREAM_ID_EMM
        | STREAM_ID_PROGRAM_STREAM_DIRECTORY
        | STREAM_ID_DSM_CC
        | STREAM_ID_H222_1_TYPE_E => {
            i_skip = 6;
            h.scrambling = false;
        }
        _ => {
            if (header[6] & 0xC0) == 0x80 {
                // MPEG-2 PES:
                // 9 = syncword(3), stream ID(1), length(2), MPEG2 PES(1), flags(1), header_len(1)
                // header[8] = header_len(1)
                i_skip = (header[8] as usize) + 9;

                h.scrambling = (header[6] & 0x30) != 0;

                if (header[7] & 0x80) != 0 {
                    // has PTS
                    if i_header >= 9 + 5 {
                        if let Some(pts) = extract_pes_timestamp(&header[9..], header[7] >> 6) {
                            h.pts = pts;
                        }
                    }

                    if (header[7] & 0x40) != 0 && i_header >= 14 + 5 {
                        // has DTS
                        if let Some(dts) = extract_pes_timestamp(&header[14..], 0x01) {
                            h.dts = dts;
                        }
                    }
                }
            } else {
                // Undocumented MPEG-1 packet path kept for compatibility with legacy PS/TS streams.
                i_skip = 6;
                h.scrambling = false;

                while i_skip < 23 && header[i_skip] == 0xff {
                    i_skip += 1;
                    if i_header < i_skip + 1 {
                        return Err(VlcError::Generic("truncated MPEG-1 PES stuffing".to_owned()));
                    }
                }
                if i_skip == 23 {
                    return Err(VlcError::Generic("too much MPEG-1 stuffing".to_owned()));
                }

                // Skip STD buffer size
                if (header[i_skip] & 0xC0) == 0x40 {
                    i_skip += 2;
                }

                if i_header < i_skip + 1 {
                    return Err(VlcError::Generic("truncated MPEG-1 PES header".to_owned()));
                }

                if (header[i_skip] & 0x20) != 0 {
                    if i_header >= i_skip + 5 {
                        if let Some(pts) =
                            extract_pes_timestamp(&header[i_skip..], header[i_skip] >> 4)
                        {
                            h.pts = pts;
                        }
                    }

                    if (header[i_skip] & 0x10) != 0 && i_header >= i_skip + 10 {
                        // has DTS
                        if let Some(dts) = extract_pes_timestamp(&header[i_skip + 5..], 0x01) {
                            h.dts = dts;
                        }
                        i_skip += 10;
                    } else {
                        i_skip += 5;
                    }
                } else {
                    if header[i_skip] != 0x0F {
                        // No pts/dts, lowest bits must be 0x0F
                        return Err(VlcError::Generic(
                            "invalid MPEG-1 PES marker without PTS/DTS".to_owned(),
                        ));
                    }
                    i_skip += 1;
                }
            }
        }
    }

    h.size = i_skip;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_id_constants_and_header_init() {
        assert_eq!(STREAM_ID_PROGRAM_STREAM_MAP, 0xBC);
        assert_eq!(STREAM_ID_PRIVATE_STREAM_1, 0xBD);
        assert_eq!(STREAM_ID_PADDING, 0xBE);
        assert_eq!(STREAM_ID_PRIVATE_STREAM_2, 0xBF);
        assert_eq!(STREAM_ID_AUDIO_STREAM_0, 0xC0);
        assert_eq!(STREAM_ID_VIDEO_STREAM_0, 0xE0);
        assert_eq!(STREAM_ID_ECM, 0xF0);
        assert_eq!(STREAM_ID_EMM, 0xF1);
        assert_eq!(STREAM_ID_DSM_CC, 0xF2);
        assert_eq!(STREAM_ID_H222_1_TYPE_E, 0xF8);
        assert_eq!(STREAM_ID_METADATA_STREAM, 0xFC);
        assert_eq!(STREAM_ID_EXTENDED_STREAM_ID, 0xFD);
        assert_eq!(STREAM_ID_PROGRAM_STREAM_DIRECTORY, 0xFF);
        assert_eq!(TS_90KHZ_INVALID, -1);

        let mut h = TsPesHeader {
            dts: 123,
            pts: 456,
            stream_id: 0xE0,
            scrambling: true,
            size: 19,
        };
        h.init();
        assert_eq!(h, TsPesHeader::new());
        assert_eq!(h.dts, TS_90KHZ_INVALID);
        assert_eq!(h.pts, TS_90KHZ_INVALID);
        assert_eq!(h.stream_id, 0);
        assert!(!h.scrambling);
        assert_eq!(h.size, 0);
    }

    #[test]
    fn test_pes_timestamp_decode_and_validation() {
        // 0x1_2345_6789 encoded with 0010 prefix
        let pts_bytes = [0x29, 0x8D, 0x15, 0xCF, 0x13];
        assert_eq!(get_pes_timestamp(&pts_bytes), 0x1_2345_6789);
        assert_eq!(extract_pes_timestamp(&pts_bytes, 0x02), Some(0x1_2345_6789));

        // Max 33-bit value (0x1_FFFF_FFFF) with 0011 prefix
        let max_bytes = [0x3F, 0xFF, 0xFF, 0xFF, 0xFF];
        assert_eq!(get_pes_timestamp(&max_bytes), 0x1_FFFF_FFFF);
        assert_eq!(extract_pes_timestamp(&max_bytes, 0x03), Some(0x1_FFFF_FFFF));

        // Short slices & invalid marker/flag checks
        assert_eq!(get_pes_timestamp(&[0x29, 0x8D, 0x15, 0xCF]), TS_90KHZ_INVALID);
        assert_eq!(extract_pes_timestamp(&[0x29, 0x8D], 0x02), None);
        assert_eq!(extract_pes_timestamp(&[0x0F, 0xFF, 0xFF, 0xFF, 0xFF], 0x02), None);
        assert_eq!(extract_pes_timestamp(&[0x6F, 0xFF, 0xFF, 0xFF, 0xFF], 0x03), None);
        assert_eq!(extract_pes_timestamp(&[0x29, 0x8D, 0x14, 0xCF, 0x13], 0x02), None);
        assert_eq!(extract_pes_timestamp(&[0x29, 0x8D, 0x15, 0xCF, 0x12], 0x02), None);
        assert_eq!(extract_pes_timestamp(&pts_bytes, 0x00), None);
    }

    #[test]
    fn test_extract_pack_header_timestamp() {
        let zero_scr = [0x44, 0x00, 0x04, 0x00, 0x04];
        assert_eq!(extract_pack_header_timestamp(&zero_scr), 0);

        let max_scr = [0x7F, 0xFF, 0xFF, 0xFF, 0xFC];
        assert_eq!(extract_pack_header_timestamp(&max_scr), 0x1_FFFF_FFFF);

        assert_eq!(extract_pack_header_timestamp(&[0x44, 0x00]), TS_90KHZ_INVALID);
    }

    #[test]
    fn test_parse_pes_header_mpeg2_and_special_streams() {
        // Special stream without optional PES header (padding)
        let padding = [0x00, 0x00, 0x01, STREAM_ID_PADDING, 0x00, 0x10, 0xFF, 0xFF, 0xFF];
        let h_pad = parse_pes_header(&padding).expect("padding PES should parse");
        assert_eq!(h_pad.stream_id, STREAM_ID_PADDING);
        assert!(!h_pad.scrambling);
        assert_eq!(h_pad.size, 6);
        assert_eq!(h_pad.pts, TS_90KHZ_INVALID);
        assert_eq!(h_pad.dts, TS_90KHZ_INVALID);

        // MPEG-2 PES with scrambling=01, PTS+DTS, header_len=10
        // PTS = 0x1_2345_6789 (prefix 0011), DTS = 90_000 (0x1_5F90, prefix 0001)
        let mpeg2 = [
            0x00, 0x00, 0x01, STREAM_ID_VIDEO_STREAM_0, 0x00, 0x20, 0x90, 0xC0, 0x0A,
            0x39, 0x8D, 0x15, 0xCF, 0x13, // PTS
            0x11, 0x00, 0x05, 0xBF, 0x21, // DTS
        ];
        let h_v = parse_pes_header(&mpeg2).expect("MPEG-2 PES should parse");
        assert_eq!(h_v.stream_id, STREAM_ID_VIDEO_STREAM_0);
        assert!(h_v.scrambling);
        assert_eq!(h_v.size, 19);
        assert_eq!(h_v.pts, 0x1_2345_6789);
        assert_eq!(h_v.dts, 90_000);

        // Error cases: too short or bad start code
        assert!(parse_pes_header(&[0x00; 8]).is_err());
        assert!(parse_pes_header(&[0x00, 0x00, 0x02, 0xE0, 0x00, 0x00, 0x80, 0x00, 0x00]).is_err());
    }

    #[test]
    fn test_parse_pes_header_mpeg1_paths() {
        // MPEG-1 PES with 2 stuffing bytes, STD buffer size, PTS + DTS
        let mpeg1 = [
            0x00, 0x00, 0x01, STREAM_ID_AUDIO_STREAM_0, 0x00, 0x20,
            0xFF, 0xFF, // stuffing
            0x40, 0x20, // STD buffer size
            0x39, 0x8D, 0x15, 0xCF, 0x13, // PTS = 0x1_2345_6789
            0x11, 0x00, 0x05, 0xBF, 0x21, // DTS = 90_000
        ];
        let h1 = parse_pes_header(&mpeg1).expect("MPEG-1 PES should parse");
        assert_eq!(h1.stream_id, STREAM_ID_AUDIO_STREAM_0);
        assert!(!h1.scrambling);
        assert_eq!(h1.size, 20);
        assert_eq!(h1.pts, 0x1_2345_6789);
        assert_eq!(h1.dts, 90_000);

        // MPEG-1 PES with no timestamps (0x0F marker)
        let mpeg1_no_ts = [0x00, 0x00, 0x01, STREAM_ID_AUDIO_STREAM_0, 0x00, 0x10, 0x0F, 0xAA, 0xBB];
        let h_no_ts = parse_pes_header(&mpeg1_no_ts).expect("MPEG-1 0x0F should parse");
        assert_eq!(h_no_ts.size, 7);
        assert_eq!(h_no_ts.pts, TS_90KHZ_INVALID);
        assert_eq!(h_no_ts.dts, TS_90KHZ_INVALID);

        // Too much MPEG-1 stuffing (17+ 0xff bytes -> i_skip == 23)
        let mut too_much_stuffing = vec![0x00, 0x00, 0x01, STREAM_ID_AUDIO_STREAM_0, 0x00, 0x20];
        too_much_stuffing.extend_from_slice(&[0xFF; 18]);
        assert!(parse_pes_header(&too_much_stuffing).is_err());

        // Invalid MPEG-1 no-timestamp marker (!= 0x0F)
        let bad_marker = [0x00, 0x00, 0x01, STREAM_ID_AUDIO_STREAM_0, 0x00, 0x10, 0x0E, 0xAA, 0xBB];
        assert!(parse_pes_header(&bad_marker).is_err());
    }
}
