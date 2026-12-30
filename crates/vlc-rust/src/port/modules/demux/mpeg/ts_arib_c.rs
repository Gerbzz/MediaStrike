//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_arib.c`
//! (and accompanying declarations from `modules/demux/mpeg/ts_arib.h`).
//!
//! Original C source:
//!   Copyright (C) 2017 - VideoLAN Authors
//!   Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

#![allow(dead_code)]

#[allow(unused_imports)]
use crate::prelude::*;

/// ARIB Common Data Table (CDT) PID (`TS_ARIB_CDT_PID`).
pub const TS_ARIB_CDT_PID: u16 = 0x0029;

/// ARIB Common Data Table ID (`TS_ARIB_CDT_TABLE_ID`).
pub const TS_ARIB_CDT_TABLE_ID: u8 = 0xC8;

/// ARIB Logo Transmission Descriptor tag (`TS_ARIB_DR_LOGO_TRANSMISSION`).
pub const TS_ARIB_DR_LOGO_TRANSMISSION: u8 = 0xCF;

/// ARIB CDT data type: Logo (`TS_ARIB_CDT_DATA_TYPE_LOGO`).
pub const TS_ARIB_CDT_DATA_TYPE_LOGO: u8 = 0x01;

pub const TS_ARIB_LOGO_TYPE_HD_LARGE: u8 = 0x05;
pub const TS_ARIB_LOGO_TYPE_HD_SMALL: u8 = 0x02;
pub const TS_ARIB_LOGO_TYPE_SD43_LARGE: u8 = 0x03;
pub const TS_ARIB_LOGO_TYPE_SD43_SMALL: u8 = 0x00;
pub const TS_ARIB_LOGO_TYPE_SD169_LARGE: u8 = 0x04;
pub const TS_ARIB_LOGO_TYPE_SD169_SMALL: u8 = 0x01;

/// ARIB TR-B14-1 Appendix 1 / ARIB TR-B21 CLUT palette (`PLTE`) and
/// transparency (`tRNS`) PNG chunks (`CLUT_to_chunks`).
///
/// Logo PNGs in ARIB streams are 8-bit indexed without an embedded palette;
/// these pre-built chunks are injected immediately before the first `IDAT` chunk.
pub const CLUT_TO_CHUNKS: [u8; 536] = [
    // size + PLTE
    0x00, 0x00, 0x01, 0x80, 0x50, 0x4c, 0x54, 0x45,
    // DATA ARIB TR-B14-1 Appendix 1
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
    // CRC32 (all data including type, without length and crc)
    0x4f, 0xed, 0xfc, 0x8d,
    // Second Chunk: size + tRNS
    0x00, 0x00, 0x00, 0x80, 0x74, 0x52, 0x4e, 0x53,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, // 0-63
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, // 64-127
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80,
    0x80, 0x80, 0x80, 0x80,
    // CRC32
    0xfa, 0xe9, 0x51, 0x40,
];

/// Decoded ARIB `logo_transmission_descriptor` (`ts_arib_logo_dr_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsAribLogoDr {
    pub transmission_mode: u8,
    pub logo_id: u16,
    pub logo_version: u16,
    pub download_data_id: u16,
    pub logo_char: Vec<u8>,
}

impl TsAribLogoDr {
    /// Decodes an ARIB logo transmission descriptor payload (`ts_arib_logo_dr_Decode`).
    pub fn decode(data: &[u8]) -> Option<Self> {
        ts_arib_logo_dr_decode(data)
    }
}

/// Injects the ARIB CLUT `PLTE` + `tRNS` PNG chunks before the first `IDAT` chunk
/// (`ts_arib_inject_png_palette`).
///
/// Returns `Some(Vec<u8>)` containing the PNG with the injected palette chunks,
/// or `None` if the input is too small or no valid `IDAT` chunk is found.
pub fn ts_arib_inject_png_palette(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() < 16 + 11 {
        return None;
    }

    // Mirrors upstream C pointer/remaining-length arithmetic (`i_data = i_in - 8; p_data += 8; i_data -= 8;`).
    let mut offset: usize = 8;
    let mut remaining: usize = input.len() - 16;
    let mut idat_offset: Option<usize> = None;

    let idat_fourcc = VlcFourcc::from_bytes(*b"IDAT");

    while remaining > 11 {
        let len = u32::from_be_bytes([
            input[offset],
            input[offset + 1],
            input[offset + 2],
            input[offset + 3],
        ]);
        if len > 0x7FFF_FFFF || (len as usize) > remaining - 12 {
            break;
        }

        let chunk = VlcFourcc::from_bytes([
            input[offset + 4],
            input[offset + 5],
            input[offset + 6],
            input[offset + 7],
        ]);
        if chunk == idat_fourcc {
            idat_offset = Some(offset);
            break;
        }

        let advance = (len as usize) + 12;
        offset += advance;
        remaining -= advance;
    }

    let head = idat_offset?;
    let mut out = Vec::with_capacity(input.len() + CLUT_TO_CHUNKS.len());
    out.extend_from_slice(&input[..head]);
    out.extend_from_slice(&CLUT_TO_CHUNKS);
    out.extend_from_slice(&input[head..]);
    Some(out)
}

/// Drops a decoded `TsAribLogoDr` (`ts_arib_logo_dr_Delete`).
pub fn ts_arib_logo_dr_delete(dr: TsAribLogoDr) {
    drop(dr);
}

/// Decodes an ARIB `logo_transmission_descriptor` payload (`ts_arib_logo_dr_Decode`).
pub fn ts_arib_logo_dr_decode(data: &[u8]) -> Option<TsAribLogoDr> {
    if data.len() < 2 {
        return None;
    }

    // Upstream initializes `p_dr->i_logo_version = p_data[0]` before switching on `p_data[0]`.
    let mut dr = TsAribLogoDr {
        logo_version: u16::from(data[0]),
        ..TsAribLogoDr::default()
    };

    match data[0] {
        1 => {
            if data.len() != 7 {
                return None;
            }
            dr.logo_id = (u16::from(data[1] & 0x01) << 8) | u16::from(data[2]);
            dr.logo_version = (u16::from(data[3] & 0x0F) << 8) | u16::from(data[4]);
            dr.download_data_id = (u16::from(data[5]) << 8) | u16::from(data[6]);
            Some(dr)
        }
        2 => {
            if data.len() != 3 {
                return None;
            }
            dr.logo_id = (u16::from(data[1] & 0x01) << 8) | u16::from(data[2]);
            Some(dr)
        }
        3 => {
            if data.len() <= 2 {
                return None;
            }
            dr.logo_char = data[1..].to_vec();
            Some(dr)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_chunk(tag: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + payload.len());
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&tag);
        out.extend_from_slice(payload);
        out.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
        out
    }

    #[test]
    fn clut_chunks_structure_and_lengths() {
        assert_eq!(CLUT_TO_CHUNKS.len(), 536);

        // PLTE chunk: 8-byte header + 384-byte payload + 4-byte CRC32 = 396 bytes.
        let plte_len = u32::from_be_bytes([
            CLUT_TO_CHUNKS[0],
            CLUT_TO_CHUNKS[1],
            CLUT_TO_CHUNKS[2],
            CLUT_TO_CHUNKS[3],
        ]);
        assert_eq!(plte_len, 384);
        assert_eq!(&CLUT_TO_CHUNKS[4..8], b"PLTE");
        assert_eq!(&CLUT_TO_CHUNKS[392..396], &[0x4f, 0xed, 0xfc, 0x8d]);

        // tRNS chunk starts at offset 396: 8-byte header + 128-byte payload + 4-byte CRC32 = 140 bytes.
        let trns_len = u32::from_be_bytes([
            CLUT_TO_CHUNKS[396],
            CLUT_TO_CHUNKS[397],
            CLUT_TO_CHUNKS[398],
            CLUT_TO_CHUNKS[399],
        ]);
        assert_eq!(trns_len, 128);
        assert_eq!(&CLUT_TO_CHUNKS[400..404], b"tRNS");
        assert!(CLUT_TO_CHUNKS[404..468].iter().all(|&b| b == 0xff));
        assert!(CLUT_TO_CHUNKS[468..532].iter().all(|&b| b == 0x80));
        assert_eq!(&CLUT_TO_CHUNKS[532..536], &[0xfa, 0xe9, 0x51, 0x40]);
    }

    #[test]
    fn inject_png_palette_inserts_before_idat() {
        let png_sig = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let ihdr = make_chunk(*b"IHDR", &[0u8; 13]);
        let idat = make_chunk(*b"IDAT", &[0x78, 0x9c, 0x03, 0x00]);
        let iend = make_chunk(*b"IEND", &[]);

        let idat_pos = png_sig.len() + ihdr.len();
        let mut png = Vec::new();
        png.extend_from_slice(&png_sig);
        png.extend_from_slice(&ihdr);
        png.extend_from_slice(&idat);
        png.extend_from_slice(&iend);

        let patched = ts_arib_inject_png_palette(&png).expect("IDAT chunk should be found");
        assert_eq!(patched.len(), png.len() + CLUT_TO_CHUNKS.len());
        assert_eq!(&patched[..idat_pos], &png[..idat_pos]);
        assert_eq!(
            &patched[idat_pos..idat_pos + CLUT_TO_CHUNKS.len()],
            &CLUT_TO_CHUNKS[..]
        );
        assert_eq!(
            &patched[idat_pos + CLUT_TO_CHUNKS.len()..],
            &png[idat_pos..]
        );
    }

    #[test]
    fn inject_png_palette_rejects_short_or_missing_idat() {
        assert_eq!(ts_arib_inject_png_palette(&[]), None);
        assert_eq!(ts_arib_inject_png_palette(&[0u8; 26]), None);

        let png_sig = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let ihdr = make_chunk(*b"IHDR", &[0u8; 13]);
        let iend = make_chunk(*b"IEND", &[]);
        let mut no_idat = Vec::new();
        no_idat.extend_from_slice(&png_sig);
        no_idat.extend_from_slice(&ihdr);
        no_idat.extend_from_slice(&iend);
        assert_eq!(ts_arib_inject_png_palette(&no_idat), None);

        // Oversized chunk length (> 0x7FFF_FFFF) terminates scan without panic.
        let mut bad_len = Vec::new();
        bad_len.extend_from_slice(&png_sig);
        bad_len.extend_from_slice(&0x8000_0000u32.to_be_bytes());
        bad_len.extend_from_slice(b"IHDR");
        bad_len.extend_from_slice(&[0u8; 20]);
        assert_eq!(ts_arib_inject_png_palette(&bad_len), None);
    }

    #[test]
    fn logo_dr_decode_modes_1_2_3() {
        // Mode 1: 7 bytes
        let m1 = ts_arib_logo_dr_decode(&[0x01, 0xFF, 0x2A, 0xF3, 0x45, 0x12, 0x34])
            .expect("mode 1 should decode");
        assert_eq!(m1.transmission_mode, 0);
        assert_eq!(m1.logo_id, 0x012A);
        assert_eq!(m1.logo_version, 0x0345);
        assert_eq!(m1.download_data_id, 0x1234);
        assert!(m1.logo_char.is_empty());
        ts_arib_logo_dr_delete(m1);

        // Mode 2: 3 bytes
        let m2 = TsAribLogoDr::decode(&[0x02, 0xFE, 0x7F]).expect("mode 2 should decode");
        assert_eq!(m2.logo_id, 0x007F);
        assert_eq!(m2.logo_version, 2);
        assert_eq!(m2.download_data_id, 0);
        assert!(m2.logo_char.is_empty());

        // Mode 3: > 2 bytes
        let m3 = ts_arib_logo_dr_decode(&[0x03, b'A', b'R', b'I', b'B'])
            .expect("mode 3 should decode");
        assert_eq!(m3.logo_version, 3);
        assert_eq!(m3.logo_char, b"ARIB");
    }

    #[test]
    fn logo_dr_decode_invalid_inputs() {
        assert_eq!(ts_arib_logo_dr_decode(&[]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x01]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x01, 0, 0, 0, 0, 0]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x01, 0, 0, 0, 0, 0, 0, 0]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x02, 0x00]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x02, 0x00, 0x01, 0x02]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x03, 0x41]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x00, 0x01, 0x02]), None);
        assert_eq!(ts_arib_logo_dr_decode(&[0x04, 0x01, 0x02]), None);
    }
}
