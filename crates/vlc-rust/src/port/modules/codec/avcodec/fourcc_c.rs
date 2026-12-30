//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/fourcc.c`.
//!
//! Upstream provenance:
//! - File: `modules/codec/avcodec/fourcc.c` (libavcodec <-> libvlc conversion routines)
//! - Copyright (C) 1999-2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Maps between VLC FourCC codec identifiers (`VlcFourcc`) and FFmpeg
//! `AVCodecID` values across video, audio, and subtitle elementary streams,
//! including VP8/VP9 alpha-extradata rejection and version-gated codec entries.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::fmt;

use crate::prelude::*;

/// Construct a [`VlcFourcc`] from four byte characters (`VLC_FOURCC(a, b, c, d)`).
#[inline]
pub const fn vlc_fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

// ---------------------------------------------------------------------------
// FourCC constants referenced by modules/codec/avcodec/fourcc.c
// (from include/vlc_fourcc.h)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_UNKNOWN: VlcFourcc = vlc_fourcc(b'u', b'n', b'd', b'f');

// Video codecs
pub const VLC_CODEC_MP1V: VlcFourcc = vlc_fourcc(b'm', b'p', b'1', b'v');
pub const VLC_CODEC_MP2V: VlcFourcc = vlc_fourcc(b'm', b'p', b'2', b'v');
pub const VLC_CODEC_MPGV: VlcFourcc = vlc_fourcc(b'm', b'p', b'g', b'v');
pub const VLC_CODEC_H261: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'1');
pub const VLC_CODEC_H263: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'3');
pub const VLC_CODEC_RV10: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'0');
pub const VLC_CODEC_RV13: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'3');
pub const VLC_CODEC_RV20: VlcFourcc = vlc_fourcc(b'R', b'V', b'2', b'0');
pub const VLC_CODEC_MJPG: VlcFourcc = vlc_fourcc(b'M', b'J', b'P', b'G');
pub const VLC_CODEC_MJPGB: VlcFourcc = vlc_fourcc(b'm', b'j', b'p', b'b');
pub const VLC_CODEC_LJPG: VlcFourcc = vlc_fourcc(b'L', b'J', b'P', b'G');
pub const VLC_CODEC_SP5X: VlcFourcc = vlc_fourcc(b'S', b'P', b'5', b'X');
pub const VLC_CODEC_JPEGLS: VlcFourcc = vlc_fourcc(b'M', b'J', b'L', b'S');
pub const VLC_CODEC_MP4V: VlcFourcc = vlc_fourcc(b'm', b'p', b'4', b'v');
pub const VLC_CODEC_RGB24: VlcFourcc = vlc_fourcc(b'R', b'V', b'2', b'4');
pub const VLC_CODEC_BGR24: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'3');
pub const VLC_CODEC_RGB332: VlcFourcc = vlc_fourcc(b'R', b'3', b'3', b'2');
pub const VLC_CODEC_RGB233: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'8');
pub const VLC_CODEC_BGR233: VlcFourcc = vlc_fourcc(b'B', b'2', b'3', b'3');
pub const VLC_CODEC_RGBA: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'A');
pub const VLC_CODEC_ARGB: VlcFourcc = vlc_fourcc(b'A', b'R', b'G', b'B');
pub const VLC_CODEC_ABGR: VlcFourcc = vlc_fourcc(b'A', b'B', b'G', b'R');
pub const VLC_CODEC_RGBX: VlcFourcc = vlc_fourcc(b'R', b'G', b'B', b'X');
pub const VLC_CODEC_XRGB: VlcFourcc = vlc_fourcc(b'R', b'V', b'3', b'2');
pub const VLC_CODEC_XBGR: VlcFourcc = vlc_fourcc(b'X', b'B', b'G', b'R');
pub const VLC_CODEC_BGRX: VlcFourcc = vlc_fourcc(b'B', b'G', b'R', b'X');
pub const VLC_CODEC_RGB565BE: VlcFourcc = vlc_fourcc(b'R', b'B', b'1', b'6');
pub const VLC_CODEC_RGB565LE: VlcFourcc = vlc_fourcc(b'R', b'V', b'1', b'6');
pub const VLC_CODEC_BGR565BE: VlcFourcc = vlc_fourcc(b'B', b'B', b'1', b'6');
pub const VLC_CODEC_BGR565LE: VlcFourcc = vlc_fourcc(b'B', b'L', b'1', b'6');
pub const VLC_CODEC_DIV1: VlcFourcc = vlc_fourcc(b'D', b'I', b'V', b'1');
pub const VLC_CODEC_DIV2: VlcFourcc = vlc_fourcc(b'D', b'I', b'V', b'2');
pub const VLC_CODEC_DIV3: VlcFourcc = vlc_fourcc(b'D', b'I', b'V', b'3');
pub const VLC_CODEC_WMV1: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'1');
pub const VLC_CODEC_WMV2: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'2');
pub const VLC_CODEC_H263P: VlcFourcc = vlc_fourcc(b'I', b'L', b'V', b'R');
pub const VLC_CODEC_H263I: VlcFourcc = vlc_fourcc(b'I', b'2', b'6', b'3');
pub const VLC_CODEC_FLV1: VlcFourcc = vlc_fourcc(b'F', b'L', b'V', b'1');
pub const VLC_CODEC_SVQ1: VlcFourcc = vlc_fourcc(b'S', b'V', b'Q', b'1');
pub const VLC_CODEC_SVQ3: VlcFourcc = vlc_fourcc(b'S', b'V', b'Q', b'3');
pub const VLC_CODEC_DV: VlcFourcc = vlc_fourcc(b'd', b'v', b' ', b' ');
pub const VLC_CODEC_HUFFYUV: VlcFourcc = vlc_fourcc(b'H', b'F', b'Y', b'U');
pub const VLC_CODEC_CYUV: VlcFourcc = vlc_fourcc(b'c', b'y', b'u', b'v');
pub const VLC_CODEC_H264: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'4');
pub const VLC_CODEC_INDEO3: VlcFourcc = vlc_fourcc(b'I', b'V', b'3', b'1');
pub const VLC_CODEC_VP3: VlcFourcc = vlc_fourcc(b'V', b'P', b'3', b' ');
pub const VLC_CODEC_THEORA: VlcFourcc = vlc_fourcc(b't', b'h', b'e', b'o');
pub const VLC_CODEC_ASV1: VlcFourcc = vlc_fourcc(b'A', b'S', b'V', b'1');
pub const VLC_CODEC_ASV2: VlcFourcc = vlc_fourcc(b'A', b'S', b'V', b'2');
pub const VLC_CODEC_FFV1: VlcFourcc = vlc_fourcc(b'F', b'F', b'V', b'1');
pub const VLC_CODEC_4XM: VlcFourcc = vlc_fourcc(b'4', b'X', b'M', b'V');
pub const VLC_CODEC_VCR1: VlcFourcc = vlc_fourcc(b'V', b'C', b'R', b'1');
pub const VLC_CODEC_CLJR: VlcFourcc = vlc_fourcc(b'C', b'L', b'J', b'R');
pub const VLC_CODEC_MDEC: VlcFourcc = vlc_fourcc(b'M', b'D', b'E', b'C');
pub const VLC_CODEC_ROQ: VlcFourcc = vlc_fourcc(b'R', b'o', b'Q', b'v');
pub const VLC_CODEC_INTERPLAY: VlcFourcc = vlc_fourcc(b'i', b'm', b'v', b'e');
pub const VLC_CODEC_XAN_WC3: VlcFourcc = vlc_fourcc(b'X', b'A', b'N', b'3');
pub const VLC_CODEC_XAN_WC4: VlcFourcc = vlc_fourcc(b'X', b'x', b'a', b'n');
pub const VLC_CODEC_RPZA: VlcFourcc = vlc_fourcc(b'r', b'p', b'z', b'a');
pub const VLC_CODEC_CINEPAK: VlcFourcc = vlc_fourcc(b'C', b'V', b'I', b'D');
pub const VLC_CODEC_WS_VQA: VlcFourcc = vlc_fourcc(b'W', b'V', b'Q', b'A');
pub const VLC_CODEC_MSRLE: VlcFourcc = vlc_fourcc(b'm', b'r', b'l', b'e');
pub const VLC_CODEC_MSVIDEO1: VlcFourcc = vlc_fourcc(b'M', b'S', b'V', b'C');
pub const VLC_CODEC_IDCIN: VlcFourcc = vlc_fourcc(b'I', b'D', b'C', b'I');
pub const VLC_CODEC_8BPS: VlcFourcc = vlc_fourcc(b'8', b'B', b'P', b'S');
pub const VLC_CODEC_SMC: VlcFourcc = vlc_fourcc(b's', b'm', b'c', b' ');
pub const VLC_CODEC_FLIC: VlcFourcc = vlc_fourcc(b'F', b'L', b'I', b'C');
pub const VLC_CODEC_TRUEMOTION1: VlcFourcc = vlc_fourcc(b'D', b'U', b'C', b'K');
pub const VLC_CODEC_VMDVIDEO: VlcFourcc = vlc_fourcc(b'V', b'M', b'D', b'V');
pub const VLC_CODEC_LCL_MSZH: VlcFourcc = vlc_fourcc(b'M', b'S', b'Z', b'H');
pub const VLC_CODEC_LCL_ZLIB: VlcFourcc = vlc_fourcc(b'Z', b'L', b'I', b'B');
pub const VLC_CODEC_QTRLE: VlcFourcc = vlc_fourcc(b'r', b'l', b'e', b' ');
pub const VLC_CODEC_QOI: VlcFourcc = vlc_fourcc(b'q', b'o', b'i', b'f');
pub const VLC_CODEC_TSCC: VlcFourcc = vlc_fourcc(b'T', b'S', b'C', b'C');
pub const VLC_CODEC_ULTI: VlcFourcc = vlc_fourcc(b'U', b'L', b'T', b'I');
pub const VLC_CODEC_QDRAW: VlcFourcc = vlc_fourcc(b'q', b'd', b'r', b'w');
pub const VLC_CODEC_VIXL: VlcFourcc = vlc_fourcc(b'V', b'I', b'X', b'L');
pub const VLC_CODEC_QPEG: VlcFourcc = vlc_fourcc(b'Q', b'P', b'E', b'G');
pub const VLC_CODEC_PNG: VlcFourcc = vlc_fourcc(b'p', b'n', b'g', b' ');
pub const VLC_CODEC_PNM: VlcFourcc = vlc_fourcc(b'p', b'n', b'm', b' ');
pub const VLC_CODEC_PPM: VlcFourcc = vlc_fourcc(b'p', b'p', b'm', b' ');
pub const VLC_CODEC_PGM: VlcFourcc = vlc_fourcc(b'p', b'g', b'm', b' ');
pub const VLC_CODEC_PGMYUV: VlcFourcc = vlc_fourcc(b'p', b'g', b'm', b'y');
pub const VLC_CODEC_PAM: VlcFourcc = vlc_fourcc(b'p', b'a', b'm', b' ');
pub const VLC_CODEC_FFVHUFF: VlcFourcc = vlc_fourcc(b'F', b'F', b'V', b'H');
pub const VLC_CODEC_RV30: VlcFourcc = vlc_fourcc(b'R', b'V', b'3', b'0');
pub const VLC_CODEC_RV40: VlcFourcc = vlc_fourcc(b'R', b'V', b'4', b'0');
pub const VLC_CODEC_VC1: VlcFourcc = vlc_fourcc(b'V', b'C', b'-', b'1');
pub const VLC_CODEC_WMVA: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'A');
pub const VLC_CODEC_WMV3: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'3');
pub const VLC_CODEC_WMVP: VlcFourcc = vlc_fourcc(b'W', b'M', b'V', b'P');
pub const VLC_CODEC_LOCO: VlcFourcc = vlc_fourcc(b'L', b'O', b'C', b'O');
pub const VLC_CODEC_WNV1: VlcFourcc = vlc_fourcc(b'W', b'N', b'V', b'1');
pub const VLC_CODEC_AASC: VlcFourcc = vlc_fourcc(b'A', b'A', b'S', b'C');
pub const VLC_CODEC_INDEO2: VlcFourcc = vlc_fourcc(b'I', b'V', b'2', b'0');
pub const VLC_CODEC_FRAPS: VlcFourcc = vlc_fourcc(b'F', b'P', b'S', b'1');
pub const VLC_CODEC_TRUEMOTION2: VlcFourcc = vlc_fourcc(b'T', b'M', b'2', b'0');
pub const VLC_CODEC_BMP: VlcFourcc = vlc_fourcc(b'b', b'm', b'p', b' ');
pub const VLC_CODEC_CSCD: VlcFourcc = vlc_fourcc(b'C', b'S', b'C', b'D');
pub const VLC_CODEC_MMVIDEO: VlcFourcc = vlc_fourcc(b'M', b'M', b'V', b'I');
pub const VLC_CODEC_ZMBV: VlcFourcc = vlc_fourcc(b'Z', b'M', b'B', b'V');
pub const VLC_CODEC_AVS: VlcFourcc = vlc_fourcc(b'A', b'V', b'S', b'V');
pub const VLC_CODEC_SMACKVIDEO: VlcFourcc = vlc_fourcc(b'S', b'M', b'K', b'2');
pub const VLC_CODEC_NUV: VlcFourcc = vlc_fourcc(b'N', b'J', b'P', b'G');
pub const VLC_CODEC_KMVC: VlcFourcc = vlc_fourcc(b'K', b'M', b'V', b'C');
pub const VLC_CODEC_FLASHSV: VlcFourcc = vlc_fourcc(b'F', b'S', b'V', b'1');
pub const VLC_CODEC_CAVS: VlcFourcc = vlc_fourcc(b'C', b'A', b'V', b'S');
pub const VLC_CODEC_CAVS2: VlcFourcc = vlc_fourcc(b'A', b'V', b'S', b'2');
pub const VLC_CODEC_CAVS3: VlcFourcc = vlc_fourcc(b'A', b'V', b'S', b'3');
pub const VLC_CODEC_JPEG2000: VlcFourcc = vlc_fourcc(b'J', b'P', b'2', b'K');
pub const VLC_CODEC_VMNC: VlcFourcc = vlc_fourcc(b'V', b'M', b'n', b'c');
pub const VLC_CODEC_VP5: VlcFourcc = vlc_fourcc(b'V', b'P', b'5', b' ');
pub const VLC_CODEC_VP6: VlcFourcc = vlc_fourcc(b'V', b'P', b'6', b'2');
pub const VLC_CODEC_VP6F: VlcFourcc = vlc_fourcc(b'V', b'P', b'6', b'F');
pub const VLC_CODEC_TARGA: VlcFourcc = vlc_fourcc(b't', b'g', b'a', b' ');
pub const VLC_CODEC_DSICINVIDEO: VlcFourcc = vlc_fourcc(b'D', b'C', b'I', b'V');
pub const VLC_CODEC_TIERTEXSEQVIDEO: VlcFourcc = vlc_fourcc(b'T', b'S', b'E', b'Q');
pub const VLC_CODEC_TIFF: VlcFourcc = vlc_fourcc(b't', b'i', b'f', b'f');
pub const VLC_CODEC_GIF: VlcFourcc = vlc_fourcc(b'g', b'i', b'f', b' ');
pub const VLC_CODEC_DXA: VlcFourcc = vlc_fourcc(b'D', b'E', b'X', b'A');
pub const VLC_CODEC_DNXHD: VlcFourcc = vlc_fourcc(b'A', b'V', b'd', b'n');
pub const VLC_CODEC_THP: VlcFourcc = vlc_fourcc(b'T', b'H', b'P', b'0');
pub const VLC_CODEC_SGI: VlcFourcc = vlc_fourcc(b's', b'g', b'i', b' ');
pub const VLC_CODEC_C93: VlcFourcc = vlc_fourcc(b'I', b'C', b'9', b'3');
pub const VLC_CODEC_BETHSOFTVID: VlcFourcc = vlc_fourcc(b'B', b'V', b'I', b'D');
pub const VLC_CODEC_TXD: VlcFourcc = vlc_fourcc(b'T', b'X', b'D', b' ');
pub const VLC_CODEC_VP6A: VlcFourcc = vlc_fourcc(b'V', b'P', b'6', b'A');
pub const VLC_CODEC_AMV: VlcFourcc = vlc_fourcc(b'A', b'M', b'V', b' ');
pub const VLC_CODEC_VB: VlcFourcc = vlc_fourcc(b'V', b'B', b'V', b'1');
pub const VLC_CODEC_PCX: VlcFourcc = vlc_fourcc(b'p', b'c', b'x', b' ');
pub const VLC_CODEC_INDEO4: VlcFourcc = vlc_fourcc(b'I', b'V', b'4', b'1');
pub const VLC_CODEC_INDEO5: VlcFourcc = vlc_fourcc(b'I', b'V', b'5', b'0');
pub const VLC_CODEC_MIMIC: VlcFourcc = vlc_fourcc(b'M', b'L', b'2', b'O');
pub const VLC_CODEC_RL2: VlcFourcc = vlc_fourcc(b'R', b'L', b'V', b'2');
pub const VLC_CODEC_ESCAPE124: VlcFourcc = vlc_fourcc(b'E', b'1', b'2', b'4');
pub const VLC_CODEC_DIRAC: VlcFourcc = vlc_fourcc(b'd', b'r', b'a', b'c');
pub const VLC_CODEC_BFI: VlcFourcc = vlc_fourcc(b'B', b'F', b'&', b'I');
pub const VLC_CODEC_CMV: VlcFourcc = vlc_fourcc(b'E', b'C', b'M', b'V');
pub const VLC_CODEC_MOTIONPIXELS: VlcFourcc = vlc_fourcc(b'M', b'P', b'I', b'X');
pub const VLC_CODEC_TGV: VlcFourcc = vlc_fourcc(b'T', b'G', b'V', b'V');
pub const VLC_CODEC_TGQ: VlcFourcc = vlc_fourcc(b'T', b'G', b'Q', b'V');
pub const VLC_CODEC_TQI: VlcFourcc = vlc_fourcc(b'T', b'Q', b'I', b'V');
pub const VLC_CODEC_AURA: VlcFourcc = vlc_fourcc(b'A', b'U', b'R', b'A');
pub const VLC_CODEC_TMV: VlcFourcc = vlc_fourcc(b'T', b'M', b'A', b'V');
pub const VLC_CODEC_V210: VlcFourcc = vlc_fourcc(b'v', b'2', b'1', b'0');
pub const VLC_CODEC_VUYA: VlcFourcc = vlc_fourcc(b'V', b'U', b'Y', b'A');
pub const VLC_CODEC_MAD: VlcFourcc = vlc_fourcc(b'M', b'A', b'D', b'V');
pub const VLC_CODEC_FRWU: VlcFourcc = vlc_fourcc(b'F', b'R', b'W', b'U');
pub const VLC_CODEC_FLASHSV2: VlcFourcc = vlc_fourcc(b'F', b'S', b'V', b'2');
pub const VLC_CODEC_ANM: VlcFourcc = vlc_fourcc(b'A', b'N', b'I', b'M');
pub const VLC_CODEC_BINKVIDEO: VlcFourcc = vlc_fourcc(b'B', b'I', b'K', b'f');
pub const VLC_CODEC_KGV1: VlcFourcc = vlc_fourcc(b'K', b'G', b'V', b'1');
pub const VLC_CODEC_YOP: VlcFourcc = vlc_fourcc(b'Y', b'O', b'P', b'V');
pub const VLC_CODEC_VP4: VlcFourcc = vlc_fourcc(b'V', b'P', b'4', b'0');
pub const VLC_CODEC_VP8: VlcFourcc = vlc_fourcc(b'V', b'P', b'8', b'0');
pub const VLC_CODEC_MXPEG: VlcFourcc = vlc_fourcc(b'M', b'X', b'P', b'G');
pub const VLC_CODEC_LAGARITH: VlcFourcc = vlc_fourcc(b'L', b'A', b'G', b'S');
pub const VLC_CODEC_PRORES: VlcFourcc = vlc_fourcc(b'a', b'p', b'c', b'n');
pub const VLC_CODEC_JV: VlcFourcc = vlc_fourcc(b'J', b'V', b'0', b'0');
pub const VLC_CODEC_DFA: VlcFourcc = vlc_fourcc(b'D', b'F', b'I', b'A');
pub const VLC_CODEC_WMVP2: VlcFourcc = vlc_fourcc(b'W', b'V', b'P', b'2');
pub const VLC_CODEC_UTVIDEO: VlcFourcc = vlc_fourcc(b'U', b'L', b'R', b'A');
pub const VLC_CODEC_BMVVIDEO: VlcFourcc = vlc_fourcc(b'B', b'M', b'V', b'V');
pub const VLC_CODEC_VBLE: VlcFourcc = vlc_fourcc(b'V', b'B', b'L', b'E');
pub const VLC_CODEC_DXTORY: VlcFourcc = vlc_fourcc(b'x', b't', b'o', b'r');
pub const VLC_CODEC_V410: VlcFourcc = vlc_fourcc(b'v', b'4', b'1', b'0');
pub const VLC_CODEC_CDXL: VlcFourcc = vlc_fourcc(b'C', b'D', b'X', b'L');
pub const VLC_CODEC_MSS1: VlcFourcc = vlc_fourcc(b'M', b'S', b'S', b'1');
pub const VLC_CODEC_MSA1: VlcFourcc = vlc_fourcc(b'M', b'S', b'A', b'1');
pub const VLC_CODEC_TSC2: VlcFourcc = vlc_fourcc(b'T', b'S', b'C', b'2');
pub const VLC_CODEC_MTS2: VlcFourcc = vlc_fourcc(b'M', b'T', b'S', b'2');
pub const VLC_CODEC_CLLC: VlcFourcc = vlc_fourcc(b'C', b'L', b'L', b'C');
pub const VLC_CODEC_MSS2: VlcFourcc = vlc_fourcc(b'M', b'S', b'S', b'2');
pub const VLC_CODEC_VP9: VlcFourcc = vlc_fourcc(b'V', b'P', b'9', b'0');
pub const VLC_CODEC_VP9ALPHA_ES: VlcFourcc = vlc_fourcc(b'V', b'P', b'9', b'a');
pub const VLC_CODEC_AV1: VlcFourcc = vlc_fourcc(b'a', b'v', b'0', b'1');
pub const VLC_CODEC_ICOD: VlcFourcc = vlc_fourcc(b'i', b'c', b'o', b'd');
pub const VLC_CODEC_G2M4: VlcFourcc = vlc_fourcc(b'G', b'2', b'M', b'4');
pub const VLC_CODEC_G2M2: VlcFourcc = vlc_fourcc(b'G', b'2', b'M', b'2');
pub const VLC_CODEC_G2M3: VlcFourcc = vlc_fourcc(b'G', b'2', b'M', b'3');
pub const VLC_CODEC_HNM4_VIDEO: VlcFourcc = vlc_fourcc(b'H', b'N', b'M', b'4');
pub const VLC_CODEC_HEVC: VlcFourcc = vlc_fourcc(b'h', b'e', b'v', b'c');
pub const VLC_CODEC_FIC: VlcFourcc = vlc_fourcc(b'F', b'I', b'C', b'V');
pub const VLC_CODEC_VP7: VlcFourcc = vlc_fourcc(b'V', b'P', b'7', b'0');
pub const VLC_CODEC_HQX: VlcFourcc = vlc_fourcc(b'C', b'H', b'Q', b'X');
pub const VLC_CODEC_TDSC: VlcFourcc = vlc_fourcc(b'T', b'D', b'S', b'C');
pub const VLC_CODEC_HQ_HQA: VlcFourcc = vlc_fourcc(b'C', b'U', b'V', b'C');
pub const VLC_CODEC_HAP: VlcFourcc = vlc_fourcc(b'H', b'A', b'P', b'1');
pub const VLC_CODEC_DXV: VlcFourcc = vlc_fourcc(b'D', b'X', b'D', b'3');
pub const VLC_CODEC_VVC: VlcFourcc = vlc_fourcc(b'h', b'2', b'6', b'6');
pub const VLC_CODEC_V308: VlcFourcc = vlc_fourcc(b'v', b'3', b'0', b'8');
pub const VLC_CODEC_V408: VlcFourcc = vlc_fourcc(b'v', b'4', b'0', b'8');
pub const VLC_CODEC_YUV4: VlcFourcc = vlc_fourcc(b'y', b'u', b'v', b'4');
pub const VLC_CODEC_MAGICYUV: VlcFourcc = vlc_fourcc(b'M', b'8', b'Y', b'0');
pub const VLC_CODEC_CINEFORM: VlcFourcc = vlc_fourcc(b'C', b'F', b'H', b'D');
pub const VLC_CODEC_PIXLET: VlcFourcc = vlc_fourcc(b'p', b'x', b'l', b't');
pub const VLC_CODEC_SPEEDHQ: VlcFourcc = vlc_fourcc(b'S', b'H', b'Q', b'2');
pub const VLC_CODEC_FMVC: VlcFourcc = vlc_fourcc(b'F', b'M', b'V', b'C');
pub const VLC_CODEC_IMM4: VlcFourcc = vlc_fourcc(b'I', b'M', b'M', b'4');
pub const VLC_CODEC_AGM: VlcFourcc = vlc_fourcc(b'A', b'G', b'M', b'0');
pub const VLC_CODEC_IMM5: VlcFourcc = vlc_fourcc(b'I', b'M', b'M', b'5');
pub const VLC_CODEC_NOTCHLC: VlcFourcc = vlc_fourcc(b'n', b'c', b'l', b'c');
pub const VLC_CODEC_APV: VlcFourcc = vlc_fourcc(b'a', b'p', b'v', b'1');

// Audio codecs
pub const VLC_CODEC_S16L: VlcFourcc = vlc_fourcc(b's', b'1', b'6', b'l');
pub const VLC_CODEC_S16B: VlcFourcc = vlc_fourcc(b's', b'1', b'6', b'b');
pub const VLC_CODEC_U16L: VlcFourcc = vlc_fourcc(b'u', b'1', b'6', b'l');
pub const VLC_CODEC_U16B: VlcFourcc = vlc_fourcc(b'u', b'1', b'6', b'b');
pub const VLC_CODEC_S8: VlcFourcc = vlc_fourcc(b's', b'8', b' ', b' ');
pub const VLC_CODEC_U8: VlcFourcc = vlc_fourcc(b'u', b'8', b' ', b' ');
pub const VLC_CODEC_MULAW: VlcFourcc = vlc_fourcc(b'm', b'l', b'a', b'w');
pub const VLC_CODEC_ALAW: VlcFourcc = vlc_fourcc(b'a', b'l', b'a', b'w');
pub const VLC_CODEC_S32L: VlcFourcc = vlc_fourcc(b's', b'3', b'2', b'l');
pub const VLC_CODEC_S32B: VlcFourcc = vlc_fourcc(b's', b'3', b'2', b'b');
pub const VLC_CODEC_U32L: VlcFourcc = vlc_fourcc(b'u', b'3', b'2', b'l');
pub const VLC_CODEC_U32B: VlcFourcc = vlc_fourcc(b'u', b'3', b'2', b'b');
pub const VLC_CODEC_S24L: VlcFourcc = vlc_fourcc(b's', b'2', b'4', b'l');
pub const VLC_CODEC_S24B: VlcFourcc = vlc_fourcc(b's', b'2', b'4', b'b');
pub const VLC_CODEC_U24L: VlcFourcc = vlc_fourcc(b'u', b'2', b'4', b'l');
pub const VLC_CODEC_U24B: VlcFourcc = vlc_fourcc(b'u', b'2', b'4', b'b');
pub const VLC_CODEC_S24DAUD: VlcFourcc = vlc_fourcc(b'd', b'a', b'u', b'd');
pub const VLC_CODEC_S16L_PLANAR: VlcFourcc = vlc_fourcc(b's', b'1', b'l', b'p');
pub const VLC_CODEC_F32B: VlcFourcc = vlc_fourcc(b'f', b'3', b'2', b'b');
pub const VLC_CODEC_F32L: VlcFourcc = vlc_fourcc(b'f', b'3', b'2', b'l');
pub const VLC_CODEC_F64B: VlcFourcc = vlc_fourcc(b'f', b'6', b'4', b'b');
pub const VLC_CODEC_F64L: VlcFourcc = vlc_fourcc(b'f', b'6', b'4', b'l');
pub const VLC_CODEC_BD_LPCM: VlcFourcc = vlc_fourcc(b'b', b'p', b'c', b'm');
pub const VLC_CODEC_ADPCM_IMA_QT: VlcFourcc = vlc_fourcc(b'i', b'm', b'a', b'4');
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x11);
pub const VLC_CODEC_ADPCM_IMA_WS: VlcFourcc = vlc_fourcc(b'A', b'I', b'W', b'S');
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x02);
pub const VLC_CODEC_ADPCM_4XM: VlcFourcc = vlc_fourcc(b'4', b'x', b'm', b'a');
pub const VLC_CODEC_ADPCM_XA: VlcFourcc = vlc_fourcc(b'x', b'a', b' ', b' ');
pub const VLC_CODEC_ADPCM_ADX: VlcFourcc = vlc_fourcc(b'a', b'd', b'x', b' ');
pub const VLC_CODEC_ADPCM_EA: VlcFourcc = vlc_fourcc(b'A', b'D', b'E', b'A');
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', b'6');
pub const VLC_CODEC_ADPCM_G726_LE: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', b's');
pub const VLC_CODEC_ADPCM_CREATIVE: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC0);
pub const VLC_CODEC_ADPCM_SWF: VlcFourcc = vlc_fourcc(b'S', b'W', b'F', b'a');
pub const VLC_CODEC_ADPCM_YAMAHA: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x20);
pub const VLC_CODEC_ADPCM_SBPRO_4: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC4);
pub const VLC_CODEC_ADPCM_SBPRO_3: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC3);
pub const VLC_CODEC_ADPCM_SBPRO_2: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0xC2);
pub const VLC_CODEC_ADPCM_THP: VlcFourcc = vlc_fourcc(b'T', b'H', b'P', b'A');
pub const VLC_CODEC_ADPCM_IMA_AMV: VlcFourcc = vlc_fourcc(b'i', b'm', b'a', b'v');
pub const VLC_CODEC_ADPCM_EA_R1: VlcFourcc = vlc_fourcc(b'E', b'A', b'R', b'1');
pub const VLC_CODEC_ADPCM_EA_R3: VlcFourcc = vlc_fourcc(b'E', b'A', b'R', b'3');
pub const VLC_CODEC_ADPCM_IMA_EA_SEAD: VlcFourcc = vlc_fourcc(b'S', b'E', b'A', b'D');
pub const VLC_CODEC_ADPCM_G722: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', b'2');
pub const VLC_CODEC_ADPCM_IMA_APC: VlcFourcc = vlc_fourcc(b'A', b'I', b'P', b'C');
pub const VLC_CODEC_AMR_NB: VlcFourcc = vlc_fourcc(b's', b'a', b'm', b'r');
pub const VLC_CODEC_AMR_WB: VlcFourcc = vlc_fourcc(b's', b'a', b'w', b'b');
pub const VLC_CODEC_RA_144: VlcFourcc = vlc_fourcc(b'1', b'4', b'_', b'4');
pub const VLC_CODEC_RA_288: VlcFourcc = vlc_fourcc(b'2', b'8', b'_', b'8');
pub const VLC_CODEC_ROQ_DPCM: VlcFourcc = vlc_fourcc(b'R', b'o', b'Q', b'a');
pub const VLC_CODEC_INTERPLAY_DPCM: VlcFourcc = vlc_fourcc(b'i', b'd', b'p', b'c');
pub const VLC_CODEC_MPGA: VlcFourcc = vlc_fourcc(b'm', b'p', b'g', b'a');
pub const VLC_CODEC_MP2: VlcFourcc = vlc_fourcc(b'm', b'p', b'2', b' ');
pub const VLC_CODEC_MP3: VlcFourcc = vlc_fourcc(b'm', b'p', b'3', b' ');
pub const VLC_CODEC_MP4A: VlcFourcc = vlc_fourcc(b'm', b'p', b'4', b'a');
pub const VLC_CODEC_A52: VlcFourcc = vlc_fourcc(b'a', b'5', b'2', b' ');
pub const VLC_CODEC_DTS: VlcFourcc = vlc_fourcc(b'd', b't', b's', b' ');
pub const VLC_CODEC_VORBIS: VlcFourcc = vlc_fourcc(b'v', b'o', b'r', b'b');
pub const VLC_CODEC_DVAUDIO: VlcFourcc = vlc_fourcc(b'd', b'v', b'a', b'u');
pub const VLC_CODEC_WMA1: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'1');
pub const VLC_CODEC_WMA2: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'2');
pub const VLC_CODEC_MACE3: VlcFourcc = vlc_fourcc(b'M', b'A', b'C', b'3');
pub const VLC_CODEC_MACE6: VlcFourcc = vlc_fourcc(b'M', b'A', b'C', b'6');
pub const VLC_CODEC_VMDAUDIO: VlcFourcc = vlc_fourcc(b'v', b'm', b'd', b'a');
pub const VLC_CODEC_FLAC: VlcFourcc = vlc_fourcc(b'f', b'l', b'a', b'c');
pub const VLC_CODEC_SHORTEN: VlcFourcc = vlc_fourcc(b's', b'h', b'n', b' ');
pub const VLC_CODEC_ALAC: VlcFourcc = vlc_fourcc(b'a', b'l', b'a', b'c');
pub const VLC_CODEC_GSM: VlcFourcc = vlc_fourcc(b'g', b's', b'm', b' ');
pub const VLC_CODEC_QDM2: VlcFourcc = vlc_fourcc(b'Q', b'D', b'M', b'2');
pub const VLC_CODEC_QDMC: VlcFourcc = vlc_fourcc(b'Q', b'D', b'M', b'C');
pub const VLC_CODEC_QOA: VlcFourcc = vlc_fourcc(b'q', b'o', b'a', b'f');
pub const VLC_CODEC_COOK: VlcFourcc = vlc_fourcc(b'c', b'o', b'o', b'k');
pub const VLC_CODEC_TRUESPEECH: VlcFourcc = vlc_fourcc(0x22, 0x00, 0x00, 0x00);
pub const VLC_CODEC_TTA: VlcFourcc = vlc_fourcc(b'T', b'T', b'A', b'1');
pub const VLC_CODEC_SMACKAUDIO: VlcFourcc = vlc_fourcc(b'S', b'M', b'K', b'A');
pub const VLC_CODEC_QCELP: VlcFourcc = vlc_fourcc(b'Q', b'c', b'l', b'p');
pub const VLC_CODEC_WAVPACK: VlcFourcc = vlc_fourcc(b'W', b'V', b'P', b'K');
pub const VLC_CODEC_DSICINAUDIO: VlcFourcc = vlc_fourcc(b'D', b'C', b'I', b'A');
pub const VLC_CODEC_IMC: VlcFourcc = vlc_fourcc(0x01, 0x04, 0x00, 0x00);
pub const VLC_CODEC_MUSEPACK7: VlcFourcc = vlc_fourcc(b'M', b'P', b'C', b' ');
pub const VLC_CODEC_MLP: VlcFourcc = vlc_fourcc(b'm', b'l', b'p', b' ');
pub const VLC_CODEC_GSM_MS: VlcFourcc = vlc_fourcc(b'a', b'g', b's', b'm');
pub const VLC_CODEC_ATRAC3: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'c');
pub const VLC_CODEC_APE: VlcFourcc = vlc_fourcc(b'A', b'P', b'E', b' ');
pub const VLC_CODEC_NELLYMOSER: VlcFourcc = vlc_fourcc(b'N', b'E', b'L', b'L');
pub const VLC_CODEC_MUSEPACK8: VlcFourcc = vlc_fourcc(b'M', b'P', b'C', b'K');
pub const VLC_CODEC_SPEEX: VlcFourcc = vlc_fourcc(b's', b'p', b'x', b' ');
pub const VLC_CODEC_CODEC2: VlcFourcc = vlc_fourcc(b'C', b'0', b'D', b'E');
pub const VLC_CODEC_WMAS: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'S');
pub const VLC_CODEC_WMAP: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'P');
pub const VLC_CODEC_WMAL: VlcFourcc = vlc_fourcc(b'W', b'M', b'A', b'L');
pub const VLC_CODEC_ATRAC3P: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'p');
pub const VLC_CODEC_EAC3: VlcFourcc = vlc_fourcc(b'e', b'a', b'c', b'3');
pub const VLC_CODEC_SIPR: VlcFourcc = vlc_fourcc(b's', b'i', b'p', b'r');
pub const VLC_CODEC_TWINVQ: VlcFourcc = vlc_fourcc(b'T', b'W', b'I', b'N');
pub const VLC_CODEC_TRUEHD: VlcFourcc = vlc_fourcc(b'm', b'l', b'p', b'a');
pub const VLC_CODEC_ALS: VlcFourcc = vlc_fourcc(b'a', b'l', b's', b' ');
pub const VLC_CODEC_ATRAC1: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'1');
pub const VLC_CODEC_ATRAC3AL: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'l');
pub const VLC_CODEC_ATRAC3PAL: VlcFourcc = vlc_fourcc(b'a', b't', b'p', b'l');
pub const VLC_CODEC_ATRAC9: VlcFourcc = vlc_fourcc(b'a', b't', b'r', b'9');
pub const VLC_CODEC_BINKAUDIO_RDFT: VlcFourcc = vlc_fourcc(b'B', b'A', b'U', b'2');
pub const VLC_CODEC_BINKAUDIO_DCT: VlcFourcc = vlc_fourcc(b'B', b'A', b'U', b'1');
pub const VLC_CODEC_G723_1: VlcFourcc = vlc_fourcc(b'g', b'7', b'2', 0x31);
pub const VLC_CODEC_BMVAUDIO: VlcFourcc = vlc_fourcc(b'B', b'M', b'V', b'A');
pub const VLC_CODEC_RALF: VlcFourcc = vlc_fourcc(b'R', b'A', b'L', b'F');
pub const VLC_CODEC_INDEO_AUDIO: VlcFourcc = vlc_fourcc(b'm', b's', 0x04, 0x02);
pub const VLC_CODEC_OPUS: VlcFourcc = vlc_fourcc(b'O', b'p', b'u', b's');
pub const VLC_CODEC_TAK: VlcFourcc = vlc_fourcc(b't', b'a', b'k', b' ');
pub const VLC_CODEC_METASOUND: VlcFourcc = vlc_fourcc(b'm', b's', 0x00, 0x75);
pub const VLC_CODEC_ON2AVC: VlcFourcc = vlc_fourcc(b'm', b's', 0x05, 0x00);
pub const VLC_CODEC_DFPWM: VlcFourcc = vlc_fourcc(b'D', b'F', b'P', b'W');
pub const VLC_CODEC_DSD_LSBF: VlcFourcc = vlc_fourcc(b'D', b'S', b'D', b'l');
pub const VLC_CODEC_DSD_MSBF: VlcFourcc = vlc_fourcc(b'D', b'S', b'D', b' ');
pub const VLC_CODEC_DSD_LSBF_PLANAR: VlcFourcc = vlc_fourcc(b'D', b'S', b'F', b'l');
pub const VLC_CODEC_DSD_MSBF_PLANAR: VlcFourcc = vlc_fourcc(b'D', b'S', b'F', b'm');

// Subtitle codecs
pub const VLC_CODEC_SPU: VlcFourcc = vlc_fourcc(b's', b'p', b'u', b' ');
pub const VLC_CODEC_DVBS: VlcFourcc = vlc_fourcc(b'd', b'v', b'b', b's');
pub const VLC_CODEC_SUBT: VlcFourcc = vlc_fourcc(b's', b'u', b'b', b't');
pub const VLC_CODEC_XSUB: VlcFourcc = vlc_fourcc(b'X', b'S', b'U', b'B');
pub const VLC_CODEC_SSA: VlcFourcc = vlc_fourcc(b's', b's', b'a', b' ');
pub const VLC_CODEC_TX3G: VlcFourcc = vlc_fourcc(b't', b'x', b'3', b'g');
pub const VLC_CODEC_BD_PG: VlcFourcc = vlc_fourcc(b'b', b'd', b'p', b'g');
pub const VLC_CODEC_BD_TEXT: VlcFourcc = vlc_fourcc(b'b', b'd', b't', b'x');
pub const VLC_CODEC_TELETEXT: VlcFourcc = vlc_fourcc(b't', b'e', b'l', b'x');

// ---------------------------------------------------------------------------
// FFmpeg AVCodecID representation (ordered per upstream fourcc.c)
// ---------------------------------------------------------------------------

/// Pure-Rust representation of FFmpeg's `enum AVCodecID` covering all codec IDs
/// mapped by `modules/codec/avcodec/fourcc.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AvCodecId {
    None,

    // Video codecs
    Mpeg1Video,
    Mpeg2Video,
    H261,
    H263,
    Rv10,
    Rv20,
    Mjpeg,
    Mjpegb,
    Ljpeg,
    Sp5x,
    Jpegls,
    Mpeg4,
    RawVideo,
    Msmpeg4v1,
    Msmpeg4v2,
    Msmpeg4v3,
    Wmv1,
    Wmv2,
    H263p,
    H263i,
    Flv1,
    Svq1,
    Svq3,
    Dvvideo,
    Huffyuv,
    Cyuv,
    H264,
    Indeo3,
    Vp3,
    Theora,
    Asv1,
    Asv2,
    Ffv1,
    FourXm,
    Vcr1,
    Cljr,
    Mdec,
    Roq,
    InterplayVideo,
    XanWc3,
    XanWc4,
    Rpza,
    Cinepak,
    WsVqa,
    Msrle,
    Msvideo1,
    Idcin,
    EightBps,
    Smc,
    Flic,
    Truemotion1,
    Vmdvideo,
    Mszh,
    Zlib,
    Qtrle,
    Qoi,
    Tscc,
    Ulti,
    Qdraw,
    Vixl,
    Qpeg,
    Png,
    Ppm,
    Pgm,
    Pgmyuv,
    Pam,
    Ffvhuff,
    Rv30,
    Rv40,
    Vc1,
    Wmv3,
    Loco,
    Wnv1,
    Aasc,
    Indeo2,
    Fraps,
    Truemotion2,
    Bmp,
    Cscd,
    Mmvideo,
    Zmbv,
    Avs,
    Smackvideo,
    Nuv,
    Kmvc,
    Flashsv,
    Cavs,
    Avs2,
    Avs3,
    Jpeg2000,
    Vmnc,
    Vp5,
    Vp6,
    Vp6f,
    Targa,
    Dsicinvideo,
    Tiertexseqvideo,
    Tiff,
    Gif,
    Dxa,
    Dnxhd,
    Thp,
    Sgi,
    C93,
    Bethsoftvid,
    Txd,
    Vp6a,
    Amv,
    Vb,
    Pcx,
    Indeo4,
    Indeo5,
    Mimic,
    Rl2,
    Escape124,
    Dirac,
    Bfi,
    Cmv,
    Motionpixels,
    Tgv,
    Tgq,
    Tqi,
    Aura,
    Tmv,
    V210,
    Ayuv,
    Mad,
    Frwu,
    Flashsv2,
    Anm,
    Binkvideo,
    Kgv1,
    Yop,
    Vp4,
    Vp8,
    Mxpeg,
    Lagarith,
    Prores,
    Jv,
    Dfa,
    Wmv3image,
    Vc1image,
    Utvideo,
    BmvVideo,
    Vble,
    Dxtory,
    V410,
    Cdxl,
    Mss1,
    Msa1,
    Tscc2,
    Mts2,
    Cllc,
    Mss2,
    Vp9,
    Av1,
    Aic,
    G2m,
    Hnm4Video,
    Hevc,
    Fic,
    Vp7,
    Hqx,
    Tdsc,
    HqHqa,
    Hap,
    Dxv,
    Vvc,
    V308,
    V408,
    Yuv4,
    Magicyuv,
    Cfhd,
    Pixlet,
    Speedhq,
    Fmvc,
    Imm4,
    Agm,
    Imm5,
    Notchlc,
    Apv,

    // Audio codecs
    PcmS16le,
    PcmS16be,
    PcmU16le,
    PcmU16be,
    PcmS8,
    PcmU8,
    PcmMulaw,
    PcmAlaw,
    PcmS32le,
    PcmS32be,
    PcmU32le,
    PcmU32be,
    PcmS24le,
    PcmS24be,
    PcmU24le,
    PcmU24be,
    PcmS24daud,
    PcmS16lePlanar,
    PcmF32be,
    PcmF32le,
    PcmF64be,
    PcmF64le,
    PcmBluray,
    AdpcmImaQt,
    AdpcmImaWav,
    AdpcmImaWs,
    AdpcmMs,
    Adpcm4xm,
    AdpcmXa,
    AdpcmAdx,
    AdpcmEa,
    AdpcmG726,
    AdpcmG726le,
    AdpcmCt,
    AdpcmSwf,
    AdpcmYamaha,
    AdpcmSbpro4,
    AdpcmSbpro3,
    AdpcmSbpro2,
    AdpcmThp,
    AdpcmImaAmv,
    AdpcmEaR1,
    AdpcmEaR3,
    AdpcmImaEaSead,
    AdpcmG722,
    AdpcmImaApc,
    AmrNb,
    AmrWb,
    Ra144,
    Ra288,
    RoqDpcm,
    InterplayDpcm,
    Mp2,
    Mp3,
    Aac,
    Ac3,
    Dts,
    Vorbis,
    Dvaudio,
    Wmav1,
    Wmav2,
    Mace3,
    Mace6,
    Vmdaudio,
    Flac,
    Shorten,
    Alac,
    Gsm,
    Qdm2,
    Qdmc,
    Qoa,
    Cook,
    Truespeech,
    Tta,
    Smackaudio,
    Qcelp,
    Wavpack,
    Dsicinaudio,
    Imc,
    Musepack7,
    Mlp,
    GsmMs,
    Atrac3,
    Ape,
    Nellymoser,
    Musepack8,
    Speex,
    Codec2,
    Wmavoice,
    Wmapro,
    Wmalossless,
    Atrac3p,
    Eac3,
    Sipr,
    Twinvq,
    Truehd,
    Mp4als,
    Atrac1,
    Atrac3al,
    Atrac3pal,
    Atrac9,
    BinkaudioRdft,
    BinkaudioDct,
    AacLatm,
    G723_1,
    BmvAudio,
    Ralf,
    Iac,
    Opus,
    Tak,
    Metasound,
    On2avc,
    Dfpwm,
    DsdLsbf,
    DsdMsbf,
    DsdLsbfPlanar,
    DsdMsbfPlanar,

    // Subtitle codecs
    DvdSubtitle,
    DvbSubtitle,
    Text,
    Xsub,
    Ssa,
    MovText,
    HdmvPgsSubtitle,
    HdmvTextSubtitle,
    DvbTeletext,
}

impl AvCodecId {
    /// Returns the upstream FFmpeg C enumerator identifier (e.g. `"AV_CODEC_ID_H264"`).
    pub const fn c_name(self) -> &'static str {
        match self {
            Self::None => "AV_CODEC_ID_NONE",
            Self::Mpeg1Video => "AV_CODEC_ID_MPEG1VIDEO",
            Self::Mpeg2Video => "AV_CODEC_ID_MPEG2VIDEO",
            Self::H261 => "AV_CODEC_ID_H261",
            Self::H263 => "AV_CODEC_ID_H263",
            Self::Rv10 => "AV_CODEC_ID_RV10",
            Self::Rv20 => "AV_CODEC_ID_RV20",
            Self::Mjpeg => "AV_CODEC_ID_MJPEG",
            Self::Mjpegb => "AV_CODEC_ID_MJPEGB",
            Self::Ljpeg => "AV_CODEC_ID_LJPEG",
            Self::Sp5x => "AV_CODEC_ID_SP5X",
            Self::Jpegls => "AV_CODEC_ID_JPEGLS",
            Self::Mpeg4 => "AV_CODEC_ID_MPEG4",
            Self::RawVideo => "AV_CODEC_ID_RAWVIDEO",
            Self::Msmpeg4v1 => "AV_CODEC_ID_MSMPEG4V1",
            Self::Msmpeg4v2 => "AV_CODEC_ID_MSMPEG4V2",
            Self::Msmpeg4v3 => "AV_CODEC_ID_MSMPEG4V3",
            Self::Wmv1 => "AV_CODEC_ID_WMV1",
            Self::Wmv2 => "AV_CODEC_ID_WMV2",
            Self::H263p => "AV_CODEC_ID_H263P",
            Self::H263i => "AV_CODEC_ID_H263I",
            Self::Flv1 => "AV_CODEC_ID_FLV1",
            Self::Svq1 => "AV_CODEC_ID_SVQ1",
            Self::Svq3 => "AV_CODEC_ID_SVQ3",
            Self::Dvvideo => "AV_CODEC_ID_DVVIDEO",
            Self::Huffyuv => "AV_CODEC_ID_HUFFYUV",
            Self::Cyuv => "AV_CODEC_ID_CYUV",
            Self::H264 => "AV_CODEC_ID_H264",
            Self::Indeo3 => "AV_CODEC_ID_INDEO3",
            Self::Vp3 => "AV_CODEC_ID_VP3",
            Self::Theora => "AV_CODEC_ID_THEORA",
            Self::Asv1 => "AV_CODEC_ID_ASV1",
            Self::Asv2 => "AV_CODEC_ID_ASV2",
            Self::Ffv1 => "AV_CODEC_ID_FFV1",
            Self::FourXm => "AV_CODEC_ID_4XM",
            Self::Vcr1 => "AV_CODEC_ID_VCR1",
            Self::Cljr => "AV_CODEC_ID_CLJR",
            Self::Mdec => "AV_CODEC_ID_MDEC",
            Self::Roq => "AV_CODEC_ID_ROQ",
            Self::InterplayVideo => "AV_CODEC_ID_INTERPLAY_VIDEO",
            Self::XanWc3 => "AV_CODEC_ID_XAN_WC3",
            Self::XanWc4 => "AV_CODEC_ID_XAN_WC4",
            Self::Rpza => "AV_CODEC_ID_RPZA",
            Self::Cinepak => "AV_CODEC_ID_CINEPAK",
            Self::WsVqa => "AV_CODEC_ID_WS_VQA",
            Self::Msrle => "AV_CODEC_ID_MSRLE",
            Self::Msvideo1 => "AV_CODEC_ID_MSVIDEO1",
            Self::Idcin => "AV_CODEC_ID_IDCIN",
            Self::EightBps => "AV_CODEC_ID_8BPS",
            Self::Smc => "AV_CODEC_ID_SMC",
            Self::Flic => "AV_CODEC_ID_FLIC",
            Self::Truemotion1 => "AV_CODEC_ID_TRUEMOTION1",
            Self::Vmdvideo => "AV_CODEC_ID_VMDVIDEO",
            Self::Mszh => "AV_CODEC_ID_MSZH",
            Self::Zlib => "AV_CODEC_ID_ZLIB",
            Self::Qtrle => "AV_CODEC_ID_QTRLE",
            Self::Qoi => "AV_CODEC_ID_QOI",
            Self::Tscc => "AV_CODEC_ID_TSCC",
            Self::Ulti => "AV_CODEC_ID_ULTI",
            Self::Qdraw => "AV_CODEC_ID_QDRAW",
            Self::Vixl => "AV_CODEC_ID_VIXL",
            Self::Qpeg => "AV_CODEC_ID_QPEG",
            Self::Png => "AV_CODEC_ID_PNG",
            Self::Ppm => "AV_CODEC_ID_PPM",
            Self::Pgm => "AV_CODEC_ID_PGM",
            Self::Pgmyuv => "AV_CODEC_ID_PGMYUV",
            Self::Pam => "AV_CODEC_ID_PAM",
            Self::Ffvhuff => "AV_CODEC_ID_FFVHUFF",
            Self::Rv30 => "AV_CODEC_ID_RV30",
            Self::Rv40 => "AV_CODEC_ID_RV40",
            Self::Vc1 => "AV_CODEC_ID_VC1",
            Self::Wmv3 => "AV_CODEC_ID_WMV3",
            Self::Loco => "AV_CODEC_ID_LOCO",
            Self::Wnv1 => "AV_CODEC_ID_WNV1",
            Self::Aasc => "AV_CODEC_ID_AASC",
            Self::Indeo2 => "AV_CODEC_ID_INDEO2",
            Self::Fraps => "AV_CODEC_ID_FRAPS",
            Self::Truemotion2 => "AV_CODEC_ID_TRUEMOTION2",
            Self::Bmp => "AV_CODEC_ID_BMP",
            Self::Cscd => "AV_CODEC_ID_CSCD",
            Self::Mmvideo => "AV_CODEC_ID_MMVIDEO",
            Self::Zmbv => "AV_CODEC_ID_ZMBV",
            Self::Avs => "AV_CODEC_ID_AVS",
            Self::Smackvideo => "AV_CODEC_ID_SMACKVIDEO",
            Self::Nuv => "AV_CODEC_ID_NUV",
            Self::Kmvc => "AV_CODEC_ID_KMVC",
            Self::Flashsv => "AV_CODEC_ID_FLASHSV",
            Self::Cavs => "AV_CODEC_ID_CAVS",
            Self::Avs2 => "AV_CODEC_ID_AVS2",
            Self::Avs3 => "AV_CODEC_ID_AVS3",
            Self::Jpeg2000 => "AV_CODEC_ID_JPEG2000",
            Self::Vmnc => "AV_CODEC_ID_VMNC",
            Self::Vp5 => "AV_CODEC_ID_VP5",
            Self::Vp6 => "AV_CODEC_ID_VP6",
            Self::Vp6f => "AV_CODEC_ID_VP6F",
            Self::Targa => "AV_CODEC_ID_TARGA",
            Self::Dsicinvideo => "AV_CODEC_ID_DSICINVIDEO",
            Self::Tiertexseqvideo => "AV_CODEC_ID_TIERTEXSEQVIDEO",
            Self::Tiff => "AV_CODEC_ID_TIFF",
            Self::Gif => "AV_CODEC_ID_GIF",
            Self::Dxa => "AV_CODEC_ID_DXA",
            Self::Dnxhd => "AV_CODEC_ID_DNXHD",
            Self::Thp => "AV_CODEC_ID_THP",
            Self::Sgi => "AV_CODEC_ID_SGI",
            Self::C93 => "AV_CODEC_ID_C93",
            Self::Bethsoftvid => "AV_CODEC_ID_BETHSOFTVID",
            Self::Txd => "AV_CODEC_ID_TXD",
            Self::Vp6a => "AV_CODEC_ID_VP6A",
            Self::Amv => "AV_CODEC_ID_AMV",
            Self::Vb => "AV_CODEC_ID_VB",
            Self::Pcx => "AV_CODEC_ID_PCX",
            Self::Indeo4 => "AV_CODEC_ID_INDEO4",
            Self::Indeo5 => "AV_CODEC_ID_INDEO5",
            Self::Mimic => "AV_CODEC_ID_MIMIC",
            Self::Rl2 => "AV_CODEC_ID_RL2",
            Self::Escape124 => "AV_CODEC_ID_ESCAPE124",
            Self::Dirac => "AV_CODEC_ID_DIRAC",
            Self::Bfi => "AV_CODEC_ID_BFI",
            Self::Cmv => "AV_CODEC_ID_CMV",
            Self::Motionpixels => "AV_CODEC_ID_MOTIONPIXELS",
            Self::Tgv => "AV_CODEC_ID_TGV",
            Self::Tgq => "AV_CODEC_ID_TGQ",
            Self::Tqi => "AV_CODEC_ID_TQI",
            Self::Aura => "AV_CODEC_ID_AURA",
            Self::Tmv => "AV_CODEC_ID_TMV",
            Self::V210 => "AV_CODEC_ID_V210",
            Self::Ayuv => "AV_CODEC_ID_AYUV",
            Self::Mad => "AV_CODEC_ID_MAD",
            Self::Frwu => "AV_CODEC_ID_FRWU",
            Self::Flashsv2 => "AV_CODEC_ID_FLASHSV2",
            Self::Anm => "AV_CODEC_ID_ANM",
            Self::Binkvideo => "AV_CODEC_ID_BINKVIDEO",
            Self::Kgv1 => "AV_CODEC_ID_KGV1",
            Self::Yop => "AV_CODEC_ID_YOP",
            Self::Vp4 => "AV_CODEC_ID_VP4",
            Self::Vp8 => "AV_CODEC_ID_VP8",
            Self::Mxpeg => "AV_CODEC_ID_MXPEG",
            Self::Lagarith => "AV_CODEC_ID_LAGARITH",
            Self::Prores => "AV_CODEC_ID_PRORES",
            Self::Jv => "AV_CODEC_ID_JV",
            Self::Dfa => "AV_CODEC_ID_DFA",
            Self::Wmv3image => "AV_CODEC_ID_WMV3IMAGE",
            Self::Vc1image => "AV_CODEC_ID_VC1IMAGE",
            Self::Utvideo => "AV_CODEC_ID_UTVIDEO",
            Self::BmvVideo => "AV_CODEC_ID_BMV_VIDEO",
            Self::Vble => "AV_CODEC_ID_VBLE",
            Self::Dxtory => "AV_CODEC_ID_DXTORY",
            Self::V410 => "AV_CODEC_ID_V410",
            Self::Cdxl => "AV_CODEC_ID_CDXL",
            Self::Mss1 => "AV_CODEC_ID_MSS1",
            Self::Msa1 => "AV_CODEC_ID_MSA1",
            Self::Tscc2 => "AV_CODEC_ID_TSCC2",
            Self::Mts2 => "AV_CODEC_ID_MTS2",
            Self::Cllc => "AV_CODEC_ID_CLLC",
            Self::Mss2 => "AV_CODEC_ID_MSS2",
            Self::Vp9 => "AV_CODEC_ID_VP9",
            Self::Av1 => "AV_CODEC_ID_AV1",
            Self::Aic => "AV_CODEC_ID_AIC",
            Self::G2m => "AV_CODEC_ID_G2M",
            Self::Hnm4Video => "AV_CODEC_ID_HNM4_VIDEO",
            Self::Hevc => "AV_CODEC_ID_HEVC",
            Self::Fic => "AV_CODEC_ID_FIC",
            Self::Vp7 => "AV_CODEC_ID_VP7",
            Self::Hqx => "AV_CODEC_ID_HQX",
            Self::Tdsc => "AV_CODEC_ID_TDSC",
            Self::HqHqa => "AV_CODEC_ID_HQ_HQA",
            Self::Hap => "AV_CODEC_ID_HAP",
            Self::Dxv => "AV_CODEC_ID_DXV",
            Self::Vvc => "AV_CODEC_ID_VVC",
            Self::V308 => "AV_CODEC_ID_V308",
            Self::V408 => "AV_CODEC_ID_V408",
            Self::Yuv4 => "AV_CODEC_ID_YUV4",
            Self::Magicyuv => "AV_CODEC_ID_MAGICYUV",
            Self::Cfhd => "AV_CODEC_ID_CFHD",
            Self::Pixlet => "AV_CODEC_ID_PIXLET",
            Self::Speedhq => "AV_CODEC_ID_SPEEDHQ",
            Self::Fmvc => "AV_CODEC_ID_FMVC",
            Self::Imm4 => "AV_CODEC_ID_IMM4",
            Self::Agm => "AV_CODEC_ID_AGM",
            Self::Imm5 => "AV_CODEC_ID_IMM5",
            Self::Notchlc => "AV_CODEC_ID_NOTCHLC",
            Self::Apv => "AV_CODEC_ID_APV",
            Self::PcmS16le => "AV_CODEC_ID_PCM_S16LE",
            Self::PcmS16be => "AV_CODEC_ID_PCM_S16BE",
            Self::PcmU16le => "AV_CODEC_ID_PCM_U16LE",
            Self::PcmU16be => "AV_CODEC_ID_PCM_U16BE",
            Self::PcmS8 => "AV_CODEC_ID_PCM_S8",
            Self::PcmU8 => "AV_CODEC_ID_PCM_U8",
            Self::PcmMulaw => "AV_CODEC_ID_PCM_MULAW",
            Self::PcmAlaw => "AV_CODEC_ID_PCM_ALAW",
            Self::PcmS32le => "AV_CODEC_ID_PCM_S32LE",
            Self::PcmS32be => "AV_CODEC_ID_PCM_S32BE",
            Self::PcmU32le => "AV_CODEC_ID_PCM_U32LE",
            Self::PcmU32be => "AV_CODEC_ID_PCM_U32BE",
            Self::PcmS24le => "AV_CODEC_ID_PCM_S24LE",
            Self::PcmS24be => "AV_CODEC_ID_PCM_S24BE",
            Self::PcmU24le => "AV_CODEC_ID_PCM_U24LE",
            Self::PcmU24be => "AV_CODEC_ID_PCM_U24BE",
            Self::PcmS24daud => "AV_CODEC_ID_PCM_S24DAUD",
            Self::PcmS16lePlanar => "AV_CODEC_ID_PCM_S16LE_PLANAR",
            Self::PcmF32be => "AV_CODEC_ID_PCM_F32BE",
            Self::PcmF32le => "AV_CODEC_ID_PCM_F32LE",
            Self::PcmF64be => "AV_CODEC_ID_PCM_F64BE",
            Self::PcmF64le => "AV_CODEC_ID_PCM_F64LE",
            Self::PcmBluray => "AV_CODEC_ID_PCM_BLURAY",
            Self::AdpcmImaQt => "AV_CODEC_ID_ADPCM_IMA_QT",
            Self::AdpcmImaWav => "AV_CODEC_ID_ADPCM_IMA_WAV",
            Self::AdpcmImaWs => "AV_CODEC_ID_ADPCM_IMA_WS",
            Self::AdpcmMs => "AV_CODEC_ID_ADPCM_MS",
            Self::Adpcm4xm => "AV_CODEC_ID_ADPCM_4XM",
            Self::AdpcmXa => "AV_CODEC_ID_ADPCM_XA",
            Self::AdpcmAdx => "AV_CODEC_ID_ADPCM_ADX",
            Self::AdpcmEa => "AV_CODEC_ID_ADPCM_EA",
            Self::AdpcmG726 => "AV_CODEC_ID_ADPCM_G726",
            Self::AdpcmG726le => "AV_CODEC_ID_ADPCM_G726LE",
            Self::AdpcmCt => "AV_CODEC_ID_ADPCM_CT",
            Self::AdpcmSwf => "AV_CODEC_ID_ADPCM_SWF",
            Self::AdpcmYamaha => "AV_CODEC_ID_ADPCM_YAMAHA",
            Self::AdpcmSbpro4 => "AV_CODEC_ID_ADPCM_SBPRO_4",
            Self::AdpcmSbpro3 => "AV_CODEC_ID_ADPCM_SBPRO_3",
            Self::AdpcmSbpro2 => "AV_CODEC_ID_ADPCM_SBPRO_2",
            Self::AdpcmThp => "AV_CODEC_ID_ADPCM_THP",
            Self::AdpcmImaAmv => "AV_CODEC_ID_ADPCM_IMA_AMV",
            Self::AdpcmEaR1 => "AV_CODEC_ID_ADPCM_EA_R1",
            Self::AdpcmEaR3 => "AV_CODEC_ID_ADPCM_EA_R3",
            Self::AdpcmImaEaSead => "AV_CODEC_ID_ADPCM_IMA_EA_SEAD",
            Self::AdpcmG722 => "AV_CODEC_ID_ADPCM_G722",
            Self::AdpcmImaApc => "AV_CODEC_ID_ADPCM_IMA_APC",
            Self::AmrNb => "AV_CODEC_ID_AMR_NB",
            Self::AmrWb => "AV_CODEC_ID_AMR_WB",
            Self::Ra144 => "AV_CODEC_ID_RA_144",
            Self::Ra288 => "AV_CODEC_ID_RA_288",
            Self::RoqDpcm => "AV_CODEC_ID_ROQ_DPCM",
            Self::InterplayDpcm => "AV_CODEC_ID_INTERPLAY_DPCM",
            Self::Mp2 => "AV_CODEC_ID_MP2",
            Self::Mp3 => "AV_CODEC_ID_MP3",
            Self::Aac => "AV_CODEC_ID_AAC",
            Self::Ac3 => "AV_CODEC_ID_AC3",
            Self::Dts => "AV_CODEC_ID_DTS",
            Self::Vorbis => "AV_CODEC_ID_VORBIS",
            Self::Dvaudio => "AV_CODEC_ID_DVAUDIO",
            Self::Wmav1 => "AV_CODEC_ID_WMAV1",
            Self::Wmav2 => "AV_CODEC_ID_WMAV2",
            Self::Mace3 => "AV_CODEC_ID_MACE3",
            Self::Mace6 => "AV_CODEC_ID_MACE6",
            Self::Vmdaudio => "AV_CODEC_ID_VMDAUDIO",
            Self::Flac => "AV_CODEC_ID_FLAC",
            Self::Shorten => "AV_CODEC_ID_SHORTEN",
            Self::Alac => "AV_CODEC_ID_ALAC",
            Self::Gsm => "AV_CODEC_ID_GSM",
            Self::Qdm2 => "AV_CODEC_ID_QDM2",
            Self::Qdmc => "AV_CODEC_ID_QDMC",
            Self::Qoa => "AV_CODEC_ID_QOA",
            Self::Cook => "AV_CODEC_ID_COOK",
            Self::Truespeech => "AV_CODEC_ID_TRUESPEECH",
            Self::Tta => "AV_CODEC_ID_TTA",
            Self::Smackaudio => "AV_CODEC_ID_SMACKAUDIO",
            Self::Qcelp => "AV_CODEC_ID_QCELP",
            Self::Wavpack => "AV_CODEC_ID_WAVPACK",
            Self::Dsicinaudio => "AV_CODEC_ID_DSICINAUDIO",
            Self::Imc => "AV_CODEC_ID_IMC",
            Self::Musepack7 => "AV_CODEC_ID_MUSEPACK7",
            Self::Mlp => "AV_CODEC_ID_MLP",
            Self::GsmMs => "AV_CODEC_ID_GSM_MS",
            Self::Atrac3 => "AV_CODEC_ID_ATRAC3",
            Self::Ape => "AV_CODEC_ID_APE",
            Self::Nellymoser => "AV_CODEC_ID_NELLYMOSER",
            Self::Musepack8 => "AV_CODEC_ID_MUSEPACK8",
            Self::Speex => "AV_CODEC_ID_SPEEX",
            Self::Codec2 => "AV_CODEC_ID_CODEC2",
            Self::Wmavoice => "AV_CODEC_ID_WMAVOICE",
            Self::Wmapro => "AV_CODEC_ID_WMAPRO",
            Self::Wmalossless => "AV_CODEC_ID_WMALOSSLESS",
            Self::Atrac3p => "AV_CODEC_ID_ATRAC3P",
            Self::Eac3 => "AV_CODEC_ID_EAC3",
            Self::Sipr => "AV_CODEC_ID_SIPR",
            Self::Twinvq => "AV_CODEC_ID_TWINVQ",
            Self::Truehd => "AV_CODEC_ID_TRUEHD",
            Self::Mp4als => "AV_CODEC_ID_MP4ALS",
            Self::Atrac1 => "AV_CODEC_ID_ATRAC1",
            Self::Atrac3al => "AV_CODEC_ID_ATRAC3AL",
            Self::Atrac3pal => "AV_CODEC_ID_ATRAC3PAL",
            Self::Atrac9 => "AV_CODEC_ID_ATRAC9",
            Self::BinkaudioRdft => "AV_CODEC_ID_BINKAUDIO_RDFT",
            Self::BinkaudioDct => "AV_CODEC_ID_BINKAUDIO_DCT",
            Self::AacLatm => "AV_CODEC_ID_AAC_LATM",
            Self::G723_1 => "AV_CODEC_ID_G723_1",
            Self::BmvAudio => "AV_CODEC_ID_BMV_AUDIO",
            Self::Ralf => "AV_CODEC_ID_RALF",
            Self::Iac => "AV_CODEC_ID_IAC",
            Self::Opus => "AV_CODEC_ID_OPUS",
            Self::Tak => "AV_CODEC_ID_TAK",
            Self::Metasound => "AV_CODEC_ID_METASOUND",
            Self::On2avc => "AV_CODEC_ID_ON2AVC",
            Self::Dfpwm => "AV_CODEC_ID_DFPWM",
            Self::DsdLsbf => "AV_CODEC_ID_DSD_LSBF",
            Self::DsdMsbf => "AV_CODEC_ID_DSD_MSBF",
            Self::DsdLsbfPlanar => "AV_CODEC_ID_DSD_LSBF_PLANAR",
            Self::DsdMsbfPlanar => "AV_CODEC_ID_DSD_MSBF_PLANAR",
            Self::DvdSubtitle => "AV_CODEC_ID_DVD_SUBTITLE",
            Self::DvbSubtitle => "AV_CODEC_ID_DVB_SUBTITLE",
            Self::Text => "AV_CODEC_ID_TEXT",
            Self::Xsub => "AV_CODEC_ID_XSUB",
            Self::Ssa => "AV_CODEC_ID_SSA",
            Self::MovText => "AV_CODEC_ID_MOV_TEXT",
            Self::HdmvPgsSubtitle => "AV_CODEC_ID_HDMV_PGS_SUBTITLE",
            Self::HdmvTextSubtitle => "AV_CODEC_ID_HDMV_TEXT_SUBTITLE",
            Self::DvbTeletext => "AV_CODEC_ID_DVB_TELETEXT",
        }
    }
}

impl fmt::Display for AvCodecId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.c_name())
    }
}

// ---------------------------------------------------------------------------
// Version gating and ES format representation
// ---------------------------------------------------------------------------

/// `libavcodec` version triple used to evaluate upstream `#if LIBAVCODEC_VERSION_CHECK(...)`
/// and `FF_API_V408_CODECID` compile-time conditionals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AvcodecVersion {
    pub major: u32,
    pub minor: u32,
    pub micro: u32,
}

impl AvcodecVersion {
    #[inline]
    pub const fn new(major: u32, minor: u32, micro: u32) -> Self {
        Self { major, minor, micro }
    }

    #[inline]
    pub const fn version_int(self) -> u32 {
        (self.major << 16) | (self.minor << 8) | self.micro
    }

    #[inline]
    pub const fn check(self, major: u32, minor: u32, micro: u32) -> bool {
        self.version_int() >= ((major << 16) | (minor << 8) | micro)
    }

    /// `FF_API_V408_CODECID` (`LIBAVCODEC_VERSION_MAJOR < 63`).
    #[inline]
    pub const fn ff_api_v408_codecid(self) -> bool {
        self.major < 63
    }
}

/// Default modern `libavcodec` version enabling all tables in `fourcc.c`.
pub const DEFAULT_LIBAVCODEC_VERSION: AvcodecVersion = AvcodecVersion::new(62, 1, 100);

/// Minimal elementary stream format descriptor (`es_format_t`) for codec lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub level: i32,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VLC_CODEC_UNKNOWN,
            original_fourcc: VLC_CODEC_UNKNOWN,
            profile: -1,
            level: -1,
        }
    }
}

impl EsFormat {
    /// Initializes an [`EsFormat`] matching `es_format_Init(fmt, cat, codec)`.
    pub const fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VLC_CODEC_UNKNOWN,
            profile: -1,
            level: -1,
        }
    }

    /// Sets `i_level` (e.g. `0x1000` to indicate VP8/VP9 alpha extradata).
    pub const fn with_level(mut self, level: i32) -> Self {
        self.level = level;
        self
    }

    /// Equivalent of `es_format_HasVpxAlpha(es)` (`include/vlc_es.h`).
    #[inline]
    pub const fn has_vpx_alpha(&self) -> bool {
        es_format_has_vpx_alpha(self)
    }
}

/// Equivalent of `es_format_HasVpxAlpha(const es_format_t *es)`.
#[inline]
pub const fn es_format_has_vpx_alpha(es: &EsFormat) -> bool {
    es.level != -1 && (es.level & 0x1000) == 0x1000
}

// ---------------------------------------------------------------------------
// Mapping table struct & tables (exact order from modules/codec/avcodec/fourcc.c)
// ---------------------------------------------------------------------------

/// `struct vlc_avcodec_fourcc`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcAvcodecFourcc {
    pub fourcc: VlcFourcc,
    pub codec: AvCodecId,
}

impl VlcAvcodecFourcc {
    pub const fn new(fourcc: VlcFourcc, codec: AvCodecId) -> Self {
        Self { fourcc, codec }
    }
}

pub type vlc_avcodec_fourcc = VlcAvcodecFourcc;

const fn entry(fourcc: VlcFourcc, codec: AvCodecId) -> VlcAvcodecFourcc {
    VlcAvcodecFourcc { fourcc, codec }
}

/// Video codec mappings (`video_codecs[]`), sorted by `AVCodecID` enumeration order.
pub const VIDEO_CODECS: &[VlcAvcodecFourcc] = &[
    entry(VLC_CODEC_MP1V, AvCodecId::Mpeg1Video),
    entry(VLC_CODEC_MP2V, AvCodecId::Mpeg2Video), // prefer MPEG2 over MPEG1
    entry(VLC_CODEC_MPGV, AvCodecId::Mpeg2Video), // prefer MPEG2 over MPEG1
    entry(VLC_CODEC_H261, AvCodecId::H261),
    entry(VLC_CODEC_H263, AvCodecId::H263),
    entry(VLC_CODEC_RV10, AvCodecId::Rv10),
    entry(VLC_CODEC_RV13, AvCodecId::Rv10),
    entry(VLC_CODEC_RV20, AvCodecId::Rv20),
    entry(VLC_CODEC_MJPG, AvCodecId::Mjpeg),
    entry(VLC_CODEC_MJPGB, AvCodecId::Mjpegb),
    entry(VLC_CODEC_LJPG, AvCodecId::Ljpeg),
    entry(VLC_CODEC_SP5X, AvCodecId::Sp5x),
    entry(VLC_CODEC_JPEGLS, AvCodecId::Jpegls),
    entry(VLC_CODEC_MP4V, AvCodecId::Mpeg4),
    entry(VLC_CODEC_RGB24, AvCodecId::RawVideo),
    entry(VLC_CODEC_BGR24, AvCodecId::RawVideo),
    entry(VLC_CODEC_RGB332, AvCodecId::RawVideo),
    entry(VLC_CODEC_RGB233, AvCodecId::RawVideo),
    entry(VLC_CODEC_BGR233, AvCodecId::RawVideo),
    entry(VLC_CODEC_RGBA, AvCodecId::RawVideo),
    entry(VLC_CODEC_ARGB, AvCodecId::RawVideo),
    entry(VLC_CODEC_ABGR, AvCodecId::RawVideo),
    entry(VLC_CODEC_RGBX, AvCodecId::RawVideo),
    entry(VLC_CODEC_XRGB, AvCodecId::RawVideo),
    entry(VLC_CODEC_XBGR, AvCodecId::RawVideo),
    entry(VLC_CODEC_BGRX, AvCodecId::RawVideo),
    entry(VLC_CODEC_RGB565BE, AvCodecId::RawVideo),
    entry(VLC_CODEC_RGB565LE, AvCodecId::RawVideo),
    entry(VLC_CODEC_BGR565BE, AvCodecId::RawVideo),
    entry(VLC_CODEC_BGR565LE, AvCodecId::RawVideo),
    entry(VLC_CODEC_DIV1, AvCodecId::Msmpeg4v1),
    entry(VLC_CODEC_DIV2, AvCodecId::Msmpeg4v2),
    entry(VLC_CODEC_DIV3, AvCodecId::Msmpeg4v3),
    entry(VLC_CODEC_WMV1, AvCodecId::Wmv1),
    entry(VLC_CODEC_WMV2, AvCodecId::Wmv2),
    entry(VLC_CODEC_H263P, AvCodecId::H263p),
    entry(VLC_CODEC_H263I, AvCodecId::H263i),
    entry(VLC_CODEC_FLV1, AvCodecId::Flv1),
    entry(VLC_CODEC_SVQ1, AvCodecId::Svq1),
    entry(VLC_CODEC_SVQ3, AvCodecId::Svq3),
    entry(VLC_CODEC_DV, AvCodecId::Dvvideo),
    entry(VLC_CODEC_HUFFYUV, AvCodecId::Huffyuv),
    entry(VLC_CODEC_CYUV, AvCodecId::Cyuv),
    entry(VLC_CODEC_H264, AvCodecId::H264),
    entry(VLC_CODEC_INDEO3, AvCodecId::Indeo3),
    entry(VLC_CODEC_VP3, AvCodecId::Vp3),
    entry(VLC_CODEC_THEORA, AvCodecId::Theora),
    #[cfg(target_endian = "little")]
    entry(VLC_CODEC_ASV1, AvCodecId::Asv1),
    #[cfg(target_endian = "little")]
    entry(VLC_CODEC_ASV2, AvCodecId::Asv2),
    entry(VLC_CODEC_FFV1, AvCodecId::Ffv1),
    entry(VLC_CODEC_4XM, AvCodecId::FourXm),
    entry(VLC_CODEC_VCR1, AvCodecId::Vcr1),
    entry(VLC_CODEC_CLJR, AvCodecId::Cljr),
    entry(VLC_CODEC_MDEC, AvCodecId::Mdec),
    entry(VLC_CODEC_ROQ, AvCodecId::Roq),
    entry(VLC_CODEC_INTERPLAY, AvCodecId::InterplayVideo),
    entry(VLC_CODEC_XAN_WC3, AvCodecId::XanWc3),
    entry(VLC_CODEC_XAN_WC4, AvCodecId::XanWc4),
    entry(VLC_CODEC_RPZA, AvCodecId::Rpza),
    entry(VLC_CODEC_CINEPAK, AvCodecId::Cinepak),
    entry(VLC_CODEC_WS_VQA, AvCodecId::WsVqa),
    entry(VLC_CODEC_MSRLE, AvCodecId::Msrle),
    entry(VLC_CODEC_MSVIDEO1, AvCodecId::Msvideo1),
    entry(VLC_CODEC_IDCIN, AvCodecId::Idcin),
    entry(VLC_CODEC_8BPS, AvCodecId::EightBps),
    entry(VLC_CODEC_SMC, AvCodecId::Smc),
    entry(VLC_CODEC_FLIC, AvCodecId::Flic),
    entry(VLC_CODEC_TRUEMOTION1, AvCodecId::Truemotion1),
    entry(VLC_CODEC_VMDVIDEO, AvCodecId::Vmdvideo),
    entry(VLC_CODEC_LCL_MSZH, AvCodecId::Mszh),
    entry(VLC_CODEC_LCL_ZLIB, AvCodecId::Zlib),
    entry(VLC_CODEC_QTRLE, AvCodecId::Qtrle),
    entry(VLC_CODEC_QOI, AvCodecId::Qoi),
    entry(VLC_CODEC_TSCC, AvCodecId::Tscc),
    entry(VLC_CODEC_ULTI, AvCodecId::Ulti),
    entry(VLC_CODEC_QDRAW, AvCodecId::Qdraw),
    entry(VLC_CODEC_VIXL, AvCodecId::Vixl),
    entry(VLC_CODEC_QPEG, AvCodecId::Qpeg),
    entry(VLC_CODEC_PNG, AvCodecId::Png),
    entry(VLC_CODEC_PNM, AvCodecId::Ppm),
    entry(VLC_CODEC_PPM, AvCodecId::Ppm),
    entry(VLC_CODEC_PGM, AvCodecId::Pgm),
    entry(VLC_CODEC_PGMYUV, AvCodecId::Pgmyuv),
    entry(VLC_CODEC_PAM, AvCodecId::Pam),
    entry(VLC_CODEC_FFVHUFF, AvCodecId::Ffvhuff),
    entry(VLC_CODEC_RV30, AvCodecId::Rv30),
    entry(VLC_CODEC_RV40, AvCodecId::Rv40),
    entry(VLC_CODEC_VC1, AvCodecId::Vc1),
    entry(VLC_CODEC_WMVA, AvCodecId::Vc1),
    entry(VLC_CODEC_WMV3, AvCodecId::Wmv3),
    entry(VLC_CODEC_WMVP, AvCodecId::Wmv3),
    entry(VLC_CODEC_LOCO, AvCodecId::Loco),
    entry(VLC_CODEC_WNV1, AvCodecId::Wnv1),
    entry(VLC_CODEC_AASC, AvCodecId::Aasc),
    entry(VLC_CODEC_INDEO2, AvCodecId::Indeo2),
    entry(VLC_CODEC_FRAPS, AvCodecId::Fraps),
    entry(VLC_CODEC_TRUEMOTION2, AvCodecId::Truemotion2),
    entry(VLC_CODEC_BMP, AvCodecId::Bmp),
    entry(VLC_CODEC_CSCD, AvCodecId::Cscd),
    entry(VLC_CODEC_MMVIDEO, AvCodecId::Mmvideo),
    entry(VLC_CODEC_ZMBV, AvCodecId::Zmbv),
    entry(VLC_CODEC_AVS, AvCodecId::Avs),
    entry(VLC_CODEC_SMACKVIDEO, AvCodecId::Smackvideo),
    entry(VLC_CODEC_NUV, AvCodecId::Nuv),
    entry(VLC_CODEC_KMVC, AvCodecId::Kmvc),
    entry(VLC_CODEC_FLASHSV, AvCodecId::Flashsv),
    entry(VLC_CODEC_CAVS, AvCodecId::Cavs),
    entry(VLC_CODEC_CAVS2, AvCodecId::Avs2),
    entry(VLC_CODEC_CAVS3, AvCodecId::Avs3),
    entry(VLC_CODEC_JPEG2000, AvCodecId::Jpeg2000),
    entry(VLC_CODEC_VMNC, AvCodecId::Vmnc),
    entry(VLC_CODEC_VP5, AvCodecId::Vp5),
    entry(VLC_CODEC_VP6, AvCodecId::Vp6),
    entry(VLC_CODEC_VP6F, AvCodecId::Vp6f),
    entry(VLC_CODEC_TARGA, AvCodecId::Targa),
    entry(VLC_CODEC_DSICINVIDEO, AvCodecId::Dsicinvideo),
    entry(VLC_CODEC_TIERTEXSEQVIDEO, AvCodecId::Tiertexseqvideo),
    entry(VLC_CODEC_TIFF, AvCodecId::Tiff),
    entry(VLC_CODEC_GIF, AvCodecId::Gif),
    entry(VLC_CODEC_DXA, AvCodecId::Dxa),
    entry(VLC_CODEC_DNXHD, AvCodecId::Dnxhd),
    entry(VLC_CODEC_THP, AvCodecId::Thp),
    entry(VLC_CODEC_SGI, AvCodecId::Sgi),
    entry(VLC_CODEC_C93, AvCodecId::C93),
    entry(VLC_CODEC_BETHSOFTVID, AvCodecId::Bethsoftvid),
    entry(VLC_CODEC_TXD, AvCodecId::Txd),
    entry(VLC_CODEC_VP6A, AvCodecId::Vp6a),
    entry(VLC_CODEC_AMV, AvCodecId::Amv),
    entry(VLC_CODEC_VB, AvCodecId::Vb),
    entry(VLC_CODEC_PCX, AvCodecId::Pcx),
    entry(VLC_CODEC_INDEO4, AvCodecId::Indeo4),
    entry(VLC_CODEC_INDEO5, AvCodecId::Indeo5),
    entry(VLC_CODEC_MIMIC, AvCodecId::Mimic),
    entry(VLC_CODEC_RL2, AvCodecId::Rl2),
    entry(VLC_CODEC_ESCAPE124, AvCodecId::Escape124),
    entry(VLC_CODEC_DIRAC, AvCodecId::Dirac),
    entry(VLC_CODEC_BFI, AvCodecId::Bfi),
    entry(VLC_CODEC_CMV, AvCodecId::Cmv),
    entry(VLC_CODEC_MOTIONPIXELS, AvCodecId::Motionpixels),
    entry(VLC_CODEC_TGV, AvCodecId::Tgv),
    entry(VLC_CODEC_TGQ, AvCodecId::Tgq),
    entry(VLC_CODEC_TQI, AvCodecId::Tqi),
    entry(VLC_CODEC_AURA, AvCodecId::Aura),
    entry(VLC_CODEC_TMV, AvCodecId::Tmv),
    entry(VLC_CODEC_V210, AvCodecId::V210),
    entry(VLC_CODEC_VUYA, AvCodecId::RawVideo),
    entry(VLC_CODEC_MAD, AvCodecId::Mad),
    entry(VLC_CODEC_FRWU, AvCodecId::Frwu),
    entry(VLC_CODEC_FLASHSV2, AvCodecId::Flashsv2),
    entry(VLC_CODEC_ANM, AvCodecId::Anm),
    entry(VLC_CODEC_BINKVIDEO, AvCodecId::Binkvideo),
    entry(VLC_CODEC_KGV1, AvCodecId::Kgv1),
    entry(VLC_CODEC_YOP, AvCodecId::Yop),
    entry(VLC_CODEC_VP4, AvCodecId::Vp4),
    entry(VLC_CODEC_VP8, AvCodecId::Vp8),
    entry(VLC_CODEC_MXPEG, AvCodecId::Mxpeg),
    entry(VLC_CODEC_LAGARITH, AvCodecId::Lagarith),
    entry(VLC_CODEC_PRORES, AvCodecId::Prores),
    entry(VLC_CODEC_JV, AvCodecId::Jv),
    entry(VLC_CODEC_DFA, AvCodecId::Dfa),
    entry(VLC_CODEC_WMVP, AvCodecId::Wmv3image),
    entry(VLC_CODEC_WMVP2, AvCodecId::Vc1image),
    entry(VLC_CODEC_UTVIDEO, AvCodecId::Utvideo),
    entry(VLC_CODEC_BMVVIDEO, AvCodecId::BmvVideo),
    entry(VLC_CODEC_VBLE, AvCodecId::Vble),
    entry(VLC_CODEC_DXTORY, AvCodecId::Dxtory),
    entry(VLC_CODEC_V410, AvCodecId::V410),
    entry(VLC_CODEC_CDXL, AvCodecId::Cdxl),
    entry(VLC_CODEC_MSS1, AvCodecId::Mss1),
    entry(VLC_CODEC_MSA1, AvCodecId::Msa1),
    entry(VLC_CODEC_TSC2, AvCodecId::Tscc2),
    entry(VLC_CODEC_MTS2, AvCodecId::Mts2),
    entry(VLC_CODEC_CLLC, AvCodecId::Cllc),
    entry(VLC_CODEC_MSS2, AvCodecId::Mss2),
    entry(VLC_CODEC_VP9, AvCodecId::Vp9),
    entry(VLC_CODEC_VP9ALPHA_ES, AvCodecId::Vp9),
    entry(VLC_CODEC_AV1, AvCodecId::Av1),
    entry(VLC_CODEC_ICOD, AvCodecId::Aic),
    entry(VLC_CODEC_G2M4, AvCodecId::G2m),
    entry(VLC_CODEC_G2M2, AvCodecId::G2m),
    entry(VLC_CODEC_G2M3, AvCodecId::G2m),
    entry(VLC_CODEC_HNM4_VIDEO, AvCodecId::Hnm4Video),
    entry(VLC_CODEC_HEVC, AvCodecId::Hevc),
    entry(VLC_CODEC_FIC, AvCodecId::Fic),
    entry(VLC_CODEC_VP7, AvCodecId::Vp7),
    entry(VLC_CODEC_HQX, AvCodecId::Hqx),
    entry(VLC_CODEC_TDSC, AvCodecId::Tdsc),
    entry(VLC_CODEC_HQ_HQA, AvCodecId::HqHqa),
    entry(VLC_CODEC_HAP, AvCodecId::Hap),
    entry(VLC_CODEC_DXV, AvCodecId::Dxv),
    entry(VLC_CODEC_VVC, AvCodecId::Vvc),
    entry(VLC_CODEC_V308, AvCodecId::V308),
    entry(VLC_CODEC_V408, AvCodecId::V408),
    entry(VLC_CODEC_YUV4, AvCodecId::Yuv4),
    entry(VLC_CODEC_MAGICYUV, AvCodecId::Magicyuv),
    entry(VLC_CODEC_CINEFORM, AvCodecId::Cfhd),
    entry(VLC_CODEC_PIXLET, AvCodecId::Pixlet),
    entry(VLC_CODEC_SPEEDHQ, AvCodecId::Speedhq),
    entry(VLC_CODEC_FMVC, AvCodecId::Fmvc),
    entry(VLC_CODEC_IMM4, AvCodecId::Imm4),
    entry(VLC_CODEC_AGM, AvCodecId::Agm),
    entry(VLC_CODEC_IMM5, AvCodecId::Imm5),
    entry(VLC_CODEC_NOTCHLC, AvCodecId::Notchlc),
    entry(VLC_CODEC_APV, AvCodecId::Apv),
];

/// Audio codec mappings (`audio_codecs[]`), sorted by `AVCodecID` enumeration order.
pub const AUDIO_CODECS: &[VlcAvcodecFourcc] = &[
    // PCM
    entry(VLC_CODEC_S16L, AvCodecId::PcmS16le),
    entry(VLC_CODEC_S16B, AvCodecId::PcmS16be),
    entry(VLC_CODEC_U16L, AvCodecId::PcmU16le),
    entry(VLC_CODEC_U16B, AvCodecId::PcmU16be),
    entry(VLC_CODEC_S8, AvCodecId::PcmS8),
    entry(VLC_CODEC_U8, AvCodecId::PcmU8),
    entry(VLC_CODEC_MULAW, AvCodecId::PcmMulaw),
    entry(VLC_CODEC_ALAW, AvCodecId::PcmAlaw),
    entry(VLC_CODEC_S32L, AvCodecId::PcmS32le),
    entry(VLC_CODEC_S32B, AvCodecId::PcmS32be),
    entry(VLC_CODEC_U32L, AvCodecId::PcmU32le),
    entry(VLC_CODEC_U32B, AvCodecId::PcmU32be),
    entry(VLC_CODEC_S24L, AvCodecId::PcmS24le),
    entry(VLC_CODEC_S24B, AvCodecId::PcmS24be),
    entry(VLC_CODEC_U24L, AvCodecId::PcmU24le),
    entry(VLC_CODEC_U24B, AvCodecId::PcmU24be),
    entry(VLC_CODEC_S24DAUD, AvCodecId::PcmS24daud),
    entry(VLC_CODEC_S16L_PLANAR, AvCodecId::PcmS16lePlanar),
    entry(VLC_CODEC_F32B, AvCodecId::PcmF32be),
    entry(VLC_CODEC_F32L, AvCodecId::PcmF32le),
    entry(VLC_CODEC_F64B, AvCodecId::PcmF64be),
    entry(VLC_CODEC_F64L, AvCodecId::PcmF64le),
    entry(VLC_CODEC_BD_LPCM, AvCodecId::PcmBluray),
    // ADPCM
    entry(VLC_CODEC_ADPCM_IMA_QT, AvCodecId::AdpcmImaQt),
    entry(VLC_CODEC_ADPCM_IMA_WAV, AvCodecId::AdpcmImaWav),
    entry(VLC_CODEC_ADPCM_IMA_WS, AvCodecId::AdpcmImaWs),
    entry(VLC_CODEC_ADPCM_MS, AvCodecId::AdpcmMs),
    entry(VLC_CODEC_ADPCM_4XM, AvCodecId::Adpcm4xm),
    entry(VLC_CODEC_ADPCM_XA, AvCodecId::AdpcmXa),
    entry(VLC_CODEC_ADPCM_ADX, AvCodecId::AdpcmAdx),
    entry(VLC_CODEC_ADPCM_EA, AvCodecId::AdpcmEa),
    entry(VLC_CODEC_ADPCM_G726, AvCodecId::AdpcmG726),
    entry(VLC_CODEC_ADPCM_G726_LE, AvCodecId::AdpcmG726le),
    entry(VLC_CODEC_ADPCM_CREATIVE, AvCodecId::AdpcmCt),
    entry(VLC_CODEC_ADPCM_SWF, AvCodecId::AdpcmSwf),
    entry(VLC_CODEC_ADPCM_YAMAHA, AvCodecId::AdpcmYamaha),
    entry(VLC_CODEC_ADPCM_SBPRO_4, AvCodecId::AdpcmSbpro4),
    entry(VLC_CODEC_ADPCM_SBPRO_3, AvCodecId::AdpcmSbpro3),
    entry(VLC_CODEC_ADPCM_SBPRO_2, AvCodecId::AdpcmSbpro2),
    entry(VLC_CODEC_ADPCM_THP, AvCodecId::AdpcmThp),
    entry(VLC_CODEC_ADPCM_IMA_AMV, AvCodecId::AdpcmImaAmv),
    entry(VLC_CODEC_ADPCM_EA_R1, AvCodecId::AdpcmEaR1),
    entry(VLC_CODEC_ADPCM_EA_R3, AvCodecId::AdpcmEaR3),
    entry(VLC_CODEC_ADPCM_IMA_EA_SEAD, AvCodecId::AdpcmImaEaSead),
    entry(VLC_CODEC_ADPCM_G722, AvCodecId::AdpcmG722),
    entry(VLC_CODEC_ADPCM_IMA_APC, AvCodecId::AdpcmImaApc),
    // AMR
    entry(VLC_CODEC_AMR_NB, AvCodecId::AmrNb),
    entry(VLC_CODEC_AMR_WB, AvCodecId::AmrWb),
    // RealAudio
    entry(VLC_CODEC_RA_144, AvCodecId::Ra144),
    entry(VLC_CODEC_RA_288, AvCodecId::Ra288),
    // DPCM
    entry(VLC_CODEC_ROQ_DPCM, AvCodecId::RoqDpcm),
    entry(VLC_CODEC_INTERPLAY_DPCM, AvCodecId::InterplayDpcm),
    // Audio codecs
    entry(VLC_CODEC_MPGA, AvCodecId::Mp2),
    entry(VLC_CODEC_MP2, AvCodecId::Mp2),
    entry(VLC_CODEC_MP3, AvCodecId::Mp3),
    entry(VLC_CODEC_MP4A, AvCodecId::Aac),
    entry(VLC_CODEC_A52, AvCodecId::Ac3),
    entry(VLC_CODEC_DTS, AvCodecId::Dts),
    entry(VLC_CODEC_VORBIS, AvCodecId::Vorbis),
    entry(VLC_CODEC_DVAUDIO, AvCodecId::Dvaudio),
    entry(VLC_CODEC_WMA1, AvCodecId::Wmav1),
    entry(VLC_CODEC_WMA2, AvCodecId::Wmav2),
    entry(VLC_CODEC_MACE3, AvCodecId::Mace3),
    entry(VLC_CODEC_MACE6, AvCodecId::Mace6),
    entry(VLC_CODEC_VMDAUDIO, AvCodecId::Vmdaudio),
    entry(VLC_CODEC_FLAC, AvCodecId::Flac),
    entry(VLC_CODEC_SHORTEN, AvCodecId::Shorten),
    entry(VLC_CODEC_ALAC, AvCodecId::Alac),
    entry(VLC_CODEC_GSM, AvCodecId::Gsm),
    entry(VLC_CODEC_QDM2, AvCodecId::Qdm2),
    entry(VLC_CODEC_QDMC, AvCodecId::Qdmc),
    entry(VLC_CODEC_QOA, AvCodecId::Qoa),
    entry(VLC_CODEC_COOK, AvCodecId::Cook),
    entry(VLC_CODEC_TRUESPEECH, AvCodecId::Truespeech),
    entry(VLC_CODEC_TTA, AvCodecId::Tta),
    entry(VLC_CODEC_SMACKAUDIO, AvCodecId::Smackaudio),
    entry(VLC_CODEC_QCELP, AvCodecId::Qcelp),
    entry(VLC_CODEC_WAVPACK, AvCodecId::Wavpack),
    entry(VLC_CODEC_DSICINAUDIO, AvCodecId::Dsicinaudio),
    entry(VLC_CODEC_IMC, AvCodecId::Imc),
    entry(VLC_CODEC_MUSEPACK7, AvCodecId::Musepack7),
    entry(VLC_CODEC_MLP, AvCodecId::Mlp),
    entry(VLC_CODEC_GSM_MS, AvCodecId::GsmMs),
    entry(VLC_CODEC_ATRAC3, AvCodecId::Atrac3),
    entry(VLC_CODEC_APE, AvCodecId::Ape),
    entry(VLC_CODEC_NELLYMOSER, AvCodecId::Nellymoser),
    entry(VLC_CODEC_MUSEPACK8, AvCodecId::Musepack8),
    entry(VLC_CODEC_SPEEX, AvCodecId::Speex),
    entry(VLC_CODEC_CODEC2, AvCodecId::Codec2),
    entry(VLC_CODEC_WMAS, AvCodecId::Wmavoice),
    entry(VLC_CODEC_WMAP, AvCodecId::Wmapro),
    entry(VLC_CODEC_WMAL, AvCodecId::Wmalossless),
    entry(VLC_CODEC_ATRAC3P, AvCodecId::Atrac3p),
    entry(VLC_CODEC_EAC3, AvCodecId::Eac3),
    entry(VLC_CODEC_SIPR, AvCodecId::Sipr),
    entry(VLC_CODEC_TWINVQ, AvCodecId::Twinvq),
    entry(VLC_CODEC_TRUEHD, AvCodecId::Truehd),
    entry(VLC_CODEC_ALS, AvCodecId::Mp4als),
    entry(VLC_CODEC_ATRAC1, AvCodecId::Atrac1),
    entry(VLC_CODEC_ATRAC3AL, AvCodecId::Atrac3al),
    entry(VLC_CODEC_ATRAC3PAL, AvCodecId::Atrac3pal),
    entry(VLC_CODEC_ATRAC9, AvCodecId::Atrac9),
    entry(VLC_CODEC_BINKAUDIO_RDFT, AvCodecId::BinkaudioRdft),
    entry(VLC_CODEC_BINKAUDIO_DCT, AvCodecId::BinkaudioDct),
    entry(VLC_CODEC_MP4A, AvCodecId::AacLatm),
    entry(VLC_CODEC_G723_1, AvCodecId::G723_1),
    entry(VLC_CODEC_BMVAUDIO, AvCodecId::BmvAudio),
    entry(VLC_CODEC_RALF, AvCodecId::Ralf),
    entry(VLC_CODEC_INDEO_AUDIO, AvCodecId::Iac),
    entry(VLC_CODEC_OPUS, AvCodecId::Opus),
    entry(VLC_CODEC_TAK, AvCodecId::Tak),
    entry(VLC_CODEC_METASOUND, AvCodecId::Metasound),
    entry(VLC_CODEC_ON2AVC, AvCodecId::On2avc),
    entry(VLC_CODEC_DFPWM, AvCodecId::Dfpwm),
    // DSD
    entry(VLC_CODEC_DSD_LSBF, AvCodecId::DsdLsbf),
    entry(VLC_CODEC_DSD_MSBF, AvCodecId::DsdMsbf),
    entry(VLC_CODEC_DSD_LSBF_PLANAR, AvCodecId::DsdLsbfPlanar),
    entry(VLC_CODEC_DSD_MSBF_PLANAR, AvCodecId::DsdMsbfPlanar),
];

/// Subtitle stream mappings (`spu_codecs[]`), sorted by `AVCodecID` enumeration order.
pub const SPU_CODECS: &[VlcAvcodecFourcc] = &[
    entry(VLC_CODEC_SPU, AvCodecId::DvdSubtitle),
    entry(VLC_CODEC_DVBS, AvCodecId::DvbSubtitle),
    entry(VLC_CODEC_SUBT, AvCodecId::Text),
    entry(VLC_CODEC_XSUB, AvCodecId::Xsub),
    entry(VLC_CODEC_SSA, AvCodecId::Ssa),
    entry(VLC_CODEC_TX3G, AvCodecId::MovText),
    entry(VLC_CODEC_BD_PG, AvCodecId::HdmvPgsSubtitle),
    entry(VLC_CODEC_BD_TEXT, AvCodecId::HdmvTextSubtitle),
    entry(VLC_CODEC_TELETEXT, AvCodecId::DvbTeletext),
];

/// Evaluates the `#if LIBAVCODEC_VERSION_CHECK(...)` and `#if FF_API_V408_CODECID`
/// conditionals from `modules/codec/avcodec/fourcc.c` for a given `libavcodec` version.
const fn resolve_entry_for_version(
    e: VlcAvcodecFourcc,
    version: AvcodecVersion,
) -> Option<VlcAvcodecFourcc> {
    if e.fourcc.0 == VLC_CODEC_QOI.0 {
        return if version.check(59, 33, 100) {
            Some(e)
        } else {
            None
        };
    }
    if e.fourcc.0 == VLC_CODEC_VUYA.0 {
        return Some(VlcAvcodecFourcc {
            fourcc: VLC_CODEC_VUYA,
            codec: if version.check(59, 42, 102) {
                AvCodecId::RawVideo
            } else {
                AvCodecId::Ayuv
            },
        });
    }
    if e.fourcc.0 == VLC_CODEC_V410.0
        || e.fourcc.0 == VLC_CODEC_V308.0
        || e.fourcc.0 == VLC_CODEC_V408.0
    {
        return if version.ff_api_v408_codecid() {
            Some(e)
        } else {
            None
        };
    }
    if e.fourcc.0 == VLC_CODEC_VVC.0 {
        return if version.check(61, 3, 100) {
            Some(e)
        } else {
            None
        };
    }
    if e.fourcc.0 == VLC_CODEC_APV.0 {
        return if version.check(62, 1, 100) {
            Some(e)
        } else {
            None
        };
    }
    if e.fourcc.0 == VLC_CODEC_QOA.0 {
        return if version.check(60, 35, 100) {
            Some(e)
        } else {
            None
        };
    }
    if e.fourcc.0 == VLC_CODEC_DFPWM.0 {
        return if version.check(59, 23, 100) {
            Some(e)
        } else {
            None
        };
    }
    Some(e)
}

// ---------------------------------------------------------------------------
// Self-contained FourCC canonicalization & description helpers
// ---------------------------------------------------------------------------

/// Self-contained equivalent of `vlc_fourcc_GetCodec(i_cat, i_fourcc)` for
/// common canonical/alias FourCCs; returns `fourcc` unchanged when no alias applies.
pub fn vlc_fourcc_get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    match cat {
        EsCategory::Video | EsCategory::Unknown => match fourcc.to_bytes() {
            [b'm', b'1', b'v', b' '] | [b'm', b'p', b'g', b'1'] | [b'B', b'W', b'1', b'0'] => {
                VLC_CODEC_MP1V
            }
            [b'm', b'p', b'e', b'g']
            | [b'M', b'P', b'E', b'G']
            | [b'm', b'p', b'g', b'2']
            | [b'M', b'P', b'G', b'2']
            | [b'H', b'2', b'6', b'2'] => VLC_CODEC_MP2V,
            [b'D', b'I', b'V', b'X']
            | [b'd', b'i', b'v', b'x']
            | [b'M', b'P', b'4', b'S']
            | [b'm', b'p', b'4', b's']
            | [b'M', b'4', b'S', b'2']
            | [b'm', b'4', b's', b'2']
            | [b'M', b'P', b'4', b'V']
            | [b'F', b'M', b'P', b'4']
            | [b'f', b'm', b'p', b'4']
            | [b'X', b'V', b'I', b'D']
            | [b'x', b'v', b'i', b'd']
            | [b'D', b'X', b'5', b'0']
            | [b'd', b'x', b'5', b'0'] => VLC_CODEC_MP4V,
            [b'd', b'i', b'v', b'1']
            | [b'M', b'P', b'G', b'4']
            | [b'm', b'p', b'g', b'4']
            | [b'm', b'p', b'4', b'1'] => VLC_CODEC_DIV1,
            [b'd', b'i', b'v', b'2']
            | [b'M', b'P', b'4', b'2']
            | [b'm', b'p', b'4', b'2'] => VLC_CODEC_DIV2,
            [b'd', b'i', b'v', b'3']
            | [b'M', b'P', b'G', b'3']
            | [b'm', b'p', b'g', b'3']
            | [b'M', b'P', b'4', b'3']
            | [b'm', b'p', b'4', b'3']
            | [b'D', b'I', b'V', b'4']
            | [b'd', b'i', b'v', b'4']
            | [b'D', b'I', b'V', b'5']
            | [b'd', b'i', b'v', b'5']
            | [b'D', b'I', b'V', b'6']
            | [b'd', b'i', b'v', b'6'] => VLC_CODEC_DIV3,
            [b'H', b'2', b'6', b'4']
            | [b'a', b'v', b'c', b'1']
            | [b'A', b'V', b'C', b'1']
            | [b'x', b'2', b'6', b'4']
            | [b'X', b'2', b'6', b'4'] => VLC_CODEC_H264,
            [b'H', b'E', b'V', b'C']
            | [b'h', b'v', b'c', b'1']
            | [b'h', b'e', b'v', b'1']
            | [b'H', b'2', b'6', b'5']
            | [b'h', b'2', b'6', b'5'] => VLC_CODEC_HEVC,
            [b'v', b'v', b'c', b'1']
            | [b'V', b'V', b'C', b'1']
            | [b'H', b'2', b'6', b'6'] => VLC_CODEC_VVC,
            [b'A', b'V', b'0', b'1'] => VLC_CODEC_AV1,
            [b'V', b'P', b'8', b'0'] => VLC_CODEC_VP8,
            [b'V', b'P', b'9', b'0'] => VLC_CODEC_VP9,
            [b'm', b'j', b'p', b'g'] | [b'J', b'P', b'E', b'G'] => VLC_CODEC_MJPG,
            _ => fourcc,
        },
        EsCategory::Audio => match fourcc.to_bytes() {
            [b'm', b'p', b'4', b'a'] | [b'M', b'P', b'4', b'A'] => VLC_CODEC_MP4A,
            [b'a', b'c', b'-', b'3'] | [b'A', b'C', b'-', b'3'] => VLC_CODEC_A52,
            [b'e', b'c', b'-', b'3'] | [b'E', b'C', b'-', b'3'] => VLC_CODEC_EAC3,
            [b'o', b'p', b'u', b's'] => VLC_CODEC_OPUS,
            [b'F', b'L', b'A', b'C'] => VLC_CODEC_FLAC,
            _ => fourcc,
        },
        EsCategory::Spu => fourcc,
        EsCategory::Data => fourcc,
    }
}

/// Self-contained equivalent of `vlc_fourcc_GetDescription(i_cat, i_fourcc)`.
/// Returns `""` if no description is known for `fourcc` in `cat`.
pub fn vlc_fourcc_get_description(cat: EsCategory, fourcc: VlcFourcc) -> &'static str {
    let fcc = vlc_fourcc_get_codec(cat, fourcc);
    match cat {
        EsCategory::Video => video_description(fcc),
        EsCategory::Audio => audio_description(fcc),
        EsCategory::Spu => spu_description(fcc),
        EsCategory::Unknown => {
            let v = video_description(fcc);
            if !v.is_empty() {
                return v;
            }
            let a = audio_description(fcc);
            if !a.is_empty() {
                return a;
            }
            spu_description(fcc)
        }
        EsCategory::Data => "",
    }
}

fn video_description(fcc: VlcFourcc) -> &'static str {
    match fcc {
        x if x == VLC_CODEC_MP1V => "MPEG-1 Video",
        x if x == VLC_CODEC_MP2V => "MPEG-2 Video",
        x if x == VLC_CODEC_MPGV => "MPEG-1/2 Video",
        x if x == VLC_CODEC_H261 => "H.261",
        x if x == VLC_CODEC_H263 => "H.263",
        x if x == VLC_CODEC_RV10 => "RealVideo 1.0",
        x if x == VLC_CODEC_RV13 => "RealVideo 1.3",
        x if x == VLC_CODEC_RV20 => "RealVideo 2.0",
        x if x == VLC_CODEC_MJPG => "Motion JPEG Video",
        x if x == VLC_CODEC_MJPGB => "Motion JPEG B Video",
        x if x == VLC_CODEC_LJPG => "Lossless JPEG",
        x if x == VLC_CODEC_SP5X => "Sunplus JPEG (SP5X)",
        x if x == VLC_CODEC_JPEGLS => "JPEG-LS",
        x if x == VLC_CODEC_MP4V => "MPEG-4 Video",
        x if x == VLC_CODEC_RGB24 => "24 bits RGB",
        x if x == VLC_CODEC_BGR24 => "24 bits BGR",
        x if x == VLC_CODEC_RGB332 => "8 bits RGB (R3G3B2)",
        x if x == VLC_CODEC_RGB233 => "8 bits RGB (R2G3B3)",
        x if x == VLC_CODEC_BGR233 => "8 bits BGR (B2G3R3)",
        x if x == VLC_CODEC_RGBA => "32 bits RGBA",
        x if x == VLC_CODEC_ARGB => "32 bits ARGB",
        x if x == VLC_CODEC_ABGR => "32 bits ABGR",
        x if x == VLC_CODEC_RGBX => "32 bits RGBX",
        x if x == VLC_CODEC_XRGB => "32 bits RGB",
        x if x == VLC_CODEC_XBGR => "32 bits XBGR",
        x if x == VLC_CODEC_BGRX => "32 bits BGRX",
        x if x == VLC_CODEC_RGB565BE => "16 bits RGB BE",
        x if x == VLC_CODEC_RGB565LE => "16 bits RGB LE",
        x if x == VLC_CODEC_BGR565BE => "16 bits BGR BE",
        x if x == VLC_CODEC_BGR565LE => "16 bits BGR LE",
        x if x == VLC_CODEC_DIV1 => "MS MPEG-4 Video v1",
        x if x == VLC_CODEC_DIV2 => "MS MPEG-4 Video v2",
        x if x == VLC_CODEC_DIV3 => "MS MPEG-4 Video v3",
        x if x == VLC_CODEC_WMV1 => "Windows Media Video 7",
        x if x == VLC_CODEC_WMV2 => "Windows Media Video 8",
        x if x == VLC_CODEC_H263P => "H.263+",
        x if x == VLC_CODEC_H263I => "Intel H.263",
        x if x == VLC_CODEC_FLV1 => "Flash Video",
        x if x == VLC_CODEC_SVQ1 => "Sorenson Video v1",
        x if x == VLC_CODEC_SVQ3 => "Sorenson Video v3",
        x if x == VLC_CODEC_DV => "DV Video",
        x if x == VLC_CODEC_HUFFYUV => "HuffYUV Video",
        x if x == VLC_CODEC_CYUV => "Creative YUV",
        x if x == VLC_CODEC_H264 => "H264 - MPEG-4 AVC (part 10)",
        x if x == VLC_CODEC_INDEO3 => "Indeo Video v3",
        x if x == VLC_CODEC_VP3 => "On2's VP3 Video",
        x if x == VLC_CODEC_THEORA => "Xiph.org's Theora Video",
        x if x == VLC_CODEC_ASV1 => "ASUS V1 Video",
        x if x == VLC_CODEC_ASV2 => "ASUS V2 Video",
        x if x == VLC_CODEC_FFV1 => "FFmpeg Video 1",
        x if x == VLC_CODEC_4XM => "4X Technologies Video",
        x if x == VLC_CODEC_VCR1 => "ATI VCR-1",
        x if x == VLC_CODEC_CLJR => "Cirrus Logic AccuPak",
        x if x == VLC_CODEC_MDEC => "Sony PlayStation MDEC",
        x if x == VLC_CODEC_ROQ => "Id RoQ Video",
        x if x == VLC_CODEC_INTERPLAY => "Interplay MVE Video",
        x if x == VLC_CODEC_XAN_WC3 => "Wing Commander III Video",
        x if x == VLC_CODEC_XAN_WC4 => "Wing Commander IV Video",
        x if x == VLC_CODEC_RPZA => "Apple Video",
        x if x == VLC_CODEC_CINEPAK => "Cinepak Video",
        x if x == VLC_CODEC_WS_VQA => "Westwood VQA Video",
        x if x == VLC_CODEC_MSRLE => "Microsoft RLE Video",
        x if x == VLC_CODEC_MSVIDEO1 => "Microsoft Video 1",
        x if x == VLC_CODEC_IDCIN => "Id CIN Video",
        x if x == VLC_CODEC_8BPS => "QuickTime 8BPS Video",
        x if x == VLC_CODEC_SMC => "Apple Graphics (SMC) Video",
        x if x == VLC_CODEC_FLIC => "Flic Video",
        x if x == VLC_CODEC_TRUEMOTION1 => "Duck TrueMotion v1 Video",
        x if x == VLC_CODEC_VMDVIDEO => "Sierra VMD Video",
        x if x == VLC_CODEC_LCL_MSZH => "Lossless Codec Library MSZH",
        x if x == VLC_CODEC_LCL_ZLIB => "Lossless Codec Library ZLIB",
        x if x == VLC_CODEC_QTRLE => "Apple QuickTime RLE Video",
        x if x == VLC_CODEC_QOI => "QOI (Quite OK Image)",
        x if x == VLC_CODEC_TSCC => "TechSmith Camtasia Screen Capture",
        x if x == VLC_CODEC_ULTI => "IBM Ultimotion Video",
        x if x == VLC_CODEC_QDRAW => "Apple QuickDraw Video",
        x if x == VLC_CODEC_VIXL => "Miro/Pinnacle VideoXL Video",
        x if x == VLC_CODEC_QPEG => "Q-Team QPEG Video",
        x if x == VLC_CODEC_PNG => "PNG Image",
        x if x == VLC_CODEC_PNM => "PNM Image",
        x if x == VLC_CODEC_PPM => "PPM Image",
        x if x == VLC_CODEC_PGM => "PGM Image",
        x if x == VLC_CODEC_PGMYUV => "PGM YUV Image",
        x if x == VLC_CODEC_PAM => "PAM Image",
        x if x == VLC_CODEC_FFVHUFF => "HuffYUV FFmpeg Variant",
        x if x == VLC_CODEC_RV30 => "RealVideo 3.0",
        x if x == VLC_CODEC_RV40 => "RealVideo 4.0",
        x if x == VLC_CODEC_VC1 => "Windows Media Video VC1 (VC-1)",
        x if x == VLC_CODEC_WMVA => "Windows Media Video Advanced Profile",
        x if x == VLC_CODEC_WMV3 => "Windows Media Video 9",
        x if x == VLC_CODEC_WMVP => "Windows Media Video 9 Image",
        x if x == VLC_CODEC_WMVP2 => "Windows Media Video 9 Image v2",
        x if x == VLC_CODEC_LOCO => "LOCO Video",
        x if x == VLC_CODEC_WNV1 => "Winnov WNV1",
        x if x == VLC_CODEC_AASC => "Autodesk RLE Video",
        x if x == VLC_CODEC_INDEO2 => "Indeo Video v2",
        x if x == VLC_CODEC_FRAPS => "Fraps: Realtime Video Capture",
        x if x == VLC_CODEC_TRUEMOTION2 => "Duck TrueMotion v2.0 Video",
        x if x == VLC_CODEC_BMP => "BMP Image",
        x if x == VLC_CODEC_CSCD => "CamStudio Screen Codec",
        x if x == VLC_CODEC_MMVIDEO => "American Laser Games MM Video",
        x if x == VLC_CODEC_ZMBV => "DosBox Capture Codec",
        x if x == VLC_CODEC_AVS => "AVS Video",
        x if x == VLC_CODEC_SMACKVIDEO => "Smacker Video",
        x if x == VLC_CODEC_NUV => "Nuppel Video",
        x if x == VLC_CODEC_KMVC => "Karl Morton's Video Codec",
        x if x == VLC_CODEC_FLASHSV => "Flash Screen Video",
        x if x == VLC_CODEC_CAVS => "Chinese AVS",
        x if x == VLC_CODEC_CAVS2 => "AVS2-P2/IEEE1857.4",
        x if x == VLC_CODEC_CAVS3 => "AVS3-P2/IEEE1857.10",
        x if x == VLC_CODEC_JPEG2000 => "JPEG 2000 Image",
        x if x == VLC_CODEC_VMNC => "VMware Video",
        x if x == VLC_CODEC_VP5 => "On2's VP5 Video",
        x if x == VLC_CODEC_VP6 => "On2's VP6.2 Video",
        x if x == VLC_CODEC_VP6F => "On2's VP6.2 Video (Flash)",
        x if x == VLC_CODEC_VP6A => "On2's VP6 A Video",
        x if x == VLC_CODEC_TARGA => "Truevision Targa Image",
        x if x == VLC_CODEC_DSICINVIDEO => "Delphine CIN Video",
        x if x == VLC_CODEC_TIERTEXSEQVIDEO => "Tiertex Limited SEQ Video",
        x if x == VLC_CODEC_TIFF => "TIFF Image",
        x if x == VLC_CODEC_GIF => "GIF Image",
        x if x == VLC_CODEC_DXA => "Feeble Files/ScummVM DXA",
        x if x == VLC_CODEC_DNXHD => "Avid DNxHD",
        x if x == VLC_CODEC_THP => "GameCube THP Video",
        x if x == VLC_CODEC_SGI => "SGI Image",
        x if x == VLC_CODEC_C93 => "Interplay C93",
        x if x == VLC_CODEC_BETHSOFTVID => "Bethesda VID Video",
        x if x == VLC_CODEC_TXD => "RenderWare TeXture Dictionary",
        x if x == VLC_CODEC_AMV => "AMV Video",
        x if x == VLC_CODEC_VB => "Beam Software VB",
        x if x == VLC_CODEC_PCX => "Personal Computer Exchange",
        x if x == VLC_CODEC_INDEO4 => "Indeo Video v4",
        x if x == VLC_CODEC_INDEO5 => "Indeo Video v5",
        x if x == VLC_CODEC_MIMIC => "Mimic",
        x if x == VLC_CODEC_RL2 => "RL2 Video",
        x if x == VLC_CODEC_ESCAPE124 => "Escape 124",
        x if x == VLC_CODEC_DIRAC => "Dirac",
        x if x == VLC_CODEC_BFI => "Brute Force & Ignorance",
        x if x == VLC_CODEC_CMV => "Electronic Arts CMV Video",
        x if x == VLC_CODEC_MOTIONPIXELS => "Motion Pixels Video",
        x if x == VLC_CODEC_TGV => "Electronic Arts TGV Video",
        x if x == VLC_CODEC_TGQ => "Electronic Arts TGQ Video",
        x if x == VLC_CODEC_TQI => "Electronic Arts TQI Video",
        x if x == VLC_CODEC_AURA => "Auravision Aura",
        x if x == VLC_CODEC_TMV => "8088flex TMV",
        x if x == VLC_CODEC_V210 => "10-bit 4:2:2 Component YCbCr",
        x if x == VLC_CODEC_VUYA => "Packed YUV 4:4:4 V:U:Y:A",
        x if x == VLC_CODEC_MAD => "Electronic Arts Madcow Video",
        x if x == VLC_CODEC_FRWU => "Forward Uncompressed",
        x if x == VLC_CODEC_FLASHSV2 => "Flash Screen Video 2",
        x if x == VLC_CODEC_ANM => "Deluxe Paint Animation",
        x if x == VLC_CODEC_BINKVIDEO => "Bink Video",
        x if x == VLC_CODEC_KGV1 => "Kega Game Video",
        x if x == VLC_CODEC_YOP => "Psygnosis YOP Video",
        x if x == VLC_CODEC_VP4 => "On2's VP4 Video",
        x if x == VLC_CODEC_VP8 => "Google/On2's VP8 Video",
        x if x == VLC_CODEC_MXPEG => "Mobotix MxPEG Video",
        x if x == VLC_CODEC_LAGARITH => "Lagarith Lossless",
        x if x == VLC_CODEC_PRORES => "Apple ProRes",
        x if x == VLC_CODEC_JV => "Bitmap Brothers JV Video",
        x if x == VLC_CODEC_DFA => "Chronomaster DFA",
        x if x == VLC_CODEC_UTVIDEO => "Ut Video",
        x if x == VLC_CODEC_BMVVIDEO => "Discworld II BMV Video",
        x if x == VLC_CODEC_VBLE => "VBLE Lossless",
        x if x == VLC_CODEC_DXTORY => "Dxtory Capture Codec",
        x if x == VLC_CODEC_V410 => "10-bit 4:4:4 Component YCbCr",
        x if x == VLC_CODEC_CDXL => "Commodore CDXL Video",
        x if x == VLC_CODEC_MSS1 => "Windows Screen Video v1",
        x if x == VLC_CODEC_MSA1 => "Microsoft Application Screen Decoder",
        x if x == VLC_CODEC_TSC2 => "TechSmith Screen Codec 2",
        x if x == VLC_CODEC_MTS2 => "Microsoft Expression Encoder Screen",
        x if x == VLC_CODEC_CLLC => "Canopus Lossless",
        x if x == VLC_CODEC_MSS2 => "Windows Media Video 9 Screen",
        x if x == VLC_CODEC_VP9 => "Google/On2's VP9 Video",
        x if x == VLC_CODEC_VP9ALPHA_ES => "Google/On2's VP9 Alpha Video",
        x if x == VLC_CODEC_AV1 => "AOMedia's AV1 Video",
        x if x == VLC_CODEC_ICOD => "Apple Intermediate Codec",
        x if x == VLC_CODEC_G2M2 || x == VLC_CODEC_G2M3 || x == VLC_CODEC_G2M4 => "GoToMeeting",
        x if x == VLC_CODEC_HNM4_VIDEO => "Cryo Interactive HNM4",
        x if x == VLC_CODEC_HEVC => "MPEG-H Part2/HEVC (H.265)",
        x if x == VLC_CODEC_FIC => "Mirillis FIC",
        x if x == VLC_CODEC_VP7 => "On2's VP7 Video",
        x if x == VLC_CODEC_HQX => "Canopus HQX",
        x if x == VLC_CODEC_TDSC => "TDSC",
        x if x == VLC_CODEC_HQ_HQA => "Canopus HQ/HQA",
        x if x == VLC_CODEC_HAP => "Vidvox Hap",
        x if x == VLC_CODEC_DXV => "Resolume DXV",
        x if x == VLC_CODEC_VVC => "VVC/H.266",
        x if x == VLC_CODEC_V308 => "8-bit 4:4:4 Component YCbCr",
        x if x == VLC_CODEC_V408 => "8-bit 4:4:4:4 Component YCbCrA",
        x if x == VLC_CODEC_YUV4 => "Packed YUV 4:2:0",
        x if x == VLC_CODEC_MAGICYUV => "MagicYUV Lossless Video",
        x if x == VLC_CODEC_CINEFORM => "GoPro CineForm",
        x if x == VLC_CODEC_PIXLET => "Apple Pixlet",
        x if x == VLC_CODEC_SPEEDHQ => "NewTek SpeedHQ",
        x if x == VLC_CODEC_FMVC => "FM Screen Capture Codec",
        x if x == VLC_CODEC_IMM4 => "Infinity IMM4",
        x if x == VLC_CODEC_AGM => "AmuseGraphics Movie",
        x if x == VLC_CODEC_IMM5 => "Infinity IMM5",
        x if x == VLC_CODEC_NOTCHLC => "NotchLC",
        x if x == VLC_CODEC_APV => "Advanced Professional Video (APV)",
        _ => "",
    }
}

fn audio_description(fcc: VlcFourcc) -> &'static str {
    match fcc {
        x if x == VLC_CODEC_S16L => "PCM S16 LE",
        x if x == VLC_CODEC_S16B => "PCM S16 BE",
        x if x == VLC_CODEC_U16L => "PCM U16 LE",
        x if x == VLC_CODEC_U16B => "PCM U16 BE",
        x if x == VLC_CODEC_S8 => "PCM S8",
        x if x == VLC_CODEC_U8 => "PCM U8",
        x if x == VLC_CODEC_MULAW => "PCM MU-LAW",
        x if x == VLC_CODEC_ALAW => "PCM A-LAW",
        x if x == VLC_CODEC_S32L => "PCM S32 LE",
        x if x == VLC_CODEC_S32B => "PCM S32 BE",
        x if x == VLC_CODEC_U32L => "PCM U32 LE",
        x if x == VLC_CODEC_U32B => "PCM U32 BE",
        x if x == VLC_CODEC_S24L => "PCM S24 LE",
        x if x == VLC_CODEC_S24B => "PCM S24 BE",
        x if x == VLC_CODEC_U24L => "PCM U24 LE",
        x if x == VLC_CODEC_U24B => "PCM U24 BE",
        x if x == VLC_CODEC_S24DAUD => "PCM DAUD",
        x if x == VLC_CODEC_S16L_PLANAR => "PCM S16 LE Planar",
        x if x == VLC_CODEC_F32B => "32 bits Float BE",
        x if x == VLC_CODEC_F32L => "32 bits Float LE",
        x if x == VLC_CODEC_F64B => "64 bits Float BE",
        x if x == VLC_CODEC_F64L => "64 bits Float LE",
        x if x == VLC_CODEC_BD_LPCM => "Blu-ray LPCM",
        x if x == VLC_CODEC_ADPCM_IMA_QT => "IMA QT ADPCM",
        x if x == VLC_CODEC_ADPCM_IMA_WAV => "IMA WAV ADPCM",
        x if x == VLC_CODEC_ADPCM_IMA_WS => "Westwood Studios IMA ADPCM",
        x if x == VLC_CODEC_ADPCM_MS => "MS ADPCM",
        x if x == VLC_CODEC_ADPCM_4XM => "4X Technologies ADPCM",
        x if x == VLC_CODEC_ADPCM_XA => "CD-ROM XA ADPCM",
        x if x == VLC_CODEC_ADPCM_ADX => "SEGA CRI ADX ADPCM",
        x if x == VLC_CODEC_ADPCM_EA => "EA ADPCM",
        x if x == VLC_CODEC_ADPCM_G726 => "G.726 ADPCM",
        x if x == VLC_CODEC_ADPCM_G726_LE => "G.726 ADPCM LE",
        x if x == VLC_CODEC_ADPCM_CREATIVE => "Creative ADPCM",
        x if x == VLC_CODEC_ADPCM_SWF => "Shockwave Flash ADPCM",
        x if x == VLC_CODEC_ADPCM_YAMAHA => "Yamaha ADPCM",
        x if x == VLC_CODEC_ADPCM_SBPRO_4 => "Sound Blaster Pro 4-bit ADPCM",
        x if x == VLC_CODEC_ADPCM_SBPRO_3 => "Sound Blaster Pro 2.6-bit ADPCM",
        x if x == VLC_CODEC_ADPCM_SBPRO_2 => "Sound Blaster Pro 2-bit ADPCM",
        x if x == VLC_CODEC_ADPCM_THP => "GameCube THP ADPCM",
        x if x == VLC_CODEC_ADPCM_IMA_AMV => "AMV IMA ADPCM",
        x if x == VLC_CODEC_ADPCM_EA_R1 => "EA R1 ADPCM",
        x if x == VLC_CODEC_ADPCM_EA_R3 => "EA R3 ADPCM",
        x if x == VLC_CODEC_ADPCM_IMA_EA_SEAD => "EA SEAD IMA ADPCM",
        x if x == VLC_CODEC_ADPCM_G722 => "G.722 ADPCM",
        x if x == VLC_CODEC_ADPCM_IMA_APC => "CRYO APC IMA ADPCM",
        x if x == VLC_CODEC_AMR_NB => "AMR narrow band",
        x if x == VLC_CODEC_AMR_WB => "AMR wide band",
        x if x == VLC_CODEC_RA_144 => "RealAudio 1.0 (14.4K)",
        x if x == VLC_CODEC_RA_288 => "RealAudio 2.0 (28.8K)",
        x if x == VLC_CODEC_ROQ_DPCM => "Id RoQ DPCM",
        x if x == VLC_CODEC_INTERPLAY_DPCM => "Interplay DPCM",
        x if x == VLC_CODEC_MPGA => "MPEG Audio layer 1/2",
        x if x == VLC_CODEC_MP2 => "MPEG Audio layer 1/2",
        x if x == VLC_CODEC_MP3 => "MPEG Audio layer 3",
        x if x == VLC_CODEC_MP4A => "MPEG AAC Audio",
        x if x == VLC_CODEC_A52 => "A52 Audio (aka AC3)",
        x if x == VLC_CODEC_DTS => "DTS Audio",
        x if x == VLC_CODEC_VORBIS => "Vorbis Audio",
        x if x == VLC_CODEC_DVAUDIO => "DV Audio",
        x if x == VLC_CODEC_WMA1 => "Windows Media Audio 1",
        x if x == VLC_CODEC_WMA2 => "Windows Media Audio 2",
        x if x == VLC_CODEC_MACE3 => "MACE 3:1",
        x if x == VLC_CODEC_MACE6 => "MACE 6:1",
        x if x == VLC_CODEC_VMDAUDIO => "Sierra VMD Audio",
        x if x == VLC_CODEC_FLAC => "FLAC (Free Lossless Audio Codec)",
        x if x == VLC_CODEC_SHORTEN => "Shorten Lossless Audio",
        x if x == VLC_CODEC_ALAC => "Apple Lossless Audio Codec",
        x if x == VLC_CODEC_GSM => "GSM Audio",
        x if x == VLC_CODEC_QDM2 => "QDesign Music 2",
        x if x == VLC_CODEC_QDMC => "QDesign Music 1",
        x if x == VLC_CODEC_QOA => "QOA (Quite OK Audio)",
        x if x == VLC_CODEC_COOK => "Cook Audio",
        x if x == VLC_CODEC_TRUESPEECH => "DSP Group TrueSpeech",
        x if x == VLC_CODEC_TTA => "True Audio",
        x if x == VLC_CODEC_SMACKAUDIO => "Smacker Audio",
        x if x == VLC_CODEC_QCELP => "QCELP Audio",
        x if x == VLC_CODEC_WAVPACK => "WavPack",
        x if x == VLC_CODEC_DSICINAUDIO => "Delphine CIN Audio",
        x if x == VLC_CODEC_IMC => "Intel Music Coder",
        x if x == VLC_CODEC_MUSEPACK7 => "MusePack SV7",
        x if x == VLC_CODEC_MLP => "MLP/TrueHD Audio",
        x if x == VLC_CODEC_GSM_MS => "MS GSM Audio",
        x if x == VLC_CODEC_ATRAC3 => "Atrac3",
        x if x == VLC_CODEC_APE => "Monkey's Audio",
        x if x == VLC_CODEC_NELLYMOSER => "Nellymoser ASAO",
        x if x == VLC_CODEC_MUSEPACK8 => "MusePack SV8",
        x if x == VLC_CODEC_SPEEX => "Speex Audio",
        x if x == VLC_CODEC_CODEC2 => "Codec 2 Audio",
        x if x == VLC_CODEC_WMAS => "Windows Media Audio Voice",
        x if x == VLC_CODEC_WMAP => "Windows Media Audio 9 Professional",
        x if x == VLC_CODEC_WMAL => "Windows Media Audio 9 Lossless",
        x if x == VLC_CODEC_ATRAC3P => "Atrac3+",
        x if x == VLC_CODEC_EAC3 => "A/52 B Audio (aka E-AC3)",
        x if x == VLC_CODEC_SIPR => "RealAudio Sipr",
        x if x == VLC_CODEC_TWINVQ => "TwinVQ",
        x if x == VLC_CODEC_TRUEHD => "TrueHD Audio",
        x if x == VLC_CODEC_ALS => "MPEG-4 Audio Lossless (ALS)",
        x if x == VLC_CODEC_ATRAC1 => "Atrac1",
        x if x == VLC_CODEC_ATRAC3AL => "Atrac3 Advanced Lossless",
        x if x == VLC_CODEC_ATRAC3PAL => "Atrac3+ Advanced Lossless",
        x if x == VLC_CODEC_ATRAC9 => "Atrac9",
        x if x == VLC_CODEC_BINKAUDIO_RDFT => "Bink Audio (RDFT)",
        x if x == VLC_CODEC_BINKAUDIO_DCT => "Bink Audio (DCT)",
        x if x == VLC_CODEC_G723_1 => "G.723.1 Audio",
        x if x == VLC_CODEC_BMVAUDIO => "Discworld II BMV Audio",
        x if x == VLC_CODEC_RALF => "RealAudio Lossless",
        x if x == VLC_CODEC_INDEO_AUDIO => "Indeo Audio Coder",
        x if x == VLC_CODEC_OPUS => "Opus Audio",
        x if x == VLC_CODEC_TAK => "TAK (Tom's lossless Audio Kompressor)",
        x if x == VLC_CODEC_METASOUND => "Voxware MetaSound",
        x if x == VLC_CODEC_ON2AVC => "On2 Audio for Video Codec",
        x if x == VLC_CODEC_DFPWM => "DFPWM1a Audio",
        x if x == VLC_CODEC_DSD_LSBF => "DSD (Direct Stream Digital) LSB first",
        x if x == VLC_CODEC_DSD_MSBF => "DSD (Direct Stream Digital) MSB first",
        x if x == VLC_CODEC_DSD_LSBF_PLANAR => "DSD (Direct Stream Digital) LSB first, planar",
        x if x == VLC_CODEC_DSD_MSBF_PLANAR => "DSD (Direct Stream Digital) MSB first, planar",
        _ => "",
    }
}

fn spu_description(fcc: VlcFourcc) -> &'static str {
    match fcc {
        x if x == VLC_CODEC_SPU => "DVD Subtitles",
        x if x == VLC_CODEC_DVBS => "DVB Subtitles",
        x if x == VLC_CODEC_SUBT => "Text subtitles with various tags",
        x if x == VLC_CODEC_XSUB => "DivX XSUB subtitles",
        x if x == VLC_CODEC_SSA => "SubStation Alpha subtitles",
        x if x == VLC_CODEC_TX3G => "MPEG-4 Timed Text subtitles",
        x if x == VLC_CODEC_BD_PG => "BD Presentation Graphics",
        x if x == VLC_CODEC_BD_TEXT => "BD Text subtitles",
        x if x == VLC_CODEC_TELETEXT => "Teletext",
        _ => "",
    }
}

// ---------------------------------------------------------------------------
// Ported functions: GetFfmpegCodec & GetVlcFourcc
// ---------------------------------------------------------------------------

/// Maps a VLC [`EsFormat`] to the corresponding FFmpeg [`AvCodecId`] and
/// human-readable codec description using [`DEFAULT_LIBAVCODEC_VERSION`].
///
/// Mirrors `GetFfmpegCodec` in `modules/codec/avcodec/fourcc.c`.
pub fn get_ffmpeg_codec(es: &EsFormat) -> Option<(AvCodecId, &'static str)> {
    get_ffmpeg_codec_with_version(es, DEFAULT_LIBAVCODEC_VERSION)
}

/// Version-parameterized equivalent of [`get_ffmpeg_codec`].
pub fn get_ffmpeg_codec_with_version(
    es: &EsFormat,
    version: AvcodecVersion,
) -> Option<(AvCodecId, &'static str)> {
    if (es.codec == VLC_CODEC_VP8 || es.codec == VLC_CODEC_VP9) && es_format_has_vpx_alpha(es) {
        return None;
    }

    let table: &[VlcAvcodecFourcc] = match es.cat {
        EsCategory::Video => VIDEO_CODECS,
        EsCategory::Audio => AUDIO_CODECS,
        EsCategory::Spu => SPU_CODECS,
        EsCategory::Unknown | EsCategory::Data => &[],
    };

    let fourcc = vlc_fourcc_get_codec(es.cat, es.codec);

    for &raw_entry in table {
        let Some(resolved) = resolve_entry_for_version(raw_entry, version) else {
            continue;
        };
        if resolved.fourcc == fourcc {
            let desc = vlc_fourcc_get_description(es.cat, fourcc);
            return Some((resolved.codec, desc));
        }
    }

    None
}

/// C-compatible wrapper for `GetFfmpegCodec(const es_format_t *es, enum AVCodecID *pi_ffmpeg_codec, const char **ppsz_name)`.
pub fn GetFfmpegCodec(
    es: &EsFormat,
    pi_ffmpeg_codec: Option<&mut AvCodecId>,
    ppsz_name: Option<&mut &'static str>,
) -> bool {
    match get_ffmpeg_codec(es) {
        Some((codec_id, name)) => {
            if let Some(out) = pi_ffmpeg_codec {
                *out = codec_id;
            }
            if let Some(out) = ppsz_name {
                *out = name;
            }
            true
        }
        None => false,
    }
}

/// Maps an FFmpeg [`AvCodecId`] to the corresponding VLC [`VlcFourcc`] using
/// [`DEFAULT_LIBAVCODEC_VERSION`].
///
/// Mirrors `GetVlcFourcc` in `modules/codec/avcodec/fourcc.c`.
pub fn get_vlc_fourcc(ffmpeg_codec: AvCodecId) -> VlcFourcc {
    get_vlc_fourcc_with_version(ffmpeg_codec, DEFAULT_LIBAVCODEC_VERSION)
}

/// Version-parameterized equivalent of [`get_vlc_fourcc`].
pub fn get_vlc_fourcc_with_version(
    ffmpeg_codec: AvCodecId,
    version: AvcodecVersion,
) -> VlcFourcc {
    if ffmpeg_codec == AvCodecId::RawVideo {
        return VLC_CODEC_UNKNOWN;
    }

    for table in [VIDEO_CODECS, AUDIO_CODECS, SPU_CODECS] {
        for &raw_entry in table {
            let Some(resolved) = resolve_entry_for_version(raw_entry, version) else {
                continue;
            };
            if resolved.codec == ffmpeg_codec {
                return resolved.fourcc;
            }
        }
    }

    VLC_CODEC_UNKNOWN
}

/// C-compatible wrapper for `GetVlcFourcc(enum AVCodecID i_ffmpeg_codec)`.
#[inline]
pub fn GetVlcFourcc(i_ffmpeg_codec: AvCodecId) -> VlcFourcc {
    get_vlc_fourcc(i_ffmpeg_codec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_audio_spu_roundtrip_and_precedence() {
        let mut codec = AvCodecId::None;
        let mut name = "";
        let h264_es = EsFormat::new(EsCategory::Video, vlc_fourcc(b'a', b'v', b'c', b'1'));
        assert!(GetFfmpegCodec(&h264_es, Some(&mut codec), Some(&mut name)));
        assert_eq!(codec, AvCodecId::H264);
        assert_eq!(name, "H264 - MPEG-4 AVC (part 10)");
        assert_eq!(GetVlcFourcc(AvCodecId::H264), VLC_CODEC_H264);

        // MPEG-2 preference over MPEG-1/MPGV in video_codecs[]
        assert_eq!(GetVlcFourcc(AvCodecId::Mpeg2Video), VLC_CODEC_MP2V);
        assert_eq!(
            get_ffmpeg_codec(&EsFormat::new(EsCategory::Video, VLC_CODEC_MPGV)).map(|x| x.0),
            Some(AvCodecId::Mpeg2Video)
        );

        // Audio & SPU mappings
        let opus_es = EsFormat::new(EsCategory::Audio, VLC_CODEC_OPUS);
        assert_eq!(
            get_ffmpeg_codec(&opus_es),
            Some((AvCodecId::Opus, "Opus Audio"))
        );
        assert_eq!(GetVlcFourcc(AvCodecId::AacLatm), VLC_CODEC_MP4A);
        assert_eq!(GetVlcFourcc(AvCodecId::DvdSubtitle), VLC_CODEC_SPU);
        assert_eq!(
            get_ffmpeg_codec(&EsFormat::new(EsCategory::Spu, VLC_CODEC_TELETEXT)).map(|x| x.0),
            Some(AvCodecId::DvbTeletext)
        );
    }

    #[test]
    fn vpx_alpha_rejection_and_rawvideo_sentinel() {
        let vp8_alpha = EsFormat::new(EsCategory::Video, VLC_CODEC_VP8).with_level(0x1000);
        let vp9_alpha = EsFormat::new(EsCategory::Video, VLC_CODEC_VP9).with_level(0x1001);
        let vp9_plain = EsFormat::new(EsCategory::Video, VLC_CODEC_VP9).with_level(0);
        assert!(es_format_has_vpx_alpha(&vp8_alpha));
        assert!(get_ffmpeg_codec(&vp8_alpha).is_none());
        assert!(get_ffmpeg_codec(&vp9_alpha).is_none());
        assert_eq!(
            get_ffmpeg_codec(&vp9_plain).map(|x| x.0),
            Some(AvCodecId::Vp9)
        );

        // AV_CODEC_ID_RAWVIDEO must return VLC_CODEC_UNKNOWN in GetVlcFourcc
        assert_eq!(GetVlcFourcc(AvCodecId::RawVideo), VLC_CODEC_UNKNOWN);
        assert_eq!(
            get_ffmpeg_codec(&EsFormat::new(EsCategory::Video, VLC_CODEC_RGBA)).map(|x| x.0),
            Some(AvCodecId::RawVideo)
        );

        // Unknown / Data ES categories return None
        assert!(get_ffmpeg_codec(&EsFormat::new(EsCategory::Unknown, VLC_CODEC_H264)).is_none());
        assert!(get_ffmpeg_codec(&EsFormat::new(EsCategory::Data, VLC_CODEC_H264)).is_none());
    }

    #[test]
    fn libavcodec_version_gates_and_duplicates() {
        let vuya_es = EsFormat::new(EsCategory::Video, VLC_CODEC_VUYA);
        let v59_old = AvcodecVersion::new(59, 20, 100);
        let v59_vuya = AvcodecVersion::new(59, 42, 102);
        let v61_vvc = AvcodecVersion::new(61, 3, 100);
        let v63_no_v408 = AvcodecVersion::new(63, 0, 100);

        assert_eq!(
            get_ffmpeg_codec_with_version(&vuya_es, v59_old).map(|x| x.0),
            Some(AvCodecId::Ayuv)
        );
        assert_eq!(
            get_ffmpeg_codec_with_version(&vuya_es, v59_vuya).map(|x| x.0),
            Some(AvCodecId::RawVideo)
        );
        assert_eq!(
            get_vlc_fourcc_with_version(AvCodecId::Ayuv, v59_old),
            VLC_CODEC_VUYA
        );

        // QOI / VVC / APV / QOA / DFPWM / V408 version gates
        let vvc_es = EsFormat::new(EsCategory::Video, VLC_CODEC_VVC);
        assert!(get_ffmpeg_codec_with_version(&vvc_es, v59_vuya).is_none());
        assert_eq!(
            get_ffmpeg_codec_with_version(&vvc_es, v61_vvc).map(|x| x.0),
            Some(AvCodecId::Vvc)
        );

        let v408_es = EsFormat::new(EsCategory::Video, VLC_CODEC_V408);
        assert_eq!(
            get_ffmpeg_codec_with_version(&v408_es, v61_vvc).map(|x| x.0),
            Some(AvCodecId::V408)
        );
        assert!(get_ffmpeg_codec_with_version(&v408_es, v63_no_v408).is_none());

        // WMVP appears twice: forward lookup hits Wmv3, reverse Wmv3image hits WMVP
        let wmvp_es = EsFormat::new(EsCategory::Video, VLC_CODEC_WMVP);
        assert_eq!(get_ffmpeg_codec(&wmvp_es).map(|x| x.0), Some(AvCodecId::Wmv3));
        assert_eq!(GetVlcFourcc(AvCodecId::Wmv3image), VLC_CODEC_WMVP);
    }
}
