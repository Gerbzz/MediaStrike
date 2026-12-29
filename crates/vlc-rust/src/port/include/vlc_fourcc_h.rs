//! Pure-Rust port of `videolan/vlc` `include/vlc_fourcc.h`.
//!
//! Upstream source: `include/vlc_fourcc.h` (Copyright (C) 2009 Laurent Aimar).
//! Also includes the chroma description table and lookup helpers declared in
//! `include/vlc_fourcc.h` (upstream `src/misc/fourcc.c`).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

#![allow(non_camel_case_types, dead_code)]

use crate::prelude::*;

/// Constructs a [`VlcFourcc`] from four byte characters (`VLC_FOURCC(a, b, c, d)`).
pub const fn vlc_fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

/// Constructs a [`VlcFourcc`] from a 4-byte literal (`vlc_fourcc_bytes(*b"I420")`).
pub const fn vlc_fourcc_bytes(bytes: [u8; 4]) -> VlcFourcc {
    VlcFourcc::from_bytes(bytes)
}

pub const VLC_CODEC_UNKNOWN: VlcFourcc = vlc_fourcc(b'u', b'n', b'd', b'f');

// ============================================================================
// Video codecs
// ============================================================================

pub const VLC_CODEC_MPGV: VlcFourcc = vlc_fourcc(b'm', b'p', b'g', b'v');
pub const VLC_CODEC_MP4V: VlcFourcc = vlc_fourcc(b'm', b'p', b'4', b'v');
pub const VLC_CODEC_DIV1: VlcFourcc = vlc_fourcc(b'D', b'I', b'V', b'1');
pub const VLC_CODEC_DIV2: VlcFourcc = vlc_fourcc(b'D', b'I', b'V', b'2');
pub const VLC_CODEC_DIV3: VlcFourcc = vlc_fourcc(b'D', b'I', b'V', b'3');
pub const VLC_CODEC_SVQ1: VlcFourcc = vlc_fourcc(b'S', b'V', b'Q', b'1');
pub const VLC_CODEC_SVQ3: VlcFourcc = vlc_fourcc(b'S', b'V', b'Q', b'3');
pub const VLC_CODEC_H264: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'4');
pub const VLC_CODEC_H263: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'3');
pub const VLC_CODEC_H263I: VlcFourcc = vlc_fourcc(b'I', b'2', b'6', b'3');
pub const VLC_CODEC_H263P: VlcFourcc = vlc_fourcc(b'I', b'L', b'V', b'R');
pub const VLC_CODEC_FLV1: VlcFourcc = vlc_fourcc(b'F', b'L', b'V', b'1');
pub const VLC_CODEC_H261: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'1');
pub const VLC_CODEC_VVC: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'6');
pub const VLC_CODEC_MJPG: VlcFourcc = vlc_fourcc(b'M', b'J', b'P', b'G');
pub const VLC_CODEC_MJPGB: VlcFourcc = vlc_fourcc(b'm', b'j', b'p', b'b');
pub const VLC_CODEC_LJPG: VlcFourcc = vlc_fourcc(b'L', b'J', b'P', b'G');
pub const VLC_CODEC_WMV1: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'1');
pub const VLC_CODEC_WMV2: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'2');
pub const VLC_CODEC_WMV3: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'3');
pub const VLC_CODEC_WMVA: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'A');
pub const VLC_CODEC_WMVP: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'P');
pub const VLC_CODEC_WMVP2: VlcFourcc = vlc_fourcc(b'W', b'V', b'P', b'2');
pub const VLC_CODEC_VC1: VlcFourcc = vlc_fourcc(b'V', b'C', b'-', b'1');
pub const VLC_CODEC_DAALA: VlcFourcc = vlc_fourcc(b'd', b'a', b'a', b'l');
pub const VLC_CODEC_THEORA: VlcFourcc = vlc_fourcc(b't', b'h', b'e', b'o');
pub const VLC_CODEC_TARKIN: VlcFourcc = vlc_fourcc(b't', b'a', b'r', b'k');
pub const VLC_CODEC_DIRAC: VlcFourcc = vlc_fourcc(b'd', b'r', b'a', b'c');
pub const VLC_CODEC_OGGSPOTS: VlcFourcc = vlc_fourcc(b'S', b'P', b'O', b'T');
pub const VLC_CODEC_CAVS: VlcFourcc = vlc_fourcc(b'C', b'A', b'V', b'S');
pub const VLC_CODEC_CAVS2: VlcFourcc = vlc_fourcc(b'A', b'V', b'S', b'2');
pub const VLC_CODEC_CAVS3: VlcFourcc = vlc_fourcc(b'A', b'V', b'S', b'3');
pub const VLC_CODEC_NUV: VlcFourcc = vlc_fourcc(b'N', b'J', b'P', b'G');
pub const VLC_CODEC_RV10: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'0');
pub const VLC_CODEC_RV13: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'3');
pub const VLC_CODEC_RV20: VlcFourcc = vlc_fourcc(b'R', b'V', b'2', b'0');
pub const VLC_CODEC_RV30: VlcFourcc = vlc_fourcc(b'R', b'V', b'3', b'0');
pub const VLC_CODEC_RV40: VlcFourcc = vlc_fourcc(b'R', b'V', b'4', b'0');
pub const VLC_CODEC_VP3: VlcFourcc = vlc_fourcc(b'V', b'P', b'3', b' ');
pub const VLC_CODEC_VP5: VlcFourcc = vlc_fourcc(b'V', b'P', b'5', b' ');
pub const VLC_CODEC_VP6: VlcFourcc = vlc_fourcc(b'V', b'P', b'6', b'2');
pub const VLC_CODEC_VP6F: VlcFourcc = vlc_fourcc(b'V', b'P', b'6', b'F');
pub const VLC_CODEC_VP6A: VlcFourcc = vlc_fourcc(b'V', b'P', b'6', b'A');
pub const VLC_CODEC_MSVIDEO1: VlcFourcc = vlc_fourcc(b'M', b'S', b'V', b'C');
pub const VLC_CODEC_FLIC: VlcFourcc = vlc_fourcc(b'F', b'L', b'I', b'C');
pub const VLC_CODEC_SP5X: VlcFourcc = vlc_fourcc(b'S', b'P', b'5', b'X');
pub const VLC_CODEC_DV: VlcFourcc = vlc_fourcc(b'd', b'v', b' ', b' ');
pub const VLC_CODEC_MSRLE: VlcFourcc = vlc_fourcc(b'm', b'r', b'l', b'e');
pub const VLC_CODEC_HUFFYUV: VlcFourcc = vlc_fourcc(b'H', b'F', b'Y', b'U');
pub const VLC_CODEC_FFVHUFF: VlcFourcc = vlc_fourcc(b'F', b'F', b'V', b'H');
pub const VLC_CODEC_ASV1: VlcFourcc = vlc_fourcc(b'A', b'S', b'V', b'1');
pub const VLC_CODEC_ASV2: VlcFourcc = vlc_fourcc(b'A', b'S', b'V', b'2');
pub const VLC_CODEC_FFV1: VlcFourcc = vlc_fourcc(b'F', b'F', b'V', b'1');
pub const VLC_CODEC_VCR1: VlcFourcc = vlc_fourcc(b'V', b'C', b'R', b'1');
pub const VLC_CODEC_CLJR: VlcFourcc = vlc_fourcc(b'C', b'L', b'J', b'R');
pub const VLC_CODEC_RPZA: VlcFourcc = vlc_fourcc(b'r', b'p', b'z', b'a');
pub const VLC_CODEC_SMC: VlcFourcc = vlc_fourcc(b's', b'm', b'c', b' ');
pub const VLC_CODEC_CINEPAK: VlcFourcc = vlc_fourcc(b'C', b'V', b'I', b'D');
pub const VLC_CODEC_TSCC: VlcFourcc = vlc_fourcc(b'T', b'S', b'C', b'C');
pub const VLC_CODEC_CSCD: VlcFourcc = vlc_fourcc(b'C', b'S', b'C', b'D');
pub const VLC_CODEC_ZMBV: VlcFourcc = vlc_fourcc(b'Z', b'M', b'B', b'V');
pub const VLC_CODEC_VMNC: VlcFourcc = vlc_fourcc(b'V', b'M', b'n', b'c');
pub const VLC_CODEC_FMVC: VlcFourcc = vlc_fourcc(b'F', b'M', b'V', b'C');
pub const VLC_CODEC_FRAPS: VlcFourcc = vlc_fourcc(b'F', b'P', b'S', b'1');
pub const VLC_CODEC_TRUEMOTION1: VlcFourcc = vlc_fourcc(b'D', b'U', b'C', b'K');
pub const VLC_CODEC_TRUEMOTION2: VlcFourcc = vlc_fourcc(b'T', b'M', b'2', b'0');
pub const VLC_CODEC_QTRLE: VlcFourcc = vlc_fourcc(b'r', b'l', b'e', b' ');
pub const VLC_CODEC_QDRAW: VlcFourcc = vlc_fourcc(b'q', b'd', b'r', b'w');
pub const VLC_CODEC_QOI: VlcFourcc = vlc_fourcc(b'q', b'o', b'i', b'f');
pub const VLC_CODEC_QPEG: VlcFourcc = vlc_fourcc(b'Q', b'P', b'E', b'G');
pub const VLC_CODEC_ULTI: VlcFourcc = vlc_fourcc(b'U', b'L', b'T', b'I');
pub const VLC_CODEC_VIXL: VlcFourcc = vlc_fourcc(b'V', b'I', b'X', b'L');
pub const VLC_CODEC_LOCO: VlcFourcc = vlc_fourcc(b'L', b'O', b'C', b'O');
pub const VLC_CODEC_WNV1: VlcFourcc = vlc_fourcc(b'W', b'N', b'V', b'1');
pub const VLC_CODEC_AASC: VlcFourcc = vlc_fourcc(b'A', b'A', b'S', b'C');
pub const VLC_CODEC_INDEO2: VlcFourcc = vlc_fourcc(b'I', b'V', b'2', b'0');
pub const VLC_CODEC_INDEO3: VlcFourcc = vlc_fourcc(b'I', b'V', b'3', b'1');
pub const VLC_CODEC_INDEO4: VlcFourcc = vlc_fourcc(b'I', b'V', b'4', b'1');
pub const VLC_CODEC_INDEO5: VlcFourcc = vlc_fourcc(b'I', b'V', b'5', b'0');
pub const VLC_CODEC_FLASHSV: VlcFourcc = vlc_fourcc(b'F', b'S', b'V', b'1');
pub const VLC_CODEC_KMVC: VlcFourcc = vlc_fourcc(b'K', b'M', b'V', b'C');
pub const VLC_CODEC_SMACKVIDEO: VlcFourcc = vlc_fourcc(b'S', b'M', b'K', b'2');
pub const VLC_CODEC_DNXHD: VlcFourcc = vlc_fourcc(b'A', b'V', b'd', b'n');
pub const VLC_CODEC_8BPS: VlcFourcc = vlc_fourcc(b'8', b'B', b'P', b'S');
pub const VLC_CODEC_MIMIC: VlcFourcc = vlc_fourcc(b'M', b'L', b'2', b'O');
pub const VLC_CODEC_INTERPLAY: VlcFourcc = vlc_fourcc(b'i', b'm', b'v', b'e');
pub const VLC_CODEC_IDCIN: VlcFourcc = vlc_fourcc(b'I', b'D', b'C', b'I');
pub const VLC_CODEC_4XM: VlcFourcc = vlc_fourcc(b'4', b'X', b'M', b'V');
pub const VLC_CODEC_ROQ: VlcFourcc = vlc_fourcc(b'R', b'o', b'Q', b'v');
pub const VLC_CODEC_MDEC: VlcFourcc = vlc_fourcc(b'M', b'D', b'E', b'C');
pub const VLC_CODEC_VMDVIDEO: VlcFourcc = vlc_fourcc(b'V', b'M', b'D', b'V');
pub const VLC_CODEC_CDG: VlcFourcc = vlc_fourcc(b'C', b'D', b'G', b' ');
pub const VLC_CODEC_FRWU: VlcFourcc = vlc_fourcc(b'F', b'R', b'W', b'U');
pub const VLC_CODEC_AMV: VlcFourcc = vlc_fourcc(b'A', b'M', b'V', b' ');
pub const VLC_CODEC_VP4: VlcFourcc = vlc_fourcc(b'V', b'P', b'4', b'0');
pub const VLC_CODEC_VP7: VlcFourcc = vlc_fourcc(b'V', b'P', b'7', b'0');
pub const VLC_CODEC_VP8: VlcFourcc = vlc_fourcc(b'V', b'P', b'8', b'0');
pub const VLC_CODEC_VP8ALPHA_ES: VlcFourcc = vlc_fourcc(b'V', b'P', b'8', b'a');
pub const VLC_CODEC_VP9: VlcFourcc = vlc_fourcc(b'V', b'P', b'9', b'0');
pub const VLC_CODEC_VP9ALPHA_ES: VlcFourcc = vlc_fourcc(b'V', b'P', b'9', b'a');
pub const VLC_CODEC_VP10: VlcFourcc = vlc_fourcc(b'V', b'P', b':', b'0');
pub const VLC_CODEC_AV1: VlcFourcc = vlc_fourcc(b'a', b'v', b'0', b'1');
pub const VLC_CODEC_JPEG2000: VlcFourcc = vlc_fourcc(b'J', b'P', b'2', b'K');
pub const VLC_CODEC_LAGARITH: VlcFourcc = vlc_fourcc(b'L', b'A', b'G', b'S');
pub const VLC_CODEC_FLASHSV2: VlcFourcc = vlc_fourcc(b'F', b'S', b'V', b'2');
pub const VLC_CODEC_PRORES: VlcFourcc = vlc_fourcc(b'a', b'p', b'c', b'n');
pub const VLC_CODEC_MXPEG: VlcFourcc = vlc_fourcc(b'M', b'X', b'P', b'G');
pub const VLC_CODEC_CDXL: VlcFourcc = vlc_fourcc(b'C', b'D', b'X', b'L');
pub const VLC_CODEC_BMVVIDEO: VlcFourcc = vlc_fourcc(b'B', b'M', b'V', b'V');
pub const VLC_CODEC_UTVIDEO: VlcFourcc = vlc_fourcc(b'U', b'L', b'R', b'A');
pub const VLC_CODEC_VBLE: VlcFourcc = vlc_fourcc(b'V', b'B', b'L', b'E');
pub const VLC_CODEC_DXTORY: VlcFourcc = vlc_fourcc(b'x', b't', b'o', b'r');
pub const VLC_CODEC_MSS1: VlcFourcc = vlc_fourcc(b'M', b'S', b'S', b'1');
pub const VLC_CODEC_MSS2: VlcFourcc = vlc_fourcc(b'M', b'S', b'S', b'2');
pub const VLC_CODEC_MSA1: VlcFourcc = vlc_fourcc(b'M', b'S', b'A', b'1');
pub const VLC_CODEC_TSC2: VlcFourcc = vlc_fourcc(b'T', b'S', b'C', b'2');
pub const VLC_CODEC_MTS2: VlcFourcc = vlc_fourcc(b'M', b'T', b'S', b'2');
pub const VLC_CODEC_HEVC: VlcFourcc = vlc_fourcc(b'h', b'e', b'v', b'c');
pub const VLC_CODEC_ICOD: VlcFourcc = vlc_fourcc(b'i', b'c', b'o', b'd');
pub const VLC_CODEC_G2M2: VlcFourcc = vlc_fourcc(b'G', b'2', b'M', b'2');
pub const VLC_CODEC_G2M3: VlcFourcc = vlc_fourcc(b'G', b'2', b'M', b'3');
pub const VLC_CODEC_G2M4: VlcFourcc = vlc_fourcc(b'G', b'2', b'M', b'4');
pub const VLC_CODEC_BINKVIDEO: VlcFourcc = vlc_fourcc(b'B', b'I', b'K', b'f');
pub const VLC_CODEC_BINKAUDIO_DCT: VlcFourcc = vlc_fourcc(b'B', b'A', b'U', b'1');
pub const VLC_CODEC_BINKAUDIO_RDFT: VlcFourcc = vlc_fourcc(b'B', b'A', b'U', b'2');
pub const VLC_CODEC_XAN_WC4: VlcFourcc = vlc_fourcc(b'X', b'x', b'a', b'n');
pub const VLC_CODEC_LCL_MSZH: VlcFourcc = vlc_fourcc(b'M', b'S', b'Z', b'H');
pub const VLC_CODEC_LCL_ZLIB: VlcFourcc = vlc_fourcc(b'Z', b'L', b'I', b'B');
pub const VLC_CODEC_THP: VlcFourcc = vlc_fourcc(b'T', b'H', b'P', b'0');
pub const VLC_CODEC_ESCAPE124: VlcFourcc = vlc_fourcc(b'E', b'1', b'2', b'4');
pub const VLC_CODEC_KGV1: VlcFourcc = vlc_fourcc(b'K', b'G', b'V', b'1');
pub const VLC_CODEC_CLLC: VlcFourcc = vlc_fourcc(b'C', b'L', b'L', b'C');
pub const VLC_CODEC_AURA: VlcFourcc = vlc_fourcc(b'A', b'U', b'R', b'A');
pub const VLC_CODEC_FIC: VlcFourcc = vlc_fourcc(b'F', b'I', b'C', b'V');
pub const VLC_CODEC_TMV: VlcFourcc = vlc_fourcc(b'T', b'M', b'A', b'V');
pub const VLC_CODEC_XAN_WC3: VlcFourcc = vlc_fourcc(b'X', b'A', b'N', b'3');
pub const VLC_CODEC_WS_VQA: VlcFourcc = vlc_fourcc(b'W', b'V', b'Q', b'A');
pub const VLC_CODEC_MMVIDEO: VlcFourcc = vlc_fourcc(b'M', b'M', b'V', b'I');
pub const VLC_CODEC_AVS: VlcFourcc = vlc_fourcc(b'A', b'V', b'S', b'V');
pub const VLC_CODEC_DSICINVIDEO: VlcFourcc = vlc_fourcc(b'D', b'C', b'I', b'V');
pub const VLC_CODEC_TIERTEXSEQVIDEO: VlcFourcc = vlc_fourcc(b'T', b'S', b'E', b'Q');
pub const VLC_CODEC_DXA: VlcFourcc = vlc_fourcc(b'D', b'E', b'X', b'A');
pub const VLC_CODEC_C93: VlcFourcc = vlc_fourcc(b'I', b'C', b'9', b'3');
pub const VLC_CODEC_BETHSOFTVID: VlcFourcc = vlc_fourcc(b'B', b'V', b'I', b'D');
pub const VLC_CODEC_VB: VlcFourcc = vlc_fourcc(b'V', b'B', b'V', b'1');
pub const VLC_CODEC_RL2: VlcFourcc = vlc_fourcc(b'R', b'L', b'V', b'2');
pub const VLC_CODEC_BFI: VlcFourcc = vlc_fourcc(b'B', b'F', b'&', b'I');
pub const VLC_CODEC_CMV: VlcFourcc = vlc_fourcc(b'E', b'C', b'M', b'V');
pub const VLC_CODEC_MOTIONPIXELS: VlcFourcc = vlc_fourcc(b'M', b'P', b'I', b'X');
pub const VLC_CODEC_TGV: VlcFourcc = vlc_fourcc(b'T', b'G', b'V', b'V');
pub const VLC_CODEC_TGQ: VlcFourcc = vlc_fourcc(b'T', b'G', b'Q', b'V');
pub const VLC_CODEC_TQI: VlcFourcc = vlc_fourcc(b'T', b'Q', b'I', b'V');
pub const VLC_CODEC_MAD: VlcFourcc = vlc_fourcc(b'M', b'A', b'D', b'V');
pub const VLC_CODEC_ANM: VlcFourcc = vlc_fourcc(b'A', b'N', b'I', b'M');
pub const VLC_CODEC_YOP: VlcFourcc = vlc_fourcc(b'Y', b'O', b'P', b'V');
pub const VLC_CODEC_JV: VlcFourcc = vlc_fourcc(b'J', b'V', b'0', b'0');
pub const VLC_CODEC_DFA: VlcFourcc = vlc_fourcc(b'D', b'F', b'I', b'A');
pub const VLC_CODEC_HNM4_VIDEO: VlcFourcc = vlc_fourcc(b'H', b'N', b'M', b'4');
pub const VLC_CODEC_TDSC: VlcFourcc = vlc_fourcc(b'T', b'D', b'S', b'C');
pub const VLC_CODEC_HQX: VlcFourcc = vlc_fourcc(b'C', b'H', b'Q', b'X');
pub const VLC_CODEC_HQ_HQA: VlcFourcc = vlc_fourcc(b'C', b'U', b'V', b'C');
pub const VLC_CODEC_HAP: VlcFourcc = vlc_fourcc(b'H', b'A', b'P', b'1');
pub const VLC_CODEC_DXV: VlcFourcc = vlc_fourcc(b'D', b'X', b'D', b'3');
pub const VLC_CODEC_CINEFORM: VlcFourcc = vlc_fourcc(b'C', b'F', b'H', b'D');
pub const VLC_CODEC_SPEEDHQ: VlcFourcc = vlc_fourcc(b'S', b'H', b'Q', b'2');
pub const VLC_CODEC_PIXLET: VlcFourcc = vlc_fourcc(b'p', b'x', b'l', b't');
pub const VLC_CODEC_MAGICYUV: VlcFourcc = vlc_fourcc(b'M', b'8', b'Y', b'0');
pub const VLC_CODEC_IMM4: VlcFourcc = vlc_fourcc(b'I', b'M', b'M', b'4');
pub const VLC_CODEC_IMM5: VlcFourcc = vlc_fourcc(b'I', b'M', b'M', b'5');
pub const VLC_CODEC_AGM: VlcFourcc = vlc_fourcc(b'A', b'G', b'M', b'0');
pub const VLC_CODEC_NOTCHLC: VlcFourcc = vlc_fourcc(b'n', b'c', b'l', b'c');
pub const VLC_CODEC_RTP_VIDEO_RAW: VlcFourcc = vlc_fourcc(b'R', b'T', b'P', b'V');
pub const VLC_CODEC_APV: VlcFourcc = vlc_fourcc(b'a', b'p', b'v', b'1');

// ============================================================================
// Chromas — Planar YUV
// ============================================================================

/// Planar YUV 4:1:0 Y:U:V
pub const VLC_CODEC_I410: VlcFourcc = vlc_fourcc(b'I', b'4', b'1', b'0');
/// Planar YUV 4:1:1 Y:U:V
pub const VLC_CODEC_I411: VlcFourcc = vlc_fourcc(b'I', b'4', b'1', b'1');

/// Planar YUV 4:2:0 Y:V:U
pub const VLC_CODEC_YV12: VlcFourcc = vlc_fourcc(b'Y', b'V', b'1', b'2');
/// Planar YUV 4:2:0 Y:U:V 8-bit
pub const VLC_CODEC_I420: VlcFourcc = vlc_fourcc(b'I', b'4', b'2', b'0');
/// Planar YUV 4:2:0 Y:U:V 9-bit stored on 16 bits LSB
pub const VLC_CODEC_I420_9L: VlcFourcc = vlc_fourcc(b'I', b'0', b'9', b'L');
pub const VLC_CODEC_I420_9B: VlcFourcc = vlc_fourcc(b'I', b'0', b'9', b'B');
/// Planar YUV 4:2:0 Y:U:V 10-bit stored on 16 bits LSB
pub const VLC_CODEC_I420_10L: VlcFourcc = vlc_fourcc(b'I', b'0', b'A', b'L');
pub const VLC_CODEC_I420_10B: VlcFourcc = vlc_fourcc(b'I', b'0', b'A', b'B');
/// Planar YUV 4:2:0 Y:U:V 12-bit stored on 16 bits LSB
pub const VLC_CODEC_I420_12L: VlcFourcc = vlc_fourcc(b'I', b'0', b'C', b'L');
pub const VLC_CODEC_I420_12B: VlcFourcc = vlc_fourcc(b'I', b'0', b'C', b'B');
/// Planar YUV 4:2:0 Y:U:V 16-bit stored on 16 bits
pub const VLC_CODEC_I420_16L: VlcFourcc = vlc_fourcc(b'I', b'0', b'F', b'L');
pub const VLC_CODEC_I420_16B: VlcFourcc = vlc_fourcc(b'I', b'0', b'F', b'B');

/// Planar YUV 4:2:2 Y:U:V 8-bit
pub const VLC_CODEC_I422: VlcFourcc = vlc_fourcc(b'I', b'4', b'2', b'2');
/// Planar YUV 4:2:2 Y:U:V 9-bit stored on 16 bits LSB
pub const VLC_CODEC_I422_9L: VlcFourcc = vlc_fourcc(b'I', b'2', b'9', b'L');
pub const VLC_CODEC_I422_9B: VlcFourcc = vlc_fourcc(b'I', b'2', b'9', b'B');
/// Planar YUV 4:2:2 Y:U:V 10-bit stored on 16 bits LSB
pub const VLC_CODEC_I422_10L: VlcFourcc = vlc_fourcc(b'I', b'2', b'A', b'L');
pub const VLC_CODEC_I422_10B: VlcFourcc = vlc_fourcc(b'I', b'2', b'A', b'B');
/// Planar YUV 4:2:2 Y:U:V 12-bit stored on 16 bits LSB
pub const VLC_CODEC_I422_12L: VlcFourcc = vlc_fourcc(b'I', b'2', b'C', b'L');
pub const VLC_CODEC_I422_12B: VlcFourcc = vlc_fourcc(b'I', b'2', b'C', b'B');
/// Planar YUV 4:2:2 Y:U:V 16-bit stored on 16 bits
pub const VLC_CODEC_I422_16L: VlcFourcc = vlc_fourcc(b'I', b'2', b'F', b'L');
pub const VLC_CODEC_I422_16B: VlcFourcc = vlc_fourcc(b'I', b'2', b'F', b'B');

/// Planar YUV 4:4:0 Y:U:V
pub const VLC_CODEC_I440: VlcFourcc = vlc_fourcc(b'I', b'4', b'4', b'0');
/// Planar YUV 4:4:4 Y:U:V 8-bit
pub const VLC_CODEC_I444: VlcFourcc = vlc_fourcc(b'I', b'4', b'4', b'4');
/// Planar YUV 4:4:4 Y:U:V 9-bit stored on 16 bits LSB
pub const VLC_CODEC_I444_9L: VlcFourcc = vlc_fourcc(b'I', b'4', b'9', b'L');
pub const VLC_CODEC_I444_9B: VlcFourcc = vlc_fourcc(b'I', b'4', b'9', b'B');
/// Planar YUV 4:4:4 Y:U:V 10-bit stored on 16 bits LSB
pub const VLC_CODEC_I444_10L: VlcFourcc = vlc_fourcc(b'I', b'4', b'A', b'L');
pub const VLC_CODEC_I444_10B: VlcFourcc = vlc_fourcc(b'I', b'4', b'A', b'B');
/// Planar YUV 4:4:4 Y:U:V 12-bit stored on 16 bits LSB
pub const VLC_CODEC_I444_12L: VlcFourcc = vlc_fourcc(b'I', b'4', b'C', b'L');
pub const VLC_CODEC_I444_12B: VlcFourcc = vlc_fourcc(b'I', b'4', b'C', b'B');
/// Planar YUV 4:4:4 Y:U:V 16-bit
pub const VLC_CODEC_I444_16L: VlcFourcc = vlc_fourcc(b'I', b'4', b'F', b'L');
pub const VLC_CODEC_I444_16B: VlcFourcc = vlc_fourcc(b'I', b'4', b'F', b'B');

/// Palettized YUV with palette 8-bit Y:U:V:A in memory order
pub const VLC_CODEC_YUVP: VlcFourcc = vlc_fourcc(b'Y', b'U', b'V', b'P');

/// Planar YUV 4:4:4 Y:U:V:A
pub const VLC_CODEC_YUVA: VlcFourcc = vlc_fourcc(b'Y', b'U', b'V', b'A');
/// Planar YUV 4:2:2 Y:U:V:A
pub const VLC_CODEC_YUV422A: VlcFourcc = vlc_fourcc(b'I', b'4', b'2', b'A');
/// Planar YUV 4:2:0 Y:U:V:A
pub const VLC_CODEC_YUV420A: VlcFourcc = vlc_fourcc(b'I', b'4', b'0', b'A');

/// Planar Y:U:V:A 4:4:4 10-bit
pub const VLC_CODEC_YUVA_444_10L: VlcFourcc = vlc_fourcc(b'Y', b'A', b'0', b'L');
pub const VLC_CODEC_YUVA_444_10B: VlcFourcc = vlc_fourcc(b'Y', b'A', b'0', b'B');

/// Planar Y:U:V:A 4:4:4 12-bit
pub const VLC_CODEC_YUVA_444_12L: VlcFourcc = vlc_fourcc(b'Y', b'A', b'2', b'L');
pub const VLC_CODEC_YUVA_444_12B: VlcFourcc = vlc_fourcc(b'Y', b'A', b'2', b'B');

// ============================================================================
// Chromas — Semi-planar Y/UV
// ============================================================================

/// 2 planes Y/UV 4:2:0
pub const VLC_CODEC_NV12: VlcFourcc = vlc_fourcc(b'N', b'V', b'1', b'2');
/// 2 planes Y/VU 4:2:0
pub const VLC_CODEC_NV21: VlcFourcc = vlc_fourcc(b'N', b'V', b'2', b'1');
/// 2 planes Y/UV 4:2:2
pub const VLC_CODEC_NV16: VlcFourcc = vlc_fourcc(b'N', b'V', b'1', b'6');
/// 2 planes Y/VU 4:2:2
pub const VLC_CODEC_NV61: VlcFourcc = vlc_fourcc(b'N', b'V', b'6', b'1');
/// 2 planes Y/UV 4:4:4
pub const VLC_CODEC_NV24: VlcFourcc = vlc_fourcc(b'N', b'V', b'2', b'4');
/// 2 planes Y/VU 4:4:4
pub const VLC_CODEC_NV42: VlcFourcc = vlc_fourcc(b'N', b'V', b'4', b'2');
/// 2 planes Y/UV 4:2:0 10-bit MSB, little endian
pub const VLC_CODEC_P010: VlcFourcc = vlc_fourcc(b'P', b'0', b'1', b'0');
/// 2 planes Y/UV 4:2:0 12-bit MSB, little endian
pub const VLC_CODEC_P012: VlcFourcc = vlc_fourcc(b'P', b'0', b'1', b'2');
/// 2 planes Y/UV 4:2:0 16-bit, little endian
pub const VLC_CODEC_P016: VlcFourcc = vlc_fourcc(b'P', b'0', b'1', b'6');
/// 2 planes Y/UV 4:2:2 10-bit MSB, little endian
pub const VLC_CODEC_P210: VlcFourcc = vlc_fourcc(b'P', b'2', b'1', b'0');
/// 2 planes Y/UV 4:4:4 10-bit MSB, little endian
pub const VLC_CODEC_P410: VlcFourcc = vlc_fourcc(b'P', b'4', b'1', b'0');

// ============================================================================
// Chromas — Packed YUV
// ============================================================================

/// Packed YUV 4:2:0, U:V:Y
pub const VLC_CODEC_YUV4: VlcFourcc = vlc_fourcc(b'y', b'u', b'v', b'4');
/// Packed YUV 4:2:2, U:Y:V:Y
pub const VLC_CODEC_UYVY: VlcFourcc = vlc_fourcc(b'U', b'Y', b'V', b'Y');
/// Packed YUV 4:2:2, V:Y:U:Y
pub const VLC_CODEC_VYUY: VlcFourcc = vlc_fourcc(b'V', b'Y', b'U', b'Y');
/// Packed YUV 4:2:2, Y:U:Y:V
pub const VLC_CODEC_YUYV: VlcFourcc = vlc_fourcc(b'Y', b'U', b'Y', b'2');
/// Packed YUV 4:2:2, Y:U:Y:V, signed
pub const VLC_CODEC_YUV2: VlcFourcc = vlc_fourcc(b'y', b'u', b'v', b'2');
/// Packed YUV 4:2:2, Y:V:Y:U
pub const VLC_CODEC_YVYU: VlcFourcc = vlc_fourcc(b'Y', b'V', b'Y', b'U');
/// Packed YUV 2:1:1, Y:U:Y:V
pub const VLC_CODEC_Y211: VlcFourcc = vlc_fourcc(b'Y', b'2', b'1', b'1');
/// Packed YUV 4:2:2, U:Y:V:Y, reverted
pub const VLC_CODEC_CYUV: VlcFourcc = vlc_fourcc(b'c', b'y', b'u', b'v');
/// Packed YUV 4:2:2 10-bit U10:Y10:V10:Y10:X2 (12 on 4*32bits)
pub const VLC_CODEC_V210: VlcFourcc = vlc_fourcc(b'v', b'2', b'1', b'0');
/// Packed YUV 4:4:4
pub const VLC_CODEC_V308: VlcFourcc = vlc_fourcc(b'v', b'3', b'0', b'8');
/// Packed YUVA 4:4:4:4
pub const VLC_CODEC_V408: VlcFourcc = vlc_fourcc(b'v', b'4', b'0', b'8');
/// Packed YUV 4:4:4 10-bit X2:U10:Y10:V10:Y10
pub const VLC_CODEC_V410: VlcFourcc = vlc_fourcc(b'v', b'4', b'1', b'0');
/// I420 packed for RTP (RFC 4175)
pub const VLC_CODEC_R420: VlcFourcc = vlc_fourcc(b'r', b'4', b'2', b'0');
/// Packed YUV 4:2:2 10-bit V10:U10:Y10:A2
pub const VLC_CODEC_Y210: VlcFourcc = vlc_fourcc(b'Y', b'2', b'1', b'0');
/// Packed YUV 4:2:2 12-bit V12:U12:Y12:A2
pub const VLC_CODEC_Y212: VlcFourcc = vlc_fourcc(b'Y', b'2', b'1', b'2');
/// Packed YUV 4:4:4 10-bit V10:U10:Y10:A2
pub const VLC_CODEC_Y410: VlcFourcc = vlc_fourcc(b'Y', b'4', b'1', b'0');
/// Packed YUV 4:4:4 12-bit V12:U12:Y12:A2
pub const VLC_CODEC_Y412: VlcFourcc = vlc_fourcc(b'Y', b'4', b'1', b'2');
/// Packed YUV 4:4:4 V:U:Y:A
pub const VLC_CODEC_VUYA: VlcFourcc = vlc_fourcc(b'V', b'U', b'Y', b'A');
/// Packed YUV 4:4:4 V:U:Y:X, alpha channel undefined
pub const VLC_CODEC_VUYX: VlcFourcc = vlc_fourcc(b'V', b'U', b'Y', b'X');

// ============================================================================
// Chromas — RGB / RGBA
// ============================================================================

/// Palettized 8-bit RGB with palette element 8-bit R:G:B:A in memory order
pub const VLC_CODEC_RGBP: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'P');

/// 32-bit RGB, in memory address order: "XRGB" ignoring the x component
pub const VLC_CODEC_XRGB: VlcFourcc = vlc_fourcc(b'R', b'V', b'3', b'2');
/// 32-bit RGB, in memory address order: "RGBX" ignoring the x component
pub const VLC_CODEC_RGBX: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'X');
/// 32-bit BGR, in memory address order: "BGRX" ignoring the x component
pub const VLC_CODEC_BGRX: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'X');
/// 32-bit BGR, in memory address order: "XBGR" ignoring the x component
pub const VLC_CODEC_XBGR: VlcFourcc = vlc_fourcc(b'X', b'B', b'G', b'R');

/// 24-bit RGB, in memory address order: "RGB"
pub const VLC_CODEC_RGB24: VlcFourcc = vlc_fourcc(b'R', b'V', b'2', b'4');
/// 24-bit BGR, in memory address order: "BGR"
pub const VLC_CODEC_BGR24: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'3');

/// 16-bit RGB Big-Endian: "R5G6B5"
pub const VLC_CODEC_RGB565BE: VlcFourcc = vlc_fourcc(b'R', b'B', b'1', b'6');
/// 16-bit RGB Little-Endian: "g3B5 R5G3"
pub const VLC_CODEC_RGB565LE: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'6');
/// 16-bit BGR Big-Endian: "B5G6R5"
pub const VLC_CODEC_BGR565BE: VlcFourcc = vlc_fourcc(b'B', b'B', b'1', b'6');
/// 16-bit BGR Little-Endian: "g3R5 B5G3"
pub const VLC_CODEC_BGR565LE: VlcFourcc = vlc_fourcc(b'B', b'L', b'1', b'6');

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565BE;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565BE;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565LE;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565LE;

/// 15-bit RGB Big-Endian: "0R5G5B5"
pub const VLC_CODEC_RGB555BE: VlcFourcc = vlc_fourcc(b'R', b'B', b'1', b'5');
/// 15-bit RGB Little-Endian: "g3B5 0R5G2"
pub const VLC_CODEC_RGB555LE: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'5');
/// 15-bit BGR Big-Endian: "0B5G5R5"
pub const VLC_CODEC_BGR555BE: VlcFourcc = vlc_fourcc(b'B', b'B', b'1', b'5');
/// 15-bit BGR Little-Endian: "g3R5 0B5G2"
pub const VLC_CODEC_BGR555LE: VlcFourcc = vlc_fourcc(b'B', b'L', b'1', b'5');

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555BE;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555BE;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555LE;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555LE;

/// 8-bit RGB "R3G3B2"
pub const VLC_CODEC_RGB332: VlcFourcc = vlc_fourcc(b'R', b'3', b'3', b'2');
/// 8-bit RGB "R2G3B3"
pub const VLC_CODEC_RGB233: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'8');
/// 8-bit BGR "B2G3R3"
pub const VLC_CODEC_BGR233: VlcFourcc = vlc_fourcc(b'B', b'2', b'3', b'3');

/// 32-bit RGBA, in memory address order: "RGBA"
pub const VLC_CODEC_RGBA: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'A');
/// 32-bit ARGB, in memory address order: "ARGB"
pub const VLC_CODEC_ARGB: VlcFourcc = vlc_fourcc(b'A', b'R', b'G', b'B');
/// 32-bit BGRA, in memory address order: "BGRA"
pub const VLC_CODEC_BGRA: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'A');
/// 32-bit ABGR, in memory address order: "ABGR"
pub const VLC_CODEC_ABGR: VlcFourcc = vlc_fourcc(b'A', b'B', b'G', b'R');
/// 32-bit Little-Endian RGBA with 10-bit colors "A2B6 b4G4 g6R2 r8"
pub const VLC_CODEC_RGBA10LE: VlcFourcc = vlc_fourcc(b'R', b'G', b'A', b'0');
/// 64-bit RGBA
pub const VLC_CODEC_RGBA64: VlcFourcc = vlc_fourcc(b'R', b'G', b'A', b'4');

/// Planar GBR 4:4:4 8-bit and high-bit-depth variants
pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = vlc_fourcc(b'G', b'B', b'R', b'8');
pub const VLC_CODEC_GBR_PLANAR_9B: VlcFourcc = vlc_fourcc(b'G', b'B', b'9', b'B');
pub const VLC_CODEC_GBR_PLANAR_9L: VlcFourcc = vlc_fourcc(b'G', b'B', b'9', b'L');
pub const VLC_CODEC_GBR_PLANAR_10B: VlcFourcc = vlc_fourcc(b'G', b'B', b'A', b'B');
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = vlc_fourcc(b'G', b'B', b'A', b'L');
pub const VLC_CODEC_GBR_PLANAR_12B: VlcFourcc = vlc_fourcc(b'G', b'B', b'B', b'B');
pub const VLC_CODEC_GBR_PLANAR_12L: VlcFourcc = vlc_fourcc(b'G', b'B', b'B', b'L');
pub const VLC_CODEC_GBR_PLANAR_14B: VlcFourcc = vlc_fourcc(b'G', b'B', b'D', b'B');
pub const VLC_CODEC_GBR_PLANAR_14L: VlcFourcc = vlc_fourcc(b'G', b'B', b'D', b'L');
pub const VLC_CODEC_GBR_PLANAR_16L: VlcFourcc = vlc_fourcc(b'G', b'B', b'F', b'L');
pub const VLC_CODEC_GBR_PLANAR_16B: VlcFourcc = vlc_fourcc(b'G', b'B', b'F', b'B');
pub const VLC_CODEC_GBRA_PLANAR: VlcFourcc = vlc_fourcc(b'G', b'B', b'0', b'8');
pub const VLC_CODEC_GBRA_PLANAR_10B: VlcFourcc = vlc_fourcc(b'G', b'B', b'0', b'B');
pub const VLC_CODEC_GBRA_PLANAR_10L: VlcFourcc = vlc_fourcc(b'G', b'B', b'0', b'L');
pub const VLC_CODEC_GBRA_PLANAR_12B: VlcFourcc = vlc_fourcc(b'G', b'B', b'C', b'B');
pub const VLC_CODEC_GBRA_PLANAR_12L: VlcFourcc = vlc_fourcc(b'G', b'B', b'C', b'L');
pub const VLC_CODEC_GBRA_PLANAR_16L: VlcFourcc = vlc_fourcc(b'G', b'B', b'E', b'L');
pub const VLC_CODEC_GBRA_PLANAR_16B: VlcFourcc = vlc_fourcc(b'G', b'B', b'E', b'B');

// ============================================================================
// Chromas — Grey
// ============================================================================

/// 8-bit grey
pub const VLC_CODEC_GREY: VlcFourcc = vlc_fourcc(b'G', b'R', b'E', b'Y');
/// 10-bit grey
pub const VLC_CODEC_GREY_10L: VlcFourcc = vlc_fourcc(b'G', b'0', b'F', b'L');
pub const VLC_CODEC_GREY_10B: VlcFourcc = vlc_fourcc(b'G', b'0', b'F', b'B');
/// 12-bit grey
pub const VLC_CODEC_GREY_12L: VlcFourcc = vlc_fourcc(b'G', b'2', b'F', b'L');
pub const VLC_CODEC_GREY_12B: VlcFourcc = vlc_fourcc(b'G', b'2', b'F', b'B');
/// 16-bit grey
pub const VLC_CODEC_GREY_16L: VlcFourcc = vlc_fourcc(b'G', b'R', b'F', b'L');
pub const VLC_CODEC_GREY_16B: VlcFourcc = vlc_fourcc(b'G', b'R', b'F', b'B');

// ============================================================================
// Hardware / Opaque Surface Chromas
// ============================================================================

/// VDPAU video surface YCbCr
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = vlc_fourcc(b'V', b'D', b'V', b'Y');
/// VDPAU output surface RGBA
pub const VLC_CODEC_VDPAU_OUTPUT: VlcFourcc = vlc_fourcc(b'V', b'D', b'O', b'R');

/// VAAPI opaque surface
pub const VLC_CODEC_VAAPI_420: VlcFourcc = vlc_fourcc(b'V', b'A', b'O', b'P');
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'O', b'0');
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'O', b'2');
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'2', b'0');
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'2', b'2');
pub const VLC_CODEC_VAAPI_444: VlcFourcc = vlc_fourcc(b'V', b'A', b'4', b'P');
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'4', b'0');
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'4', b'2');

/// MediaCodec/IOMX opaque buffer type
pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = vlc_fourcc(b'A', b'N', b'O', b'P');

/// Broadcom MMAL opaque buffer type
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = vlc_fourcc(b'M', b'M', b'A', b'L');

/// DXVA2 opaque video surface for use with D3D9
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = vlc_fourcc(b'D', b'X', b'A', b'9');
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = vlc_fourcc(b'D', b'X', b'A', b'0');

/// D3D11VA opaque video surface for use with D3D11
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = vlc_fourcc(b'D', b'X', b'1', b'1');
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = vlc_fourcc(b'D', b'X', b'1', b'0');
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = vlc_fourcc(b'D', b'X', b'R', b'G');
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = vlc_fourcc(b'D', b'A', b'G', b'R');
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = vlc_fourcc(b'D', b'A', b'1', b'1');

/// NVDEC opaque video format for use with the NVDec API
pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = vlc_fourcc(b'N', b'V', b'D', b'8');
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = vlc_fourcc(b'N', b'V', b'D', b'0');
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = vlc_fourcc(b'N', b'V', b'D', b'6');
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = vlc_fourcc(b'N', b'V', b'4', b'8');
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = vlc_fourcc(b'N', b'V', b'4', b'6');

/// CVPixelBuffer opaque buffer type
pub const VLC_CODEC_CVPX_NV12: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'N');
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'Y');
pub const VLC_CODEC_CVPX_I420: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'I');
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'B');
pub const VLC_CODEC_CVPX_P010: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'P');
pub const VLC_CODEC_CVPX_NV16: VlcFourcc = vlc_fourcc(b'C', b'V', b'1', b'6');
pub const VLC_CODEC_CVPX_NV24: VlcFourcc = vlc_fourcc(b'C', b'V', b'2', b'4');
pub const VLC_CODEC_CVPX_P210: VlcFourcc = vlc_fourcc(b'C', b'V', b'2', b'P');
pub const VLC_CODEC_CVPX_P410: VlcFourcc = vlc_fourcc(b'C', b'V', b'4', b'P');

/// GStreamer Memory opaque buffer type
pub const VLC_CODEC_GST_MEM_OPAQUE: VlcFourcc = vlc_fourcc(b'G', b'S', b'T', b'M');

// ============================================================================
// Image codecs (video)
// ============================================================================

pub const VLC_CODEC_PNG: VlcFourcc = vlc_fourcc(b'p', b'n', b'g', b' ');
pub const VLC_CODEC_PPM: VlcFourcc = vlc_fourcc(b'p', b'p', b'm', b' ');
pub const VLC_CODEC_PGM: VlcFourcc = vlc_fourcc(b'p', b'g', b'm', b' ');
pub const VLC_CODEC_PGMYUV: VlcFourcc = vlc_fourcc(b'p', b'g', b'm', b'y');
pub const VLC_CODEC_PAM: VlcFourcc = vlc_fourcc(b'p', b'a', b'm', b' ');
pub const VLC_CODEC_JPEG: VlcFourcc = vlc_fourcc(b'j', b'p', b'e', b'g');
pub const VLC_CODEC_BPG: VlcFourcc = vlc_fourcc(b'B', b'P', b'G', 0xFB);
pub const VLC_CODEC_JPEGLS: VlcFourcc = vlc_fourcc(b'M', b'J', b'L', b'S');
pub const VLC_CODEC_BMP: VlcFourcc = vlc_fourcc(b'b', b'm', b'p', b' ');
pub const VLC_CODEC_FARBFELD: VlcFourcc = vlc_fourcc(b'f', b'a', b'r', b'b');
pub const VLC_CODEC_TIFF: VlcFourcc = vlc_fourcc(b't', b'i', b'f', b'f');
pub const VLC_CODEC_GIF: VlcFourcc = vlc_fourcc(b'g', b'i', b'f', b' ');
pub const VLC_CODEC_TARGA: VlcFourcc = vlc_fourcc(b't', b'g', b'a', b' ');
pub const VLC_CODEC_SVG: VlcFourcc = vlc_fourcc(b's', b'v', b'g', b' ');
pub const VLC_CODEC_SGI: VlcFourcc = vlc_fourcc(b's', b'g', b'i', b' ');
pub const VLC_CODEC_PNM: VlcFourcc = vlc_fourcc(b'p', b'n', b'm', b' ');
pub const VLC_CODEC_PCX: VlcFourcc = vlc_fourcc(b'p', b'c', b'x', b' ');
pub const VLC_CODEC_XWD: VlcFourcc = vlc_fourcc(b'X', b'W', b'D', b' ');
pub const VLC_CODEC_TXD: VlcFourcc = vlc_fourcc(b'T', b'X', b'D', b' ');
pub const VLC_CODEC_WEBP: VlcFourcc = vlc_fourcc(b'W', b'E', b'B', b'P');

// ============================================================================
// Audio codecs
// ============================================================================

pub const VLC_CODEC_MPGA: VlcFourcc = vlc_fourcc(b'm', b'p', b'g', b'a');
pub const VLC_CODEC_MP4A: VlcFourcc = vlc_fourcc(b'm', b'p', b'4', b'a');
pub const VLC_CODEC_MPEGH: VlcFourcc = vlc_fourcc(b'M', b'H', b'A', b'S');
pub const VLC_CODEC_ALS: VlcFourcc = vlc_fourcc(b'a', b'l', b's', b' ');
pub const VLC_CODEC_A52: VlcFourcc = vlc_fourcc(b'a', b'5', b'2', b' ');
pub const VLC_CODEC_EAC3: VlcFourcc = vlc_fourcc(b'e', b'a', b'c', b'3');
pub const VLC_CODEC_AC4: VlcFourcc = vlc_fourcc(b'a', b'c', b'-', b'4');
pub const VLC_CODEC_DTS: VlcFourcc = vlc_fourcc(b'd', b't', b's', b' ');
/// Only used by outputs and filters
pub const VLC_CODEC_DTSHD: VlcFourcc = vlc_fourcc(b'd', b't', b's', b'h');
pub const VLC_CODEC_WMA1: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'1');
pub const VLC_CODEC_WMA2: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'2');
pub const VLC_CODEC_WMAP: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'P');
pub const VLC_CODEC_WMAL: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'L');
pub const VLC_CODEC_WMAS: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'S');
pub const VLC_CODEC_FLAC: VlcFourcc = vlc_fourcc(b'f', b'l', b'a', b'c');
pub const VLC_CODEC_MLP: VlcFourcc = vlc_fourcc(b'm', b'l', b'p', b' ');
pub const VLC_CODEC_TRUEHD: VlcFourcc = vlc_fourcc(b'm', b'l', b'p', b'a');
pub const VLC_CODEC_DVAUDIO: VlcFourcc = vlc_fourcc(b'd', b'v', b'a', b'u');
pub const VLC_CODEC_SPEEX: VlcFourcc = vlc_fourcc(b's', b'p', b'x', b' ');
pub const VLC_CODEC_CODEC2: VlcFourcc = vlc_fourcc(b'C', b'0', b'D', b'E');
pub const VLC_CODEC_OPUS: VlcFourcc = vlc_fourcc(b'O', b'p', b'u', b's');
pub const VLC_CODEC_VORBIS: VlcFourcc = vlc_fourcc(b'v', b'o', b'r', b'b');
pub const VLC_CODEC_MACE3: VlcFourcc = vlc_fourcc(b'M', b'A', b'C', b'3');
pub const VLC_CODEC_MACE6: VlcFourcc = vlc_fourcc(b'M', b'A', b'C', b'6');
pub const VLC_CODEC_MUSEPACK7: VlcFourcc = vlc_fourcc(b'M', b'P', b'C', b' ');
pub const VLC_CODEC_MUSEPACK8: VlcFourcc = vlc_fourcc(b'M', b'P', b'C', b'K');
pub const VLC_CODEC_RA_144: VlcFourcc = vlc_fourcc(b'1', b'4', b'_', b'4');
pub const VLC_CODEC_RA_288: VlcFourcc = vlc_fourcc(b'2', b'8', b'_', b'8');
pub const VLC_CODEC_INTERPLAY_DPCM: VlcFourcc = vlc_fourcc(b'i', b'd', b'p', b'c');
pub const VLC_CODEC_ROQ_DPCM: VlcFourcc = vlc_fourcc(b'R', b'o', b'Q', b'a');
pub const VLC_CODEC_DSICINAUDIO: VlcFourcc = vlc_fourcc(b'D', b'C', b'I', b'A');
pub const VLC_CODEC_ADPCM_4XM: VlcFourcc = vlc_fourcc(b'4', b'x', b'm', b'a');
pub const VLC_CODEC_ADPCM_EA: VlcFourcc = vlc_fourcc(b'A', b'D', b'E', b'A');
pub const VLC_CODEC_ADPCM_XA: VlcFourcc = vlc_fourcc(b'x', b'a', b' ', b' ');
pub const VLC_CODEC_ADPCM_ADX: VlcFourcc = vlc_fourcc(b'a', b'd', b'x', b' ');
pub const VLC_CODEC_ADPCM_IMA_WS: VlcFourcc = vlc_fourcc(b'A', b'I', b'W', b'S');
pub const VLC_CODEC_ADPCM_G722: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', b'2');
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', b'6');
pub const VLC_CODEC_ADPCM_G726_LE: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', b's');
pub const VLC_CODEC_ADPCM_SWF: VlcFourcc = vlc_fourcc(b'S', b'W', b'F', b'a');
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x02);
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x11);
pub const VLC_CODEC_ADPCM_IMA_AMV: VlcFourcc = vlc_fourcc(b'i', b'm', b'a', b'v');
pub const VLC_CODEC_ADPCM_IMA_QT: VlcFourcc = vlc_fourcc(b'i', b'm', b'a', b'4');
pub const VLC_CODEC_ADPCM_YAMAHA: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x20);
pub const VLC_CODEC_ADPCM_DK3: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x62);
pub const VLC_CODEC_ADPCM_DK4: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x61);
pub const VLC_CODEC_ADPCM_CREATIVE: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC0);
pub const VLC_CODEC_ADPCM_SBPRO_2: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC2);
pub const VLC_CODEC_ADPCM_SBPRO_3: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC3);
pub const VLC_CODEC_ADPCM_SBPRO_4: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC4);
pub const VLC_CODEC_ADPCM_THP: VlcFourcc = vlc_fourcc(b'T', b'H', b'P', b'A');
pub const VLC_CODEC_ADPCM_XA_EA: VlcFourcc = vlc_fourcc(b'X', b'A', b'J', 0);
pub const VLC_CODEC_G723_1: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', 0x31);
pub const VLC_CODEC_G729: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', b'9');
pub const VLC_CODEC_VMDAUDIO: VlcFourcc = vlc_fourcc(b'v', b'm', b'd', b'a');
pub const VLC_CODEC_AMR_NB: VlcFourcc = vlc_fourcc(b's', b'a', b'm', b'r');
pub const VLC_CODEC_AMR_WB: VlcFourcc = vlc_fourcc(b's', b'a', b'w', b'b');
pub const VLC_CODEC_ALAC: VlcFourcc = vlc_fourcc(b'a', b'l', b'a', b'c');
pub const VLC_CODEC_QDM2: VlcFourcc = vlc_fourcc(b'Q', b'D', b'M', b'2');
pub const VLC_CODEC_QDMC: VlcFourcc = vlc_fourcc(b'Q', b'D', b'M', b'C');
pub const VLC_CODEC_QOA: VlcFourcc = vlc_fourcc(b'q', b'o', b'a', b'f');
pub const VLC_CODEC_COOK: VlcFourcc = vlc_fourcc(b'c', b'o', b'o', b'k');
pub const VLC_CODEC_SIPR: VlcFourcc = vlc_fourcc(b's', b'i', b'p', b'r');
pub const VLC_CODEC_TTA: VlcFourcc = vlc_fourcc(b'T', b'T', b'A', b'1');
pub const VLC_CODEC_SHORTEN: VlcFourcc = vlc_fourcc(b's', b'h', b'n', b' ');
pub const VLC_CODEC_WAVPACK: VlcFourcc = vlc_fourcc(b'W', b'V', b'P', b'K');
pub const VLC_CODEC_GSM: VlcFourcc = vlc_fourcc(b'g', b's', b'm', b' ');
pub const VLC_CODEC_GSM_MS: VlcFourcc = vlc_fourcc(b'a', b'g', b's', b'm');
pub const VLC_CODEC_ATRAC1: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'1');
pub const VLC_CODEC_ATRAC3: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'c');
pub const VLC_CODEC_ATRAC3P: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'p');
pub const VLC_CODEC_ATRAC3AL: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'l');
pub const VLC_CODEC_ATRAC3PAL: VlcFourcc = vlc_fourcc(b'a', b't', b'p', b'l');
pub const VLC_CODEC_ATRAC9: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'9');
pub const VLC_CODEC_IMC: VlcFourcc = vlc_fourcc(0x1, 0x4, 0x0, 0x0);
pub const VLC_CODEC_TRUESPEECH: VlcFourcc = vlc_fourcc(0x22, 0x0, 0x0, 0x0);
pub const VLC_CODEC_NELLYMOSER: VlcFourcc = vlc_fourcc(b'N', b'E', b'L', b'L');
pub const VLC_CODEC_APE: VlcFourcc = vlc_fourcc(b'A', b'P', b'E', b' ');
pub const VLC_CODEC_QCELP: VlcFourcc = vlc_fourcc(b'Q', b'c', b'l', b'p');
pub const VLC_CODEC_302M: VlcFourcc = vlc_fourcc(b'3', b'0', b'2', b'm');
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = vlc_fourcc(b'l', b'p', b'c', b'm');
pub const VLC_CODEC_DVDA_LPCM: VlcFourcc = vlc_fourcc(b'a', b'p', b'c', b'm');
pub const VLC_CODEC_BD_LPCM: VlcFourcc = vlc_fourcc(b'b', b'p', b'c', b'm');
pub const VLC_CODEC_WIDI_LPCM: VlcFourcc = vlc_fourcc(b'w', b'p', b'c', b'm');
pub const VLC_CODEC_SDDS: VlcFourcc = vlc_fourcc(b's', b'd', b'd', b's');
pub const VLC_CODEC_MIDI: VlcFourcc = vlc_fourcc(b'M', b'I', b'D', b'I');
pub const VLC_CODEC_RALF: VlcFourcc = vlc_fourcc(b'R', b'A', b'L', b'F');

pub const VLC_CODEC_S8: VlcFourcc = vlc_fourcc(b's', b'8', b' ', b' ');
pub const VLC_CODEC_U8: VlcFourcc = vlc_fourcc(b'u', b'8', b' ', b' ');
pub const VLC_CODEC_S16L: VlcFourcc = vlc_fourcc(b's', b'1', b'6', b'l');
pub const VLC_CODEC_S16L_PLANAR: VlcFourcc = vlc_fourcc(b's', b'1', b'l', b'p');
pub const VLC_CODEC_S16B: VlcFourcc = vlc_fourcc(b's', b'1', b'6', b'b');
pub const VLC_CODEC_U16L: VlcFourcc = vlc_fourcc(b'u', b'1', b'6', b'l');
pub const VLC_CODEC_U16B: VlcFourcc = vlc_fourcc(b'u', b'1', b'6', b'b');
pub const VLC_CODEC_S20B: VlcFourcc = vlc_fourcc(b's', b'2', b'0', b'b');
pub const VLC_CODEC_S24L: VlcFourcc = vlc_fourcc(b's', b'2', b'4', b'l');
pub const VLC_CODEC_S24B: VlcFourcc = vlc_fourcc(b's', b'2', b'4', b'b');
pub const VLC_CODEC_U24L: VlcFourcc = vlc_fourcc(b'u', b'2', b'4', b'l');
pub const VLC_CODEC_U24B: VlcFourcc = vlc_fourcc(b'u', b'2', b'4', b'b');
pub const VLC_CODEC_S24L32: VlcFourcc = vlc_fourcc(b's', b'2', b'4', b'4');
pub const VLC_CODEC_S24B32: VlcFourcc = vlc_fourcc(b'S', b'2', b'4', b'4');
pub const VLC_CODEC_S32L: VlcFourcc = vlc_fourcc(b's', b'3', b'2', b'l');
pub const VLC_CODEC_S32B: VlcFourcc = vlc_fourcc(b's', b'3', b'2', b'b');
pub const VLC_CODEC_U32L: VlcFourcc = vlc_fourcc(b'u', b'3', b'2', b'l');
pub const VLC_CODEC_U32B: VlcFourcc = vlc_fourcc(b'u', b'3', b'2', b'b');
pub const VLC_CODEC_F32L: VlcFourcc = vlc_fourcc(b'f', b'3', b'2', b'l');
pub const VLC_CODEC_F32B: VlcFourcc = vlc_fourcc(b'f', b'3', b'2', b'b');
pub const VLC_CODEC_F64L: VlcFourcc = vlc_fourcc(b'f', b'6', b'4', b'l');
pub const VLC_CODEC_F64B: VlcFourcc = vlc_fourcc(b'f', b'6', b'4', b'b');

pub const VLC_CODEC_ALAW: VlcFourcc = vlc_fourcc(b'a', b'l', b'a', b'w');
pub const VLC_CODEC_MULAW: VlcFourcc = vlc_fourcc(b'm', b'l', b'a', b'w');
pub const VLC_CODEC_DAT12: VlcFourcc = vlc_fourcc(b'L', b'P', b'1', b'2');
pub const VLC_CODEC_S24DAUD: VlcFourcc = vlc_fourcc(b'd', b'a', b'u', b'd');
pub const VLC_CODEC_TWINVQ: VlcFourcc = vlc_fourcc(b'T', b'W', b'I', b'N');
pub const VLC_CODEC_BMVAUDIO: VlcFourcc = vlc_fourcc(b'B', b'M', b'V', b'A');
pub const VLC_CODEC_ULEAD_DV_AUDIO_NTSC: VlcFourcc = vlc_fourcc(b'm', b's', 0x02, 0x15);
pub const VLC_CODEC_ULEAD_DV_AUDIO_PAL: VlcFourcc = vlc_fourcc(b'm', b's', 0x02, 0x16);
pub const VLC_CODEC_INDEO_AUDIO: VlcFourcc = vlc_fourcc(b'm', b's', 0x04, 0x02);
pub const VLC_CODEC_METASOUND: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x75);
pub const VLC_CODEC_ON2AVC: VlcFourcc = vlc_fourcc(b'm', b's', 0x05, 0x00);
pub const VLC_CODEC_TAK: VlcFourcc = vlc_fourcc(b't', b'a', b'k', b' ');
pub const VLC_CODEC_SMACKAUDIO: VlcFourcc = vlc_fourcc(b'S', b'M', b'K', b'A');
pub const VLC_CODEC_ADPCM_IMA_EA_SEAD: VlcFourcc = vlc_fourcc(b'S', b'E', b'A', b'D');
pub const VLC_CODEC_ADPCM_EA_R1: VlcFourcc = vlc_fourcc(b'E', b'A', b'R', b'1');
pub const VLC_CODEC_ADPCM_EA_R3: VlcFourcc = vlc_fourcc(b'E', b'A', b'R', b'3');
pub const VLC_CODEC_ADPCM_IMA_APC: VlcFourcc = vlc_fourcc(b'A', b'I', b'P', b'C');
pub const VLC_CODEC_DSD_LSBF: VlcFourcc = vlc_fourcc(b'D', b'S', b'D', b'l');
pub const VLC_CODEC_DSD_LSBF_PLANAR: VlcFourcc = vlc_fourcc(b'D', b'S', b'F', b'l');
pub const VLC_CODEC_DSD_MSBF: VlcFourcc = vlc_fourcc(b'D', b'S', b'D', b' ');
pub const VLC_CODEC_DSD_MSBF_PLANAR: VlcFourcc = vlc_fourcc(b'D', b'S', b'F', b'm');
pub const VLC_CODEC_DFPWM: VlcFourcc = vlc_fourcc(b'D', b'F', b'P', b'W');

// ============================================================================
// Subtitle codecs
// ============================================================================

pub const VLC_CODEC_SPU: VlcFourcc = vlc_fourcc(b's', b'p', b'u', b' ');
pub const VLC_CODEC_DVBS: VlcFourcc = vlc_fourcc(b'd', b'v', b'b', b's');
pub const VLC_CODEC_SUBT: VlcFourcc = vlc_fourcc(b's', b'u', b'b', b't');
pub const VLC_CODEC_XSUB: VlcFourcc = vlc_fourcc(b'X', b'S', b'U', b'B');
pub const VLC_CODEC_SSA: VlcFourcc = vlc_fourcc(b's', b's', b'a', b' ');
pub const VLC_CODEC_TEXT: VlcFourcc = vlc_fourcc(b'T', b'E', b'X', b'T');
pub const VLC_CODEC_TELETEXT: VlcFourcc = vlc_fourcc(b't', b'e', b'l', b'x');
pub const VLC_CODEC_KATE: VlcFourcc = vlc_fourcc(b'k', b'a', b't', b'e');
pub const VLC_CODEC_CMML: VlcFourcc = vlc_fourcc(b'c', b'm', b'm', b'l');
pub const VLC_CODEC_ITU_T140: VlcFourcc = vlc_fourcc(b't', b'1', b'4', b'0');
pub const VLC_CODEC_USF: VlcFourcc = vlc_fourcc(b'u', b's', b'f', b' ');
pub const VLC_CODEC_OGT: VlcFourcc = vlc_fourcc(b'o', b'g', b't', b' ');
pub const VLC_CODEC_CVD: VlcFourcc = vlc_fourcc(b'c', b'v', b'd', b' ');
pub const VLC_CODEC_QTXT: VlcFourcc = vlc_fourcc(b'q', b't', b'x', b't');
pub const VLC_CODEC_TX3G: VlcFourcc = vlc_fourcc(b't', b'x', b'3', b'g');
pub const VLC_CODEC_ARIB_A: VlcFourcc = vlc_fourcc(b'a', b'r', b'b', b'a');
pub const VLC_CODEC_ARIB_C: VlcFourcc = vlc_fourcc(b'a', b'r', b'b', b'c');
/// Blu-ray Presentation Graphics
pub const VLC_CODEC_BD_PG: VlcFourcc = vlc_fourcc(b'b', b'd', b'p', b'g');
pub const VLC_CODEC_BD_TEXT: VlcFourcc = vlc_fourcc(b'b', b'd', b't', b'x');
/// EBU STL (TECH. 3264-E)
pub const VLC_CODEC_EBU_STL: VlcFourcc = vlc_fourcc(b'S', b'T', b'L', b' ');
pub const VLC_CODEC_SCTE_18: VlcFourcc = vlc_fourcc(b'S', b'C', b'1', b'8');
pub const VLC_CODEC_SCTE_27: VlcFourcc = vlc_fourcc(b'S', b'C', b'2', b'7');
/// EIA/CEA-608/708
pub const VLC_CODEC_CEA608: VlcFourcc = vlc_fourcc(b'c', b'6', b'0', b'8');
pub const VLC_CODEC_CEA708: VlcFourcc = vlc_fourcc(b'c', b'7', b'0', b'8');
pub const VLC_CODEC_TTML: VlcFourcc = vlc_fourcc(b's', b't', b'p', b'p');
/// Special for EN.303.560
pub const VLC_CODEC_TTML_TS: VlcFourcc = vlc_fourcc(b's', b't', b'p', b'P');
pub const VLC_CODEC_WEBVTT: VlcFourcc = vlc_fourcc(b'w', b'v', b't', b't');

/// XYZ colorspace 12 bits packed in 16 bits, organisation `|XXX0|YYY0|ZZZ0|`
pub const VLC_CODEC_XYZ_12L: VlcFourcc = vlc_fourcc(b'X', b'Y', b'c', b'L');
pub const VLC_CODEC_XYZ_12B: VlcFourcc = vlc_fourcc(b'X', b'Y', b'c', b'B');

// ============================================================================
// Special endian-dependent audio values (`N` = Native, `I` = Inverted)
// ============================================================================

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16I: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U16I: VlcFourcc = VLC_CODEC_U16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24I: VlcFourcc = VLC_CODEC_S24L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U24I: VlcFourcc = VLC_CODEC_U24L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32I: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U32I: VlcFourcc = VLC_CODEC_U32L;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16I: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U16I: VlcFourcc = VLC_CODEC_U16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S24I: VlcFourcc = VLC_CODEC_S24B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U24I: VlcFourcc = VLC_CODEC_U24B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32I: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U32I: VlcFourcc = VLC_CODEC_U32B;

// ============================================================================
// Non-official codecs used to force a profile in an encoder
// ============================================================================

/// MPEG-1 video
pub const VLC_CODEC_MP1V: VlcFourcc = vlc_fourcc(b'm', b'p', b'1', b'v');
/// MPEG-2 video
pub const VLC_CODEC_MP2V: VlcFourcc = vlc_fourcc(b'm', b'p', b'2', b'v');
/// MPEG-I/II layer 2 audio
pub const VLC_CODEC_MP2: VlcFourcc = vlc_fourcc(b'm', b'p', b'2', b' ');
/// MPEG-I/II layer 3 audio
pub const VLC_CODEC_MP3: VlcFourcc = vlc_fourcc(b'm', b'p', b'3', b' ');

// ============================================================================
// Chroma Subtype & Description Types
// ============================================================================

/// Chroma subtype (`enum vlc_chroma_subtype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcChromaSubtype {
    #[default]
    Other,
    Yuv444,
    Yuv440,
    Yuv422,
    Yuv420,
    Yuv411,
    Yuv410,
    Yuv211,
    Rgb,
    Grey,
}

impl VlcChromaSubtype {
    /// Returns `true` if the chroma subtype is a YUV family.
    pub const fn is_yuv(self) -> bool {
        matches!(
            self,
            Self::Yuv444
                | Self::Yuv440
                | Self::Yuv422
                | Self::Yuv420
                | Self::Yuv410
                | Self::Yuv411
                | Self::Yuv211
        )
    }
}

/// Plane width/height scaling factors within [`VlcChromaDescription`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcChromaPlane {
    pub w: VlcRational,
    pub h: VlcRational,
}

impl VlcChromaPlane {
    pub const fn new(w_num: u32, w_den: u32, h_num: u32, h_den: u32) -> Self {
        Self {
            w: VlcRational::new(w_num, w_den),
            h: VlcRational::new(h_num, h_den),
        }
    }
}

/// Chroma related information (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: VlcChromaSubtype,
    pub plane_count: u32,
    pub p: [VlcChromaPlane; 4],
    /// Number of bytes per pixel for a plane.
    pub pixel_size: u32,
    /// Number of bits actually used per pixel for a plane.
    pub pixel_bits: u32,
    /// Average number of bits used by one color component.
    pub color_bits: f32,
}

impl VlcChromaDescription {
    /// Returns `true` if this chroma description is YUV (`vlc_chroma_description_IsYUV`).
    pub const fn is_yuv(&self) -> bool {
        self.subtype.is_yuv()
    }
}

/// Returns `true` if the chroma description is YUV (`vlc_chroma_description_IsYUV`).
pub const fn vlc_chroma_description_is_yuv(desc: &VlcChromaDescription) -> bool {
    desc.is_yuv()
}

/// Returns `true` if the given fourcc is YUV and `false` otherwise (`vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv(fcc: VlcFourcc) -> bool {
    vlc_fourcc_get_chroma_description(fcc).is_some_and(VlcChromaDescription::is_yuv)
}

/// Gets the average usable bits per pixel for a chroma (`vlc_fourcc_GetChromaBPP`).
///
/// Returns `0` for opaque, compressed, or unknown `VlcFourcc` values.
pub fn vlc_fourcc_get_chroma_bpp(fourcc: VlcFourcc) -> u32 {
    let Some(desc) = vlc_fourcc_get_chroma_description(fourcc) else {
        return 0;
    };
    if desc.plane_count == 0 {
        return 0;
    }

    let mut bpp: u32 = 0;
    let count = (desc.plane_count as usize).min(desc.p.len());
    for plane in &desc.p[..count] {
        let den = plane.h.den.saturating_mul(plane.w.den);
        if den == 0 {
            continue;
        }
        bpp += 2 * desc.pixel_bits * plane.h.num * plane.w.num / den;
    }
    bpp / 2
}

// ============================================================================
// Chroma Description Table (mirrored from upstream `src/misc/fourcc.c`)
// ============================================================================

const ZERO_PLANE: VlcChromaPlane = VlcChromaPlane::new(0, 1, 0, 1);

const fn planar(
    fcc: VlcFourcc,
    subtype: VlcChromaSubtype,
    plane_count: u32,
    w_den: u32,
    h_den: u32,
    bits: u32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc,
        subtype,
        plane_count,
        p: [
            VlcChromaPlane::new(1, 1, 1, 1),
            VlcChromaPlane::new(1, w_den, 1, h_den),
            VlcChromaPlane::new(1, w_den, 1, h_den),
            VlcChromaPlane::new(1, 1, 1, 1),
        ],
        pixel_size: bits.div_ceil(8),
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn semiplanar(
    fcc: VlcFourcc,
    subtype: VlcChromaSubtype,
    w_den: u32,
    h_den: u32,
    bits: u32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc,
        subtype,
        plane_count: 2,
        p: [
            VlcChromaPlane::new(1, 1, 1, 1),
            VlcChromaPlane::new(2, w_den, 1, h_den),
            ZERO_PLANE,
            ZERO_PLANE,
        ],
        pixel_size: bits.div_ceil(8),
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn packed_fmt(
    fcc: VlcFourcc,
    subtype: VlcChromaSubtype,
    pixel_size: u32,
    pixel_bits: u32,
    color_bits: f32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc,
        subtype,
        plane_count: 1,
        p: [
            VlcChromaPlane::new(1, 1, 1, 1),
            ZERO_PLANE,
            ZERO_PLANE,
            ZERO_PLANE,
        ],
        pixel_size,
        pixel_bits,
        color_bits,
    }
}

const fn gpu_fmt(
    fcc: VlcFourcc,
    subtype: VlcChromaSubtype,
    color_bits: f32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc,
        subtype,
        plane_count: 0,
        p: [
            VlcChromaPlane::new(1, 1, 1, 1),
            ZERO_PLANE,
            ZERO_PLANE,
            ZERO_PLANE,
        ],
        pixel_size: 0,
        pixel_bits: 0,
        color_bits,
    }
}

const CHROMA_DESCRIPTIONS: &[VlcChromaDescription] = &[
    planar(VLC_CODEC_I411, VlcChromaSubtype::Yuv411, 3, 4, 1, 8),
    planar(VLC_CODEC_I410, VlcChromaSubtype::Yuv411, 3, 4, 4, 8),
    planar(VLC_CODEC_I420, VlcChromaSubtype::Yuv420, 3, 2, 2, 8),
    planar(VLC_CODEC_YV12, VlcChromaSubtype::Yuv420, 3, 2, 2, 8),
    semiplanar(VLC_CODEC_NV12, VlcChromaSubtype::Yuv420, 2, 2, 8),
    semiplanar(VLC_CODEC_NV21, VlcChromaSubtype::Yuv420, 2, 2, 8),
    planar(VLC_CODEC_I422, VlcChromaSubtype::Yuv422, 3, 2, 1, 8),
    semiplanar(VLC_CODEC_NV16, VlcChromaSubtype::Yuv422, 2, 1, 8),
    semiplanar(VLC_CODEC_NV61, VlcChromaSubtype::Yuv422, 2, 1, 8),
    planar(VLC_CODEC_I440, VlcChromaSubtype::Yuv440, 3, 1, 2, 8),
    planar(VLC_CODEC_I444, VlcChromaSubtype::Yuv444, 3, 1, 1, 8),
    semiplanar(VLC_CODEC_NV24, VlcChromaSubtype::Yuv444, 1, 1, 8),
    semiplanar(VLC_CODEC_NV42, VlcChromaSubtype::Yuv444, 1, 1, 8),
    planar(VLC_CODEC_YUVA, VlcChromaSubtype::Yuv444, 4, 1, 1, 8),
    planar(VLC_CODEC_YUV420A, VlcChromaSubtype::Yuv420, 4, 2, 2, 8),
    planar(VLC_CODEC_YUV422A, VlcChromaSubtype::Yuv422, 4, 2, 1, 8),
    planar(VLC_CODEC_GBR_PLANAR, VlcChromaSubtype::Rgb, 3, 1, 1, 8),
    planar(VLC_CODEC_GBR_PLANAR_9L, VlcChromaSubtype::Rgb, 3, 1, 1, 9),
    planar(VLC_CODEC_GBR_PLANAR_9B, VlcChromaSubtype::Rgb, 3, 1, 1, 9),
    planar(VLC_CODEC_GBR_PLANAR_10L, VlcChromaSubtype::Rgb, 3, 1, 1, 10),
    planar(VLC_CODEC_GBR_PLANAR_10B, VlcChromaSubtype::Rgb, 3, 1, 1, 10),
    planar(VLC_CODEC_GBR_PLANAR_12L, VlcChromaSubtype::Rgb, 3, 1, 1, 12),
    planar(VLC_CODEC_GBR_PLANAR_12B, VlcChromaSubtype::Rgb, 3, 1, 1, 12),
    planar(VLC_CODEC_GBR_PLANAR_14L, VlcChromaSubtype::Rgb, 3, 1, 1, 14),
    planar(VLC_CODEC_GBR_PLANAR_14B, VlcChromaSubtype::Rgb, 3, 1, 1, 14),
    planar(VLC_CODEC_GBR_PLANAR_16L, VlcChromaSubtype::Rgb, 3, 1, 1, 16),
    planar(VLC_CODEC_GBR_PLANAR_16B, VlcChromaSubtype::Rgb, 3, 1, 1, 16),
    planar(VLC_CODEC_GBRA_PLANAR, VlcChromaSubtype::Rgb, 4, 1, 1, 8),
    planar(VLC_CODEC_GBRA_PLANAR_10L, VlcChromaSubtype::Rgb, 4, 1, 1, 10),
    planar(VLC_CODEC_GBRA_PLANAR_10B, VlcChromaSubtype::Rgb, 4, 1, 1, 10),
    planar(VLC_CODEC_GBRA_PLANAR_12L, VlcChromaSubtype::Rgb, 4, 1, 1, 12),
    planar(VLC_CODEC_GBRA_PLANAR_12B, VlcChromaSubtype::Rgb, 4, 1, 1, 12),
    planar(VLC_CODEC_GBRA_PLANAR_16L, VlcChromaSubtype::Rgb, 4, 1, 1, 16),
    planar(VLC_CODEC_GBRA_PLANAR_16B, VlcChromaSubtype::Rgb, 4, 1, 1, 16),
    planar(VLC_CODEC_I420_16L, VlcChromaSubtype::Yuv420, 3, 2, 2, 16),
    planar(VLC_CODEC_I420_16B, VlcChromaSubtype::Yuv420, 3, 2, 2, 16),
    planar(VLC_CODEC_I420_12L, VlcChromaSubtype::Yuv420, 3, 2, 2, 12),
    planar(VLC_CODEC_I420_12B, VlcChromaSubtype::Yuv420, 3, 2, 2, 12),
    planar(VLC_CODEC_I420_10L, VlcChromaSubtype::Yuv420, 3, 2, 2, 10),
    planar(VLC_CODEC_I420_10B, VlcChromaSubtype::Yuv420, 3, 2, 2, 10),
    planar(VLC_CODEC_I420_9L, VlcChromaSubtype::Yuv420, 3, 2, 2, 9),
    planar(VLC_CODEC_I420_9B, VlcChromaSubtype::Yuv420, 3, 2, 2, 9),
    planar(VLC_CODEC_I422_16L, VlcChromaSubtype::Yuv422, 3, 2, 1, 16),
    planar(VLC_CODEC_I422_16B, VlcChromaSubtype::Yuv422, 3, 2, 1, 16),
    planar(VLC_CODEC_I422_12L, VlcChromaSubtype::Yuv422, 3, 2, 1, 12),
    planar(VLC_CODEC_I422_12B, VlcChromaSubtype::Yuv422, 3, 2, 1, 12),
    planar(VLC_CODEC_I422_10L, VlcChromaSubtype::Yuv422, 3, 2, 1, 10),
    planar(VLC_CODEC_I422_10B, VlcChromaSubtype::Yuv422, 3, 2, 1, 10),
    planar(VLC_CODEC_I422_9L, VlcChromaSubtype::Yuv422, 3, 2, 1, 9),
    planar(VLC_CODEC_I422_9B, VlcChromaSubtype::Yuv422, 3, 2, 1, 9),
    planar(VLC_CODEC_I444_12L, VlcChromaSubtype::Yuv444, 3, 1, 1, 12),
    planar(VLC_CODEC_I444_12B, VlcChromaSubtype::Yuv444, 3, 1, 1, 12),
    planar(VLC_CODEC_I444_10L, VlcChromaSubtype::Yuv444, 3, 1, 1, 10),
    planar(VLC_CODEC_I444_10B, VlcChromaSubtype::Yuv444, 3, 1, 1, 10),
    planar(VLC_CODEC_I444_9L, VlcChromaSubtype::Yuv444, 3, 1, 1, 9),
    planar(VLC_CODEC_I444_9B, VlcChromaSubtype::Yuv444, 3, 1, 1, 9),
    planar(VLC_CODEC_I444_16L, VlcChromaSubtype::Yuv444, 3, 1, 1, 16),
    planar(VLC_CODEC_I444_16B, VlcChromaSubtype::Yuv444, 3, 1, 1, 16),
    planar(VLC_CODEC_YUVA_444_10L, VlcChromaSubtype::Yuv444, 4, 1, 1, 10),
    planar(VLC_CODEC_YUVA_444_10B, VlcChromaSubtype::Yuv444, 4, 1, 1, 10),
    planar(VLC_CODEC_YUVA_444_12L, VlcChromaSubtype::Yuv444, 4, 1, 1, 12),
    planar(VLC_CODEC_YUVA_444_12B, VlcChromaSubtype::Yuv444, 4, 1, 1, 12),
    semiplanar(VLC_CODEC_P010, VlcChromaSubtype::Yuv420, 2, 2, 10),
    semiplanar(VLC_CODEC_P012, VlcChromaSubtype::Yuv420, 2, 2, 12),
    semiplanar(VLC_CODEC_P016, VlcChromaSubtype::Yuv420, 2, 2, 16),
    semiplanar(VLC_CODEC_P210, VlcChromaSubtype::Yuv422, 2, 1, 10),
    semiplanar(VLC_CODEC_P410, VlcChromaSubtype::Yuv444, 1, 1, 10),
    packed_fmt(VLC_CODEC_V308, VlcChromaSubtype::Yuv444, 1, 24, 8.0),
    packed_fmt(VLC_CODEC_YUYV, VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_fmt(VLC_CODEC_YVYU, VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_fmt(VLC_CODEC_UYVY, VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_fmt(VLC_CODEC_VYUY, VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_fmt(VLC_CODEC_YUV2, VlcChromaSubtype::Yuv422, 2, 16, 8.0),
    packed_fmt(VLC_CODEC_RGB233, VlcChromaSubtype::Rgb, 1, 8, 2.6),
    packed_fmt(VLC_CODEC_BGR233, VlcChromaSubtype::Rgb, 1, 8, 2.6),
    packed_fmt(VLC_CODEC_RGB332, VlcChromaSubtype::Rgb, 1, 8, 2.6),
    packed_fmt(VLC_CODEC_YUVP, VlcChromaSubtype::Other, 1, 8, 0.0),
    packed_fmt(VLC_CODEC_RGBP, VlcChromaSubtype::Other, 1, 8, 0.0),
    packed_fmt(VLC_CODEC_GREY, VlcChromaSubtype::Grey, 1, 8, 8.0),
    packed_fmt(VLC_CODEC_GREY_10L, VlcChromaSubtype::Grey, 2, 10, 10.0),
    packed_fmt(VLC_CODEC_GREY_10B, VlcChromaSubtype::Grey, 2, 10, 10.0),
    packed_fmt(VLC_CODEC_GREY_12L, VlcChromaSubtype::Grey, 2, 12, 12.0),
    packed_fmt(VLC_CODEC_GREY_12B, VlcChromaSubtype::Grey, 2, 12, 12.0),
    packed_fmt(VLC_CODEC_GREY_16L, VlcChromaSubtype::Grey, 2, 16, 16.0),
    packed_fmt(VLC_CODEC_GREY_16B, VlcChromaSubtype::Grey, 2, 16, 16.0),
    packed_fmt(VLC_CODEC_RGB555BE, VlcChromaSubtype::Rgb, 2, 15, 5.0),
    packed_fmt(VLC_CODEC_RGB555LE, VlcChromaSubtype::Rgb, 2, 15, 5.0),
    packed_fmt(VLC_CODEC_BGR555LE, VlcChromaSubtype::Rgb, 2, 15, 5.0),
    packed_fmt(VLC_CODEC_BGR555BE, VlcChromaSubtype::Rgb, 2, 15, 5.0),
    packed_fmt(VLC_CODEC_RGB565LE, VlcChromaSubtype::Rgb, 2, 16, 5.3),
    packed_fmt(VLC_CODEC_RGB565BE, VlcChromaSubtype::Rgb, 2, 16, 5.3),
    packed_fmt(VLC_CODEC_BGR565LE, VlcChromaSubtype::Rgb, 2, 16, 5.3),
    packed_fmt(VLC_CODEC_BGR565BE, VlcChromaSubtype::Rgb, 2, 16, 5.3),
    packed_fmt(VLC_CODEC_RGB24, VlcChromaSubtype::Rgb, 3, 24, 8.0),
    packed_fmt(VLC_CODEC_BGR24, VlcChromaSubtype::Rgb, 3, 24, 8.0),
    packed_fmt(VLC_CODEC_RGBX, VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed_fmt(VLC_CODEC_XRGB, VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed_fmt(VLC_CODEC_BGRX, VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed_fmt(VLC_CODEC_XBGR, VlcChromaSubtype::Rgb, 4, 24, 8.0),
    packed_fmt(VLC_CODEC_RGBA, VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed_fmt(VLC_CODEC_ARGB, VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed_fmt(VLC_CODEC_BGRA, VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed_fmt(VLC_CODEC_ABGR, VlcChromaSubtype::Rgb, 4, 32, 8.0),
    packed_fmt(VLC_CODEC_RGBA10LE, VlcChromaSubtype::Rgb, 4, 32, 10.0),
    packed_fmt(VLC_CODEC_RGBA64, VlcChromaSubtype::Rgb, 8, 64, 16.0),
    packed_fmt(VLC_CODEC_VUYA, VlcChromaSubtype::Yuv444, 4, 32, 8.0),
    packed_fmt(VLC_CODEC_VUYX, VlcChromaSubtype::Yuv444, 4, 32, 8.0),
    packed_fmt(VLC_CODEC_Y210, VlcChromaSubtype::Yuv422, 4, 32, 10.0),
    packed_fmt(VLC_CODEC_Y212, VlcChromaSubtype::Yuv422, 4, 32, 12.0),
    packed_fmt(VLC_CODEC_Y410, VlcChromaSubtype::Yuv444, 4, 32, 10.0),
    packed_fmt(VLC_CODEC_Y412, VlcChromaSubtype::Yuv444, 8, 64, 12.0),
    VlcChromaDescription {
        fcc: VLC_CODEC_Y211,
        subtype: VlcChromaSubtype::Yuv211,
        plane_count: 1,
        p: [
            VlcChromaPlane::new(1, 4, 1, 1),
            ZERO_PLANE,
            ZERO_PLANE,
            ZERO_PLANE,
        ],
        pixel_size: 4,
        pixel_bits: 32,
        color_bits: 8.0,
    },
    packed_fmt(VLC_CODEC_XYZ_12L, VlcChromaSubtype::Other, 6, 48, 12.0),
    packed_fmt(VLC_CODEC_XYZ_12B, VlcChromaSubtype::Other, 6, 48, 12.0),
    gpu_fmt(VLC_CODEC_VDPAU_VIDEO, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_VDPAU_OUTPUT, VlcChromaSubtype::Rgb, 8.0),
    gpu_fmt(VLC_CODEC_ANDROID_OPAQUE, VlcChromaSubtype::Other, 0.0),
    gpu_fmt(VLC_CODEC_MMAL_OPAQUE, VlcChromaSubtype::Other, 0.0),
    gpu_fmt(VLC_CODEC_D3D9_OPAQUE, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_D3D11_OPAQUE, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_D3D9_OPAQUE_10B, VlcChromaSubtype::Yuv420, 10.0),
    gpu_fmt(VLC_CODEC_D3D11_OPAQUE_10B, VlcChromaSubtype::Yuv420, 10.0),
    gpu_fmt(VLC_CODEC_D3D11_OPAQUE_RGBA, VlcChromaSubtype::Rgb, 8.0),
    gpu_fmt(VLC_CODEC_D3D11_OPAQUE_BGRA, VlcChromaSubtype::Rgb, 8.0),
    gpu_fmt(VLC_CODEC_D3D11_OPAQUE_ALPHA, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_NVDEC_OPAQUE_16B, VlcChromaSubtype::Yuv420, 16.0),
    gpu_fmt(VLC_CODEC_NVDEC_OPAQUE_10B, VlcChromaSubtype::Yuv420, 10.0),
    gpu_fmt(VLC_CODEC_NVDEC_OPAQUE, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_NVDEC_OPAQUE_444, VlcChromaSubtype::Yuv444, 8.0),
    gpu_fmt(VLC_CODEC_NVDEC_OPAQUE_444_16B, VlcChromaSubtype::Yuv444, 16.0),
    gpu_fmt(VLC_CODEC_CVPX_NV12, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_CVPX_UYVY, VlcChromaSubtype::Yuv422, 8.0),
    gpu_fmt(VLC_CODEC_CVPX_I420, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_CVPX_BGRA, VlcChromaSubtype::Rgb, 8.0),
    gpu_fmt(VLC_CODEC_CVPX_P010, VlcChromaSubtype::Yuv420, 10.0),
    gpu_fmt(VLC_CODEC_CVPX_NV16, VlcChromaSubtype::Yuv422, 8.0),
    gpu_fmt(VLC_CODEC_CVPX_NV24, VlcChromaSubtype::Yuv444, 8.0),
    gpu_fmt(VLC_CODEC_CVPX_P210, VlcChromaSubtype::Yuv422, 10.0),
    gpu_fmt(VLC_CODEC_CVPX_P410, VlcChromaSubtype::Yuv444, 10.0),
    gpu_fmt(VLC_CODEC_GST_MEM_OPAQUE, VlcChromaSubtype::Other, 0.0),
    gpu_fmt(VLC_CODEC_VAAPI_420, VlcChromaSubtype::Yuv420, 8.0),
    gpu_fmt(VLC_CODEC_VAAPI_420_10BPP, VlcChromaSubtype::Yuv420, 10.0),
    gpu_fmt(VLC_CODEC_VAAPI_420_12BPP, VlcChromaSubtype::Yuv420, 12.0),
    gpu_fmt(VLC_CODEC_VAAPI_422_10BPP, VlcChromaSubtype::Yuv422, 10.0),
    gpu_fmt(VLC_CODEC_VAAPI_422_12BPP, VlcChromaSubtype::Yuv422, 12.0),
    gpu_fmt(VLC_CODEC_VAAPI_444, VlcChromaSubtype::Yuv444, 8.0),
    gpu_fmt(VLC_CODEC_VAAPI_444_10BPP, VlcChromaSubtype::Yuv444, 10.0),
    gpu_fmt(VLC_CODEC_VAAPI_444_12BPP, VlcChromaSubtype::Yuv444, 12.0),
];

/// Returns a [`VlcChromaDescription`] describing the requested fourcc, or `None` if not found
/// (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<&'static VlcChromaDescription> {
    CHROMA_DESCRIPTIONS.iter().find(|d| d.fcc == fourcc)
}

// ============================================================================
// Codec Lookup, Descriptions, and Chroma Fallbacks
// ============================================================================

struct CodecEntry {
    cat: EsCategory,
    alias: VlcFourcc,
    codec: VlcFourcc,
    desc: &'static str,
}

const CODEC_TABLE: &[CodecEntry] = &[
    // Video canonicals & common aliases
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_MP1V, codec: VLC_CODEC_MP1V, desc: "MPEG-1 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'm', b'1', b'v', b' '), codec: VLC_CODEC_MP1V, desc: "MPEG-1 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'm', b'p', b'g', b'1'), codec: VLC_CODEC_MP1V, desc: "MPEG-1 Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_MPGV, codec: VLC_CODEC_MPGV, desc: "MPEG-1/2 Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_MP2V, codec: VLC_CODEC_MP2V, desc: "MPEG-2 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'm', b'p', b'e', b'g'), codec: VLC_CODEC_MP2V, desc: "MPEG-2 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'm', b'p', b'g', b'2'), codec: VLC_CODEC_MP2V, desc: "MPEG-2 Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_MP4V, codec: VLC_CODEC_MP4V, desc: "MPEG-4 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'X', b'V', b'I', b'D'), codec: VLC_CODEC_MP4V, desc: "MPEG-4 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'x', b'v', b'i', b'd'), codec: VLC_CODEC_MP4V, desc: "MPEG-4 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'D', b'X', b'5', b'0'), codec: VLC_CODEC_MP4V, desc: "MPEG-4 Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_H264, codec: VLC_CODEC_H264, desc: "H264 - MPEG-4 AVC (part 10)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'H', b'2', b'6', b'4'), codec: VLC_CODEC_H264, desc: "H264 - MPEG-4 AVC (part 10)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'a', b'v', b'c', b'1'), codec: VLC_CODEC_H264, desc: "H264 - MPEG-4 AVC (part 10)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'A', b'V', b'C', b'1'), codec: VLC_CODEC_H264, desc: "H264 - MPEG-4 AVC (part 10)" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_HEVC, codec: VLC_CODEC_HEVC, desc: "MPEG-H Part2/HEVC (H.265)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'H', b'E', b'V', b'C'), codec: VLC_CODEC_HEVC, desc: "MPEG-H Part2/HEVC (H.265)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'h', b'v', b'c', b'1'), codec: VLC_CODEC_HEVC, desc: "MPEG-H Part2/HEVC (H.265)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'h', b'e', b'v', b'1'), codec: VLC_CODEC_HEVC, desc: "MPEG-H Part2/HEVC (H.265)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'h', b'2', b'6', b'5'), codec: VLC_CODEC_HEVC, desc: "MPEG-H Part2/HEVC (H.265)" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_VVC, codec: VLC_CODEC_VVC, desc: "Versatile Video Coding (H.266)" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'v', b'v', b'c', b'1'), codec: VLC_CODEC_VVC, desc: "Versatile Video Coding (H.266)" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_H263, codec: VLC_CODEC_H263, desc: "H263" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_H261, codec: VLC_CODEC_H261, desc: "H261" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_VP8, codec: VLC_CODEC_VP8, desc: "Google VP8 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'v', b'p', b'0', b'8'), codec: VLC_CODEC_VP8, desc: "Google VP8 Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_VP9, codec: VLC_CODEC_VP9, desc: "Google VP9 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'v', b'p', b'0', b'9'), codec: VLC_CODEC_VP9, desc: "Google VP9 Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_AV1, codec: VLC_CODEC_AV1, desc: "AOMedia's AV1 Video" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'A', b'V', b'0', b'1'), codec: VLC_CODEC_AV1, desc: "AOMedia's AV1 Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_THEORA, codec: VLC_CODEC_THEORA, desc: "Xiph.org's Theora Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_VC1, codec: VLC_CODEC_VC1, desc: "Windows Media Video VC1" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_WMV1, codec: VLC_CODEC_WMV1, desc: "Windows Media Video 7" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_WMV2, codec: VLC_CODEC_WMV2, desc: "Windows Media Video 8" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_WMV3, codec: VLC_CODEC_WMV3, desc: "Windows Media Video 9" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_MJPG, codec: VLC_CODEC_MJPG, desc: "Motion JPEG Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_PRORES, codec: VLC_CODEC_PRORES, desc: "Apple ProRes" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_DNXHD, codec: VLC_CODEC_DNXHD, desc: "DNxHD" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_DV, codec: VLC_CODEC_DV, desc: "DV Video" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_FFV1, codec: VLC_CODEC_FFV1, desc: "FF video codec 1" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_PNG, codec: VLC_CODEC_PNG, desc: "PNG Image" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_JPEG, codec: VLC_CODEC_JPEG, desc: "JPEG" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_WEBP, codec: VLC_CODEC_WEBP, desc: "WebP" },
    // Video raw chromas
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_I420, codec: VLC_CODEC_I420, desc: "Planar 4:2:0 YUV" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'I', b'Y', b'U', b'V'), codec: VLC_CODEC_I420, desc: "Planar 4:2:0 YUV" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_YV12, codec: VLC_CODEC_YV12, desc: "Planar 4:2:0 YVU" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_NV12, codec: VLC_CODEC_NV12, desc: "Biplanar 4:2:0 Y/UV" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_NV21, codec: VLC_CODEC_NV21, desc: "Biplanar 4:2:0 Y/VU" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_I422, codec: VLC_CODEC_I422, desc: "Planar 4:2:2 YUV" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_I444, codec: VLC_CODEC_I444, desc: "Planar 4:4:4 YUV" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_YUYV, codec: VLC_CODEC_YUYV, desc: "Packed YUV 4:2:2, Y:U:Y:V" },
    CodecEntry { cat: EsCategory::Video, alias: vlc_fourcc(b'Y', b'U', b'Y', b'V'), codec: VLC_CODEC_YUYV, desc: "Packed YUV 4:2:2, Y:U:Y:V" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_UYVY, codec: VLC_CODEC_UYVY, desc: "Packed YUV 4:2:2, U:Y:V:Y" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_P010, codec: VLC_CODEC_P010, desc: "Biplanar 4:2:0 10-bit Y/UV" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_RGB24, codec: VLC_CODEC_RGB24, desc: "24 bits RGB" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_BGR24, codec: VLC_CODEC_BGR24, desc: "24 bits BGR" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_RGBA, codec: VLC_CODEC_RGBA, desc: "32 bits RGBA" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_BGRA, codec: VLC_CODEC_BGRA, desc: "32 bits BGRA" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_ARGB, codec: VLC_CODEC_ARGB, desc: "32 bits ARGB" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_ABGR, codec: VLC_CODEC_ABGR, desc: "32 bits ABGR" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_XRGB, codec: VLC_CODEC_XRGB, desc: "32 bits RGB" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_RGB565LE, codec: VLC_CODEC_RGB565LE, desc: "16 bits RGB" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_RGB565BE, codec: VLC_CODEC_RGB565BE, desc: "16 bits RGB BE" },
    CodecEntry { cat: EsCategory::Video, alias: VLC_CODEC_GREY, codec: VLC_CODEC_GREY, desc: "8 bits greyscale" },

    // Audio canonicals & common aliases
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_MPGA, codec: VLC_CODEC_MPGA, desc: "MPEG Audio layer 1/2" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_MP2, codec: VLC_CODEC_MP2, desc: "MPEG Audio layer 2" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_MP3, codec: VLC_CODEC_MP3, desc: "MPEG Audio layer 3" },
    CodecEntry { cat: EsCategory::Audio, alias: vlc_fourcc(b'm', b'p', b'3', b'a'), codec: VLC_CODEC_MPGA, desc: "MPEG Audio layer 1/2/3" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_MP4A, codec: VLC_CODEC_MP4A, desc: "MPEG AAC Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: vlc_fourcc(b'a', b'a', b'c', b' '), codec: VLC_CODEC_MP4A, desc: "MPEG AAC Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_A52, codec: VLC_CODEC_A52, desc: "A52 Audio (aka AC3)" },
    CodecEntry { cat: EsCategory::Audio, alias: vlc_fourcc(b'a', b'c', b'3', b' '), codec: VLC_CODEC_A52, desc: "A52 Audio (aka AC3)" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_EAC3, codec: VLC_CODEC_EAC3, desc: "A/52 B Audio (aka E-AC3)" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_AC4, codec: VLC_CODEC_AC4, desc: "AC-4 Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_DTS, codec: VLC_CODEC_DTS, desc: "DTS Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_DTSHD, codec: VLC_CODEC_DTSHD, desc: "DTS-HD Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_FLAC, codec: VLC_CODEC_FLAC, desc: "FLAC (Free Lossless Audio Codec)" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_ALAC, codec: VLC_CODEC_ALAC, desc: "Apple Lossless Audio Codec" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_OPUS, codec: VLC_CODEC_OPUS, desc: "Opus Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: vlc_fourcc(b'o', b'p', b'u', b's'), codec: VLC_CODEC_OPUS, desc: "Opus Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_VORBIS, codec: VLC_CODEC_VORBIS, desc: "Vorbis Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_SPEEX, codec: VLC_CODEC_SPEEX, desc: "Speex Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_WMA1, codec: VLC_CODEC_WMA1, desc: "Windows Media Audio 1" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_WMA2, codec: VLC_CODEC_WMA2, desc: "Windows Media Audio 2" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_WMAP, codec: VLC_CODEC_WMAP, desc: "Windows Media Audio Professional" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_WMAL, codec: VLC_CODEC_WMAL, desc: "Windows Media Audio Lossless" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_MLP, codec: VLC_CODEC_MLP, desc: "MLP/TrueHD Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_TRUEHD, codec: VLC_CODEC_TRUEHD, desc: "TrueHD Audio" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_S8, codec: VLC_CODEC_S8, desc: "PCM S8" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_U8, codec: VLC_CODEC_U8, desc: "PCM U8" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_S16L, codec: VLC_CODEC_S16L, desc: "PCM S16 LE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_S16B, codec: VLC_CODEC_S16B, desc: "PCM S16 BE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_U16L, codec: VLC_CODEC_U16L, desc: "PCM U16 LE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_U16B, codec: VLC_CODEC_U16B, desc: "PCM U16 BE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_S24L, codec: VLC_CODEC_S24L, desc: "PCM S24 LE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_S24B, codec: VLC_CODEC_S24B, desc: "PCM S24 BE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_S32L, codec: VLC_CODEC_S32L, desc: "PCM S32 LE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_S32B, codec: VLC_CODEC_S32B, desc: "PCM S32 BE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_F32L, codec: VLC_CODEC_F32L, desc: "32 bits float LE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_F32B, codec: VLC_CODEC_F32B, desc: "32 bits float BE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_F64L, codec: VLC_CODEC_F64L, desc: "64 bits float LE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_F64B, codec: VLC_CODEC_F64B, desc: "64 bits float BE" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_ALAW, codec: VLC_CODEC_ALAW, desc: "PCM A-law" },
    CodecEntry { cat: EsCategory::Audio, alias: VLC_CODEC_MULAW, codec: VLC_CODEC_MULAW, desc: "PCM mu-law" },

    // SPU / Subtitles
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_SPU, codec: VLC_CODEC_SPU, desc: "DVD Subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_DVBS, codec: VLC_CODEC_DVBS, desc: "DVB Subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_SUBT, codec: VLC_CODEC_SUBT, desc: "Text subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_SSA, codec: VLC_CODEC_SSA, desc: "SubStation Alpha subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: vlc_fourcc(b'a', b's', b's', b' '), codec: VLC_CODEC_SSA, desc: "SubStation Alpha subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_TEXT, codec: VLC_CODEC_TEXT, desc: "Plain text subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_TELETEXT, codec: VLC_CODEC_TELETEXT, desc: "Teletext" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_TX3G, codec: VLC_CODEC_TX3G, desc: "MPEG-4 Timed Text subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_BD_PG, codec: VLC_CODEC_BD_PG, desc: "BD PGS subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_CEA608, codec: VLC_CODEC_CEA608, desc: "Closed captions 608" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_CEA708, codec: VLC_CODEC_CEA708, desc: "Closed captions 708" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_TTML, codec: VLC_CODEC_TTML, desc: "TTML subtitles" },
    CodecEntry { cat: EsCategory::Spu, alias: VLC_CODEC_WEBVTT, codec: VLC_CODEC_WEBVTT, desc: "WebVTT subtitles" },
];

fn lookup_cat(cat: EsCategory, fourcc: VlcFourcc) -> Option<&'static CodecEntry> {
    match cat {
        EsCategory::Video | EsCategory::Audio | EsCategory::Spu => {
            CODEC_TABLE.iter().find(|e| e.cat == cat && e.alias == fourcc)
        }
        EsCategory::Unknown | EsCategory::Data => CODEC_TABLE
            .iter()
            .find(|e| e.cat == EsCategory::Video && e.alias == fourcc)
            .or_else(|| CODEC_TABLE.iter().find(|e| e.cat == EsCategory::Audio && e.alias == fourcc))
            .or_else(|| CODEC_TABLE.iter().find(|e| e.cat == EsCategory::Spu && e.alias == fourcc)),
    }
}

/// Returns the canonical codec associated with a fourcc within an ES category
/// (`vlc_fourcc_GetCodec`).
///
/// If not found, returns the given `fourcc`.
pub fn vlc_fourcc_get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    lookup_cat(cat, fourcc).map_or(fourcc, |e| e.codec)
}

/// Returns the codec associated with a fourcc string of up to 4 bytes
/// (`vlc_fourcc_GetCodecFromString`).
///
/// If the string is empty, longer than 4 bytes, or does not match a known codec,
/// returns `VlcFourcc(0)`.
pub fn vlc_fourcc_get_codec_from_string(cat: EsCategory, s: &str) -> VlcFourcc {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 4 {
        return VlcFourcc(0);
    }
    let fcc = vlc_fourcc(
        bytes[0],
        *bytes.get(1).unwrap_or(&b' '),
        *bytes.get(2).unwrap_or(&b' '),
        *bytes.get(3).unwrap_or(&b' '),
    );
    lookup_cat(cat, fcc).map_or(VlcFourcc(0), |e| e.codec)
}

/// Converts raw QuickTime/AVI audio fourccs (`aflt`, `araw`, `twos`, `sowt`)
/// to a canonical PCM [`VlcFourcc`] using `bits` per sample (`vlc_fourcc_GetCodecAudio`).
///
/// Returns `VlcFourcc(0)` when an incompatible `bits` value is detected.
/// Other fourccs fall back to [`vlc_fourcc_get_codec`] in [`EsCategory::Audio`].
pub fn vlc_fourcc_get_codec_audio(fourcc: VlcFourcc, bits: i32) -> VlcFourcc {
    if fourcc == vlc_fourcc(b'a', b'f', b'l', b't') {
        return match bits {
            25..=32 => VLC_CODEC_FL32,
            57..=64 => VLC_CODEC_FL64,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == vlc_fourcc(b'a', b'r', b'a', b'w') {
        return match bits {
            1..=8 => VLC_CODEC_U8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == vlc_fourcc(b't', b'w', b'o', b's') {
        return match bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16B,
            17..=24 => VLC_CODEC_S24B,
            25..=32 => VLC_CODEC_S32B,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == vlc_fourcc(b's', b'o', b'w', b't') {
        return match bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }
    vlc_fourcc_get_codec(EsCategory::Audio, fourcc)
}

/// Returns the human-readable description of `fourcc`, or `""` if unknown
/// (`vlc_fourcc_GetDescription`).
pub fn vlc_fourcc_get_description(cat: EsCategory, fourcc: VlcFourcc) -> &'static str {
    lookup_cat(cat, fourcc).map_or("", |e| e.desc)
}

const YUV_FALLBACK_ORDER: &[VlcFourcc] = &[
    VLC_CODEC_I420,
    VLC_CODEC_YV12,
    VLC_CODEC_NV12,
    VLC_CODEC_NV21,
    VLC_CODEC_I422,
    VLC_CODEC_YUYV,
    VLC_CODEC_UYVY,
    VLC_CODEC_I444,
    VLC_CODEC_P010,
    VLC_CODEC_I420_10L,
];

const RGB_FALLBACK_ORDER: &[VlcFourcc] = &[
    VLC_CODEC_RGBA,
    VLC_CODEC_BGRA,
    VLC_CODEC_ARGB,
    VLC_CODEC_ABGR,
    VLC_CODEC_RGBX,
    VLC_CODEC_BGRX,
    VLC_CODEC_XRGB,
    VLC_CODEC_XBGR,
    VLC_CODEC_RGB24,
    VLC_CODEC_BGR24,
    VLC_CODEC_RGB565,
    VLC_CODEC_RGB555,
];

fn build_fallback(fourcc: VlcFourcc, candidates: &[VlcFourcc]) -> Vec<VlcFourcc> {
    if vlc_fourcc_get_chroma_description(fourcc).is_none() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(candidates.len() + 1);
    if candidates.contains(&fourcc) {
        out.push(fourcc);
    }
    for &c in candidates {
        if c != fourcc {
            out.push(c);
        }
    }
    out
}

/// Returns a list of YUV fourccs in decreasing priority order for the given chroma
/// (`vlc_fourcc_GetYUVFallback`).
pub fn vlc_fourcc_get_yuv_fallback(fourcc: VlcFourcc) -> Vec<VlcFourcc> {
    build_fallback(fourcc, YUV_FALLBACK_ORDER)
}

/// Returns a list of RGB fourccs in decreasing priority order for the given chroma
/// (`vlc_fourcc_GetRGBFallback`).
pub fn vlc_fourcc_get_rgb_fallback(fourcc: VlcFourcc) -> Vec<VlcFourcc> {
    build_fallback(fourcc, RGB_FALLBACK_ORDER)
}

/// Returns YUV or RGB fallback fourccs in decreasing priority order depending on
/// whether `fourcc` is YUV (`vlc_fourcc_GetFallback`).
pub fn vlc_fourcc_get_fallback(fourcc: VlcFourcc) -> Vec<VlcFourcc> {
    if vlc_fourcc_is_yuv(fourcc) {
        vlc_fourcc_get_yuv_fallback(fourcc)
    } else {
        vlc_fourcc_get_rgb_fallback(fourcc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourcc_constants_and_endian_aliases() {
        assert_eq!(VLC_CODEC_H264.to_bytes(), *b"h264");
        assert_eq!(VLC_CODEC_I420.to_bytes(), *b"I420");
        assert_eq!(VLC_CODEC_UNKNOWN.to_bytes(), *b"undf");
        assert_eq!(VLC_CODEC_BPG.to_bytes(), [b'B', b'P', b'G', 0xFB]);

        #[cfg(target_endian = "little")]
        {
            assert_eq!(VLC_CODEC_S16N, VLC_CODEC_S16L);
            assert_eq!(VLC_CODEC_S16I, VLC_CODEC_S16B);
            assert_eq!(VLC_CODEC_FL32, VLC_CODEC_F32L);
            assert_eq!(VLC_CODEC_RGB565, VLC_CODEC_RGB565LE);
        }
        #[cfg(target_endian = "big")]
        {
            assert_eq!(VLC_CODEC_S16N, VLC_CODEC_S16B);
            assert_eq!(VLC_CODEC_S16I, VLC_CODEC_S16L);
            assert_eq!(VLC_CODEC_FL32, VLC_CODEC_F32B);
            assert_eq!(VLC_CODEC_RGB565, VLC_CODEC_RGB565BE);
        }
    }

    #[test]
    fn chroma_description_and_bpp() {
        let i420 = vlc_fourcc_get_chroma_description(VLC_CODEC_I420).expect("I420 desc");
        assert_eq!(i420.subtype, VlcChromaSubtype::Yuv420);
        assert_eq!(i420.plane_count, 3);
        assert!(vlc_chroma_description_is_yuv(i420));
        assert!(vlc_fourcc_is_yuv(VLC_CODEC_I420));
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_I420), 12);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_I422), 16);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_I444), 24);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_RGBA), 32);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_RGB565LE), 16);
        assert!(!vlc_fourcc_is_yuv(VLC_CODEC_RGBA));
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_D3D11_OPAQUE), 0);
        assert_eq!(vlc_fourcc_get_chroma_bpp(VLC_CODEC_H264), 0);
    }

    #[test]
    fn codec_lookup_and_audio_pcm_mapping() {
        assert_eq!(
            vlc_fourcc_get_codec(EsCategory::Video, vlc_fourcc(b'a', b'v', b'c', b'1')),
            VLC_CODEC_H264
        );
        let unknown = vlc_fourcc(b'Z', b'Z', b'Z', b'Z');
        assert_eq!(vlc_fourcc_get_codec(EsCategory::Video, unknown), unknown);

        assert_eq!(
            vlc_fourcc_get_codec_from_string(EsCategory::Video, "avc1"),
            VLC_CODEC_H264
        );
        assert_eq!(
            vlc_fourcc_get_codec_from_string(EsCategory::Spu, "ass"),
            VLC_CODEC_SSA
        );
        assert_eq!(
            vlc_fourcc_get_codec_from_string(EsCategory::Video, "too_long"),
            VlcFourcc(0)
        );
        assert_eq!(
            vlc_fourcc_get_codec_from_string(EsCategory::Video, ""),
            VlcFourcc(0)
        );

        assert_eq!(
            vlc_fourcc_get_codec_audio(vlc_fourcc(b'a', b'f', b'l', b't'), 32),
            VLC_CODEC_FL32
        );
        assert_eq!(
            vlc_fourcc_get_codec_audio(vlc_fourcc(b'a', b'f', b'l', b't'), 64),
            VLC_CODEC_FL64
        );
        assert_eq!(
            vlc_fourcc_get_codec_audio(vlc_fourcc(b'a', b'f', b'l', b't'), 16),
            VlcFourcc(0)
        );
        assert_eq!(
            vlc_fourcc_get_codec_audio(vlc_fourcc(b's', b'o', b'w', b't'), 16),
            VLC_CODEC_S16L
        );
        assert_eq!(
            vlc_fourcc_get_codec_audio(vlc_fourcc(b't', b'w', b'o', b's'), 24),
            VLC_CODEC_S24B
        );
        assert!(!vlc_fourcc_get_description(EsCategory::Audio, VLC_CODEC_OPUS).is_empty());
    }

    #[test]
    fn chroma_fallback_selection() {
        let yuv_fb = vlc_fourcc_get_fallback(VLC_CODEC_NV12);
        assert_eq!(yuv_fb.first().copied(), Some(VLC_CODEC_NV12));
        assert!(yuv_fb.contains(&VLC_CODEC_I420));

        let rgb_fb = vlc_fourcc_get_fallback(VLC_CODEC_BGRA);
        assert_eq!(rgb_fb.first().copied(), Some(VLC_CODEC_BGRA));
        assert!(rgb_fb.contains(&VLC_CODEC_RGBA));

        assert!(vlc_fourcc_get_fallback(VLC_CODEC_H264).is_empty());
    }
}
