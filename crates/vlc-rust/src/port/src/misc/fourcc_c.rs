//! Exact pure-Rust port of `videolan/vlc` `src/misc/fourcc.c`
//! (along with FourCC codec constants from `include/vlc_fourcc.h` and
//! codec/alias/description tables from `src/misc/fourcc_list.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2009-2011 Laurent Aimar, Jean-Baptiste Kempf, Rémi Denis-Courmont,
//! and VLC authors / VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later.

#![allow(non_snake_case, dead_code)]

use std::cmp::Ordering;
use std::sync::LazyLock;

use crate::prelude::*;

/// Construct a [`VlcFourcc`] from 4 bytes (`VLC_FOURCC(a, b, c, d)`).
#[inline]
pub const fn vlc_fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

/// Convert a [`VlcFourcc`] to its 4-byte array representation (`vlc_fourcc_to_char`).
#[inline]
pub const fn vlc_fourcc_to_char(fcc: VlcFourcc) -> [u8; 4] {
    fcc.to_bytes()
}

// ---------------------------------------------------------------------------
// FourCC Codec & Chroma Constants (from include/vlc_fourcc.h)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_UNKNOWN: VlcFourcc = vlc_fourcc(b'u', b'n', b'd', b'f');

// Video codecs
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

// Planar YUV chromas
pub const VLC_CODEC_I410: VlcFourcc = vlc_fourcc(b'I', b'4', b'1', b'0');
pub const VLC_CODEC_I411: VlcFourcc = vlc_fourcc(b'I', b'4', b'1', b'1');
pub const VLC_CODEC_YV12: VlcFourcc = vlc_fourcc(b'Y', b'V', b'1', b'2');
pub const VLC_CODEC_I420: VlcFourcc = vlc_fourcc(b'I', b'4', b'2', b'0');
pub const VLC_CODEC_I420_9L: VlcFourcc = vlc_fourcc(b'I', b'0', b'9', b'L');
pub const VLC_CODEC_I420_9B: VlcFourcc = vlc_fourcc(b'I', b'0', b'9', b'B');
pub const VLC_CODEC_I420_10L: VlcFourcc = vlc_fourcc(b'I', b'0', b'A', b'L');
pub const VLC_CODEC_I420_10B: VlcFourcc = vlc_fourcc(b'I', b'0', b'A', b'B');
pub const VLC_CODEC_I420_12L: VlcFourcc = vlc_fourcc(b'I', b'0', b'C', b'L');
pub const VLC_CODEC_I420_12B: VlcFourcc = vlc_fourcc(b'I', b'0', b'C', b'B');
pub const VLC_CODEC_I420_16L: VlcFourcc = vlc_fourcc(b'I', b'0', b'F', b'L');
pub const VLC_CODEC_I420_16B: VlcFourcc = vlc_fourcc(b'I', b'0', b'F', b'B');

pub const VLC_CODEC_I422: VlcFourcc = vlc_fourcc(b'I', b'4', b'2', b'2');
pub const VLC_CODEC_I422_9L: VlcFourcc = vlc_fourcc(b'I', b'2', b'9', b'L');
pub const VLC_CODEC_I422_9B: VlcFourcc = vlc_fourcc(b'I', b'2', b'9', b'B');
pub const VLC_CODEC_I422_10L: VlcFourcc = vlc_fourcc(b'I', b'2', b'A', b'L');
pub const VLC_CODEC_I422_10B: VlcFourcc = vlc_fourcc(b'I', b'2', b'A', b'B');
pub const VLC_CODEC_I422_12L: VlcFourcc = vlc_fourcc(b'I', b'2', b'C', b'L');
pub const VLC_CODEC_I422_12B: VlcFourcc = vlc_fourcc(b'I', b'2', b'C', b'B');
pub const VLC_CODEC_I422_16L: VlcFourcc = vlc_fourcc(b'I', b'2', b'F', b'L');
pub const VLC_CODEC_I422_16B: VlcFourcc = vlc_fourcc(b'I', b'2', b'F', b'B');

pub const VLC_CODEC_I440: VlcFourcc = vlc_fourcc(b'I', b'4', b'4', b'0');
pub const VLC_CODEC_I444: VlcFourcc = vlc_fourcc(b'I', b'4', b'4', b'4');
pub const VLC_CODEC_I444_9L: VlcFourcc = vlc_fourcc(b'I', b'4', b'9', b'L');
pub const VLC_CODEC_I444_9B: VlcFourcc = vlc_fourcc(b'I', b'4', b'9', b'B');
pub const VLC_CODEC_I444_10L: VlcFourcc = vlc_fourcc(b'I', b'4', b'A', b'L');
pub const VLC_CODEC_I444_10B: VlcFourcc = vlc_fourcc(b'I', b'4', b'A', b'B');
pub const VLC_CODEC_I444_12L: VlcFourcc = vlc_fourcc(b'I', b'4', b'C', b'L');
pub const VLC_CODEC_I444_12B: VlcFourcc = vlc_fourcc(b'I', b'4', b'C', b'B');
pub const VLC_CODEC_I444_16L: VlcFourcc = vlc_fourcc(b'I', b'4', b'F', b'L');
pub const VLC_CODEC_I444_16B: VlcFourcc = vlc_fourcc(b'I', b'4', b'F', b'B');

pub const VLC_CODEC_YUVP: VlcFourcc = vlc_fourcc(b'Y', b'U', b'V', b'P');
pub const VLC_CODEC_YUVA: VlcFourcc = vlc_fourcc(b'Y', b'U', b'V', b'A');
pub const VLC_CODEC_YUV422A: VlcFourcc = vlc_fourcc(b'I', b'4', b'2', b'A');
pub const VLC_CODEC_YUV420A: VlcFourcc = vlc_fourcc(b'I', b'4', b'0', b'A');
pub const VLC_CODEC_YUVA_444_10L: VlcFourcc = vlc_fourcc(b'Y', b'A', b'0', b'L');
pub const VLC_CODEC_YUVA_444_10B: VlcFourcc = vlc_fourcc(b'Y', b'A', b'0', b'B');
pub const VLC_CODEC_YUVA_444_12L: VlcFourcc = vlc_fourcc(b'Y', b'A', b'2', b'L');
pub const VLC_CODEC_YUVA_444_12B: VlcFourcc = vlc_fourcc(b'Y', b'A', b'2', b'B');

// Semi-planar Y/UV
pub const VLC_CODEC_NV12: VlcFourcc = vlc_fourcc(b'N', b'V', b'1', b'2');
pub const VLC_CODEC_NV21: VlcFourcc = vlc_fourcc(b'N', b'V', b'2', b'1');
pub const VLC_CODEC_NV16: VlcFourcc = vlc_fourcc(b'N', b'V', b'1', b'6');
pub const VLC_CODEC_NV61: VlcFourcc = vlc_fourcc(b'N', b'V', b'6', b'1');
pub const VLC_CODEC_NV24: VlcFourcc = vlc_fourcc(b'N', b'V', b'2', b'4');
pub const VLC_CODEC_NV42: VlcFourcc = vlc_fourcc(b'N', b'V', b'4', b'2');
pub const VLC_CODEC_P010: VlcFourcc = vlc_fourcc(b'P', b'0', b'1', b'0');
pub const VLC_CODEC_P012: VlcFourcc = vlc_fourcc(b'P', b'0', b'1', b'2');
pub const VLC_CODEC_P016: VlcFourcc = vlc_fourcc(b'P', b'0', b'1', b'6');
pub const VLC_CODEC_P210: VlcFourcc = vlc_fourcc(b'P', b'2', b'1', b'0');
pub const VLC_CODEC_P410: VlcFourcc = vlc_fourcc(b'P', b'4', b'1', b'0');

// Packed YUV
pub const VLC_CODEC_YUV4: VlcFourcc = vlc_fourcc(b'y', b'u', b'v', b'4');
pub const VLC_CODEC_UYVY: VlcFourcc = vlc_fourcc(b'U', b'Y', b'V', b'Y');
pub const VLC_CODEC_VYUY: VlcFourcc = vlc_fourcc(b'V', b'Y', b'U', b'Y');
pub const VLC_CODEC_YUYV: VlcFourcc = vlc_fourcc(b'Y', b'U', b'Y', b'2');
pub const VLC_CODEC_YUV2: VlcFourcc = vlc_fourcc(b'y', b'u', b'v', b'2');
pub const VLC_CODEC_YVYU: VlcFourcc = vlc_fourcc(b'Y', b'V', b'Y', b'U');
pub const VLC_CODEC_Y211: VlcFourcc = vlc_fourcc(b'Y', b'2', b'1', b'1');
pub const VLC_CODEC_CYUV: VlcFourcc = vlc_fourcc(b'c', b'y', b'u', b'v');
pub const VLC_CODEC_V210: VlcFourcc = vlc_fourcc(b'v', b'2', b'1', b'0');
pub const VLC_CODEC_V308: VlcFourcc = vlc_fourcc(b'v', b'3', b'0', b'8');
pub const VLC_CODEC_V408: VlcFourcc = vlc_fourcc(b'v', b'4', b'0', b'8');
pub const VLC_CODEC_V410: VlcFourcc = vlc_fourcc(b'v', b'4', b'1', b'0');
pub const VLC_CODEC_R420: VlcFourcc = vlc_fourcc(b'r', b'4', b'2', b'0');
pub const VLC_CODEC_Y210: VlcFourcc = vlc_fourcc(b'Y', b'2', b'1', b'0');
pub const VLC_CODEC_Y212: VlcFourcc = vlc_fourcc(b'Y', b'2', b'1', b'2');
pub const VLC_CODEC_Y410: VlcFourcc = vlc_fourcc(b'Y', b'4', b'1', b'0');
pub const VLC_CODEC_Y412: VlcFourcc = vlc_fourcc(b'Y', b'4', b'1', b'2');
pub const VLC_CODEC_VUYA: VlcFourcc = vlc_fourcc(b'V', b'U', b'Y', b'A');
pub const VLC_CODEC_VUYX: VlcFourcc = vlc_fourcc(b'V', b'U', b'Y', b'X');

// RGB / RGBA
pub const VLC_CODEC_RGBP: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'P');
pub const VLC_CODEC_XRGB: VlcFourcc = vlc_fourcc(b'R', b'V', b'3', b'2');
pub const VLC_CODEC_RGBX: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'X');
pub const VLC_CODEC_BGRX: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'X');
pub const VLC_CODEC_XBGR: VlcFourcc = vlc_fourcc(b'X', b'B', b'G', b'R');
pub const VLC_CODEC_RGB24: VlcFourcc = vlc_fourcc(b'R', b'V', b'2', b'4');
pub const VLC_CODEC_BGR24: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'3');

pub const VLC_CODEC_RGB565BE: VlcFourcc = vlc_fourcc(b'R', b'B', b'1', b'6');
pub const VLC_CODEC_RGB565LE: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'6');
pub const VLC_CODEC_BGR565BE: VlcFourcc = vlc_fourcc(b'B', b'B', b'1', b'6');
pub const VLC_CODEC_BGR565LE: VlcFourcc = vlc_fourcc(b'B', b'L', b'1', b'6');

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565BE;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565LE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565LE;

pub const VLC_CODEC_RGB555BE: VlcFourcc = vlc_fourcc(b'R', b'B', b'1', b'5');
pub const VLC_CODEC_RGB555LE: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'5');
pub const VLC_CODEC_BGR555BE: VlcFourcc = vlc_fourcc(b'B', b'B', b'1', b'5');
pub const VLC_CODEC_BGR555LE: VlcFourcc = vlc_fourcc(b'B', b'L', b'1', b'5');

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555BE;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555LE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555LE;

pub const VLC_CODEC_RGB332: VlcFourcc = vlc_fourcc(b'R', b'3', b'3', b'2');
pub const VLC_CODEC_RGB233: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'8');
pub const VLC_CODEC_BGR233: VlcFourcc = vlc_fourcc(b'B', b'2', b'3', b'3');
pub const VLC_CODEC_RGBA: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'A');
pub const VLC_CODEC_ARGB: VlcFourcc = vlc_fourcc(b'A', b'R', b'G', b'B');
pub const VLC_CODEC_BGRA: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'A');
pub const VLC_CODEC_ABGR: VlcFourcc = vlc_fourcc(b'A', b'B', b'G', b'R');
pub const VLC_CODEC_RGBA10LE: VlcFourcc = vlc_fourcc(b'R', b'G', b'A', b'0');
pub const VLC_CODEC_RGBA64: VlcFourcc = vlc_fourcc(b'R', b'G', b'A', b'4');

// Planar GBR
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

// Greyscale
pub const VLC_CODEC_GREY: VlcFourcc = vlc_fourcc(b'G', b'R', b'E', b'Y');
pub const VLC_CODEC_GREY_10L: VlcFourcc = vlc_fourcc(b'G', b'0', b'F', b'L');
pub const VLC_CODEC_GREY_10B: VlcFourcc = vlc_fourcc(b'G', b'0', b'F', b'B');
pub const VLC_CODEC_GREY_12L: VlcFourcc = vlc_fourcc(b'G', b'2', b'F', b'L');
pub const VLC_CODEC_GREY_12B: VlcFourcc = vlc_fourcc(b'G', b'2', b'F', b'B');
pub const VLC_CODEC_GREY_16L: VlcFourcc = vlc_fourcc(b'G', b'R', b'F', b'L');
pub const VLC_CODEC_GREY_16B: VlcFourcc = vlc_fourcc(b'G', b'R', b'F', b'B');

// GPU / Hardware opaque surfaces
pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = vlc_fourcc(b'V', b'D', b'V', b'Y');
pub const VLC_CODEC_VDPAU_OUTPUT: VlcFourcc = vlc_fourcc(b'V', b'D', b'O', b'R');
pub const VLC_CODEC_VAAPI_420: VlcFourcc = vlc_fourcc(b'V', b'A', b'O', b'P');
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'O', b'0');
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'O', b'2');
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'2', b'0');
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'2', b'2');
pub const VLC_CODEC_VAAPI_444: VlcFourcc = vlc_fourcc(b'V', b'A', b'4', b'P');
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'4', b'0');
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = vlc_fourcc(b'V', b'A', b'4', b'2');
pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = vlc_fourcc(b'A', b'N', b'O', b'P');
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = vlc_fourcc(b'M', b'M', b'A', b'L');
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = vlc_fourcc(b'D', b'X', b'A', b'9');
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = vlc_fourcc(b'D', b'X', b'A', b'0');
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = vlc_fourcc(b'D', b'X', b'1', b'1');
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = vlc_fourcc(b'D', b'X', b'1', b'0');
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = vlc_fourcc(b'D', b'X', b'R', b'G');
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = vlc_fourcc(b'D', b'A', b'G', b'R');
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = vlc_fourcc(b'D', b'A', b'1', b'1');
pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = vlc_fourcc(b'N', b'V', b'D', b'8');
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = vlc_fourcc(b'N', b'V', b'D', b'0');
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = vlc_fourcc(b'N', b'V', b'D', b'6');
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = vlc_fourcc(b'N', b'V', b'4', b'8');
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = vlc_fourcc(b'N', b'V', b'4', b'6');
pub const VLC_CODEC_CVPX_NV12: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'N');
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'Y');
pub const VLC_CODEC_CVPX_I420: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'I');
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'B');
pub const VLC_CODEC_CVPX_P010: VlcFourcc = vlc_fourcc(b'C', b'V', b'P', b'P');
pub const VLC_CODEC_CVPX_NV16: VlcFourcc = vlc_fourcc(b'C', b'V', b'1', b'6');
pub const VLC_CODEC_CVPX_NV24: VlcFourcc = vlc_fourcc(b'C', b'V', b'2', b'4');
pub const VLC_CODEC_CVPX_P210: VlcFourcc = vlc_fourcc(b'C', b'V', b'2', b'P');
pub const VLC_CODEC_CVPX_P410: VlcFourcc = vlc_fourcc(b'C', b'V', b'4', b'P');
pub const VLC_CODEC_GST_MEM_OPAQUE: VlcFourcc = vlc_fourcc(b'G', b'S', b'T', b'M');

// Image codecs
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

// Audio codecs
pub const VLC_CODEC_MPGA: VlcFourcc = vlc_fourcc(b'm', b'p', b'g', b'a');
pub const VLC_CODEC_MP4A: VlcFourcc = vlc_fourcc(b'm', b'p', b'4', b'a');
pub const VLC_CODEC_MPEGH: VlcFourcc = vlc_fourcc(b'M', b'H', b'A', b'S');
pub const VLC_CODEC_ALS: VlcFourcc = vlc_fourcc(b'a', b'l', b's', b' ');
pub const VLC_CODEC_A52: VlcFourcc = vlc_fourcc(b'a', b'5', b'2', b' ');
pub const VLC_CODEC_EAC3: VlcFourcc = vlc_fourcc(b'e', b'a', b'c', b'3');
pub const VLC_CODEC_AC4: VlcFourcc = vlc_fourcc(b'a', b'c', b'-', b'4');
pub const VLC_CODEC_DTS: VlcFourcc = vlc_fourcc(b'd', b't', b's', b' ');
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

// Subtitle codecs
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
pub const VLC_CODEC_BD_PG: VlcFourcc = vlc_fourcc(b'b', b'd', b'p', b'g');
pub const VLC_CODEC_BD_TEXT: VlcFourcc = vlc_fourcc(b'b', b'd', b't', b'x');
pub const VLC_CODEC_EBU_STL: VlcFourcc = vlc_fourcc(b'S', b'T', b'L', b' ');
pub const VLC_CODEC_SCTE_18: VlcFourcc = vlc_fourcc(b'S', b'C', b'1', b'8');
pub const VLC_CODEC_SCTE_27: VlcFourcc = vlc_fourcc(b'S', b'C', b'2', b'7');
pub const VLC_CODEC_CEA608: VlcFourcc = vlc_fourcc(b'c', b'6', b'0', b'8');
pub const VLC_CODEC_CEA708: VlcFourcc = vlc_fourcc(b'c', b'7', b'0', b'8');
pub const VLC_CODEC_TTML: VlcFourcc = vlc_fourcc(b's', b't', b'p', b'p');
pub const VLC_CODEC_TTML_TS: VlcFourcc = vlc_fourcc(b's', b't', b'p', b'P');
pub const VLC_CODEC_WEBVTT: VlcFourcc = vlc_fourcc(b'w', b'v', b't', b't');

// XYZ colorspace
pub const VLC_CODEC_XYZ_12L: VlcFourcc = vlc_fourcc(b'X', b'Y', b'c', b'L');
pub const VLC_CODEC_XYZ_12B: VlcFourcc = vlc_fourcc(b'X', b'Y', b'c', b'B');

// Native / inverted endianness PCM aliases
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

#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16I: VlcFourcc = VLC_CODEC_S16B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U16I: VlcFourcc = VLC_CODEC_U16B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S24I: VlcFourcc = VLC_CODEC_S24B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U24I: VlcFourcc = VLC_CODEC_U24B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S32I: VlcFourcc = VLC_CODEC_S32B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_U32I: VlcFourcc = VLC_CODEC_U32B;

// Non-official encoder profile codecs
pub const VLC_CODEC_MP1V: VlcFourcc = vlc_fourcc(b'm', b'p', b'1', b'v');
pub const VLC_CODEC_MP2V: VlcFourcc = vlc_fourcc(b'm', b'p', b'2', b'v');
pub const VLC_CODEC_MP2: VlcFourcc = vlc_fourcc(b'm', b'p', b'2', b' ');
pub const VLC_CODEC_MP3: VlcFourcc = vlc_fourcc(b'm', b'p', b'3', b' ');

// ---------------------------------------------------------------------------
// FourCC Mapping & Description Tables (from src/misc/fourcc_list.h & fourcc_gen.c)
// ---------------------------------------------------------------------------

#[derive(Copy, Clone)]
enum ListEntry {
    Base(VlcFourcc, &'static str),
    Alias([u8; 4]),
    Ext([u8; 4], &'static str),
}

const fn b_entry(fcc: VlcFourcc, desc: &'static str) -> ListEntry {
    ListEntry::Base(fcc, desc)
}

const fn a_entry(sfcc: &[u8; 4]) -> ListEntry {
    ListEntry::Alias(*sfcc)
}

const fn e_entry(sfcc: &[u8; 4], desc: &'static str) -> ListEntry {
    ListEntry::Ext(*sfcc, desc)
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
struct FourccMapping {
    alias: [u8; 4],
    fourcc: VlcFourcc,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
struct FourccDesc {
    alias: [u8; 4],
    desc: &'static str,
}

struct CategoryTables {
    mappings: Vec<FourccMapping>,
    descs: Vec<FourccDesc>,
}

fn build_category_tables(list: &[ListEntry]) -> CategoryTables {
    #[derive(Copy, Clone)]
    struct RawEntry {
        fourcc: VlcFourcc,
        alias: [u8; 4],
        desc: Option<&'static str>,
    }

    let mut entries = Vec::with_capacity(list.len());
    let mut current_klass: Option<VlcFourcc> = None;

    for item in list {
        let (alias, desc) = match *item {
            ListEntry::Base(fcc, dsc) => {
                current_klass = Some(fcc);
                (fcc.to_bytes(), Some(dsc))
            }
            ListEntry::Alias(sfcc) => (sfcc, None),
            ListEntry::Ext(sfcc, dsc) => (sfcc, Some(dsc)),
        };
        let fourcc = current_klass.expect("fourcc_list entry before base class");
        entries.push(RawEntry { fourcc, alias, desc });
    }

    entries.sort_by(|a, b| match a.alias.cmp(&b.alias) {
        Ordering::Equal => a.fourcc.to_bytes().cmp(&b.fourcc.to_bytes()),
        ord => ord,
    });

    let mut mappings = Vec::new();
    let mut descs = Vec::new();
    for e in entries {
        if e.fourcc.to_bytes() != e.alias {
            mappings.push(FourccMapping {
                alias: e.alias,
                fourcc: e.fourcc,
            });
        }
        if let Some(d) = e.desc {
            descs.push(FourccDesc {
                alias: e.alias,
                desc: d,
            });
        }
    }

    CategoryTables { mappings, descs }
}

static P_LIST_VIDEO: &[ListEntry] = &[
    b_entry(VLC_CODEC_MP1V, "MPEG-1 Video"),
    a_entry(b"mp1v"),
    a_entry(b"m1v "),
    a_entry(b"mpg1"),
    a_entry(b"BW10"),
    e_entry(b"XMPG", "Xing MPEG-1 Intra"),
    b_entry(VLC_CODEC_MPGV, "MPEG-1/2 Video"),
    b_entry(VLC_CODEC_MP2V, "MPEG-2 Video"),
    a_entry(b"mpeg"),
    a_entry(b"mp2v"),
    a_entry(b"MPEG"),
    a_entry(b"mpg2"),
    a_entry(b"MPG2"),
    a_entry(b"H262"),
    e_entry(b"PIM1", "Pinnacle DC1000 (MPEG-1 Video)"),
    e_entry(b"hdv1", "HDV 720p30 (MPEG-2 Video)"),
    e_entry(b"hdv2", "Sony HDV 1080i60 (MPEG-2 Video)"),
    e_entry(b"hdv3", "FCP HDV 1080i50 (MPEG-2 Video)"),
    e_entry(b"hdv4", "HDV 720p24 (MPEG-2 Video)"),
    e_entry(b"hdv5", "HDV 720p25 (MPEG-2 Video)"),
    e_entry(b"hdv6", "HDV 1080p24 (MPEG-2 Video)"),
    e_entry(b"hdv7", "HDV 1080p25 (MPEG-2 Video)"),
    e_entry(b"hdv8", "HDV 1080p30 (MPEG-2 Video)"),
    e_entry(b"hdv9", "HDV 720p60 JVC (MPEG-2 Video)"),
    e_entry(b"hdva", "HDV 720p50 (MPEG-2 Video)"),
    e_entry(b"mx5n", "MPEG2 IMX NTSC 525/60 50Mb/s (FCP)"),
    e_entry(b"mx5p", "MPEG2 IMX PAL 625/60 50Mb/s (FCP)"),
    e_entry(b"mx4n", "MPEG2 IMX NTSC 525/60 40Mb/s (FCP)"),
    e_entry(b"mx4p", "MPEG2 IMX PAL 625/50 40Mb/s (FCP)"),
    e_entry(b"mx3n", "MPEG2 IMX NTSC 525/60 30Mb/s (FCP)"),
    e_entry(b"mx3p", "MPEG2 IMX NTSC 625/50 30Mb/s (FCP)"),
    e_entry(b"xdv1", "XDCAM HD 720p30 35Mb/s"),
    e_entry(b"xdv2", "XDCAM HD 1080i60 35Mb/s"),
    e_entry(b"xdv3", "XDCAM HD 1080i50 35Mb/s"),
    e_entry(b"xdv4", "XDCAM HD 720p24 35Mb/s"),
    e_entry(b"xdv5", "XDCAM HD 720p25 35Mb/s"),
    e_entry(b"xdv6", "XDCAM HD 1080p24 35Mb/s"),
    e_entry(b"xdv7", "XDCAM HD 1080p25 35Mb/s"),
    e_entry(b"xdv8", "XDCAM HD 1080p30 35Mb/s"),
    e_entry(b"xdv9", "XDCAM HD 720p60 35Mb/s"),
    e_entry(b"xdva", "XDCAM HD 720p50 35Mb/s"),
    e_entry(b"xdvb", "XDCAM EX 1080i60 50Mb/s CBR"),
    e_entry(b"xdvc", "XDCAM EX 1080i50 50Mb/s CBR"),
    e_entry(b"xdvd", "XDCAM EX 1080p24 50Mb/s CBR"),
    e_entry(b"xdve", "XDCAM EX 1080p25 50Mb/s CBR"),
    e_entry(b"xdvf", "XDCAM EX 1080p30 50Mb/s CBR"),
    e_entry(b"xd51", "XDCAM HD422 720p30 50Mb/s CBR"),
    e_entry(b"xd54", "XDCAM HD422 720p24 50Mb/s CBR"),
    e_entry(b"xd55", "XDCAM HD422 720p25 50Mb/s CBR"),
    e_entry(b"xd59", "XDCAM HD422 720p60 50Mb/s CBR"),
    e_entry(b"xd5a", "XDCAM HD422 720p50 50Mb/s CBR"),
    e_entry(b"xd5b", "XDCAM HD422 1080i60 50Mb/s CBR"),
    e_entry(b"xd5c", "XDCAM HD422 1080i50 50Mb/s CBR"),
    e_entry(b"xd5d", "XDCAM HD422 1080p24 50Mb/s CBR"),
    e_entry(b"xd5e", "XDCAM HD422 1080p25 50Mb/s CBR"),
    e_entry(b"xd5f", "XDCAM HD422 1080p30 50Mb/s CBR"),
    e_entry(b"xdhd", "XDCAM HD 540p"),
    e_entry(b"xdh2", "XDCAM HD422 540p"),
    e_entry(b"AVmp", "AVID IMX PAL"),
    e_entry(b"MMES", "Matrox MPEG-2"),
    e_entry(b"mmes", "Matrox MPEG-2"),
    e_entry(b"PIM2", "Pinnacle MPEG-2"),
    e_entry(b"LMP2", "Lead MPEG-2"),
    e_entry(b"VCR2", "ATI VCR-2"),
    b_entry(VLC_CODEC_MP4V, "MPEG-4 Video"),
    a_entry(b"mp4v"),
    a_entry(b"DIVX"),
    a_entry(b"divx"),
    a_entry(b"MP4S"),
    a_entry(b"mp4s"),
    a_entry(b"M4S2"),
    a_entry(b"m4s2"),
    a_entry(b"MP4V"),
    a_entry(b"\x04\x00\x00\x00"),
    a_entry(b"m4cc"),
    a_entry(b"M4CC"),
    a_entry(b"FMP4"),
    a_entry(b"fmp4"),
    a_entry(b"DCOD"),
    a_entry(b"MVXM"),
    a_entry(b"PM4V"),
    a_entry(b"M4T3"),
    a_entry(b"GEOX"),
    a_entry(b"GEOV"),
    a_entry(b"DMK2"),
    a_entry(b"WV1F"),
    a_entry(b"DIGI"),
    a_entry(b"INMC"),
    a_entry(b"SN40"),
    a_entry(b"EPHV"),
    a_entry(b"DM4V"),
    a_entry(b"SM4V"),
    a_entry(b"DYM4"),
    e_entry(b"xvid", "Xvid MPEG-4 Video"),
    e_entry(b"XVID", "Xvid MPEG-4 Video"),
    e_entry(b"XviD", "Xvid MPEG-4 Video"),
    e_entry(b"XVIX", "Xvid MPEG-4 Video"),
    e_entry(b"xvix", "Xvid MPEG-4 Video"),
    e_entry(b"DX50", "DivX MPEG-4 Video"),
    e_entry(b"dx50", "DivX MPEG-4 Video"),
    e_entry(b"BLZ0", "Blizzard MPEG-4 Video"),
    e_entry(b"DXGM", "Electronic Arts Game MPEG-4 Video"),
    e_entry(b"DreX", "DreX Mpeg-4"),
    e_entry(b"3IV2", "3ivx MPEG-4 Video"),
    e_entry(b"3iv2", "3ivx MPEG-4 Video"),
    e_entry(b"UMP4", "UB MPEG-4 Video"),
    e_entry(b"SEDG", "Samsung MPEG-4 Video"),
    e_entry(b"RMP4", "REALmagic MPEG-4 Video"),
    e_entry(b"LMP4", "Lead MPEG-4 Video"),
    e_entry(b"HDX4", "Jomigo HDX4 (MPEG-4 Video)"),
    e_entry(b"hdx4", "Jomigo HDX4 (MPEG-4 Video)"),
    e_entry(b"SMP4", "Samsung SMP4 (MPEG-4 Video)"),
    e_entry(b"smp4", "Samsung SMP4 (MPEG-4 Video)"),
    e_entry(b"fvfw", "libavcodec MPEG-4"),
    e_entry(b"FVFW", "libavcodec MPEG-4"),
    e_entry(b"FFDS", "FFDShow MPEG-4"),
    e_entry(b"VIDM", "vidm 4.01 codec"),
    e_entry(b"DP02", "DynaPel MPEG-4 codec"),
    e_entry(b"PLV1", "Pelco DVR MPEG-4"),
    e_entry(b"QMP4", "QNAP Systems MPEG-4"),
    e_entry(b"qMP4", "QNAP Systems MPEG-4"),
    e_entry(b"wMP4", "QNAP Systems MPEG-4"),
    e_entry(b"G264", "GeoVision MPEG-4"),
    e_entry(b"GM40", "GeoVision MPEG-4"),
    e_entry(b"GMP4", "GeoVision MPEG-4"),
    b_entry(VLC_CODEC_DIV1, "MS MPEG-4 Video v1"),
    a_entry(b"DIV1"),
    a_entry(b"div1"),
    a_entry(b"MPG4"),
    a_entry(b"mpg4"),
    a_entry(b"mp41"),
    b_entry(VLC_CODEC_DIV2, "MS MPEG-4 Video v2"),
    a_entry(b"DIV2"),
    a_entry(b"div2"),
    a_entry(b"MP42"),
    a_entry(b"mp42"),
    b_entry(VLC_CODEC_DIV3, "MS MPEG-4 Video v3"),
    a_entry(b"DIV3"),
    a_entry(b"MPG3"),
    a_entry(b"mpg3"),
    a_entry(b"div3"),
    a_entry(b"MP43"),
    a_entry(b"mp43"),
    a_entry(b"DIV4"),
    a_entry(b"div4"),
    a_entry(b"DIV5"),
    a_entry(b"div5"),
    a_entry(b"DIV6"),
    a_entry(b"div6"),
    e_entry(b"divf", "DivX 4.12"),
    e_entry(b"DIVF", "DivX 4.12"),
    a_entry(b"COL1"),
    a_entry(b"col1"),
    a_entry(b"COL0"),
    a_entry(b"col0"),
    a_entry(b"AP41"),
    a_entry(b"3IVD"),
    a_entry(b"3ivd"),
    a_entry(b"3VID"),
    a_entry(b"3vid"),
    a_entry(b"DVX1"),
    a_entry(b"DVX3"),
    b_entry(VLC_CODEC_SVQ1, "SVQ-1 (Sorenson Video v1)"),
    a_entry(b"SVQ1"),
    a_entry(b"svq1"),
    a_entry(b"svqi"),
    b_entry(VLC_CODEC_SVQ3, "SVQ-3 (Sorenson Video v3)"),
    a_entry(b"SVQ3"),
    b_entry(VLC_CODEC_VVC, "MPEG-I Part3/VVC (H.266)"),
    a_entry(b"vvc1"),
    b_entry(VLC_CODEC_HEVC, "MPEG-H Part2/HEVC (H.265)"),
    a_entry(b"hevc"),
    a_entry(b"HEVC"),
    a_entry(b"h265"),
    a_entry(b"H265"),
    a_entry(b"x265"),
    a_entry(b"X265"),
    a_entry(b"hev1"),
    a_entry(b"hvc1"),
    a_entry(b"HM10"),
    e_entry(b"dvhe", "Dolby Vision HEVC (H.265)"),
    e_entry(b"GHEC", "GeoVision HEVC"),
    b_entry(VLC_CODEC_H264, "H264 - MPEG-4 AVC (part 10)"),
    a_entry(b"H264"),
    a_entry(b"h264"),
    a_entry(b"x264"),
    a_entry(b"X264"),
    a_entry(b"V264"),
    a_entry(b"avc1"),
    a_entry(b"AVC1"),
    a_entry(b"AVCB"),
    a_entry(b"avc3"),
    e_entry(b"ai5p", "AVC-Intra  50M 720p24/30/60"),
    e_entry(b"ai5q", "AVC-Intra  50M 720p25/50"),
    e_entry(b"ai52", "AVC-Intra  50M 1080p25/50"),
    e_entry(b"ai53", "AVC-Intra  50M 1080p24/30/60"),
    e_entry(b"ai55", "AVC-Intra  50M 1080i50"),
    e_entry(b"ai56", "AVC-Intra  50M 1080i60"),
    e_entry(b"ai1p", "AVC-Intra 100M 720p24/30/60"),
    e_entry(b"ai1q", "AVC-Intra 100M 720p25/50"),
    e_entry(b"ai12", "AVC-Intra 100M 1080p25/50"),
    e_entry(b"ai13", "AVC-Intra 100M 1080p24/30/60"),
    e_entry(b"ai15", "AVC-Intra 100M 1080i50"),
    e_entry(b"ai16", "AVC-Intra 100M 1080i60"),
    e_entry(b"dvav", "Dolby Vision H264"),
    e_entry(b"dva1", "Dolby Vision H264"),
    e_entry(b"VSSH", "Vanguard VSS H264"),
    e_entry(b"VSSW", "Vanguard VSS H264"),
    e_entry(b"vssh", "Vanguard VSS H264"),
    e_entry(b"DAVC", "Dicas MPEGable H.264/MPEG-4 AVC"),
    e_entry(b"davc", "Dicas MPEGable H.264/MPEG-4 AVC"),
    e_entry(b"x3eV", "DreX H.264"),
    e_entry(b"GAVC", "GeoVision MPEG-4 AVC"),
    e_entry(b"Q264", "QNAP H.264/MPEG-4 AVC"),
    e_entry(b"q264", "QNAP H.264/MPEG-4 AVC"),
    e_entry(b"w264", "QNAP H.264/MPEG-4 AVC"),
    a_entry(b"UMSV"),
    a_entry(b"SMV2"),
    a_entry(b"tshd"),
    a_entry(b"rv64"),
    b_entry(VLC_CODEC_H263, "H263"),
    a_entry(b"H263"),
    a_entry(b"h263"),
    a_entry(b"VX1K"),
    a_entry(b"s263"),
    a_entry(b"S263"),
    a_entry(b"u263"),
    a_entry(b"lsvm"),
    e_entry(b"T263", "March H263"),
    e_entry(b"D263", "DEC H263"),
    e_entry(b"d263", "DEC H263"),
    e_entry(b"L263", "LEAD H263"),
    e_entry(b"M263", "Microsoft H263"),
    e_entry(b"X263", "Xirlink H263"),
    e_entry(b"ZyGo", "ITU H263+"),
    a_entry(b"HAVI"),
    b_entry(VLC_CODEC_H263I, "I263.I"),
    a_entry(b"I263"),
    a_entry(b"i263"),
    b_entry(VLC_CODEC_H263P, "ITU H263+"),
    e_entry(b"ILVR", "ITU H263+"),
    e_entry(b"viv1", "H263+"),
    e_entry(b"vivO", "H263+"),
    e_entry(b"viv2", "H263+"),
    e_entry(b"VIVO", "H263+"),
    e_entry(b"U263", "UB H263+"),
    b_entry(VLC_CODEC_FLV1, "Flash Video"),
    a_entry(b"FLV1"),
    a_entry(b"flv "),
    b_entry(VLC_CODEC_H261, "H.261"),
    a_entry(b"H261"),
    a_entry(b"h261"),
    b_entry(VLC_CODEC_FLIC, "Flic Video"),
    a_entry(b"FLIC"),
    a_entry(b"AFLC"),
    b_entry(VLC_CODEC_MJPG, "Motion JPEG Video"),
    a_entry(b"MJPG"),
    a_entry(b"MJPx"),
    a_entry(b"mjpg"),
    a_entry(b"mJPG"),
    a_entry(b"mjpa"),
    a_entry(b"JFIF"),
    a_entry(b"JPGL"),
    a_entry(b"MMJP"),
    a_entry(b"FLJP"),
    a_entry(b"FMJP"),
    a_entry(b"SJPG"),
    e_entry(b"QIVG", "QNAP Motion JPEG"),
    e_entry(b"qIVG", "QNAP Motion JPEG"),
    e_entry(b"wIVG", "QNAP Motion JPEG"),
    e_entry(b"AVRn", "Avid Motion JPEG"),
    e_entry(b"AVDJ", "Avid Motion JPEG"),
    e_entry(b"ADJV", "Avid Motion JPEG"),
    e_entry(b"dmb1", "Motion JPEG OpenDML Video"),
    e_entry(b"DMB1", "Motion JPEG OpenDML Video"),
    e_entry(b"ijpg", "Intergraph JPEG Video"),
    e_entry(b"IJPG", "Intergraph JPEG Video"),
    e_entry(b"ACDV", "ACD Systems Digital"),
    e_entry(b"SLMJ", "SL M-JPEG"),
    b_entry(VLC_CODEC_MJPGB, "Motion JPEG B Video"),
    a_entry(b"mjpb"),
    b_entry(VLC_CODEC_LJPG, "Lead Motion JPEG Video"),
    e_entry(b"Ljpg", "Lead Motion JPEG"),
    b_entry(VLC_CODEC_SP5X, "Sunplus Motion JPEG Video"),
    a_entry(b"SP5X"),
    a_entry(b"SP53"),
    a_entry(b"SP54"),
    a_entry(b"SP55"),
    a_entry(b"SP56"),
    a_entry(b"SP57"),
    a_entry(b"SP58"),
    b_entry(VLC_CODEC_DV, "DV Video"),
    a_entry(b"dv  "),
    a_entry(b"dvsl"),
    a_entry(b"DVSD"),
    a_entry(b"dvsd"),
    a_entry(b"DVCS"),
    a_entry(b"dvcs"),
    a_entry(b"dvhd"),
    a_entry(b"dvhq"),
    a_entry(b"dvh1"),
    e_entry(b"dvh2", "DV Video 720p24"),
    e_entry(b"dvh3", "DV Video 720p25"),
    e_entry(b"dvh4", "DV Video 720p30"),
    a_entry(b"dv25"),
    a_entry(b"dc25"),
    a_entry(b"dvs1"),
    a_entry(b"dvis"),
    a_entry(b"CDV2"),
    a_entry(b"CDVP"),
    a_entry(b"PDVC"),
    a_entry(b"IPDV"),
    a_entry(b"ipdv"),
    a_entry(b"pdvc"),
    a_entry(b"SL25"),
    e_entry(b"dvcp", "DV Video PAL"),
    e_entry(b"dvc ", "DV Video NTSC"),
    e_entry(b"dvp ", "DV Video Pro"),
    e_entry(b"dvpp", "DV Video Pro PAL"),
    e_entry(b"dv50", "DV Video C Pro 50"),
    e_entry(b"dv5p", "DV Video C Pro 50 PAL"),
    e_entry(b"dv5n", "DV Video C Pro 50 NTSC"),
    e_entry(b"dv1p", "DV Video C Pro 100 PAL"),
    e_entry(b"dv1n", "DV Video C Pro 100 NTSC"),
    e_entry(b"dvhp", "DV Video C Pro HD 720p"),
    e_entry(b"dvh5", "DV Video C Pro HD 1080i50"),
    e_entry(b"dvh6", "DV Video C Pro HD 1080i60"),
    e_entry(b"AVdv", "AVID DV"),
    e_entry(b"AVd1", "AVID DV"),
    e_entry(b"CDVC", "Canopus DV Video"),
    e_entry(b"cdvc", "Canopus DV Video"),
    e_entry(b"CDVH", "Canopus DV Video"),
    e_entry(b"cdvh", "Canopus DV Video"),
    e_entry(b"CDV5", "Canopus DV Video"),
    e_entry(b"SLDV", "SoftLab DVCAM codec"),
    b_entry(VLC_CODEC_WMV1, "Windows Media Video 7"),
    a_entry(b"WMV1"),
    a_entry(b"wmv1"),
    b_entry(VLC_CODEC_WMV2, "Windows Media Video 8"),
    a_entry(b"WMV2"),
    a_entry(b"wmv2"),
    a_entry(b"GXVE"),
    b_entry(VLC_CODEC_WMV3, "Windows Media Video 9"),
    a_entry(b"WMV3"),
    a_entry(b"wmv3"),
    b_entry(VLC_CODEC_WMVA, "Windows Media Video Advanced Profile"),
    a_entry(b"WMVA"),
    a_entry(b"wmva"),
    b_entry(VLC_CODEC_VC1, "Windows Media Video VC1"),
    a_entry(b"WVC1"),
    a_entry(b"wvc1"),
    a_entry(b"vc-1"),
    a_entry(b"VC-1"),
    b_entry(VLC_CODEC_WMVP, "Windows Media Video Presentation"),
    a_entry(b"WMVP"),
    a_entry(b"wmvp"),
    b_entry(VLC_CODEC_WMVP2, "Windows Media Video Presentation, v2"),
    a_entry(b"WVP2"),
    a_entry(b"wvp2"),
    b_entry(VLC_CODEC_MSVIDEO1, "Microsoft Video 1"),
    a_entry(b"MSVC"),
    a_entry(b"msvc"),
    a_entry(b"CRAM"),
    a_entry(b"cram"),
    a_entry(b"WHAM"),
    a_entry(b"wham"),
    b_entry(VLC_CODEC_MSRLE, "Microsoft RLE Video"),
    a_entry(b"mrle"),
    a_entry(b"WRLE"),
    a_entry(b"\x01\x00\x00\x00"),
    a_entry(b"\x02\x00\x00\x00"),
    b_entry(VLC_CODEC_INDEO3, "Indeo Video v3"),
    a_entry(b"IV31"),
    a_entry(b"iv31"),
    a_entry(b"IV32"),
    a_entry(b"iv32"),
    b_entry(VLC_CODEC_HUFFYUV, "Huff YUV Video"),
    a_entry(b"HFYU"),
    b_entry(VLC_CODEC_FFVHUFF, "Huff YUV Video"),
    a_entry(b"FFVH"),
    b_entry(VLC_CODEC_VP3, "On2's VP3 Video"),
    a_entry(b"VP3 "),
    a_entry(b"VP30"),
    a_entry(b"vp30"),
    a_entry(b"VP31"),
    a_entry(b"vp31"),
    b_entry(VLC_CODEC_VP4, "On2's VP4 Video"),
    a_entry(b"VP40"),
    b_entry(VLC_CODEC_VP5, "On2's VP5 Video"),
    a_entry(b"VP5 "),
    a_entry(b"VP50"),
    b_entry(VLC_CODEC_VP6, "On2's VP6.2 Video"),
    a_entry(b"VP62"),
    a_entry(b"vp62"),
    e_entry(b"VP60", "On2's VP6.0 Video"),
    e_entry(b"VP61", "On2's VP6.1 Video"),
    b_entry(VLC_CODEC_VP6F, "On2's VP6.2 Video (Flash)"),
    a_entry(b"VP6F"),
    a_entry(b"FLV4"),
    b_entry(VLC_CODEC_VP6A, "On2's VP6 A Video"),
    a_entry(b"VP6A"),
    b_entry(VLC_CODEC_VP7, "Google/On2's VP7 Video"),
    a_entry(b"VP70"),
    a_entry(b"VP71"),
    b_entry(VLC_CODEC_VP8, "Google/On2's VP8 Video"),
    a_entry(b"VP80"),
    b_entry(VLC_CODEC_VP8ALPHA_ES, "Google/On2's VP8 Alpha"),
    a_entry(b"VP8a"),
    b_entry(VLC_CODEC_VP9, "Google/On2's VP9 Video"),
    a_entry(b"VP90"),
    b_entry(VLC_CODEC_VP9ALPHA_ES, "Google/On2's VP9 Alpha"),
    a_entry(b"VP9a"),
    b_entry(VLC_CODEC_AV1, "AOMedia's AV1 Video"),
    a_entry(b"av10"),
    a_entry(b"AV01"),
    b_entry(VLC_CODEC_THEORA, "Xiph.org's Theora Video"),
    a_entry(b"theo"),
    a_entry(b"THEO"),
    a_entry(b"Thra"),
    b_entry(VLC_CODEC_TARKIN, "Xiph.org's Tarkin Video"),
    a_entry(b"tark"),
    b_entry(VLC_CODEC_ASV1, "Asus V1 Video"),
    a_entry(b"ASV1"),
    b_entry(VLC_CODEC_ASV2, "Asus V2 Video"),
    a_entry(b"ASV2"),
    b_entry(VLC_CODEC_FFV1, "FF video codec 1"),
    a_entry(b"FFV1"),
    b_entry(VLC_CODEC_VCR1, "ATI VCR1 Video"),
    a_entry(b"VCR1"),
    b_entry(VLC_CODEC_CLJR, "Creative Logic AccuPak"),
    a_entry(b"CLJR"),
    b_entry(VLC_CODEC_RV10, "RealVideo 1.0"),
    a_entry(b"RV10"),
    a_entry(b"rv10"),
    b_entry(VLC_CODEC_RV13, "RealVideo 1.3"),
    a_entry(b"RV13"),
    a_entry(b"rv13"),
    b_entry(VLC_CODEC_RV20, "RealVideo G2 (2.0)"),
    a_entry(b"RV20"),
    a_entry(b"rv20"),
    b_entry(VLC_CODEC_RV30, "RealVideo 8 (3.0)"),
    a_entry(b"RV30"),
    a_entry(b"rv30"),
    b_entry(VLC_CODEC_RV40, "RealVideo 9/10 (4.0)"),
    a_entry(b"RV40"),
    a_entry(b"rv40"),
    b_entry(VLC_CODEC_RPZA, "Apple Video"),
    a_entry(b"rpza"),
    a_entry(b"azpr"),
    a_entry(b"RPZA"),
    a_entry(b"AZPR"),
    b_entry(VLC_CODEC_SMC, "Apple graphics"),
    a_entry(b"smc "),
    b_entry(VLC_CODEC_CINEPAK, "Cinepak Video"),
    a_entry(b"CVID"),
    a_entry(b"cvid"),
    b_entry(VLC_CODEC_TSCC, "TechSmith Camtasia Screen Capture"),
    a_entry(b"TSCC"),
    a_entry(b"tscc"),
    b_entry(VLC_CODEC_CSCD, "CamStudio Screen Codec"),
    a_entry(b"CSCD"),
    a_entry(b"cscd"),
    b_entry(VLC_CODEC_ZMBV, "DosBox Capture Codec"),
    a_entry(b"ZMBV"),
    b_entry(VLC_CODEC_VMNC, "VMware Video"),
    a_entry(b"VMnc"),
    b_entry(VLC_CODEC_FMVC, "FM Screen Capture Codec"),
    a_entry(b"FMVC"),
    b_entry(VLC_CODEC_FRAPS, "FRAPS: Realtime Video Capture"),
    a_entry(b"FPS1"),
    a_entry(b"fps1"),
    b_entry(VLC_CODEC_TRUEMOTION1, "Duck TrueMotion v1 Video"),
    a_entry(b"DUCK"),
    a_entry(b"PVEZ"),
    b_entry(VLC_CODEC_TRUEMOTION2, "Duck TrueMotion v2.0 Video"),
    a_entry(b"TM20"),
    b_entry(VLC_CODEC_QTRLE, "Apple QuickTime RLE Video"),
    a_entry(b"rle "),
    b_entry(VLC_CODEC_QDRAW, "Apple QuickDraw Video"),
    a_entry(b"qdrw"),
    b_entry(VLC_CODEC_QOI, "Quite OK Image Format"),
    a_entry(b"qoif"),
    b_entry(VLC_CODEC_QPEG, "QPEG Video"),
    a_entry(b"QPEG"),
    a_entry(b"Q1.0"),
    a_entry(b"Q1.1"),
    b_entry(VLC_CODEC_ULTI, "IBM Ultimotion Video"),
    a_entry(b"ULTI"),
    b_entry(VLC_CODEC_VIXL, "Miro/Pinnacle VideoXL Video"),
    a_entry(b"VIXL"),
    a_entry(b"XIXL"),
    e_entry(b"PIXL", "Pinnacle VideoXL Video"),
    b_entry(VLC_CODEC_LOCO, "LOCO Video"),
    a_entry(b"LOCO"),
    b_entry(VLC_CODEC_WNV1, "Winnov WNV1 Video"),
    a_entry(b"WNV1"),
    a_entry(b"YUV8"),
    b_entry(VLC_CODEC_AASC, "Autodesc RLE Video"),
    a_entry(b"AASC"),
    e_entry(b"AAS4", "Autodesc RLE Video 24bit"),
    b_entry(VLC_CODEC_INDEO2, "Indeo Video v2"),
    a_entry(b"IV20"),
    e_entry(b"RT21", "Indeo Video 2.1"),
    b_entry(VLC_CODEC_FLASHSV, "Flash Screen Video"),
    a_entry(b"FSV1"),
    b_entry(VLC_CODEC_FLASHSV2, "Flash Screen Video 2"),
    a_entry(b"FSV2"),
    b_entry(VLC_CODEC_KMVC, "Karl Morton's Video Codec (Worms)"),
    a_entry(b"KMVC"),
    b_entry(VLC_CODEC_NUV, "Nuppel Video"),
    a_entry(b"RJPG"),
    a_entry(b"NUV1"),
    b_entry(VLC_CODEC_SMACKVIDEO, "Smacker Video"),
    a_entry(b"SMK2"),
    a_entry(b"SMK4"),
    b_entry(VLC_CODEC_CAVS, "Chinese AVS"),
    a_entry(b"CAVS"),
    a_entry(b"AVs2"),
    a_entry(b"avs2"),
    b_entry(VLC_CODEC_CAVS2, "AVS2-P2 video (IEEE 1857.4)"),
    a_entry(b"AVS2"),
    b_entry(VLC_CODEC_CAVS3, "AVS3-P2 video (IEEE 1857.10)"),
    b_entry(VLC_CODEC_AMV, "AMV"),
    b_entry(VLC_CODEC_BINKVIDEO, "Bink Video"),
    b_entry(VLC_CODEC_BINKAUDIO_DCT, "Bink Audio (DCT)"),
    b_entry(VLC_CODEC_BINKAUDIO_RDFT, "Bink Audio (RDFT)"),
    b_entry(VLC_CODEC_DNXHD, "DNxHD"),
    a_entry(b"AVdn"),
    e_entry(b"AVdh", "DNxHR"),
    b_entry(VLC_CODEC_8BPS, "8BPS"),
    a_entry(b"8BPS"),
    b_entry(VLC_CODEC_MIMIC, "Mimic"),
    a_entry(b"ML2O"),
    b_entry(VLC_CODEC_CDG, "CD-G Video"),
    a_entry(b"CDG "),
    b_entry(VLC_CODEC_FRWU, "Forward Uncompressed"),
    a_entry(b"FRWU"),
    b_entry(VLC_CODEC_INDEO4, "Indeo Video v4"),
    a_entry(b"IV41"),
    a_entry(b"iv41"),
    b_entry(VLC_CODEC_INDEO5, "Indeo Video v5"),
    a_entry(b"IV50"),
    a_entry(b"iv50"),
    b_entry(VLC_CODEC_PRORES, "Apple ProRes"),
    e_entry(b"apcn", "Apple ProRes 422 Standard"),
    e_entry(b"apch", "Apple ProRes 422 HQ"),
    e_entry(b"apcs", "Apple ProRes 422 LT"),
    e_entry(b"apco", "Apple ProRes 422 Proxy"),
    e_entry(b"ap4c", "Apple ProRes 4444"),
    e_entry(b"ap4h", "Apple ProRes 4444"),
    e_entry(b"ap4x", "Apple ProRes 4444 XQ"),
    b_entry(VLC_CODEC_ICOD, "Apple Intermediate Codec"),
    a_entry(b"icod"),
    b_entry(VLC_CODEC_G2M2, "GoTo Meeting Codec 2"),
    a_entry(b"G2M2"),
    b_entry(VLC_CODEC_G2M3, "GoTo Meeting Codec 3"),
    a_entry(b"G2M3"),
    b_entry(VLC_CODEC_G2M4, "GoTo Meeting Codec 4"),
    a_entry(b"G2M4"),
    a_entry(b"G2M5"),
    b_entry(VLC_CODEC_FIC, "Mirillis FIC video"),
    a_entry(b"FICV"),
    b_entry(VLC_CODEC_TDSC, "TDSC"),
    b_entry(VLC_CODEC_HQX, "Canopus HQX"),
    b_entry(VLC_CODEC_HQ_HQA, "Canopus HQ"),
    b_entry(VLC_CODEC_HAP, "Vidvox Hap"),
    a_entry(b"Hap1"),
    e_entry(b"Hap5", "Vidvox Hap Alpha"),
    e_entry(b"HapY", "Vidvox Hap Q"),
    e_entry(b"HapA", "Vidvox Hap Alpha-Only"),
    e_entry(b"HapM", "Vidvox Hap Q Alpha"),
    b_entry(VLC_CODEC_DXV, "Resolume DXV"),
    a_entry(b"DXDI"),
    e_entry(b"DXD3", "Resolume DXV version 3"),
    b_entry(VLC_CODEC_YV12, "Planar 4:2:0 YVU"),
    a_entry(b"YV12"),
    a_entry(b"yv12"),
    b_entry(VLC_CODEC_I410, "Planar 4:1:0 YUV"),
    a_entry(b"I410"),
    b_entry(VLC_CODEC_I411, "Planar 4:1:1 YUV"),
    a_entry(b"I411"),
    a_entry(b"Y41B"),
    b_entry(VLC_CODEC_I420, "Planar 4:2:0 YUV"),
    a_entry(b"I420"),
    a_entry(b"IYUV"),
    b_entry(VLC_CODEC_I422, "Planar 4:2:2 YUV"),
    a_entry(b"I422"),
    a_entry(b"Y42B"),
    b_entry(VLC_CODEC_I440, "Planar 4:4:0 YUV"),
    a_entry(b"I440"),
    b_entry(VLC_CODEC_I444, "Planar 4:4:4 YUV"),
    a_entry(b"I444"),
    b_entry(VLC_CODEC_YUVP, "Palettized YUV with palette element Y:U:V:A"),
    a_entry(b"YUVP"),
    b_entry(VLC_CODEC_YUVA, "Planar YUV 4:4:4 Y:U:V:A"),
    a_entry(b"YUVA"),
    b_entry(VLC_CODEC_YUV420A, "Planar YUV 4:2:0 Y:U:V:A"),
    a_entry(b"I40A"),
    b_entry(VLC_CODEC_YUV422A, "Planar YUV 4:2:2 Y:U:V:A"),
    a_entry(b"I42A"),
    b_entry(VLC_CODEC_YUVA_444_10L, "Planar YUV 4:4:4 Y:U:V:A 10bits LE"),
    b_entry(VLC_CODEC_YUVA_444_10B, "Planar YUV 4:4:4 Y:U:V:A 10bits BE"),
    b_entry(VLC_CODEC_YUVA_444_12L, "Planar YUV 4:4:4 Y:U:V:A 12bits LE"),
    b_entry(VLC_CODEC_YUVA_444_12B, "Planar YUV 4:4:4 Y:U:V:A 12bits BE"),
    b_entry(VLC_CODEC_RGBP, "Palettized RGB with palette element R:G:B:A"),
    a_entry(b"RGBP"),
    b_entry(VLC_CODEC_RGB233, "8 bits RGB 2:3:3"),
    a_entry(b"RGB8"),
    b_entry(VLC_CODEC_RGB332, "8 bits RGB 3:3:2"),
    a_entry(b"R332"),
    b_entry(VLC_CODEC_BGR233, "8 bits BGR 2:3:3"),
    a_entry(b"B233"),
    b_entry(VLC_CODEC_RGBA, "32 bits RGBA"),
    a_entry(b"RGBA"),
    b_entry(VLC_CODEC_ARGB, "32 bits ARGB"),
    a_entry(b"ARGB"),
    a_entry(b"AV32"),
    b_entry(VLC_CODEC_BGRA, "32 bits BGRA"),
    a_entry(b"BGRA"),
    b_entry(VLC_CODEC_ABGR, "32 bits ABGR"),
    b_entry(VLC_CODEC_RGBA10LE, "32 bits RGB 10bits A 2bits LE"),
    a_entry(b"RGA0"),
    b_entry(VLC_CODEC_RGBA64, "64 bits RGBA"),
    a_entry(b"RGA4"),
    b_entry(VLC_CODEC_XRGB, "32 bits xRGB"),
    a_entry(b"RV32"),
    b_entry(VLC_CODEC_RGBX, "32 bits RGBx"),
    a_entry(b"RGBX"),
    b_entry(VLC_CODEC_XBGR, "32 bits xBGR"),
    a_entry(b"XBGR"),
    b_entry(VLC_CODEC_BGRX, "32 bits BGRx"),
    a_entry(b"BGRX"),
    b_entry(VLC_CODEC_RGB24, "24 bits RGB"),
    a_entry(b"RV24"),
    b_entry(VLC_CODEC_BGR24, "24 bits BGR"),
    a_entry(b"BGR3"),
    b_entry(VLC_CODEC_RGB565LE, "16 bits R5G6G5 LE"),
    a_entry(b"RV16"),
    b_entry(VLC_CODEC_RGB565BE, "16 bits R5G6G5 BE"),
    a_entry(b"RB16"),
    b_entry(VLC_CODEC_BGR565LE, "16 bits B5G6R5 LE"),
    a_entry(b"BL16"),
    b_entry(VLC_CODEC_BGR565BE, "16 bits B5G6R5 BE"),
    a_entry(b"BB16"),
    b_entry(VLC_CODEC_RGB555LE, "15 bits R5G5G5 LE"),
    a_entry(b"RV15"),
    b_entry(VLC_CODEC_RGB555BE, "15 bits R5G5G5 BE"),
    a_entry(b"RB15"),
    b_entry(VLC_CODEC_BGR555LE, "15 bits B5G5R5 LE"),
    a_entry(b"BL15"),
    b_entry(VLC_CODEC_BGR555LE, "15 bits B5G5R5 BE"),
    a_entry(b"BB15"),
    b_entry(VLC_CODEC_GREY, "8 bits greyscale"),
    a_entry(b"GREY"),
    a_entry(b"Y800"),
    a_entry(b"Y8  "),
    b_entry(VLC_CODEC_GREY_10L, "10 bits greyscale LE"),
    a_entry(b"G0FL"),
    b_entry(VLC_CODEC_GREY_10B, "10 bits greyscale BE"),
    a_entry(b"G0FB"),
    b_entry(VLC_CODEC_GREY_12L, "12 bits greyscale LE"),
    a_entry(b"G2FL"),
    b_entry(VLC_CODEC_GREY_12B, "12 bits greyscale BE"),
    a_entry(b"G2FB"),
    b_entry(VLC_CODEC_GREY_16L, "16 bits greyscale LE"),
    a_entry(b"GRFL"),
    b_entry(VLC_CODEC_GREY_16B, "16 bits greyscale BE"),
    a_entry(b"GRFB"),
    b_entry(VLC_CODEC_UYVY, "Packed YUV 4:2:2, U:Y:V:Y"),
    a_entry(b"UYVY"),
    a_entry(b"UYNV"),
    a_entry(b"UYNY"),
    a_entry(b"Y422"),
    a_entry(b"HDYC"),
    a_entry(b"AVUI"),
    a_entry(b"uyv1"),
    a_entry(b"2vuy"),
    a_entry(b"2Vuy"),
    a_entry(b"2Vu1"),
    b_entry(VLC_CODEC_VYUY, "Packed YUV 4:2:2, V:Y:U:Y"),
    a_entry(b"VYUY"),
    b_entry(VLC_CODEC_YUYV, "Packed YUV 4:2:2, Y:U:Y:V"),
    a_entry(b"YUY2"),
    a_entry(b"YUYV"),
    a_entry(b"YUNV"),
    a_entry(b"V422"),
    b_entry(VLC_CODEC_YUV2, "Packed YUV 4:2:2, Y:U:Y:V signed"),
    a_entry(b"yuv2"),
    a_entry(b"yuvu"),
    b_entry(VLC_CODEC_YVYU, "Packed YUV 4:2:2, Y:V:Y:U"),
    a_entry(b"YVYU"),
    b_entry(VLC_CODEC_Y211, "Packed YUV 2:1:1, Y:U:Y:V "),
    a_entry(b"Y211"),
    b_entry(VLC_CODEC_CYUV, "Creative Packed YUV 4:2:2, U:Y:V:Y, reverted"),
    a_entry(b"cyuv"),
    a_entry(b"CYUV"),
    b_entry(VLC_CODEC_V210, "10-bit 4:2:2 Component YCbCr"),
    a_entry(b"v210"),
    b_entry(VLC_CODEC_Y210, "Packed 10-bit YUV 4:2:2"),
    a_entry(b"Y210"),
    b_entry(VLC_CODEC_Y212, "Packed 12-bit YUV 4:2:2"),
    a_entry(b"Y212"),
    b_entry(VLC_CODEC_VUYA, "Packed YUV 4:4:4, V:U:Y:A"),
    a_entry(b"VUYA"),
    b_entry(VLC_CODEC_VUYX, "Packed YUV 4:4:4, V:U:Y:X"),
    a_entry(b"VUYX"),
    b_entry(VLC_CODEC_Y410, "Packed 10-bit YUV 4:4:4"),
    a_entry(b"Y410"),
    b_entry(VLC_CODEC_Y412, "Packed 12-bit YUV 4:4:4"),
    a_entry(b"Y412"),
    b_entry(VLC_CODEC_NV12, "Biplanar 4:2:0 Y/UV"),
    a_entry(b"NV12"),
    b_entry(VLC_CODEC_NV21, "Biplanar 4:2:0 Y/VU"),
    a_entry(b"NV21"),
    b_entry(VLC_CODEC_P010, "Biplanar 4:2:0 Y/VU 10-bit LE"),
    a_entry(b"P010"),
    b_entry(VLC_CODEC_P012, "Biplanar 4:2:0 Y/VU 12-bit LE"),
    a_entry(b"P012"),
    b_entry(VLC_CODEC_P016, "Biplanar 4:2:0 Y/VU 16-bit LE"),
    a_entry(b"P016"),
    b_entry(VLC_CODEC_NV16, "Biplanar 4:2:2 Y/UV"),
    a_entry(b"NV16"),
    b_entry(VLC_CODEC_NV61, "Biplanar 4:2:2 Y/VU"),
    a_entry(b"NV61"),
    b_entry(VLC_CODEC_P210, "Biplanar 4:2:2 Y/UV 10-bit LE"),
    a_entry(b"P210"),
    b_entry(VLC_CODEC_NV24, "Biplanar 4:4:4 Y/UV"),
    a_entry(b"NV24"),
    b_entry(VLC_CODEC_NV42, "Biplanar 4:4:4 Y/VU"),
    a_entry(b"NV42"),
    b_entry(VLC_CODEC_P410, "Biplanar 4:4:4 Y/UV 10-bit LE"),
    a_entry(b"P410"),
    b_entry(VLC_CODEC_I420_9L, "Planar 4:2:0 YUV 9-bit LE"),
    a_entry(b"I09L"),
    b_entry(VLC_CODEC_I420_9B, "Planar 4:2:0 YUV 9-bit BE"),
    a_entry(b"I09B"),
    b_entry(VLC_CODEC_I422_9L, "Planar 4:2:2 YUV 9-bit LE"),
    a_entry(b"I29L"),
    b_entry(VLC_CODEC_I422_9B, "Planar 4:2:2 YUV 9-bit BE"),
    a_entry(b"I29B"),
    b_entry(VLC_CODEC_I444_9L, "Planar 4:4:4 YUV 9-bit LE"),
    a_entry(b"I49L"),
    b_entry(VLC_CODEC_I444_9B, "Planar 4:4:4 YUV 9-bit BE"),
    a_entry(b"I49B"),
    b_entry(VLC_CODEC_I420_10L, "Planar 4:2:0 YUV 10-bit LE"),
    a_entry(b"I0AL"),
    b_entry(VLC_CODEC_I420_10B, "Planar 4:2:0 YUV 10-bit BE"),
    a_entry(b"I0AB"),
    b_entry(VLC_CODEC_I422_10L, "Planar 4:2:2 YUV 10-bit LE"),
    a_entry(b"I2AL"),
    b_entry(VLC_CODEC_I422_10B, "Planar 4:2:2 YUV 10-bit BE"),
    a_entry(b"I2AB"),
    b_entry(VLC_CODEC_I444_10L, "Planar 4:4:4 YUV 10-bit LE"),
    a_entry(b"I4AL"),
    b_entry(VLC_CODEC_I444_10B, "Planar 4:4:4 YUV 10-bit BE"),
    a_entry(b"I4AB"),
    b_entry(VLC_CODEC_I420_12L, "Planar 4:2:0 YUV 12-bit LE"),
    a_entry(b"I0CL"),
    b_entry(VLC_CODEC_I420_12B, "Planar 4:2:0 YUV 12-bit BE"),
    a_entry(b"I0CB"),
    b_entry(VLC_CODEC_I422_12L, "Planar 4:2:2 YUV 12-bit LE"),
    a_entry(b"I2CL"),
    b_entry(VLC_CODEC_I422_12B, "Planar 4:2:2 YUV 12-bit BE"),
    a_entry(b"I2CB"),
    b_entry(VLC_CODEC_I444_12L, "Planar 4:4:4 YUV 12-bit LE"),
    a_entry(b"I4CL"),
    b_entry(VLC_CODEC_I444_12B, "Planar 4:4:4 YUV 12-bit BE"),
    a_entry(b"I4CB"),
    b_entry(VLC_CODEC_I420_16L, "Planar 4:2:0 YUV 16-bit LE"),
    a_entry(b"I0FL"),
    b_entry(VLC_CODEC_I420_16B, "Planar 4:2:0 YUV 16-bit BE"),
    a_entry(b"I0FB"),
    b_entry(VLC_CODEC_I444_16L, "Planar 4:4:4 YUV 16-bit LE"),
    a_entry(b"I4FL"),
    b_entry(VLC_CODEC_I444_16B, "Planar 4:4:4 YUV 16-bit BE"),
    a_entry(b"I4FB"),
    b_entry(VLC_CODEC_XYZ_12L, "Packed XYZ 12-bit LE"),
    b_entry(VLC_CODEC_XYZ_12B, "Packed XYZ 12-bit BE"),
    a_entry(b"XY12"),
    b_entry(VLC_CODEC_INTERPLAY, "Interplay MVE Video"),
    a_entry(b"imve"),
    a_entry(b"INPV"),
    b_entry(VLC_CODEC_IDCIN, "Id Quake II CIN Video"),
    a_entry(b"IDCI"),
    b_entry(VLC_CODEC_4XM, "4X Technologies Video"),
    a_entry(b"4XMV"),
    a_entry(b"4xmv"),
    b_entry(VLC_CODEC_ROQ, "Id RoQ Video"),
    a_entry(b"RoQv"),
    b_entry(VLC_CODEC_MDEC, "PSX MDEC Video"),
    a_entry(b"MDEC"),
    b_entry(VLC_CODEC_VMDVIDEO, "Sierra VMD Video"),
    a_entry(b"VMDV"),
    a_entry(b"vmdv"),
    b_entry(VLC_CODEC_DIRAC, "Dirac"),
    a_entry(b"drac"),
    b_entry(VLC_CODEC_PNG, "PNG Image"),
    a_entry(b"png "),
    b_entry(VLC_CODEC_PPM, "PPM Image"),
    a_entry(b"ppm "),
    b_entry(VLC_CODEC_PGM, "PGM Image"),
    a_entry(b"pgm "),
    b_entry(VLC_CODEC_PGMYUV, "PGM YUV Image"),
    a_entry(b"pgmy"),
    b_entry(VLC_CODEC_PAM, "PAM Image"),
    a_entry(b"pam "),
    b_entry(VLC_CODEC_JPEGLS, "JPEG-LS"),
    a_entry(b"MJLS"),
    b_entry(VLC_CODEC_JPEG, "JPEG"),
    a_entry(b"jpeg"),
    a_entry(b"JPEG"),
    b_entry(VLC_CODEC_BPG, "BPG Image"),
    a_entry(b"BPG "),
    b_entry(VLC_CODEC_BMP, "BMP Image"),
    a_entry(b"bmp "),
    b_entry(VLC_CODEC_FARBFELD, "Farbfeld Image"),
    a_entry(b"farb"),
    b_entry(VLC_CODEC_TIFF, "TIFF Image"),
    a_entry(b"tiff"),
    b_entry(VLC_CODEC_GIF, "GIF Image"),
    a_entry(b"gif "),
    b_entry(VLC_CODEC_TARGA, "Truevision Targa Image"),
    a_entry(b"tga "),
    a_entry(b"mtga"),
    a_entry(b"MTGA"),
    b_entry(VLC_CODEC_SGI, "SGI Image"),
    a_entry(b"sgi "),
    b_entry(VLC_CODEC_SVG, "SVG Scalable Vector Graphics Image"),
    a_entry(b"svg "),
    b_entry(VLC_CODEC_PNM, "Portable Anymap Image"),
    a_entry(b"pnm "),
    b_entry(VLC_CODEC_PCX, "Personal Computer Exchange Image"),
    a_entry(b"pcx "),
    b_entry(VLC_CODEC_XWD, "X Window system raster image"),
    b_entry(VLC_CODEC_JPEG2000, "JPEG 2000 Image"),
    a_entry(b"JP2K"),
    a_entry(b"mjp2"),
    a_entry(b"MJP2"),
    a_entry(b"MJ2C"),
    a_entry(b"LJ2C"),
    a_entry(b"LJ2K"),
    b_entry(VLC_CODEC_WEBP, "WebP Image"),
    a_entry(b"WEBP"),
    b_entry(VLC_CODEC_LAGARITH, "Lagarith Lossless"),
    a_entry(b"LAGS"),
    b_entry(VLC_CODEC_MXPEG, "Mxpeg"),
    a_entry(b"MXPG"),
    b_entry(VLC_CODEC_CDXL, "Commodore CDXL video format"),
    a_entry(b"CDXL"),
    b_entry(VLC_CODEC_BMVVIDEO, "Discworld II BMV video"),
    a_entry(b"BMVV"),
    b_entry(VLC_CODEC_UTVIDEO, "Ut Video"),
    a_entry(b"ULRA"),
    a_entry(b"ULRG"),
    a_entry(b"ULY0"),
    a_entry(b"ULY2"),
    a_entry(b"ULY4"),
    a_entry(b"ULH0"),
    a_entry(b"ULH2"),
    a_entry(b"ULH4"),
    a_entry(b"UQY2"),
    a_entry(b"UQRA"),
    a_entry(b"UQRG"),
    b_entry(VLC_CODEC_VBLE, "VBLE Lossless"),
    a_entry(b"VBLE"),
    b_entry(VLC_CODEC_DXTORY, "Dxtory capture format"),
    a_entry(b"xtor"),
    b_entry(VLC_CODEC_MSS1, "Windows Media Video 7 Screen"),
    a_entry(b"MSS1"),
    a_entry(b"mss1"),
    b_entry(VLC_CODEC_MSS2, "Windows Media Video 9 Screen"),
    a_entry(b"MSS2"),
    a_entry(b"mss2"),
    b_entry(VLC_CODEC_MSA1, "Microsoft Application Screen Decoder 1"),
    a_entry(b"MSA1"),
    b_entry(VLC_CODEC_TSC2, "TechSmith Screen Codec 2"),
    a_entry(b"tsc2"),
    b_entry(VLC_CODEC_MTS2, "Microsoft Expression Encoder Screen"),
    a_entry(b"MTS2"),
    b_entry(VLC_CODEC_XAN_WC4, "Wing Commander IV Xan video"),
    a_entry(b"Xxan"),
    b_entry(VLC_CODEC_LCL_MSZH, "Loss-Less Codec Library AVImszh"),
    a_entry(b"MSZH"),
    b_entry(VLC_CODEC_LCL_ZLIB, "Loss-Less Codec Library AVIzlib"),
    a_entry(b"ZLIB"),
    b_entry(VLC_CODEC_THP, "GameCube THP video"),
    b_entry(VLC_CODEC_TXD, "RenderWare TXD"),
    b_entry(VLC_CODEC_ESCAPE124, "Escape 124 video"),
    b_entry(VLC_CODEC_KGV1, "Kega Game Video (KGV1)"),
    a_entry(b"KGV1"),
    b_entry(VLC_CODEC_CLLC, "Canopus Lossless"),
    a_entry(b"CLLC"),
    b_entry(VLC_CODEC_AURA, "Auravision Aura"),
    a_entry(b"AURA"),
    b_entry(VLC_CODEC_TMV, "8088flex TMV"),
    b_entry(VLC_CODEC_XAN_WC3, "Wing Commander III video"),
    b_entry(VLC_CODEC_WS_VQA, "Westwood Studios VQA"),
    b_entry(VLC_CODEC_MMVIDEO, "American Laser Games MM Video"),
    b_entry(VLC_CODEC_AVS, "Creature Shock AVS"),
    b_entry(VLC_CODEC_DSICINVIDEO, "Delphine CIN video"),
    b_entry(VLC_CODEC_TIERTEXSEQVIDEO, "Tiertex Limited SEQ video"),
    b_entry(VLC_CODEC_DXA, "Feeble Files/ScummVM DXA"),
    b_entry(VLC_CODEC_C93, "Interplay C93"),
    b_entry(VLC_CODEC_BETHSOFTVID, "Bethesda VID"),
    b_entry(VLC_CODEC_VB, "Beam Software VB"),
    b_entry(VLC_CODEC_RL2, "RL2 video"),
    b_entry(VLC_CODEC_BFI, "Brute Force & Ignorance (BFI) video"),
    b_entry(VLC_CODEC_CMV, "Electronic Arts CMV"),
    b_entry(VLC_CODEC_MOTIONPIXELS, "Sirius Publishing Motion Pixels"),
    b_entry(VLC_CODEC_TGV, "Electronic Arts TGV"),
    b_entry(VLC_CODEC_TGQ, "Electronic Arts TGQ"),
    b_entry(VLC_CODEC_TQI, "Electronic Arts TQI"),
    b_entry(VLC_CODEC_MAD, "Electronic Arts MAD"),
    b_entry(VLC_CODEC_ANM, "DeluxePaint animation"),
    b_entry(VLC_CODEC_YOP, "Psygnosis YOP"),
    b_entry(VLC_CODEC_JV, "Bitmap Brothers JV"),
    b_entry(VLC_CODEC_DFA, "Chronomaster DFA"),
    b_entry(VLC_CODEC_HNM4_VIDEO, "Cryo Interactive Entertainment HNM4"),
    b_entry(VLC_CODEC_CINEFORM, "CineForm"),
    b_entry(VLC_CODEC_SPEEDHQ, "NewTek SpeedHQ"),
    a_entry(b"SHQ0"),
    a_entry(b"SHQ1"),
    a_entry(b"SHQ2"),
    a_entry(b"SHQ3"),
    a_entry(b"SHQ4"),
    a_entry(b"SHQ5"),
    a_entry(b"SHQ7"),
    a_entry(b"SHQ9"),
    b_entry(VLC_CODEC_PIXLET, "Apple Pixlet"),
    a_entry(b"pxlt"),
    b_entry(VLC_CODEC_MAGICYUV, "MagicYUV lossless"),
    a_entry(b"M8RG"),
    a_entry(b"M8RA"),
    a_entry(b"M8G0"),
    a_entry(b"M8Y0"),
    a_entry(b"M8Y2"),
    a_entry(b"M8Y4"),
    a_entry(b"M8YA"),
    b_entry(VLC_CODEC_IMM4, "Infinity IMM4"),
    a_entry(b"IMM4"),
    b_entry(VLC_CODEC_IMM5, "Infinity IMM5"),
    a_entry(b"IMM5"),
    b_entry(VLC_CODEC_VDPAU_VIDEO, "VDPAU video"),
    b_entry(VLC_CODEC_VDPAU_OUTPUT, "VDPAU output"),
    b_entry(VLC_CODEC_VAAPI_420, "4:2:0 VAAPI opaque"),
    a_entry(b"VAOP"),
    b_entry(VLC_CODEC_VAAPI_420_10BPP, "4:2:0 10bits VAAPI opaque"),
    a_entry(b"VAO0"),
    b_entry(VLC_CODEC_VAAPI_420_12BPP, "4:2:0 12bits VAAPI opaque"),
    a_entry(b"VAO2"),
    b_entry(VLC_CODEC_VAAPI_422_10BPP, "4:2:2 10bits VAAPI opaque"),
    a_entry(b"VA20"),
    b_entry(VLC_CODEC_VAAPI_422_12BPP, "4:2:2 12bits VAAPI opaque"),
    a_entry(b"VA22"),
    b_entry(VLC_CODEC_VAAPI_444, "4:4:4 8bits VAAPI opaque"),
    a_entry(b"VA4P"),
    b_entry(VLC_CODEC_VAAPI_444_10BPP, "4:4:4 10bits VAAPI opaque"),
    a_entry(b"VA40"),
    b_entry(VLC_CODEC_VAAPI_444_12BPP, "4:4:4 12bits VAAPI opaque"),
    a_entry(b"VA42"),
    b_entry(VLC_CODEC_ANDROID_OPAQUE, "Android opaque"),
    a_entry(b"ANOP"),
    b_entry(VLC_CODEC_MMAL_OPAQUE, "MMAL opaque"),
    a_entry(b"MMAL"),
    b_entry(VLC_CODEC_D3D9_OPAQUE, "4:2:0 D3D9 opaque"),
    a_entry(b"DXA9"),
    b_entry(VLC_CODEC_D3D9_OPAQUE_10B, "4:2:0 10bits D3D9 opaque"),
    a_entry(b"DXA0"),
    b_entry(VLC_CODEC_D3D11_OPAQUE, "4:2:0 D3D11 opaque"),
    a_entry(b"DX11"),
    b_entry(VLC_CODEC_D3D11_OPAQUE_10B, "4:2:0 10bits D3D11 opaque"),
    a_entry(b"DX10"),
    b_entry(VLC_CODEC_D3D11_OPAQUE_RGBA, "RGBA D3D11 opaque"),
    a_entry(b"DXRG"),
    b_entry(VLC_CODEC_D3D11_OPAQUE_BGRA, "BGRA D3D11 opaque"),
    a_entry(b"DAGR"),
    b_entry(VLC_CODEC_D3D11_OPAQUE_ALPHA, "4:2:0 D3D11 opaque with alpha"),
    a_entry(b"DA11"),
    b_entry(VLC_CODEC_NVDEC_OPAQUE, "4:2:0 NVDEC opaque"),
    a_entry(b"NVD8"),
    b_entry(VLC_CODEC_NVDEC_OPAQUE_10B, "4:2:0 10bits NVDEC opaque"),
    a_entry(b"NVD0"),
    b_entry(VLC_CODEC_NVDEC_OPAQUE_16B, "4:2:0 16bits NVDEC opaque"),
    a_entry(b"NVD6"),
    b_entry(VLC_CODEC_NVDEC_OPAQUE_444, "4:4:4 NVDEC opaque"),
    a_entry(b"NV48"),
    b_entry(VLC_CODEC_NVDEC_OPAQUE_444_16B, "4:4:4 16bits NVDEC opaque"),
    a_entry(b"NV46"),
    b_entry(VLC_CODEC_AGM, "AmuseGraphics Movie"),
    a_entry(b"AGM0"),
    a_entry(b"AGM1"),
    a_entry(b"AGM2"),
    a_entry(b"AGM3"),
    a_entry(b"AGM4"),
    a_entry(b"AGM5"),
    a_entry(b"AGM6"),
    a_entry(b"AGM7"),
    b_entry(VLC_CODEC_NOTCHLC, "NotchLC"),
    b_entry(VLC_CODEC_RTP_VIDEO_RAW, "RTP raw video"),
    b_entry(VLC_CODEC_APV, "Advanced Professional Video (APV)"),
];

static P_LIST_AUDIO: &[ListEntry] = &[
    b_entry(VLC_CODEC_WMA1, "Windows Media Audio 1"),
    a_entry(b"WMA1"),
    a_entry(b"wma1"),
    b_entry(VLC_CODEC_WMA2, "Windows Media Audio 2"),
    a_entry(b"WMA2"),
    a_entry(b"wma2"),
    a_entry(b"wma "),
    b_entry(VLC_CODEC_WMAP, "Windows Media Audio Professional"),
    a_entry(b"WMAP"),
    a_entry(b"wmap"),
    b_entry(VLC_CODEC_WMAL, "Windows Media Audio Lossless"),
    a_entry(b"WMAL"),
    a_entry(b"wmal"),
    b_entry(VLC_CODEC_WMAS, "Windows Media Audio Voice (Speech)"),
    a_entry(b"WMAS"),
    a_entry(b"wmas"),
    b_entry(VLC_CODEC_DVAUDIO, "DV Audio"),
    a_entry(b"dvau"),
    a_entry(b"vdva"),
    a_entry(b"dvca"),
    a_entry(b"RADV"),
    b_entry(VLC_CODEC_MACE3, "MACE-3 Audio"),
    a_entry(b"MAC3"),
    b_entry(VLC_CODEC_MACE6, "MACE-6 Audio"),
    a_entry(b"MAC6"),
    b_entry(VLC_CODEC_MUSEPACK7, "MUSEPACK7 Audio"),
    a_entry(b"MPC "),
    b_entry(VLC_CODEC_MUSEPACK8, "MUSEPACK8 Audio"),
    a_entry(b"MPCK"),
    a_entry(b"MPC8"),
    b_entry(VLC_CODEC_RA_144, "RealAudio 1.0"),
    a_entry(b"14_4"),
    a_entry(b"lpcJ"),
    b_entry(VLC_CODEC_RA_288, "RealAudio 2.0"),
    a_entry(b"28_8"),
    b_entry(VLC_CODEC_SIPR, "RealAudio Sipr"),
    a_entry(b"sipr"),
    b_entry(VLC_CODEC_MPGA, "MPEG Audio layer 1/2"),
    a_entry(b"mpga"),
    a_entry(b"mp2a"),
    a_entry(b".mp1"),
    a_entry(b".mp2"),
    a_entry(b"LAME"),
    a_entry(b"ms\x00\x50"),
    a_entry(b"ms\x00\x55"),
    b_entry(VLC_CODEC_MP3, "MPEG Audio layer 3"),
    a_entry(b"mp3 "),
    a_entry(b".mp3"),
    a_entry(b"MP3 "),
    b_entry(VLC_CODEC_A52, "Audio Coding 3 (AC-3)"),
    a_entry(b"a52 "),
    a_entry(b"a52b"),
    a_entry(b"ac-3"),
    a_entry(b"sac3"),
    a_entry(b"ms\x20\x00"),
    b_entry(VLC_CODEC_EAC3, "Enhanced Audio Coding 3 (E-AC-3)"),
    a_entry(b"ec-3"),
    b_entry(VLC_CODEC_AC4, "Audio Coding 4 (AC-4)"),
    b_entry(VLC_CODEC_DTS, "DTS Audio"),
    a_entry(b"dts "),
    a_entry(b"DTS "),
    a_entry(b"dtsb"),
    a_entry(b"dtsc"),
    e_entry(b"dtse", "DTS Express"),
    e_entry(b"dtsh", "DTS-HD High Resolution Audio"),
    e_entry(b"dtsl", "DTS-HD Lossless"),
    a_entry(b"ms\x20\x01"),
    b_entry(VLC_CODEC_MP4A, "MPEG AAC Audio"),
    a_entry(b"mp4a"),
    a_entry(b"aac "),
    a_entry(b"AACL"),
    a_entry(b"AACH"),
    a_entry(b"AACP"),
    b_entry(VLC_CODEC_MPEGH, "MPEG-H Audio"),
    a_entry(b"mha1"),
    a_entry(b"mha2"),
    a_entry(b"mhm1"),
    a_entry(b"mhm2"),
    b_entry(VLC_CODEC_ALS, "MPEG-4 Audio Lossless (ALS)"),
    a_entry(b"als "),
    b_entry(VLC_CODEC_ADPCM_4XM, "4X Technologies Audio"),
    a_entry(b"4xma"),
    b_entry(VLC_CODEC_ADPCM_EA, "EA ADPCM Audio"),
    a_entry(b"ADEA"),
    b_entry(VLC_CODEC_INTERPLAY_DPCM, "Interplay DPCM Audio"),
    a_entry(b"idpc"),
    b_entry(VLC_CODEC_ROQ_DPCM, "Id RoQ DPCM Audio"),
    a_entry(b"RoQa"),
    b_entry(VLC_CODEC_DSICINAUDIO, "Delphine CIN Audio"),
    a_entry(b"DCIA"),
    b_entry(VLC_CODEC_ADPCM_XA, "PSX XA ADPCM Audio"),
    a_entry(b"xa  "),
    b_entry(VLC_CODEC_ADPCM_ADX, "ADX ADPCM Audio"),
    a_entry(b"adx "),
    b_entry(VLC_CODEC_ADPCM_IMA_WS, "Westwood IMA ADPCM audio"),
    a_entry(b"AIWS"),
    b_entry(VLC_CODEC_ADPCM_MS, "MS ADPCM audio"),
    a_entry(b"ms\x00\x02"),
    b_entry(VLC_CODEC_VMDAUDIO, "Sierra VMD Audio"),
    a_entry(b"vmda"),
    b_entry(VLC_CODEC_ADPCM_G726, "G.726 ADPCM Audio"),
    a_entry(b"g726"),
    b_entry(VLC_CODEC_ADPCM_G726_LE, "G.726 ADPCM Audio (little-endian)"),
    a_entry(b"g72s"),
    b_entry(VLC_CODEC_ADPCM_G722, "G.722 ADPCM Audio"),
    a_entry(b"g722"),
    b_entry(VLC_CODEC_ADPCM_SWF, "Flash ADPCM Audio"),
    a_entry(b"SWFa"),
    b_entry(VLC_CODEC_ADPCM_IMA_WAV, "IMA WAV ADPCM Audio"),
    a_entry(b"ms\x00\x11"),
    b_entry(VLC_CODEC_ADPCM_IMA_AMV, "IMA AMV ADPCM Audio"),
    a_entry(b"imav"),
    b_entry(VLC_CODEC_ADPCM_IMA_QT, "IMA QT ADPCM Audio"),
    a_entry(b"ima4"),
    b_entry(VLC_CODEC_ADPCM_YAMAHA, "Yamaha ADPCM Audio"),
    a_entry(b"ms\x00\x20"),
    b_entry(VLC_CODEC_ADPCM_DK3, "Duck DK3 ADPCM"),
    a_entry(b"ms\x00\x62"),
    b_entry(VLC_CODEC_ADPCM_DK4, "Duck DK4 ADPCM"),
    a_entry(b"ms\x00\x61"),
    b_entry(VLC_CODEC_ADPCM_THP, "GameCube THP ADPCM"),
    b_entry(VLC_CODEC_ADPCM_XA_EA, "EA-XA ADPCM"),
    a_entry(b"XAJ\x00"),
    b_entry(VLC_CODEC_AMR_NB, "AMR narrow band"),
    a_entry(b"samr"),
    b_entry(VLC_CODEC_AMR_WB, "AMR wide band"),
    a_entry(b"sawb"),
    b_entry(VLC_CODEC_FLAC, "FLAC (Free Lossless Audio Codec)"),
    a_entry(b"flac"),
    b_entry(VLC_CODEC_ALAC, "Apple Lossless Audio Codec"),
    a_entry(b"alac"),
    b_entry(VLC_CODEC_QDM2, "QDM2 Audio"),
    a_entry(b"QDM2"),
    b_entry(VLC_CODEC_QDMC, "QDMC Audio"),
    a_entry(b"QDMC"),
    b_entry(VLC_CODEC_QOA, "Quite OK Audio Format"),
    a_entry(b"qoaf"),
    b_entry(VLC_CODEC_COOK, "Cook Audio"),
    a_entry(b"cook"),
    b_entry(VLC_CODEC_TTA, "The Lossless True Audio"),
    a_entry(b"TTA1"),
    b_entry(VLC_CODEC_SHORTEN, "Shorten Lossless Audio"),
    a_entry(b"shn "),
    a_entry(b"shrn"),
    b_entry(VLC_CODEC_WAVPACK, "WavPack"),
    a_entry(b"WVPK"),
    a_entry(b"wvpk"),
    b_entry(VLC_CODEC_GSM, "GSM Audio"),
    a_entry(b"gsm "),
    b_entry(VLC_CODEC_GSM_MS, "Microsoft GSM Audio"),
    a_entry(b"agsm"),
    b_entry(VLC_CODEC_ATRAC1, "atrac 1"),
    a_entry(b"atr1"),
    b_entry(VLC_CODEC_ATRAC3, "atrac 3"),
    a_entry(b"atrc"),
    a_entry(b"\x70\x02\x00\x00"),
    b_entry(VLC_CODEC_ATRAC3P, "atrac 3+"),
    a_entry(b"atrp"),
    b_entry(VLC_CODEC_ATRAC3AL, "atrac 3 advanced lossless"),
    a_entry(b"atrl"),
    b_entry(VLC_CODEC_ATRAC3PAL, "atrac 3+ advanced lossless"),
    a_entry(b"atpl"),
    b_entry(VLC_CODEC_ATRAC9, "atrac 9"),
    a_entry(b"atr9"),
    b_entry(VLC_CODEC_IMC, "IMC"),
    a_entry(b"\x01\x04\x00\x00"),
    b_entry(VLC_CODEC_TRUESPEECH, "TrueSpeech"),
    a_entry(b"\x22\x00\x00\x00"),
    b_entry(VLC_CODEC_NELLYMOSER, "NellyMoser ASAO"),
    a_entry(b"NELL"),
    a_entry(b"nmos"),
    b_entry(VLC_CODEC_APE, "Monkey's Audio"),
    a_entry(b"APE "),
    b_entry(VLC_CODEC_MLP, "MLP/TrueHD Audio"),
    a_entry(b"mlp "),
    b_entry(VLC_CODEC_TRUEHD, "TrueHD Audio"),
    a_entry(b"trhd"),
    b_entry(VLC_CODEC_QCELP, "QCELP Audio"),
    a_entry(b"Qclp"),
    a_entry(b"Qclq"),
    a_entry(b"sqcp"),
    b_entry(VLC_CODEC_CODEC2, "Codec 2 Audio"),
    b_entry(VLC_CODEC_SPEEX, "Speex Audio"),
    a_entry(b"spx "),
    a_entry(b"spxr"),
    b_entry(VLC_CODEC_VORBIS, "Vorbis Audio"),
    a_entry(b"vorb"),
    a_entry(b"vor1"),
    b_entry(VLC_CODEC_OPUS, "Opus Audio"),
    a_entry(b"Opus"),
    a_entry(b"opus"),
    b_entry(VLC_CODEC_302M, "302M Audio"),
    a_entry(b"302m"),
    b_entry(VLC_CODEC_DVD_LPCM, "DVD LPCM Audio"),
    a_entry(b"lpcm"),
    b_entry(VLC_CODEC_DVDA_LPCM, "DVD-Audio LPCM Audio"),
    a_entry(b"apcm"),
    b_entry(VLC_CODEC_BD_LPCM, "BD LPCM Audio"),
    a_entry(b"bpcm"),
    b_entry(VLC_CODEC_SDDS, "SDDS Audio"),
    a_entry(b"sdds"),
    a_entry(b"sddb"),
    b_entry(VLC_CODEC_MIDI, "MIDI Audio"),
    a_entry(b"MIDI"),
    b_entry(VLC_CODEC_RALF, "RealAudio Lossless"),
    a_entry(b"LSD:"),
    b_entry(VLC_CODEC_G723_1, "G.723.1 Audio"),
    a_entry(b"g72\x31"),
    b_entry(VLC_CODEC_S8, "PCM S8"),
    a_entry(b"s8  "),
    b_entry(VLC_CODEC_U8, "PCM U8"),
    a_entry(b"u8  "),
    b_entry(VLC_CODEC_S16L, "PCM S16 LE"),
    a_entry(b"s16l"),
    b_entry(VLC_CODEC_S16L_PLANAR, "PCM S16 LE planar"),
    b_entry(VLC_CODEC_S16B, "PCM S16 BE"),
    a_entry(b"s16b"),
    b_entry(VLC_CODEC_U16L, "PCM U16 LE"),
    a_entry(b"u16l"),
    b_entry(VLC_CODEC_U16B, "PCM U16 BE"),
    a_entry(b"u16b"),
    b_entry(VLC_CODEC_S20B, "PCM S20 BE"),
    b_entry(VLC_CODEC_S24L, "PCM S24 LE"),
    a_entry(b"s24l"),
    a_entry(b"42ni"),
    b_entry(VLC_CODEC_S24B, "PCM S24 BE"),
    a_entry(b"s24b"),
    a_entry(b"in24"),
    b_entry(VLC_CODEC_U24L, "PCM U24 LE"),
    a_entry(b"u24l"),
    b_entry(VLC_CODEC_U24B, "PCM U24 BE"),
    a_entry(b"u24b"),
    b_entry(VLC_CODEC_S24L32, "PCM S24 in 32 LE"),
    b_entry(VLC_CODEC_S24B32, "PCM S24 in 32 BE"),
    b_entry(VLC_CODEC_S32L, "PCM S32 LE"),
    a_entry(b"s32l"),
    a_entry(b"23ni"),
    b_entry(VLC_CODEC_S32B, "PCM S32 BE"),
    a_entry(b"s32b"),
    a_entry(b"in32"),
    b_entry(VLC_CODEC_U32L, "PCM U32 LE"),
    a_entry(b"u32l"),
    b_entry(VLC_CODEC_U32B, "PCM U32 BE"),
    a_entry(b"u32b"),
    b_entry(VLC_CODEC_ALAW, "PCM ALAW"),
    a_entry(b"alaw"),
    b_entry(VLC_CODEC_MULAW, "PCM MU-LAW"),
    a_entry(b"mlaw"),
    a_entry(b"ulaw"),
    b_entry(VLC_CODEC_DAT12, "12 bits DAT audio"),
    b_entry(VLC_CODEC_S24DAUD, "PCM DAUD"),
    a_entry(b"daud"),
    b_entry(VLC_CODEC_F32L, "32 bits float LE"),
    a_entry(b"f32l"),
    a_entry(b"fl32"),
    b_entry(VLC_CODEC_F32B, "32 bits float BE"),
    a_entry(b"f32b"),
    b_entry(VLC_CODEC_F64L, "64 bits float LE"),
    a_entry(b"f64l"),
    b_entry(VLC_CODEC_F64B, "64 bits float BE"),
    a_entry(b"f64b"),
    b_entry(VLC_CODEC_TWINVQ, "TwinVQ"),
    a_entry(b"TWIN"),
    b_entry(VLC_CODEC_BMVAUDIO, "Discworld II BMV audio"),
    a_entry(b"BMVA"),
    b_entry(VLC_CODEC_ULEAD_DV_AUDIO_NTSC, "Ulead DV audio NTSC"),
    a_entry(b"ms\x02\x15"),
    b_entry(VLC_CODEC_ULEAD_DV_AUDIO_PAL, "Ulead DV audio PAL"),
    a_entry(b"ms\x02\x16"),
    b_entry(VLC_CODEC_INDEO_AUDIO, "Indeo Audio Coder"),
    a_entry(b"ms\x04\x02"),
    b_entry(VLC_CODEC_TAK, "TAK (Tom's lossless Audio Kompressor)"),
    b_entry(VLC_CODEC_SMACKAUDIO, "Smacker audio"),
    b_entry(VLC_CODEC_ADPCM_IMA_EA_SEAD, "ADPCM IMA Electronic Arts SEAD"),
    b_entry(VLC_CODEC_ADPCM_EA_R1, "ADPCM Electronic Arts R1"),
    b_entry(VLC_CODEC_ADPCM_EA_R3, "ADPCM Electronic Arts R3"),
    b_entry(VLC_CODEC_ADPCM_IMA_APC, "ADPCM APC"),
    b_entry(VLC_CODEC_DSD_LSBF, "DSD (Direct Stream Digital) LSB first"),
    b_entry(VLC_CODEC_DSD_MSBF, "DSD (Direct Stream Digital) MSB first"),
    b_entry(
        VLC_CODEC_DSD_LSBF_PLANAR,
        "DSD (Direct Stream Digital) LSB first, planar",
    ),
    b_entry(
        VLC_CODEC_DSD_MSBF_PLANAR,
        "DSD (Direct Stream Digital) MSB first, planar",
    ),
    b_entry(VLC_CODEC_DFPWM, "DFPWM1a audio"),
];

static P_LIST_SPU: &[ListEntry] = &[
    b_entry(VLC_CODEC_SPU, "DVD Subtitles"),
    a_entry(b"spu "),
    a_entry(b"spub"),
    b_entry(VLC_CODEC_DVBS, "DVB Subtitles"),
    a_entry(b"dvbs"),
    b_entry(VLC_CODEC_SUBT, "Text subtitles with various tags"),
    a_entry(b"subt"),
    b_entry(VLC_CODEC_XSUB, "DivX XSUB subtitles"),
    a_entry(b"XSUB"),
    a_entry(b"xsub"),
    a_entry(b"DXSB"),
    a_entry(b"DXSA"),
    b_entry(VLC_CODEC_SSA, "SubStation Alpha subtitles"),
    a_entry(b"ssa "),
    b_entry(VLC_CODEC_TEXT, "Plain text subtitles"),
    a_entry(b"TEXT"),
    b_entry(VLC_CODEC_TELETEXT, "Teletext"),
    a_entry(b"telx"),
    b_entry(VLC_CODEC_KATE, "Kate subtitles"),
    a_entry(b"kate"),
    b_entry(VLC_CODEC_CMML, "CMML annotations/metadata"),
    a_entry(b"cmml"),
    b_entry(VLC_CODEC_ITU_T140, "ITU T.140 subtitles"),
    a_entry(b"t140"),
    b_entry(VLC_CODEC_USF, "USF subtitles"),
    a_entry(b"usf "),
    b_entry(VLC_CODEC_OGT, "OGT subtitles"),
    a_entry(b"ogt "),
    b_entry(VLC_CODEC_CVD, "CVD subtitles"),
    a_entry(b"cvd "),
    b_entry(VLC_CODEC_ARIB_A, "ARIB subtitles (A-profile)"),
    a_entry(b"arba"),
    b_entry(VLC_CODEC_ARIB_C, "ARIB subtitles (C-profile)"),
    a_entry(b"arbc"),
    b_entry(VLC_CODEC_BD_PG, "BD PGS subtitles"),
    a_entry(b"bdpg"),
    b_entry(VLC_CODEC_BD_TEXT, "BD Text subtitles"),
    a_entry(b"bdtx"),
    b_entry(VLC_CODEC_EBU_STL, "EBU STL subtitles"),
    a_entry(b"STL "),
    b_entry(VLC_CODEC_SCTE_27, "SCTE-27 subtitles"),
    a_entry(b"SC27"),
    b_entry(VLC_CODEC_CEA608, "EIA-608 subtitles"),
    a_entry(b"cc1 "),
    a_entry(b"cc2 "),
    a_entry(b"cc3 "),
    a_entry(b"cc4 "),
    b_entry(VLC_CODEC_TTML, "TTML subtitles"),
    a_entry(b"ttml"),
    b_entry(VLC_CODEC_TTML_TS, "TTML subtitles (EN.303.560)"),
    b_entry(VLC_CODEC_WEBVTT, "WEBVTT subtitles"),
];

static TABLES_VIDEO: LazyLock<CategoryTables> = LazyLock::new(|| build_category_tables(P_LIST_VIDEO));
static TABLES_AUDIO: LazyLock<CategoryTables> = LazyLock::new(|| build_category_tables(P_LIST_AUDIO));
static TABLES_SPU: LazyLock<CategoryTables> = LazyLock::new(|| build_category_tables(P_LIST_SPU));

fn lookup_in_table(fourcc: VlcFourcc, tables: &CategoryTables) -> Option<(VlcFourcc, &'static str)> {
    let key = fourcc.to_bytes();
    let mut resolved = fourcc;

    if let Ok(idx) = tables.mappings.binary_search_by(|m| m.alias.cmp(&key)) {
        let mapped = tables.mappings[idx].fourcc;
        if let Ok(desc_idx) = tables.descs.binary_search_by(|d| d.alias.cmp(&key)) {
            return Some((mapped, tables.descs[desc_idx].desc));
        }
        resolved = mapped;
    }

    let resolved_key = resolved.to_bytes();
    tables
        .descs
        .binary_search_by(|d| d.alias.cmp(&resolved_key))
        .ok()
        .map(|desc_idx| (resolved, tables.descs[desc_idx].desc))
}

fn lookup_video(fourcc: VlcFourcc) -> Option<(VlcFourcc, &'static str)> {
    lookup_in_table(fourcc, &TABLES_VIDEO)
}

fn lookup_audio(fourcc: VlcFourcc) -> Option<(VlcFourcc, &'static str)> {
    lookup_in_table(fourcc, &TABLES_AUDIO)
}

fn lookup_spu(fourcc: VlcFourcc) -> Option<(VlcFourcc, &'static str)> {
    lookup_in_table(fourcc, &TABLES_SPU)
}

fn lookup_cat(fourcc: VlcFourcc, cat: EsCategory) -> Option<(VlcFourcc, &'static str)> {
    match cat {
        EsCategory::Video => lookup_video(fourcc),
        EsCategory::Audio => lookup_audio(fourcc),
        EsCategory::Spu => lookup_spu(fourcc),
        EsCategory::Unknown | EsCategory::Data => lookup_video(fourcc)
            .or_else(|| lookup_audio(fourcc))
            .or_else(|| lookup_spu(fourcc)),
    }
}

/// Returns the canonical codec associated with a FourCC within an ES category.
///
/// If not found, returns the given `fourcc`.
pub fn vlc_fourcc_GetCodec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    lookup_cat(fourcc, cat).map_or(fourcc, |(codec, _)| codec)
}

/// Returns the canonical codec associated with a FourCC string (up to 4 bytes,
/// right-padded with ASCII spaces if shorter than 4 bytes).
///
/// Returns `VlcFourcc(0)` if `psz_fourcc` is longer than 4 bytes.
pub fn vlc_fourcc_GetCodecFromString(cat: EsCategory, psz_fourcc: &str) -> VlcFourcc {
    let bytes = psz_fourcc.as_bytes();
    if bytes.len() > 4 {
        return VlcFourcc(0);
    }
    let fcc = vlc_fourcc(
        bytes.first().copied().unwrap_or(0),
        bytes.get(1).copied().unwrap_or(b' '),
        bytes.get(2).copied().unwrap_or(b' '),
        bytes.get(3).copied().unwrap_or(b' '),
    );
    vlc_fourcc_GetCodec(cat, fcc)
}

/// Converts raw QuickTime/PCM audio FourCCs (`aflt`, `araw`, `twos`, `sowt`)
/// with bit depth `i_bits` to canonical audio PCM codecs.
///
/// Returns `VlcFourcc(0)` if `i_bits` is incompatible for those raw FourCCs,
/// or delegates to [`vlc_fourcc_GetCodec`] for all other FourCCs.
pub fn vlc_fourcc_GetCodecAudio(i_fourcc: VlcFourcc, i_bits: i32) -> VlcFourcc {
    if i_fourcc == vlc_fourcc(b'a', b'f', b'l', b't') {
        return match i_bits {
            25..=32 => VLC_CODEC_FL32,
            57..=64 => VLC_CODEC_FL64,
            _ => VlcFourcc(0),
        };
    }
    if i_fourcc == vlc_fourcc(b'a', b'r', b'a', b'w') {
        return match i_bits {
            1..=8 => VLC_CODEC_U8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }
    if i_fourcc == vlc_fourcc(b't', b'w', b'o', b's') {
        return match i_bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16B,
            17..=24 => VLC_CODEC_S24B,
            25..=32 => VLC_CODEC_S32B,
            _ => VlcFourcc(0),
        };
    }
    if i_fourcc == vlc_fourcc(b's', b'o', b'w', b't') {
        return match i_bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }
    vlc_fourcc_GetCodec(EsCategory::Audio, i_fourcc)
}

/// Returns the human-readable description of a FourCC within an ES category,
/// or `""` if unknown.
pub fn vlc_fourcc_GetDescription(cat: EsCategory, fourcc: VlcFourcc) -> &'static str {
    lookup_cat(fourcc, cat).map_or("", |(_, desc)| desc)
}

// ---------------------------------------------------------------------------
// Chroma Descriptions (from src/misc/fourcc.c & include/vlc_fourcc.h)
// ---------------------------------------------------------------------------

/// Chroma subtype (`enum vlc_chroma_subtype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcChromaSubtype {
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

/// Subsampling ratio for a single chroma plane.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcChromaPlaneRatio {
    pub w: VlcRational,
    pub h: VlcRational,
}

const ZERO_PLANE: VlcChromaPlaneRatio = VlcChromaPlaneRatio {
    w: VlcRational::new(0, 0),
    h: VlcRational::new(0, 0),
};

/// Chroma layout description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: VlcChromaSubtype,
    pub plane_count: u32,
    pub p: [VlcChromaPlaneRatio; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
    pub color_bits: f32,
}

const fn planar(
    fcc: VlcFourcc,
    subtype: VlcChromaSubtype,
    n: u32,
    w_den: u32,
    h_den: u32,
    bits: u32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc,
        subtype,
        plane_count: n,
        p: [
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, 1),
                h: VlcRational::new(1, 1),
            },
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, w_den),
                h: VlcRational::new(1, h_den),
            },
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, w_den),
                h: VlcRational::new(1, h_den),
            },
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, 1),
                h: VlcRational::new(1, 1),
            },
        ],
        pixel_size: (bits + 7) / 8,
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn planar_8(
    fcc: VlcFourcc,
    subtype: VlcChromaSubtype,
    n: u32,
    w_den: u32,
    h_den: u32,
) -> VlcChromaDescription {
    planar(fcc, subtype, n, w_den, h_den, 8)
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
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, 1),
                h: VlcRational::new(1, 1),
            },
            VlcChromaPlaneRatio {
                w: VlcRational::new(2, w_den),
                h: VlcRational::new(1, h_den),
            },
            ZERO_PLANE,
            ZERO_PLANE,
        ],
        pixel_size: (bits + 7) / 8,
        pixel_bits: bits,
        color_bits: bits as f32,
    }
}

const fn packed_fmt(
    fcc: VlcFourcc,
    subtype: VlcChromaSubtype,
    size: u32,
    bits: u32,
    color_bits: f32,
) -> VlcChromaDescription {
    VlcChromaDescription {
        fcc,
        subtype,
        plane_count: 1,
        p: [
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, 1),
                h: VlcRational::new(1, 1),
            },
            ZERO_PLANE,
            ZERO_PLANE,
            ZERO_PLANE,
        ],
        pixel_size: size,
        pixel_bits: bits,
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
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, 1),
                h: VlcRational::new(1, 1),
            },
            ZERO_PLANE,
            ZERO_PLANE,
            ZERO_PLANE,
        ],
        pixel_size: 0,
        pixel_bits: 0,
        color_bits,
    }
}

static P_LIST_CHROMA_DESCRIPTION: &[VlcChromaDescription] = &[
    planar_8(VLC_CODEC_I411, VlcChromaSubtype::Yuv411, 3, 4, 1),
    planar_8(VLC_CODEC_I410, VlcChromaSubtype::Yuv411, 3, 4, 4),
    planar_8(VLC_CODEC_I420, VlcChromaSubtype::Yuv420, 3, 2, 2),
    planar_8(VLC_CODEC_YV12, VlcChromaSubtype::Yuv420, 3, 2, 2),
    semiplanar(VLC_CODEC_NV12, VlcChromaSubtype::Yuv420, 2, 2, 8),
    semiplanar(VLC_CODEC_NV21, VlcChromaSubtype::Yuv420, 2, 2, 8),
    planar_8(VLC_CODEC_I422, VlcChromaSubtype::Yuv422, 3, 2, 1),
    semiplanar(VLC_CODEC_NV16, VlcChromaSubtype::Yuv422, 2, 1, 8),
    semiplanar(VLC_CODEC_NV61, VlcChromaSubtype::Yuv422, 2, 1, 8),
    planar_8(VLC_CODEC_I440, VlcChromaSubtype::Yuv440, 3, 1, 2),
    planar_8(VLC_CODEC_I444, VlcChromaSubtype::Yuv444, 3, 1, 1),
    semiplanar(VLC_CODEC_NV24, VlcChromaSubtype::Yuv444, 1, 1, 8),
    semiplanar(VLC_CODEC_NV42, VlcChromaSubtype::Yuv444, 1, 1, 8),
    planar_8(VLC_CODEC_YUVA, VlcChromaSubtype::Yuv444, 4, 1, 1),
    planar_8(VLC_CODEC_YUV420A, VlcChromaSubtype::Yuv420, 4, 2, 2),
    planar_8(VLC_CODEC_YUV422A, VlcChromaSubtype::Yuv422, 4, 2, 1),
    planar_8(VLC_CODEC_GBR_PLANAR, VlcChromaSubtype::Rgb, 3, 1, 1),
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
    planar_8(VLC_CODEC_GBRA_PLANAR, VlcChromaSubtype::Rgb, 4, 1, 1),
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
            VlcChromaPlaneRatio {
                w: VlcRational::new(1, 4),
                h: VlcRational::new(1, 1),
            },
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

/// Returns a [`VlcChromaDescription`] describing the requested FourCC, or `None` if not found.
pub fn vlc_fourcc_GetChromaDescription(i_fourcc: VlcFourcc) -> Option<&'static VlcChromaDescription> {
    P_LIST_CHROMA_DESCRIPTION
        .iter()
        .find(|desc| desc.fcc == i_fourcc)
}

/// Returns `true` if the chroma description represents a YUV format.
#[inline]
pub const fn vlc_chroma_description_IsYUV(desc: &VlcChromaDescription) -> bool {
    matches!(
        desc.subtype,
        VlcChromaSubtype::Yuv444
            | VlcChromaSubtype::Yuv440
            | VlcChromaSubtype::Yuv422
            | VlcChromaSubtype::Yuv420
            | VlcChromaSubtype::Yuv410
            | VlcChromaSubtype::Yuv411
            | VlcChromaSubtype::Yuv211
    )
}

/// Returns `true` if the given FourCC is a known YUV chroma.
#[inline]
pub fn vlc_fourcc_IsYUV(fcc: VlcFourcc) -> bool {
    vlc_fourcc_GetChromaDescription(fcc).is_some_and(vlc_chroma_description_IsYUV)
}

/// Returns the average usable bits per pixel for a chroma (0 for opaque or unknown chromas).
#[inline]
pub fn vlc_fourcc_GetChromaBPP(fourcc: VlcFourcc) -> u32 {
    let Some(desc) = vlc_fourcc_GetChromaDescription(fourcc) else {
        return 0;
    };
    if desc.plane_count == 0 {
        return 0;
    }

    let mut bpp: u32 = 0;
    for plane in 0..(desc.plane_count as usize).min(4) {
        let p = desc.p[plane];
        let denom = p.h.den.saturating_mul(p.w.den);
        if denom > 0 {
            bpp += 2 * desc.pixel_bits * p.h.num * p.w.num / denom;
        }
    }
    bpp / 2
}

// ---------------------------------------------------------------------------
// Chroma Conversion Fallback Ranking (GetFallback / GetYUVFallback / GetRGBFallback)
// ---------------------------------------------------------------------------

const CHROMA_CONV_ONLY_YUV: i32 = 0x1;
const CHROMA_CONV_ONLY_RGB: i32 = 0x2;

#[inline]
fn subtype_color_ratio(subtype: VlcChromaSubtype) -> f32 {
    match subtype {
        VlcChromaSubtype::Yuv444 | VlcChromaSubtype::Rgb => 1.0,
        VlcChromaSubtype::Yuv422 => 0.67,
        VlcChromaSubtype::Yuv440 => 0.5,
        VlcChromaSubtype::Yuv420 => 0.5,
        VlcChromaSubtype::Yuv411 => 0.33,
        VlcChromaSubtype::Yuv410 => 0.25,
        VlcChromaSubtype::Yuv211 | VlcChromaSubtype::Other => 0.2,
        VlcChromaSubtype::Grey => 0.1,
    }
}

fn chroma_bits(desc: &VlcChromaDescription, width: u32, height: u32) -> u64 {
    let w = width as u64;
    let h = height as u64;
    if desc.plane_count == 0 {
        let cb = desc.color_bits as f64;
        return match desc.subtype {
            VlcChromaSubtype::Other => 0,
            VlcChromaSubtype::Yuv444 => ((w * h * 3) as f64 * cb) as u64,
            VlcChromaSubtype::Yuv440 | VlcChromaSubtype::Yuv422 => {
                ((w * h * 2) as f64 * cb) as u64
            }
            VlcChromaSubtype::Yuv420 | VlcChromaSubtype::Yuv411 => {
                ((w * h) as f64 * 1.5 * cb) as u64
            }
            VlcChromaSubtype::Yuv410 => ((w * h) as f64 * 1.125 * cb) as u64,
            VlcChromaSubtype::Yuv211 | VlcChromaSubtype::Grey => ((w * h) as f64 * cb) as u64,
            VlcChromaSubtype::Rgb => ((w * h * 4) as f64 * cb) as u64,
        };
    }

    let mut total_bits: u64 = 0;
    for plane in 0..(desc.plane_count as usize).min(4) {
        let rw = desc.p[plane].w;
        let rh = desc.p[plane].h;
        if rw.den == 0 || rh.den == 0 {
            continue;
        }
        let plane_width = w * rw.num as u64 / rw.den as u64;
        let plane_height = h * rh.num as u64 / rh.den as u64;
        total_bits += plane_width * plane_height * desc.pixel_bits as u64;
    }
    total_bits
}

fn compare_chroma_descs(in_desc: &VlcChromaDescription, out_desc: &VlcChromaDescription) -> f32 {
    let bits_ratio = if in_desc.color_bits == 0.0 || out_desc.color_bits == 0.0 {
        1.0
    } else {
        (out_desc.color_bits / in_desc.color_bits).min(1.0)
    };

    if in_desc.subtype == out_desc.subtype {
        return bits_ratio;
    }

    let mut color_ratio =
        (subtype_color_ratio(out_desc.subtype) / subtype_color_ratio(in_desc.subtype)).min(1.0);

    let in_is_yuv = vlc_chroma_description_IsYUV(in_desc);
    let out_is_yuv = vlc_chroma_description_IsYUV(out_desc);
    if in_desc.plane_count != 0
        && out_desc.plane_count != 0
        && (in_is_yuv || out_is_yuv)
        && (in_is_yuv != out_is_yuv)
    {
        color_ratio *= 0.9;
    }

    color_ratio * bits_ratio
}

fn get_fallback(i_fourcc: VlcFourcc, flags: i32) -> Vec<VlcFourcc> {
    let Some(in_desc) = vlc_fourcc_GetChromaDescription(i_fourcc) else {
        return Vec::new();
    };

    const REF_W: u32 = 3840;
    const REF_H: u32 = 2160;
    let in_bits = chroma_bits(in_desc, REF_W, REF_H);

    #[derive(Copy, Clone)]
    struct Candidate {
        fcc: VlcFourcc,
        quality: u32,
        cost: u32,
    }

    let mut candidates: Vec<Candidate> = Vec::new();
    for out_desc in P_LIST_CHROMA_DESCRIPTION {
        if out_desc.fcc == i_fourcc || out_desc.plane_count == 0 {
            continue;
        }
        if (flags & CHROMA_CONV_ONLY_YUV) != 0 && !vlc_chroma_description_IsYUV(out_desc) {
            continue;
        }
        if (flags & CHROMA_CONV_ONLY_RGB) != 0 && out_desc.subtype != VlcChromaSubtype::Rgb {
            continue;
        }

        let mut from_bits = in_bits;
        let mut to_bits = chroma_bits(out_desc, REF_W, REF_H);
        if from_bits == 0 {
            from_bits = to_bits;
        } else if to_bits == 0 {
            to_bits = from_bits;
        }

        let cost = ((from_bits + to_bits) / (REF_W as u64 * REF_H as u64)) as u32;
        let quality = (100.0 * compare_chroma_descs(in_desc, out_desc)) as u32;
        candidates.push(Candidate {
            fcc: out_desc.fcc,
            quality,
            cost,
        });
    }

    candidates.sort_by(|a, b| match b.quality.cmp(&a.quality) {
        Ordering::Equal => a.cost.cmp(&b.cost),
        ord => ord,
    });

    candidates.into_iter().map(|c| c.fcc).collect()
}

/// Returns a list of YUV FourCCs in decreasing priority order for the given chroma.
pub fn vlc_fourcc_GetYUVFallback(i_fourcc: VlcFourcc) -> Vec<VlcFourcc> {
    get_fallback(i_fourcc, CHROMA_CONV_ONLY_YUV)
}

/// Returns a list of RGB FourCCs in decreasing priority order for the given chroma.
pub fn vlc_fourcc_GetRGBFallback(i_fourcc: VlcFourcc) -> Vec<VlcFourcc> {
    get_fallback(i_fourcc, CHROMA_CONV_ONLY_RGB)
}

/// Returns a list of FourCCs in decreasing priority order for the given chroma
/// (YUV fallbacks if `i_fourcc` is YUV, RGB fallbacks otherwise).
pub fn vlc_fourcc_GetFallback(i_fourcc: VlcFourcc) -> Vec<VlcFourcc> {
    if vlc_fourcc_IsYUV(i_fourcc) {
        vlc_fourcc_GetYUVFallback(i_fourcc)
    } else {
        vlc_fourcc_GetRGBFallback(i_fourcc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codec_lookup_and_descriptions() {
        assert_eq!(
            vlc_fourcc_GetCodec(EsCategory::Video, vlc_fourcc(b'a', b'v', b'c', b'1')),
            VLC_CODEC_H264
        );
        assert_eq!(
            vlc_fourcc_GetCodec(EsCategory::Video, vlc_fourcc(b'x', b'v', b'i', b'd')),
            VLC_CODEC_MP4V
        );
        assert_eq!(
            vlc_fourcc_GetDescription(EsCategory::Video, vlc_fourcc(b'x', b'v', b'i', b'd')),
            "Xvid MPEG-4 Video"
        );
        assert_eq!(
            vlc_fourcc_GetDescription(EsCategory::Video, vlc_fourcc(b'a', b'v', b'c', b'1')),
            "H264 - MPEG-4 AVC (part 10)"
        );
        assert_eq!(
            vlc_fourcc_GetDescription(EsCategory::Audio, vlc_fourcc(b'z', b'z', b'z', b'z')),
            ""
        );

        let unknown = vlc_fourcc(b'Q', b'Q', b'Q', b'Q');
        assert_eq!(vlc_fourcc_GetCodec(EsCategory::Unknown, unknown), unknown);
    }

    #[test]
    fn codec_from_string_and_audio_bits() {
        assert_eq!(
            vlc_fourcc_GetCodecFromString(EsCategory::Video, "IYUV"),
            VLC_CODEC_I420
        );
        assert_eq!(
            vlc_fourcc_GetCodecFromString(EsCategory::Audio, "aac"),
            VLC_CODEC_MP4A
        );
        assert_eq!(
            vlc_fourcc_GetCodecFromString(EsCategory::Video, "toolong"),
            VlcFourcc(0)
        );

        assert_eq!(
            vlc_fourcc_GetCodecAudio(vlc_fourcc(b'a', b'f', b'l', b't'), 32),
            VLC_CODEC_FL32
        );
        assert_eq!(
            vlc_fourcc_GetCodecAudio(vlc_fourcc(b'a', b'f', b'l', b't'), 64),
            VLC_CODEC_FL64
        );
        assert_eq!(
            vlc_fourcc_GetCodecAudio(vlc_fourcc(b'a', b'f', b'l', b't'), 16),
            VlcFourcc(0)
        );
        assert_eq!(
            vlc_fourcc_GetCodecAudio(vlc_fourcc(b'a', b'r', b'a', b'w'), 16),
            VLC_CODEC_S16L
        );
        assert_eq!(
            vlc_fourcc_GetCodecAudio(vlc_fourcc(b't', b'w', b'o', b's'), 24),
            VLC_CODEC_S24B
        );
        assert_eq!(
            vlc_fourcc_GetCodecAudio(vlc_fourcc(b's', b'o', b'w', b't'), 8),
            VLC_CODEC_S8
        );
        assert_eq!(
            vlc_fourcc_GetCodecAudio(vlc_fourcc(b'm', b'p', b'3', b' '), 16),
            VLC_CODEC_MP3
        );
    }

    #[test]
    fn chroma_descriptions_and_bpp() {
        assert!(vlc_fourcc_IsYUV(VLC_CODEC_I420));
        assert!(vlc_fourcc_IsYUV(VLC_CODEC_NV12));
        assert!(!vlc_fourcc_IsYUV(VLC_CODEC_RGBA));
        assert!(!vlc_fourcc_IsYUV(VLC_CODEC_GREY));

        assert_eq!(vlc_fourcc_GetChromaBPP(VLC_CODEC_I420), 12);
        assert_eq!(vlc_fourcc_GetChromaBPP(VLC_CODEC_I410), 9);
        assert_eq!(vlc_fourcc_GetChromaBPP(VLC_CODEC_NV12), 12);
        assert_eq!(vlc_fourcc_GetChromaBPP(VLC_CODEC_RGBA), 32);
        assert_eq!(vlc_fourcc_GetChromaBPP(VLC_CODEC_D3D11_OPAQUE), 0);

        let desc = vlc_fourcc_GetChromaDescription(VLC_CODEC_P010).unwrap();
        assert_eq!(desc.subtype, VlcChromaSubtype::Yuv420);
        assert_eq!(desc.plane_count, 2);
        assert_eq!(desc.pixel_size, 2);
        assert_eq!(desc.pixel_bits, 10);
    }

    #[test]
    fn chroma_fallbacks_and_table_consistency() {
        let yuv_fb = vlc_fourcc_GetFallback(VLC_CODEC_I420);
        assert!(!yuv_fb.is_empty());
        assert!(yuv_fb.iter().all(|&fcc| vlc_fourcc_IsYUV(fcc)));
        assert!(!yuv_fb.contains(&VLC_CODEC_I420));

        let rgb_fb = vlc_fourcc_GetRGBFallback(VLC_CODEC_I420);
        assert!(!rgb_fb.is_empty());
        assert!(rgb_fb.iter().all(|&fcc| {
            vlc_fourcc_GetChromaDescription(fcc)
                .is_some_and(|d| d.subtype == VlcChromaSubtype::Rgb)
        }));

        // Verify no conflicting alias mappings exist in any category table (mirrors fourcc_gen.c).
        for tables in [&*TABLES_VIDEO, &*TABLES_AUDIO, &*TABLES_SPU] {
            for win in tables.mappings.windows(2) {
                if win[0].alias == win[1].alias {
                    assert_eq!(win[0].fourcc, win[1].fourcc);
                }
            }
        }
    }
}
