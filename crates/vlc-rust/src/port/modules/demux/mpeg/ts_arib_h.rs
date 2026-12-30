//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_arib.h` (TS demux ARIB specific handling).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2017 - VideoLAN Authors
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//! and distributed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! as part of `videolan/vlc`.

use crate::prelude::*;

/// ARIB Common Data Table (CDT) transport stream PID (ARIB STD-B10).
pub const TS_ARIB_CDT_PID: u16 = 0x29;

/// ARIB Common Data Table (CDT) table ID.
pub const TS_ARIB_CDT_TABLE_ID: u8 = 0xC8;

/// ARIB logo transmission descriptor tag.
pub const TS_ARIB_DR_LOGO_TRANSMISSION: u8 = 0xCF;

/// ARIB CDT data type for station logo data.
pub const TS_ARIB_CDT_DATA_TYPE_LOGO: u8 = 0x01;

/// ARIB logo type: HD large.
pub const TS_ARIB_LOGO_TYPE_HD_LARGE: u8 = 0x05;
/// ARIB logo type: HD small.
pub const TS_ARIB_LOGO_TYPE_HD_SMALL: u8 = 0x02;
/// ARIB logo type: SD 4:3 large.
pub const TS_ARIB_LOGO_TYPE_SD43_LARGE: u8 = 0x03;
/// ARIB logo type: SD 4:3 small.
pub const TS_ARIB_LOGO_TYPE_SD43_SMALL: u8 = 0x00;
/// ARIB logo type: SD 16:9 large.
pub const TS_ARIB_LOGO_TYPE_SD169_LARGE: u8 = 0x04;
/// ARIB logo type: SD 16:9 small.
pub const TS_ARIB_LOGO_TYPE_SD169_SMALL: u8 = 0x01;

/// Typed representation of ARIB CDT logo resolution/aspect variants.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum TsAribLogoType {
    Sd43Small = TS_ARIB_LOGO_TYPE_SD43_SMALL,
    Sd169Small = TS_ARIB_LOGO_TYPE_SD169_SMALL,
    HdSmall = TS_ARIB_LOGO_TYPE_HD_SMALL,
    Sd43Large = TS_ARIB_LOGO_TYPE_SD43_LARGE,
    Sd169Large = TS_ARIB_LOGO_TYPE_SD169_LARGE,
    HdLarge = TS_ARIB_LOGO_TYPE_HD_LARGE,
}

impl TsAribLogoType {
    /// Converts a raw ARIB `logo_type` byte into a [`TsAribLogoType`].
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            TS_ARIB_LOGO_TYPE_SD43_SMALL => Some(Self::Sd43Small),
            TS_ARIB_LOGO_TYPE_SD169_SMALL => Some(Self::Sd169Small),
            TS_ARIB_LOGO_TYPE_HD_SMALL => Some(Self::HdSmall),
            TS_ARIB_LOGO_TYPE_SD43_LARGE => Some(Self::Sd43Large),
            TS_ARIB_LOGO_TYPE_SD169_LARGE => Some(Self::Sd169Large),
            TS_ARIB_LOGO_TYPE_HD_LARGE => Some(Self::HdLarge),
            _ => None,
        }
    }

    /// Returns the raw ARIB `logo_type` byte.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// ARIB `logo_transmission_descriptor` (`ts_arib_logo_dr_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ts_arib_logo_dr_t {
    pub i_transmission_mode: u8,
    pub i_logo_id: u16,
    pub i_logo_version: u16,
    pub i_download_data_id: u16,
    pub p_logo_char: Vec<u8>,
}

/// Idiomatic alias for [`ts_arib_logo_dr_t`].
pub type TsAribLogoDr = ts_arib_logo_dr_t;

impl ts_arib_logo_dr_t {
    /// Returns the raw logo character bytes for transmission type 3.
    pub fn logo_char(&self) -> &[u8] {
        &self.p_logo_char
    }

    /// Returns the byte length of `p_logo_char` (mirrors `i_logo_char` in C).
    pub fn i_logo_char(&self) -> usize {
        self.p_logo_char.len()
    }
}

/// ARIB TR-B14-1 Appendix 1 128-entry CLUT encoded as PNG `PLTE` + `tRNS` chunks.
const CLUT_TO_CHUNKS: [u8; 536] = [
    // size (384) + PLTE
    0x00, 0x00, 0x01, 0x80, 0x50, 0x4c, 0x54, 0x45,
    // DATA ARIB TR-B14-1 Appendix 1 (entries 0-127)
    0x00, 0x00, 0x00, 0xff, 0x00, 0x00, 0x00, 0xff, 0x00, 0xff, 0xff, 0x00, // 0-7
    0x00, 0x00, 0xff, 0xff, 0x00, 0xff, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x00, 0x00, 0x00, 0xff, 0x00, 0x00, 0x00, 0xff, 0x00, 0xff, 0xff, 0x00, // 8-15
    0x00, 0x00, 0xff, 0xff, 0x00, 0xff, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff,
    0x00, 0x00, 0x55, 0x00, 0x55, 0x00, 0x00, 0x55, 0x55, 0x00, 0x55, 0xaa, // 16-23
    0x00, 0x55, 0xff, 0x00, 0xaa, 0x55, 0x00, 0xaa, 0xff, 0x00, 0xff, 0x55,
    0x00, 0xff, 0xaa, 0x55, 0x00, 0x00, 0x55, 0x00, 0x55, 0x55, 0x00, 0xaa, // 24-31
    0x55, 0x00, 0xff, 0x55, 0x55, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55, 0xaa,
    0x55, 0x55, 0xff, 0x55, 0xaa, 0x00, 0x55, 0xaa, 0x00, 0x55, 0xaa, 0x55, // 32-39
    0x55, 0xaa, 0xaa, 0x55, 0xaa, 0xff, 0x55, 0xff, 0x00, 0x55, 0xff, 0x55,
    0x55, 0xff, 0xff, 0xaa, 0x00, 0x55, 0xaa, 0x00, 0xff, 0xaa, 0x55, 0x00, // 40-47
    0xaa, 0x55, 0x55, 0xaa, 0x55, 0xaa, 0xaa, 0x55, 0xff, 0xaa, 0xaa, 0x55,
    0xaa, 0xaa, 0xff, 0xaa, 0xff, 0x00, 0xaa, 0xff, 0x55, 0xaa, 0xff, 0xaa, // 48-55
    0xaa, 0xff, 0xff, 0xff, 0x00, 0x55, 0xff, 0x00, 0xaa, 0xff, 0x55, 0x00,
    0xff, 0x55, 0x55, 0xff, 0x55, 0xaa, 0xff, 0x55, 0xff, 0xff, 0xaa, 0x00, // 56-63
    0xff, 0xaa, 0x55, 0xff, 0xaa, 0xaa, 0xff, 0xaa, 0xff, 0xff, 0xff, 0x55,
    0xff, 0xff, 0xaa, 0x00, 0x00, 0x00, 0xff, 0x00, 0x00, 0x00, 0xff, 0x00, // 64-71
    0xff, 0xff, 0x00, 0x00, 0x00, 0xff, 0xff, 0x00, 0xff, 0x00, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xaa, 0x00, 0x00, 0x00, 0xaa, 0x00, 0xaa, 0xaa, 0x00, // 72-79
    0x00, 0x00, 0xaa, 0xaa, 0x00, 0xaa, 0x00, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa,
    0x00, 0x00, 0x55, 0x00, 0x55, 0x00, 0x00, 0x55, 0x55, 0x00, 0x55, 0xaa, // 80-87
    0x00, 0x55, 0xff, 0x00, 0xaa, 0x55, 0x00, 0xaa, 0xff, 0x00, 0xff, 0x55,
    0x00, 0xff, 0xaa, 0x55, 0x00, 0x00, 0x55, 0x00, 0x55, 0x55, 0x00, 0xaa, // 88-95
    0x55, 0x00, 0xff, 0x55, 0x55, 0x00, 0x55, 0x55, 0x55, 0x55, 0x55, 0xaa,
    0x55, 0x55, 0xff, 0x55, 0xaa, 0x00, 0x55, 0xaa, 0x55, 0x55, 0xaa, 0xaa, // 96-103
    0x55, 0xaa, 0xff, 0x55, 0xff, 0x00, 0x55, 0xff, 0x55, 0x55, 0xff, 0xaa,
    0x55, 0xff, 0xff, 0xaa, 0x00, 0x55, 0xaa, 0x00, 0xff, 0xaa, 0x55, 0x00, // 104-111
    0xaa, 0x55, 0x55, 0xaa, 0x55, 0xaa, 0xaa, 0x55, 0xff, 0xaa, 0xaa, 0x55,
    0xaa, 0xaa, 0xff, 0xaa, 0xff, 0x00, 0xaa, 0xff, 0x55, 0xaa, 0xff, 0xaa, // 112-119
    0xaa, 0xff, 0xff, 0xff, 0x00, 0x55, 0xff, 0x00, 0xaa, 0xff, 0x55, 0x00,
    0xff, 0x55, 0x55, 0xff, 0x55, 0xaa, 0xff, 0x55, 0xff, 0xff, 0xaa, 0x00, // 120-127
    0xff, 0xaa, 0x55, 0xff, 0xaa, 0xaa, 0xff, 0xaa, 0xff, 0xff, 0xff, 0x55,
    // PLTE CRC32
    0x4f, 0xed, 0xfc, 0x8d,
    // size (128) + tRNS
    0x00, 0x00, 0x00, 0x80, 0x74, 0x52, 0x4e, 0x53,
    // alpha entries 0-63 (opaque)
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff,
    // alpha entries 64-127 (semi-transparent)
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80,
    // tRNS CRC32
    0xfa, 0xe9, 0x51, 0x40,
];

/// Decodes an ARIB `logo_transmission_descriptor` payload (`ts_arib_logo_dr_Decode`).
///
/// Returns `None` if the payload length does not match the transmission mode layout
/// or the transmission type is unrecognized.
pub fn ts_arib_logo_dr_Decode(data: &[u8]) -> Option<ts_arib_logo_dr_t> {
    if data.len() < 2 {
        return None;
    }

    let mode = data[0];
    match mode {
        1 => {
            if data.len() != 7 {
                return None;
            }
            Some(ts_arib_logo_dr_t {
                i_transmission_mode: mode,
                i_logo_id: (u16::from(data[1] & 0x01) << 8) | u16::from(data[2]),
                i_logo_version: (u16::from(data[3] & 0x0F) << 8) | u16::from(data[4]),
                i_download_data_id: (u16::from(data[5]) << 8) | u16::from(data[6]),
                p_logo_char: Vec::new(),
            })
        }
        2 => {
            if data.len() != 3 {
                return None;
            }
            Some(ts_arib_logo_dr_t {
                i_transmission_mode: mode,
                i_logo_id: (u16::from(data[1] & 0x01) << 8) | u16::from(data[2]),
                i_logo_version: 0,
                i_download_data_id: 0,
                p_logo_char: Vec::new(),
            })
        }
        3 => {
            if data.len() <= 2 {
                return None;
            }
            Some(ts_arib_logo_dr_t {
                i_transmission_mode: mode,
                i_logo_id: 0,
                i_logo_version: 0,
                i_download_data_id: 0,
                p_logo_char: data[1..].to_vec(),
            })
        }
        _ => None,
    }
}

/// Releases a decoded ARIB logo transmission descriptor (`ts_arib_logo_dr_Delete`).
pub fn ts_arib_logo_dr_Delete(_dr: ts_arib_logo_dr_t) {}

/// Injects the ARIB TR-B14-1 `PLTE` and `tRNS` chunks immediately before the first `IDAT`
/// chunk of a palette-less 8-bit indexed PNG (`ts_arib_inject_png_palette`).
///
/// Returns `None` if `input` is too short or does not contain a well-formed `IDAT` chunk.
pub fn ts_arib_inject_png_palette(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() < 16 + 11 {
        return None;
    }

    let idat_tag = VlcFourcc::from_bytes(*b"IDAT");
    let mut offset = 8usize;

    while offset + 12 <= input.len() {
        let chunk_len = u32::from_be_bytes([
            input[offset],
            input[offset + 1],
            input[offset + 2],
            input[offset + 3],
        ]);
        if chunk_len > 0x7FFF_FFFF || (chunk_len as usize) > input.len() - offset - 12 {
            break;
        }

        let chunk_tag = VlcFourcc::from_bytes([
            input[offset + 4],
            input[offset + 5],
            input[offset + 6],
            input[offset + 7],
        ]);
        if chunk_tag == idat_tag {
            let mut out = Vec::with_capacity(input.len() + CLUT_TO_CHUNKS.len());
            out.extend_from_slice(&input[..offset]);
            out.extend_from_slice(&CLUT_TO_CHUNKS);
            out.extend_from_slice(&input[offset..]);
            return Some(out);
        }

        offset += chunk_len as usize + 12;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_logo_types_match_arib() {
        assert_eq!(TS_ARIB_CDT_PID, 0x29);
        assert_eq!(TS_ARIB_CDT_TABLE_ID, 0xC8);
        assert_eq!(TS_ARIB_DR_LOGO_TRANSMISSION, 0xCF);
        assert_eq!(TS_ARIB_CDT_DATA_TYPE_LOGO, 0x01);

        assert_eq!(
            TsAribLogoType::from_u8(TS_ARIB_LOGO_TYPE_SD43_SMALL),
            Some(TsAribLogoType::Sd43Small)
        );
        assert_eq!(
            TsAribLogoType::from_u8(TS_ARIB_LOGO_TYPE_HD_LARGE),
            Some(TsAribLogoType::HdLarge)
        );
        assert_eq!(TsAribLogoType::from_u8(0x7F), None);
    }

    #[test]
    fn decode_logo_transmission_modes() {
        // Mode 1: 7-byte CDT reference with logo_id, logo_version, download_data_id
        let m1 = ts_arib_logo_dr_Decode(&[0x01, 0xFF, 0x2A, 0xF3, 0x45, 0x12, 0x34])
            .expect("mode 1 should decode");
        assert_eq!(m1.i_transmission_mode, 1);
        assert_eq!(m1.i_logo_id, 0x012A);
        assert_eq!(m1.i_logo_version, 0x0345);
        assert_eq!(m1.i_download_data_id, 0x1234);
        assert_eq!(m1.i_logo_char(), 0);
        ts_arib_logo_dr_Delete(m1);

        // Mode 2: 3-byte CDT reference with logo_id only
        let m2 = ts_arib_logo_dr_Decode(&[0x02, 0x01, 0x05]).expect("mode 2 should decode");
        assert_eq!(m2.i_transmission_mode, 2);
        assert_eq!(m2.i_logo_id, 0x0105);

        // Mode 3: simple logo character string
        let m3 = ts_arib_logo_dr_Decode(&[0x03, b'N', b'H', b'K']).expect("mode 3 should decode");
        assert_eq!(m3.i_transmission_mode, 3);
        assert_eq!(m3.logo_char(), b"NHK");
        assert_eq!(m3.i_logo_char(), 3);

        // Invalid lengths and modes
        assert!(ts_arib_logo_dr_Decode(&[0x01]).is_none());
        assert!(ts_arib_logo_dr_Decode(&[0x01, 0x00, 0x00]).is_none());
        assert!(ts_arib_logo_dr_Decode(&[0x02, 0x00, 0x00, 0x00]).is_none());
        assert!(ts_arib_logo_dr_Decode(&[0x03, 0x41]).is_none());
        assert!(ts_arib_logo_dr_Decode(&[0x04, 0x00, 0x00]).is_none());
    }

    #[test]
    fn inject_png_palette_before_idat() {
        let mut png = Vec::new();
        png.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        // IHDR (13-byte payload)
        png.extend_from_slice(&13u32.to_be_bytes());
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&[0u8; 13]);
        png.extend_from_slice(&[0u8; 4]);
        let idat_offset = png.len();
        // IDAT (4-byte payload)
        png.extend_from_slice(&4u32.to_be_bytes());
        png.extend_from_slice(b"IDAT");
        png.extend_from_slice(&[1, 2, 3, 4]);
        png.extend_from_slice(&[0u8; 4]);
        // IEND (0-byte payload)
        png.extend_from_slice(&0u32.to_be_bytes());
        png.extend_from_slice(b"IEND");
        png.extend_from_slice(&[0u8; 4]);

        let out = ts_arib_inject_png_palette(&png).expect("palette injection should succeed");
        assert_eq!(out.len(), png.len() + CLUT_TO_CHUNKS.len());
        assert_eq!(&out[..idat_offset], &png[..idat_offset]);
        assert_eq!(&out[idat_offset..idat_offset + 8], &CLUT_TO_CHUNKS[..8]);
        assert_eq!(
            &out[idat_offset + CLUT_TO_CHUNKS.len()..],
            &png[idat_offset..]
        );
    }

    #[test]
    fn inject_png_palette_rejects_short_or_missing_idat() {
        assert!(ts_arib_inject_png_palette(&[0u8; 26]).is_none());

        let mut no_idat = Vec::new();
        no_idat.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        no_idat.extend_from_slice(&13u32.to_be_bytes());
        no_idat.extend_from_slice(b"IHDR");
        no_idat.extend_from_slice(&[0u8; 13]);
        no_idat.extend_from_slice(&[0u8; 4]);
        no_idat.extend_from_slice(&0u32.to_be_bytes());
        no_idat.extend_from_slice(b"IEND");
        no_idat.extend_from_slice(&[0u8; 4]);
        assert!(ts_arib_inject_png_palette(&no_idat).is_none());
    }
}
