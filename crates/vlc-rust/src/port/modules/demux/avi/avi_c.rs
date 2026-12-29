//! Pure-Rust port of `videolan/vlc` `modules/demux/avi/avi.c`
//! (with supporting constants/structures from `libavi.h`, `bitmapinfoheader.h`,
//! `rawdv.h`, `h264_nal.h`, and `hevc_nal.h` to keep this module 100% self-contained).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/avi/avi.c`
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr> and VLC authors / VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the AVI/OpenDML RIFF demuxer state machine, chunk tree
//! parser, `idx1` / OpenDML `indx` index loader and stream index builder,
//! keyframe detection, stride/flip frame normalization, QNAP OSD header stripping,
//! XSUB timestamp extraction, GAB2 embedded subtitle attachment extraction,
//! DV audio extraction, seekable & unseekable demux loops, and two-pass seeking.

use crate::prelude::*;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Module options & constants
// ---------------------------------------------------------------------------

pub const READ_LENGTH: VlcTick = vlc_tick_from_ms(25);
pub const READ_LENGTH_NONINTERLEAVED: VlcTick = vlc_tick_from_ms(1500);

pub const AVIF_MAX_STREAMS: usize = 100;

pub const AVIF_HASINDEX: u32 = 0x0000_0010;
pub const AVIF_MUSTUSEINDEX: u32 = 0x0000_0020;
pub const AVIF_ISINTERLEAVED: u32 = 0x0000_0100;
pub const AVIF_TRUSTCKTYPE: u32 = 0x0000_0800;
pub const AVIF_WASCAPTUREFILE: u32 = 0x0001_0000;
pub const AVIF_COPYRIGHTED: u32 = 0x0002_0000;

pub const AVIIF_LIST: u32 = 0x0000_0001;
pub const AVIIF_KEYFRAME: u32 = 0x0000_0010;
pub const AVIIF_NOTIME: u32 = 0x0000_0100;
pub const AVIIF_COMPUSE: u32 = 0x0FFF_0000;
pub const AVIIF_FIXKEYFRAME: u32 = 0x0000_1000;

pub const AVI_INDEX_OF_INDEXES: i8 = 0x00;
pub const AVI_INDEX_OF_CHUNKS: i8 = 0x01;
pub const AVI_INDEX_IS_DATA: i8 = -128; // 0x80
pub const AVI_INDEX_2FIELD: i8 = 0x01;

pub const QNAP_VIDEO_HEADER_SIZE: usize = 56;
pub const XSUB_HEADER_SIZE: usize = 0x1B;
pub const INDEX_EXTENT: usize = 16384;
pub const MAX_INDEX_ENTRIES: usize = u32::MAX as usize;

// VLC frame / input update flags
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B;
pub const INPUT_UPDATE_META: u32 = 0x0020;

// BI_* compression constants for BITMAPINFOHEADER
pub const BI_RGB: u32 = 0x0000;
pub const BI_RLE8: u32 = 0x0001;
pub const BI_RLE4: u32 = 0x0002;
pub const BI_BITFIELDS: u32 = 0x0003;
pub const BI_JPEG: u32 = 0x0004;
pub const BI_PNG: u32 = 0x0005;

// WAVEFORMATEX constants
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_ADPCM: u16 = 0x0002;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
pub const WAVE_FORMAT_ALAW: u16 = 0x0006;
pub const WAVE_FORMAT_MULAW: u16 = 0x0007;
pub const WAVE_FORMAT_DVI_ADPCM: u16 = 0x0011;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_AAC: u16 = 0x00FF;
pub const WAVE_FORMAT_A52: u16 = 0x2000;
pub const WAVE_FORMAT_DTS: u16 = 0x2001;
pub const WAVE_FORMAT_VORBIS: u16 = 0x566F;
pub const WAVE_FORMAT_FLAC: u16 = 0xF1AC;
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

// NAL unit types
pub const H264_NAL_SLICE_IDR: u8 = 5;
pub const HEVC_NAL_IDR_W_RADL: u8 = 19;
pub const HEVC_NAL_IDR_N_LP: u8 = 20;
pub const HEVC_NAL_CRA: u8 = 21;

/// Helper to construct a `VlcFourcc` from a 4-byte literal.
pub const fn fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

/// Helper to construct a 16-bit AVI TwoCC (`VLC_TWOCC`).
pub const fn twocc(a: u8, b: u8) -> u16 {
    u16::from_le_bytes([a, b])
}

// AVI FourCCs
pub const AVIFOURCC_RIFF: VlcFourcc = fourcc(b'R', b'I', b'F', b'F');
pub const AVIFOURCC_ON2: VlcFourcc = fourcc(b'O', b'N', b'2', b' ');
pub const AVIFOURCC_LIST: VlcFourcc = fourcc(b'L', b'I', b'S', b'T');
pub const AVIFOURCC_JUNK: VlcFourcc = fourcc(b'J', b'U', b'N', b'K');
pub const AVIFOURCC_AVI: VlcFourcc = fourcc(b'A', b'V', b'I', b' ');
pub const AVIFOURCC_AVIX: VlcFourcc = fourcc(b'A', b'V', b'I', b'X');
pub const AVIFOURCC_ON2F: VlcFourcc = fourcc(b'O', b'N', b'2', b'f');
pub const AVIFOURCC_WAVE: VlcFourcc = fourcc(b'W', b'A', b'V', b'E');
pub const AVIFOURCC_INFO: VlcFourcc = fourcc(b'I', b'N', b'F', b'O');

pub const AVIFOURCC_AVIH: VlcFourcc = fourcc(b'a', b'v', b'i', b'h');
pub const AVIFOURCC_ON2H: VlcFourcc = fourcc(b'O', b'N', b'2', b'h');
pub const AVIFOURCC_HDRL: VlcFourcc = fourcc(b'h', b'd', b'r', b'l');
pub const AVIFOURCC_MOVI: VlcFourcc = fourcc(b'm', b'o', b'v', b'i');
pub const AVIFOURCC_IDX1: VlcFourcc = fourcc(b'i', b'd', b'x', b'1');

pub const AVIFOURCC_STRL: VlcFourcc = fourcc(b's', b't', b'r', b'l');
pub const AVIFOURCC_STRH: VlcFourcc = fourcc(b's', b't', b'r', b'h');
pub const AVIFOURCC_STRF: VlcFourcc = fourcc(b's', b't', b'r', b'f');
pub const AVIFOURCC_STRD: VlcFourcc = fourcc(b's', b't', b'r', b'd');
pub const AVIFOURCC_STRN: VlcFourcc = fourcc(b's', b't', b'r', b'n');
pub const AVIFOURCC_INDX: VlcFourcc = fourcc(b'i', b'n', b'd', b'x');
pub const AVIFOURCC_VPRP: VlcFourcc = fourcc(b'v', b'p', b'r', b'p');
pub const AVIFOURCC_DMLH: VlcFourcc = fourcc(b'd', b'm', b'l', b'h');

pub const AVIFOURCC_REC: VlcFourcc = fourcc(b'r', b'e', b'c', b' ');
pub const AVIFOURCC_AUDS: VlcFourcc = fourcc(b'a', b'u', b'd', b's');
pub const AVIFOURCC_VIDS: VlcFourcc = fourcc(b'v', b'i', b'd', b's');
pub const AVIFOURCC_TXTS: VlcFourcc = fourcc(b't', b'x', b't', b's');
pub const AVIFOURCC_MIDS: VlcFourcc = fourcc(b'm', b'i', b'd', b's');
pub const AVIFOURCC_IAVS: VlcFourcc = fourcc(b'i', b'a', b'v', b's');
pub const AVIFOURCC_IVAS: VlcFourcc = fourcc(b'i', b'v', b'a', b's');

// INFO metadata FourCCs
pub const AVIFOURCC_IARL: VlcFourcc = fourcc(b'I', b'A', b'R', b'L');
pub const AVIFOURCC_IART: VlcFourcc = fourcc(b'I', b'A', b'R', b'T');
pub const AVIFOURCC_ICMS: VlcFourcc = fourcc(b'I', b'C', b'M', b'S');
pub const AVIFOURCC_ICMT: VlcFourcc = fourcc(b'I', b'C', b'M', b'T');
pub const AVIFOURCC_ICOP: VlcFourcc = fourcc(b'I', b'C', b'O', b'P');
pub const AVIFOURCC_ICRD: VlcFourcc = fourcc(b'I', b'C', b'R', b'D');
pub const AVIFOURCC_ICRP: VlcFourcc = fourcc(b'I', b'C', b'R', b'P');
pub const AVIFOURCC_IDIM: VlcFourcc = fourcc(b'I', b'D', b'I', b'M');
pub const AVIFOURCC_IDPI: VlcFourcc = fourcc(b'I', b'D', b'P', b'I');
pub const AVIFOURCC_IENG: VlcFourcc = fourcc(b'I', b'E', b'N', b'G');
pub const AVIFOURCC_IGNR: VlcFourcc = fourcc(b'I', b'G', b'N', b'R');
pub const AVIFOURCC_ISGN: VlcFourcc = fourcc(b'I', b'S', b'G', b'N');
pub const AVIFOURCC_IKEY: VlcFourcc = fourcc(b'I', b'K', b'E', b'Y');
pub const AVIFOURCC_ILGT: VlcFourcc = fourcc(b'I', b'L', b'G', b'T');
pub const AVIFOURCC_IMED: VlcFourcc = fourcc(b'I', b'M', b'E', b'D');
pub const AVIFOURCC_INAM: VlcFourcc = fourcc(b'I', b'N', b'A', b'M');
pub const AVIFOURCC_IPLT: VlcFourcc = fourcc(b'I', b'P', b'L', b'T');
pub const AVIFOURCC_IPRD: VlcFourcc = fourcc(b'I', b'P', b'R', b'D');
pub const AVIFOURCC_ISBJ: VlcFourcc = fourcc(b'I', b'S', b'B', b'J');
pub const AVIFOURCC_ISFT: VlcFourcc = fourcc(b'I', b'S', b'F', b'T');
pub const AVIFOURCC_ISHP: VlcFourcc = fourcc(b'I', b'S', b'H', b'P');
pub const AVIFOURCC_ISRC: VlcFourcc = fourcc(b'I', b'S', b'R', b'C');
pub const AVIFOURCC_ISRF: VlcFourcc = fourcc(b'I', b'S', b'R', b'F');
pub const AVIFOURCC_ITCH: VlcFourcc = fourcc(b'I', b'T', b'C', b'H');
pub const AVIFOURCC_ISMP: VlcFourcc = fourcc(b'I', b'S', b'M', b'P');
pub const AVIFOURCC_IDIT: VlcFourcc = fourcc(b'I', b'D', b'I', b'T');
pub const AVIFOURCC_ILNG: VlcFourcc = fourcc(b'I', b'L', b'N', b'G');
pub const AVIFOURCC_IRTD: VlcFourcc = fourcc(b'I', b'R', b'T', b'D');
pub const AVIFOURCC_IWEB: VlcFourcc = fourcc(b'I', b'W', b'E', b'B');
pub const AVIFOURCC_IPRT: VlcFourcc = fourcc(b'I', b'P', b'R', b'T');
pub const AVIFOURCC_IWRI: VlcFourcc = fourcc(b'I', b'W', b'R', b'I');
pub const AVIFOURCC_IPRO: VlcFourcc = fourcc(b'I', b'P', b'R', b'O');
pub const AVIFOURCC_ICNM: VlcFourcc = fourcc(b'I', b'C', b'N', b'M');
pub const AVIFOURCC_IPDS: VlcFourcc = fourcc(b'I', b'P', b'D', b'S');
pub const AVIFOURCC_IEDT: VlcFourcc = fourcc(b'I', b'E', b'D', b'T');
pub const AVIFOURCC_ICDS: VlcFourcc = fourcc(b'I', b'C', b'D', b'S');
pub const AVIFOURCC_IMUS: VlcFourcc = fourcc(b'I', b'M', b'U', b'S');
pub const AVIFOURCC_ISTD: VlcFourcc = fourcc(b'I', b'S', b'T', b'D');
pub const AVIFOURCC_IDST: VlcFourcc = fourcc(b'I', b'D', b'S', b'T');
pub const AVIFOURCC_ICNT: VlcFourcc = fourcc(b'I', b'C', b'N', b'T');
pub const AVIFOURCC_ISTR: VlcFourcc = fourcc(b'I', b'S', b'T', b'R');
pub const AVIFOURCC_IFRM: VlcFourcc = fourcc(b'I', b'F', b'R', b'M');
pub const AVIFOURCC_IAS1: VlcFourcc = fourcc(b'I', b'A', b'S', b'1');

// AVI TwoCCs
pub const AVITWOCC_WB: u16 = twocc(b'w', b'b');
pub const AVITWOCC_DB: u16 = twocc(b'd', b'b');
pub const AVITWOCC_DC: u16 = twocc(b'd', b'c');
pub const AVITWOCC_PC: u16 = twocc(b'p', b'c');
pub const AVITWOCC_AC: u16 = twocc(b'A', b'C');
pub const AVITWOCC_TX: u16 = twocc(b't', b'x');
pub const AVITWOCC_SB: u16 = twocc(b's', b'b');

// Codec FourCCs
pub const FOURCC_DXSB: VlcFourcc = fourcc(b'D', b'X', b'S', b'B');
pub const FOURCC_XVID: VlcFourcc = fourcc(b'X', b'V', b'I', b'D');
pub const FOURCC_AVC1: VlcFourcc = fourcc(b'a', b'v', b'c', b'1');

pub const QNAP_FCC_W264: VlcFourcc = fourcc(b'w', b'2', b'6', b'4');
pub const QNAP_FCC_Q264_LOWER: VlcFourcc = fourcc(b'q', b'2', b'6', b'4');
pub const QNAP_FCC_Q264: VlcFourcc = fourcc(b'Q', b'2', b'6', b'4');
pub const QNAP_FCC_WMP4: VlcFourcc = fourcc(b'w', b'M', b'P', b'4');
pub const QNAP_FCC_QMP4_LOWER: VlcFourcc = fourcc(b'q', b'M', b'P', b'4');
pub const QNAP_FCC_QMP4: VlcFourcc = fourcc(b'Q', b'M', b'P', b'4');
pub const QNAP_FCC_WIVG: VlcFourcc = fourcc(b'w', b'I', b'V', b'G');
pub const QNAP_FCC_QIVG_LOWER: VlcFourcc = fourcc(b'q', b'I', b'V', b'G');
pub const QNAP_FCC_QIVG: VlcFourcc = fourcc(b'Q', b'I', b'V', b'G');

pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_U8: VlcFourcc = fourcc(b'u', b'8', b' ', b' ');
pub const VLC_CODEC_S16L: VlcFourcc = fourcc(b's', b'1', b'6', b'l');
pub const VLC_CODEC_S24L: VlcFourcc = fourcc(b's', b'2', b'4', b'l');
pub const VLC_CODEC_S32L: VlcFourcc = fourcc(b's', b'3', b'2', b'l');
pub const VLC_CODEC_FL32: VlcFourcc = fourcc(b'f', b'3', b'2', b'l');
pub const VLC_CODEC_ALAW: VlcFourcc = fourcc(b'a', b'l', b'a', b'w');
pub const VLC_CODEC_MULAW: VlcFourcc = fourcc(b'm', b'l', b'a', b'w');
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = fourcc(b'm', b's', 0x00, 0x02);
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = fourcc(b'm', b's', 0x00, 0x11);
pub const VLC_CODEC_MPGA: VlcFourcc = fourcc(b'm', b'p', b'g', b'a');
pub const VLC_CODEC_MP4A: VlcFourcc = fourcc(b'm', b'p', b'4', b'a');
pub const VLC_CODEC_A52: VlcFourcc = fourcc(b'a', b'5', b'2', b' ');
pub const VLC_CODEC_DTS: VlcFourcc = fourcc(b'd', b't', b's', b' ');
pub const VLC_CODEC_VORBIS: VlcFourcc = fourcc(b'v', b'o', b'r', b'b');
pub const VLC_CODEC_FLAC: VlcFourcc = fourcc(b'f', b'l', b'a', b'c');

pub const VLC_CODEC_DIV1: VlcFourcc = fourcc(b'D', b'I', b'V', b'1');
pub const VLC_CODEC_DIV2: VlcFourcc = fourcc(b'D', b'I', b'V', b'2');
pub const VLC_CODEC_DIV3: VlcFourcc = fourcc(b'D', b'I', b'V', b'3');
pub const VLC_CODEC_WMV1: VlcFourcc = fourcc(b'W', b'M', b'V', b'1');
pub const VLC_CODEC_MP4V: VlcFourcc = fourcc(b'm', b'p', b'4', b'v');
pub const VLC_CODEC_H264: VlcFourcc = fourcc(b'h', b'2', b'6', b'4');
pub const VLC_CODEC_HEVC: VlcFourcc = fourcc(b'h', b'e', b'v', b'c');
pub const VLC_CODEC_DV: VlcFourcc = fourcc(b'd', b'v', b's', b'd');
pub const VLC_CODEC_SPEEDHQ: VlcFourcc = fourcc(b'S', b'H', b'Q', b'2');

pub const VLC_CODEC_XRGB: VlcFourcc = fourcc(b'R', b'V', b'3', b'2');
pub const VLC_CODEC_XBGR: VlcFourcc = fourcc(b'X', b'B', b'G', b'R');
pub const VLC_CODEC_RGBX: VlcFourcc = fourcc(b'R', b'G', b'B', b'X');
pub const VLC_CODEC_BGRX: VlcFourcc = fourcc(b'B', b'G', b'R', b'X');
pub const VLC_CODEC_ARGB: VlcFourcc = fourcc(b'A', b'R', b'G', b'B');
pub const VLC_CODEC_ABGR: VlcFourcc = fourcc(b'A', b'B', b'G', b'R');
pub const VLC_CODEC_RGBA: VlcFourcc = fourcc(b'R', b'G', b'B', b'A');
pub const VLC_CODEC_BGRA: VlcFourcc = fourcc(b'B', b'G', b'R', b'A');
pub const VLC_CODEC_RGB24: VlcFourcc = fourcc(b'R', b'V', b'2', b'4');
pub const VLC_CODEC_BGR24: VlcFourcc = fourcc(b'B', b'G', b'R', b'3');
pub const VLC_CODEC_RGB565LE: VlcFourcc = fourcc(b'R', b'5', b'6', b'L');
pub const VLC_CODEC_BGR565LE: VlcFourcc = fourcc(b'B', b'5', b'6', b'L');
pub const VLC_CODEC_RGB555LE: VlcFourcc = fourcc(b'R', b'5', b'5', b'L');
pub const VLC_CODEC_BGR555LE: VlcFourcc = fourcc(b'B', b'5', b'5', b'L');
pub const VLC_CODEC_RGBP: VlcFourcc = fourcc(b'R', b'G', b'B', b'P');
pub const VLC_CODEC_GREY: VlcFourcc = fourcc(b'G', b'R', b'E', b'Y');
pub const VLC_CODEC_I410: VlcFourcc = fourcc(b'I', b'4', b'1', b'0');

// ---------------------------------------------------------------------------
// Utility helpers
// ---------------------------------------------------------------------------

/// Round `x` up to an even byte boundary (`__EVEN(x)` in C).
#[inline]
pub const fn even_size(x: u32) -> u32 {
    if (x & 1) != 0 { x.saturating_add(1) } else { x }
}

#[inline]
fn get_u16_le(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}

#[inline]
fn get_u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

#[inline]
fn get_u32_be(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

#[inline]
fn get_u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// Convert raw CP1252/ASCII bytes up to the first NUL into UTF-8 `String`.
pub fn from_acp(raw: &[u8]) -> String {
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let slice = &raw[..end];
    if let Ok(s) = std::str::from_utf8(slice) {
        return s.to_owned();
    }
    // Minimal CP1252 decode fallback for bytes 0x80..=0x9F + Latin-1
    const CP1252_80_9F: [char; 32] = [
        '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}',
        '\u{017D}', '\u{FFFD}', '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
    ];
    let mut out = String::with_capacity(slice.len());
    for &b in slice {
        if (0x80..=0x9F).contains(&b) {
            out.push(CP1252_80_9F[(b - 0x80) as usize]);
        } else {
            out.push(b as char);
        }
    }
    out
}

/// Decode UTF-16LE bytes (used in GAB2 subtitle names) to a `String`.
fn from_utf16le(raw: &[u8]) -> String {
    let mut u16s = Vec::with_capacity(raw.len() / 2);
    for chunk in raw.chunks_exact(2) {
        let code = u16::from_le_bytes([chunk[0], chunk[1]]);
        if code == 0 {
            break;
        }
        u16s.push(code);
    }
    String::from_utf16_lossy(&u16s)
}

/// Check if a FourCC belongs to QNAP proprietary codecs (`IsQNAPCodec`).
pub const fn is_qnap_codec(bi_compression: VlcFourcc) -> bool {
    matches!(
        bi_compression,
        QNAP_FCC_W264
            | QNAP_FCC_Q264_LOWER
            | QNAP_FCC_Q264
            | QNAP_FCC_WMP4
            | QNAP_FCC_QMP4_LOWER
            | QNAP_FCC_QMP4
            | QNAP_FCC_WIVG
            | QNAP_FCC_QIVG_LOWER
            | QNAP_FCC_QIVG
    )
}

/// Parse an XSUB sample timestamp prefix `[H:MM:SS.mmm-H:MM:SS.mmm]`.
pub fn extract_xsub_sample_info(buf: &[u8]) -> VlcResult<(VlcTick, VlcTick)> {
    if buf.len() < XSUB_HEADER_SIZE {
        return Err(VlcError::InvalidArg("XSUB header too short".into()));
    }
    let s = std::str::from_utf8(&buf[..XSUB_HEADER_SIZE])
        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in XSUB header".into()))?;
    if !s.starts_with('[') || !s.ends_with(']') {
        return Err(VlcError::InvalidArg("missing XSUB brackets".into()));
    }
    let inner = &s[1..s.len() - 1];
    let (lhs, rhs) = inner
        .split_once('-')
        .ok_or_else(|| VlcError::InvalidArg("missing XSUB dash".into()))?;

    let parse_ts = |part: &str| -> VlcResult<VlcTick> {
        let (hms, ms_str) = part
            .split_once('.')
            .ok_or_else(|| VlcError::InvalidArg("missing XSUB millisecond dot".into()))?;
        let mut cols = hms.split(':');
        let h: i64 = cols
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| VlcError::InvalidArg("bad XSUB hour".into()))?;
        let m: i64 = cols
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| VlcError::InvalidArg("bad XSUB minute".into()))?;
        let sec: i64 = cols
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| VlcError::InvalidArg("bad XSUB second".into()))?;
        if cols.next().is_some() || ms_str.len() != 3 {
            return Err(VlcError::InvalidArg("bad XSUB timestamp format".into()));
        }
        let ms: i64 = ms_str
            .parse()
            .map_err(|_| VlcError::InvalidArg("bad XSUB millisecond".into()))?;
        Ok(vlc_tick_from_sec(h * 3600 + m * 60 + sec) + vlc_tick_from_ms(ms))
    };

    Ok((parse_ts(lhs)?, parse_ts(rhs)?))
}

// ---------------------------------------------------------------------------
// Stream & ES Output abstractions
// ---------------------------------------------------------------------------

/// Stream abstraction mirroring VLC's `stream_t` access operations needed by `avi.c`.
pub trait AviStream {
    fn tell(&self) -> u64;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    fn read_bytes(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    fn skip(&mut self, len: u64) -> VlcResult<()>;
    fn size(&self) -> Option<u64>;
    fn can_seek(&self) -> bool;
    fn can_fast_seek(&self) -> bool;
}

/// In-memory `AviStream` implementation useful for embedded buffers and unit tests.
#[derive(Debug, Clone)]
pub struct MemoryAviStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    fast_seekable: bool,
}

impl MemoryAviStream {
    pub fn new(data: Vec<u8>, seekable: bool, fast_seekable: bool) -> Self {
        Self {
            data,
            pos: 0,
            seekable,
            fast_seekable,
        }
    }
}

impl AviStream for MemoryAviStream {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(pos).map_err(|_| VlcError::InvalidArg("seek overflow".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos = target;
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = avail.min(len);
        Ok(self.data[self.pos..self.pos + n].to_vec())
    }

    fn read_bytes(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        if self.pos.saturating_add(len) > self.data.len() {
            return Err(VlcError::Eof);
        }
        let out = self.data[self.pos..self.pos + len].to_vec();
        self.pos += len;
        Ok(out)
    }

    fn skip(&mut self, len: u64) -> VlcResult<()> {
        let len_usize =
            usize::try_from(len).map_err(|_| VlcError::InvalidArg("skip overflow".into()))?;
        if self.pos.saturating_add(len_usize) > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos += len_usize;
        Ok(())
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fast_seek(&self) -> bool {
        self.fast_seekable
    }
}

/// Elementary stream output interface mirroring `es_out_t`.
pub trait EsSink {
    fn add_es(&mut self, fmt: &EsFormat) -> usize;
    fn del_es(&mut self, es_id: usize);
    fn is_es_selected(&self, es_id: usize) -> bool;
    fn send(&mut self, es_id: usize, frame: VlcFrame);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn set_next_display_time(&mut self, time: VlcTick);
}

/// Simple in-memory `EsSink` collecting output frames and PCR updates.
#[derive(Debug, Default)]
pub struct CollectingEsSink {
    pub formats: Vec<Option<EsFormat>>,
    pub selected: Vec<bool>,
    pub sent_frames: Vec<(usize, VlcFrame)>,
    pub pcr_history: Vec<VlcTick>,
    pub next_display_time: Option<VlcTick>,
}

impl EsSink for CollectingEsSink {
    fn add_es(&mut self, fmt: &EsFormat) -> usize {
        let id = self.formats.len();
        self.formats.push(Some(fmt.clone()));
        self.selected.push(true);
        id
    }

    fn del_es(&mut self, es_id: usize) {
        if let Some(slot) = self.formats.get_mut(es_id) {
            *slot = None;
        }
        if let Some(sel) = self.selected.get_mut(es_id) {
            *sel = false;
        }
    }

    fn is_es_selected(&self, es_id: usize) -> bool {
        self.selected.get(es_id).copied().unwrap_or(false)
    }

    fn send(&mut self, es_id: usize, frame: VlcFrame) {
        self.sent_frames.push((es_id, frame));
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcr_history.push(pcr);
    }

    fn set_next_display_time(&mut self, time: VlcTick) {
        self.next_display_time = Some(time);
    }
}

// ---------------------------------------------------------------------------
// Module options & control types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AviIndexMode {
    AskForAction = 0,
    AlwaysFix = 1,
    NeverFix = 2,
    FixWhenNecessary = 3,
}

#[derive(Debug, Clone)]
pub struct AviOptions {
    pub force_interleaved: bool,
    pub index_mode: AviIndexMode,
    /// Optional decision for `AviIndexMode::AskForAction`:
    /// `Some(0)` = Do not play (abort), `Some(1)` = Build index then play, `Some(2)` / `None` = Play as is.
    pub ask_index_response: Option<u8>,
}

impl Default for AviOptions {
    fn default() -> Self {
        Self {
            force_interleaved: false,
            index_mode: AviIndexMode::AskForAction,
            ask_index_response: Some(2),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
    Error(VlcError),
}

#[derive(Debug, Clone, Default)]
pub struct AudioFormatInfo {
    pub channels: u16,
    pub rate: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

#[derive(Debug, Clone, Default)]
pub struct VideoFormatInfo {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar: VlcRational,
    pub chroma: VlcFourcc,
    pub palette: Vec<[u8; 4]>,
}

#[derive(Debug, Clone, Default)]
pub struct SubFormatInfo {
    pub original_frame_width: u32,
    pub original_frame_height: u32,
}

#[derive(Debug, Clone, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: Option<VlcFourcc>,
    pub id: u32,
    pub bitrate: u32,
    pub packetized: bool,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
    pub audio: AudioFormatInfo,
    pub video: VideoFormatInfo,
    pub subs: SubFormatInfo,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

// ---------------------------------------------------------------------------
// AVI chunk AST & parser (self-contained equivalent of libavi)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Idx1Entry {
    pub fourcc: VlcFourcc,
    pub flags: u32,
    pub pos: u32,
    pub length: u32,
}

#[derive(Debug, Clone, Default)]
pub struct AviChunkAvih {
    pub microsec_per_frame: u32,
    pub max_bytes_per_sec: u32,
    pub padding_granularity: u32,
    pub flags: u32,
    pub total_frames: u32,
    pub initial_frames: u32,
    pub streams: u32,
    pub suggested_buffer_size: u32,
    pub width: u32,
    pub height: u32,
    pub scale: u32,
    pub rate: u32,
    pub start: u32,
    pub length: u32,
}

#[derive(Debug, Clone, Default)]
pub struct AviChunkStrh {
    pub stream_type: VlcFourcc,
    pub handler: VlcFourcc,
    pub flags: u32,
    pub priority_language: u32,
    pub initial_frames: u32,
    pub scale: u32,
    pub rate: u32,
    pub start: u32,
    pub length: u32,
    pub suggested_buffer_size: u32,
    pub quality: u32,
    pub sample_size: u32,
}

#[derive(Debug, Clone, Default)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
    pub sub_format_data1: Option<u32>,
    pub extra: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct BitmapInfoHeader {
    pub size: u32,
    pub width: u32,
    pub height: u32,
    pub planes: u16,
    pub bit_count: u16,
    pub compression: u32,
    pub size_image: u32,
    pub x_pels_per_meter: u32,
    pub y_pels_per_meter: u32,
    pub clr_used: u32,
    pub clr_important: u32,
    pub raw_chunk_size: usize,
    pub extra: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct AviChunkVprp {
    pub video_format_token: u32,
    pub video_standard: u32,
    pub vertical_refresh: u32,
    pub h_total_in_t: u32,
    pub v_total_in_lines: u32,
    pub frame_aspect_ratio: u32,
    pub frame_width_in_pixels: u32,
    pub frame_height_in_pixels: u32,
    pub nb_fields_per_frame: u32,
}

#[derive(Debug, Clone, Default)]
pub struct IndxStdEntry {
    pub offset: u32,
    pub size: u32,
}

#[derive(Debug, Clone, Default)]
pub struct IndxFieldEntry {
    pub offset: u32,
    pub size: u32,
    pub offset_field2: u32,
}

#[derive(Debug, Clone, Default)]
pub struct IndxSuperEntry {
    pub offset: u64,
    pub size: u32,
    pub duration: u32,
}

#[derive(Debug, Clone, Default)]
pub struct AviChunkIndx {
    pub longs_per_entry: i16,
    pub index_subtype: i8,
    pub index_type: i8,
    pub entries_in_use: u32,
    pub id: VlcFourcc,
    pub base_offset: u64,
    pub std_entries: Vec<IndxStdEntry>,
    pub field_entries: Vec<IndxFieldEntry>,
    pub super_entries: Vec<IndxSuperEntry>,
}

#[derive(Debug, Clone)]
pub enum AviChunkData {
    None,
    List { list_type: VlcFourcc },
    Avih(AviChunkAvih),
    Strh(AviChunkStrh),
    StrfRaw(Vec<u8>),
    Vprp(AviChunkVprp),
    Idx1(Vec<Idx1Entry>),
    Indx(AviChunkIndx),
    String { tag: String, value: Vec<u8> },
}

#[derive(Debug, Clone)]
pub struct AviChunk {
    pub fourcc: VlcFourcc,
    pub size: u64,
    pub pos: u64,
    pub depth: usize,
    pub data: AviChunkData,
    pub children: Vec<AviChunk>,
}

impl AviChunk {
    pub fn list_type(&self) -> Option<VlcFourcc> {
        match &self.data {
            AviChunkData::List { list_type } => Some(*list_type),
            _ => None,
        }
    }

    pub fn is_list(&self) -> bool {
        matches!(self.data, AviChunkData::List { .. })
    }

    fn matches(&self, fourcc: VlcFourcc, is_list: bool) -> bool {
        if is_list {
            self.is_list() && (self.fourcc == fourcc || self.list_type() == Some(fourcc))
        } else {
            self.fourcc == fourcc
        }
    }

    pub fn count(&self, fourcc: VlcFourcc, is_list: bool) -> usize {
        self.children
            .iter()
            .filter(|c| c.matches(fourcc, is_list))
            .count()
    }

    pub fn find(&self, fourcc: VlcFourcc, mut index: usize, is_list: bool) -> Option<&AviChunk> {
        for c in &self.children {
            if c.matches(fourcc, is_list) {
                if index == 0 {
                    return Some(c);
                }
                index -= 1;
            }
        }
        None
    }

    pub fn find_mut(
        &mut self,
        fourcc: VlcFourcc,
        mut index: usize,
        is_list: bool,
    ) -> Option<&mut AviChunk> {
        for c in &mut self.children {
            if c.matches(fourcc, is_list) {
                if index == 0 {
                    return Some(c);
                }
                index -= 1;
            }
        }
        None
    }
}

fn parse_avih(buf: &[u8]) -> Option<AviChunkAvih> {
    if buf.len() < 56 {
        return None;
    }
    Some(AviChunkAvih {
        microsec_per_frame: get_u32_le(&buf[0..4]),
        max_bytes_per_sec: get_u32_le(&buf[4..8]),
        padding_granularity: get_u32_le(&buf[8..12]),
        flags: get_u32_le(&buf[12..16]),
        total_frames: get_u32_le(&buf[16..20]),
        initial_frames: get_u32_le(&buf[20..24]),
        streams: get_u32_le(&buf[24..28]),
        suggested_buffer_size: get_u32_le(&buf[28..32]),
        width: get_u32_le(&buf[32..36]),
        height: get_u32_le(&buf[36..40]),
        scale: get_u32_le(&buf[40..44]),
        rate: get_u32_le(&buf[44..48]),
        start: get_u32_le(&buf[48..52]),
        length: get_u32_le(&buf[52..56]),
    })
}

fn parse_strh(buf: &[u8]) -> Option<AviChunkStrh> {
    if buf.len() < 48 {
        return None;
    }
    Some(AviChunkStrh {
        stream_type: VlcFourcc(get_u32_le(&buf[0..4])),
        handler: VlcFourcc(get_u32_le(&buf[4..8])),
        flags: get_u32_le(&buf[8..12]),
        priority_language: get_u32_le(&buf[12..16]),
        initial_frames: get_u32_le(&buf[16..20]),
        scale: get_u32_le(&buf[20..24]),
        rate: get_u32_le(&buf[24..28]),
        start: get_u32_le(&buf[28..32]),
        length: get_u32_le(&buf[32..36]),
        suggested_buffer_size: get_u32_le(&buf[36..40]),
        quality: get_u32_le(&buf[40..44]),
        sample_size: get_u32_le(&buf[44..48]),
    })
}

fn parse_vprp(buf: &[u8]) -> Option<AviChunkVprp> {
    if buf.len() < 36 {
        return None;
    }
    Some(AviChunkVprp {
        video_format_token: get_u32_le(&buf[0..4]),
        video_standard: get_u32_le(&buf[4..8]),
        vertical_refresh: get_u32_le(&buf[8..12]),
        h_total_in_t: get_u32_le(&buf[12..16]),
        v_total_in_lines: get_u32_le(&buf[16..20]),
        frame_aspect_ratio: get_u32_le(&buf[20..24]),
        frame_width_in_pixels: get_u32_le(&buf[24..28]),
        frame_height_in_pixels: get_u32_le(&buf[28..32]),
        nb_fields_per_frame: get_u32_le(&buf[32..36]),
    })
}

fn parse_idx1(buf: &[u8]) -> Vec<Idx1Entry> {
    let count = buf.len() / 16;
    let mut entries = Vec::with_capacity(count);
    for chunk in buf.chunks_exact(16) {
        entries.push(Idx1Entry {
            fourcc: VlcFourcc(get_u32_le(&chunk[0..4])),
            flags: get_u32_le(&chunk[4..8]),
            pos: get_u32_le(&chunk[8..12]),
            length: get_u32_le(&chunk[12..16]),
        });
    }
    entries
}

fn parse_indx_chunk(buf: &[u8]) -> Option<AviChunkIndx> {
    if buf.len() < 24 {
        return None;
    }
    let longs_per_entry = i16::from_le_bytes([buf[0], buf[1]]);
    let index_subtype = buf[2] as i8;
    let index_type = buf[3] as i8;
    let entries_in_use = get_u32_le(&buf[4..8]);
    let id = VlcFourcc(get_u32_le(&buf[8..12]));
    let base_offset = get_u64_le(&buf[12..20]);
    let payload = &buf[24..];

    let mut indx = AviChunkIndx {
        longs_per_entry,
        index_subtype,
        index_type,
        entries_in_use,
        id,
        base_offset,
        std_entries: Vec::new(),
        field_entries: Vec::new(),
        super_entries: Vec::new(),
    };

    if index_type == AVI_INDEX_OF_CHUNKS && index_subtype == 0 {
        let max_cnt = (entries_in_use as usize).min(payload.len() / 8);
        indx.entries_in_use = max_cnt as u32;
        for entry in payload.chunks_exact(8).take(max_cnt) {
            indx.std_entries.push(IndxStdEntry {
                offset: get_u32_le(&entry[0..4]),
                size: get_u32_le(&entry[4..8]),
            });
        }
    } else if index_type == AVI_INDEX_OF_CHUNKS && index_subtype == AVI_INDEX_2FIELD {
        let max_cnt = (entries_in_use as usize).min(payload.len() / 12);
        indx.entries_in_use = max_cnt as u32;
        for entry in payload.chunks_exact(12).take(max_cnt) {
            indx.field_entries.push(IndxFieldEntry {
                offset: get_u32_le(&entry[0..4]),
                size: get_u32_le(&entry[4..8]),
                offset_field2: get_u32_le(&entry[8..12]),
            });
        }
    } else if index_type == AVI_INDEX_OF_INDEXES {
        let max_cnt = (entries_in_use as usize).min(payload.len() / 16);
        indx.entries_in_use = max_cnt as u32;
        for entry in payload.chunks_exact(16).take(max_cnt) {
            indx.super_entries.push(IndxSuperEntry {
                offset: get_u64_le(&entry[0..8]),
                size: get_u32_le(&entry[8..12]),
                duration: get_u32_le(&entry[12..16]),
            });
        }
    }
    Some(indx)
}

fn parse_waveformatex(buf: &[u8]) -> Option<WaveFormatEx> {
    if buf.len() < 16 {
        return None;
    }
    let format_tag = get_u16_le(&buf[0..2]);
    let channels = get_u16_le(&buf[2..4]);
    let samples_per_sec = get_u32_le(&buf[4..8]);
    let avg_bytes_per_sec = get_u32_le(&buf[8..12]);
    let block_align = get_u16_le(&buf[12..14]);
    let bits_per_sample = get_u16_le(&buf[14..16]);
    let cb_size = if buf.len() >= 18 {
        get_u16_le(&buf[16..18])
    } else {
        0
    };

    let incb_off = if format_tag == WAVE_FORMAT_EXTENSIBLE {
        22usize // sizeof(WAVEFORMATEXTENSIBLE) - sizeof(WAVEFORMATEX)
    } else {
        0usize
    };
    let sub_format_data1 = if format_tag == WAVE_FORMAT_EXTENSIBLE && buf.len() >= 18 + 22 {
        Some(get_u32_le(&buf[18 + 6..18 + 10]))
    } else {
        None
    };

    let mut extra = Vec::new();
    if buf.len() >= 18 + usize::from(cb_size) && usize::from(cb_size) > incb_off {
        let extra_len = usize::from(cb_size) - incb_off;
        let start = 18 + incb_off;
        if start + extra_len <= buf.len() {
            extra.extend_from_slice(&buf[start..start + extra_len]);
        }
    }

    Some(WaveFormatEx {
        format_tag,
        channels,
        samples_per_sec,
        avg_bytes_per_sec,
        block_align,
        bits_per_sample,
        cb_size,
        sub_format_data1,
        extra,
    })
}

fn parse_bitmapinfoheader_raw(buf: &[u8]) -> Option<BitmapInfoHeader> {
    if buf.len() < 40 {
        return None;
    }
    Some(BitmapInfoHeader {
        size: get_u32_le(&buf[0..4]),
        width: get_u32_le(&buf[4..8]),
        height: get_u32_le(&buf[8..12]),
        planes: get_u16_le(&buf[12..14]),
        bit_count: get_u16_le(&buf[14..16]),
        compression: get_u32_le(&buf[16..20]),
        size_image: get_u32_le(&buf[20..24]),
        x_pels_per_meter: get_u32_le(&buf[24..28]),
        y_pels_per_meter: get_u32_le(&buf[28..32]),
        clr_used: get_u32_le(&buf[32..36]),
        clr_important: get_u32_le(&buf[36..40]),
        raw_chunk_size: buf.len(),
        extra: buf[40..].to_vec(),
    })
}

fn is_string_fourcc(fcc: VlcFourcc) -> bool {
    let b = fcc.to_bytes();
    fcc == AVIFOURCC_STRN || (b[0] == b'I' && b.iter().all(|c| c.is_ascii_alphanumeric()))
}

fn read_chunk<S: AviStream>(stream: &mut S, depth: usize, read_movi_children: bool) -> VlcResult<AviChunk> {
    if depth > 16 {
        return Err(VlcError::Generic("AVI chunk nesting too deep".into()));
    }
    let pos = stream.tell();
    let hdr = stream.read_bytes(8)?;
    let fourcc = VlcFourcc(get_u32_le(&hdr[0..4]));
    let size = u64::from(get_u32_le(&hdr[4..8]));
    let padded_size = size.saturating_add(size & 1);
    let end_pos = pos.saturating_add(8).saturating_add(padded_size);

    if fourcc == AVIFOURCC_RIFF || fourcc == AVIFOURCC_ON2 || fourcc == AVIFOURCC_LIST {
        if size < 4 {
            return Err(VlcError::Generic("RIFF/LIST chunk too small".into()));
        }
        let lt_bytes = stream.read_bytes(4)?;
        let list_type = VlcFourcc(get_u32_le(&lt_bytes));
        let mut chunk = AviChunk {
            fourcc,
            size,
            pos,
            depth,
            data: AviChunkData::List { list_type },
            children: Vec::new(),
        };

        if list_type == AVIFOURCC_MOVI && !read_movi_children {
            // Do not eagerly descend into movi unless asked; skip to end if seekable
            if stream.can_seek() {
                let target = match stream.size() {
                    Some(sz) => end_pos.min(sz),
                    None => end_pos,
                };
                let _ = stream.seek(target);
            }
            return Ok(chunk);
        }

        while stream.tell().saturating_add(8) <= end_pos {
            match read_chunk(stream, depth + 1, read_movi_children) {
                Ok(child) => chunk.children.push(child),
                Err(_) => break,
            }
        }
        if stream.can_seek() && stream.tell() < end_pos {
            let target = match stream.size() {
                Some(sz) => end_pos.min(sz),
                None => end_pos,
            };
            let _ = stream.seek(target);
        }
        return Ok(chunk);
    }

    // Leaf chunk
    let data = if padded_size <= 64 * 1024 * 1024 {
        let to_read = usize::try_from(size).unwrap_or(0);
        let payload = if to_read > 0 {
            stream.read_bytes(to_read)?
        } else {
            Vec::new()
        };
        if (size & 1) != 0 {
            let _ = stream.skip(1);
        }
        if fourcc == AVIFOURCC_AVIH || fourcc == AVIFOURCC_ON2H {
            parse_avih(&payload)
                .map(AviChunkData::Avih)
                .unwrap_or(AviChunkData::None)
        } else if fourcc == AVIFOURCC_STRH {
            parse_strh(&payload)
                .map(AviChunkData::Strh)
                .unwrap_or(AviChunkData::None)
        } else if fourcc == AVIFOURCC_STRF {
            AviChunkData::StrfRaw(payload)
        } else if fourcc == AVIFOURCC_VPRP {
            parse_vprp(&payload)
                .map(AviChunkData::Vprp)
                .unwrap_or(AviChunkData::None)
        } else if fourcc == AVIFOURCC_IDX1 {
            AviChunkData::Idx1(parse_idx1(&payload))
        } else if fourcc == AVIFOURCC_INDX {
            parse_indx_chunk(&payload)
                .map(AviChunkData::Indx)
                .unwrap_or(AviChunkData::None)
        } else if is_string_fourcc(fourcc) {
            AviChunkData::String {
                tag: fourcc.to_string(),
                value: payload,
            }
        } else {
            AviChunkData::None
        }
    } else {
        stream.skip(padded_size)?;
        AviChunkData::None
    };

    Ok(AviChunk {
        fourcc,
        size,
        pos,
        depth,
        data,
        children: Vec::new(),
    })
}

/// Read root RIFF chunks (equivalent to `AVI_ChunkReadRoot`).
pub fn avi_chunk_read_root<S: AviStream>(stream: &mut S) -> VlcResult<AviChunk> {
    let mut root = AviChunk {
        fourcc: VlcFourcc(0),
        size: 0,
        pos: 0,
        depth: 0,
        data: AviChunkData::List {
            list_type: VlcFourcc(0),
        },
        children: Vec::new(),
    };

    let ck = read_chunk(stream, 1, false)?;
    root.children.push(ck);

    // If seekable, probe for additional RIFF/AVIX chunks at top level
    if stream.can_seek() {
        let file_size = stream.size().unwrap_or(u64::MAX);
        while stream.tell().saturating_add(12) <= file_size {
            let peek = stream.peek(8)?;
            if peek.len() < 8 {
                break;
            }
            let fcc = VlcFourcc(get_u32_le(&peek[0..4]));
            if fcc != AVIFOURCC_RIFF && fcc != AVIFOURCC_LIST && fcc != AVIFOURCC_JUNK {
                break;
            }
            match read_chunk(stream, 1, false) {
                Ok(next_ck) => root.children.push(next_ck),
                Err(_) => break,
            }
        }
    }
    Ok(root)
}

/// Fetch trailing `idx1` chunk if it was not inside the first pass (`AVI_ChunkFetchIndexes`).
pub fn avi_chunk_fetch_indexes<S: AviStream>(stream: &mut S, riff: &mut AviChunk) -> VlcResult<()> {
    if riff.find(AVIFOURCC_IDX1, 0, false).is_some() {
        return Ok(());
    }
    let movi = riff
        .find(AVIFOURCC_MOVI, 0, true)
        .ok_or_else(|| VlcError::NotFound("movi chunk not found".into()))?;
    let after_movi = movi
        .pos
        .saturating_add(8)
        .saturating_add(movi.size.saturating_add(movi.size & 1));
    stream.seek(after_movi)?;
    while let Ok(ck) = read_chunk(stream, 2, false) {
        let is_idx1 = ck.fourcc == AVIFOURCC_IDX1;
        riff.children.push(ck);
        if is_idx1 {
            return Ok(());
        }
    }
    Err(VlcError::NotFound("idx1 chunk not found".into()))
}

// ---------------------------------------------------------------------------
// BITMAPINFOHEADER parsing (`bitmapinfoheader.h`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Default)]
pub struct BitmapInfoHeaderProps {
    pub flipped: bool,
    pub stride: u32,
}

const BITMAP_RGB_MASKS: &[(VlcFourcc, u32, u32, u32, u32, u8)] = &[
    (VLC_CODEC_XRGB, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0x0000_0000, 32),
    (VLC_CODEC_XBGR, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0x0000_0000, 32),
    (VLC_CODEC_RGBX, 0xff00_0000, 0x00ff_0000, 0x0000_ff00, 0x0000_0000, 32),
    (VLC_CODEC_BGRX, 0x0000_ff00, 0x00ff_0000, 0xff00_0000, 0x0000_0000, 32),
    (VLC_CODEC_ARGB, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000, 32),
    (VLC_CODEC_ABGR, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0xff00_0000, 32),
    (VLC_CODEC_RGBA, 0xff00_0000, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 32),
    (VLC_CODEC_BGRA, 0x0000_ff00, 0x00ff_0000, 0xff00_0000, 0x0000_00ff, 32),
    (VLC_CODEC_RGB24, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0x0000_0000, 24),
    (VLC_CODEC_BGR24, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0x0000_0000, 24),
    (VLC_CODEC_RGB565LE, 0xf800, 0x07e0, 0x001f, 0x0000, 16),
    (VLC_CODEC_BGR565LE, 0x001f, 0x07e0, 0xf800, 0x0000, 16),
    (VLC_CODEC_RGB555LE, 0x7c00, 0x03e0, 0x001f, 0x0000, 15),
    (VLC_CODEC_BGR555LE, 0x001f, 0x03e0, 0x7c00, 0x0000, 15),
];

pub fn parse_bitmap_info_header(
    bih: &BitmapInfoHeader,
    fmt: &mut EsFormat,
    props: &mut BitmapInfoHeaderProps,
) -> VlcResult<()> {
    let bi_extra = &bih.extra;

    if bih.compression == BI_RGB || bih.compression == BI_BITFIELDS {
        let mut bi_compression = bih.compression;
        match bih.bit_count {
            32 | 24 | 16 | 15 => {}
            9 => {
                fmt.codec = VLC_CODEC_I410;
                fmt.video.chroma = VLC_CODEC_I410;
            }
            8 => {
                let c = if bih.clr_used != 0 {
                    VLC_CODEC_RGBP
                } else {
                    VLC_CODEC_GREY
                };
                fmt.codec = c;
                fmt.video.chroma = c;
            }
            _ => {
                if bih.clr_used < 8 {
                    fmt.codec = VLC_CODEC_RGBP;
                    fmt.video.chroma = VLC_CODEC_RGBP;
                }
            }
        }

        if bih.compression == BI_BITFIELDS {
            if bi_extra.len() >= 12 {
                let rmask = get_u32_le(&bi_extra[0..4]);
                let gmask = get_u32_le(&bi_extra[4..8]);
                let bmask = get_u32_le(&bi_extra[8..12]);
                let amask = if bi_extra.len() >= 16 {
                    get_u32_le(&bi_extra[12..16])
                } else {
                    0
                };
                let known = BITMAP_RGB_MASKS.iter().find(|m| {
                    m.5 as u16 == bih.bit_count
                        && m.1 == rmask
                        && m.2 == gmask
                        && m.3 == bmask
                        && m.4 == amask
                });
                if let Some(m) = known {
                    fmt.codec = m.0;
                    fmt.video.chroma = m.0;
                } else {
                    return Err(VlcError::Unsupported("unsupported BI_BITFIELDS mask".into()));
                }
            } else {
                bi_compression = BI_RGB;
            }
        } else if fmt.codec == VLC_CODEC_RGBP {
            let entries = (bi_extra.len() / 4).min(256);
            fmt.video.palette.clear();
            for k in 0..entries {
                fmt.video.palette.push([
                    bi_extra[4 * k],
                    bi_extra[4 * k + 1],
                    bi_extra[4 * k + 2],
                    0xFF,
                ]);
            }
        }

        if bi_compression == BI_RGB {
            let bi_rgb_chroma = match bih.bit_count {
                32 => VLC_CODEC_XBGR,
                24 => VLC_CODEC_BGR24,
                16 => VLC_CODEC_BGR565LE,
                15 => VLC_CODEC_BGR555LE,
                _ => return Err(VlcError::InvalidArg("unsupported BI_RGB bit depth".into())),
            };
            fmt.codec = bi_rgb_chroma;
            fmt.video.chroma = bi_rgb_chroma;
        }

        props.stride = bih.width.saturating_mul(u32::from(bih.bit_count >> 3));
        if bih.height <= i32::MAX as u32 {
            props.flipped = true;
        }
    } else {
        fmt.codec = avi_fourcc_get_codec(EsCategory::Video, VlcFourcc(bih.compression));
        if !bi_extra.is_empty() {
            fmt.extra = bi_extra.clone();
        }
    }

    let height = if bih.height > i32::MAX as u32 {
        bih.height.wrapping_neg()
    } else {
        bih.height
    };
    fmt.video.width = bih.width;
    fmt.video.height = height;
    fmt.video.visible_width = bih.width;
    fmt.video.visible_height = height;
    if fmt.video.chroma == VLC_CODEC_UNKNOWN {
        fmt.video.chroma = fmt.codec;
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Core AVI demuxer structures (`avi_packet_t`, `avi_entry_t`, `avi_index_t`, `avi_track_t`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct AviPacket {
    pub fourcc: VlcFourcc,
    pub pos: u64,
    pub size: u32,
    pub list_type: VlcFourcc,
    pub peek: [u8; 8],
    pub stream: usize,
    pub cat: EsCategory,
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AviEntry {
    pub pos: u64,
    pub flags: u32,
    pub length: u32,
    pub length_total: u64,
}

#[derive(Debug, Clone, Default)]
pub struct AviIndex {
    pub entries: Vec<AviEntry>,
}

impl AviIndex {
    pub fn init(&mut self) {
        self.entries.clear();
    }

    pub fn clean(&mut self) {
        self.entries.clear();
        self.entries.shrink_to_fit();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Append an index entry while updating `*last_pos` and cumulative `length_total`.
    pub fn append(&mut self, last_pos: &mut u64, mut entry: AviEntry) -> Option<usize> {
        if *last_pos < entry.pos {
            *last_pos = entry.pos;
        }
        if self.entries.len() >= MAX_INDEX_ENTRIES {
            return None;
        }
        if self.entries.capacity() == self.entries.len() {
            let reserve = INDEX_EXTENT.min(MAX_INDEX_ENTRIES - self.entries.len());
            self.entries.reserve(reserve);
        }
        entry.length_total = match self.entries.last() {
            Some(prev) => prev.length_total.saturating_add(u64::from(prev.length)),
            None => 0,
        };
        let idx = self.entries.len();
        self.entries.push(entry);
        Some(idx)
    }
}

#[derive(Debug, Copy, Clone, Default)]
pub struct TrackDemuxCtx {
    pub ok: bool,
    pub to_read: i64,
    pub pos_f: i64,
}

#[derive(Debug, Clone)]
pub struct AviTrack {
    pub activated: bool,
    pub eof: bool,

    pub rate: u32,
    pub scale: u32,
    pub samplesize: u32,

    pub bih_props: BitmapInfoHeaderProps,
    pub is_qnap: bool,

    pub fmt: EsFormat,
    pub es_id: Option<usize>,
    pub next_block_flags: u32,

    pub dv_audio_rate: i32,
    pub es_dv_audio_id: Option<usize>,

    pub last_embedded_endtime: VlcTick,
    pub next_embedded_time: VlcTick,

    pub idx: AviIndex,
    pub idx_pos_c: usize,
    pub idx_pos_b: usize,

    pub block_no: u64,
    pub block_size: u32,

    pub demux_ctx: TrackDemuxCtx,
}

impl Default for AviTrack {
    fn default() -> Self {
        Self {
            activated: false,
            eof: false,
            rate: 0,
            scale: 0,
            samplesize: 0,
            bih_props: BitmapInfoHeaderProps::default(),
            is_qnap: false,
            fmt: EsFormat::default(),
            es_id: None,
            next_block_flags: 0,
            dv_audio_rate: 0,
            es_dv_audio_id: None,
            last_embedded_endtime: VLC_TICK_INVALID,
            next_embedded_time: VLC_TICK_INVALID,
            idx: AviIndex::default(),
            idx_pos_c: 0,
            idx_pos_b: 0,
            block_no: 0,
            block_size: 0,
            demux_ctx: TrackDemuxCtx::default(),
        }
    }
}

// ---------------------------------------------------------------------------
// Codec mapping & FourCC / TwoCC helpers
// ---------------------------------------------------------------------------

/// Map AVI waveformat tags or video FourCCs to VLC codec FourCCs (`AVI_FourccGetCodec`).
pub fn avi_fourcc_get_codec(cat: EsCategory, codec: VlcFourcc) -> VlcFourcc {
    match cat {
        EsCategory::Audio => {
            let tag = (codec.0 & 0xFFFF) as u16;
            match tag {
                WAVE_FORMAT_PCM => VLC_CODEC_S16L,
                WAVE_FORMAT_ADPCM => VLC_CODEC_ADPCM_MS,
                WAVE_FORMAT_IEEE_FLOAT => VLC_CODEC_FL32,
                WAVE_FORMAT_ALAW => VLC_CODEC_ALAW,
                WAVE_FORMAT_MULAW => VLC_CODEC_MULAW,
                WAVE_FORMAT_DVI_ADPCM => VLC_CODEC_ADPCM_IMA_WAV,
                WAVE_FORMAT_MPEG | WAVE_FORMAT_MPEGLAYER3 => VLC_CODEC_MPGA,
                WAVE_FORMAT_AAC => VLC_CODEC_MP4A,
                WAVE_FORMAT_A52 => VLC_CODEC_A52,
                WAVE_FORMAT_DTS => VLC_CODEC_DTS,
                WAVE_FORMAT_VORBIS => VLC_CODEC_VORBIS,
                WAVE_FORMAT_FLAC => VLC_CODEC_FLAC,
                _ => codec,
            }
        }
        EsCategory::Video => {
            let b = codec.to_bytes();
            let upper = [
                b[0].to_ascii_uppercase(),
                b[1].to_ascii_uppercase(),
                b[2].to_ascii_uppercase(),
                b[3].to_ascii_uppercase(),
            ];
            match &upper {
                b"H264" | b"X264" | b"AVC1" => VLC_CODEC_H264,
                b"HEVC" | b"H265" | b"X265" | b"HVC1" => VLC_CODEC_HEVC,
                b"XVID" | b"DIVX" | b"DX50" | b"MP4V" | b"FMP4" => VLC_CODEC_MP4V,
                b"DIV3" | b"MP43" => VLC_CODEC_DIV3,
                b"DIV2" | b"MP42" => VLC_CODEC_DIV2,
                b"DIV1" | b"MPG4" => VLC_CODEC_DIV1,
                b"WMV1" => VLC_CODEC_WMV1,
                b"DVSD" | b"DVHD" | b"DVSL" | b"DV25" | b"DV50" => VLC_CODEC_DV,
                b"SHQ0" | b"SHQ1" | b"SHQ2" | b"SHQ3" | b"SHQ4" | b"SHQ5" | b"SHQ7" | b"SHQ9" => {
                    VLC_CODEC_SPEEDHQ
                }
                _ => codec,
            }
        }
        _ => VLC_CODEC_UNKNOWN,
    }
}

fn aout_bits_per_sample(codec: VlcFourcc) -> u32 {
    if codec == VLC_CODEC_U8 {
        8
    } else if codec == VLC_CODEC_S16L {
        16
    } else if codec == VLC_CODEC_S24L {
        24
    } else if codec == VLC_CODEC_S32L || codec == VLC_CODEC_FL32 {
        32
    } else {
        0
    }
}

fn vlc_fourcc_get_codec_audio(codec: VlcFourcc, bits_per_sample: u16) -> VlcFourcc {
    if codec == VLC_CODEC_S16L {
        match bits_per_sample {
            8 => VLC_CODEC_U8,
            16 => VLC_CODEC_S16L,
            24 => VLC_CODEC_S24L,
            32 => VLC_CODEC_S32L,
            _ => codec,
        }
    } else {
        codec
    }
}

/// Parse an AVI movi chunk ID (e.g. `00dc`, `01wb`) into `(stream_index, EsCategory)`.
/// Matches `AVI_ParseStreamHeader` (with `IGNORE_ES` mapped to `EsCategory::Data`).
pub fn avi_parse_stream_header(id: VlcFourcc) -> (usize, EsCategory) {
    let b = id.to_bytes();
    if !b[0].is_ascii_digit() || !b[1].is_ascii_digit() {
        return (AVIF_MAX_STREAMS, EsCategory::Unknown);
    }
    let stream = usize::from(b[0] - b'0') * 10 + usize::from(b[1] - b'0');
    let two = twocc(b[2], b[3]);
    let cat = match two {
        AVITWOCC_WB => EsCategory::Audio,
        AVITWOCC_DC | AVITWOCC_DB | AVITWOCC_AC => EsCategory::Video,
        AVITWOCC_TX | AVITWOCC_SB => EsCategory::Spu,
        AVITWOCC_PC => EsCategory::Data,
        _ => EsCategory::Unknown,
    };
    (stream, cat)
}

/// Determine whether a chunk payload starts with a keyframe (`AVI_GetKeyFlag`).
pub fn avi_get_key_flag(tk: &AviTrack, bytes: &[u8]) -> u32 {
    if bytes.len() < 8 {
        return AVIIF_KEYFRAME;
    }

    if tk.is_qnap {
        let fcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if is_qnap_codec(fcc) {
            return if (bytes[4] & 0x01) != 0 {
                AVIIF_KEYFRAME
            } else {
                0
            };
        }
    }

    let codec = tk.fmt.codec;
    if codec == VLC_CODEC_DIV1 {
        if get_u32_be(&bytes[0..4]) != 0x0000_0100 {
            return AVIIF_KEYFRAME;
        }
        return if (bytes[4] & 0x06) != 0 {
            0
        } else {
            AVIIF_KEYFRAME
        };
    }
    if codec == VLC_CODEC_DIV2 || codec == VLC_CODEC_DIV3 || codec == VLC_CODEC_WMV1 {
        return if (bytes[0] & 0xC0) != 0 {
            0
        } else {
            AVIIF_KEYFRAME
        };
    }
    if codec == VLC_CODEC_MP4V {
        if get_u32_be(&bytes[0..4]) != 0x0000_01b6 {
            return AVIIF_KEYFRAME;
        }
        return if (bytes[4] & 0xC0) != 0 {
            0
        } else {
            AVIIF_KEYFRAME
        };
    }
    if codec == VLC_CODEC_H264 {
        let word = get_u32_be(&bytes[0..4]);
        let nal_type = if word == 0x0000_0001 {
            bytes[4] & 0x1F
        } else if (word & 0xFFFF_FF00) == 0x0000_0100 {
            bytes[3] & 0x1F
        } else {
            0
        };
        return if nal_type == H264_NAL_SLICE_IDR {
            AVIIF_KEYFRAME
        } else {
            0
        };
    }
    if codec == VLC_CODEC_HEVC {
        let word = get_u32_be(&bytes[0..4]);
        let nal_type = if word == 0x0000_0001 {
            (bytes[4] & 0x7E) >> 1
        } else if (word & 0xFFFF_FF00) == 0x0000_0100 {
            (bytes[3] & 0x7E) >> 1
        } else {
            0
        };
        return if (HEVC_NAL_IDR_W_RADL..=HEVC_NAL_CRA).contains(&nal_type) {
            AVIIF_KEYFRAME
        } else {
            0
        };
    }

    AVIIF_KEYFRAME
}

// ---------------------------------------------------------------------------
// Timestamp / timescale rescaling helpers
// ---------------------------------------------------------------------------

/// Overflow-safe timescale conversion matching `AVI_Rescale`.
pub fn avi_rescale(value: VlcTick, timescale: u32, newscale: u32) -> i64 {
    if timescale == 0 {
        return 0;
    }
    if timescale == newscale {
        return value;
    }
    let scaled = (i128::from(value) * i128::from(newscale)) / i128::from(timescale);
    scaled.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

pub fn avi_pts_to_chunk(tk: &AviTrack, pts: VlcTick) -> i64 {
    if tk.scale == 0 || tk.rate == 0 {
        return -1;
    }
    let rescaled = avi_rescale(pts, tk.scale, tk.rate);
    sec_from_vlc_tick(rescaled)
}

pub fn avi_pts_to_byte(tk: &AviTrack, pts: VlcTick) -> i64 {
    if tk.scale == 0 || tk.samplesize == 0 || tk.rate == 0 {
        return -1;
    }
    let rescaled = avi_rescale(pts, tk.scale, tk.rate);
    // samples_from_vlc_tick(pts, samplesize): pts * samplesize / CLOCK_FREQ
    let samples = (i128::from(rescaled) * i128::from(tk.samplesize)) / i128::from(CLOCK_FREQ);
    samples.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

pub fn avi_get_dpts(tk: &AviTrack, count: i64) -> VlcTick {
    if tk.rate == 0 || tk.scale == 0 {
        return 0;
    }
    let ticks_scaled = i128::from(CLOCK_FREQ).saturating_mul(i128::from(count));
    let res = (ticks_scaled * i128::from(tk.scale)) / i128::from(tk.rate);
    let dpts = res.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    if tk.samplesize != 0 {
        dpts / i64::from(tk.samplesize)
    } else {
        dpts
    }
}

pub fn avi_get_pts(tk: &AviTrack) -> VlcTick {
    if tk.samplesize != 0 && !tk.idx.is_empty() {
        let idx = tk.idx_pos_c;
        let count: i64 = if idx >= tk.idx.len() {
            let last = &tk.idx.entries[tk.idx.len() - 1];
            last.length_total.saturating_add(u64::from(last.length)) as i64
        } else {
            tk.idx.entries[idx].length_total as i64
        };
        return avi_get_dpts(tk, count.saturating_add(tk.idx_pos_b as i64));
    }

    if tk.fmt.cat == EsCategory::Audio {
        avi_get_dpts(tk, tk.block_no as i64)
    } else {
        avi_get_dpts(tk, tk.idx_pos_c as i64)
    }
}

// ---------------------------------------------------------------------------
// DV audio extraction (`rawdv.h`)
// ---------------------------------------------------------------------------

const DV_PAL_FRAME_SIZE: usize = 12 * 150 * 80;
const DV_NTSC_FRAME_SIZE: usize = 10 * 150 * 80;

const DV_AUDIO_SHUFFLE525: [[usize; 9]; 10] = [
    [0, 30, 60, 20, 50, 80, 10, 40, 70],
    [6, 36, 66, 26, 56, 86, 16, 46, 76],
    [12, 42, 72, 2, 32, 62, 22, 52, 82],
    [18, 48, 78, 8, 38, 68, 28, 58, 88],
    [24, 54, 84, 14, 44, 74, 4, 34, 64],
    [1, 31, 61, 21, 51, 81, 11, 41, 71],
    [7, 37, 67, 27, 57, 87, 17, 47, 77],
    [13, 43, 73, 3, 33, 63, 23, 53, 83],
    [19, 49, 79, 9, 39, 69, 29, 59, 89],
    [25, 55, 85, 15, 45, 75, 5, 35, 65],
];

const DV_AUDIO_SHUFFLE625: [[usize; 9]; 12] = [
    [0, 36, 72, 26, 62, 98, 16, 52, 88],
    [6, 42, 78, 32, 68, 104, 22, 58, 94],
    [12, 48, 84, 2, 38, 74, 28, 64, 100],
    [18, 54, 90, 8, 44, 80, 34, 70, 106],
    [24, 60, 96, 14, 50, 86, 4, 40, 76],
    [30, 66, 102, 20, 56, 92, 10, 46, 82],
    [1, 37, 73, 27, 63, 99, 17, 53, 89],
    [7, 43, 79, 33, 69, 105, 23, 59, 95],
    [13, 49, 85, 3, 39, 75, 29, 65, 101],
    [19, 55, 91, 9, 45, 81, 35, 71, 107],
    [25, 61, 97, 15, 51, 87, 5, 41, 77],
    [31, 67, 103, 21, 57, 93, 11, 47, 83],
];

fn dv_audio_12to16(sample: u16) -> u16 {
    let s = if sample < 0x800 { sample } else { sample | 0xf000 };
    let shift = (s & 0xf00) >> 8;
    if !(0x2..=0xd).contains(&shift) {
        s
    } else if shift < 0x8 {
        let sh = shift - 1;
        s.wrapping_sub(256u16.wrapping_mul(sh)) << sh
    } else {
        let sh = 0xe - shift;
        (s.wrapping_add(256u16.wrapping_mul(sh).wrapping_add(1)) << sh).wrapping_sub(1)
    }
}

fn dv_get_audio_format(aaux_src: &[u8]) -> EsFormat {
    let mut fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_S16L);
    fmt.audio.bits_per_sample = 16;
    fmt.audio.channels = 2;
    fmt.audio.rate = match (aaux_src.get(3).copied().unwrap_or(2) >> 3) & 0x07 {
        0 => 48_000,
        1 => 44_100,
        _ => 32_000,
    };
    fmt
}

fn dv_get_audio_sample_count(buf: &[u8], dsf: usize) -> usize {
    let samples = usize::from(buf[0] & 0x3f);
    match (buf[3] >> 3) & 0x07 {
        0 => samples + if dsf != 0 { 1896 } else { 1580 },
        1 => samples + if dsf != 0 { 1742 } else { 1452 },
        _ => samples + if dsf != 0 { 1264 } else { 1053 },
    }
}

fn dv_extract_audio(frame_block: &VlcFrame) -> Option<VlcFrame> {
    let src = &frame_block.data;
    if src.len() < 4 {
        return None;
    }
    let dsf = usize::from((src[3] & 0x80) >> 7);
    let min_size = if dsf != 0 {
        DV_PAL_FRAME_SIZE
    } else {
        DV_NTSC_FRAME_SIZE
    };
    if src.len() < min_size {
        return None;
    }

    let aaux_offset = 80 * 6 + 80 * 16 * 3 + 3;
    if src.len() < aaux_offset + 5 || src[aaux_offset] != 0x50 {
        return None;
    }
    let audio_quant = src[aaux_offset + 4] & 0x07;
    if audio_quant > 1 {
        return None;
    }

    let i_samples = dv_get_audio_sample_count(&src[aaux_offset + 1..], dsf);
    let mut out = vec![0u8; 4 * i_samples];
    let n_dif = if dsf != 0 { 12 } else { 10 };
    let half_ch = n_dif / 2;
    let stride_mult = if dsf != 0 { 108 } else { 90 };

    let mut frame_off = 0usize;
    for i in 0..n_dif {
        frame_off += 6 * 80;
        if audio_quant == 1 && i == half_ch {
            break;
        }
        for j in 0..9 {
            let mut d = 8usize;
            while d < 80 {
                let shuffle_val = if dsf != 0 {
                    DV_AUDIO_SHUFFLE625[i][j]
                } else {
                    DV_AUDIO_SHUFFLE525[i][j]
                };
                if audio_quant == 0 {
                    let of = shuffle_val + ((d - 8) / 2) * stride_mult;
                    if of * 2 + 1 < 4 * i_samples && frame_off + d + 1 < src.len() {
                        let lo = src[frame_off + d + 1];
                        let hi = src[frame_off + d];
                        out[of * 2] = lo;
                        out[of * 2 + 1] = if hi == 0x80 && lo == 0x00 { 0 } else { hi };
                    }
                    d += 2;
                } else {
                    if frame_off + d + 2 < src.len() {
                        let lc_raw =
                            (u16::from(src[frame_off + d]) << 4) | (u16::from(src[frame_off + d + 2]) >> 4);
                        let rc_raw = (u16::from(src[frame_off + d + 1]) << 4)
                            | (u16::from(src[frame_off + d + 2]) & 0x0f);
                        let lc = if lc_raw == 0x800 {
                            0
                        } else {
                            dv_audio_12to16(lc_raw)
                        };
                        let rc = if rc_raw == 0x800 {
                            0
                        } else {
                            dv_audio_12to16(rc_raw)
                        };

                        let of1 = shuffle_val + ((d - 8) / 3) * stride_mult;
                        if of1 * 2 + 1 < 4 * i_samples {
                            out[of1 * 2] = (lc & 0xff) as u8;
                            out[of1 * 2 + 1] = (lc >> 8) as u8;
                        }
                        let shuffle2 = if dsf != 0 {
                            DV_AUDIO_SHUFFLE625[i + half_ch][j]
                        } else {
                            DV_AUDIO_SHUFFLE525[i + half_ch][j]
                        };
                        let of2 = shuffle2 + ((d - 8) / 3) * stride_mult;
                        if of2 * 2 + 1 < 4 * i_samples {
                            out[of2 * 2] = (rc & 0xff) as u8;
                            out[of2 * 2 + 1] = (rc >> 8) as u8;
                        }
                    }
                    d += 3;
                }
            }
            frame_off += 16 * 80;
        }
    }

    let mut frame = VlcFrame::new(out);
    frame.pts = frame_block.pts;
    frame.dts = frame_block.dts;
    Some(frame)
}

// ---------------------------------------------------------------------------
// Control query types (`Control`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum DemuxControl {
    CanSeek,
    GetPosition,
    SetPosition { position: f64, accurate: bool },
    GetTime,
    SetTime { time: VlcTick, accurate: bool },
    GetLength,
    GetFps,
    GetMeta,
    GetAttachments,
    TestAndClearFlags(u32),
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

#[derive(Debug, Clone)]
pub enum DemuxControlReply {
    Bool(bool),
    F64(f64),
    Tick(VlcTick),
    Meta(VlcMeta),
    Attachments(Vec<InputAttachment>),
    Flags(u32),
    Ack,
}

// ---------------------------------------------------------------------------
// Demuxer state (`demux_sys_t`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AviDemuxer {
    pub time: VlcTick,
    pub length: VlcTick,

    pub interleaved: bool,
    pub seekable: bool,
    pub fast_seekable: bool,
    pub index_loaded: bool,
    pub read_increment: VlcTick,
    pub avih_flags: u32,
    pub ck_root: AviChunk,

    pub odml: bool,
    pub movi_begin: u64,
    pub movi_lastchunk_pos: u64,

    pub tracks: Vec<AviTrack>,
    pub meta: VlcMeta,
    pub updates: u32,
    pub attachments: Vec<InputAttachment>,
    pub paused: bool,
}

impl AviDemuxer {
    /// Open and initialize the AVI demuxer from an `AviStream` and `EsSink`.
    pub fn open<S: AviStream, E: EsSink>(
        stream: &mut S,
        es_out: &mut E,
        options: &AviOptions,
    ) -> VlcResult<Self> {
        let peek = stream.peek(200)?;
        if peek.len() < 200 {
            return Err(VlcError::Generic("stream too short for AVI probe".into()));
        }

        let mut peeker = 0usize;
        while peeker < 188 {
            let win = &peek[peeker..];
            if (&win[0..4] == b"RIFF" && &win[8..12] == b"AVI ")
                || (&win[0..4] == b"ON2 " && &win[8..12] == b"ON2f")
            {
                break;
            }
            peeker += 1;
        }
        if peeker == 188 {
            return Err(VlcError::Generic("not an AVI stream".into()));
        }
        if peeker > 0 {
            stream.skip(peeker as u64)?;
        }

        let seekable = stream.can_seek();
        let fast_seekable = stream.can_fast_seek();
        let mut interleaved = options.force_interleaved;

        let ck_root = avi_chunk_read_root(stream)?;

        let mut odml = false;
        let riff_count = ck_root.count(AVIFOURCC_RIFF, true);
        if riff_count > 1 {
            for i in 1..riff_count {
                if let Some(sysx) = ck_root.find(AVIFOURCC_RIFF, i, true) {
                    if sysx.list_type() == Some(AVIFOURCC_AVIX) {
                        odml = true;
                        break;
                    }
                }
            }
        }

        let riff = ck_root
            .find(AVIFOURCC_RIFF, 0, true)
            .ok_or_else(|| VlcError::Generic("missing RIFF chunk".into()))?
            .clone();
        let hdrl = riff
            .find(AVIFOURCC_HDRL, 0, true)
            .ok_or_else(|| VlcError::Generic("missing hdrl chunk".into()))?
            .clone();
        let movi = riff
            .find(AVIFOURCC_MOVI, 0, true)
            .or_else(|| ck_root.find(AVIFOURCC_MOVI, 0, true))
            .ok_or_else(|| VlcError::Generic("missing movi chunk".into()))?
            .clone();

        let avih = match hdrl.find(AVIFOURCC_AVIH, 0, false).map(|c| &c.data) {
            Some(AviChunkData::Avih(a)) => a.clone(),
            _ => return Err(VlcError::Generic("missing avih chunk".into())),
        };

        let mut i_track = hdrl.count(AVIFOURCC_STRL, true);
        if i_track == 0 || i_track > AVIF_MAX_STREAMS {
            return Err(VlcError::Generic(format!(
                "invalid AVI stream count: {i_track}"
            )));
        }

        interleaved |= (avih.flags & AVIF_ISINTERLEAVED) != 0;

        let read_increment = if fast_seekable {
            READ_LENGTH
        } else {
            if !seekable && !interleaved {
                i_track = i_track.min(1);
            }
            READ_LENGTH_NONINTERLEAVED
        };

        let mut sys = Self {
            time: 0,
            length: 0,
            interleaved,
            seekable,
            fast_seekable,
            index_loaded: false,
            read_increment,
            avih_flags: avih.flags,
            ck_root,
            odml,
            movi_begin: movi.pos,
            movi_lastchunk_pos: 0,
            tracks: Vec::new(),
            meta: VlcMeta::new(),
            updates: 0,
            attachments: Vec::new(),
            paused: false,
        };

        sys.meta_load(&riff, &avih);

        for i in 0..i_track {
            let Some(strl) = hdrl.find(AVIFOURCC_STRL, i, true) else {
                continue;
            };
            let strh = match strl.find(AVIFOURCC_STRH, 0, false).map(|c| &c.data) {
                Some(AviChunkData::Strh(s)) => s,
                _ => continue,
            };
            let strn_bytes = match strl.find(AVIFOURCC_STRN, 0, false).map(|c| &c.data) {
                Some(AviChunkData::String { value, .. }) => Some(value.as_slice()),
                _ => None,
            };
            let strf_raw = match strl.find(AVIFOURCC_STRF, 0, false).map(|c| &c.data) {
                Some(AviChunkData::StrfRaw(raw)) => raw.as_slice(),
                _ => continue,
            };

            let mut tk = AviTrack {
                activated: true,
                eof: false,
                rate: strh.rate,
                scale: strh.scale,
                samplesize: strh.sample_size,
                ..AviTrack::default()
            };

            match strh.stream_type {
                t if t == AVIFOURCC_AUDS => {
                    let wf = parse_waveformatex(strf_raw)
                        .ok_or_else(|| VlcError::Generic("invalid WAVEFORMATEX".into()))?;
                    tk.fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_UNKNOWN);
                    tk.fmt.codec = if let Some(d1) = wf.sub_format_data1 {
                        avi_fourcc_get_codec(EsCategory::Audio, VlcFourcc(d1))
                    } else {
                        avi_fourcc_get_codec(EsCategory::Audio, VlcFourcc(u32::from(wf.format_tag)))
                    };

                    tk.block_size = u32::from(wf.block_align);
                    if tk.samplesize == 0 || tk.block_size == 0 {
                        let codec_audio =
                            vlc_fourcc_get_codec_audio(tk.fmt.codec, wf.bits_per_sample);
                        let bps = aout_bits_per_sample(codec_audio);
                        if bps > 0 {
                            if tk.block_size == 0 {
                                tk.block_size = (bps * u32::from(wf.channels)) / 8;
                            }
                            if tk.samplesize == 0 {
                                tk.samplesize = tk.block_size;
                            }
                            tk.fmt.packetized = true;
                        } else if tk.block_size == 0 {
                            tk.block_size = 1;
                        }
                    } else if tk.samplesize != tk.block_size {
                        tk.samplesize = tk.block_size;
                    }

                    if tk.fmt.codec == VLC_CODEC_VORBIS || tk.fmt.codec == VLC_CODEC_FLAC {
                        tk.block_size = 0;
                    }
                    if tk.fmt.codec == VLC_CODEC_MP4A {
                        tk.samplesize = 0;
                    }
                    if tk.fmt.codec == VLC_CODEC_ADPCM_IMA_WAV
                        && tk.samplesize != 0
                        && tk.samplesize > tk.rate
                    {
                        tk.scale = 1017;
                        tk.rate = wf.samples_per_sec;
                    }
                    if tk.fmt.codec == VLC_CODEC_MPGA
                        && tk.samplesize == 1152
                        && wf.block_align == 1152
                    {
                        tk.samplesize = 0;
                        tk.fmt.audio.block_align = 0;
                    } else {
                        tk.fmt.audio.block_align = wf.block_align;
                    }

                    tk.fmt.audio.channels = wf.channels;
                    tk.fmt.audio.rate = wf.samples_per_sec;
                    tk.fmt.bitrate = wf.avg_bytes_per_sec.saturating_mul(8);
                    tk.fmt.audio.bits_per_sample = wf.bits_per_sample;
                    tk.fmt.packetized = tk.block_size == 0;
                    tk.fmt.extra = wf.extra;

                    if let Some(info) = riff.find(AVIFOURCC_INFO, 0, true) {
                        let ias1 = AVIFOURCC_IAS1.0;
                        let lang_fcc = VlcFourcc(
                            ias1.wrapping_add(((i as u32).wrapping_sub(1)) << 24),
                        );
                        if let Some(AviChunkData::String { value, .. }) =
                            info.find(lang_fcc, 0, false).map(|c| &c.data)
                        {
                            tk.fmt.language = Some(from_acp(value));
                        }
                    }
                }
                t if t == AVIFOURCC_VIDS => {
                    let bih = parse_bitmapinfoheader_raw(strf_raw)
                        .ok_or_else(|| VlcError::Generic("invalid BITMAPINFOHEADER".into()))?;
                    if VlcFourcc(bih.compression) == FOURCC_DXSB {
                        tk.fmt = EsFormat::new(EsCategory::Spu, FOURCC_DXSB);
                        tk.fmt.subs.original_frame_width = bih.width;
                        tk.fmt.subs.original_frame_height = bih.height;
                    } else {
                        tk.fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_UNKNOWN);
                        parse_bitmap_info_header(&bih, &mut tk.fmt, &mut tk.bih_props)?;

                        if tk.fmt.codec == VLC_CODEC_MP4V
                            && strh
                                .handler
                                .to_bytes()
                                .eq_ignore_ascii_case(b"XVID")
                        {
                            tk.fmt.codec = FOURCC_XVID;
                            tk.fmt.original_fourcc = Some(FOURCC_XVID);
                            tk.fmt.packetized = false;
                        }
                        if is_qnap_codec(VlcFourcc(bih.compression)) {
                            tk.is_qnap = true;
                            tk.fmt.packetized = false;
                        }
                        if tk.fmt.codec == VLC_CODEC_H264 && !tk.fmt.extra.is_empty() {
                            tk.fmt.original_fourcc = Some(FOURCC_AVC1);
                        }
                        if tk.fmt.codec == VLC_CODEC_SPEEDHQ && tk.fmt.original_fourcc.is_none() {
                            tk.fmt.original_fourcc = Some(VlcFourcc(bih.compression));
                        }

                        tk.samplesize = 0;
                        tk.fmt.video.frame_rate = tk.rate;
                        tk.fmt.video.frame_rate_base = tk.scale;

                        if let Some(AviChunkData::Vprp(vprp)) =
                            strl.find(AVIFOURCC_VPRP, 0, false).map(|c| &c.data)
                        {
                            let mut aspect = vprp.frame_aspect_ratio;
                            if (1..=4).contains(&vprp.video_format_token) {
                                aspect = 0x0004_0003;
                            }
                            let num = ((aspect >> 16) & 0xffff).saturating_mul(tk.fmt.video.height);
                            let den = (aspect & 0xffff).saturating_mul(tk.fmt.video.width);
                            tk.fmt.video.sar = VlcRational::new(num, den);
                        }
                    }
                }
                t if t == AVIFOURCC_TXTS => {
                    sys.extract_subtitle(stream, i, strl, strn_bytes);
                    continue;
                }
                t if t == AVIFOURCC_IAVS || t == AVIFOURCC_IVAS => {
                    let codec = avi_fourcc_get_codec(EsCategory::Video, strh.handler);
                    tk.fmt = EsFormat::new(EsCategory::Video, codec);
                    tk.samplesize = 0;
                    tk.dv_audio_rate = if tk.fmt.codec == VLC_CODEC_DV { -1 } else { 0 };
                    tk.fmt.video.width = avih.width;
                    tk.fmt.video.visible_width = avih.width;
                    tk.fmt.video.height = avih.height;
                    tk.fmt.video.visible_height = avih.height;
                }
                _ => {
                    continue;
                }
            }

            if tk.fmt.cat != EsCategory::Spu
                && (tk.scale == 0
                    || tk.rate == 0
                    || (i128::from(tk.rate) * i128::from(CLOCK_FREQ) / i128::from(tk.scale)) == 0)
            {
                continue;
            }

            tk.fmt.id = i as u32;
            if let Some(s) = strn_bytes {
                tk.fmt.description = Some(from_acp(s));
            }
            tk.es_id = Some(es_out.add_es(&tk.fmt));
            sys.tracks.push(tk);
        }

        if sys.tracks.is_empty() {
            return Err(VlcError::Generic("no valid track in AVI".into()));
        }

        let mut b_index = false;
        if options.index_mode == AviIndexMode::AlwaysFix {
            if sys.fast_seekable {
                sys.index_create(stream);
            } else if sys.seekable {
                sys.index_load(stream);
            }
        } else if sys.seekable {
            sys.index_load(stream);
        }

        sys.length = sys.movie_get_length();

        let idx_total_frames = sys
            .tracks
            .iter()
            .filter(|tk| tk.fmt.cat == EsCategory::Video && !tk.idx.is_empty())
            .map(|tk| tk.idx.len())
            .max()
            .unwrap_or(0);

        let declared_len = i64::from(avih.total_frames)
            .saturating_mul(i64::from(avih.microsec_per_frame));
        if idx_total_frames != avih.total_frames as usize && sys.length < declared_len {
            let need_fix = matches!(
                options.index_mode,
                AviIndexMode::AskForAction | AviIndexMode::FixWhenNecessary
            ) && !b_index;
            if need_fix {
                if !sys.fast_seekable {
                    if sys.seekable {
                        sys.index_load(stream);
                    }
                    b_index = true;
                } else if options.index_mode == AviIndexMode::AskForAction {
                    match options.ask_index_response {
                        Some(0) => return Err(VlcError::Timeout),
                        Some(1) => {
                            b_index = true;
                            sys.index_create(stream);
                        }
                        _ => {}
                    }
                } else {
                    b_index = true;
                    sys.index_create(stream);
                }
                if b_index {
                    sys.length = sys.movie_get_length();
                }
            }
        }

        // Fix BeOS MediaKit generated audio tracks
        for i in 0..sys.tracks.len() {
            let tk = &mut sys.tracks[i];
            if tk.fmt.cat != EsCategory::Audio
                || tk.idx.is_empty()
                || tk.scale != 1
                || tk.samplesize != 0
            {
                continue;
            }
            if let Some(strl) = hdrl.find(AVIFOURCC_STRL, tk.fmt.id as usize, true) {
                if let Some(AviChunkData::StrfRaw(raw)) =
                    strl.find(AVIFOURCC_STRF, 0, false).map(|c| &c.data)
                {
                    if let Some(wf) = parse_waveformatex(raw) {
                        if wf.format_tag != WAVE_FORMAT_PCM && tk.rate == wf.samples_per_sec {
                            let last = &tk.idx.entries[tk.idx.len() - 1];
                            let track_len =
                                last.length_total.saturating_add(u64::from(last.length)) as i64;
                            let total_us = i64::from(avih.total_frames)
                                .saturating_mul(i64::from(avih.microsec_per_frame));
                            if total_us > 0 {
                                tk.samplesize = 1;
                                tk.rate = ((i128::from(track_len) * i128::from(CLOCK_FREQ))
                                    / i128::from(total_us)) as u32;
                            }
                        }
                    }
                }
            }
        }

        if sys.seekable {
            stream.seek(movi.pos)?;
        }
        stream.skip(12)?;
        sys.movi_begin = movi.pos;

        Ok(sys)
    }

    // -----------------------------------------------------------------------
    // Packet & Frame reading
    // -----------------------------------------------------------------------

    fn read_frame<S: AviStream>(
        stream: &mut S,
        tk: &AviTrack,
        header_skip: usize,
        osize: usize,
    ) -> Option<VlcFrame> {
        if header_skip > 0 {
            debug_assert!(header_skip % 8 == 0);
            if stream.skip(header_skip as u64).is_err() {
                return None;
            }
        }

        let size = even_size(osize as u32) as usize;
        if size == 0 {
            return Some(VlcFrame::new(Vec::new()));
        }

        let mut data = stream.read_bytes(size).ok()?;
        if osize == size - 1 {
            data.pop();
        }

        let mut frame = VlcFrame::new(data);

        if tk.fmt.codec == FOURCC_DXSB && frame.data.len() > XSUB_HEADER_SIZE {
            if let Ok((start, end)) = extract_xsub_sample_info(&frame.data) {
                frame.pts = VLC_TICK_0 + start;
                frame.dts = frame.pts;
                if end > start {
                    // Note: preserved from upstream `avi.c` line 965 (`i_start - i_end` or duration)
                    frame.length = end - start;
                }
            }
        }

        if tk.bih_props.stride > (i32::MAX as u32).saturating_sub(3) {
            frame.data.clear();
            return Some(frame);
        }

        let stride_bytes = ((tk.bih_props.stride + 3) & !3) as usize;
        let stride = tk.bih_props.stride as usize;
        if stride == 0 || stride_bytes == 0 {
            return Some(frame);
        }
        if frame.data.len() < stride_bytes {
            frame.data.clear();
            return Some(frame);
        }

        if !tk.bih_props.flipped {
            let total = frame.data.len();
            let mut src = stride_bytes;
            let mut dst = stride;
            while src + stride_bytes <= total {
                frame.data.copy_within(src..src + stride, dst);
                src += stride_bytes;
                dst += stride;
            }
            frame.data.truncate(dst);
        } else {
            let lines = frame.data.len() / stride_bytes;
            let mut flipped = Vec::with_capacity(lines * stride);
            for line in (0..lines).rev() {
                let start = line * stride_bytes;
                flipped.extend_from_slice(&frame.data[start..start + stride]);
            }
            frame.data = flipped;
        }

        Some(frame)
    }

    fn send_frame<E: EsSink>(&mut self, es_out: &mut E, track_idx: usize, mut frame: VlcFrame) {
        let cat = self.tracks[track_idx].fmt.cat;
        if cat != EsCategory::Video {
            frame.dts = frame.pts;
        } else {
            frame.dts = frame.pts;
            frame.pts = VLC_TICK_INVALID;
        }

        if self.tracks[track_idx].dv_audio_rate != 0 {
            self.dv_handle_audio(es_out, track_idx, &frame);
        }

        if self.tracks[track_idx].is_qnap && frame.data.len() >= QNAP_VIDEO_HEADER_SIZE {
            let fcc = VlcFourcc::from_bytes([
                frame.data[0],
                frame.data[1],
                frame.data[2],
                frame.data[3],
            ]);
            if is_qnap_codec(fcc) {
                let osd_slice = &frame.data[24..48];
                if osd_slice.first().copied().unwrap_or(0) != 0 {
                    let end = osd_slice[..23]
                        .iter()
                        .position(|&b| b == 0)
                        .unwrap_or(23);
                    if let Ok(osd) = std::str::from_utf8(&osd_slice[..end]) {
                        if !osd.is_empty() && self.meta.get("title") != Some(osd) {
                            self.meta.set("title", osd);
                            self.updates |= INPUT_UPDATE_META;
                        }
                    }
                }
            }
            frame.data.drain(..QNAP_VIDEO_HEADER_SIZE);
        }

        if self.tracks[track_idx].next_block_flags != 0 {
            frame.flags = self.tracks[track_idx].next_block_flags;
            self.tracks[track_idx].next_block_flags = 0;
        }

        if let Some(es_id) = self.tracks[track_idx].es_id {
            es_out.send(es_id, frame);
        }
    }

    fn dv_handle_audio<E: EsSink>(
        &mut self,
        es_out: &mut E,
        track_idx: usize,
        frame: &VlcFrame,
    ) {
        let offset = 80 * 6 + 80 * 16 * 3 + 3;
        if frame.data.len() < offset + 5 || frame.data[offset] != 0x50 {
            return;
        }
        let fmt = dv_get_audio_format(&frame.data[offset + 1..]);
        let tk = &mut self.tracks[track_idx];
        if let Some(dv_id) = tk.es_dv_audio_id {
            if tk.dv_audio_rate != fmt.audio.rate as i32 {
                es_out.del_es(dv_id);
                tk.es_dv_audio_id = None;
            }
        }
        if tk.es_dv_audio_id.is_none() {
            tk.es_dv_audio_id = Some(es_out.add_es(&fmt));
            tk.dv_audio_rate = fmt.audio.rate as i32;
        }
        if let (Some(dv_id), Some(audio_frame)) = (tk.es_dv_audio_id, dv_extract_audio(frame)) {
            es_out.send(dv_id, audio_frame);
        }
    }

    fn packet_get_header<S: AviStream>(stream: &mut S) -> VlcResult<AviPacket> {
        let pos = stream.tell();
        let peek = stream.peek(16)?;
        if peek.len() < 16 {
            return Err(VlcError::Eof);
        }
        let fourcc = VlcFourcc(get_u32_le(&peek[0..4]));
        let size = get_u32_le(&peek[4..8]);
        let list_type = if fourcc == AVIFOURCC_LIST || fourcc == AVIFOURCC_RIFF {
            VlcFourcc(get_u32_le(&peek[8..12]))
        } else {
            VlcFourcc(0)
        };
        let mut pk_peek = [0u8; 8];
        pk_peek.copy_from_slice(&peek[8..16]);
        let (stream_idx, cat) = avi_parse_stream_header(fourcc);

        Ok(AviPacket {
            fourcc,
            pos,
            size,
            list_type,
            peek: pk_peek,
            stream: stream_idx,
            cat,
        })
    }

    fn packet_next<S: AviStream>(stream: &mut S) -> VlcResult<()> {
        let ck = Self::packet_get_header(stream)?;
        let skip = if ck.fourcc == AVIFOURCC_LIST
            && (ck.list_type == AVIFOURCC_REC || ck.list_type == AVIFOURCC_MOVI)
        {
            12u32
        } else if ck.fourcc == AVIFOURCC_RIFF && ck.list_type == AVIFOURCC_AVIX {
            24u32
        } else {
            if ck.size > u32::MAX - 9 {
                return Err(VlcError::Generic("AVI packet size overflow".into()));
            }
            even_size(ck.size) + 8
        };
        stream.skip(u64::from(skip))
    }

    fn packet_search<S: AviStream>(&self, stream: &mut S) -> VlcResult<()> {
        loop {
            stream.skip(1)?;
            let pk = Self::packet_get_header(stream)?;
            if pk.stream < self.tracks.len()
                && (pk.cat == EsCategory::Audio || pk.cat == EsCategory::Video)
            {
                return Ok(());
            }
            if matches!(
                pk.fourcc,
                AVIFOURCC_JUNK | AVIFOURCC_LIST | AVIFOURCC_RIFF | AVIFOURCC_IDX1
            ) {
                return Ok(());
            }
        }
    }

    // -----------------------------------------------------------------------
    // Demux loops (seekable & unseekable)
    // -----------------------------------------------------------------------

    /// One demux step for a seekable stream (`Demux_Seekable`).
    pub fn demux_seekable<S: AviStream, E: EsSink>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        let mut track_count = 0usize;
        for i in 0..self.tracks.len() {
            let mut b = self.tracks[i]
                .es_id
                .is_some_and(|id| es_out.is_es_selected(id));
            if let Some(dv_id) = self.tracks[i].es_dv_audio_id {
                b |= es_out.is_es_selected(dv_id);
            }
            if b && !self.tracks[i].activated {
                if self.seekable {
                    let _ = self.track_seek(stream, i, self.time);
                }
                self.tracks[i].activated = true;
            } else if !b && self.tracks[i].activated {
                self.tracks[i].activated = false;
            }
            if b {
                track_count += 1;
            }
        }

        if track_count == 0 {
            self.time += self.read_increment;
            if self.length != 0 {
                if self.time >= self.length {
                    return DemuxStatus::Eof;
                }
                return DemuxStatus::Success;
            }
            return DemuxStatus::Eof;
        }

        es_out.set_pcr(VLC_TICK_0 + self.time);
        self.time += self.read_increment;

        for i in 0..self.tracks.len() {
            let posf = if self.tracks[i].idx_pos_c < self.tracks[i].idx.len() {
                let base = self.tracks[i].idx.entries[self.tracks[i].idx_pos_c].pos;
                if self.tracks[i].idx_pos_b > 0 {
                    (base + 8 + self.tracks[i].idx_pos_b as u64) as i64
                } else {
                    base as i64
                }
            } else {
                -1
            };

            let tk = &mut self.tracks[i];
            tk.demux_ctx.ok = tk.activated && !tk.eof;
            tk.demux_ctx.pos_f = posf;

            if tk.fmt.codec == FOURCC_DXSB {
                if tk.next_embedded_time == VLC_TICK_INVALID && posf != -1 {
                    let entry_pos = tk.idx.entries[tk.idx_pos_c].pos;
                    if stream.seek(entry_pos).is_ok() {
                        if let Ok(peek) = stream.peek(8 + XSUB_HEADER_SIZE) {
                            if peek.len() == 8 + XSUB_HEADER_SIZE {
                                if let Ok((nz_start, _)) = extract_xsub_sample_info(&peek[8..]) {
                                    tk.next_embedded_time = VLC_TICK_0 + nz_start;
                                }
                            }
                        }
                    }
                }
                let reftime = if tk.next_embedded_time != VLC_TICK_INVALID {
                    tk.next_embedded_time
                } else {
                    tk.last_embedded_endtime
                };
                tk.demux_ctx.to_read =
                    if reftime != VLC_TICK_INVALID && self.time - reftime > vlc_tick_from_sec(-2) {
                        1
                    } else {
                        -1
                    };
                continue;
            }

            let dpts = self.time - avi_get_pts(tk);
            if tk.samplesize != 0 {
                tk.demux_ctx.to_read = avi_pts_to_byte(tk, dpts);
            } else if dpts > vlc_tick_from_sec(-2) {
                let mut chunks = avi_pts_to_chunk(tk, dpts);
                if chunks > 0 && avi_get_dpts(tk, chunks) < dpts {
                    chunks += 1;
                }
                tk.demux_ctx.to_read = chunks;
            } else {
                tk.demux_ctx.to_read = -1;
            }
        }

        loop {
            let mut done = true;
            let mut best_pos = i64::MAX;
            let mut best_track = 0usize;

            for tk_i in 0..self.tracks.len() {
                let tk = &self.tracks[tk_i];
                if !tk.demux_ctx.ok
                    || (self.fast_seekable
                        && self.interleaved
                        && avi_get_dpts(tk, tk.demux_ctx.to_read) <= -self.read_increment)
                {
                    continue;
                }
                if tk.demux_ctx.to_read > 0 {
                    done = false;
                    if tk.demux_ctx.pos_f >= 0 && best_pos > tk.demux_ctx.pos_f {
                        best_track = tk_i;
                        best_pos = tk.demux_ctx.pos_f;
                    }
                }
            }

            if done {
                for tk in &self.tracks {
                    if tk.demux_ctx.ok && tk.demux_ctx.to_read >= 0 {
                        return DemuxStatus::Success;
                    }
                }
                return DemuxStatus::Eof;
            }

            if best_pos == i64::MAX {
                if self.seekable && self.movi_lastchunk_pos >= self.movi_begin + 12 {
                    if stream.seek(self.movi_lastchunk_pos).is_err() {
                        return DemuxStatus::Error(VlcError::Io("seek failed".into()));
                    }
                    if Self::packet_next(stream).is_err() {
                        return if self.track_stop_finished_streams() {
                            DemuxStatus::Eof
                        } else {
                            DemuxStatus::Success
                        };
                    }
                } else if stream.seek(self.movi_begin + 12).is_err() {
                    return DemuxStatus::Error(VlcError::Io("seek failed".into()));
                }

                loop {
                    let Ok(pk) = Self::packet_get_header(stream) else {
                        return if self.track_stop_finished_streams() {
                            DemuxStatus::Eof
                        } else {
                            DemuxStatus::Success
                        };
                    };
                    if pk.stream >= self.tracks.len()
                        || (pk.cat != EsCategory::Audio && pk.cat != EsCategory::Video)
                    {
                        if Self::packet_next(stream).is_err() {
                            return if self.track_stop_finished_streams() {
                                DemuxStatus::Eof
                            } else {
                                DemuxStatus::Success
                            };
                        }
                    } else {
                        best_track = pk.stream;
                        let entry = AviEntry {
                            flags: avi_get_key_flag(&self.tracks[best_track], &pk.peek),
                            pos: pk.pos,
                            length: pk.size,
                            length_total: u64::from(pk.size),
                        };
                        let idx_id = self.tracks[best_track]
                            .idx
                            .append(&mut self.movi_lastchunk_pos, entry);
                        if let Some(id) = idx_id {
                            if avi_get_dpts(
                                &self.tracks[best_track],
                                self.tracks[best_track].demux_ctx.to_read,
                            ) > -self.read_increment
                            {
                                self.tracks[best_track].idx_pos_c = id;
                                self.tracks[best_track].idx_pos_b = 0;
                                break;
                            }
                        }
                        if Self::packet_next(stream).is_err() {
                            return if self.track_stop_finished_streams() {
                                DemuxStatus::Eof
                            } else {
                                DemuxStatus::Success
                            };
                        }
                    }
                }
            } else if stream.seek(best_pos as u64).is_err() {
                return DemuxStatus::Error(VlcError::Io("chunk seek failed".into()));
            }

            let size: usize;
            let header_skip: usize;
            let is_keyframe: bool;
            let track_cat: EsCategory;
            let frame_opt: Option<VlcFrame>;
            {
                let tk = &self.tracks[best_track];
                let entry = tk.idx.entries[tk.idx_pos_c];
                let remaining = (entry.length as usize).saturating_sub(tk.idx_pos_b);
                size = if tk.samplesize != 0 {
                    let mut to_read = tk.demux_ctx.to_read;
                    if to_read <= 0 {
                        to_read = if tk.samplesize > 1 {
                            i64::from(tk.samplesize)
                        } else {
                            avi_pts_to_byte(tk, vlc_tick_from_ms(20)).max(100)
                        };
                    }
                    remaining.min(to_read as usize)
                } else {
                    remaining
                };
                header_skip = if tk.idx_pos_b == 0 { 8 } else { 0 };
                is_keyframe = (entry.flags & AVIIF_KEYFRAME) != 0;
                track_cat = tk.fmt.cat;
                frame_opt = Self::read_frame(stream, tk, header_skip, size);
            }

            let Some(mut frame) = frame_opt else {
                self.tracks[best_track].eof = false;
                self.tracks[best_track].demux_ctx.ok = false;
                continue;
            };

            if frame.pts == VLC_TICK_INVALID {
                frame.pts = VLC_TICK_0 + avi_get_pts(&self.tracks[best_track]);
            } else {
                self.tracks[best_track].last_embedded_endtime = frame.pts + frame.length;
            }

            if is_keyframe {
                frame.flags = BLOCK_FLAG_TYPE_I;
            } else if track_cat == EsCategory::Video {
                frame.flags = BLOCK_FLAG_TYPE_PB;
            }

            {
                let tk = &mut self.tracks[best_track];
                if tk.samplesize != 0 {
                    tk.demux_ctx.to_read -= size as i64;
                    tk.idx_pos_b += size;
                    if tk.idx_pos_b >= tk.idx.entries[tk.idx_pos_c].length as usize {
                        tk.idx_pos_b = 0;
                        tk.idx_pos_c += 1;
                    }
                } else {
                    tk.idx_pos_c += 1;
                    if tk.fmt.cat == EsCategory::Audio {
                        let inc = if tk.block_size > 0 {
                            (size as u64 + u64::from(tk.block_size) - 1) / u64::from(tk.block_size)
                        } else {
                            1
                        };
                        tk.block_no += inc;
                    } else if tk.fmt.cat == EsCategory::Spu {
                        tk.next_embedded_time = VLC_TICK_INVALID;
                    }
                    tk.demux_ctx.to_read -= 1;
                }

                tk.demux_ctx.pos_f = if tk.idx_pos_c < tk.idx.len() {
                    let p = tk.idx.entries[tk.idx_pos_c].pos;
                    if tk.idx_pos_b > 0 {
                        (p + 8 + tk.idx_pos_b as u64) as i64
                    } else {
                        p as i64
                    }
                } else {
                    -1
                };
            }

            self.send_frame(es_out, best_track, frame);
        }
    }

    /// One demux step for an unseekable stream (`Demux_UnSeekable`).
    pub fn demux_unseekable<S: AviStream, E: EsSink>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        es_out.set_pcr(VLC_TICK_0 + self.time);

        let mut master_idx: Option<usize> = None;
        for (i, tk) in self.tracks.iter().enumerate() {
            let mut selected = tk.es_id.is_some_and(|id| es_out.is_es_selected(id));
            if let Some(dv_id) = tk.es_dv_audio_id {
                selected |= es_out.is_es_selected(dv_id);
            }
            if selected {
                if tk.fmt.cat == EsCategory::Video {
                    master_idx = Some(i);
                    break;
                } else if master_idx.is_none() {
                    master_idx = Some(i);
                }
            }
        }
        let master_idx = match master_idx {
            Some(idx) => idx,
            None => {
                if !self.tracks.is_empty() {
                    0
                } else {
                    return DemuxStatus::Eof;
                }
            }
        };

        self.time = avi_get_pts(&self.tracks[master_idx]);

        for _ in 0..10 {
            let Ok(pk) = Self::packet_get_header(stream) else {
                return DemuxStatus::Eof;
            };

            if pk.stream >= self.tracks.len()
                || (pk.cat != EsCategory::Audio && pk.cat != EsCategory::Video)
            {
                match pk.fourcc {
                    AVIFOURCC_JUNK | AVIFOURCC_LIST | AVIFOURCC_RIFF => {
                        return if Self::packet_next(stream).is_ok() {
                            DemuxStatus::Success
                        } else {
                            DemuxStatus::Eof
                        };
                    }
                    AVIFOURCC_IDX1 => {
                        if self.odml {
                            return if Self::packet_next(stream).is_ok() {
                                DemuxStatus::Success
                            } else {
                                DemuxStatus::Eof
                            };
                        }
                        return DemuxStatus::Eof;
                    }
                    _ => {
                        if self.packet_search(stream).is_err() {
                            return DemuxStatus::Error(VlcError::Generic("resync failed".into()));
                        }
                    }
                }
            } else {
                let s_idx = pk.stream;
                let master_pts = avi_get_pts(&self.tracks[master_idx]);
                let stream_pts = avi_get_pts(&self.tracks[s_idx]);
                if s_idx == master_idx
                    || (stream_pts - master_pts).abs() < vlc_tick_from_sec(2)
                {
                    let Some(mut frame) =
                        Self::read_frame(stream, &self.tracks[s_idx], 8, pk.size as usize)
                    else {
                        return DemuxStatus::Error(VlcError::Io("read_frame failed".into()));
                    };
                    if frame.pts == VLC_TICK_INVALID {
                        frame.pts = VLC_TICK_0 + stream_pts;
                    } else {
                        self.tracks[s_idx].last_embedded_endtime = frame.pts + frame.length;
                    }
                    self.send_frame(es_out, s_idx, frame);
                } else if Self::packet_next(stream).is_err() {
                    return DemuxStatus::Eof;
                }

                let tk = &mut self.tracks[s_idx];
                if tk.samplesize != 0 {
                    tk.idx_pos_b += pk.size as usize;
                } else {
                    if tk.fmt.cat == EsCategory::Audio {
                        let inc = if tk.block_size > 0 {
                            (u64::from(pk.size) + u64::from(tk.block_size) - 1)
                                / u64::from(tk.block_size)
                        } else {
                            1
                        };
                        tk.block_no += inc;
                    }
                    tk.idx_pos_c += 1;
                    tk.next_embedded_time = VLC_TICK_INVALID;
                }
            }
        }

        DemuxStatus::Success
    }

    /// Dispatch demuxing based on seekability.
    pub fn demux<S: AviStream, E: EsSink>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        if self.seekable {
            self.demux_seekable(stream, es_out)
        } else {
            self.demux_unseekable(stream, es_out)
        }
    }

    // -----------------------------------------------------------------------
    // Seeking & stream positioning
    // -----------------------------------------------------------------------

    fn stream_chunk_find<S: AviStream>(
        &mut self,
        stream: &mut S,
        target_track: usize,
    ) -> VlcResult<()> {
        if self.movi_lastchunk_pos >= self.movi_begin + 12 {
            stream.seek(self.movi_lastchunk_pos)?;
            Self::packet_next(stream)?;
        } else {
            stream.seek(self.movi_begin + 12)?;
        }

        loop {
            let pk = Self::packet_get_header(stream)?;
            if pk.stream >= self.tracks.len()
                || (pk.cat != EsCategory::Audio && pk.cat != EsCategory::Video)
            {
                Self::packet_next(stream)?;
            } else {
                let entry = AviEntry {
                    flags: avi_get_key_flag(&self.tracks[pk.stream], &pk.peek),
                    pos: pk.pos,
                    length: pk.size,
                    length_total: u64::from(pk.size),
                };
                self.tracks[pk.stream]
                    .idx
                    .append(&mut self.movi_lastchunk_pos, entry);
                if pk.stream == target_track {
                    return Ok(());
                }
                Self::packet_next(stream)?;
            }
        }
    }

    fn stream_chunk_set<S: AviStream>(
        &mut self,
        stream: &mut S,
        track_idx: usize,
        ck: usize,
    ) -> VlcResult<()> {
        self.tracks[track_idx].idx_pos_c = ck;
        self.tracks[track_idx].idx_pos_b = 0;

        if ck >= self.tracks[track_idx].idx.len() {
            let cur = self.tracks[track_idx].idx.len();
            self.tracks[track_idx].idx_pos_c = cur;
            while self.tracks[track_idx].idx_pos_c <= ck {
                self.stream_chunk_find(stream, track_idx)?;
                self.tracks[track_idx].idx_pos_c += 1;
            }
            self.tracks[track_idx].idx_pos_c = ck;
        }
        Ok(())
    }

    fn stream_bytes_set<S: AviStream>(
        &mut self,
        stream: &mut S,
        track_idx: usize,
        byte_pos: u64,
    ) -> VlcResult<()> {
        let len = self.tracks[track_idx].idx.len();
        let in_existing = if len > 0 {
            let last = &self.tracks[track_idx].idx.entries[len - 1];
            byte_pos < last.length_total.saturating_add(u64::from(last.length))
        } else {
            false
        };

        if in_existing {
            let mut idx_pos = self.tracks[track_idx].idx_pos_c.min(len - 1);
            let mut idx_max = len;
            let mut idx_min = 0usize;
            loop {
                let e = self.tracks[track_idx].idx.entries[idx_pos];
                if e.length_total > byte_pos {
                    idx_max = idx_pos;
                    idx_pos = (idx_min + idx_pos) / 2;
                } else if e.length_total.saturating_add(u64::from(e.length)) <= byte_pos {
                    idx_min = idx_pos;
                    idx_pos = (idx_max + idx_pos) / 2;
                } else {
                    self.tracks[track_idx].idx_pos_c = idx_pos;
                    self.tracks[track_idx].idx_pos_b = (byte_pos - e.length_total) as usize;
                    return Ok(());
                }
            }
        } else {
            self.tracks[track_idx].idx_pos_b = 0;
            loop {
                let next_idx = self.tracks[track_idx].idx.len();
                self.stream_chunk_find(stream, track_idx)?;
                self.tracks[track_idx].idx_pos_c = next_idx;
                let e = self.tracks[track_idx].idx.entries[next_idx];
                if e.length_total.saturating_add(u64::from(e.length)) > byte_pos {
                    self.tracks[track_idx].idx_pos_b = (byte_pos - e.length_total) as usize;
                    return Ok(());
                }
            }
        }
    }

    fn get_video_track_for_xsub(&self) -> Option<usize> {
        self.tracks
            .iter()
            .position(|tk| tk.activated && tk.fmt.cat == EsCategory::Video && !tk.idx.is_empty())
    }

    fn seek_subtitle_track(&mut self, track_idx: usize) -> VlcResult<()> {
        if self.tracks[track_idx].fmt.codec != FOURCC_DXSB {
            return Err(VlcError::Generic("subtitle track is not DXSB".into()));
        }
        let video_idx = self
            .get_video_track_for_xsub()
            .ok_or_else(|| VlcError::NotFound("no video track for xsub".into()))?;
        let vtk = &self.tracks[video_idx];
        let v_idx = if vtk.idx_pos_c < vtk.idx.len() {
            vtk.idx_pos_c
        } else {
            vtk.idx.len() - 1
        };
        let pos = vtk.idx.entries[v_idx].pos;

        let tk = &mut self.tracks[track_idx];
        tk.next_embedded_time = VLC_TICK_INVALID;
        tk.last_embedded_endtime = VLC_TICK_INVALID;
        tk.idx_pos_c = 0;
        while tk.idx_pos_c < tk.idx.len() {
            let e_pos = tk.idx.entries[tk.idx_pos_c].pos;
            if e_pos > pos {
                tk.eof = false;
                break;
            } else if e_pos.saturating_add(1 << 28) <= pos {
                tk.eof = false;
            }
            tk.idx_pos_c += 1;
        }
        tk.eof = tk.idx_pos_c == tk.idx.len();
        if !tk.eof {
            tk.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
        }
        Ok(())
    }

    pub fn track_seek<S: AviStream>(
        &mut self,
        stream: &mut S,
        track_idx: usize,
        date: VlcTick,
    ) -> VlcResult<()> {
        if self.tracks[track_idx].fmt.cat == EsCategory::Spu {
            return self.seek_subtitle_track(track_idx);
        }

        if self.tracks[track_idx].samplesize == 0 {
            let idxpos = avi_pts_to_chunk(&self.tracks[track_idx], date);
            if idxpos < 0 || idxpos > i64::from(u32::MAX) {
                return Err(VlcError::InvalidArg("seek target out of range".into()));
            }
            self.stream_chunk_set(stream, track_idx, idxpos as usize)?;

            if self.tracks[track_idx].fmt.cat == EsCategory::Audio {
                let tk = &mut self.tracks[track_idx];
                if tk.block_size > 0 {
                    tk.block_no = tk.idx_pos_c as u64;
                } else {
                    tk.block_no = 0;
                }
            }

            if self.tracks[track_idx].fmt.cat == EsCategory::Video {
                while self.tracks[track_idx].idx_pos_c > 0
                    && (self.tracks[track_idx].idx.entries[self.tracks[track_idx].idx_pos_c].flags
                        & AVIIF_KEYFRAME)
                        == 0
                {
                    let prev = self.tracks[track_idx].idx_pos_c - 1;
                    self.stream_chunk_set(stream, track_idx, prev)?;
                }
            }
        } else {
            let to_read = avi_pts_to_byte(&self.tracks[track_idx], date);
            if to_read < 0 {
                return Err(VlcError::InvalidArg("negative byte offset".into()));
            }
            self.stream_bytes_set(stream, track_idx, to_read as u64)?;
        }

        Ok(())
    }

    /// Two-pass seek (`Seek`): seeks video first, then aligns audio/SPU to video keyframe PTS.
    pub fn seek<S: AviStream, E: EsSink>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
        mut date: VlcTick,
        mut ratio: f64,
        accurate: bool,
    ) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }

        let pos_backup = stream.tell();

        if !self.index_loaded && (self.avih_flags & AVIF_HASINDEX) != 0 {
            let mut riff_opt = self.ck_root.find(AVIFOURCC_RIFF, 0, true).cloned();
            let Some(ref mut riff) = riff_opt else {
                return Err(VlcError::Generic("missing RIFF chunk".into()));
            };
            let fetched = avi_chunk_fetch_indexes(stream, riff);
            if fetched.is_err() {
                if stream.tell() != pos_backup {
                    stream.seek(pos_backup)?;
                }
                if (self.avih_flags & AVIF_MUSTUSEINDEX) != 0 {
                    return Err(VlcError::Generic("AVIF_MUSTUSEINDEX failed".into()));
                }
            } else {
                if let Some(target_riff) = self.ck_root.find_mut(AVIFOURCC_RIFF, 0, true) {
                    *target_riff = riff.clone();
                }
                self.index_load(stream);
            }
            self.index_loaded = true;
        }

        if self.length == 0 {
            let stream_size = match stream.size() {
                Some(sz) => sz,
                None => {
                    let _ = stream.seek(pos_backup);
                    return Err(VlcError::Unsupported("unknown stream size".into()));
                }
            };
            if self.movi_lastchunk_pos == 0 && (self.avih_flags & AVIF_ISINTERLEAVED) == 0 {
                let _ = stream.seek(pos_backup);
                return Err(VlcError::Unsupported(
                    "seeking without index requires interleaved file".into(),
                ));
            }
            if ratio >= 1.0 {
                let _ = stream.seek(pos_backup);
                return Err(VlcError::InvalidArg("seek ratio >= 1.0".into()));
            }
            ratio = ratio.max(0.0);
            let target_pos = ((ratio * stream_size as f64) as u64).max(self.movi_begin);

            let mut selected_track: Option<usize> = None;
            for (i, tk) in self.tracks.iter().enumerate() {
                if !tk.activated || tk.fmt.cat == EsCategory::Spu {
                    continue;
                }
                selected_track = Some(i);
                if !tk.eof {
                    break;
                }
            }
            let Some(st_idx) = selected_track else {
                let _ = stream.seek(pos_backup);
                return Err(VlcError::NotFound("no active track to seek".into()));
            };

            if self.stream_chunk_set(stream, st_idx, 0).is_err() {
                let _ = stream.seek(pos_backup);
                return Err(VlcError::Generic("cannot seek first chunk".into()));
            }

            loop {
                let tk = &self.tracks[st_idx];
                let e = tk.idx.entries[tk.idx_pos_c];
                if target_pos < e.pos + u64::from(e.length) + 8 {
                    break;
                }
                let next_ck = tk.idx_pos_c + 1;
                if self.stream_chunk_set(stream, st_idx, next_ck).is_err() {
                    let _ = stream.seek(pos_backup);
                    return Err(VlcError::Generic("cannot seek next chunk".into()));
                }
            }

            date = avi_get_pts(&self.tracks[st_idx]);
        }

        let mut wanted = date;
        let mut start = date;

        for pass in 0..2 {
            for i_stream in 0..self.tracks.len() {
                if !self.tracks[i_stream].activated {
                    continue;
                }
                let is_video = self.tracks[i_stream].fmt.cat == EsCategory::Video;
                if (pass == 0 && !is_video) || (pass != 0 && is_video) {
                    continue;
                }

                let ok = self.track_seek(stream, i_stream, wanted).is_ok();
                self.tracks[i_stream].eof = !ok;
                if ok {
                    self.tracks[i_stream].next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                    let cat = self.tracks[i_stream].fmt.cat;
                    if cat == EsCategory::Audio || cat == EsCategory::Video {
                        start = start.min(avi_get_pts(&self.tracks[i_stream]));
                    }
                    if pass == 0 && cat == EsCategory::Video {
                        wanted = start;
                    }
                }
            }
        }

        self.time = start;
        es_out.set_pcr(VLC_TICK_0 + self.time);
        if accurate {
            es_out.set_next_display_time(VLC_TICK_0 + date);
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Control queries
    // -----------------------------------------------------------------------

    pub fn control_get_position<S: AviStream>(&self, stream: &S) -> f64 {
        if self.length != 0 {
            self.time as f64 / self.length as f64
        } else if let Some(size) = stream.size() {
            if size > 0 {
                stream.tell() as f64 / size as f64
            } else {
                0.0
            }
        } else {
            0.0
        }
    }

    pub fn control<S: AviStream, E: EsSink>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
        query: DemuxControl,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControl::CanSeek => Ok(DemuxControlReply::Bool(self.seekable)),
            DemuxControl::GetPosition => {
                Ok(DemuxControlReply::F64(self.control_get_position(stream)))
            }
            DemuxControl::SetPosition { position, accurate } => {
                if !self.seekable {
                    return Err(VlcError::Unsupported("not seekable".into()));
                }
                let target = (position * self.length as f64) as VlcTick;
                self.seek(stream, es_out, target, position, accurate)?;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControl::GetTime => Ok(DemuxControlReply::Tick(self.time)),
            DemuxControl::SetTime { time, accurate } => {
                if !self.seekable {
                    return Err(VlcError::Unsupported("not seekable".into()));
                }
                let ratio = if self.length != 0 {
                    time as f64 / self.length as f64
                } else if self.time > 0 {
                    self.control_get_position(stream) * (time as f64 / self.time as f64)
                } else {
                    0.0
                };
                self.seek(stream, es_out, time, ratio, accurate)?;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControl::GetLength => Ok(DemuxControlReply::Tick(self.length)),
            DemuxControl::GetFps => {
                let mut fps = 0.0f64;
                for tk in &self.tracks {
                    if tk.fmt.cat == EsCategory::Video && tk.scale > 0 {
                        fps = f64::from(tk.rate) / f64::from(tk.scale);
                        break;
                    }
                }
                Ok(DemuxControlReply::F64(fps))
            }
            DemuxControl::GetMeta => Ok(DemuxControlReply::Meta(self.meta.clone())),
            DemuxControl::GetAttachments => {
                if self.attachments.is_empty() {
                    Err(VlcError::NotFound("no attachments".into()))
                } else {
                    Ok(DemuxControlReply::Attachments(self.attachments.clone()))
                }
            }
            DemuxControl::TestAndClearFlags(mask) => {
                let res = self.updates & mask;
                self.updates &= !mask;
                Ok(DemuxControlReply::Flags(res))
            }
            DemuxControl::CanPause | DemuxControl::CanControlPace => {
                Ok(DemuxControlReply::Bool(self.seekable))
            }
            DemuxControl::SetPauseState(p) => {
                self.paused = p;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControl::GetPtsDelay => Ok(DemuxControlReply::Tick(vlc_tick_from_ms(300))),
        }
    }

    // -----------------------------------------------------------------------
    // Index loading & building
    // -----------------------------------------------------------------------

    fn index_find_idx1<S: AviStream>(&self, stream: &mut S) -> VlcResult<(Vec<Idx1Entry>, u64)> {
        let riff = self
            .ck_root
            .find(AVIFOURCC_RIFF, 0, true)
            .ok_or_else(|| VlcError::NotFound("RIFF missing".into()))?;
        let idx1_entries = match riff.find(AVIFOURCC_IDX1, 0, false).map(|c| &c.data) {
            Some(AviChunkData::Idx1(e)) => e.clone(),
            _ => return Err(VlcError::NotFound("idx1 missing".into())),
        };
        let movi = riff
            .find(AVIFOURCC_MOVI, 0, true)
            .ok_or_else(|| VlcError::NotFound("movi missing".into()))?;

        let mut first_pos = u64::MAX;
        for e in idx1_entries.iter().take(100) {
            if e.length > 0 {
                first_pos = first_pos.min(u64::from(e.pos));
            }
        }

        let movi_content = movi.pos + 8;
        let mut offset = if first_pos < movi_content {
            movi_content
        } else if self.seekable && first_pos < u64::MAX {
            let mut off = movi_content;
            if stream.seek(movi_content + first_pos).is_ok() {
                if let Ok(peek) = stream.peek(4) {
                    if peek.len() >= 4
                        && (!peek[0].is_ascii_digit()
                            || !peek[1].is_ascii_digit()
                            || !peek[2].is_ascii_alphabetic()
                            || !peek[3].is_ascii_alphabetic())
                    {
                        off = 0;
                    }
                }
            }
            if let Some(last) = idx1_entries.last() {
                let data_end = off
                    .saturating_add(u64::from(last.pos))
                    .saturating_add(u64::from(last.length));
                if data_end > movi.pos.saturating_add(movi.size) {
                    off = 0;
                }
            }
            off
        } else {
            0
        };

        // Ensure offset doesn't shift past valid bounds if empty
        if idx1_entries.is_empty() {
            offset = 0;
        }
        Ok((idx1_entries, offset))
    }

    fn index_load_idx1<S: AviStream>(
        &mut self,
        stream: &mut S,
        p_index: &mut [AviIndex],
        last_offset: &mut u64,
    ) -> VlcResult<()> {
        let (idx1_entries, offset) = self.index_find_idx1(stream)?;
        self.index_loaded = true;

        for e in &idx1_entries {
            let (i_stream, i_cat) = avi_parse_stream_header(e.fourcc);
            if i_stream < self.tracks.len()
                && (i_cat == self.tracks[i_stream].fmt.cat || i_cat == EsCategory::Unknown)
            {
                let entry = AviEntry {
                    flags: e.flags & !AVIIF_FIXKEYFRAME,
                    pos: u64::from(e.pos).saturating_add(offset),
                    length: e.length,
                    length_total: u64::from(e.length),
                };
                p_index[i_stream].append(last_offset, entry);
            }
        }
        Ok(())
    }

    fn parse_indx(&mut self, index: &mut AviIndex, max_offset: &mut u64, indx: &AviChunkIndx) {
        self.index_loaded = true;
        if indx.index_subtype == 0 {
            for e in &indx.std_entries {
                let flags = if (e.size & 0x8000_0000) != 0 {
                    0
                } else {
                    AVIIF_KEYFRAME
                };
                let entry = AviEntry {
                    flags,
                    pos: indx.base_offset.saturating_add(u64::from(e.offset)).saturating_sub(8),
                    length: e.size & 0x7fff_ffff,
                    length_total: u64::from(e.size & 0x7fff_ffff),
                };
                index.append(max_offset, entry);
            }
        } else if indx.index_subtype == AVI_INDEX_2FIELD {
            for e in &indx.field_entries {
                let flags = if (e.size & 0x8000_0000) != 0 {
                    0
                } else {
                    AVIIF_KEYFRAME
                };
                let entry = AviEntry {
                    flags,
                    pos: indx.base_offset.saturating_add(u64::from(e.offset)).saturating_sub(8),
                    length: e.size,
                    length_total: u64::from(e.size),
                };
                index.append(max_offset, entry);
            }
        }
    }

    fn index_load_indx<S: AviStream>(
        &mut self,
        stream: &mut S,
        p_index: &mut [AviIndex],
        last_offset: &mut u64,
    ) {
        let Some(riff) = self.ck_root.find(AVIFOURCC_RIFF, 0, true).cloned() else {
            return;
        };
        let Some(hdrl) = riff.find(AVIFOURCC_HDRL, 0, true) else {
            return;
        };

        for i_stream in 0..self.tracks.len() {
            let Some(strl) = hdrl.find(AVIFOURCC_STRL, i_stream, true) else {
                continue;
            };
            let Some(AviChunkData::Indx(indx)) =
                strl.find(AVIFOURCC_INDX, 0, false).map(|c| &c.data)
            else {
                continue;
            };

            if indx.index_type == AVI_INDEX_OF_CHUNKS {
                self.parse_indx(&mut p_index[i_stream], last_offset, indx);
            } else if indx.index_type == AVI_INDEX_OF_INDEXES {
                if !self.seekable {
                    return;
                }
                for super_e in &indx.super_entries {
                    if stream.seek(super_e.offset).is_err() {
                        break;
                    }
                    let Ok(sub_ck) = read_chunk(stream, 2, false) else {
                        break;
                    };
                    if sub_ck.fourcc == AVIFOURCC_INDX {
                        if let AviChunkData::Indx(sub_indx) = &sub_ck.data {
                            if sub_indx.index_type == AVI_INDEX_OF_CHUNKS {
                                self.parse_indx(&mut p_index[i_stream], last_offset, sub_indx);
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn index_load<S: AviStream>(&mut self, stream: &mut S) {
        let n = self.tracks.len();
        let mut idx_indx = vec![AviIndex::default(); n];
        let mut idx_idx1 = vec![AviIndex::default(); n];
        let mut indx_last_pos = self.movi_lastchunk_pos;
        let mut idx1_last_pos = self.movi_lastchunk_pos;

        self.index_load_indx(stream, &mut idx_indx, &mut indx_last_pos);
        if !self.odml {
            let _ = self.index_load_idx1(stream, &mut idx_idx1, &mut idx1_last_pos);
        }

        for i in 0..n {
            if idx_indx[i].len() > idx_idx1[i].len() {
                self.tracks[i].idx = std::mem::take(&mut idx_indx[i]);
            } else {
                self.tracks[i].idx = std::mem::take(&mut idx_idx1[i]);
            }
        }
        self.movi_lastchunk_pos = indx_last_pos.max(idx1_last_pos);

        for tk in &mut self.tracks {
            let has_key = tk
                .idx
                .entries
                .iter()
                .any(|e| (e.flags & AVIIF_KEYFRAME) != 0);
            if !has_key {
                for e in &mut tk.idx.entries {
                    e.flags |= AVIIF_KEYFRAME;
                }
            }
        }
    }

    pub fn index_create<S: AviStream>(&mut self, stream: &mut S) {
        let Some(riff) = self.ck_root.find(AVIFOURCC_RIFF, 0, true).cloned() else {
            return;
        };
        let Some(movi) = riff.find(AVIFOURCC_MOVI, 0, true).cloned() else {
            return;
        };
        let Some(stream_size) = stream.size() else {
            return;
        };

        for tk in &mut self.tracks {
            tk.idx.init();
        }

        let movi_end = (movi.pos.saturating_add(movi.size)).min(stream_size);
        if stream.seek(movi.pos + 12).is_err() {
            return;
        }

        loop {
            let Ok(pk) = Self::packet_get_header(stream) else {
                break;
            };

            if pk.stream < self.tracks.len() && pk.cat == self.tracks[pk.stream].fmt.cat {
                let entry = AviEntry {
                    flags: avi_get_key_flag(&self.tracks[pk.stream], &pk.peek),
                    pos: pk.pos,
                    length: pk.size,
                    length_total: u64::from(pk.size),
                };
                self.tracks[pk.stream]
                    .idx
                    .append(&mut self.movi_lastchunk_pos, entry);
            } else {
                match pk.fourcc {
                    AVIFOURCC_IDX1 => {
                        if self.odml {
                            if let Some(sysx) = self.ck_root.find(AVIFOURCC_RIFF, 1, true) {
                                if stream.seek(sysx.pos + 24).is_ok() {
                                    continue;
                                }
                            }
                            break;
                        }
                        break;
                    }
                    AVIFOURCC_RIFF | AVIFOURCC_REC | AVIFOURCC_JUNK => {}
                    _ => {
                        if self.packet_search(stream).is_err() {
                            break;
                        }
                    }
                }
            }

            if (!self.odml && pk.pos.saturating_add(u64::from(pk.size)) >= movi_end)
                || Self::packet_next(stream).is_err()
            {
                break;
            }
        }
    }

    fn track_stop_finished_streams(&mut self) -> bool {
        let mut all_end = true;
        for tk in &mut self.tracks {
            if tk.idx_pos_c >= tk.idx.len() {
                tk.eof = true;
            } else {
                all_end = false;
            }
        }
        all_end
    }

    pub fn movie_get_length(&self) -> VlcTick {
        let mut max_len: VlcTick = 0;
        for tk in &self.tracks {
            if tk.idx.is_empty() {
                continue;
            }
            let len = if tk.samplesize != 0 {
                let last = &tk.idx.entries[tk.idx.len() - 1];
                avi_get_dpts(
                    tk,
                    last.length_total.saturating_add(u64::from(last.length)) as i64,
                )
            } else {
                avi_get_dpts(tk, tk.idx.len() as i64)
            };
            max_len = max_len.max(len);
        }
        max_len
    }

    // -----------------------------------------------------------------------
    // Metadata & embedded GAB2 subtitle extraction
    // -----------------------------------------------------------------------

    fn meta_load(&mut self, riff: &AviChunk, avih: &AviChunkAvih) {
        let mut setting = String::new();
        if (avih.flags & AVIF_HASINDEX) != 0 {
            setting.push_str(" HAS_INDEX");
        }
        if (avih.flags & AVIF_MUSTUSEINDEX) != 0 {
            setting.push_str(" MUST_USE_INDEX");
        }
        if (avih.flags & AVIF_ISINTERLEAVED) != 0 {
            setting.push_str(" IS_INTERLEAVED");
        }
        if (avih.flags & AVIF_TRUSTCKTYPE) != 0 {
            setting.push_str(" TRUST_CKTYPE");
        }
        self.meta.set("setting", setting);

        let Some(info) = riff.find(AVIFOURCC_INFO, 0, true) else {
            return;
        };

        let standard_tags: &[(VlcFourcc, &str)] = &[
            (AVIFOURCC_IART, "artist"),
            (AVIFOURCC_ICMT, "description"),
            (AVIFOURCC_ICOP, "copyright"),
            (AVIFOURCC_IGNR, "genre"),
            (AVIFOURCC_INAM, "title"),
            (AVIFOURCC_ICRD, "date"),
            (AVIFOURCC_ILNG, "language"),
            (AVIFOURCC_IRTD, "rating"),
            (AVIFOURCC_IWEB, "url"),
            (AVIFOURCC_IPRT, "track_number"),
            (AVIFOURCC_IFRM, "track_total"),
        ];
        for &(fcc, key) in standard_tags {
            if let Some(AviChunkData::String { value, .. }) =
                info.find(fcc, 0, false).map(|c| &c.data)
            {
                let val = from_acp(value);
                if !val.is_empty() {
                    self.meta.set(key, val);
                }
            }
        }

        let extra_tags: &[VlcFourcc] = &[
            AVIFOURCC_IARL,
            AVIFOURCC_ICMS,
            AVIFOURCC_ICRP,
            AVIFOURCC_IDIM,
            AVIFOURCC_IDPI,
            AVIFOURCC_IENG,
            AVIFOURCC_IKEY,
            AVIFOURCC_ILGT,
            AVIFOURCC_IMED,
            AVIFOURCC_IPLT,
            AVIFOURCC_IPRD,
            AVIFOURCC_ISBJ,
            AVIFOURCC_ISFT,
            AVIFOURCC_ISHP,
            AVIFOURCC_ISRC,
            AVIFOURCC_ISRF,
            AVIFOURCC_ITCH,
            AVIFOURCC_ISMP,
            AVIFOURCC_IDIT,
            AVIFOURCC_ISGN,
            AVIFOURCC_IWRI,
            AVIFOURCC_IPRO,
            AVIFOURCC_ICNM,
            AVIFOURCC_IPDS,
            AVIFOURCC_IEDT,
            AVIFOURCC_ICDS,
            AVIFOURCC_IMUS,
            AVIFOURCC_ISTD,
            AVIFOURCC_IDST,
            AVIFOURCC_ICNT,
            AVIFOURCC_ISTR,
        ];
        for &fcc in extra_tags {
            if let Some(AviChunkData::String { tag, value }) =
                info.find(fcc, 0, false).map(|c| &c.data)
            {
                let val = from_acp(value);
                if !val.is_empty() {
                    self.meta.set(tag.clone(), val);
                }
            }
        }
    }

    fn extract_subtitle<S: AviStream>(
        &mut self,
        stream: &mut S,
        i_stream: usize,
        strl: &AviChunk,
        strn_bytes: Option<&[u8]>,
    ) {
        if !self.seekable {
            return;
        }

        let mut position = 0u64;
        let mut size = 0usize;

        if let Some(AviChunkData::Indx(mut indx)) =
            strl.find(AVIFOURCC_INDX, 0, false).map(|c| c.data.clone())
        {
            if indx.index_type == AVI_INDEX_OF_INDEXES && !indx.super_entries.is_empty() {
                if stream.seek(indx.super_entries[0].offset).is_err() {
                    return;
                }
                let Ok(sub_ck) = read_chunk(stream, strl.depth + 1, false) else {
                    return;
                };
                if sub_ck.fourcc != AVIFOURCC_INDX {
                    return;
                }
                if let AviChunkData::Indx(sub_indx) = sub_ck.data {
                    indx = sub_indx;
                } else {
                    return;
                }
            }
            if indx.index_type != AVI_INDEX_OF_CHUNKS
                || indx.entries_in_use != 1
                || indx.index_subtype != 0
                || indx.std_entries.is_empty()
            {
                return;
            }
            position = indx
                .base_offset
                .saturating_add(u64::from(indx.std_entries[0].offset))
                .saturating_sub(8);
            size = ((indx.std_entries[0].size & 0x7fff_ffff) as usize).saturating_add(8);
        } else if let Ok((entries, offset)) = self.index_find_idx1(stream) {
            for e in entries {
                let (idx, cat) = avi_parse_stream_header(e.fourcc);
                if cat == EsCategory::Spu && idx == i_stream {
                    position = u64::from(e.pos).saturating_add(offset);
                    size = (e.length as usize).saturating_add(8);
                    break;
                }
            }
            if size == 0 {
                return;
            }
        } else {
            return;
        }

        if size > 10_000_000 || size < 8 + 11 {
            return;
        }
        if stream.seek(position).is_err() {
            return;
        }
        let Ok(block) = stream.read_bytes(size) else {
            return;
        };
        if block.len() < 8 + 11 || block[2] != b't' || block[3] != b'x' {
            return;
        }

        let mut p = &block[8..];
        if p.len() < 11 || &p[0..4] != b"GAB2" || p[4] != 0x00 || get_u16_le(&p[5..7]) != 0x2 {
            return;
        }
        let i_name = get_u32_le(&p[7..11]) as usize;
        if p.len() - 11 < i_name {
            return;
        }
        let mut description = if i_name > 0 {
            Some(from_utf16le(&p[11..11 + i_name]))
        } else {
            None
        };
        p = &p[11 + i_name..];
        if p.len() < 6 || get_u16_le(&p[0..2]) != 0x04 {
            return;
        }
        let i_payload = get_u32_le(&p[2..6]) as usize;
        if p.len() - 6 < i_payload || i_payload == 0 {
            return;
        }
        let payload = p[6..6 + i_payload].to_vec();

        if description.is_none() {
            description = strn_bytes.map(from_acp);
        }

        let name = format!("subtitle{}.srt", self.attachments.len());
        self.attachments.push(InputAttachment {
            name,
            mime: "application/x-srt".to_owned(),
            description,
            data: payload,
        });
    }

    /// Inspect extra fields map helper (exposes `VlcMeta` contents cleanly).
    pub fn meta_fields(&self) -> &HashMap<String, String> {
        &self.meta.fields
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn push_chunk(dst: &mut Vec<u8>, fcc: VlcFourcc, payload: &[u8]) {
        dst.extend_from_slice(&fcc.to_bytes());
        dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        dst.extend_from_slice(payload);
        if (payload.len() & 1) != 0 {
            dst.push(0);
        }
    }

    fn push_list(dst: &mut Vec<u8>, container: VlcFourcc, list_type: VlcFourcc, body: &[u8]) {
        dst.extend_from_slice(&container.to_bytes());
        dst.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        dst.extend_from_slice(&list_type.to_bytes());
        dst.extend_from_slice(body);
    }

    fn build_minimal_avi() -> Vec<u8> {
        let mut avih = vec![0u8; 56];
        avih[0..4].copy_from_slice(&40_000u32.to_le_bytes()); // 25 fps
        avih[12..16].copy_from_slice(&(AVIF_HASINDEX | AVIF_ISINTERLEAVED).to_le_bytes());
        avih[16..20].copy_from_slice(&2u32.to_le_bytes()); // 2 frames
        avih[24..28].copy_from_slice(&1u32.to_le_bytes()); // 1 stream
        avih[32..36].copy_from_slice(&2u32.to_le_bytes()); // width 2
        avih[36..40].copy_from_slice(&2u32.to_le_bytes()); // height 2

        let mut strh = vec![0u8; 48];
        strh[0..4].copy_from_slice(&AVIFOURCC_VIDS.to_bytes());
        strh[4..8].copy_from_slice(b"XVID");
        strh[20..24].copy_from_slice(&1u32.to_le_bytes()); // scale
        strh[24..28].copy_from_slice(&25u32.to_le_bytes()); // rate

        let mut strf = vec![0u8; 40];
        strf[0..4].copy_from_slice(&40u32.to_le_bytes());
        strf[4..8].copy_from_slice(&2u32.to_le_bytes()); // width
        strf[8..12].copy_from_slice(&2u32.to_le_bytes()); // height
        strf[12..14].copy_from_slice(&1u16.to_le_bytes()); // planes
        strf[14..16].copy_from_slice(&24u16.to_le_bytes()); // bit_count
        strf[16..20].copy_from_slice(&BI_RGB.to_le_bytes()); // uncompressed RGB

        let mut strl_body = Vec::new();
        push_chunk(&mut strl_body, AVIFOURCC_STRH, &strh);
        push_chunk(&mut strl_body, AVIFOURCC_STRF, &strf);

        let mut hdrl_body = Vec::new();
        push_chunk(&mut hdrl_body, AVIFOURCC_AVIH, &avih);
        push_list(&mut hdrl_body, AVIFOURCC_LIST, AVIFOURCC_STRL, &strl_body);

        // 2 lines of 2px BGR24 = 6 bytes per row -> 8-byte stride padded
        let frame0 = vec![
            1, 2, 3, 4, 5, 6, 0, 0, // bottom row
            7, 8, 9, 10, 11, 12, 0, 0, // top row
        ];
        let frame1 = vec![
            13, 14, 15, 16, 17, 18, 0, 0, // bottom row
            19, 20, 21, 22, 23, 24, 0, 0, // top row
        ];

        let mut movi_body = Vec::new();
        let f0_rel = 4u32; // offset from movi+8 ('movi' is 4 bytes)
        push_chunk(&mut movi_body, fourcc(b'0', b'0', b'd', b'c'), &frame0);
        let f1_rel = (4 + 8 + frame0.len()) as u32;
        push_chunk(&mut movi_body, fourcc(b'0', b'0', b'd', b'c'), &frame1);

        let mut idx1 = Vec::new();
        for (rel, flags) in [(f0_rel, AVIIF_KEYFRAME), (f1_rel, 0)] {
            idx1.extend_from_slice(&fourcc(b'0', b'0', b'd', b'c').to_bytes());
            idx1.extend_from_slice(&flags.to_le_bytes());
            idx1.extend_from_slice(&rel.to_le_bytes());
            idx1.extend_from_slice(&16u32.to_le_bytes());
        }

        let mut info_body = Vec::new();
        push_chunk(&mut info_body, AVIFOURCC_INAM, b"Test Clip\0");

        let mut riff_body = Vec::new();
        push_list(&mut riff_body, AVIFOURCC_LIST, AVIFOURCC_HDRL, &hdrl_body);
        push_list(&mut riff_body, AVIFOURCC_LIST, AVIFOURCC_INFO, &info_body);
        push_list(&mut riff_body, AVIFOURCC_LIST, AVIFOURCC_MOVI, &movi_body);
        push_chunk(&mut riff_body, AVIFOURCC_IDX1, &idx1);

        let mut file = Vec::new();
        push_list(&mut file, AVIFOURCC_RIFF, AVIFOURCC_AVI, &riff_body);
        file
    }

    #[test]
    fn parse_stream_header_and_xsub() {
        assert_eq!(
            avi_parse_stream_header(fourcc(b'0', b'0', b'd', b'c')),
            (0, EsCategory::Video)
        );
        assert_eq!(
            avi_parse_stream_header(fourcc(b'0', b'1', b'w', b'b')),
            (1, EsCategory::Audio)
        );
        assert_eq!(
            avi_parse_stream_header(fourcc(b'0', b'2', b't', b'x')),
            (2, EsCategory::Spu)
        );
        assert_eq!(
            avi_parse_stream_header(fourcc(b'0', b'3', b'p', b'c')),
            (3, EsCategory::Data)
        );
        assert_eq!(
            avi_parse_stream_header(AVIFOURCC_JUNK),
            (AVIF_MAX_STREAMS, EsCategory::Unknown)
        );

        let (start, end) =
            extract_xsub_sample_info(b"[01:02:03.450-01:02:05.500]").expect("valid xsub");
        assert_eq!(start, vlc_tick_from_sec(3723) + vlc_tick_from_ms(450));
        assert_eq!(end, vlc_tick_from_sec(3725) + vlc_tick_from_ms(500));
    }

    #[test]
    fn keyframe_detection_and_rescale() {
        let mut tk = AviTrack::default();
        tk.fmt.codec = VLC_CODEC_H264;
        assert_eq!(
            avi_get_key_flag(&tk, &[0, 0, 0, 1, 0x65, 0, 0, 0]),
            AVIIF_KEYFRAME
        );
        assert_eq!(avi_get_key_flag(&tk, &[0, 0, 0, 1, 0x41, 0, 0, 0]), 0);

        tk.fmt.codec = VLC_CODEC_HEVC;
        assert_eq!(
            avi_get_key_flag(&tk, &[0, 0, 0, 1, 19 << 1, 0, 0, 0]),
            AVIIF_KEYFRAME
        );
        assert_eq!(avi_get_key_flag(&tk, &[0, 0, 0, 1, 1 << 1, 0, 0, 0]), 0);

        assert_eq!(avi_rescale(1_000_000, 1, 25), 25_000_000);
        tk.scale = 1;
        tk.rate = 25;
        assert_eq!(avi_get_dpts(&tk, 2), vlc_tick_from_ms(80));
        assert_eq!(avi_pts_to_chunk(&tk, vlc_tick_from_ms(80)), 2);
    }

    #[test]
    fn open_demux_and_seek_synthetic_avi() {
        let bytes = build_minimal_avi();
        let mut stream = MemoryAviStream::new(bytes, true, true);
        let mut sink = CollectingEsSink::default();
        let mut demuxer =
            AviDemuxer::open(&mut stream, &mut sink, &AviOptions::default()).expect("open");

        assert_eq!(demuxer.tracks.len(), 1);
        assert_eq!(demuxer.meta.get("title"), Some("Test Clip"));
        assert_eq!(demuxer.length, vlc_tick_from_ms(80));

        // Demux frames (25ms increments -> frame 0 at 0ms, frame 1 at 40ms)
        let s1 = demuxer.demux(&mut stream, &mut sink);
        assert_eq!(s1, DemuxStatus::Success);
        let s2 = demuxer.demux(&mut stream, &mut sink);
        assert_eq!(s2, DemuxStatus::Success);
        assert_eq!(sink.sent_frames.len(), 2);

        // Verify BI_RGB bottom-up flip + stride removal (2 rows of 6 bytes = 12 bytes)
        assert_eq!(
            sink.sent_frames[0].1.data,
            vec![7, 8, 9, 10, 11, 12, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(sink.sent_frames[0].1.flags, BLOCK_FLAG_TYPE_I);
        assert_eq!(sink.sent_frames[1].1.flags, BLOCK_FLAG_TYPE_PB);

        // Seek back to start (keyframe 0) and verify discontinuity flag
        demuxer
            .control(
                &mut stream,
                &mut sink,
                DemuxControl::SetTime {
                    time: vlc_tick_from_ms(40),
                    accurate: true,
                },
            )
            .expect("seek");
        assert_eq!(demuxer.time, 0);
        assert_eq!(sink.next_display_time, Some(VLC_TICK_0 + vlc_tick_from_ms(40)));
    }
}
