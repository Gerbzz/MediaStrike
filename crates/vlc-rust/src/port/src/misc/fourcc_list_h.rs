//! Exact pure-Rust port of upstream `videolan/vlc` `src/misc/fourcc_list.h`.
//!
//! Copyright © 2009-2011 Laurent Aimar
//! Authors: Laurent Aimar <fenrir@videolan.org>, Jean-Baptiste Kempf <jb@videolan.org>
//!
//! Licensed under LGPL-2.1-or-later (and GPL-2.0-or-later where applicable in upstream VLC).
//!
//! This module defines the canonical `VLC_CODEC_*` FourCC constants referenced by
//! `src/misc/fourcc_list.h`, the `StaticEntry` table representation (`B`, `E`, `A` macros),
//! the complete `P_LIST_VIDEO`, `P_LIST_AUDIO`, and `P_LIST_SPU` codec/chroma/alias tables,
//! and safe pure-Rust lookup and table-construction helpers matching `fourcc_gen.c` / `fourcc.c`.

use crate::prelude::*;

/// A single entry in `fourcc_list.h` (`staticentry_t`).
///
/// - When `klass == true` (upstream `B(fcc, desc)`), this entry introduces a canonical
///   codec/chroma FourCC and its primary human-readable description.
/// - When `klass == false` and `description.is_some()` (upstream `E(sfcc, desc)`),
///   this entry maps an alias FourCC to the preceding canonical `klass` while keeping
///   a variant-specific description.
/// - When `klass == false` and `description.is_none()` (upstream `A(sfcc)`),
///   this entry maps an alias FourCC to the preceding canonical `klass` and inherits
///   the canonical description.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StaticEntry {
    pub klass: bool,
    pub fourcc: VlcFourcc,
    pub description: Option<&'static str>,
}

/// Generated alias-to-canonical mapping entry (`struct fourcc_mapping` in `fourcc_gen.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FourccMapping {
    pub alias: VlcFourcc,
    pub fourcc: VlcFourcc,
}

/// Generated FourCC description entry (`struct fourcc_desc` in `fourcc_gen.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FourccDesc {
    pub fourcc: VlcFourcc,
    pub desc: &'static str,
}

const fn entry_b(fourcc: VlcFourcc, description: &'static str) -> StaticEntry {
    StaticEntry {
        klass: true,
        fourcc,
        description: Some(description),
    }
}

const fn entry_e(fourcc: &[u8; 4], description: &'static str) -> StaticEntry {
    StaticEntry {
        klass: false,
        fourcc: VlcFourcc::from_bytes(*fourcc),
        description: Some(description),
    }
}

const fn entry_a(fourcc: &[u8; 4]) -> StaticEntry {
    StaticEntry {
        klass: false,
        fourcc: VlcFourcc::from_bytes(*fourcc),
        description: None,
    }
}

// ============================================================================
// Canonical FourCC constants from `include/vlc_fourcc.h` used in `fourcc_list.h`
// ============================================================================

pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");

// Video codecs
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_DIV1: VlcFourcc = VlcFourcc::from_bytes(*b"DIV1");
pub const VLC_CODEC_DIV2: VlcFourcc = VlcFourcc::from_bytes(*b"DIV2");
pub const VLC_CODEC_DIV3: VlcFourcc = VlcFourcc::from_bytes(*b"DIV3");
pub const VLC_CODEC_SVQ1: VlcFourcc = VlcFourcc::from_bytes(*b"SVQ1");
pub const VLC_CODEC_SVQ3: VlcFourcc = VlcFourcc::from_bytes(*b"SVQ3");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_H263I: VlcFourcc = VlcFourcc::from_bytes(*b"I263");
pub const VLC_CODEC_H263P: VlcFourcc = VlcFourcc::from_bytes(*b"ILVR");
pub const VLC_CODEC_FLV1: VlcFourcc = VlcFourcc::from_bytes(*b"FLV1");
pub const VLC_CODEC_H261: VlcFourcc = VlcFourcc::from_bytes(*b"h261");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"h266");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_MJPGB: VlcFourcc = VlcFourcc::from_bytes(*b"mjpb");
pub const VLC_CODEC_LJPG: VlcFourcc = VlcFourcc::from_bytes(*b"LJPG");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_WMVA: VlcFourcc = VlcFourcc::from_bytes(*b"WMVA");
pub const VLC_CODEC_WMVP: VlcFourcc = VlcFourcc::from_bytes(*b"WMVP");
pub const VLC_CODEC_WMVP2: VlcFourcc = VlcFourcc::from_bytes(*b"WVP2");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_TARKIN: VlcFourcc = VlcFourcc::from_bytes(*b"tark");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_CAVS: VlcFourcc = VlcFourcc::from_bytes(*b"CAVS");
pub const VLC_CODEC_CAVS2: VlcFourcc = VlcFourcc::from_bytes(*b"AVS2");
pub const VLC_CODEC_CAVS3: VlcFourcc = VlcFourcc::from_bytes(*b"AVS3");
pub const VLC_CODEC_NUV: VlcFourcc = VlcFourcc::from_bytes(*b"NJPG");
pub const VLC_CODEC_RV10: VlcFourcc = VlcFourcc::from_bytes(*b"RV10");
pub const VLC_CODEC_RV13: VlcFourcc = VlcFourcc::from_bytes(*b"RV13");
pub const VLC_CODEC_RV20: VlcFourcc = VlcFourcc::from_bytes(*b"RV20");
pub const VLC_CODEC_RV30: VlcFourcc = VlcFourcc::from_bytes(*b"RV30");
pub const VLC_CODEC_RV40: VlcFourcc = VlcFourcc::from_bytes(*b"RV40");
pub const VLC_CODEC_VP3: VlcFourcc = VlcFourcc::from_bytes(*b"VP3 ");
pub const VLC_CODEC_VP5: VlcFourcc = VlcFourcc::from_bytes(*b"VP5 ");
pub const VLC_CODEC_VP6: VlcFourcc = VlcFourcc::from_bytes(*b"VP62");
pub const VLC_CODEC_VP6F: VlcFourcc = VlcFourcc::from_bytes(*b"VP6F");
pub const VLC_CODEC_VP6A: VlcFourcc = VlcFourcc::from_bytes(*b"VP6A");
pub const VLC_CODEC_MSVIDEO1: VlcFourcc = VlcFourcc::from_bytes(*b"MSVC");
pub const VLC_CODEC_FLIC: VlcFourcc = VlcFourcc::from_bytes(*b"FLIC");
pub const VLC_CODEC_SP5X: VlcFourcc = VlcFourcc::from_bytes(*b"SP5X");
pub const VLC_CODEC_DV: VlcFourcc = VlcFourcc::from_bytes(*b"dv  ");
pub const VLC_CODEC_MSRLE: VlcFourcc = VlcFourcc::from_bytes(*b"mrle");
pub const VLC_CODEC_HUFFYUV: VlcFourcc = VlcFourcc::from_bytes(*b"HFYU");
pub const VLC_CODEC_FFVHUFF: VlcFourcc = VlcFourcc::from_bytes(*b"FFVH");
pub const VLC_CODEC_ASV1: VlcFourcc = VlcFourcc::from_bytes(*b"ASV1");
pub const VLC_CODEC_ASV2: VlcFourcc = VlcFourcc::from_bytes(*b"ASV2");
pub const VLC_CODEC_FFV1: VlcFourcc = VlcFourcc::from_bytes(*b"FFV1");
pub const VLC_CODEC_VCR1: VlcFourcc = VlcFourcc::from_bytes(*b"VCR1");
pub const VLC_CODEC_CLJR: VlcFourcc = VlcFourcc::from_bytes(*b"CLJR");
pub const VLC_CODEC_RPZA: VlcFourcc = VlcFourcc::from_bytes(*b"rpza");
pub const VLC_CODEC_SMC: VlcFourcc = VlcFourcc::from_bytes(*b"smc ");
pub const VLC_CODEC_CINEPAK: VlcFourcc = VlcFourcc::from_bytes(*b"CVID");
pub const VLC_CODEC_TSCC: VlcFourcc = VlcFourcc::from_bytes(*b"TSCC");
pub const VLC_CODEC_CSCD: VlcFourcc = VlcFourcc::from_bytes(*b"CSCD");
pub const VLC_CODEC_ZMBV: VlcFourcc = VlcFourcc::from_bytes(*b"ZMBV");
pub const VLC_CODEC_VMNC: VlcFourcc = VlcFourcc::from_bytes(*b"VMnc");
pub const VLC_CODEC_FMVC: VlcFourcc = VlcFourcc::from_bytes(*b"FMVC");
pub const VLC_CODEC_FRAPS: VlcFourcc = VlcFourcc::from_bytes(*b"FPS1");
pub const VLC_CODEC_TRUEMOTION1: VlcFourcc = VlcFourcc::from_bytes(*b"DUCK");
pub const VLC_CODEC_TRUEMOTION2: VlcFourcc = VlcFourcc::from_bytes(*b"TM20");
pub const VLC_CODEC_QTRLE: VlcFourcc = VlcFourcc::from_bytes(*b"rle ");
pub const VLC_CODEC_QDRAW: VlcFourcc = VlcFourcc::from_bytes(*b"qdrw");
pub const VLC_CODEC_QOI: VlcFourcc = VlcFourcc::from_bytes(*b"qoif");
pub const VLC_CODEC_QPEG: VlcFourcc = VlcFourcc::from_bytes(*b"QPEG");
pub const VLC_CODEC_ULTI: VlcFourcc = VlcFourcc::from_bytes(*b"ULTI");
pub const VLC_CODEC_VIXL: VlcFourcc = VlcFourcc::from_bytes(*b"VIXL");
pub const VLC_CODEC_LOCO: VlcFourcc = VlcFourcc::from_bytes(*b"LOCO");
pub const VLC_CODEC_WNV1: VlcFourcc = VlcFourcc::from_bytes(*b"WNV1");
pub const VLC_CODEC_AASC: VlcFourcc = VlcFourcc::from_bytes(*b"AASC");
pub const VLC_CODEC_INDEO2: VlcFourcc = VlcFourcc::from_bytes(*b"IV20");
pub const VLC_CODEC_INDEO3: VlcFourcc = VlcFourcc::from_bytes(*b"IV31");
pub const VLC_CODEC_INDEO4: VlcFourcc = VlcFourcc::from_bytes(*b"IV41");
pub const VLC_CODEC_INDEO5: VlcFourcc = VlcFourcc::from_bytes(*b"IV50");
pub const VLC_CODEC_FLASHSV: VlcFourcc = VlcFourcc::from_bytes(*b"FSV1");
pub const VLC_CODEC_KMVC: VlcFourcc = VlcFourcc::from_bytes(*b"KMVC");
pub const VLC_CODEC_SMACKVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"SMK2");
pub const VLC_CODEC_DNXHD: VlcFourcc = VlcFourcc::from_bytes(*b"AVdn");
pub const VLC_CODEC_8BPS: VlcFourcc = VlcFourcc::from_bytes(*b"8BPS");
pub const VLC_CODEC_MIMIC: VlcFourcc = VlcFourcc::from_bytes(*b"ML2O");
pub const VLC_CODEC_INTERPLAY: VlcFourcc = VlcFourcc::from_bytes(*b"imve");
pub const VLC_CODEC_IDCIN: VlcFourcc = VlcFourcc::from_bytes(*b"IDCI");
pub const VLC_CODEC_4XM: VlcFourcc = VlcFourcc::from_bytes(*b"4XMV");
pub const VLC_CODEC_ROQ: VlcFourcc = VlcFourcc::from_bytes(*b"RoQv");
pub const VLC_CODEC_MDEC: VlcFourcc = VlcFourcc::from_bytes(*b"MDEC");
pub const VLC_CODEC_VMDVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VMDV");
pub const VLC_CODEC_CDG: VlcFourcc = VlcFourcc::from_bytes(*b"CDG ");
pub const VLC_CODEC_FRWU: VlcFourcc = VlcFourcc::from_bytes(*b"FRWU");
pub const VLC_CODEC_AMV: VlcFourcc = VlcFourcc::from_bytes(*b"AMV ");
pub const VLC_CODEC_VP4: VlcFourcc = VlcFourcc::from_bytes(*b"VP40");
pub const VLC_CODEC_VP7: VlcFourcc = VlcFourcc::from_bytes(*b"VP70");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP8ALPHA_ES: VlcFourcc = VlcFourcc::from_bytes(*b"VP8a");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_VP9ALPHA_ES: VlcFourcc = VlcFourcc::from_bytes(*b"VP9a");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_JPEG2000: VlcFourcc = VlcFourcc::from_bytes(*b"JP2K");
pub const VLC_CODEC_LAGARITH: VlcFourcc = VlcFourcc::from_bytes(*b"LAGS");
pub const VLC_CODEC_FLASHSV2: VlcFourcc = VlcFourcc::from_bytes(*b"FSV2");
pub const VLC_CODEC_PRORES: VlcFourcc = VlcFourcc::from_bytes(*b"apcn");
pub const VLC_CODEC_MXPEG: VlcFourcc = VlcFourcc::from_bytes(*b"MXPG");
pub const VLC_CODEC_CDXL: VlcFourcc = VlcFourcc::from_bytes(*b"CDXL");
pub const VLC_CODEC_BMVVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"BMVV");
pub const VLC_CODEC_UTVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"ULRA");
pub const VLC_CODEC_VBLE: VlcFourcc = VlcFourcc::from_bytes(*b"VBLE");
pub const VLC_CODEC_DXTORY: VlcFourcc = VlcFourcc::from_bytes(*b"xtor");
pub const VLC_CODEC_MSS1: VlcFourcc = VlcFourcc::from_bytes(*b"MSS1");
pub const VLC_CODEC_MSS2: VlcFourcc = VlcFourcc::from_bytes(*b"MSS2");
pub const VLC_CODEC_MSA1: VlcFourcc = VlcFourcc::from_bytes(*b"MSA1");
pub const VLC_CODEC_TSC2: VlcFourcc = VlcFourcc::from_bytes(*b"TSC2");
pub const VLC_CODEC_MTS2: VlcFourcc = VlcFourcc::from_bytes(*b"MTS2");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_ICOD: VlcFourcc = VlcFourcc::from_bytes(*b"icod");
pub const VLC_CODEC_G2M2: VlcFourcc = VlcFourcc::from_bytes(*b"G2M2");
pub const VLC_CODEC_G2M3: VlcFourcc = VlcFourcc::from_bytes(*b"G2M3");
pub const VLC_CODEC_G2M4: VlcFourcc = VlcFourcc::from_bytes(*b"G2M4");
pub const VLC_CODEC_BINKVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"BIKf");
pub const VLC_CODEC_BINKAUDIO_DCT: VlcFourcc = VlcFourcc::from_bytes(*b"BAU1");
pub const VLC_CODEC_BINKAUDIO_RDFT: VlcFourcc = VlcFourcc::from_bytes(*b"BAU2");
pub const VLC_CODEC_XAN_WC4: VlcFourcc = VlcFourcc::from_bytes(*b"Xxan");
pub const VLC_CODEC_LCL_MSZH: VlcFourcc = VlcFourcc::from_bytes(*b"MSZH");
pub const VLC_CODEC_LCL_ZLIB: VlcFourcc = VlcFourcc::from_bytes(*b"ZLIB");
pub const VLC_CODEC_THP: VlcFourcc = VlcFourcc::from_bytes(*b"THP0");
pub const VLC_CODEC_ESCAPE124: VlcFourcc = VlcFourcc::from_bytes(*b"E124");
pub const VLC_CODEC_KGV1: VlcFourcc = VlcFourcc::from_bytes(*b"KGV1");
pub const VLC_CODEC_CLLC: VlcFourcc = VlcFourcc::from_bytes(*b"CLLC");
pub const VLC_CODEC_AURA: VlcFourcc = VlcFourcc::from_bytes(*b"AURA");
pub const VLC_CODEC_FIC: VlcFourcc = VlcFourcc::from_bytes(*b"FICV");
pub const VLC_CODEC_TMV: VlcFourcc = VlcFourcc::from_bytes(*b"TMAV");
pub const VLC_CODEC_XAN_WC3: VlcFourcc = VlcFourcc::from_bytes(*b"XAN3");
pub const VLC_CODEC_WS_VQA: VlcFourcc = VlcFourcc::from_bytes(*b"WVQA");
pub const VLC_CODEC_MMVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"MMVI");
pub const VLC_CODEC_AVS: VlcFourcc = VlcFourcc::from_bytes(*b"AVSV");
pub const VLC_CODEC_DSICINVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"DCIV");
pub const VLC_CODEC_TIERTEXSEQVIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"TSEQ");
pub const VLC_CODEC_DXA: VlcFourcc = VlcFourcc::from_bytes(*b"DEXA");
pub const VLC_CODEC_C93: VlcFourcc = VlcFourcc::from_bytes(*b"IC93");
pub const VLC_CODEC_BETHSOFTVID: VlcFourcc = VlcFourcc::from_bytes(*b"BVID");
pub const VLC_CODEC_VB: VlcFourcc = VlcFourcc::from_bytes(*b"VBV1");
pub const VLC_CODEC_RL2: VlcFourcc = VlcFourcc::from_bytes(*b"RLV2");
pub const VLC_CODEC_BFI: VlcFourcc = VlcFourcc::from_bytes(*b"BF&I");
pub const VLC_CODEC_CMV: VlcFourcc = VlcFourcc::from_bytes(*b"ECMV");
pub const VLC_CODEC_MOTIONPIXELS: VlcFourcc = VlcFourcc::from_bytes(*b"MPIX");
pub const VLC_CODEC_TGV: VlcFourcc = VlcFourcc::from_bytes(*b"TGVV");
pub const VLC_CODEC_TGQ: VlcFourcc = VlcFourcc::from_bytes(*b"TGQV");
pub const VLC_CODEC_TQI: VlcFourcc = VlcFourcc::from_bytes(*b"TQIV");
pub const VLC_CODEC_MAD: VlcFourcc = VlcFourcc::from_bytes(*b"MADV");
pub const VLC_CODEC_ANM: VlcFourcc = VlcFourcc::from_bytes(*b"ANIM");
pub const VLC_CODEC_YOP: VlcFourcc = VlcFourcc::from_bytes(*b"YOPV");
pub const VLC_CODEC_JV: VlcFourcc = VlcFourcc::from_bytes(*b"JV00");
pub const VLC_CODEC_DFA: VlcFourcc = VlcFourcc::from_bytes(*b"DFIA");
pub const VLC_CODEC_HNM4_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"HNM4");
pub const VLC_CODEC_TDSC: VlcFourcc = VlcFourcc::from_bytes(*b"TDSC");
pub const VLC_CODEC_HQX: VlcFourcc = VlcFourcc::from_bytes(*b"CHQX");
pub const VLC_CODEC_HQ_HQA: VlcFourcc = VlcFourcc::from_bytes(*b"CUVC");
pub const VLC_CODEC_HAP: VlcFourcc = VlcFourcc::from_bytes(*b"HAP1");
pub const VLC_CODEC_DXV: VlcFourcc = VlcFourcc::from_bytes(*b"DXD3");
pub const VLC_CODEC_CINEFORM: VlcFourcc = VlcFourcc::from_bytes(*b"CFHD");
pub const VLC_CODEC_SPEEDHQ: VlcFourcc = VlcFourcc::from_bytes(*b"SHQ2");
pub const VLC_CODEC_PIXLET: VlcFourcc = VlcFourcc::from_bytes(*b"pxlt");
pub const VLC_CODEC_MAGICYUV: VlcFourcc = VlcFourcc::from_bytes(*b"M8Y0");
pub const VLC_CODEC_IMM4: VlcFourcc = VlcFourcc::from_bytes(*b"IMM4");
pub const VLC_CODEC_IMM5: VlcFourcc = VlcFourcc::from_bytes(*b"IMM5");
pub const VLC_CODEC_AGM: VlcFourcc = VlcFourcc::from_bytes(*b"AGM0");
pub const VLC_CODEC_NOTCHLC: VlcFourcc = VlcFourcc::from_bytes(*b"nclc");
pub const VLC_CODEC_RTP_VIDEO_RAW: VlcFourcc = VlcFourcc::from_bytes(*b"RTPV");
pub const VLC_CODEC_APV: VlcFourcc = VlcFourcc::from_bytes(*b"apv1");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");

// Planar / semi-planar / packed YUV & RGB & grey & opaque chromas
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
pub const VLC_CODEC_I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
pub const VLC_CODEC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_YUV422A: VlcFourcc = VlcFourcc::from_bytes(*b"I42A");
pub const VLC_CODEC_YUV420A: VlcFourcc = VlcFourcc::from_bytes(*b"I40A");
pub const VLC_CODEC_YUVA_444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"YA0L");
pub const VLC_CODEC_YUVA_444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"YA0B");
pub const VLC_CODEC_YUVA_444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"YA2L");
pub const VLC_CODEC_YUVA_444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"YA2B");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
pub const VLC_CODEC_NV61: VlcFourcc = VlcFourcc::from_bytes(*b"NV61");
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
pub const VLC_CODEC_NV42: VlcFourcc = VlcFourcc::from_bytes(*b"NV42");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_P012: VlcFourcc = VlcFourcc::from_bytes(*b"P012");
pub const VLC_CODEC_P016: VlcFourcc = VlcFourcc::from_bytes(*b"P016");
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YUV2: VlcFourcc = VlcFourcc::from_bytes(*b"yuv2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_Y211: VlcFourcc = VlcFourcc::from_bytes(*b"Y211");
pub const VLC_CODEC_CYUV: VlcFourcc = VlcFourcc::from_bytes(*b"cyuv");
pub const VLC_CODEC_V210: VlcFourcc = VlcFourcc::from_bytes(*b"v210");
pub const VLC_CODEC_Y210: VlcFourcc = VlcFourcc::from_bytes(*b"Y210");
pub const VLC_CODEC_Y212: VlcFourcc = VlcFourcc::from_bytes(*b"Y212");
pub const VLC_CODEC_Y410: VlcFourcc = VlcFourcc::from_bytes(*b"Y410");
pub const VLC_CODEC_Y412: VlcFourcc = VlcFourcc::from_bytes(*b"Y412");
pub const VLC_CODEC_VUYA: VlcFourcc = VlcFourcc::from_bytes(*b"VUYA");
pub const VLC_CODEC_VUYX: VlcFourcc = VlcFourcc::from_bytes(*b"VUYX");

pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBA10LE: VlcFourcc = VlcFourcc::from_bytes(*b"RGA0");
pub const VLC_CODEC_RGBA64: VlcFourcc = VlcFourcc::from_bytes(*b"RGA4");

pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
pub const VLC_CODEC_GREY_10B: VlcFourcc = VlcFourcc::from_bytes(*b"G0FB");
pub const VLC_CODEC_GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
pub const VLC_CODEC_GREY_12B: VlcFourcc = VlcFourcc::from_bytes(*b"G2FB");
pub const VLC_CODEC_GREY_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GRFL");
pub const VLC_CODEC_GREY_16B: VlcFourcc = VlcFourcc::from_bytes(*b"GRFB");

pub const VLC_CODEC_VDPAU_VIDEO: VlcFourcc = VlcFourcc::from_bytes(*b"VDVY");
pub const VLC_CODEC_VDPAU_OUTPUT: VlcFourcc = VlcFourcc::from_bytes(*b"VDOR");
pub const VLC_CODEC_VAAPI_420: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");
pub const VLC_CODEC_VAAPI_420_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO0");
pub const VLC_CODEC_VAAPI_420_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VAO2");
pub const VLC_CODEC_VAAPI_422_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA20");
pub const VLC_CODEC_VAAPI_422_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA22");
pub const VLC_CODEC_VAAPI_444: VlcFourcc = VlcFourcc::from_bytes(*b"VA4P");
pub const VLC_CODEC_VAAPI_444_10BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA40");
pub const VLC_CODEC_VAAPI_444_12BPP: VlcFourcc = VlcFourcc::from_bytes(*b"VA42");
pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"ANOP");
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"MMAL");
pub const VLC_CODEC_D3D9_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DXA9");
pub const VLC_CODEC_D3D9_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DXA0");
pub const VLC_CODEC_D3D11_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"DX11");
pub const VLC_CODEC_D3D11_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"DX10");
pub const VLC_CODEC_D3D11_OPAQUE_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"DXRG");
pub const VLC_CODEC_D3D11_OPAQUE_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"DAGR");
pub const VLC_CODEC_D3D11_OPAQUE_ALPHA: VlcFourcc = VlcFourcc::from_bytes(*b"DA11");
pub const VLC_CODEC_NVDEC_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"NVD8");
pub const VLC_CODEC_NVDEC_OPAQUE_10B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD0");
pub const VLC_CODEC_NVDEC_OPAQUE_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NVD6");
pub const VLC_CODEC_NVDEC_OPAQUE_444: VlcFourcc = VlcFourcc::from_bytes(*b"NV48");
pub const VLC_CODEC_NVDEC_OPAQUE_444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"NV46");

// Image codecs
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
pub const VLC_CODEC_PPM: VlcFourcc = VlcFourcc::from_bytes(*b"ppm ");
pub const VLC_CODEC_PGM: VlcFourcc = VlcFourcc::from_bytes(*b"pgm ");
pub const VLC_CODEC_PGMYUV: VlcFourcc = VlcFourcc::from_bytes(*b"pgmy");
pub const VLC_CODEC_PAM: VlcFourcc = VlcFourcc::from_bytes(*b"pam ");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const VLC_CODEC_BPG: VlcFourcc = VlcFourcc::from_bytes(*b"BPG\xfb");
pub const VLC_CODEC_JPEGLS: VlcFourcc = VlcFourcc::from_bytes(*b"MJLS");
pub const VLC_CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");
pub const VLC_CODEC_FARBFELD: VlcFourcc = VlcFourcc::from_bytes(*b"farb");
pub const VLC_CODEC_TIFF: VlcFourcc = VlcFourcc::from_bytes(*b"tiff");
pub const VLC_CODEC_GIF: VlcFourcc = VlcFourcc::from_bytes(*b"gif ");
pub const VLC_CODEC_TARGA: VlcFourcc = VlcFourcc::from_bytes(*b"tga ");
pub const VLC_CODEC_SVG: VlcFourcc = VlcFourcc::from_bytes(*b"svg ");
pub const VLC_CODEC_SGI: VlcFourcc = VlcFourcc::from_bytes(*b"sgi ");
pub const VLC_CODEC_PNM: VlcFourcc = VlcFourcc::from_bytes(*b"pnm ");
pub const VLC_CODEC_PCX: VlcFourcc = VlcFourcc::from_bytes(*b"pcx ");
pub const VLC_CODEC_XWD: VlcFourcc = VlcFourcc::from_bytes(*b"XWD ");
pub const VLC_CODEC_TXD: VlcFourcc = VlcFourcc::from_bytes(*b"TXD ");
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");

// XYZ colorspace
pub const VLC_CODEC_XYZ_12L: VlcFourcc = VlcFourcc::from_bytes(*b"XYcL");
pub const VLC_CODEC_XYZ_12B: VlcFourcc = VlcFourcc::from_bytes(*b"XYcB");

// Audio codecs
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MPEGH: VlcFourcc = VlcFourcc::from_bytes(*b"MHAS");
pub const VLC_CODEC_ALS: VlcFourcc = VlcFourcc::from_bytes(*b"als ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_AC4: VlcFourcc = VlcFourcc::from_bytes(*b"ac-4");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_WMAS: VlcFourcc = VlcFourcc::from_bytes(*b"WMAS");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_DVAUDIO: VlcFourcc = VlcFourcc::from_bytes(*b"dvau");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_CODEC2: VlcFourcc = VlcFourcc::from_bytes(*b"C0DE");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_MACE3: VlcFourcc = VlcFourcc::from_bytes(*b"MAC3");
pub const VLC_CODEC_MACE6: VlcFourcc = VlcFourcc::from_bytes(*b"MAC6");
pub const VLC_CODEC_MUSEPACK7: VlcFourcc = VlcFourcc::from_bytes(*b"MPC ");
pub const VLC_CODEC_MUSEPACK8: VlcFourcc = VlcFourcc::from_bytes(*b"MPCK");
pub const VLC_CODEC_RA_144: VlcFourcc = VlcFourcc::from_bytes(*b"14_4");
pub const VLC_CODEC_RA_288: VlcFourcc = VlcFourcc::from_bytes(*b"28_8");
pub const VLC_CODEC_INTERPLAY_DPCM: VlcFourcc = VlcFourcc::from_bytes(*b"idpc");
pub const VLC_CODEC_ROQ_DPCM: VlcFourcc = VlcFourcc::from_bytes(*b"RoQa");
pub const VLC_CODEC_DSICINAUDIO: VlcFourcc = VlcFourcc::from_bytes(*b"DCIA");
pub const VLC_CODEC_ADPCM_4XM: VlcFourcc = VlcFourcc::from_bytes(*b"4xma");
pub const VLC_CODEC_ADPCM_EA: VlcFourcc = VlcFourcc::from_bytes(*b"ADEA");
pub const VLC_CODEC_ADPCM_XA: VlcFourcc = VlcFourcc::from_bytes(*b"xa  ");
pub const VLC_CODEC_ADPCM_ADX: VlcFourcc = VlcFourcc::from_bytes(*b"adx ");
pub const VLC_CODEC_ADPCM_IMA_WS: VlcFourcc = VlcFourcc::from_bytes(*b"AIWS");
pub const VLC_CODEC_ADPCM_G722: VlcFourcc = VlcFourcc::from_bytes(*b"g722");
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = VlcFourcc::from_bytes(*b"g726");
pub const VLC_CODEC_ADPCM_G726_LE: VlcFourcc = VlcFourcc::from_bytes(*b"g72s");
pub const VLC_CODEC_ADPCM_SWF: VlcFourcc = VlcFourcc::from_bytes(*b"SWFa");
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x02");
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x11");
pub const VLC_CODEC_ADPCM_IMA_AMV: VlcFourcc = VlcFourcc::from_bytes(*b"imav");
pub const VLC_CODEC_ADPCM_IMA_QT: VlcFourcc = VlcFourcc::from_bytes(*b"ima4");
pub const VLC_CODEC_ADPCM_YAMAHA: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x20");
pub const VLC_CODEC_ADPCM_DK3: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x62");
pub const VLC_CODEC_ADPCM_DK4: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x61");
pub const VLC_CODEC_ADPCM_THP: VlcFourcc = VlcFourcc::from_bytes(*b"THPA");
pub const VLC_CODEC_ADPCM_XA_EA: VlcFourcc = VlcFourcc::from_bytes(*b"XAJ\x00");
pub const VLC_CODEC_G723_1: VlcFourcc = VlcFourcc::from_bytes(*b"g72\x31");
pub const VLC_CODEC_VMDAUDIO: VlcFourcc = VlcFourcc::from_bytes(*b"vmda");
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");
pub const VLC_CODEC_QDM2: VlcFourcc = VlcFourcc::from_bytes(*b"QDM2");
pub const VLC_CODEC_QDMC: VlcFourcc = VlcFourcc::from_bytes(*b"QDMC");
pub const VLC_CODEC_QOA: VlcFourcc = VlcFourcc::from_bytes(*b"qoaf");
pub const VLC_CODEC_COOK: VlcFourcc = VlcFourcc::from_bytes(*b"cook");
pub const VLC_CODEC_SIPR: VlcFourcc = VlcFourcc::from_bytes(*b"sipr");
pub const VLC_CODEC_TTA: VlcFourcc = VlcFourcc::from_bytes(*b"TTA1");
pub const VLC_CODEC_SHORTEN: VlcFourcc = VlcFourcc::from_bytes(*b"shn ");
pub const VLC_CODEC_WAVPACK: VlcFourcc = VlcFourcc::from_bytes(*b"WVPK");
pub const VLC_CODEC_GSM: VlcFourcc = VlcFourcc::from_bytes(*b"gsm ");
pub const VLC_CODEC_GSM_MS: VlcFourcc = VlcFourcc::from_bytes(*b"agsm");
pub const VLC_CODEC_ATRAC1: VlcFourcc = VlcFourcc::from_bytes(*b"atr1");
pub const VLC_CODEC_ATRAC3: VlcFourcc = VlcFourcc::from_bytes(*b"atrc");
pub const VLC_CODEC_ATRAC3P: VlcFourcc = VlcFourcc::from_bytes(*b"atrp");
pub const VLC_CODEC_ATRAC3AL: VlcFourcc = VlcFourcc::from_bytes(*b"atrl");
pub const VLC_CODEC_ATRAC3PAL: VlcFourcc = VlcFourcc::from_bytes(*b"atpl");
pub const VLC_CODEC_ATRAC9: VlcFourcc = VlcFourcc::from_bytes(*b"atr9");
pub const VLC_CODEC_IMC: VlcFourcc = VlcFourcc::from_bytes(*b"\x01\x04\x00\x00");
pub const VLC_CODEC_TRUESPEECH: VlcFourcc = VlcFourcc::from_bytes(*b"\x22\x00\x00\x00");
pub const VLC_CODEC_NELLYMOSER: VlcFourcc = VlcFourcc::from_bytes(*b"NELL");
pub const VLC_CODEC_APE: VlcFourcc = VlcFourcc::from_bytes(*b"APE ");
pub const VLC_CODEC_QCELP: VlcFourcc = VlcFourcc::from_bytes(*b"Qclp");
pub const VLC_CODEC_302M: VlcFourcc = VlcFourcc::from_bytes(*b"302m");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_DVDA_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"apcm");
pub const VLC_CODEC_BD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"bpcm");
pub const VLC_CODEC_SDDS: VlcFourcc = VlcFourcc::from_bytes(*b"sdds");
pub const VLC_CODEC_MIDI: VlcFourcc = VlcFourcc::from_bytes(*b"MIDI");
pub const VLC_CODEC_RALF: VlcFourcc = VlcFourcc::from_bytes(*b"RALF");

pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16L_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"s1lp");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S20B: VlcFourcc = VlcFourcc::from_bytes(*b"s20b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_DAT12: VlcFourcc = VlcFourcc::from_bytes(*b"LP12");
pub const VLC_CODEC_S24DAUD: VlcFourcc = VlcFourcc::from_bytes(*b"daud");
pub const VLC_CODEC_TWINVQ: VlcFourcc = VlcFourcc::from_bytes(*b"TWIN");
pub const VLC_CODEC_BMVAUDIO: VlcFourcc = VlcFourcc::from_bytes(*b"BMVA");
pub const VLC_CODEC_ULEAD_DV_AUDIO_NTSC: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x02\x15");
pub const VLC_CODEC_ULEAD_DV_AUDIO_PAL: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x02\x16");
pub const VLC_CODEC_INDEO_AUDIO: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x04\x02");
pub const VLC_CODEC_TAK: VlcFourcc = VlcFourcc::from_bytes(*b"tak ");
pub const VLC_CODEC_SMACKAUDIO: VlcFourcc = VlcFourcc::from_bytes(*b"SMKA");
pub const VLC_CODEC_ADPCM_IMA_EA_SEAD: VlcFourcc = VlcFourcc::from_bytes(*b"SEAD");
pub const VLC_CODEC_ADPCM_EA_R1: VlcFourcc = VlcFourcc::from_bytes(*b"EAR1");
pub const VLC_CODEC_ADPCM_EA_R3: VlcFourcc = VlcFourcc::from_bytes(*b"EAR3");
pub const VLC_CODEC_ADPCM_IMA_APC: VlcFourcc = VlcFourcc::from_bytes(*b"AIPC");
pub const VLC_CODEC_DSD_LSBF: VlcFourcc = VlcFourcc::from_bytes(*b"DSDl");
pub const VLC_CODEC_DSD_LSBF_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"DSFl");
pub const VLC_CODEC_DSD_MSBF: VlcFourcc = VlcFourcc::from_bytes(*b"DSD ");
pub const VLC_CODEC_DSD_MSBF_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"DSFm");
pub const VLC_CODEC_DFPWM: VlcFourcc = VlcFourcc::from_bytes(*b"DFPW");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");

// Subtitle / SPU codecs
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_XSUB: VlcFourcc = VlcFourcc::from_bytes(*b"XSUB");
pub const VLC_CODEC_SSA: VlcFourcc = VlcFourcc::from_bytes(*b"ssa ");
pub const VLC_CODEC_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"TEXT");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const VLC_CODEC_KATE: VlcFourcc = VlcFourcc::from_bytes(*b"kate");
pub const VLC_CODEC_CMML: VlcFourcc = VlcFourcc::from_bytes(*b"cmml");
pub const VLC_CODEC_ITU_T140: VlcFourcc = VlcFourcc::from_bytes(*b"t140");
pub const VLC_CODEC_USF: VlcFourcc = VlcFourcc::from_bytes(*b"usf ");
pub const VLC_CODEC_OGT: VlcFourcc = VlcFourcc::from_bytes(*b"ogt ");
pub const VLC_CODEC_CVD: VlcFourcc = VlcFourcc::from_bytes(*b"cvd ");
pub const VLC_CODEC_ARIB_A: VlcFourcc = VlcFourcc::from_bytes(*b"arba");
pub const VLC_CODEC_ARIB_C: VlcFourcc = VlcFourcc::from_bytes(*b"arbc");
pub const VLC_CODEC_BD_PG: VlcFourcc = VlcFourcc::from_bytes(*b"bdpg");
pub const VLC_CODEC_BD_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"bdtx");
pub const VLC_CODEC_EBU_STL: VlcFourcc = VlcFourcc::from_bytes(*b"STL ");
pub const VLC_CODEC_SCTE_27: VlcFourcc = VlcFourcc::from_bytes(*b"SC27");
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"stpp");
pub const VLC_CODEC_TTML_TS: VlcFourcc = VlcFourcc::from_bytes(*b"stpP");
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

// ============================================================================
// FourCC tables (`p_list_video`, `p_list_audio`, `p_list_spu`)
// ============================================================================

/// Upstream `p_list_video[]` from `src/misc/fourcc_list.h`.
pub const P_LIST_VIDEO: &[StaticEntry] = &[
    entry_b(VLC_CODEC_MP1V, "MPEG-1 Video"),
        entry_a(b"mp1v"),
        entry_a(b"m1v "),
        entry_a(b"mpg1"),
        entry_a(b"BW10"),
        entry_e(b"XMPG", "Xing MPEG-1 Intra"),

    entry_b(VLC_CODEC_MPGV, "MPEG-1/2 Video"),
    entry_b(VLC_CODEC_MP2V, "MPEG-2 Video"),
        entry_a(b"mpeg"),
        entry_a(b"mp2v"),
        entry_a(b"MPEG"),
        entry_a(b"mpg2"),
        entry_a(b"MPG2"),
        entry_a(b"H262"),

        entry_e(b"PIM1", "Pinnacle DC1000 (MPEG-1 Video)"),

        entry_e(b"hdv1", "HDV 720p30 (MPEG-2 Video)"),
        entry_e(b"hdv2", "Sony HDV 1080i60 (MPEG-2 Video)"),
        entry_e(b"hdv3", "FCP HDV 1080i50 (MPEG-2 Video)"),
        entry_e(b"hdv4", "HDV 720p24 (MPEG-2 Video)"),
        entry_e(b"hdv5", "HDV 720p25 (MPEG-2 Video)"),
        entry_e(b"hdv6", "HDV 1080p24 (MPEG-2 Video)"),
        entry_e(b"hdv7", "HDV 1080p25 (MPEG-2 Video)"),
        entry_e(b"hdv8", "HDV 1080p30 (MPEG-2 Video)"),
        entry_e(b"hdv9", "HDV 720p60 JVC (MPEG-2 Video)"),
        entry_e(b"hdva", "HDV 720p50 (MPEG-2 Video)"),

        entry_e(b"mx5n", "MPEG2 IMX NTSC 525/60 50Mb/s (FCP)"),
        entry_e(b"mx5p", "MPEG2 IMX PAL 625/60 50Mb/s (FCP)"),
        entry_e(b"mx4n", "MPEG2 IMX NTSC 525/60 40Mb/s (FCP)"),
        entry_e(b"mx4p", "MPEG2 IMX PAL 625/50 40Mb/s (FCP)"),
        entry_e(b"mx3n", "MPEG2 IMX NTSC 525/60 30Mb/s (FCP)"),
        entry_e(b"mx3p", "MPEG2 IMX NTSC 625/50 30Mb/s (FCP)"),

        entry_e(b"xdv1", "XDCAM HD 720p30 35Mb/s"),
        entry_e(b"xdv2", "XDCAM HD 1080i60 35Mb/s"),
        entry_e(b"xdv3", "XDCAM HD 1080i50 35Mb/s"),
        entry_e(b"xdv4", "XDCAM HD 720p24 35Mb/s"),
        entry_e(b"xdv5", "XDCAM HD 720p25 35Mb/s"),
        entry_e(b"xdv6", "XDCAM HD 1080p24 35Mb/s"),
        entry_e(b"xdv7", "XDCAM HD 1080p25 35Mb/s"),
        entry_e(b"xdv8", "XDCAM HD 1080p30 35Mb/s"),
        entry_e(b"xdv9", "XDCAM HD 720p60 35Mb/s"),
        entry_e(b"xdva", "XDCAM HD 720p50 35Mb/s"),

        entry_e(b"xdvb", "XDCAM EX 1080i60 50Mb/s CBR"),
        entry_e(b"xdvc", "XDCAM EX 1080i50 50Mb/s CBR"),
        entry_e(b"xdvd", "XDCAM EX 1080p24 50Mb/s CBR"),
        entry_e(b"xdve", "XDCAM EX 1080p25 50Mb/s CBR"),
        entry_e(b"xdvf", "XDCAM EX 1080p30 50Mb/s CBR"),

        entry_e(b"xd51", "XDCAM HD422 720p30 50Mb/s CBR"),
        entry_e(b"xd54", "XDCAM HD422 720p24 50Mb/s CBR"),
        entry_e(b"xd55", "XDCAM HD422 720p25 50Mb/s CBR"),
        entry_e(b"xd59", "XDCAM HD422 720p60 50Mb/s CBR"),
        entry_e(b"xd5a", "XDCAM HD422 720p50 50Mb/s CBR"),
        entry_e(b"xd5b", "XDCAM HD422 1080i60 50Mb/s CBR"),
        entry_e(b"xd5c", "XDCAM HD422 1080i50 50Mb/s CBR"),
        entry_e(b"xd5d", "XDCAM HD422 1080p24 50Mb/s CBR"),
        entry_e(b"xd5e", "XDCAM HD422 1080p25 50Mb/s CBR"),
        entry_e(b"xd5f", "XDCAM HD422 1080p30 50Mb/s CBR"),

        entry_e(b"xdhd", "XDCAM HD 540p"),
        entry_e(b"xdh2", "XDCAM HD422 540p"),

        entry_e(b"AVmp", "AVID IMX PAL"),
        entry_e(b"MMES", "Matrox MPEG-2"),
        entry_e(b"mmes", "Matrox MPEG-2"),
        entry_e(b"PIM2", "Pinnacle MPEG-2"),
        entry_e(b"LMP2", "Lead MPEG-2"),

        entry_e(b"VCR2", "ATI VCR-2"),

    entry_b(VLC_CODEC_MP4V, "MPEG-4 Video"),
        entry_a(b"mp4v"),
        entry_a(b"DIVX"),
        entry_a(b"divx"),
        entry_a(b"MP4S"),
        entry_a(b"mp4s"),
        entry_a(b"M4S2"),
        entry_a(b"m4s2"),
        entry_a(b"MP4V"),
        entry_a(b"\x04\x00\x00\x00"),
        entry_a(b"m4cc"),
        entry_a(b"M4CC"),
        entry_a(b"FMP4"),
        entry_a(b"fmp4"),
        entry_a(b"DCOD"),
        entry_a(b"MVXM"),
        entry_a(b"PM4V"),
        entry_a(b"M4T3"),
        entry_a(b"GEOX"),
        entry_a(b"GEOV"),
        entry_a(b"DMK2"),
        entry_a(b"WV1F"),
        entry_a(b"DIGI"),
        entry_a(b"INMC"),
        entry_a(b"SN40"),
        entry_a(b"EPHV"),
        entry_a(b"DM4V"),
        entry_a(b"SM4V"),
        entry_a(b"DYM4"),
        // XVID flavours
        entry_e(b"xvid", "Xvid MPEG-4 Video"),
        entry_e(b"XVID", "Xvid MPEG-4 Video"),
        entry_e(b"XviD", "Xvid MPEG-4 Video"),
        entry_e(b"XVIX", "Xvid MPEG-4 Video"),
        entry_e(b"xvix", "Xvid MPEG-4 Video"),
        // DX50
        entry_e(b"DX50", "DivX MPEG-4 Video"),
        entry_e(b"dx50", "DivX MPEG-4 Video"),
        entry_e(b"BLZ0", "Blizzard MPEG-4 Video"),
        entry_e(b"DXGM", "Electronic Arts Game MPEG-4 Video"),
        entry_e(b"DreX", "DreX Mpeg-4"),
        // 3ivx delta 4
        entry_e(b"3IV2", "3ivx MPEG-4 Video"),
        entry_e(b"3iv2", "3ivx MPEG-4 Video"),
        // Various
        entry_e(b"UMP4", "UB MPEG-4 Video"),
        entry_e(b"SEDG", "Samsung MPEG-4 Video"),
        entry_e(b"RMP4", "REALmagic MPEG-4 Video"),
        entry_e(b"LMP4", "Lead MPEG-4 Video"),
        entry_e(b"HDX4", "Jomigo HDX4 (MPEG-4 Video)"),
        entry_e(b"hdx4", "Jomigo HDX4 (MPEG-4 Video)"),
        entry_e(b"SMP4", "Samsung SMP4 (MPEG-4 Video)"),
        entry_e(b"smp4", "Samsung SMP4 (MPEG-4 Video)"),
        entry_e(b"fvfw", "libavcodec MPEG-4"),
        entry_e(b"FVFW", "libavcodec MPEG-4"),
        entry_e(b"FFDS", "FFDShow MPEG-4"),
        entry_e(b"VIDM", "vidm 4.01 codec"),
        entry_e(b"DP02", "DynaPel MPEG-4 codec"),
        entry_e(b"PLV1", "Pelco DVR MPEG-4"),
        entry_e(b"QMP4", "QNAP Systems MPEG-4"),
        entry_e(b"qMP4", "QNAP Systems MPEG-4"),
        entry_e(b"wMP4", "QNAP Systems MPEG-4"),
        entry_e(b"G264", "GeoVision MPEG-4"),
        entry_e(b"GM40", "GeoVision MPEG-4"),
        entry_e(b"GMP4", "GeoVision MPEG-4"),
        // 3ivx delta 3.5 Unsupported
        // putting it here gives extreme distorted images
        // entry_e(b"3IV1", "3ivx delta 3.5 MPEG-4 Video"),
        // entry_e(b"3iv1", "3ivx delta 3.5 MPEG-4 Video"),

    // MSMPEG4 v1
    entry_b(VLC_CODEC_DIV1, "MS MPEG-4 Video v1"),
        entry_a(b"DIV1"),
        entry_a(b"div1"),
        entry_a(b"MPG4"),
        entry_a(b"mpg4"),
        entry_a(b"mp41"),

    // MSMPEG4 v2
    entry_b(VLC_CODEC_DIV2, "MS MPEG-4 Video v2"),
        entry_a(b"DIV2"),
        entry_a(b"div2"),
        entry_a(b"MP42"),
        entry_a(b"mp42"),

    // MSMPEG4 v3 / M$ mpeg4 v3
    entry_b(VLC_CODEC_DIV3, "MS MPEG-4 Video v3"),
        entry_a(b"DIV3"),
        entry_a(b"MPG3"),
        entry_a(b"mpg3"),
        entry_a(b"div3"),
        entry_a(b"MP43"),
        entry_a(b"mp43"),
        // DivX 3.20
        entry_a(b"DIV4"),
        entry_a(b"div4"),
        entry_a(b"DIV5"),
        entry_a(b"div5"),
        entry_a(b"DIV6"),
        entry_a(b"div6"),
        entry_e(b"divf", "DivX 4.12"),
        entry_e(b"DIVF", "DivX 4.12"),
        // Cool Codec
        entry_a(b"COL1"),
        entry_a(b"col1"),
        entry_a(b"COL0"),
        entry_a(b"col0"),
        // AngelPotion stuff
        entry_a(b"AP41"),
        // 3ivx doctered divx files
        entry_a(b"3IVD"),
        entry_a(b"3ivd"),
        // who knows?
        entry_a(b"3VID"),
        entry_a(b"3vid"),
        entry_a(b"DVX1"),
        entry_a(b"DVX3"),

    // Sorenson v1
    entry_b(VLC_CODEC_SVQ1, "SVQ-1 (Sorenson Video v1)"),
        entry_a(b"SVQ1"),
        entry_a(b"svq1"),
        entry_a(b"svqi"),

    // Sorenson v3
    entry_b(VLC_CODEC_SVQ3, "SVQ-3 (Sorenson Video v3)"),
        entry_a(b"SVQ3"),

    // VVC / H.266
    entry_b(VLC_CODEC_VVC, "MPEG-I Part3/VVC (H.266)"),
        entry_a(b"vvc1"),

    // HEVC / H.265
    entry_b(VLC_CODEC_HEVC, "MPEG-H Part2/HEVC (H.265)"),
        entry_a(b"hevc"),
        entry_a(b"HEVC"),
        entry_a(b"h265"),
        entry_a(b"H265"),
        entry_a(b"x265"),
        entry_a(b"X265"),
        entry_a(b"hev1"),
        entry_a(b"hvc1"),
        entry_a(b"HM10"),
        entry_e(b"dvhe", "Dolby Vision HEVC (H.265)"),
        entry_e(b"GHEC", "GeoVision HEVC"),
        // entry_e(b"dvh1", "Dolby Vision HEVC (H.265)"), Collides with DV

    // h264
    entry_b(VLC_CODEC_H264, "H264 - MPEG-4 AVC (part 10)"),
        entry_a(b"H264"),
        entry_a(b"h264"),
        entry_a(b"x264"),
        entry_a(b"X264"),
        entry_a(b"V264"),
        // avc1: special case h264
        entry_a(b"avc1"),
        entry_a(b"AVC1"),
        entry_a(b"AVCB"), // smooth streaming alias
        entry_a(b"avc3"),
        entry_e(b"ai5p", "AVC-Intra  50M 720p24/30/60"),
        entry_e(b"ai5q", "AVC-Intra  50M 720p25/50"),
        entry_e(b"ai52", "AVC-Intra  50M 1080p25/50"),
        entry_e(b"ai53", "AVC-Intra  50M 1080p24/30/60"),
        entry_e(b"ai55", "AVC-Intra  50M 1080i50"),
        entry_e(b"ai56", "AVC-Intra  50M 1080i60"),
        entry_e(b"ai1p", "AVC-Intra 100M 720p24/30/60"),
        entry_e(b"ai1q", "AVC-Intra 100M 720p25/50"),
        entry_e(b"ai12", "AVC-Intra 100M 1080p25/50"),
        entry_e(b"ai13", "AVC-Intra 100M 1080p24/30/60"),
        entry_e(b"ai15", "AVC-Intra 100M 1080i50"),
        entry_e(b"ai16", "AVC-Intra 100M 1080i60"),
        entry_e(b"dvav", "Dolby Vision H264"),
        entry_e(b"dva1", "Dolby Vision H264"),
        entry_e(b"VSSH", "Vanguard VSS H264"),
        entry_e(b"VSSW", "Vanguard VSS H264"),
        entry_e(b"vssh", "Vanguard VSS H264"),
        entry_e(b"DAVC", "Dicas MPEGable H.264/MPEG-4 AVC"),
        entry_e(b"davc", "Dicas MPEGable H.264/MPEG-4 AVC"),
        entry_e(b"x3eV", "DreX H.264"),
        entry_e(b"GAVC", "GeoVision MPEG-4 AVC"),
        entry_e(b"Q264", "QNAP H.264/MPEG-4 AVC"),
        entry_e(b"q264", "QNAP H.264/MPEG-4 AVC"),
        entry_e(b"w264", "QNAP H.264/MPEG-4 AVC"),
        entry_a(b"UMSV"),
        entry_a(b"SMV2"),
        entry_a(b"tshd"),
        entry_a(b"rv64"),

    // H263 and H263i
    // H263(+) is also known as Real Video 1.0

    // H263
    entry_b(VLC_CODEC_H263, "H263"),
        entry_a(b"H263"),
        entry_a(b"h263"),
        entry_a(b"VX1K"),
        entry_a(b"s263"),
        entry_a(b"S263"),
        entry_a(b"u263"),
        entry_a(b"lsvm"),
        entry_e(b"T263", "March H263"),
        entry_e(b"D263", "DEC H263"),
        entry_e(b"d263", "DEC H263"),
        entry_e(b"L263", "LEAD H263"),
        entry_e(b"M263", "Microsoft H263"),
        entry_e(b"X263", "Xirlink H263"),
        // Zygo (partial)
        entry_e(b"ZyGo", "ITU H263+"),
        entry_a(b"HAVI"),

    // H263i
    entry_b(VLC_CODEC_H263I, "I263.I"),
        entry_a(b"I263"),
        entry_a(b"i263"),

    // H263P
    entry_b(VLC_CODEC_H263P, "ITU H263+"),
        entry_e(b"ILVR", "ITU H263+"),
        entry_e(b"viv1", "H263+"),
        entry_e(b"vivO", "H263+"),
        entry_e(b"viv2", "H263+"),
        entry_e(b"VIVO", "H263+"),
        entry_e(b"U263", "UB H263+"),

    // Flash (H263) variant
    entry_b(VLC_CODEC_FLV1, "Flash Video"),
        entry_a(b"FLV1"),
        entry_a(b"flv "),

    // H261
    entry_b(VLC_CODEC_H261, "H.261"),
        entry_a(b"H261"),
        entry_a(b"h261"),

    entry_b(VLC_CODEC_FLIC, "Flic Video"),
        entry_a(b"FLIC"),
        entry_a(b"AFLC"),

    // MJPEG
    entry_b(VLC_CODEC_MJPG, "Motion JPEG Video"),
        entry_a(b"MJPG"),
        entry_a(b"MJPx"),
        entry_a(b"mjpg"),
        entry_a(b"mJPG"),
        entry_a(b"mjpa"),
        entry_a(b"JFIF"),
        entry_a(b"JPGL"),
        entry_a(b"MMJP"),
        entry_a(b"FLJP"),
        entry_a(b"FMJP"),
        entry_a(b"SJPG"),
        entry_e(b"QIVG", "QNAP Motion JPEG"),
        entry_e(b"qIVG", "QNAP Motion JPEG"),
        entry_e(b"wIVG", "QNAP Motion JPEG"),
        entry_e(b"AVRn", "Avid Motion JPEG"),
        entry_e(b"AVDJ", "Avid Motion JPEG"),
        entry_e(b"ADJV", "Avid Motion JPEG"),
        entry_e(b"dmb1", "Motion JPEG OpenDML Video"),
        entry_e(b"DMB1", "Motion JPEG OpenDML Video"),
        entry_e(b"ijpg", "Intergraph JPEG Video"),
        entry_e(b"IJPG", "Intergraph JPEG Video"),
        entry_e(b"ACDV", "ACD Systems Digital"),
        entry_e(b"SLMJ", "SL M-JPEG"),

    entry_b(VLC_CODEC_MJPGB, "Motion JPEG B Video"),
        entry_a(b"mjpb"),

    entry_b(VLC_CODEC_LJPG, "Lead Motion JPEG Video"),
        entry_e(b"Ljpg", "Lead Motion JPEG"),

    // SP5x
    entry_b(VLC_CODEC_SP5X, "Sunplus Motion JPEG Video"),
        entry_a(b"SP5X"),
        entry_a(b"SP53"),
        entry_a(b"SP54"),
        entry_a(b"SP55"),
        entry_a(b"SP56"),
        entry_a(b"SP57"),
        entry_a(b"SP58"),

    // DV
    entry_b(VLC_CODEC_DV, "DV Video"),
        entry_a(b"dv  "),
        entry_a(b"dvsl"),
        entry_a(b"DVSD"),
        entry_a(b"dvsd"),
        entry_a(b"DVCS"),
        entry_a(b"dvcs"),
        entry_a(b"dvhd"),
        entry_a(b"dvhq"),
        entry_a(b"dvh1"),
        entry_e(b"dvh2", "DV Video 720p24"),
        entry_e(b"dvh3", "DV Video 720p25"),
        entry_e(b"dvh4", "DV Video 720p30"),
        entry_a(b"dv25"),
        entry_a(b"dc25"),
        entry_a(b"dvs1"),
        entry_a(b"dvis"),
        entry_a(b"CDV2"),
        entry_a(b"CDVP"),
        entry_a(b"PDVC"),
        entry_a(b"IPDV"),
        entry_a(b"ipdv"),
        entry_a(b"pdvc"),
        entry_a(b"SL25"),
        entry_e(b"dvcp", "DV Video PAL"),
        entry_e(b"dvc ", "DV Video NTSC"),
        entry_e(b"dvp ", "DV Video Pro"),
        entry_e(b"dvpp", "DV Video Pro PAL"),
        entry_e(b"dv50", "DV Video C Pro 50"),
        entry_e(b"dv5p", "DV Video C Pro 50 PAL"),
        entry_e(b"dv5n", "DV Video C Pro 50 NTSC"),
        entry_e(b"dv1p", "DV Video C Pro 100 PAL"),
        entry_e(b"dv1n", "DV Video C Pro 100 NTSC"),
        entry_e(b"dvhp", "DV Video C Pro HD 720p"),
        entry_e(b"dvh5", "DV Video C Pro HD 1080i50"),
        entry_e(b"dvh6", "DV Video C Pro HD 1080i60"),
        entry_e(b"AVdv", "AVID DV"),
        entry_e(b"AVd1", "AVID DV"),
        entry_e(b"CDVC", "Canopus DV Video"),
        entry_e(b"cdvc", "Canopus DV Video"),
        entry_e(b"CDVH", "Canopus DV Video"),
        entry_e(b"cdvh", "Canopus DV Video"),
        entry_e(b"CDV5", "Canopus DV Video"),
        entry_e(b"SLDV", "SoftLab DVCAM codec"),

    // Windows Media Video
    entry_b(VLC_CODEC_WMV1, "Windows Media Video 7"),
        entry_a(b"WMV1"),
        entry_a(b"wmv1"),

    entry_b(VLC_CODEC_WMV2, "Windows Media Video 8"),
        entry_a(b"WMV2"),
        entry_a(b"wmv2"),
        entry_a(b"GXVE"),

    entry_b(VLC_CODEC_WMV3, "Windows Media Video 9"),
        entry_a(b"WMV3"),
        entry_a(b"wmv3"),

    // WMVA is the VC-1 codec before the standardization process,
    // it is not bitstream compatible and deprecated
    entry_b(VLC_CODEC_WMVA, "Windows Media Video Advanced Profile"),
        entry_a(b"WMVA"),
        entry_a(b"wmva"),

    entry_b(VLC_CODEC_VC1, "Windows Media Video VC1"),
        entry_a(b"WVC1"),
        entry_a(b"wvc1"),
        entry_a(b"vc-1"),
        entry_a(b"VC-1"),

    entry_b(VLC_CODEC_WMVP, "Windows Media Video Presentation"),
        entry_a(b"WMVP"),
        entry_a(b"wmvp"),

    entry_b(VLC_CODEC_WMVP2, "Windows Media Video Presentation, v2"),
        entry_a(b"WVP2"),
        entry_a(b"wvp2"),

    // Microsoft Video 1
    entry_b(VLC_CODEC_MSVIDEO1, "Microsoft Video 1"),
        entry_a(b"MSVC"),
        entry_a(b"msvc"),
        entry_a(b"CRAM"),
        entry_a(b"cram"),
        entry_a(b"WHAM"),
        entry_a(b"wham"),

    // Microsoft RLE
    entry_b(VLC_CODEC_MSRLE, "Microsoft RLE Video"),
        entry_a(b"mrle"),
        entry_a(b"WRLE"),
        entry_a(b"\x01\x00\x00\x00"),
        entry_a(b"\x02\x00\x00\x00"),

    // Indeo Video Codecs (Quality of this decoder on ppc is not good)
    entry_b(VLC_CODEC_INDEO3, "Indeo Video v3"),
        entry_a(b"IV31"),
        entry_a(b"iv31"),
        entry_a(b"IV32"),
        entry_a(b"iv32"),

    // Huff YUV
    entry_b(VLC_CODEC_HUFFYUV, "Huff YUV Video"),
        entry_a(b"HFYU"),

    entry_b(VLC_CODEC_FFVHUFF, "Huff YUV Video"),
        entry_a(b"FFVH"),

    // On2 VP3 Video Codecs
    entry_b(VLC_CODEC_VP3, "On2's VP3 Video"),
        entry_a(b"VP3 "),
        entry_a(b"VP30"),
        entry_a(b"vp30"),
        entry_a(b"VP31"),
        entry_a(b"vp31"),

    // On2 VP4 Video Codec
    entry_b(VLC_CODEC_VP4, "On2's VP4 Video"),
        entry_a(b"VP40"),

    // On2 VP5, VP6 codecs
    entry_b(VLC_CODEC_VP5, "On2's VP5 Video"),
        entry_a(b"VP5 "),
        entry_a(b"VP50"),

    entry_b(VLC_CODEC_VP6, "On2's VP6.2 Video"),
        entry_a(b"VP62"),
        entry_a(b"vp62"),
        entry_e(b"VP60", "On2's VP6.0 Video"),
        entry_e(b"VP61", "On2's VP6.1 Video"),

    entry_b(VLC_CODEC_VP6F, "On2's VP6.2 Video (Flash)"),
        entry_a(b"VP6F"),
        entry_a(b"FLV4"),

    entry_b(VLC_CODEC_VP6A, "On2's VP6 A Video"),
        entry_a(b"VP6A"),

    entry_b(VLC_CODEC_VP7, "Google/On2's VP7 Video"),
        entry_a(b"VP70"),
        entry_a(b"VP71"),

    entry_b(VLC_CODEC_VP8, "Google/On2's VP8 Video"),
        entry_a(b"VP80"),

    entry_b(VLC_CODEC_VP8ALPHA_ES, "Google/On2's VP8 Alpha"),
        entry_a(b"VP8a"),

    entry_b(VLC_CODEC_VP9, "Google/On2's VP9 Video"),
        entry_a(b"VP90"),

    entry_b(VLC_CODEC_VP9ALPHA_ES, "Google/On2's VP9 Alpha"),
        entry_a(b"VP9a"),

    entry_b(VLC_CODEC_AV1, "AOMedia's AV1 Video"),
        entry_a(b"av10"),
        entry_a(b"AV01"),

    // Xiph.org theora
    entry_b(VLC_CODEC_THEORA, "Xiph.org's Theora Video"),
        entry_a(b"theo"),
        entry_a(b"THEO"),
        entry_a(b"Thra"),

    // Xiph.org tarkin
    entry_b(VLC_CODEC_TARKIN, "Xiph.org's Tarkin Video"),
        entry_a(b"tark"),

    // Asus Video (Another thing that doesn't work on PPC)
    entry_b(VLC_CODEC_ASV1, "Asus V1 Video"),
        entry_a(b"ASV1"),
    entry_b(VLC_CODEC_ASV2, "Asus V2 Video"),
        entry_a(b"ASV2"),

    // FF video codec 1 (lossless codec)
    entry_b(VLC_CODEC_FFV1, "FF video codec 1"),
        entry_a(b"FFV1"),

    // ATI VCR1
    entry_b(VLC_CODEC_VCR1, "ATI VCR1 Video"),
        entry_a(b"VCR1"),

    // Cirrus Logic AccuPak
    entry_b(VLC_CODEC_CLJR, "Creative Logic AccuPak"),
        entry_a(b"CLJR"),

    // Real Video
    entry_b(VLC_CODEC_RV10, "RealVideo 1.0"),
        entry_a(b"RV10"),
        entry_a(b"rv10"),

    entry_b(VLC_CODEC_RV13, "RealVideo 1.3"),
        entry_a(b"RV13"),
        entry_a(b"rv13"),

    entry_b(VLC_CODEC_RV20, "RealVideo G2 (2.0)"),
        entry_a(b"RV20"),
        entry_a(b"rv20"),

    entry_b(VLC_CODEC_RV30, "RealVideo 8 (3.0)"),
        entry_a(b"RV30"),
        entry_a(b"rv30"),

    entry_b(VLC_CODEC_RV40, "RealVideo 9/10 (4.0)"),
        entry_a(b"RV40"),
        entry_a(b"rv40"),

    // Apple Video
    entry_b(VLC_CODEC_RPZA, "Apple Video"),
        entry_a(b"rpza"),
        entry_a(b"azpr"),
        entry_a(b"RPZA"),
        entry_a(b"AZPR"),

    entry_b(VLC_CODEC_SMC, "Apple graphics"),
        entry_a(b"smc "),

    entry_b(VLC_CODEC_CINEPAK, "Cinepak Video"),
        entry_a(b"CVID"),
        entry_a(b"cvid"),

    // Screen Capture Video Codecs
    entry_b(VLC_CODEC_TSCC, "TechSmith Camtasia Screen Capture"),
        entry_a(b"TSCC"),
        entry_a(b"tscc"),

    entry_b(VLC_CODEC_CSCD, "CamStudio Screen Codec"),
        entry_a(b"CSCD"),
        entry_a(b"cscd"),

    entry_b(VLC_CODEC_ZMBV, "DosBox Capture Codec"),
        entry_a(b"ZMBV"),

    entry_b(VLC_CODEC_VMNC, "VMware Video"),
        entry_a(b"VMnc"),

    entry_b(VLC_CODEC_FMVC, "FM Screen Capture Codec"),
        entry_a(b"FMVC"),

    entry_b(VLC_CODEC_FRAPS, "FRAPS: Realtime Video Capture"),
        entry_a(b"FPS1"),
        entry_a(b"fps1"),

    // Duck TrueMotion
    entry_b(VLC_CODEC_TRUEMOTION1, "Duck TrueMotion v1 Video"),
        entry_a(b"DUCK"),
        entry_a(b"PVEZ"),
    entry_b(VLC_CODEC_TRUEMOTION2, "Duck TrueMotion v2.0 Video"),
        entry_a(b"TM20"),

    entry_b(VLC_CODEC_QTRLE, "Apple QuickTime RLE Video"),
        entry_a(b"rle "),

    entry_b(VLC_CODEC_QDRAW, "Apple QuickDraw Video"),
        entry_a(b"qdrw"),

    entry_b(VLC_CODEC_QOI, "Quite OK Image Format"),
        entry_a(b"qoif"),

    entry_b(VLC_CODEC_QPEG, "QPEG Video"),
        entry_a(b"QPEG"),
        entry_a(b"Q1.0"),
        entry_a(b"Q1.1"),

    entry_b(VLC_CODEC_ULTI, "IBM Ultimotion Video"),
        entry_a(b"ULTI"),

    entry_b(VLC_CODEC_VIXL, "Miro/Pinnacle VideoXL Video"),
        entry_a(b"VIXL"),
        entry_a(b"XIXL"),
        entry_e(b"PIXL", "Pinnacle VideoXL Video"),

    entry_b(VLC_CODEC_LOCO, "LOCO Video"),
        entry_a(b"LOCO"),

    entry_b(VLC_CODEC_WNV1, "Winnov WNV1 Video"),
        entry_a(b"WNV1"),
        entry_a(b"YUV8"),

    entry_b(VLC_CODEC_AASC, "Autodesc RLE Video"),
        entry_a(b"AASC"),
        entry_e(b"AAS4", "Autodesc RLE Video 24bit"),

    entry_b(VLC_CODEC_INDEO2, "Indeo Video v2"),
        entry_a(b"IV20"),
        entry_e(b"RT21", "Indeo Video 2.1"),

    // Flash Screen Video
    entry_b(VLC_CODEC_FLASHSV, "Flash Screen Video"),
        entry_a(b"FSV1"),
    entry_b(VLC_CODEC_FLASHSV2, "Flash Screen Video 2"),
        entry_a(b"FSV2"),

    entry_b(VLC_CODEC_KMVC, "Karl Morton's Video Codec (Worms)"),
        entry_a(b"KMVC"),

    entry_b(VLC_CODEC_NUV, "Nuppel Video"),
        entry_a(b"RJPG"),
        entry_a(b"NUV1"),

    // CODEC_ID_SMACKVIDEO
    entry_b(VLC_CODEC_SMACKVIDEO, "Smacker Video"),
        entry_a(b"SMK2"),
        entry_a(b"SMK4"),

    // Chinese AVS - Untested
    entry_b(VLC_CODEC_CAVS, "Chinese AVS"),
        entry_a(b"CAVS"),
        entry_a(b"AVs2"),
        entry_a(b"avs2"),

    entry_b(VLC_CODEC_CAVS2, "AVS2-P2 video (IEEE 1857.4)"),
        entry_a(b"AVS2"),

    entry_b(VLC_CODEC_CAVS3, "AVS3-P2 video (IEEE 1857.10)"),

    entry_b(VLC_CODEC_AMV, "AMV"),

    entry_b(VLC_CODEC_BINKVIDEO, "Bink Video"),

    entry_b(VLC_CODEC_BINKAUDIO_DCT, "Bink Audio (DCT)"),

    entry_b(VLC_CODEC_BINKAUDIO_RDFT, "Bink Audio (RDFT)"),

    entry_b(VLC_CODEC_DNXHD, "DNxHD"),
        entry_a(b"AVdn"),
        entry_e(b"AVdh", "DNxHR"),
    entry_b(VLC_CODEC_8BPS, "8BPS"),
        entry_a(b"8BPS"),
    entry_b(VLC_CODEC_MIMIC, "Mimic"),
        entry_a(b"ML2O"),

    entry_b(VLC_CODEC_CDG, "CD-G Video"),
        entry_a(b"CDG "),

    entry_b(VLC_CODEC_FRWU, "Forward Uncompressed"),
        entry_a(b"FRWU"),

    entry_b(VLC_CODEC_INDEO4, "Indeo Video v4"),
        entry_a(b"IV41"),
        entry_a(b"iv41"),

    entry_b(VLC_CODEC_INDEO5, "Indeo Video v5"),
        entry_a(b"IV50"),
        entry_a(b"iv50"),

    entry_b(VLC_CODEC_PRORES, "Apple ProRes"),
        entry_e(b"apcn", "Apple ProRes 422 Standard"),
        entry_e(b"apch", "Apple ProRes 422 HQ"),
        entry_e(b"apcs", "Apple ProRes 422 LT"),
        entry_e(b"apco", "Apple ProRes 422 Proxy"),
        entry_e(b"ap4c", "Apple ProRes 4444"),
        entry_e(b"ap4h", "Apple ProRes 4444"),
        entry_e(b"ap4x", "Apple ProRes 4444 XQ"),

    entry_b(VLC_CODEC_ICOD, "Apple Intermediate Codec"),
        entry_a(b"icod"),

    entry_b(VLC_CODEC_G2M2, "GoTo Meeting Codec 2"),
        entry_a(b"G2M2"),

    entry_b(VLC_CODEC_G2M3, "GoTo Meeting Codec 3"),
        entry_a(b"G2M3"),

    entry_b(VLC_CODEC_G2M4, "GoTo Meeting Codec 4"),
        entry_a(b"G2M4"),
        entry_a(b"G2M5"),

    entry_b(VLC_CODEC_FIC, "Mirillis FIC video"),
        entry_a(b"FICV"),

    entry_b(VLC_CODEC_TDSC, "TDSC"),

    entry_b(VLC_CODEC_HQX, "Canopus HQX"),

    entry_b(VLC_CODEC_HQ_HQA, "Canopus HQ"),

    entry_b(VLC_CODEC_HAP, "Vidvox Hap"),
        entry_a(b"Hap1"),
        entry_e(b"Hap5", "Vidvox Hap Alpha"),
        entry_e(b"HapY", "Vidvox Hap Q"),
        entry_e(b"HapA", "Vidvox Hap Alpha-Only"),
        entry_e(b"HapM", "Vidvox Hap Q Alpha"),

    entry_b(VLC_CODEC_DXV, "Resolume DXV"),
        entry_a(b"DXDI"),
        entry_e(b"DXD3", "Resolume DXV version 3"),

    entry_b(VLC_CODEC_YV12, "Planar 4:2:0 YVU"),
        entry_a(b"YV12"),
        entry_a(b"yv12"),
    entry_b(VLC_CODEC_I410, "Planar 4:1:0 YUV"),
        entry_a(b"I410"),
    entry_b(VLC_CODEC_I411, "Planar 4:1:1 YUV"),
        entry_a(b"I411"),
        entry_a(b"Y41B"),
    entry_b(VLC_CODEC_I420, "Planar 4:2:0 YUV"),
        entry_a(b"I420"),
        entry_a(b"IYUV"),
    entry_b(VLC_CODEC_I422, "Planar 4:2:2 YUV"),
        entry_a(b"I422"),
        entry_a(b"Y42B"),
    entry_b(VLC_CODEC_I440, "Planar 4:4:0 YUV"),
        entry_a(b"I440"),
    entry_b(VLC_CODEC_I444, "Planar 4:4:4 YUV"),
        entry_a(b"I444"),

    entry_b(VLC_CODEC_YUVP, "Palettized YUV with palette element Y:U:V:A"),
        entry_a(b"YUVP"),

    entry_b(VLC_CODEC_YUVA, "Planar YUV 4:4:4 Y:U:V:A"),
        entry_a(b"YUVA"),
    entry_b(VLC_CODEC_YUV420A, "Planar YUV 4:2:0 Y:U:V:A"),
        entry_a(b"I40A"),
    entry_b(VLC_CODEC_YUV422A, "Planar YUV 4:2:2 Y:U:V:A"),
        entry_a(b"I42A"),
    entry_b(VLC_CODEC_YUVA_444_10L, "Planar YUV 4:4:4 Y:U:V:A 10bits LE"),
    entry_b(VLC_CODEC_YUVA_444_10B, "Planar YUV 4:4:4 Y:U:V:A 10bits BE"),
    entry_b(VLC_CODEC_YUVA_444_12L, "Planar YUV 4:4:4 Y:U:V:A 12bits LE"),
    entry_b(VLC_CODEC_YUVA_444_12B, "Planar YUV 4:4:4 Y:U:V:A 12bits BE"),

    entry_b(VLC_CODEC_RGBP, "Palettized RGB with palette element R:G:B:A"),
        entry_a(b"RGBP"),

    entry_b(VLC_CODEC_RGB233, "8 bits RGB 2:3:3"),
        entry_a(b"RGB8"),
    entry_b(VLC_CODEC_RGB332, "8 bits RGB 3:3:2"),
        entry_a(b"R332"),
    entry_b(VLC_CODEC_BGR233, "8 bits BGR 2:3:3"),
        entry_a(b"B233"),
    entry_b(VLC_CODEC_RGBA, "32 bits RGBA"),
        entry_a(b"RGBA"),
    entry_b(VLC_CODEC_ARGB, "32 bits ARGB"),
        entry_a(b"ARGB"),
        entry_a(b"AV32"),
    entry_b(VLC_CODEC_BGRA, "32 bits BGRA"),
        entry_a(b"BGRA"),
    entry_b(VLC_CODEC_ABGR, "32 bits ABGR"),
    entry_b(VLC_CODEC_RGBA10LE, "32 bits RGB 10bits A 2bits LE"),
        entry_a(b"RGA0"),
    entry_b(VLC_CODEC_RGBA64, "64 bits RGBA"),
        entry_a(b"RGA4"),
    entry_b(VLC_CODEC_XRGB, "32 bits xRGB"),
        entry_a(b"RV32"),
    entry_b(VLC_CODEC_RGBX, "32 bits RGBx"),
        entry_a(b"RGBX"),
    entry_b(VLC_CODEC_XBGR, "32 bits xBGR"),
        entry_a(b"XBGR"),
    entry_b(VLC_CODEC_BGRX, "32 bits BGRx"),
        entry_a(b"BGRX"),
    entry_b(VLC_CODEC_RGB24, "24 bits RGB"),
        entry_a(b"RV24"),
    entry_b(VLC_CODEC_BGR24, "24 bits BGR"),
        entry_a(b"BGR3"),
    entry_b(VLC_CODEC_RGB565LE, "16 bits R5G6G5 LE"),
        entry_a(b"RV16"),
    entry_b(VLC_CODEC_RGB565BE, "16 bits R5G6G5 BE"),
        entry_a(b"RB16"),
    entry_b(VLC_CODEC_BGR565LE, "16 bits B5G6R5 LE"),
        entry_a(b"BL16"),
    entry_b(VLC_CODEC_BGR565BE, "16 bits B5G6R5 BE"),
        entry_a(b"BB16"),
    entry_b(VLC_CODEC_RGB555LE, "15 bits R5G5G5 LE"),
        entry_a(b"RV15"),
    entry_b(VLC_CODEC_RGB555BE, "15 bits R5G5G5 BE"),
        entry_a(b"RB15"),
    entry_b(VLC_CODEC_BGR555LE, "15 bits B5G5R5 LE"),
        entry_a(b"BL15"),
    // Note: upstream `fourcc_list.h` line 853 literally specifies `VLC_CODEC_BGR555LE` here.
    entry_b(VLC_CODEC_BGR555LE, "15 bits B5G5R5 BE"),
        entry_a(b"BB15"),

    entry_b(VLC_CODEC_GREY, "8 bits greyscale"),
        entry_a(b"GREY"),
        entry_a(b"Y800"),
        entry_a(b"Y8  "),

    entry_b(VLC_CODEC_GREY_10L, "10 bits greyscale LE"),
        entry_a(b"G0FL"),

    entry_b(VLC_CODEC_GREY_10B, "10 bits greyscale BE"),
        entry_a(b"G0FB"),

    entry_b(VLC_CODEC_GREY_12L, "12 bits greyscale LE"),
        entry_a(b"G2FL"),

    entry_b(VLC_CODEC_GREY_12B, "12 bits greyscale BE"),
        entry_a(b"G2FB"),

    entry_b(VLC_CODEC_GREY_16L, "16 bits greyscale LE"),
        entry_a(b"GRFL"),

    entry_b(VLC_CODEC_GREY_16B, "16 bits greyscale BE"),
        entry_a(b"GRFB"),

    entry_b(VLC_CODEC_UYVY, "Packed YUV 4:2:2, U:Y:V:Y"),
        entry_a(b"UYVY"),
        entry_a(b"UYNV"),
        entry_a(b"UYNY"),
        entry_a(b"Y422"),
        entry_a(b"HDYC"),
        entry_a(b"AVUI"),
        entry_a(b"uyv1"),
        entry_a(b"2vuy"),
        entry_a(b"2Vuy"),
        entry_a(b"2Vu1"),
    entry_b(VLC_CODEC_VYUY, "Packed YUV 4:2:2, V:Y:U:Y"),
        entry_a(b"VYUY"),
    entry_b(VLC_CODEC_YUYV, "Packed YUV 4:2:2, Y:U:Y:V"),
        entry_a(b"YUY2"),
        entry_a(b"YUYV"),
        entry_a(b"YUNV"),
        entry_a(b"V422"),

    entry_b(VLC_CODEC_YUV2, "Packed YUV 4:2:2, Y:U:Y:V signed"),
        entry_a(b"yuv2"),
        entry_a(b"yuvu"),

    entry_b(VLC_CODEC_YVYU, "Packed YUV 4:2:2, Y:V:Y:U"),
        entry_a(b"YVYU"),

    entry_b(VLC_CODEC_Y211, "Packed YUV 2:1:1, Y:U:Y:V "),
        entry_a(b"Y211"),
    entry_b(VLC_CODEC_CYUV, "Creative Packed YUV 4:2:2, U:Y:V:Y, reverted"),
        entry_a(b"cyuv"),
        entry_a(b"CYUV"),

    entry_b(VLC_CODEC_V210, "10-bit 4:2:2 Component YCbCr"),
        entry_a(b"v210"),

    entry_b(VLC_CODEC_Y210, "Packed 10-bit YUV 4:2:2"),
        entry_a(b"Y210"),
    entry_b(VLC_CODEC_Y212, "Packed 12-bit YUV 4:2:2"),
        entry_a(b"Y212"),
    entry_b(VLC_CODEC_VUYA, "Packed YUV 4:4:4, V:U:Y:A"),
        entry_a(b"VUYA"),
    entry_b(VLC_CODEC_VUYX, "Packed YUV 4:4:4, V:U:Y:X"),
        entry_a(b"VUYX"),
    entry_b(VLC_CODEC_Y410, "Packed 10-bit YUV 4:4:4"),
        entry_a(b"Y410"),
    entry_b(VLC_CODEC_Y412, "Packed 12-bit YUV 4:4:4"),
        entry_a(b"Y412"),

    entry_b(VLC_CODEC_NV12, "Biplanar 4:2:0 Y/UV"),
        entry_a(b"NV12"),
    entry_b(VLC_CODEC_NV21, "Biplanar 4:2:0 Y/VU"),
        entry_a(b"NV21"),
    entry_b(VLC_CODEC_P010, "Biplanar 4:2:0 Y/VU 10-bit LE"),
        entry_a(b"P010"),
    entry_b(VLC_CODEC_P012, "Biplanar 4:2:0 Y/VU 12-bit LE"),
        entry_a(b"P012"),
    entry_b(VLC_CODEC_P016, "Biplanar 4:2:0 Y/VU 16-bit LE"),
        entry_a(b"P016"),
    entry_b(VLC_CODEC_NV16, "Biplanar 4:2:2 Y/UV"),
        entry_a(b"NV16"),
    entry_b(VLC_CODEC_NV61, "Biplanar 4:2:2 Y/VU"),
        entry_a(b"NV61"),
    entry_b(VLC_CODEC_P210, "Biplanar 4:2:2 Y/UV 10-bit LE"),
        entry_a(b"P210"),
    entry_b(VLC_CODEC_NV24, "Biplanar 4:4:4 Y/UV"),
        entry_a(b"NV24"),
    entry_b(VLC_CODEC_NV42, "Biplanar 4:4:4 Y/VU"),
        entry_a(b"NV42"),
    entry_b(VLC_CODEC_P410, "Biplanar 4:4:4 Y/UV 10-bit LE"),
        entry_a(b"P410"),

    entry_b(VLC_CODEC_I420_9L, "Planar 4:2:0 YUV 9-bit LE"),
        entry_a(b"I09L"),
    entry_b(VLC_CODEC_I420_9B, "Planar 4:2:0 YUV 9-bit BE"),
        entry_a(b"I09B"),
    entry_b(VLC_CODEC_I422_9L, "Planar 4:2:2 YUV 9-bit LE"),
        entry_a(b"I29L"),
    entry_b(VLC_CODEC_I422_9B, "Planar 4:2:2 YUV 9-bit BE"),
        entry_a(b"I29B"),
    entry_b(VLC_CODEC_I444_9L, "Planar 4:4:4 YUV 9-bit LE"),
        entry_a(b"I49L"),
    entry_b(VLC_CODEC_I444_9B, "Planar 4:4:4 YUV 9-bit BE"),
        entry_a(b"I49B"),

    entry_b(VLC_CODEC_I420_10L, "Planar 4:2:0 YUV 10-bit LE"),
        entry_a(b"I0AL"),
    entry_b(VLC_CODEC_I420_10B, "Planar 4:2:0 YUV 10-bit BE"),
        entry_a(b"I0AB"),
    entry_b(VLC_CODEC_I422_10L, "Planar 4:2:2 YUV 10-bit LE"),
        entry_a(b"I2AL"),
    entry_b(VLC_CODEC_I422_10B, "Planar 4:2:2 YUV 10-bit BE"),
        entry_a(b"I2AB"),
    entry_b(VLC_CODEC_I444_10L, "Planar 4:4:4 YUV 10-bit LE"),
        entry_a(b"I4AL"),
    entry_b(VLC_CODEC_I444_10B, "Planar 4:4:4 YUV 10-bit BE"),
        entry_a(b"I4AB"),

    entry_b(VLC_CODEC_I420_12L, "Planar 4:2:0 YUV 12-bit LE"),
        entry_a(b"I0CL"),
    entry_b(VLC_CODEC_I420_12B, "Planar 4:2:0 YUV 12-bit BE"),
        entry_a(b"I0CB"),
    entry_b(VLC_CODEC_I422_12L, "Planar 4:2:2 YUV 12-bit LE"),
        entry_a(b"I2CL"),
    entry_b(VLC_CODEC_I422_12B, "Planar 4:2:2 YUV 12-bit BE"),
        entry_a(b"I2CB"),
    entry_b(VLC_CODEC_I444_12L, "Planar 4:4:4 YUV 12-bit LE"),
        entry_a(b"I4CL"),
    entry_b(VLC_CODEC_I444_12B, "Planar 4:4:4 YUV 12-bit BE"),
        entry_a(b"I4CB"),

    entry_b(VLC_CODEC_I420_16L, "Planar 4:2:0 YUV 16-bit LE"),
        entry_a(b"I0FL"),
    entry_b(VLC_CODEC_I420_16B, "Planar 4:2:0 YUV 16-bit BE"),
        entry_a(b"I0FB"),
    entry_b(VLC_CODEC_I444_16L, "Planar 4:4:4 YUV 16-bit LE"),
        entry_a(b"I4FL"),
    entry_b(VLC_CODEC_I444_16B, "Planar 4:4:4 YUV 16-bit BE"),
        entry_a(b"I4FB"),

    // XYZ color space
    entry_b(VLC_CODEC_XYZ_12L, "Packed XYZ 12-bit LE"),

    entry_b(VLC_CODEC_XYZ_12B, "Packed XYZ 12-bit BE"),
        entry_a(b"XY12"),

    // Videogames Codecs

    // Interplay MVE
    entry_b(VLC_CODEC_INTERPLAY, "Interplay MVE Video"),
        entry_a(b"imve"),
        entry_a(b"INPV"),

    // Id Quake II CIN
    entry_b(VLC_CODEC_IDCIN, "Id Quake II CIN Video"),
        entry_a(b"IDCI"),

    // 4X Technologies
    entry_b(VLC_CODEC_4XM, "4X Technologies Video"),
        entry_a(b"4XMV"),
        entry_a(b"4xmv"),

    // Id RoQ
    entry_b(VLC_CODEC_ROQ, "Id RoQ Video"),
        entry_a(b"RoQv"),

    // Sony Playstation MDEC
    entry_b(VLC_CODEC_MDEC, "PSX MDEC Video"),
        entry_a(b"MDEC"),

    // Sierra VMD
    entry_b(VLC_CODEC_VMDVIDEO, "Sierra VMD Video"),
        entry_a(b"VMDV"),
        entry_a(b"vmdv"),

    entry_b(VLC_CODEC_DIRAC, "Dirac"),
        entry_a(b"drac"),

    // Image
    entry_b(VLC_CODEC_PNG, "PNG Image"),
        entry_a(b"png "),

    entry_b(VLC_CODEC_PPM, "PPM Image"),
        entry_a(b"ppm "),

    entry_b(VLC_CODEC_PGM, "PGM Image"),
        entry_a(b"pgm "),

    entry_b(VLC_CODEC_PGMYUV, "PGM YUV Image"),
        entry_a(b"pgmy"),

    entry_b(VLC_CODEC_PAM, "PAM Image"),
        entry_a(b"pam "),

    entry_b(VLC_CODEC_JPEGLS, "JPEG-LS"),
        entry_a(b"MJLS"),

    entry_b(VLC_CODEC_JPEG, "JPEG"),
        entry_a(b"jpeg"),
        entry_a(b"JPEG"),

    entry_b(VLC_CODEC_BPG, "BPG Image"),
        entry_a(b"BPG "),

    entry_b(VLC_CODEC_BMP, "BMP Image"),
        entry_a(b"bmp "),

    entry_b(VLC_CODEC_FARBFELD, "Farbfeld Image"),
        entry_a(b"farb"),

    entry_b(VLC_CODEC_TIFF, "TIFF Image"),
        entry_a(b"tiff"),

    entry_b(VLC_CODEC_GIF, "GIF Image"),
        entry_a(b"gif "),

    entry_b(VLC_CODEC_TARGA, "Truevision Targa Image"),
        entry_a(b"tga "),
        entry_a(b"mtga"),
        entry_a(b"MTGA"),

    entry_b(VLC_CODEC_SGI, "SGI Image"),
        entry_a(b"sgi "),

    entry_b(VLC_CODEC_SVG, "SVG Scalable Vector Graphics Image"),
        entry_a(b"svg "),

    entry_b(VLC_CODEC_PNM, "Portable Anymap Image"),
        entry_a(b"pnm "),

    entry_b(VLC_CODEC_PCX, "Personal Computer Exchange Image"),
        entry_a(b"pcx "),

    entry_b(VLC_CODEC_XWD, "X Window system raster image"),

    entry_b(VLC_CODEC_JPEG2000, "JPEG 2000 Image"),
        entry_a(b"JP2K"),
        entry_a(b"mjp2"),
        entry_a(b"MJP2"),
        entry_a(b"MJ2C"),
        entry_a(b"LJ2C"),
        entry_a(b"LJ2K"),

    entry_b(VLC_CODEC_WEBP, "WebP Image"),
        entry_a(b"WEBP"),

    entry_b(VLC_CODEC_LAGARITH, "Lagarith Lossless"),
        entry_a(b"LAGS"),

    entry_b(VLC_CODEC_MXPEG, "Mxpeg"),
        entry_a(b"MXPG"),

    entry_b(VLC_CODEC_CDXL, "Commodore CDXL video format"),
        entry_a(b"CDXL"),

    entry_b(VLC_CODEC_BMVVIDEO, "Discworld II BMV video"),
        entry_a(b"BMVV"),

    entry_b(VLC_CODEC_UTVIDEO, "Ut Video"),
        entry_a(b"ULRA"),
        entry_a(b"ULRG"),
        entry_a(b"ULY0"),
        entry_a(b"ULY2"),
        entry_a(b"ULY4"),
        entry_a(b"ULH0"),
        entry_a(b"ULH2"),
        entry_a(b"ULH4"),
        entry_a(b"UQY2"),
        entry_a(b"UQRA"),
        entry_a(b"UQRG"),

    entry_b(VLC_CODEC_VBLE, "VBLE Lossless"),
        entry_a(b"VBLE"),

    entry_b(VLC_CODEC_DXTORY, "Dxtory capture format"),
        entry_a(b"xtor"),

    entry_b(VLC_CODEC_MSS1, "Windows Media Video 7 Screen"),
        entry_a(b"MSS1"),
        entry_a(b"mss1"),

    entry_b(VLC_CODEC_MSS2, "Windows Media Video 9 Screen"),
        entry_a(b"MSS2"),
        entry_a(b"mss2"),

    entry_b(VLC_CODEC_MSA1, "Microsoft Application Screen Decoder 1"),
        entry_a(b"MSA1"),

    entry_b(VLC_CODEC_TSC2, "TechSmith Screen Codec 2"),
        entry_a(b"tsc2"),

    entry_b(VLC_CODEC_MTS2, "Microsoft Expression Encoder Screen"),
        entry_a(b"MTS2"),

    entry_b(VLC_CODEC_XAN_WC4, "Wing Commander IV Xan video"),
        entry_a(b"Xxan"),

    entry_b(VLC_CODEC_LCL_MSZH, "Loss-Less Codec Library AVImszh"),
        entry_a(b"MSZH"),

    entry_b(VLC_CODEC_LCL_ZLIB, "Loss-Less Codec Library AVIzlib"),
        entry_a(b"ZLIB"),

    entry_b(VLC_CODEC_THP, "GameCube THP video"),

    entry_b(VLC_CODEC_TXD, "RenderWare TXD"),

    entry_b(VLC_CODEC_ESCAPE124, "Escape 124 video"),

    entry_b(VLC_CODEC_KGV1, "Kega Game Video (KGV1)"),
        entry_a(b"KGV1"),

    entry_b(VLC_CODEC_CLLC, "Canopus Lossless"),
        entry_a(b"CLLC"),

    entry_b(VLC_CODEC_AURA, "Auravision Aura"),
        entry_a(b"AURA"),

    entry_b(VLC_CODEC_TMV, "8088flex TMV"),

    entry_b(VLC_CODEC_XAN_WC3, "Wing Commander III video"),

    entry_b(VLC_CODEC_WS_VQA, "Westwood Studios VQA"),

    entry_b(VLC_CODEC_MMVIDEO, "American Laser Games MM Video"),

    entry_b(VLC_CODEC_AVS, "Creature Shock AVS"),

    entry_b(VLC_CODEC_DSICINVIDEO, "Delphine CIN video"),

    entry_b(VLC_CODEC_TIERTEXSEQVIDEO, "Tiertex Limited SEQ video"),

    entry_b(VLC_CODEC_DXA, "Feeble Files/ScummVM DXA"),

    entry_b(VLC_CODEC_C93, "Interplay C93"),

    entry_b(VLC_CODEC_BETHSOFTVID, "Bethesda VID"),

    entry_b(VLC_CODEC_VB, "Beam Software VB"),

    entry_b(VLC_CODEC_RL2, "RL2 video"),

    entry_b(VLC_CODEC_BFI, "Brute Force & Ignorance (BFI) video"),

    entry_b(VLC_CODEC_CMV, "Electronic Arts CMV"),

    entry_b(VLC_CODEC_MOTIONPIXELS, "Sirius Publishing Motion Pixels"),

    entry_b(VLC_CODEC_TGV, "Electronic Arts TGV"),

    entry_b(VLC_CODEC_TGQ, "Electronic Arts TGQ"),

    entry_b(VLC_CODEC_TQI, "Electronic Arts TQI"),

    entry_b(VLC_CODEC_MAD, "Electronic Arts MAD"),

    entry_b(VLC_CODEC_ANM, "DeluxePaint animation"),

    entry_b(VLC_CODEC_YOP, "Psygnosis YOP"),

    entry_b(VLC_CODEC_JV, "Bitmap Brothers JV"),

    entry_b(VLC_CODEC_DFA, "Chronomaster DFA"),

    entry_b(VLC_CODEC_HNM4_VIDEO, "Cryo Interactive Entertainment HNM4"),

    entry_b(VLC_CODEC_CINEFORM, "CineForm"),

    entry_b(VLC_CODEC_SPEEDHQ, "NewTek SpeedHQ"),
        entry_a(b"SHQ0"),
        entry_a(b"SHQ1"),
        entry_a(b"SHQ2"),
        entry_a(b"SHQ3"),
        entry_a(b"SHQ4"),
        entry_a(b"SHQ5"),
        entry_a(b"SHQ7"),
        entry_a(b"SHQ9"),

    entry_b(VLC_CODEC_PIXLET, "Apple Pixlet"),
        entry_a(b"pxlt"),

    entry_b(VLC_CODEC_MAGICYUV, "MagicYUV lossless"),
        entry_a(b"M8RG"),
        entry_a(b"M8RA"),
        entry_a(b"M8G0"),
        entry_a(b"M8Y0"),
        entry_a(b"M8Y2"),
        entry_a(b"M8Y4"),
        entry_a(b"M8YA"),

    entry_b(VLC_CODEC_IMM4, "Infinity IMM4"),
        entry_a(b"IMM4"),

    entry_b(VLC_CODEC_IMM5, "Infinity IMM5"),
        entry_a(b"IMM5"),

    entry_b(VLC_CODEC_VDPAU_VIDEO, "VDPAU video"),

    entry_b(VLC_CODEC_VDPAU_OUTPUT, "VDPAU output"),

    entry_b(VLC_CODEC_VAAPI_420, "4:2:0 VAAPI opaque"),
        entry_a(b"VAOP"),

    entry_b(VLC_CODEC_VAAPI_420_10BPP, "4:2:0 10bits VAAPI opaque"),
        entry_a(b"VAO0"),

    entry_b(VLC_CODEC_VAAPI_420_12BPP, "4:2:0 12bits VAAPI opaque"),
        entry_a(b"VAO2"),

    entry_b(VLC_CODEC_VAAPI_422_10BPP, "4:2:2 10bits VAAPI opaque"),
        entry_a(b"VA20"),

    entry_b(VLC_CODEC_VAAPI_422_12BPP, "4:2:2 12bits VAAPI opaque"),
        entry_a(b"VA22"),

    entry_b(VLC_CODEC_VAAPI_444, "4:4:4 8bits VAAPI opaque"),
        entry_a(b"VA4P"),

    entry_b(VLC_CODEC_VAAPI_444_10BPP, "4:4:4 10bits VAAPI opaque"),
        entry_a(b"VA40"),

    entry_b(VLC_CODEC_VAAPI_444_12BPP, "4:4:4 12bits VAAPI opaque"),
        entry_a(b"VA42"),

    entry_b(VLC_CODEC_ANDROID_OPAQUE, "Android opaque"),
        entry_a(b"ANOP"),

    entry_b(VLC_CODEC_MMAL_OPAQUE, "MMAL opaque"),
        entry_a(b"MMAL"),

    entry_b(VLC_CODEC_D3D9_OPAQUE, "4:2:0 D3D9 opaque"),
        entry_a(b"DXA9"),

    entry_b(VLC_CODEC_D3D9_OPAQUE_10B, "4:2:0 10bits D3D9 opaque"),
        entry_a(b"DXA0"),

    entry_b(VLC_CODEC_D3D11_OPAQUE, "4:2:0 D3D11 opaque"),
        entry_a(b"DX11"),

    entry_b(VLC_CODEC_D3D11_OPAQUE_10B, "4:2:0 10bits D3D11 opaque"),
        entry_a(b"DX10"),

    entry_b(VLC_CODEC_D3D11_OPAQUE_RGBA, "RGBA D3D11 opaque"),
        entry_a(b"DXRG"),

    entry_b(VLC_CODEC_D3D11_OPAQUE_BGRA, "BGRA D3D11 opaque"),
        entry_a(b"DAGR"),

    entry_b(VLC_CODEC_D3D11_OPAQUE_ALPHA, "4:2:0 D3D11 opaque with alpha"),
        entry_a(b"DA11"),

    entry_b(VLC_CODEC_NVDEC_OPAQUE, "4:2:0 NVDEC opaque"),
        entry_a(b"NVD8"),

    entry_b(VLC_CODEC_NVDEC_OPAQUE_10B, "4:2:0 10bits NVDEC opaque"),
        entry_a(b"NVD0"),

    entry_b(VLC_CODEC_NVDEC_OPAQUE_16B, "4:2:0 16bits NVDEC opaque"),
        entry_a(b"NVD6"),

    entry_b(VLC_CODEC_NVDEC_OPAQUE_444, "4:4:4 NVDEC opaque"),
        entry_a(b"NV48"),

    entry_b(VLC_CODEC_NVDEC_OPAQUE_444_16B, "4:4:4 16bits NVDEC opaque"),
        entry_a(b"NV46"),

    entry_b(VLC_CODEC_AGM, "AmuseGraphics Movie"),
        entry_a(b"AGM0"),
        entry_a(b"AGM1"),
        entry_a(b"AGM2"),
        entry_a(b"AGM3"),
        entry_a(b"AGM4"),
        entry_a(b"AGM5"),
        entry_a(b"AGM6"),
        entry_a(b"AGM7"),

    entry_b(VLC_CODEC_NOTCHLC, "NotchLC"),

    entry_b(VLC_CODEC_RTP_VIDEO_RAW, "RTP raw video"),

    entry_b(VLC_CODEC_APV, "Advanced Professional Video (APV)"),
];

/// Upstream `p_list_audio[]` from `src/misc/fourcc_list.h`.
pub const P_LIST_AUDIO: &[StaticEntry] = &[
    // Windows Media Audio 1
    entry_b(VLC_CODEC_WMA1, "Windows Media Audio 1"),
        entry_a(b"WMA1"),
        entry_a(b"wma1"),

    // Windows Media Audio 2
    entry_b(VLC_CODEC_WMA2, "Windows Media Audio 2"),
        entry_a(b"WMA2"),
        entry_a(b"wma2"),
        entry_a(b"wma "),

    // Windows Media Audio Professional
    entry_b(VLC_CODEC_WMAP, "Windows Media Audio Professional"),
        entry_a(b"WMAP"),
        entry_a(b"wmap"),

    // Windows Media Audio Lossless
    entry_b(VLC_CODEC_WMAL, "Windows Media Audio Lossless"),
        entry_a(b"WMAL"),
        entry_a(b"wmal"),

    // Windows Media Audio Speech
    entry_b(VLC_CODEC_WMAS, "Windows Media Audio Voice (Speech)"),
        entry_a(b"WMAS"),
        entry_a(b"wmas"),

    // DV Audio
    entry_b(VLC_CODEC_DVAUDIO, "DV Audio"),
        entry_a(b"dvau"),
        entry_a(b"vdva"),
        entry_a(b"dvca"),
        entry_a(b"RADV"),

    // MACE-3 Audio
    entry_b(VLC_CODEC_MACE3, "MACE-3 Audio"),
        entry_a(b"MAC3"),

    // MACE-6 Audio
    entry_b(VLC_CODEC_MACE6, "MACE-6 Audio"),
        entry_a(b"MAC6"),

    // MUSEPACK7 Audio
    entry_b(VLC_CODEC_MUSEPACK7, "MUSEPACK7 Audio"),
        entry_a(b"MPC "),

    // MUSEPACK8 Audio
    entry_b(VLC_CODEC_MUSEPACK8, "MUSEPACK8 Audio"),
        entry_a(b"MPCK"),
        entry_a(b"MPC8"),

    // RealAudio 1.0
    entry_b(VLC_CODEC_RA_144, "RealAudio 1.0"),
        entry_a(b"14_4"),
        entry_a(b"lpcJ"),

    // RealAudio 2.0
    entry_b(VLC_CODEC_RA_288, "RealAudio 2.0"),
        entry_a(b"28_8"),

    entry_b(VLC_CODEC_SIPR, "RealAudio Sipr"),
        entry_a(b"sipr"),

    // MPEG Audio layer 1/2
    entry_b(VLC_CODEC_MPGA, "MPEG Audio layer 1/2"),
        entry_a(b"mpga"),
        entry_a(b"mp2a"),
        entry_a(b".mp1"),
        entry_a(b".mp2"),
        entry_a(b"LAME"),
        entry_a(b"ms\x00\x50"),
        entry_a(b"ms\x00\x55"),

    // MPEG Audio layer 3
    entry_b(VLC_CODEC_MP3, "MPEG Audio layer 3"),
        entry_a(b"mp3 "),
        entry_a(b".mp3"),
        entry_a(b"MP3 "),

    // A52 Audio (aka AC3)
    entry_b(VLC_CODEC_A52, "Audio Coding 3 (AC-3)"),
        entry_a(b"a52 "),
        entry_a(b"a52b"),
        entry_a(b"ac-3"),
        entry_a(b"sac3"),
        entry_a(b"ms\x20\x00"),

    entry_b(VLC_CODEC_EAC3, "Enhanced Audio Coding 3 (E-AC-3)"),
        entry_a(b"ec-3"),

    entry_b(VLC_CODEC_AC4, "Audio Coding 4 (AC-4)"),

    // DTS Audio
    entry_b(VLC_CODEC_DTS, "DTS Audio"),
        entry_a(b"dts "),
        entry_a(b"DTS "),
        entry_a(b"dtsb"),
        entry_a(b"dtsc"),
        entry_e(b"dtse", "DTS Express"),
        entry_e(b"dtsh", "DTS-HD High Resolution Audio"),
        entry_e(b"dtsl", "DTS-HD Lossless"),
        entry_a(b"ms\x20\x01"),

    // AAC audio
    entry_b(VLC_CODEC_MP4A, "MPEG AAC Audio"),
        entry_a(b"mp4a"),
        entry_a(b"aac "),
        entry_a(b"AACL"),
        entry_a(b"AACH"),
        entry_a(b"AACP"), // smooth streaming alias

    entry_b(VLC_CODEC_MPEGH, "MPEG-H Audio"),
        entry_a(b"mha1"),
        entry_a(b"mha2"),
        entry_a(b"mhm1"),
        entry_a(b"mhm2"),

    // ALS audio
    entry_b(VLC_CODEC_ALS, "MPEG-4 Audio Lossless (ALS)"),
        entry_a(b"als "),

    // 4X Technologies
    entry_b(VLC_CODEC_ADPCM_4XM, "4X Technologies Audio"),
        entry_a(b"4xma"),

    // EA ADPCM
    entry_b(VLC_CODEC_ADPCM_EA, "EA ADPCM Audio"),
        entry_a(b"ADEA"),

    // Interplay DPCM
    entry_b(VLC_CODEC_INTERPLAY_DPCM, "Interplay DPCM Audio"),
        entry_a(b"idpc"),

    // Id RoQ
    entry_b(VLC_CODEC_ROQ_DPCM, "Id RoQ DPCM Audio"),
        entry_a(b"RoQa"),

    // DCIN Audio
    entry_b(VLC_CODEC_DSICINAUDIO, "Delphine CIN Audio"),
        entry_a(b"DCIA"),

    // Sony Playstation XA ADPCM
    entry_b(VLC_CODEC_ADPCM_XA, "PSX XA ADPCM Audio"),
        entry_a(b"xa  "),

    // ADX ADPCM
    entry_b(VLC_CODEC_ADPCM_ADX, "ADX ADPCM Audio"),
        entry_a(b"adx "),

    // Westwood ADPCM
    entry_b(VLC_CODEC_ADPCM_IMA_WS, "Westwood IMA ADPCM audio"),
        entry_a(b"AIWS"),

    // MS ADPCM
    entry_b(VLC_CODEC_ADPCM_MS, "MS ADPCM audio"),
        entry_a(b"ms\x00\x02"),

    // Sierra VMD
    entry_b(VLC_CODEC_VMDAUDIO, "Sierra VMD Audio"),
        entry_a(b"vmda"),

    // G.726 ADPCM
    entry_b(VLC_CODEC_ADPCM_G726, "G.726 ADPCM Audio"),
        entry_a(b"g726"),

    // G.726 ADPCM (little-endian)
    entry_b(VLC_CODEC_ADPCM_G726_LE, "G.726 ADPCM Audio (little-endian)"),
        entry_a(b"g72s"),

    // G.722 ADPCM
    entry_b(VLC_CODEC_ADPCM_G722, "G.722 ADPCM Audio"),
        entry_a(b"g722"),

    // Flash ADPCM
    entry_b(VLC_CODEC_ADPCM_SWF, "Flash ADPCM Audio"),
        entry_a(b"SWFa"),

    entry_b(VLC_CODEC_ADPCM_IMA_WAV, "IMA WAV ADPCM Audio"),
        entry_a(b"ms\x00\x11"),

    entry_b(VLC_CODEC_ADPCM_IMA_AMV, "IMA AMV ADPCM Audio"),
        entry_a(b"imav"),

    entry_b(VLC_CODEC_ADPCM_IMA_QT, "IMA QT ADPCM Audio"),
        entry_a(b"ima4"),

    entry_b(VLC_CODEC_ADPCM_YAMAHA, "Yamaha ADPCM Audio"),
        entry_a(b"ms\x00\x20"),

    entry_b(VLC_CODEC_ADPCM_DK3, "Duck DK3 ADPCM"),
        entry_a(b"ms\x00\x62"),

    entry_b(VLC_CODEC_ADPCM_DK4, "Duck DK4 ADPCM"),
        entry_a(b"ms\x00\x61"),

    entry_b(VLC_CODEC_ADPCM_THP, "GameCube THP ADPCM"),

    entry_b(VLC_CODEC_ADPCM_XA_EA, "EA-XA ADPCM"),
        entry_a(b"XAJ\x00"),

    // AMR
    entry_b(VLC_CODEC_AMR_NB, "AMR narrow band"),
        entry_a(b"samr"),

    entry_b(VLC_CODEC_AMR_WB, "AMR wide band"),
        entry_a(b"sawb"),

    // FLAC
    entry_b(VLC_CODEC_FLAC, "FLAC (Free Lossless Audio Codec)"),
        entry_a(b"flac"),

    // ALAC
    entry_b(VLC_CODEC_ALAC, "Apple Lossless Audio Codec"),
        entry_a(b"alac"),

    // QDM2
    entry_b(VLC_CODEC_QDM2, "QDM2 Audio"),
        entry_a(b"QDM2"),

    // QDMC
    entry_b(VLC_CODEC_QDMC, "QDMC Audio"),
        entry_a(b"QDMC"),

    // QOA
    entry_b(VLC_CODEC_QOA, "Quite OK Audio Format"),
        entry_a(b"qoaf"),

    // COOK
    entry_b(VLC_CODEC_COOK, "Cook Audio"),
        entry_a(b"cook"),

    // TTA: The Lossless True Audio
    entry_b(VLC_CODEC_TTA, "The Lossless True Audio"),
        entry_a(b"TTA1"),

    // Shorten
    entry_b(VLC_CODEC_SHORTEN, "Shorten Lossless Audio"),
        entry_a(b"shn "),
        entry_a(b"shrn"),

    entry_b(VLC_CODEC_WAVPACK, "WavPack"),
        entry_a(b"WVPK"),
        entry_a(b"wvpk"),

    entry_b(VLC_CODEC_GSM, "GSM Audio"),
        entry_a(b"gsm "),

    entry_b(VLC_CODEC_GSM_MS, "Microsoft GSM Audio"),
        entry_a(b"agsm"),

    entry_b(VLC_CODEC_ATRAC1, "atrac 1"),
        entry_a(b"atr1"),

    entry_b(VLC_CODEC_ATRAC3, "atrac 3"),
        entry_a(b"atrc"),
        entry_a(b"\x70\x02\x00\x00"),

    entry_b(VLC_CODEC_ATRAC3P, "atrac 3+"),
        entry_a(b"atrp"),

    entry_b(VLC_CODEC_ATRAC3AL, "atrac 3 advanced lossless"),
        entry_a(b"atrl"),

    entry_b(VLC_CODEC_ATRAC3PAL, "atrac 3+ advanced lossless"),
        entry_a(b"atpl"),

    entry_b(VLC_CODEC_ATRAC9, "atrac 9"),
        entry_a(b"atr9"),

    entry_b(VLC_CODEC_IMC, "IMC"),
        entry_a(b"\x01\x04\x00\x00"),

    entry_b(VLC_CODEC_TRUESPEECH, "TrueSpeech"),
        entry_a(b"\x22\x00\x00\x00"),

    entry_b(VLC_CODEC_NELLYMOSER, "NellyMoser ASAO"),
        entry_a(b"NELL"),
        entry_a(b"nmos"),

    entry_b(VLC_CODEC_APE, "Monkey's Audio"),
        entry_a(b"APE "),

    entry_b(VLC_CODEC_MLP, "MLP/TrueHD Audio"),
        entry_a(b"mlp "),

    entry_b(VLC_CODEC_TRUEHD, "TrueHD Audio"),
        entry_a(b"trhd"),

    entry_b(VLC_CODEC_QCELP, "QCELP Audio"),
        entry_a(b"Qclp"),
        entry_a(b"Qclq"),
        entry_a(b"sqcp"),

    entry_b(VLC_CODEC_CODEC2, "Codec 2 Audio"),

    entry_b(VLC_CODEC_SPEEX, "Speex Audio"),
        entry_a(b"spx "),
        entry_a(b"spxr"),

    entry_b(VLC_CODEC_VORBIS, "Vorbis Audio"),
        entry_a(b"vorb"),
        entry_a(b"vor1"),

    entry_b(VLC_CODEC_OPUS, "Opus Audio"),
        entry_a(b"Opus"),
        entry_a(b"opus"),

    entry_b(VLC_CODEC_302M, "302M Audio"),
        entry_a(b"302m"),

    entry_b(VLC_CODEC_DVD_LPCM, "DVD LPCM Audio"),
        entry_a(b"lpcm"),

    entry_b(VLC_CODEC_DVDA_LPCM, "DVD-Audio LPCM Audio"),
        entry_a(b"apcm"),

    entry_b(VLC_CODEC_BD_LPCM, "BD LPCM Audio"),
        entry_a(b"bpcm"),

    entry_b(VLC_CODEC_SDDS, "SDDS Audio"),
        entry_a(b"sdds"),
        entry_a(b"sddb"),

    entry_b(VLC_CODEC_MIDI, "MIDI Audio"),
        entry_a(b"MIDI"),

    entry_b(VLC_CODEC_RALF, "RealAudio Lossless"),
        entry_a(b"LSD:"),

    // G.723.1
    entry_b(VLC_CODEC_G723_1, "G.723.1 Audio"),
        entry_a(b"g72\x31"),

    // PCM
    entry_b(VLC_CODEC_S8, "PCM S8"),
        entry_a(b"s8  "),

    entry_b(VLC_CODEC_U8, "PCM U8"),
        entry_a(b"u8  "),

    entry_b(VLC_CODEC_S16L, "PCM S16 LE"),
        entry_a(b"s16l"),

    entry_b(VLC_CODEC_S16L_PLANAR, "PCM S16 LE planar"),

    entry_b(VLC_CODEC_S16B, "PCM S16 BE"),
        entry_a(b"s16b"),

    entry_b(VLC_CODEC_U16L, "PCM U16 LE"),
        entry_a(b"u16l"),

    entry_b(VLC_CODEC_U16B, "PCM U16 BE"),
        entry_a(b"u16b"),

    entry_b(VLC_CODEC_S20B, "PCM S20 BE"),

    entry_b(VLC_CODEC_S24L, "PCM S24 LE"),
        entry_a(b"s24l"),
        entry_a(b"42ni"), // Quicktime

    entry_b(VLC_CODEC_S24B, "PCM S24 BE"),
        entry_a(b"s24b"),
        entry_a(b"in24"), // Quicktime

    entry_b(VLC_CODEC_U24L, "PCM U24 LE"),
        entry_a(b"u24l"),

    entry_b(VLC_CODEC_U24B, "PCM U24 BE"),
        entry_a(b"u24b"),

    entry_b(VLC_CODEC_S24L32, "PCM S24 in 32 LE"),

    entry_b(VLC_CODEC_S24B32, "PCM S24 in 32 BE"),

    entry_b(VLC_CODEC_S32L, "PCM S32 LE"),
        entry_a(b"s32l"),
        entry_a(b"23ni"), // Quicktime

    entry_b(VLC_CODEC_S32B, "PCM S32 BE"),
        entry_a(b"s32b"),
        entry_a(b"in32"), // Quicktime

    entry_b(VLC_CODEC_U32L, "PCM U32 LE"),
        entry_a(b"u32l"),

    entry_b(VLC_CODEC_U32B, "PCM U32 BE"),
        entry_a(b"u32b"),

    entry_b(VLC_CODEC_ALAW, "PCM ALAW"),
        entry_a(b"alaw"),

    entry_b(VLC_CODEC_MULAW, "PCM MU-LAW"),
        entry_a(b"mlaw"),
        entry_a(b"ulaw"),

    entry_b(VLC_CODEC_DAT12, "12 bits DAT audio"),

    entry_b(VLC_CODEC_S24DAUD, "PCM DAUD"),
        entry_a(b"daud"),

    entry_b(VLC_CODEC_F32L, "32 bits float LE"),
        entry_a(b"f32l"),
        entry_a(b"fl32"),

    entry_b(VLC_CODEC_F32B, "32 bits float BE"),
        entry_a(b"f32b"),

    entry_b(VLC_CODEC_F64L, "64 bits float LE"),
        entry_a(b"f64l"),

    entry_b(VLC_CODEC_F64B, "64 bits float BE"),
        entry_a(b"f64b"),

    entry_b(VLC_CODEC_TWINVQ, "TwinVQ"),
        entry_a(b"TWIN"),

    entry_b(VLC_CODEC_BMVAUDIO, "Discworld II BMV audio"),
        entry_a(b"BMVA"),

    entry_b(VLC_CODEC_ULEAD_DV_AUDIO_NTSC, "Ulead DV audio NTSC"),
        entry_a(b"ms\x02\x15"),
    entry_b(VLC_CODEC_ULEAD_DV_AUDIO_PAL, "Ulead DV audio PAL"),
        entry_a(b"ms\x02\x16"),

    entry_b(VLC_CODEC_INDEO_AUDIO, "Indeo Audio Coder"),
        entry_a(b"ms\x04\x02"),

    entry_b(VLC_CODEC_TAK, "TAK (Tom's lossless Audio Kompressor)"),

    entry_b(VLC_CODEC_SMACKAUDIO, "Smacker audio"),

    entry_b(VLC_CODEC_ADPCM_IMA_EA_SEAD, "ADPCM IMA Electronic Arts SEAD"),

    entry_b(VLC_CODEC_ADPCM_EA_R1, "ADPCM Electronic Arts R1"),

    entry_b(VLC_CODEC_ADPCM_EA_R3, "ADPCM Electronic Arts R3"),

    entry_b(VLC_CODEC_ADPCM_IMA_APC, "ADPCM APC"),

    entry_b(VLC_CODEC_DSD_LSBF, "DSD (Direct Stream Digital) LSB first"),

    entry_b(VLC_CODEC_DSD_MSBF, "DSD (Direct Stream Digital) MSB first"),

    entry_b(VLC_CODEC_DSD_LSBF_PLANAR, "DSD (Direct Stream Digital) LSB first, planar"),

    entry_b(VLC_CODEC_DSD_MSBF_PLANAR, "DSD (Direct Stream Digital) MSB first, planar"),

    entry_b(VLC_CODEC_DFPWM, "DFPWM1a audio"),
];

/// Upstream `p_list_spu[]` from `src/misc/fourcc_list.h`.
pub const P_LIST_SPU: &[StaticEntry] = &[
    entry_b(VLC_CODEC_SPU, "DVD Subtitles"),
        entry_a(b"spu "),
        entry_a(b"spub"),

    entry_b(VLC_CODEC_DVBS, "DVB Subtitles"),
        entry_a(b"dvbs"),

    entry_b(VLC_CODEC_SUBT, "Text subtitles with various tags"),
        entry_a(b"subt"),

    entry_b(VLC_CODEC_XSUB, "DivX XSUB subtitles"),
        entry_a(b"XSUB"),
        entry_a(b"xsub"),
        entry_a(b"DXSB"),
        entry_a(b"DXSA"),

    entry_b(VLC_CODEC_SSA, "SubStation Alpha subtitles"),
        entry_a(b"ssa "),

    entry_b(VLC_CODEC_TEXT, "Plain text subtitles"),
        entry_a(b"TEXT"),

    entry_b(VLC_CODEC_TELETEXT, "Teletext"),
        entry_a(b"telx"),

    entry_b(VLC_CODEC_KATE, "Kate subtitles"),
        entry_a(b"kate"),

    entry_b(VLC_CODEC_CMML, "CMML annotations/metadata"),
        entry_a(b"cmml"),

    entry_b(VLC_CODEC_ITU_T140, "ITU T.140 subtitles"),
        entry_a(b"t140"),

    entry_b(VLC_CODEC_USF, "USF subtitles"),
        entry_a(b"usf "),

    entry_b(VLC_CODEC_OGT, "OGT subtitles"),
        entry_a(b"ogt "),

    entry_b(VLC_CODEC_CVD, "CVD subtitles"),
        entry_a(b"cvd "),

    entry_b(VLC_CODEC_ARIB_A, "ARIB subtitles (A-profile)"),
        entry_a(b"arba"),

    entry_b(VLC_CODEC_ARIB_C, "ARIB subtitles (C-profile)"),
        entry_a(b"arbc"),

    entry_b(VLC_CODEC_BD_PG, "BD PGS subtitles"),
        entry_a(b"bdpg"),

    entry_b(VLC_CODEC_BD_TEXT, "BD Text subtitles"),
        entry_a(b"bdtx"),

    entry_b(VLC_CODEC_EBU_STL, "EBU STL subtitles"),
        entry_a(b"STL "),

    entry_b(VLC_CODEC_SCTE_27, "SCTE-27 subtitles"),
        entry_a(b"SC27"),

    entry_b(VLC_CODEC_CEA608, "EIA-608 subtitles"),
        entry_a(b"cc1 "), // acquisition devices
        entry_a(b"cc2 "),
        entry_a(b"cc3 "),
        entry_a(b"cc4 "),

    entry_b(VLC_CODEC_TTML, "TTML subtitles"),
        entry_a(b"ttml"),

    entry_b(VLC_CODEC_TTML_TS, "TTML subtitles (EN.303.560)"),

    entry_b(VLC_CODEC_WEBVTT, "WEBVTT subtitles"),
];

// ============================================================================
// Pure-Rust lookup and table generation helpers (mirroring `fourcc_gen.c` / `fourcc.c`)
// ============================================================================

/// Returns the static FourCC table for a given elementary stream category, if any.
pub const fn list_for_category(cat: EsCategory) -> Option<&'static [StaticEntry]> {
    match cat {
        EsCategory::Video => Some(P_LIST_VIDEO),
        EsCategory::Audio => Some(P_LIST_AUDIO),
        EsCategory::Spu => Some(P_LIST_SPU),
        EsCategory::Unknown | EsCategory::Data => None,
    }
}

/// Searches a single `StaticEntry` table for `fourcc`, returning `(canonical_fourcc, description)`.
///
/// Mirrors the `klass` inheritance and `E(...)` description override rules in `fourcc_gen.c`
/// and `Lookup()` in `fourcc.c`.
pub fn lookup_in_list(list: &[StaticEntry], fourcc: VlcFourcc) -> Option<(VlcFourcc, &'static str)> {
    let mut current_klass: Option<&StaticEntry> = None;

    for entry in list {
        if entry.klass {
            current_klass = Some(entry);
        }
        let Some(klass) = current_klass else {
            continue;
        };
        if entry.fourcc == fourcc {
            let desc = entry
                .description
                .or(klass.description)
                .unwrap_or("");
            return Some((klass.fourcc, desc));
        }
    }

    None
}

/// Looks up `(canonical_fourcc, description)` for `fourcc` within `cat`.
///
/// When `cat` is `EsCategory::Unknown` or `EsCategory::Data`, searches Video -> Audio -> SPU
/// in that exact order, matching `LookupCat()` in `fourcc.c`.
pub fn lookup_cat(cat: EsCategory, fourcc: VlcFourcc) -> Option<(VlcFourcc, &'static str)> {
    match list_for_category(cat) {
        Some(list) => lookup_in_list(list, fourcc),
        None => lookup_in_list(P_LIST_VIDEO, fourcc)
            .or_else(|| lookup_in_list(P_LIST_AUDIO, fourcc))
            .or_else(|| lookup_in_list(P_LIST_SPU, fourcc)),
    }
}

/// Returns the canonical `VlcFourcc` for `fourcc` in `cat`, or `fourcc` unchanged if unknown.
///
/// Mirrors `vlc_fourcc_GetCodec()`.
pub fn get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    lookup_cat(cat, fourcc).map_or(fourcc, |(canon, _)| canon)
}

/// Parses a 0..=4-byte string (space-padded to 4 bytes on the right) and resolves its canonical
/// `VlcFourcc` in `cat`, matching `vlc_fourcc_GetCodecFromString()`.
///
/// Returns `None` if `fourcc_str.len() > 4`.
pub fn get_codec_from_str(cat: EsCategory, fourcc_str: &str) -> Option<VlcFourcc> {
    let bytes = fourcc_str.as_bytes();
    if bytes.len() > 4 {
        return None;
    }
    let mut padded = [b' '; 4];
    padded[..bytes.len()].copy_from_slice(bytes);
    if bytes.is_empty() {
        padded[0] = 0;
    }
    Some(get_codec(cat, VlcFourcc::from_bytes(padded)))
}

/// Returns the human-readable description for `fourcc` in `cat`, or `""` if unknown.
///
/// Mirrors `vlc_fourcc_GetDescription()`.
pub fn get_description(cat: EsCategory, fourcc: VlcFourcc) -> &'static str {
    lookup_cat(cat, fourcc).map_or("", |(_, desc)| desc)
}

/// Materializes the sorted alias-to-canonical mapping table for a `StaticEntry` slice,
/// mirroring `process_list()` in `src/misc/fourcc_gen.c`.
///
/// Returns `Err` if an entry precedes any `B(...)` class entry or if an alias maps to
/// two distinct canonical FourCCs.
pub fn build_mappings(list: &[StaticEntry]) -> VlcResult<Vec<FourccMapping>> {
    #[derive(Copy, Clone)]
    struct Expanded {
        fourcc: [u8; 4],
        alias: [u8; 4],
    }

    let mut expanded = Vec::with_capacity(list.len());
    let mut klass: Option<VlcFourcc> = None;

    for entry in list {
        if entry.klass {
            klass = Some(entry.fourcc);
        }
        let Some(canon) = klass else {
            return Err(VlcError::InvalidArg(format!(
                "FourCC {} not mapped to a class",
                entry.fourcc
            )));
        };
        expanded.push(Expanded {
            fourcc: canon.to_bytes(),
            alias: entry.fourcc.to_bytes(),
        });
    }

    expanded.sort_by(|a, b| a.alias.cmp(&b.alias).then_with(|| a.fourcc.cmp(&b.fourcc)));

    for pair in expanded.windows(2) {
        if pair[0].alias == pair[1].alias && pair[0].fourcc != pair[1].fourcc {
            return Err(VlcError::InvalidArg(format!(
                "FourCC alias {:?} conflict between {:?} and {:?}",
                VlcFourcc::from_bytes(pair[0].alias),
                VlcFourcc::from_bytes(pair[0].fourcc),
                VlcFourcc::from_bytes(pair[1].fourcc),
            )));
        }
    }

    let mappings = expanded
        .into_iter()
        .filter(|e| e.fourcc != e.alias)
        .map(|e| FourccMapping {
            alias: VlcFourcc::from_bytes(e.alias),
            fourcc: VlcFourcc::from_bytes(e.fourcc),
        })
        .collect();

    Ok(mappings)
}

/// Materializes the sorted description table for a `StaticEntry` slice,
/// mirroring `desc_*[]` generation in `src/misc/fourcc_gen.c`.
pub fn build_descriptions(list: &[StaticEntry]) -> Vec<FourccDesc> {
    let mut out: Vec<FourccDesc> = list
        .iter()
        .filter_map(|entry| {
            entry.description.map(|desc| FourccDesc {
                fourcc: entry.fourcc,
                desc,
            })
        })
        .collect();

    out.sort_by(|a, b| a.fourcc.to_bytes().cmp(&b.fourcc.to_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_and_alias_lookup_across_categories() {
        // Video alias -> canonical + inherited description
        assert_eq!(
            get_codec(EsCategory::Video, VlcFourcc::from_bytes(*b"DIVX")),
            VLC_CODEC_MP4V
        );
        assert_eq!(
            get_description(EsCategory::Video, VlcFourcc::from_bytes(*b"DIVX")),
            "MPEG-4 Video"
        );

        // Video variant E(...) overrides description while resolving to canonical codec
        assert_eq!(
            get_codec(EsCategory::Video, VlcFourcc::from_bytes(*b"xvid")),
            VLC_CODEC_MP4V
        );
        assert_eq!(
            get_description(EsCategory::Video, VlcFourcc::from_bytes(*b"xvid")),
            "Xvid MPEG-4 Video"
        );

        // Audio and SPU lookups
        assert_eq!(
            get_codec(EsCategory::Audio, VlcFourcc::from_bytes(*b"ac-3")),
            VLC_CODEC_A52
        );
        assert_eq!(
            get_description(EsCategory::Audio, VlcFourcc::from_bytes(*b"dtsh")),
            "DTS-HD High Resolution Audio"
        );
        assert_eq!(
            get_codec(EsCategory::Spu, VlcFourcc::from_bytes(*b"DXSB")),
            VLC_CODEC_XSUB
        );
        assert_eq!(
            get_description(EsCategory::Unknown, VlcFourcc::from_bytes(*b"cc1 ")),
            "EIA-608 subtitles"
        );
    }

    #[test]
    fn string_codec_resolution_and_padding() {
        // Space-padded 3-char fourcc
        assert_eq!(
            get_codec_from_str(EsCategory::Video, "flv"),
            Some(VLC_CODEC_FLV1)
        );
        assert_eq!(
            get_codec_from_str(EsCategory::Audio, "mp3"),
            Some(VLC_CODEC_MP3)
        );
        // Binary/escape fourccs
        assert_eq!(
            get_codec(EsCategory::Audio, VlcFourcc::from_bytes(*b"ms\x00\x55")),
            VLC_CODEC_MPGA
        );
        assert_eq!(
            get_codec(EsCategory::Video, VlcFourcc::from_bytes(*b"\x04\x00\x00\x00")),
            VLC_CODEC_MP4V
        );
        // Overlong string rejected, unknown fourcc preserved as-is
        assert_eq!(get_codec_from_str(EsCategory::Video, "TOOLONG"), None);
        let custom = VlcFourcc::from_bytes(*b"ZZZZ");
        assert_eq!(get_codec(EsCategory::Video, custom), custom);
        assert_eq!(get_description(EsCategory::Video, custom), "");
    }

    #[test]
    fn tables_validate_without_conflicts_like_fourcc_gen() {
        // Every table must start with a `klass` entry and have zero alias conflicts.
        let v_map = build_mappings(P_LIST_VIDEO).expect("video table must have no alias conflicts");
        let a_map = build_mappings(P_LIST_AUDIO).expect("audio table must have no alias conflicts");
        let s_map = build_mappings(P_LIST_SPU).expect("spu table must have no alias conflicts");

        assert!(!v_map.is_empty());
        assert!(!a_map.is_empty());
        assert!(!s_map.is_empty());

        let v_desc = build_descriptions(P_LIST_VIDEO);
        let a_desc = build_descriptions(P_LIST_AUDIO);
        let s_desc = build_descriptions(P_LIST_SPU);

        assert!(!v_desc.is_empty());
        assert!(!a_desc.is_empty());
        assert!(!s_desc.is_empty());
    }
}
