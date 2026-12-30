//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/libmp4.c` (and its
//! companion box definitions in `modules/demux/mp4/libmp4.h` and `languages.h`).
//!
//! Upstream provenance:
//! - File: `modules/demux/mp4/libmp4.c` (~5917 LOC)
//! - Copyright (C) 2001-2004, 2010 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This file is 100% safe, self-contained pure Rust using only `std` and
//! `crate::prelude::*`.

use std::fmt;
use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Maximum box nesting depth to prevent unbounded recursion (`MP4_DEPTH_MAX`).
pub const MP4_DEPTH_MAX: usize = 32;

/// Fixed-point 16.16 scale divisor (`BLOCK16x16`).
pub const BLOCK16X16: u32 = 1 << 16;

/// Maximum QuickTime palette entries (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Maximum GoPro HiLight chapters (`MAX_CHAPTER_COUNT`).
pub const MAX_HMMT_CHAPTER_COUNT: u32 = 100;

/// Expected size of an `mfro` box (`MP4_MFRO_BOXSIZE`).
pub const MP4_MFRO_BOXSIZE: u64 = 16;

/// Helper to construct a VLC FourCC `u32` (little-endian packed bytes, matching `VLC_FOURCC`).
pub const fn vlc_fourcc(a: u8, b: u8, c: u8, d: u8) -> u32 {
    VlcFourcc::from_bytes([a, b, c, d]).0
}

/// Format a FourCC `u32` into printable 4-char ASCII (replacing 0xA9 prefix with 'c' if requested).
pub fn fourcc_to_string(fcc: u32) -> String {
    VlcFourcc(fcc).to_string()
}

/// Track header (`tkhd`) flags.
pub const MP4_TRACK_ENABLED: u32 = 0x000001;
pub const MP4_TRACK_IN_MOVIE: u32 = 0x000002;
pub const MP4_TRACK_IN_PREVIEW: u32 = 0x000004;

/// Track fragment header (`tfhd`) flags.
pub const MP4_TFHD_BASE_DATA_OFFSET: u32 = 1 << 0;
pub const MP4_TFHD_SAMPLE_DESC_INDEX: u32 = 1 << 1;
pub const MP4_TFHD_DFLT_SAMPLE_DURATION: u32 = 1 << 3;
pub const MP4_TFHD_DFLT_SAMPLE_SIZE: u32 = 1 << 4;
pub const MP4_TFHD_DFLT_SAMPLE_FLAGS: u32 = 1 << 5;
pub const MP4_TFHD_DURATION_IS_EMPTY: u32 = 1 << 16;
pub const MP4_TFHD_DEFAULT_BASE_IS_MOOF: u32 = 1 << 17;

/// Track fragment run (`trun`) flags.
pub const MP4_TRUN_DATA_OFFSET: u32 = 1 << 0;
pub const MP4_TRUN_FIRST_FLAGS: u32 = 1 << 2;
pub const MP4_TRUN_SAMPLE_DURATION: u32 = 1 << 8;
pub const MP4_TRUN_SAMPLE_SIZE: u32 = 1 << 9;
pub const MP4_TRUN_SAMPLE_FLAGS: u32 = 1 << 10;
pub const MP4_TRUN_SAMPLE_TIME_OFFSET: u32 = 1 << 11;

/// Field-order (`fiel`) block flags matching VLC `BLOCK_FLAG_*`.
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 1 << 9;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 1 << 10;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 1 << 11;

/// Spherical projection mode constants (`PROJECTION_MODE_*`).
pub const PROJECTION_MODE_RECTANGULAR: u32 = 0;
pub const PROJECTION_MODE_EQUIRECTANGULAR: u32 = 1;

// ---------------------------------------------------------------------------
// Brands, Atoms, Handlers, Sample Groups
// ---------------------------------------------------------------------------

pub const BRAND_3GP4: u32 = vlc_fourcc(b'3', b'g', b'p', b'4');
pub const BRAND_3GP5: u32 = vlc_fourcc(b'3', b'g', b'p', b'5');
pub const BRAND_3GP6: u32 = vlc_fourcc(b'3', b'g', b'p', b'6');
pub const BRAND_3GP7: u32 = vlc_fourcc(b'3', b'g', b'p', b'7');
pub const BRAND_ISML: u32 = vlc_fourcc(b'i', b's', b'm', b'l');
pub const BRAND_ISOM: u32 = vlc_fourcc(b'i', b's', b'o', b'm');
pub const BRAND_ISO2: u32 = vlc_fourcc(b'i', b's', b'o', b'2');
pub const BRAND_ISO6: u32 = vlc_fourcc(b'i', b's', b'o', b'6');
pub const BRAND_QT: u32 = vlc_fourcc(b'q', b't', b' ', b' ');
pub const BRAND_F4V: u32 = vlc_fourcc(b'f', b'4', b'v', b' ');
pub const BRAND_DASH: u32 = vlc_fourcc(b'd', b'a', b's', b'h');
pub const BRAND_SMOO: u32 = vlc_fourcc(b's', b'm', b'o', b'o');
pub const BRAND_MP41: u32 = vlc_fourcc(b'm', b'p', b'4', b'1');
pub const BRAND_AV01: u32 = vlc_fourcc(b'a', b'v', b'0', b'1');
pub const BRAND_AVC1: u32 = vlc_fourcc(b'a', b'v', b'c', b'1');
pub const BRAND_M4A: u32 = vlc_fourcc(b'M', b'4', b'A', b' ');
pub const BRAND_PIFF: u32 = vlc_fourcc(b'p', b'i', b'f', b'f');
pub const BRAND_MIF1: u32 = vlc_fourcc(b'm', b'i', b'f', b'1');
pub const BRAND_MSF1: u32 = vlc_fourcc(b'm', b's', b'f', b'1');
pub const BRAND_HEIC: u32 = vlc_fourcc(b'h', b'e', b'i', b'c');
pub const BRAND_HEIX: u32 = vlc_fourcc(b'h', b'e', b'i', b'x');
pub const BRAND_HEVC: u32 = vlc_fourcc(b'h', b'e', b'v', b'c');
pub const BRAND_HEVX: u32 = vlc_fourcc(b'h', b'e', b'v', b'x');
pub const BRAND_JPEG: u32 = vlc_fourcc(b'j', b'p', b'e', b'g');
pub const BRAND_JPGS: u32 = vlc_fourcc(b'j', b'p', b'g', b's');
pub const BRAND_AVCI: u32 = vlc_fourcc(b'a', b'v', b'c', b'i');
pub const BRAND_AVCS: u32 = vlc_fourcc(b'a', b'v', b'c', b's');
pub const BRAND_AVIF: u32 = vlc_fourcc(b'a', b'v', b'i', b'f');
pub const BRAND_AVIS: u32 = vlc_fourcc(b'a', b'v', b'i', b's');

pub const ATOM_ROOT: u32 = vlc_fourcc(b'r', b'o', b'o', b't');
pub const ATOM_UUID: u32 = vlc_fourcc(b'u', b'u', b'i', b'd');

pub const ATOM_FTYP: u32 = vlc_fourcc(b'f', b't', b'y', b'p');
pub const ATOM_MOOV: u32 = vlc_fourcc(b'm', b'o', b'o', b'v');
pub const ATOM_FOOV: u32 = vlc_fourcc(b'f', b'o', b'o', b'v');
pub const ATOM_CMOV: u32 = vlc_fourcc(b'c', b'm', b'o', b'v');
pub const ATOM_DCOM: u32 = vlc_fourcc(b'd', b'c', b'o', b'm');
pub const ATOM_CMVD: u32 = vlc_fourcc(b'c', b'm', b'v', b'd');

pub const ATOM_STYP: u32 = vlc_fourcc(b's', b't', b'y', b'p');
pub const ATOM_MOOF: u32 = vlc_fourcc(b'm', b'o', b'o', b'f');
pub const ATOM_MDAT: u32 = vlc_fourcc(b'm', b'd', b'a', b't');
pub const ATOM_SKIP: u32 = vlc_fourcc(b's', b'k', b'i', b'p');
pub const ATOM_FREE: u32 = vlc_fourcc(b'f', b'r', b'e', b'e');
pub const ATOM_UDTA: u32 = vlc_fourcc(b'u', b'd', b't', b'a');
pub const ATOM_WIDE: u32 = vlc_fourcc(b'w', b'i', b'd', b'e');
pub const ATOM_BINM: u32 = vlc_fourcc(0x82, 0x82, 0x7f, 0x7d);

pub const ATOM_PNOT: u32 = vlc_fourcc(b'p', b'n', b'o', b't');
pub const ATOM_PICT: u32 = vlc_fourcc(b'p', b'i', b'c', b't');
pub const ATOM_PICT_UPPER: u32 = vlc_fourcc(b'P', b'I', b'C', b'T');
pub const ATOM_DATA: u32 = vlc_fourcc(b'd', b'a', b't', b'a');

pub const ATOM_TRAK: u32 = vlc_fourcc(b't', b'r', b'a', b'k');
pub const ATOM_MVHD: u32 = vlc_fourcc(b'm', b'v', b'h', b'd');
pub const ATOM_TKHD: u32 = vlc_fourcc(b't', b'k', b'h', b'd');
pub const ATOM_TREF: u32 = vlc_fourcc(b't', b'r', b'e', b'f');
pub const ATOM_LOAD: u32 = vlc_fourcc(b'l', b'o', b'a', b'd');
pub const ATOM_MDIA: u32 = vlc_fourcc(b'm', b'd', b'i', b'a');
pub const ATOM_MDHD: u32 = vlc_fourcc(b'm', b'd', b'h', b'd');
pub const ATOM_HDLR: u32 = vlc_fourcc(b'h', b'd', b'l', b'r');
pub const ATOM_MINF: u32 = vlc_fourcc(b'm', b'i', b'n', b'f');
pub const ATOM_VMHD: u32 = vlc_fourcc(b'v', b'm', b'h', b'd');
pub const ATOM_SMHD: u32 = vlc_fourcc(b's', b'm', b'h', b'd');
pub const ATOM_HMHD: u32 = vlc_fourcc(b'h', b'm', b'h', b'd');
pub const ATOM_DINF: u32 = vlc_fourcc(b'd', b'i', b'n', b'f');
pub const ATOM_URL: u32 = vlc_fourcc(b'u', b'r', b'l', b' ');
pub const ATOM_URN: u32 = vlc_fourcc(b'u', b'r', b'n', b' ');
pub const ATOM_DREF: u32 = vlc_fourcc(b'd', b'r', b'e', b'f');
pub const ATOM_STBL: u32 = vlc_fourcc(b's', b't', b'b', b'l');
pub const ATOM_STTS: u32 = vlc_fourcc(b's', b't', b't', b's');
pub const ATOM_CTTS: u32 = vlc_fourcc(b'c', b't', b't', b's');
pub const ATOM_CSLG: u32 = vlc_fourcc(b'c', b's', b'l', b'g');
pub const ATOM_STSD: u32 = vlc_fourcc(b's', b't', b's', b'd');
pub const ATOM_STSZ: u32 = vlc_fourcc(b's', b't', b's', b'z');
pub const ATOM_STZ2: u32 = vlc_fourcc(b's', b't', b'z', b'2');
pub const ATOM_STSC: u32 = vlc_fourcc(b's', b't', b's', b'c');
pub const ATOM_STCO: u32 = vlc_fourcc(b's', b't', b'c', b'o');
pub const ATOM_CO64: u32 = vlc_fourcc(b'c', b'o', b'6', b'4');
pub const ATOM_SBGP: u32 = vlc_fourcc(b's', b'b', b'g', b'p');
pub const ATOM_SGPD: u32 = vlc_fourcc(b's', b'g', b'p', b'd');
pub const ATOM_STSS: u32 = vlc_fourcc(b's', b't', b's', b's');
pub const ATOM_STSH: u32 = vlc_fourcc(b's', b't', b's', b'h');
pub const ATOM_STDP: u32 = vlc_fourcc(b's', b't', b'd', b'p');
pub const ATOM_EDTS: u32 = vlc_fourcc(b'e', b'd', b't', b's');
pub const ATOM_ELST: u32 = vlc_fourcc(b'e', b'l', b's', b't');
pub const ATOM_MVEX: u32 = vlc_fourcc(b'm', b'v', b'e', b'x');
pub const ATOM_SDTP: u32 = vlc_fourcc(b's', b'd', b't', b'p');
pub const ATOM_TREX: u32 = vlc_fourcc(b't', b'r', b'e', b'x');
pub const ATOM_MEHD: u32 = vlc_fourcc(b'm', b'e', b'h', b'd');
pub const ATOM_MFHD: u32 = vlc_fourcc(b'm', b'f', b'h', b'd');
pub const ATOM_TRAF: u32 = vlc_fourcc(b't', b'r', b'a', b'f');
pub const ATOM_SIDX: u32 = vlc_fourcc(b's', b'i', b'd', b'x');
pub const ATOM_TFHD: u32 = vlc_fourcc(b't', b'f', b'h', b'd');
pub const ATOM_TFDT: u32 = vlc_fourcc(b't', b'f', b'd', b't');
pub const ATOM_TRUN: u32 = vlc_fourcc(b't', b'r', b'u', b'n');
pub const ATOM_CPRT: u32 = vlc_fourcc(b'c', b'p', b'r', b't');
pub const ATOM_IODS: u32 = vlc_fourcc(b'i', b'o', b'd', b's');
pub const ATOM_PASP: u32 = vlc_fourcc(b'p', b'a', b's', b'p');
pub const ATOM_CLAP: u32 = vlc_fourcc(b'c', b'l', b'a', b'p');
pub const ATOM_MFRA: u32 = vlc_fourcc(b'm', b'f', b'r', b'a');
pub const ATOM_MFRO: u32 = vlc_fourcc(b'm', b'f', b'r', b'o');
pub const ATOM_TFRA: u32 = vlc_fourcc(b't', b'f', b'r', b'a');
pub const ATOM_KEYS: u32 = vlc_fourcc(b'k', b'e', b'y', b's');

pub const ATOM_ST3D: u32 = vlc_fourcc(b's', b't', b'3', b'd');
pub const ATOM_SV3D: u32 = vlc_fourcc(b's', b'v', b'3', b'd');
pub const ATOM_PROJ: u32 = vlc_fourcc(b'p', b'r', b'o', b'j');
pub const ATOM_PRHD: u32 = vlc_fourcc(b'p', b'r', b'h', b'd');
pub const ATOM_CBMP: u32 = vlc_fourcc(b'c', b'b', b'm', b'p');
pub const ATOM_EQUI: u32 = vlc_fourcc(b'e', b'q', b'u', b'i');

pub const ATOM_NMHD: u32 = vlc_fourcc(b'n', b'm', b'h', b'd');
pub const ATOM_MP4V: u32 = vlc_fourcc(b'm', b'p', b'4', b'v');
pub const ATOM_MP4A: u32 = vlc_fourcc(b'm', b'p', b'4', b'a');
pub const ATOM_MP4S: u32 = vlc_fourcc(b'm', b'p', b'4', b's');
pub const ATOM_VIDE: u32 = vlc_fourcc(b'v', b'i', b'd', b'e');
pub const ATOM_SOUN: u32 = vlc_fourcc(b's', b'o', b'u', b'n');
pub const ATOM_HINT: u32 = vlc_fourcc(b'h', b'i', b'n', b't');

pub const ATOM_HNTI: u32 = vlc_fourcc(b'h', b'n', b't', b'i');
pub const ATOM_RTP: u32 = vlc_fourcc(b'r', b't', b'p', b' ');
pub const ATOM_BTRT: u32 = vlc_fourcc(b'b', b't', b'r', b't');
pub const ATOM_SDP: u32 = vlc_fourcc(b's', b'd', b'p', b' ');

pub const ATOM_TIMS: u32 = vlc_fourcc(b't', b'i', b'm', b's');
pub const ATOM_TSRO: u32 = vlc_fourcc(b't', b's', b'r', b'o');
pub const ATOM_TSSY: u32 = vlc_fourcc(b't', b's', b's', b'y');

pub const ATOM_ESDS: u32 = vlc_fourcc(b'e', b's', b'd', b's');

pub const ATOM_QDMC: u32 = vlc_fourcc(b'Q', b'D', b'M', b'C');
pub const ATOM_QDM2: u32 = vlc_fourcc(b'Q', b'D', b'M', b'2');
pub const ATOM_XIFL: u32 = vlc_fourcc(b'X', b'i', b'F', b'L');
pub const ATOM_XIVS: u32 = vlc_fourcc(b'X', b'i', b'V', b's');
pub const ATOM_SAMR: u32 = vlc_fourcc(b's', b'a', b'm', b'r');
pub const ATOM_SAWB: u32 = vlc_fourcc(b's', b'a', b'w', b'b');
pub const ATOM_DAC3: u32 = vlc_fourcc(b'd', b'a', b'c', b'3');
pub const ATOM_DEC3: u32 = vlc_fourcc(b'd', b'e', b'c', b'3');
pub const ATOM_VC1: u32 = vlc_fourcc(b'v', b'c', b'-', b'1');
pub const ATOM_DVC1: u32 = vlc_fourcc(b'd', b'v', b'c', b'1');
pub const ATOM_WMA2: u32 = vlc_fourcc(b'W', b'M', b'A', b'2');
pub const ATOM_WMA: u32 = vlc_fourcc(b'w', b'm', b'a', b' ');
pub const ATOM_ENDA: u32 = vlc_fourcc(b'e', b'n', b'd', b'a');
pub const ATOM_GNRE: u32 = vlc_fourcc(b'g', b'n', b'r', b'e');
pub const ATOM_TRKN: u32 = vlc_fourcc(b't', b'r', b'k', b'n');
pub const ATOM_CHAN: u32 = vlc_fourcc(b'c', b'h', b'a', b'n');
pub const ATOM_SRAT: u32 = vlc_fourcc(b's', b'r', b'a', b't');
pub const ATOM_IN24: u32 = vlc_fourcc(b'i', b'n', b'2', b'4');
pub const ATOM_IN32: u32 = vlc_fourcc(b'i', b'n', b'3', b'2');
pub const ATOM_FL32: u32 = vlc_fourcc(b'f', b'l', b'3', b'2');
pub const ATOM_FL64: u32 = vlc_fourcc(b'f', b'l', b'6', b'4');
pub const ATOM_OPUS: u32 = vlc_fourcc(b'O', b'p', b'u', b's');
pub const ATOM_FLAC: u32 = vlc_fourcc(b'f', b'L', b'a', b'C');
pub const ATOM_DFLA: u32 = vlc_fourcc(b'd', b'f', b'L', b'a');
pub const ATOM_PCMC: u32 = vlc_fourcc(b'p', b'c', b'm', b'C');

pub const ATOM_FCTS: u32 = vlc_fourcc(b'f', b'C', b't', b'S');
pub const ATOM_VCTH: u32 = vlc_fourcc(b'v', b'C', b't', b'H');
pub const ATOM_VCTC: u32 = vlc_fourcc(b'v', b'C', b't', b'C');
pub const ATOM_VCTD: u32 = vlc_fourcc(b'v', b'C', b't', b'#');

pub const ATOM_ZLIB: u32 = vlc_fourcc(b'z', b'l', b'i', b'b');
pub const ATOM_MJQT: u32 = vlc_fourcc(b'm', b'j', b'q', b't');
pub const ATOM_MJHT: u32 = vlc_fourcc(b'm', b'j', b'h', b't');
pub const ATOM_H264: u32 = vlc_fourcc(b'H', b'2', b'6', b'4');
pub const ATOM_VP08: u32 = vlc_fourcc(b'v', b'p', b'0', b'8');
pub const ATOM_VP09: u32 = vlc_fourcc(b'v', b'p', b'0', b'9');
pub const ATOM_VP10: u32 = vlc_fourcc(b'v', b'p', b'1', b'0');
pub const ATOM_WMV3: u32 = vlc_fourcc(b'W', b'M', b'V', b'3');
pub const ATOM_WVC1: u32 = vlc_fourcc(b'W', b'V', b'C', b'1');

pub const ATOM_AV01: u32 = vlc_fourcc(b'a', b'v', b'0', b'1');
pub const ATOM_AVC1: u32 = vlc_fourcc(b'a', b'v', b'c', b'1');
pub const ATOM_AVC3: u32 = vlc_fourcc(b'a', b'v', b'c', b'3');
pub const ATOM_AV1C: u32 = vlc_fourcc(b'a', b'v', b'1', b'C');
pub const ATOM_AVCC: u32 = vlc_fourcc(b'a', b'v', b'c', b'C');
pub const ATOM_VPCC: u32 = vlc_fourcc(b'v', b'p', b'c', b'C');
pub const ATOM_VVC1: u32 = vlc_fourcc(b'v', b'v', b'c', b'1');
pub const ATOM_VVCC: u32 = vlc_fourcc(b'v', b'v', b'c', b'C');
pub const ATOM_APV1: u32 = vlc_fourcc(b'a', b'p', b'v', b'1');
pub const ATOM_APVC: u32 = vlc_fourcc(b'a', b'p', b'v', b'C');

pub const ATOM_FIEL: u32 = vlc_fourcc(b'f', b'i', b'e', b'l');
pub const ATOM_GLBL: u32 = vlc_fourcc(b'g', b'l', b'b', b'l');
pub const ATOM_HVCC: u32 = vlc_fourcc(b'h', b'v', b'c', b'C');
pub const ATOM_JPEC: u32 = vlc_fourcc(b'j', b'p', b'e', b'C');
pub const ATOM_DOPS: u32 = vlc_fourcc(b'd', b'O', b'p', b's');
pub const ATOM_WFEX: u32 = vlc_fourcc(b'w', b'f', b'e', b'x');

pub const ATOM_RMRA: u32 = vlc_fourcc(b'r', b'm', b'r', b'a');
pub const ATOM_RMDA: u32 = vlc_fourcc(b'r', b'm', b'd', b'a');
pub const ATOM_RDRF: u32 = vlc_fourcc(b'r', b'd', b'r', b'f');
pub const ATOM_RMDR: u32 = vlc_fourcc(b'r', b'm', b'd', b'r');
pub const ATOM_RMVC: u32 = vlc_fourcc(b'r', b'm', b'v', b'c');
pub const ATOM_RMQU: u32 = vlc_fourcc(b'r', b'm', b'q', b'u');
pub const ATOM_ALIS: u32 = vlc_fourcc(b'a', b'l', b'i', b's');

pub const ATOM_GMHD: u32 = vlc_fourcc(b'g', b'm', b'h', b'd');
pub const ATOM_WAVE: u32 = vlc_fourcc(b'w', b'a', b'v', b'e');
pub const ATOM_STRF: u32 = vlc_fourcc(b's', b't', b'r', b'f');

pub const ATOM_DRMS: u32 = vlc_fourcc(b'd', b'r', b'm', b's');
pub const ATOM_SINF: u32 = vlc_fourcc(b's', b'i', b'n', b'f');
pub const ATOM_SCHI: u32 = vlc_fourcc(b's', b'c', b'h', b'i');
pub const ATOM_USER: u32 = vlc_fourcc(b'u', b's', b'e', b'r');
pub const ATOM_KEY: u32 = vlc_fourcc(b'k', b'e', b'y', b' ');
pub const ATOM_IVIV: u32 = vlc_fourcc(b'i', b'v', b'i', b'v');
pub const ATOM_MEAN: u32 = vlc_fourcc(b'm', b'e', b'a', b'n');
pub const ATOM_NAME: u32 = vlc_fourcc(b'n', b'a', b'm', b'e');
pub const ATOM_PRIV: u32 = vlc_fourcc(b'p', b'r', b'i', b'v');
pub const ATOM_DRMI: u32 = vlc_fourcc(b'd', b'r', b'm', b'i');
pub const ATOM_FRMA: u32 = vlc_fourcc(b'f', b'r', b'm', b'a');
pub const ATOM_SKCR: u32 = vlc_fourcc(b's', b'k', b'c', b'r');
pub const ATOM_ASF: u32 = vlc_fourcc(b'A', b'S', b'F', b' ');

pub const ATOM_TEXT: u32 = vlc_fourcc(b't', b'e', b'x', b't');
pub const ATOM_TX3G: u32 = vlc_fourcc(b't', b'x', b'3', b'g');
pub const ATOM_SUBP: u32 = vlc_fourcc(b's', b'u', b'b', b'p');
pub const ATOM_SUBT: u32 = vlc_fourcc(b's', b'u', b'b', b't');
pub const ATOM_SBTL: u32 = vlc_fourcc(b's', b'b', b't', b'l');
pub const ATOM_CLCP: u32 = vlc_fourcc(b'c', b'l', b'c', b'p');
pub const ATOM_WVTT: u32 = vlc_fourcc(b'w', b'v', b't', b't');
pub const ATOM_VTTC: u32 = vlc_fourcc(b'v', b't', b't', b'c');
pub const ATOM_PAYL: u32 = vlc_fourcc(b'p', b'a', b'y', b'l');

pub const ATOM_0XA9NAM: u32 = vlc_fourcc(0xa9, b'n', b'a', b'm');
pub const ATOM_0XA9AUT: u32 = vlc_fourcc(0xa9, b'a', b'u', b't');
pub const ATOM_0XA9CPY: u32 = vlc_fourcc(0xa9, b'c', b'p', b'y');
pub const ATOM_0XA9INF: u32 = vlc_fourcc(0xa9, b'i', b'n', b'f');
pub const ATOM_0XA9ISR: u32 = vlc_fourcc(0xa9, b'i', b's', b'r');
pub const ATOM_0XA9LAB: u32 = vlc_fourcc(0xa9, b'l', b'a', b'b');
pub const ATOM_0XA9LAL: u32 = vlc_fourcc(0xa9, b'l', b'a', b'l');
pub const ATOM_0XA9ART: u32 = vlc_fourcc(0xa9, b'A', b'R', b'T');
pub const ATOM_0XA9DES: u32 = vlc_fourcc(0xa9, b'd', b'e', b's');
pub const ATOM_0XA9DIR: u32 = vlc_fourcc(0xa9, b'd', b'i', b'r');
pub const ATOM_0XA9CMT: u32 = vlc_fourcc(0xa9, b'c', b'm', b't');
pub const ATOM_0XA9REQ: u32 = vlc_fourcc(0xa9, b'r', b'e', b'q');
pub const ATOM_0XA9DAY: u32 = vlc_fourcc(0xa9, b'd', b'a', b'y');
pub const ATOM_0XA9FMT: u32 = vlc_fourcc(0xa9, b'f', b'm', b't');
pub const ATOM_0XA9PRD: u32 = vlc_fourcc(0xa9, b'p', b'r', b'd');
pub const ATOM_0XA9PRF: u32 = vlc_fourcc(0xa9, b'p', b'r', b'f');
pub const ATOM_0XA9SRC: u32 = vlc_fourcc(0xa9, b's', b'r', b'c');
pub const ATOM_0XA9ALB: u32 = vlc_fourcc(0xa9, b'a', b'l', b'b');
pub const ATOM_0XA9DIS: u32 = vlc_fourcc(0xa9, b'd', b'i', b's');
pub const ATOM_0XA9ENC: u32 = vlc_fourcc(0xa9, b'e', b'n', b'c');
pub const ATOM_0XA9TRK: u32 = vlc_fourcc(0xa9, b't', b'r', b'k');
pub const ATOM_0XA9URL: u32 = vlc_fourcc(0xa9, b'u', b'r', b'l');
pub const ATOM_0XA9DSA: u32 = vlc_fourcc(0xa9, b'd', b's', b'a');
pub const ATOM_0XA9HST: u32 = vlc_fourcc(0xa9, b'h', b's', b't');
pub const ATOM_0XA9OPE: u32 = vlc_fourcc(0xa9, b'o', b'p', b'e');
pub const ATOM_0XA9WRT: u32 = vlc_fourcc(0xa9, b'w', b'r', b't');
pub const ATOM_0XA9COM: u32 = vlc_fourcc(0xa9, b'c', b'o', b'm');
pub const ATOM_0XA9GEN: u32 = vlc_fourcc(0xa9, b'g', b'e', b'n');
pub const ATOM_0XA9TOO: u32 = vlc_fourcc(0xa9, b't', b'o', b'o');
pub const ATOM_0XA9WRN: u32 = vlc_fourcc(0xa9, b'w', b'r', b'n');
pub const ATOM_0XA9SWR: u32 = vlc_fourcc(0xa9, b's', b'w', b'r');
pub const ATOM_0XA9MAK: u32 = vlc_fourcc(0xa9, b'm', b'a', b'k');
pub const ATOM_0XA9MAL: u32 = vlc_fourcc(0xa9, b'm', b'a', b'l');
pub const ATOM_0XA9MOD: u32 = vlc_fourcc(0xa9, b'm', b'o', b'd');
pub const ATOM_0XA9PRD_UPPER: u32 = vlc_fourcc(0xa9, b'P', b'R', b'D');
pub const ATOM_0XA9GRP: u32 = vlc_fourcc(0xa9, b'g', b'r', b'p');
pub const ATOM_0XA9LYR: u32 = vlc_fourcc(0xa9, b'l', b'y', b'r');
pub const ATOM_0XA9ST3: u32 = vlc_fourcc(0xa9, b's', b't', b'3');
pub const ATOM_0XA9ARD: u32 = vlc_fourcc(0xa9, b'a', b'r', b'd');
pub const ATOM_0XA9ARG: u32 = vlc_fourcc(0xa9, b'a', b'r', b'g');
pub const ATOM_0XA9CAK: u32 = vlc_fourcc(0xa9, b'c', b'a', b'k');
pub const ATOM_0XA9CON: u32 = vlc_fourcc(0xa9, b'c', b'o', b'n');
pub const ATOM_0XA9LNT: u32 = vlc_fourcc(0xa9, b'l', b'n', b't');
pub const ATOM_0XA9PHG: u32 = vlc_fourcc(0xa9, b'p', b'h', b'g');
pub const ATOM_0XA9PUB: u32 = vlc_fourcc(0xa9, b'p', b'u', b'b');
pub const ATOM_0XA9SNE: u32 = vlc_fourcc(0xa9, b's', b'n', b'e');
pub const ATOM_0XA9SNM: u32 = vlc_fourcc(0xa9, b's', b'n', b'm');
pub const ATOM_0XA9SOL: u32 = vlc_fourcc(0xa9, b's', b'o', b'l');
pub const ATOM_0XA9THX: u32 = vlc_fourcc(0xa9, b't', b'h', b'x');
pub const ATOM_0XA9XPD: u32 = vlc_fourcc(0xa9, b'x', b'p', b'd');
pub const ATOM_0XA9XYZ: u32 = vlc_fourcc(0xa9, b'x', b'y', b'z');

pub const ATOM_AART: u32 = vlc_fourcc(b'a', b'A', b'R', b'T');
pub const ATOM_CHPL: u32 = vlc_fourcc(b'c', b'h', b'p', b'l');
pub const ATOM_CPIL: u32 = vlc_fourcc(b'c', b'p', b'i', b'l');
pub const ATOM_HMMT: u32 = vlc_fourcc(b'H', b'M', b'M', b'T');
pub const ATOM_DESC: u32 = vlc_fourcc(b'd', b'e', b's', b'c');
pub const ATOM_DISK: u32 = vlc_fourcc(b'd', b'i', b's', b'k');
pub const ATOM_ID32: u32 = vlc_fourcc(b'I', b'D', b'3', b'2');
pub const ATOM_ITUN: u32 = vlc_fourcc(b'-', b'-', b'-', b'-');

pub const ATOM_META: u32 = vlc_fourcc(b'm', b'e', b't', b'a');
pub const ATOM_ATID: u32 = vlc_fourcc(b'a', b't', b'I', b'D');
pub const ATOM_ILST: u32 = vlc_fourcc(b'i', b'l', b's', b't');
pub const ATOM_CNID: u32 = vlc_fourcc(b'c', b'n', b'I', b'D');
pub const ATOM_COVR: u32 = vlc_fourcc(b'c', b'o', b'v', b'r');
pub const ATOM_FLVR: u32 = vlc_fourcc(b'f', b'l', b'v', b'r');
pub const ATOM_RTNG: u32 = vlc_fourcc(b'r', b't', b'n', b'g');
pub const ATOM_THUM: u32 = vlc_fourcc(b't', b'h', b'u', b'm');
pub const ATOM_TSEL: u32 = vlc_fourcc(b't', b's', b'e', b'l');
pub const ATOM_XID_: u32 = vlc_fourcc(b'x', b'i', b'd', b' ');
pub const ATOM_GSHH: u32 = vlc_fourcc(b'g', b's', b'h', b'h');
pub const ATOM_GSPM: u32 = vlc_fourcc(b'g', b's', b'p', b'm');
pub const ATOM_GSPU: u32 = vlc_fourcc(b'g', b's', b'p', b'u');
pub const ATOM_GSSD: u32 = vlc_fourcc(b'g', b's', b's', b'd');
pub const ATOM_GSST: u32 = vlc_fourcc(b'g', b's', b's', b't');
pub const ATOM_GSTD: u32 = vlc_fourcc(b'g', b's', b't', b'd');
pub const ATOM_COLR: u32 = vlc_fourcc(b'c', b'o', b'l', b'r');
pub const ATOM_IROT: u32 = vlc_fourcc(b'i', b'r', b'o', b't');
pub const ATOM_SMDM: u32 = vlc_fourcc(b'S', b'm', b'D', b'm');
pub const ATOM_COLL: u32 = vlc_fourcc(b'C', b'o', b'L', b'L');
pub const ATOM_MDCV: u32 = vlc_fourcc(b'm', b'd', b'c', b'v');
pub const ATOM_CLLI: u32 = vlc_fourcc(b'c', b'l', b'l', b'i');
pub const ATOM_PURL: u32 = vlc_fourcc(b'p', b'u', b'r', b'l');
pub const ATOM_DVCC: u32 = vlc_fourcc(b'd', b'v', b'c', b'C');
pub const ATOM_DVVC: u32 = vlc_fourcc(b'd', b'v', b'v', b'C');
pub const ATOM_DVWC: u32 = vlc_fourcc(b'd', b'v', b'w', b'C');

pub const ATOM_0X40PRM: u32 = vlc_fourcc(b'@', b'P', b'R', b'M');
pub const ATOM_0X40PRQ: u32 = vlc_fourcc(b'@', b'P', b'R', b'Q');
pub const ATOM_MCPS: u32 = vlc_fourcc(b'M', b'C', b'P', b'S');
pub const ATOM_SDLN: u32 = vlc_fourcc(b'S', b'D', b'L', b'N');
pub const ATOM_VNDR: u32 = vlc_fourcc(b'v', b'n', b'd', b'r');
pub const ATOM_SA3D: u32 = vlc_fourcc(b'S', b'A', b'3', b'D');

pub const ATOM_IDAT: u32 = vlc_fourcc(b'i', b'd', b'a', b't');
pub const ATOM_ILOC: u32 = vlc_fourcc(b'i', b'l', b'o', b'c');
pub const ATOM_IINF: u32 = vlc_fourcc(b'i', b'i', b'n', b'f');
pub const ATOM_INFE: u32 = vlc_fourcc(b'i', b'n', b'f', b'e');
pub const ATOM_IREF: u32 = vlc_fourcc(b'i', b'r', b'e', b'f');
pub const ATOM_PITM: u32 = vlc_fourcc(b'p', b'i', b't', b'm');
pub const ATOM_IPRP: u32 = vlc_fourcc(b'i', b'p', b'r', b'p');
pub const ATOM_IPCO: u32 = vlc_fourcc(b'i', b'p', b'c', b'o');
pub const ATOM_ISPE: u32 = vlc_fourcc(b'i', b's', b'p', b'e');
pub const ATOM_IPMA: u32 = vlc_fourcc(b'i', b'p', b'm', b'a');

pub const HANDLER_MDTA: u32 = vlc_fourcc(b'm', b'd', b't', b'a');
pub const HANDLER_MDIR: u32 = vlc_fourcc(b'm', b'd', b'i', b'r');
pub const HANDLER_PICT: u32 = vlc_fourcc(b'p', b'i', b'c', b't');

pub const SAMPLEGROUP_RAP: u32 = vlc_fourcc(b'r', b'a', b'p', b' ');
pub const SAMPLEGROUP_ROLL: u32 = vlc_fourcc(b'r', b'o', b'l', b'l');

/// UUID constants from `libmp4.h`.
pub type Uuid16 = [u8; 16];

pub const TFRF_BOX_UUID: Uuid16 = [
    0xd4, 0x80, 0x7e, 0xf2, 0xca, 0x39, 0x46, 0x95, 0x8e, 0x54, 0x26, 0xcb, 0x9e, 0x46, 0xa7, 0x9f,
];
pub const TFXD_BOX_UUID: Uuid16 = [
    0x6d, 0x1d, 0x9b, 0x05, 0x42, 0xd5, 0x44, 0xe6, 0x80, 0xe2, 0x14, 0x1d, 0xaf, 0xf7, 0x57, 0xb2,
];
pub const XML360_BOX_UUID: Uuid16 = [
    0xff, 0xcc, 0x82, 0x63, 0xf8, 0x55, 0x4a, 0x93, 0x88, 0x14, 0x58, 0x7a, 0x02, 0x52, 0x1f, 0xdd,
];
pub const PS3DDS_BOX_UUID: Uuid16 = [
    0x33, 0x44, 0x44, 0x53, 0x21, 0xd2, 0x4f, 0xce, 0xbb, 0x88, 0x69, 0x5c, 0xfa, 0xc9, 0xc7, 0x40,
];

// ---------------------------------------------------------------------------
// Languages helper (`languages.h`)
// ---------------------------------------------------------------------------

const QT_TO_ISO639_2T_LOWER: &[u8] = b"\
engfradeuitanldswespadanpornor\
hebjpnarafingreislimltturhrvzho\
urdhinthakorlitpolhunestlavsme\
faofasruszhonldglesqironcesslk\
slvyidsrpmkdbulukrbeluzbkazaze\
azehyekatmolkirtgktukmonmonpus\
kurkassndbodnepsanmarbenasmguj\
panorimalkantamtelsinmyakhmlao\
vieindtglmsamsaamhtirormsomswa\
kinrunnyamlgepo";

const QT_TO_ISO639_2T_UPPER: &[u8] = b"\
cymeuscatlatquegrnaymtatuigdzo\
jawsunglgafrbreikuglaglvgleton\
gre";

/// Decodes a 16-bit QuickTime / ISO-14496-12 language code into a 3-byte ISO-639-2/T code.
/// Returns `(iso_bytes, is_mac_encoding, valid)`.
pub fn decode_qt_language_code(language_code: u16) -> ([u8; 3], bool, bool) {
    if language_code < 0x400 || language_code == 0x7FFF {
        if language_code <= 94 {
            let idx = (language_code as usize) * 3;
            let mut out = [0u8; 3];
            out.copy_from_slice(&QT_TO_ISO639_2T_LOWER[idx..idx + 3]);
            return (out, true, true);
        } else if (128..=148).contains(&language_code) {
            let idx = ((language_code - 128) as usize) * 3;
            let mut out = [0u8; 3];
            out.copy_from_slice(&QT_TO_ISO639_2T_UPPER[idx..idx + 3]);
            return (out, true, true);
        }
        return ([0, 0, 0], true, false);
    }

    if language_code == 0x55C4 {
        // "und"
        return ([0, 0, 0], false, false);
    }

    let mut out = [0u8; 3];
    for i in 0..3 {
        out[i] = (((language_code >> ((2 - i) * 5)) & 0x1f) as u8).wrapping_add(0x60);
    }
    (out, false, true)
}

// ---------------------------------------------------------------------------
// Stream abstraction & safe byte cursor
// ---------------------------------------------------------------------------

/// Stream abstraction mirroring VLC's `stream_t` operations needed by `libmp4`.
pub trait Mp4Stream {
    fn tell(&self) -> u64;
    fn size(&self) -> Option<u64>;
    fn can_seek(&self) -> bool;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn skip(&mut self, len: u64) -> VlcResult<()> {
        let mut remaining = len;
        let mut scratch = [0u8; 4096];
        while remaining > 0 {
            let chunk = remaining.min(scratch.len() as u64) as usize;
            let got = self.read(&mut scratch[..chunk])?;
            if got == 0 {
                return Err(VlcError::Eof);
            }
            remaining -= got as u64;
        }
        Ok(())
    }
}

/// In-memory `Mp4Stream` over a byte slice (`vlc_stream_MemoryNew` equivalent).
#[derive(Debug, Clone)]
pub struct MemoryStream<'a> {
    data: &'a [u8],
    pos: usize,
    can_seek: bool,
}

impl<'a> MemoryStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            can_seek: true,
        }
    }

    pub fn new_nonseekable(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            can_seek: false,
        }
    }
}

impl Mp4Stream for MemoryStream<'_> {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.can_seek
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.can_seek {
            return Err(VlcError::Unsupported("non-seekable stream".into()));
        }
        let target = usize::try_from(pos).unwrap_or(self.data.len());
        self.pos = target.min(self.data.len());
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = len.min(avail);
        Ok(&self.data[self.pos..self.pos + take])
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = buf.len().min(avail);
        buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
        self.pos += take;
        Ok(take)
    }
}

/// Wrapper adapting any `std::io::Read + std::io::Seek` with an internal peek buffer.
pub struct ReadSeekStream<R> {
    inner: R,
    pos: u64,
    total_size: Option<u64>,
    can_seek: bool,
    peek_buf: Vec<u8>,
}

impl<R: Read + Seek> ReadSeekStream<R> {
    pub fn new(mut inner: R, can_seek: bool) -> VlcResult<Self> {
        let pos = inner.stream_position().unwrap_or(0);
        let total_size = inner.seek(SeekFrom::End(0)).ok();
        let _ = inner.seek(SeekFrom::Start(pos));
        Ok(Self {
            inner,
            pos,
            total_size,
            can_seek,
            peek_buf: Vec::new(),
        })
    }
}

impl<R: Read + Seek> Mp4Stream for ReadSeekStream<R> {
    fn tell(&self) -> u64 {
        self.pos
    }

    fn size(&self) -> Option<u64> {
        self.total_size
    }

    fn can_seek(&self) -> bool {
        self.can_seek
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.can_seek {
            return Err(VlcError::Unsupported("non-seekable stream".into()));
        }
        self.peek_buf.clear();
        let new_pos = self
            .inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.pos = new_pos;
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        while self.peek_buf.len() < len {
            let need = len - self.peek_buf.len();
            let old_len = self.peek_buf.len();
            self.peek_buf.resize(old_len + need, 0);
            let n = self
                .inner
                .read(&mut self.peek_buf[old_len..])
                .map_err(|e| VlcError::Io(e.to_string()))?;
            self.peek_buf.truncate(old_len + n);
            if n == 0 {
                break;
            }
        }
        let avail = len.min(self.peek_buf.len());
        Ok(&self.peek_buf[..avail])
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let mut written = 0usize;
        if !self.peek_buf.is_empty() {
            let take = buf.len().min(self.peek_buf.len());
            buf[..take].copy_from_slice(&self.peek_buf[..take]);
            self.peek_buf.drain(..take);
            written += take;
            self.pos += take as u64;
        }
        while written < buf.len() {
            let n = self
                .inner
                .read(&mut buf[written..])
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            written += n;
            self.pos += n as u64;
        }
        Ok(written)
    }
}

/// Safe seek mirroring `MP4_Seek` (works on both seekable and non-seekable forward streams).
pub fn mp4_seek<S: Mp4Stream + ?Sized>(stream: &mut S, pos: u64) -> VlcResult<()> {
    if stream.can_seek() {
        return stream.seek(pos);
    }
    let current = stream.tell();
    if pos < current {
        return Err(VlcError::Generic("cannot seek backward on non-seekable stream".into()));
    }
    let to_read = pos - current;
    if to_read == 0 {
        return Ok(());
    }
    stream.skip(to_read)
}

fn read_exact_vec<S: Mp4Stream + ?Sized>(stream: &mut S, len: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; len];
    let mut off = 0usize;
    while off < len {
        match stream.read(&mut buf[off..]) {
            Ok(0) => return None,
            Ok(n) => off += n,
            Err(_) => return None,
        }
    }
    Some(buf)
}

/// Safe cursor matching VLC's `MP4_GET*` macro semantics on a buffered slice.
struct ByteCursor<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> ByteCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    fn remaining_slice(&self) -> &'a [u8] {
        &self.data[self.offset..]
    }

    fn drain(&mut self) {
        self.offset = self.data.len();
    }

    fn skip(&mut self, n: usize) {
        if self.remaining() >= n {
            self.offset += n;
        } else {
            self.drain();
        }
    }

    fn get_u8(&mut self) -> u8 {
        if self.remaining() >= 1 {
            let v = self.data[self.offset];
            self.offset += 1;
            v
        } else {
            self.drain();
            0
        }
    }

    fn get_u16_be(&mut self) -> u16 {
        if self.remaining() >= 2 {
            let v = u16::from_be_bytes([self.data[self.offset], self.data[self.offset + 1]]);
            self.offset += 2;
            v
        } else {
            self.drain();
            0
        }
    }

    fn get_u24_be(&mut self) -> u32 {
        if self.remaining() >= 3 {
            let v = ((self.data[self.offset] as u32) << 16)
                | ((self.data[self.offset + 1] as u32) << 8)
                | (self.data[self.offset + 2] as u32);
            self.offset += 3;
            v
        } else {
            self.drain();
            0
        }
    }

    fn get_u32_be(&mut self) -> u32 {
        if self.remaining() >= 4 {
            let v = u32::from_be_bytes([
                self.data[self.offset],
                self.data[self.offset + 1],
                self.data[self.offset + 2],
                self.data[self.offset + 3],
            ]);
            self.offset += 4;
            v
        } else {
            self.drain();
            0
        }
    }

    fn get_u64_be(&mut self) -> u64 {
        if self.remaining() >= 8 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&self.data[self.offset..self.offset + 8]);
            self.offset += 8;
            u64::from_be_bytes(b)
        } else {
            self.drain();
            0
        }
    }

    fn get_u16_le(&mut self) -> u16 {
        if self.remaining() >= 2 {
            let v = u16::from_le_bytes([self.data[self.offset], self.data[self.offset + 1]]);
            self.offset += 2;
            v
        } else {
            self.drain();
            0
        }
    }

    fn get_u32_le(&mut self) -> u32 {
        if self.remaining() >= 4 {
            let v = u32::from_le_bytes([
                self.data[self.offset],
                self.data[self.offset + 1],
                self.data[self.offset + 2],
                self.data[self.offset + 3],
            ]);
            self.offset += 4;
            v
        } else {
            self.drain();
            0
        }
    }

    fn get_fourcc(&mut self) -> u32 {
        self.get_u32_le()
    }

    fn get_version_flags(&mut self) -> (u8, u32) {
        let ver = self.get_u8();
        let flags = self.get_u24_be();
        (ver, flags)
    }

    fn get_bytes(&mut self, n: usize) -> Option<Vec<u8>> {
        if self.remaining() >= n {
            let v = self.data[self.offset..self.offset + n].to_vec();
            self.offset += n;
            Some(v)
        } else {
            self.drain();
            None
        }
    }

    /// Mirrors `mp4_getstringz` (`MP4_GETSTRINGZ`).
    fn get_stringz(&mut self) -> Option<String> {
        let rem = self.remaining();
        if rem == 0 {
            return None;
        }
        let slice = self.remaining_slice();
        let len = slice.iter().position(|&b| b == 0).unwrap_or(rem);
        if len == 0 {
            self.offset += 1;
            return None;
        }
        let s = String::from_utf8_lossy(&slice[..len]).into_owned();
        let advance = if len < rem { len + 1 } else { len };
        self.offset += advance;
        Some(s)
    }
}

/// Convert 16.16 fixed point to `f64` (`conv_fx`).
pub fn conv_fx(fx: i32) -> f64 {
    (fx as f64) / 65536.0
}

// ---------------------------------------------------------------------------
// Box Data Structures (`libmp4.h`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataFtyp {
    pub major_brand: u32,
    pub minor_version: u32,
    pub compatible_brands: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataMvhd {
    pub version: u8,
    pub flags: u32,
    pub creation_time: u64,
    pub modification_time: u64,
    pub timescale: u32,
    pub duration: u64,
    pub rate: i32,
    pub volume: i16,
    pub reserved1: u16,
    pub reserved2: [u32; 2],
    pub matrix: [i32; 9],
    pub predefined: [u32; 6],
    pub next_track_id: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataMfhd {
    pub version: u8,
    pub flags: u32,
    pub sequence_number: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTfxd {
    pub version: u8,
    pub flags: u32,
    pub fragment_duration: u64,
    pub fragment_abs_time: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TfrfBoxDataFields {
    pub fragment_duration: u64,
    pub fragment_abs_time: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTfrf {
    pub version: u8,
    pub fragment_count: u8,
    pub flags: u32,
    pub fields: Vec<TfrfBoxDataFields>,
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum Xml360StereoMode {
    #[default]
    Monoscopic = 0,
    StereoscopicTopBottom = 1,
    StereoscopicLeftRight = 2,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxData360 {
    pub projection_mode: u32,
    pub stereo_mode: Xml360StereoMode,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSt3d {
    pub stereo_mode: u8,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mp4BoxDataPrhd {
    pub pose_yaw_degrees: f32,
    pub pose_pitch_degrees: f32,
    pub pose_roll_degrees: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataEqui {
    pub projection_bounds_top: u32,
    pub projection_bounds_bottom: u32,
    pub projection_bounds_left: u32,
    pub projection_bounds_right: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataCbmp {
    pub layout: u32,
    pub padding: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxSidxItem {
    pub referenced_size: u32,
    pub subsegment_duration: u32,
    pub reference_type: u8,
    pub starts_with_sap: u8,
    pub sap_type: u8,
    pub sap_delta_time: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSidx {
    pub version: u8,
    pub flags: u32,
    pub reference_id: u32,
    pub timescale: u32,
    pub earliest_presentation_time: u64,
    pub first_offset: u64,
    pub items: Vec<Mp4BoxSidxItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTfhd {
    pub version: u8,
    pub empty: bool,
    pub flags: u32,
    pub track_id: u32,
    pub base_data_offset: u64,
    pub sample_description_index: u32,
    pub default_sample_duration: u32,
    pub default_sample_size: u32,
    pub default_sample_flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4DescriptorTrunSample {
    pub duration: u32,
    pub size: u32,
    pub flags: u32,
    pub composition_time_offset_v0: u32,
}

impl Mp4DescriptorTrunSample {
    pub fn composition_time_offset_v1(&self) -> i32 {
        self.composition_time_offset_v0 as i32
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTrun {
    pub version: u8,
    pub flags: u32,
    pub data_offset: i32,
    pub first_sample_flags: u32,
    pub samples: Vec<Mp4DescriptorTrunSample>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTfdt {
    pub version: u8,
    pub flags: u32,
    pub base_media_decode_time: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mp4BoxDataTkhd {
    pub version: u8,
    pub flags: u32,
    pub creation_time: u64,
    pub modification_time: u64,
    pub track_id: u32,
    pub reserved: u32,
    pub duration: u64,
    pub reserved2: [u32; 2],
    pub layer: i16,
    pub alternate_group: i16,
    pub volume: i16,
    pub reserved3: u16,
    pub matrix: [i32; 9],
    pub width: u32,
    pub height: u32,
    pub rotation: f32,
    pub flip: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataLoad {
    pub start_time: u32,
    pub duration: i32,
    pub flags: u32,
    pub hints: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataMdhd {
    pub version: u8,
    pub flags: u32,
    pub creation_time: u64,
    pub modification_time: u64,
    pub timescale: u32,
    pub duration: u64,
    pub language: [u8; 3],
    pub mac_encoding: bool,
    pub quality: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataHdlr {
    pub version: u8,
    pub flags: u32,
    pub predefined: u32,
    pub handler_type: u32,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataVmhd {
    pub version: u8,
    pub flags: u32,
    pub graphics_mode: u16,
    pub opcolor: [u16; 3],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSmhd {
    pub version: u8,
    pub flags: u32,
    pub balance: i16,
    pub reserved: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataHmhd {
    pub version: u8,
    pub flags: u32,
    pub max_pdu_size: u16,
    pub avg_pdu_size: u16,
    pub max_bitrate: u32,
    pub avg_bitrate: u32,
    pub reserved: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataUrl {
    pub version: u8,
    pub flags: u32,
    pub location: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataUrn {
    pub version: u8,
    pub flags: u32,
    pub name: Option<String>,
    pub location: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataLcont {
    pub version: u8,
    pub flags: u32,
    pub entry_count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataStts {
    pub version: u8,
    pub flags: u32,
    pub sample_count: Vec<u32>,
    pub sample_delta: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataCtts {
    pub version: u8,
    pub flags: u32,
    pub sample_count: Vec<u32>,
    pub sample_offset: Vec<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataCslg {
    pub ct_to_dts_shift: i64,
    pub least_delta: i64,
    pub max_delta: i64,
    pub composition_starttime: i64,
    pub composition_endtime: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataColrNclc {
    pub primary_idx: u16,
    pub transfer_function_idx: u16,
    pub matrix_idx: u16,
    pub full_range: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataColr {
    pub colr_type: u32,
    pub nclc: Mp4BoxDataColrNclc,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataIrot {
    pub ccw_degrees: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataDvcC {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: u8,
    pub el_present: u8,
    pub bl_present: u8,
    pub bl_signal_compatibility_id: u8,
    pub md_compression: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSampleSoun {
    pub reserved1: [u8; 6],
    pub data_reference_index: u16,
    pub qt_version: u16,
    pub qt_revision_level: u16,
    pub qt_vendor: u32,
    pub channelcount: u16,
    pub samplesize: u16,
    pub compressionid: u16,
    pub reserved3: u16,
    pub sampleratehi: u16,
    pub sampleratelo: u16,
    pub sample_per_packet: u32,
    pub bytes_per_packet: u32,
    pub bytes_per_frame: u32,
    pub bytes_per_sample: u32,
    pub constbitsperchannel: u32,
    pub formatflags: u32,
    pub constbytesperaudiopacket: u32,
    pub const_lpcm_frames_per_audio_packet: u32,
    pub qt_description: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPalette {
    pub entries: usize,
    pub palette: [[u16; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSampleVide {
    pub reserved1: [u8; 6],
    pub data_reference_index: u16,
    pub qt_version: u16,
    pub qt_revision_level: u16,
    pub qt_vendor: u32,
    pub qt_temporal_quality: u32,
    pub qt_spatial_quality: u32,
    pub width: i16,
    pub height: i16,
    pub horizresolution: u32,
    pub vertresolution: u32,
    pub reserved: u32,
    pub qt_frame_count: u16,
    pub compressorname: String,
    pub depth: u16,
    pub qt_color_table: i16,
    pub palette: Option<VideoPalette>,
    pub qt_image_description: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSampleGeneric {
    pub reserved1: [u8; 6],
    pub data_reference_index: u16,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4DescriptorDecoderConfig {
    pub object_profile_indication: u8,
    pub stream_type: u8,
    pub up_stream: bool,
    pub buffer_size_db: u32,
    pub max_bitrate: u32,
    pub avg_bitrate: u32,
    pub decoder_specific_info: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4DescriptorEs {
    pub es_id: u16,
    pub stream_dependence: bool,
    pub url_flag: bool,
    pub ocr_stream: bool,
    pub stream_priority: u8,
    pub depend_on_es_id: u16,
    pub url: Option<String>,
    pub ocr_es_id: u16,
    pub dec_config_descr: Option<Mp4DescriptorDecoderConfig>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataEsds {
    pub version: u8,
    pub flags: u32,
    pub es_descriptor: Mp4DescriptorEs,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataAv1C {
    pub profile: u8,
    pub level: u8,
    pub presentation_delay: u8,
    pub av1c: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataAvcC {
    pub version: u8,
    pub profile: u8,
    pub profile_compatibility: u8,
    pub level: u8,
    pub avcc: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataVpcC {
    pub version: u8,
    pub profile: u8,
    pub level: u8,
    pub bit_depth: u8,
    pub chroma_subsampling: u8,
    pub color_primaries: u8,
    pub xfer_function: u8,
    pub matrix_coeffs: u8,
    pub fullrange: u8,
    pub codec_init_data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSmDm {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub luminance_max: u32,
    pub luminance_min: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataCoLL {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataWma2 {
    pub format: WaveFormatEx,
    pub extra: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcBitmapInfoHeader {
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
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataStrf {
    pub bmi_header: VlcBitmapInfoHeader,
    pub extra: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataAsf {
    pub stream_number: u32,
    pub packet_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mp4BoxDataSgpdEntry {
    Rap {
        num_leading_samples_known: u8,
        num_leading_samples: u8,
    },
    Roll {
        roll_distance: i16,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSgpd {
    pub version: u8,
    pub grouping_type: u32,
    pub default_sample_description_index: u32,
    pub entries: Vec<Mp4BoxDataSgpdEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSbgpEntry {
    pub sample_count: u32,
    pub group_description_index: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSbgp {
    pub version: u8,
    pub grouping_type: u32,
    pub grouping_type_parameter: u32,
    pub entries: Vec<Mp4BoxDataSbgpEntry>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoreAudioChannelDescription {
    pub channel_label: u32,
    pub channel_flags: u32,
    pub coordinates: [f32; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CoreAudioLayout {
    pub channels_layout_tag: u32,
    pub channels_bitmap: u32,
    pub descriptions: Vec<CoreAudioChannelDescription>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mp4BoxDataChan {
    pub version: u8,
    pub channels_flags: u32,
    pub layout: CoreAudioLayout,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSrat {
    pub sample_rate: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dec3Stream {
    pub fscod: u8,
    pub bsid: u8,
    pub bsmod: u8,
    pub acmod: u8,
    pub lfeon: u8,
    pub num_dep_sub: u8,
    pub chan_loc: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataDec3 {
    pub data_rate: u16,
    pub num_ind_sub: u8,
    pub streams: [Dec3Stream; 8],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataDac3 {
    pub fscod: u8,
    pub bsid: u8,
    pub bsmod: u8,
    pub acmod: u8,
    pub lfeon: u8,
    pub bitrate_code: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataDvc1 {
    pub profile_level: u8,
    pub vc1: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataFiel {
    pub flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataEnda {
    pub little_endian: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataPcmC {
    pub format_flags: u8,
    pub sample_size: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataStsz {
    pub version: u8,
    pub flags: u32,
    pub sample_size: u32,
    pub sample_count: u32,
    pub entry_size: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataStsc {
    pub version: u8,
    pub flags: u32,
    pub first_chunk: Vec<u32>,
    pub samples_per_chunk: Vec<u32>,
    pub sample_description_index: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataCo64 {
    pub version: u8,
    pub flags: u32,
    pub chunk_offset: Vec<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataStss {
    pub version: u8,
    pub flags: u32,
    pub sample_number: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataStsh {
    pub version: u8,
    pub flags: u32,
    pub shadowed_sample_number: Vec<u32>,
    pub sync_sample_number: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataStdp {
    pub version: u8,
    pub flags: u32,
    pub priority: Vec<u16>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataElstEntry {
    pub segment_duration: u64,
    pub media_time: i64,
    pub media_rate_integer: u16,
    pub media_rate_fraction: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataElst {
    pub entries: Vec<Mp4BoxDataElstEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataCprt {
    pub version: u8,
    pub flags: u32,
    pub language: [u8; 3],
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSdp {
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataRtp {
    pub description_format: u32,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTims {
    pub timescale: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTsro {
    pub offset: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTssy {
    pub reserved_timestamp_sync: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataDcom {
    pub algorithm: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataCmvd {
    pub uncompressed_size: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataRdrf {
    pub version: u8,
    pub flags: u32,
    pub ref_type: u32,
    pub ref_str: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataRmdr {
    pub version: u8,
    pub flags: u32,
    pub rate: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataRmqu {
    pub quality: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataRmvc {
    pub version: u8,
    pub flags: u32,
    pub gestalt_type: u32,
    pub val1: u32,
    pub val2: u32,
    pub check_type: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataFrma {
    pub codec_type: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSkcr {
    pub init: u32,
    pub encr: u32,
    pub decr: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataBinary {
    pub blob: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataData {
    pub wellknown_type: u32,
    pub country: u16,
    pub language: u16,
    pub blob: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4ChapterEntry {
    pub name: String,
    pub start: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataChpl {
    pub version: u8,
    pub flags: u32,
    pub chapters: Vec<Mp4ChapterEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataHmmt {
    pub chapter_start: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTrackReference {
    pub track_ids: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxKeyEntry {
    pub namespace: u32,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataKeys {
    pub entries: Vec<Mp4BoxKeyEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataIods {
    pub version: u8,
    pub flags: u32,
    pub object_descriptor: u16,
    pub od_profile_level: u8,
    pub scene_profile_level: u8,
    pub audio_profile_level: u8,
    pub visual_profile_level: u8,
    pub graphics_profile_level: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataBtrt {
    pub buffer_size: u32,
    pub max_bitrate: u32,
    pub avg_bitrate: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataPasp {
    pub horizontal_spacing: u32,
    pub vertical_spacing: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataClap {
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataMehd {
    pub version: u8,
    pub flags: u32,
    pub fragment_duration: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTrex {
    pub version: u8,
    pub flags: u32,
    pub track_id: u32,
    pub default_sample_description_index: u32,
    pub default_sample_duration: u32,
    pub default_sample_size: u32,
    pub default_sample_flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSdtp {
    pub version: u8,
    pub flags: u32,
    pub sample_table: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTsel {
    pub switch_group: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataMfro {
    pub version: u8,
    pub flags: u32,
    pub size: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataTfra {
    pub version: u8,
    pub flags: u32,
    pub track_id: u32,
    pub length_size_of_traf_num: u8,
    pub length_size_of_trun_num: u8,
    pub length_size_of_sample_num: u8,
    pub time: Vec<u64>,
    pub moof_offset: Vec<u64>,
    pub traf_number: Vec<u32>,
    pub trun_number: Vec<u32>,
    pub sample_number: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataPnot {
    pub date: u32,
    pub pnot_type: u32,
    pub index: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataSa3d {
    pub ambisonic_type: u8,
    pub ambisonic_order: u32,
    pub ambisonic_channel_ordering: u8,
    pub ambisonic_normalization: u8,
    pub num_channels: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataRefbox {
    pub from_item_id: u32,
    pub to_item_ids: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataIref {
    pub version: u8,
    pub flags: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxIlocExtent {
    pub extent_index: u64,
    pub extent_offset: u64,
    pub extent_length: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxIlocItem {
    pub item_id: u32,
    pub construction_method: u8,
    pub data_reference_index: u16,
    pub base_offset: u64,
    pub extents: Vec<Mp4BoxIlocExtent>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataIloc {
    pub offset_size: u8,
    pub length_size: u8,
    pub base_offset_size: u8,
    pub index_size: u8,
    pub items: Vec<Mp4BoxIlocItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataIinf {
    pub entry_count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataInfe {
    pub flags: u32,
    pub item_id: u32,
    pub item_protection_index: u16,
    pub item_type: u32,
    pub item_name: Option<String>,
    pub content_type: Option<String>,
    pub content_encoding: Option<String>,
    pub item_uri_type: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataPitm {
    pub item_id: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataIspe {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxIpmaAssoc {
    pub essential: bool,
    pub property_index: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxIpmaEntry {
    pub item_id: u32,
    pub assocs: Vec<Mp4BoxIpmaAssoc>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4BoxDataIpma {
    pub entries: Vec<Mp4BoxIpmaEntry>,
}

/// Typed payload for an `Mp4Box`.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Mp4BoxData {
    #[default]
    None,
    Ftyp(Mp4BoxDataFtyp),
    Mvhd(Mp4BoxDataMvhd),
    Mfhd(Mp4BoxDataMfhd),
    Tfxd(Mp4BoxDataTfxd),
    Tfrf(Mp4BoxDataTfrf),
    Xml360(Mp4BoxData360),
    St3d(Mp4BoxDataSt3d),
    Prhd(Mp4BoxDataPrhd),
    Equi(Mp4BoxDataEqui),
    Cbmp(Mp4BoxDataCbmp),
    Sidx(Mp4BoxDataSidx),
    Tfhd(Mp4BoxDataTfhd),
    Trun(Mp4BoxDataTrun),
    Tfdt(Mp4BoxDataTfdt),
    Tkhd(Mp4BoxDataTkhd),
    Load(Mp4BoxDataLoad),
    Mdhd(Mp4BoxDataMdhd),
    Hdlr(Mp4BoxDataHdlr),
    Vmhd(Mp4BoxDataVmhd),
    Smhd(Mp4BoxDataSmhd),
    Hmhd(Mp4BoxDataHmhd),
    Url(Mp4BoxDataUrl),
    Urn(Mp4BoxDataUrn),
    Lcont(Mp4BoxDataLcont),
    Stts(Mp4BoxDataStts),
    Ctts(Mp4BoxDataCtts),
    Cslg(Mp4BoxDataCslg),
    Esds(Mp4BoxDataEsds),
    Av1C(Mp4BoxDataAv1C),
    AvcC(Mp4BoxDataAvcC),
    VpcC(Mp4BoxDataVpcC),
    SmDm(Mp4BoxDataSmDm),
    CoLL(Mp4BoxDataCoLL),
    Wma2(Mp4BoxDataWma2),
    Strf(Mp4BoxDataStrf),
    Asf(Mp4BoxDataAsf),
    Sbgp(Mp4BoxDataSbgp),
    Sgpd(Mp4BoxDataSgpd),
    Chan(Mp4BoxDataChan),
    Srat(Mp4BoxDataSrat),
    Dec3(Mp4BoxDataDec3),
    Dac3(Mp4BoxDataDac3),
    Dvc1(Mp4BoxDataDvc1),
    Fiel(Mp4BoxDataFiel),
    Enda(Mp4BoxDataEnda),
    PcmC(Mp4BoxDataPcmC),
    SampleSoun(Mp4BoxDataSampleSoun),
    SampleVide(Mp4BoxDataSampleVide),
    SampleGeneric(Mp4BoxDataSampleGeneric),
    Stsz(Mp4BoxDataStsz),
    Stsc(Mp4BoxDataStsc),
    Sdp(Mp4BoxDataSdp),
    Rtp(Mp4BoxDataRtp),
    Tims(Mp4BoxDataTims),
    Tsro(Mp4BoxDataTsro),
    Tssy(Mp4BoxDataTssy),
    Co64(Mp4BoxDataCo64),
    Stss(Mp4BoxDataStss),
    Stsh(Mp4BoxDataStsh),
    Stdp(Mp4BoxDataStdp),
    Elst(Mp4BoxDataElst),
    Cprt(Mp4BoxDataCprt),
    Dcom(Mp4BoxDataDcom),
    Cmvd(Mp4BoxDataCmvd),
    Rdrf(Mp4BoxDataRdrf),
    Rmdr(Mp4BoxDataRmdr),
    Rmqu(Mp4BoxDataRmqu),
    Rmvc(Mp4BoxDataRmvc),
    Frma(Mp4BoxDataFrma),
    Skcr(Mp4BoxDataSkcr),
    Binary(Mp4BoxDataBinary),
    Data(Mp4BoxDataData),
    Chpl(Mp4BoxDataChpl),
    Hmmt(Mp4BoxDataHmmt),
    TrackReference(Mp4BoxDataTrackReference),
    Keys(Mp4BoxDataKeys),
    Colr(Mp4BoxDataColr),
    Irot(Mp4BoxDataIrot),
    DvcC(Mp4BoxDataDvcC),
    Iods(Mp4BoxDataIods),
    Btrt(Mp4BoxDataBtrt),
    Pasp(Mp4BoxDataPasp),
    Clap(Mp4BoxDataClap),
    Mehd(Mp4BoxDataMehd),
    Trex(Mp4BoxDataTrex),
    Sdtp(Mp4BoxDataSdtp),
    Tsel(Mp4BoxDataTsel),
    Mfro(Mp4BoxDataMfro),
    Tfra(Mp4BoxDataTfra),
    Pnot(Mp4BoxDataPnot),
    Sa3d(Mp4BoxDataSa3d),
    Refbox(Mp4BoxDataRefbox),
    Iref(Mp4BoxDataIref),
    Iloc(Mp4BoxDataIloc),
    Iinf(Mp4BoxDataIinf),
    Infe(Mp4BoxDataInfe),
    Pitm(Mp4BoxDataPitm),
    Ispe(Mp4BoxDataIspe),
    Ipma(Mp4BoxDataIpma),
}

// ---------------------------------------------------------------------------
// Box & Tree Representation
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Mp4BoxId(pub usize);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BoxFlags {
    pub incomplete: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Mp4Box {
    pub pos: u64,
    pub box_type: u32,
    pub short_size: u32,
    pub handler: u32,
    pub index: u32,
    pub flags: BoxFlags,
    pub uuid: Uuid16,
    pub size: u64,
    pub father: Option<Mp4BoxId>,
    pub children: Vec<Mp4BoxId>,
    pub data: Mp4BoxData,
}

impl Mp4Box {
    pub fn header_size(&self) -> usize {
        8 + if self.short_size == 1 { 8 } else { 0 } + if self.box_type == ATOM_UUID { 16 } else { 0 }
    }

    pub fn is_type_ascii(&self) -> bool {
        (self.box_type & 0xFF) != 0xA9
    }
}

/// Arena-backed MP4 box tree providing safe parent (`..`), root (`/`), and sibling navigation.
#[derive(Debug, Clone, Default)]
pub struct Mp4BoxTree {
    nodes: Vec<Option<Mp4Box>>,
}

impl Mp4BoxTree {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn alloc_box(&mut self, box_type: u32) -> Mp4BoxId {
        let id = Mp4BoxId(self.nodes.len());
        self.nodes.push(Some(Mp4Box {
            box_type,
            ..Mp4Box::default()
        }));
        id
    }

    fn insert_box(&mut self, b: Mp4Box) -> Mp4BoxId {
        let id = Mp4BoxId(self.nodes.len());
        self.nodes.push(Some(b));
        id
    }

    pub fn get(&self, id: Mp4BoxId) -> Option<&Mp4Box> {
        self.nodes.get(id.0).and_then(|o| o.as_ref())
    }

    pub fn get_mut(&mut self, id: Mp4BoxId) -> Option<&mut Mp4Box> {
        self.nodes.get_mut(id.0).and_then(|o| o.as_mut())
    }

    /// Attaches `child` to `parent` (`MP4_BoxAddChild`).
    pub fn add_child(&mut self, parent: Mp4BoxId, child: Mp4BoxId) {
        if let Some(c) = self.get_mut(child) {
            c.father = Some(parent);
        }
        if let Some(p) = self.get_mut(parent) {
            if !p.children.contains(&child) {
                p.children.push(child);
            }
        }
    }

    /// Extracts first child of `parent` matching `box_type`, detaching it (`MP4_BoxExtract`).
    pub fn extract_child(&mut self, parent: Mp4BoxId, box_type: u32) -> Option<Mp4BoxId> {
        let pos = self.get(parent).and_then(|p| {
            p.children
                .iter()
                .position(|&cid| self.get(cid).is_some_and(|c| c.box_type == box_type))
        })?;
        let cid = self.get_mut(parent)?.children.remove(pos);
        if let Some(c) = self.get_mut(cid) {
            c.father = None;
        }
        Some(cid)
    }

    /// Frees a box and its descendants (`MP4_BoxFree`).
    pub fn free_box(&mut self, id: Mp4BoxId) {
        if let Some(parent) = self.get(id).and_then(|b| b.father) {
            if let Some(p) = self.get_mut(parent) {
                p.children.retain(|&c| c != id);
            }
        }
        self.free_subtree(id);
    }

    fn free_subtree(&mut self, id: Mp4BoxId) {
        let children = self
            .get_mut(id)
            .map(|b| std::mem::take(&mut b.children))
            .unwrap_or_default();
        for cid in children {
            self.free_subtree(cid);
        }
        if let Some(slot) = self.nodes.get_mut(id.0) {
            *slot = None;
        }
    }

    fn get_depth(&self, mut id: Mp4BoxId) -> usize {
        let mut depth = 0usize;
        while let Some(b) = self.get(id) {
            depth += 1;
            match b.father {
                Some(f) => id = f,
                None => break,
            }
        }
        depth
    }

    fn offset_up(&mut self, id: Mp4BoxId, offset: u64) {
        let children = match self.get_mut(id) {
            Some(b) => {
                b.pos = b.pos.saturating_add(offset);
                b.children.clone()
            }
            None => return,
        };
        for cid in children {
            self.offset_up(cid, offset);
        }
    }

    /// Resolves a relative or root-anchored path (`MP4_BoxGet`).
    ///
    /// Supports `/`, `.`, `..`, `fourcc`, `fourcc[index]`, and `[index]`.
    pub fn box_get(&self, start: Mp4BoxId, path: &str) -> Option<Mp4BoxId> {
        if path.is_empty() {
            return None;
        }
        let mut cur = Some(start);
        let mut rest = path;
        while let Some(node_id) = cur {
            let Some((token_opt, number, next_rest)) = get_token(rest) else {
                return None;
            };
            rest = next_rest;
            let Some(token) = token_opt else {
                break;
            };

            if token == "/" {
                let mut root = node_id;
                while let Some(b) = self.get(root) {
                    if b.box_type == ATOM_ROOT {
                        break;
                    }
                    match b.father {
                        Some(f) => root = f,
                        None => {
                            cur = None;
                            break;
                        }
                    }
                }
                if cur.is_some() {
                    cur = if self.get(root).is_some_and(|b| b.box_type == ATOM_ROOT) {
                        Some(root)
                    } else {
                        None
                    };
                }
            } else if token == "." {
                // stay at current node
            } else if token == ".." {
                cur = self.get(node_id).and_then(|b| b.father);
            } else {
                let bytes = token.as_bytes();
                let fourcc = if bytes.is_empty() {
                    0
                } else if bytes.len() == 4 {
                    vlc_fourcc(bytes[0], bytes[1], bytes[2], bytes[3])
                } else {
                    return None;
                };

                let mut remaining = number;
                let mut found = None;
                if let Some(parent) = self.get(node_id) {
                    for &cid in &parent.children {
                        if let Some(child) = self.get(cid) {
                            if fourcc != 0 && child.box_type != fourcc {
                                continue;
                            }
                            if remaining == 0 {
                                found = Some(cid);
                                break;
                            }
                            remaining -= 1;
                        }
                    }
                }
                cur = found;
            }
        }
        cur
    }

    /// Counts matching boxes from the box resolved by `path` onward (`MP4_BoxCount`).
    pub fn box_count(&self, start: Mp4BoxId, path: &str) -> usize {
        let Some(first_id) = self.box_get(start, path) else {
            return 0;
        };
        let Some(first_box) = self.get(first_id) else {
            return 0;
        };
        let target_type = first_box.box_type;
        let Some(parent_id) = first_box.father else {
            return 1;
        };
        let Some(parent) = self.get(parent_id) else {
            return 1;
        };
        let Some(pos) = parent.children.iter().position(|&c| c == first_id) else {
            return 1;
        };
        parent.children[pos..]
            .iter()
            .filter(|&&cid| self.get(cid).is_some_and(|c| c.box_type == target_type))
            .count()
    }

    /// Dumps the box tree structure as human-readable lines (`MP4_BoxDumpStructure`).
    pub fn dump_structure(&self, id: Mp4BoxId) -> Vec<String> {
        let mut out = Vec::new();
        self.dump_structure_internal(id, 0, &mut out);
        out
    }

    fn dump_structure_internal(&self, id: Mp4BoxId, level: usize, out: &mut Vec<String>) {
        let Some(b) = self.get(id) else {
            return;
        };
        let mut displayed = b.box_type.to_le_bytes();
        if !b.is_type_ascii() {
            displayed[0] = b'c';
        }
        let fcc_str = VlcFourcc::from_bytes(displayed).to_string();

        if level == 0 {
            out.push(format!("dumping root Box \"{fcc_str}\""));
        } else {
            if level >= 127 {
                return;
            }
            let mut prefix = String::new();
            for _ in 0..level {
                prefix.push_str("|   ");
            }
            let incomplete = if b.flags.incomplete { " (????)" } else { "" };
            out.push(format!(
                "{prefix}+ {fcc_str} size {} offset {}{incomplete}",
                b.size, b.pos
            ));
        }

        for &cid in &b.children {
            self.dump_structure_internal(cid, level + 1, out);
        }
    }
}

/// Tokenizes one path segment from `path`, mirroring `get_token`.
fn get_token(path: &str) -> Option<(Option<&str>, usize, &str)> {
    if path.is_empty() {
        return Some((None, 0, ""));
    }
    let len = match path.find(['/', '[']) {
        Some(0) if path.starts_with('/') => 1,
        Some(idx) => idx,
        None => path.len(),
    };
    let token = &path[..len];
    let mut rest = &path[len..];

    let number = if let Some(after_bracket) = rest.strip_prefix('[') {
        let close = after_bracket.find(']')?;
        let num_str = &after_bracket[..close];
        if num_str.is_empty() {
            return None;
        }
        let parsed = num_str.parse::<usize>().ok()?;
        rest = &after_bracket[close + 1..];
        parsed
    } else {
        0
    };

    rest = rest.trim_start_matches('/');
    Some((Some(token), number, rest))
}

// ---------------------------------------------------------------------------
// Header Peeking & Container Reading
// ---------------------------------------------------------------------------

/// Peeks box header at current stream position (`MP4_PeekBoxHeader`).
pub fn mp4_peek_box_header<S: Mp4Stream + ?Sized>(stream: &mut S) -> Option<Mp4Box> {
    let pos = stream.tell();
    let peek = stream.peek(32).ok()?;
    if peek.len() < 8 {
        return None;
    }

    let mut cur = ByteCursor::new(peek);
    let short_size = cur.get_u32_be();
    let box_type = cur.get_fourcc();

    let size = if short_size == 1 {
        if cur.remaining() < 8 {
            return None;
        }
        cur.get_u64_be()
    } else {
        short_size as u64
    };

    if u64::MAX - size < pos {
        return None;
    }

    let mut uuid = [0u8; 16];
    if box_type == ATOM_UUID {
        if cur.remaining() < 16 {
            return None;
        }
        let bytes = cur.get_bytes(16)?;
        uuid.copy_from_slice(&bytes);
    }

    Some(Mp4Box {
        pos,
        box_type,
        short_size,
        uuid,
        size,
        ..Mp4Box::default()
    })
}

fn mp4_readbox_enter_common<S: Mp4Stream + ?Sized>(
    stream: &mut S,
    box_info: &Mp4Box,
    read_size: u64,
) -> Option<Vec<u8>> {
    let header_size = box_info.header_size() as u64;
    if read_size < header_size {
        return None;
    }
    let len = usize::try_from(read_size).ok()?;
    read_exact_vec(stream, len)
}

fn mp4_readbox_enter_partial<S: Mp4Stream + ?Sized>(
    stream: &mut S,
    box_info: &Mp4Box,
    max_read: u64,
) -> Option<Vec<u8>> {
    let read_size = max_read.min(box_info.size);
    mp4_readbox_enter_common(stream, box_info, read_size)
}

fn mp4_readbox_enter<S: Mp4Stream + ?Sized>(stream: &mut S, box_info: &Mp4Box) -> Option<Vec<u8>> {
    mp4_readbox_enter_common(stream, box_info, box_info.size)
}

fn read_quicktime_palette(cur: &mut ByteCursor<'_>) -> Option<VideoPalette> {
    let v = cur.get_u32_be();
    if v != 0 {
        return None;
    }
    let _flags = cur.get_u16_be();
    let count_minus_1 = cur.get_u16_be();
    if count_minus_1 == u16::MAX {
        return None;
    }
    let colors_count = (count_minus_1 as usize) + 1;
    if colors_count > VIDEO_PALETTE_COLORS_MAX || cur.remaining() < colors_count * 8 {
        return None;
    }
    let mut pal = VideoPalette {
        entries: colors_count,
        palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
    };
    for i in 0..colors_count {
        cur.skip(2);
        pal.palette[i][0] = cur.get_u16_be();
        pal.palette[i][1] = cur.get_u16_be();
        pal.palette[i][2] = cur.get_u16_be();
        pal.palette[i][3] = 0xFF;
    }
    Some(pal)
}

fn mp4_read_length_descriptor(cur: &mut ByteCursor<'_>) -> Option<u64> {
    let mut value: u64 = 0;
    loop {
        if cur.remaining() == 0 || value > (u64::MAX >> 7) {
            return None;
        }
        let b = cur.get_u8();
        value = (value << 7) + ((b & 0x7f) as u64);
        if (b & 0x80) == 0 {
            break;
        }
    }
    Some(value)
}

fn mp4_read_box_container_raw_in_box(
    tree: &mut Mp4BoxTree,
    container_id: Mp4BoxId,
    slice: &[u8],
    offset: u64,
) -> bool {
    let prev_count = match tree.get(container_id) {
        Some(b) => b.children.len(),
        None => return false,
    };
    let mut substream = MemoryStream::new(slice);
    mp4_read_box_container_children(tree, &mut substream, container_id, &[]);
    let new_children: Vec<Mp4BoxId> = tree
        .get(container_id)
        .map(|b| b.children[prev_count..].to_vec())
        .unwrap_or_default();
    for cid in new_children {
        tree.offset_up(cid, offset);
    }
    true
}

fn mp4_read_box_allocate_check<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    father_id: Option<Mp4BoxId>,
) -> Option<Mp4BoxId> {
    let mut peekbox = mp4_peek_box_header(stream)?;
    if let Some(fid) = father_id {
        if let Some(father) = tree.get(fid) {
            if father.size > 0 && father.pos + father.size < peekbox.pos + peekbox.size {
                return None;
            }
        }
    }
    if peekbox.size == 0 {
        return None;
    }
    peekbox.father = father_id;
    Some(tree.insert_box(peekbox))
}

fn mp4_read_box_using<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    father_id: Mp4BoxId,
    read_fn: BoxReaderFn<S>,
) -> Option<Mp4BoxId> {
    let box_id = mp4_read_box_allocate_check(tree, stream, Some(father_id))?;
    let end = tree.get(box_id).map(|b| b.pos + b.size).unwrap_or(0);
    if !read_fn(tree, stream, box_id) {
        tree.free_box(box_id);
        let _ = mp4_seek(stream, end);
        return None;
    }
    Some(box_id)
}

fn mp4_read_box<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    father_id: Option<Mp4BoxId>,
) -> Option<Mp4BoxId> {
    let box_id = mp4_read_box_allocate_check(tree, stream, father_id)?;
    let end = tree.get(box_id).map(|b| b.pos + b.size).unwrap_or(0);
    if mp4_box_read_specific(tree, stream, box_id, father_id).is_err() {
        tree.free_box(box_id);
        let _ = mp4_seek(stream, end);
        return None;
    }
    Some(box_id)
}

fn mp4_read_box_restricted<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    father_id: Mp4BoxId,
    stop_before: &[u32],
    restriction_hit: &mut bool,
) -> Option<Mp4BoxId> {
    let mut peekbox = mp4_peek_box_header(stream)?;
    if peekbox.size < 8 {
        return None;
    }
    if stop_before.contains(&peekbox.box_type) {
        *restriction_hit = true;
        return None;
    }
    if let Some(father) = tree.get(father_id) {
        if father.size > 0 && peekbox.size + peekbox.pos > father.size + father.pos {
            return None;
        }
    }
    peekbox.father = Some(father_id);
    let next_pos = peekbox.pos + peekbox.size;
    let mut box_id = Some(tree.insert_box(peekbox));

    if let Some(bid) = box_id {
        if mp4_box_read_specific(tree, stream, bid, Some(father_id)).is_err() {
            tree.free_box(bid);
            box_id = None;
        }
    }

    if stream.tell() < next_pos {
        let _ = mp4_seek(stream, next_pos - 1);
        let _ = mp4_seek(stream, next_pos);
        if stream.tell() < next_pos - 1 {
            if let Some(bid) = box_id.take() {
                tree.free_box(bid);
            }
        }
    }

    if let Some(bid) = box_id {
        tree.add_child(father_id, bid);
    }
    box_id
}

fn mp4_read_box_container_children_indexed<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    container_id: Mp4BoxId,
    stop_list: &[u32],
    exclude_list: &[u32],
    indexed: bool,
) -> bool {
    let (c_size, c_pos, has_father) = match tree.get(container_id) {
        Some(c) => (c.size, c.pos, c.father.is_some()),
        None => return false,
    };

    let min_child = if indexed { 16 } else { 8 };
    if (c_size != 0 || has_father) && stream.tell() + min_child > c_pos + c_size {
        return false;
    }

    if tree.get_depth(container_id) > MP4_DEPTH_MAX {
        return true;
    }

    let mut last_pos = 0u64;
    let end = c_pos + c_size;
    let mut on_exclude = false;

    loop {
        if c_size != 0 && stream.tell() + min_child >= end {
            break;
        }

        let mut index = 0u32;
        if indexed {
            let Some(hdr) = read_exact_vec(stream, 8) else {
                break;
            };
            index = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
        }

        on_exclude = false;
        let p_box = mp4_read_box_restricted(tree, stream, container_id, exclude_list, &mut on_exclude);
        let mut should_continue = false;

        if let Some(bid) = p_box {
            should_continue = true;
            if let Some(b) = tree.get_mut(bid) {
                b.index = index;
                if stop_list.contains(&b.box_type) {
                    return true;
                }
            }
        }

        let tell = stream.tell();
        if c_size != 0 && tell >= end {
            break;
        }

        if p_box.is_none() {
            if last_pos == tell {
                break;
            }
            last_pos = tell;
            should_continue = true;
        }

        if !should_continue {
            break;
        }
    }

    if !on_exclude && c_size != 0 && stream.tell() != end {
        let _ = mp4_seek(stream, end);
    }

    true
}

pub fn mp4_read_box_container_restricted<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    container_id: Mp4BoxId,
    stop_list: &[u32],
    exclude_list: &[u32],
) -> bool {
    mp4_read_box_container_children_indexed(tree, stream, container_id, stop_list, exclude_list, false)
}

pub fn mp4_read_box_container_children<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    container_id: Mp4BoxId,
    stop_list: &[u32],
) -> bool {
    mp4_read_box_container_children_indexed(tree, stream, container_id, stop_list, &[], false)
}

fn mp4_read_box_container<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    container_id: Mp4BoxId,
) -> bool {
    let Some(c) = tree.get(container_id) else {
        return false;
    };
    let h_size = c.header_size() as u64;
    if c.size != 0 && c.size <= h_size + 8 {
        return true;
    }
    if mp4_seek(stream, c.pos + h_size).is_err() {
        return false;
    }
    mp4_read_box_container_children(tree, stream, container_id, &[])
}

// ---------------------------------------------------------------------------
// Specific Box Readers
// ---------------------------------------------------------------------------

fn mp4_read_box_skip<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let (father_is_root, is_free, header_size) = match tree.get(box_id) {
        Some(b) => {
            let father_root = b
                .father
                .and_then(|fid| tree.get(fid))
                .is_some_and(|f| f.box_type == ATOM_ROOT);
            (father_root, b.box_type == ATOM_FREE, b.header_size() + 4)
        }
        None => return false,
    };

    if father_is_root && is_free {
        let Ok(peek) = stream.peek(44) else {
            return false;
        };
        if peek.len() < header_size {
            return false;
        }
        let rem = &peek[header_size..];
        if rem.len() >= 8 {
            let fcc = vlc_fourcc(rem[0], rem[1], rem[2], rem[3]);
            if fcc == ATOM_CMOV || fcc == ATOM_MVHD {
                if let Some(b) = tree.get_mut(box_id) {
                    b.box_type = ATOM_FOOV;
                }
                return mp4_read_box_container(tree, stream, box_id);
            }
        }
    }
    true
}

fn mp4_read_box_mdia<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    container_id: Mp4BoxId,
) -> bool {
    let Some(c) = tree.get(container_id) else {
        return false;
    };
    let h_size = c.header_size() as u64;
    if c.size != 0 && c.size <= h_size + 8 {
        return true;
    }
    if mp4_seek(stream, c.pos + h_size).is_err() {
        return false;
    }
    let ret = mp4_read_box_container_children(tree, stream, container_id, &[]);
    if let Some(stsd_id) = tree.box_get(container_id, "minf/stbl/stsd") {
        if let Some(stsd) = tree.get(stsd_id) {
            if stsd.handler == 0 {
                let stsd_pos = stsd.pos;
                let stsd_father = stsd.father;
                if mp4_seek(stream, stsd_pos).is_ok() {
                    let _ = mp4_box_read_specific(tree, stream, stsd_id, stsd_father);
                }
            }
        }
    }
    ret
}

fn mp4_read_box_ilst<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let Some(b) = tree.get(box_id) else {
        return false;
    };
    if b.size < 8 || stream.skip(8).is_err() {
        return false;
    }

    let mut handler = b.handler;
    if handler == 0 {
        if let Some(fid) = b.father {
            if let Some(father) = tree.get(fid) {
                for &sib_id in &father.children {
                    if let Some(sib) = tree.get(sib_id) {
                        if sib.box_type == ATOM_HDLR {
                            if let Mp4BoxData::Hdlr(ref h) = sib.data {
                                handler = h.handler_type;
                                break;
                            }
                        }
                    }
                }
            }
        }
        if let Some(b_mut) = tree.get_mut(box_id) {
            b_mut.handler = handler;
        }
    }

    match handler {
        0 => false,
        HANDLER_MDTA => mp4_read_box_container_children_indexed(tree, stream, box_id, &[], &[], true),
        HANDLER_MDIR => mp4_read_box_container_children(tree, stream, box_id, &[]),
        _ => false,
    }
}

fn mp4_read_box_ftyp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let major_brand = cur.get_fourcc();
    let minor_version = cur.get_u32_be();
    let count = cur.remaining() / 4;
    let mut compatible_brands = Vec::with_capacity(count);
    for _ in 0..count {
        compatible_brands.push(cur.get_fourcc());
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Ftyp(Mp4BoxDataFtyp {
            major_brand,
            minor_version,
            compatible_brands,
        });
    }
    true
}

fn mp4_read_box_mvhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let (creation_time, modification_time, timescale, duration) = if version != 0 {
        (cur.get_u64_be(), cur.get_u64_be(), cur.get_u32_be(), cur.get_u64_be())
    } else {
        (
            cur.get_u32_be() as u64,
            cur.get_u32_be() as u64,
            cur.get_u32_be(),
            cur.get_u32_be() as u64,
        )
    };
    let rate = cur.get_u32_be() as i32;
    let volume = cur.get_u16_be() as i16;
    let reserved1 = cur.get_u16_be();
    let reserved2 = [cur.get_u32_be(), cur.get_u32_be()];
    let mut matrix = [0i32; 9];
    for m in &mut matrix {
        *m = cur.get_u32_be() as i32;
    }
    let mut predefined = [0u32; 6];
    for p in &mut predefined {
        *p = cur.get_u32_be();
    }
    let next_track_id = cur.get_u32_be();

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Mvhd(Mp4BoxDataMvhd {
            version,
            flags,
            creation_time,
            modification_time,
            timescale,
            duration,
            rate,
            volume,
            reserved1,
            reserved2,
            matrix,
            predefined,
            next_track_id,
        });
    }
    true
}

fn mp4_read_box_mfhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let sequence_number = cur.get_u32_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Mfhd(Mp4BoxDataMfhd {
            version,
            flags,
            sequence_number,
        });
    }
    true
}

fn mp4_read_box_tfxd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let (fragment_abs_time, fragment_duration) = if version == 0 {
        (cur.get_u32_be() as u64, cur.get_u32_be() as u64)
    } else {
        (cur.get_u64_be(), cur.get_u64_be())
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tfxd(Mp4BoxDataTfxd {
            version,
            flags,
            fragment_duration,
            fragment_abs_time,
        });
    }
    true
}

fn mp4_read_box_tfrf<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let fragment_count = cur.get_u8();
    let mut fields = Vec::with_capacity(fragment_count as usize);
    for _ in 0..fragment_count {
        let (abs_time, dur) = if version == 0 {
            (cur.get_u32_be() as u64, cur.get_u32_be() as u64)
        } else {
            (cur.get_u64_be(), cur.get_u64_be())
        };
        fields.push(TfrfBoxDataFields {
            fragment_duration: dur,
            fragment_abs_time: abs_time,
        });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tfrf(Mp4BoxDataTfrf {
            version,
            fragment_count,
            flags,
            fields,
        });
    }
    true
}

fn mp4_read_box_xml360<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let rdf_lower = String::from_utf8_lossy(&buf[b.header_size()..]).to_ascii_lowercase();
    let mut data = Mp4BoxData360::default();
    if rdf_lower.contains("gspherical:spherical") {
        data.projection_mode = PROJECTION_MODE_EQUIRECTANGULAR;
    }
    if rdf_lower.contains("left-right") {
        data.stereo_mode = Xml360StereoMode::StereoscopicLeftRight;
    }
    if rdf_lower.contains("top-bottom") {
        data.stereo_mode = Xml360StereoMode::StereoscopicTopBottom;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Xml360(data);
    }
    true
}

fn mp4_read_box_st3d<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    if version != 0 {
        return false;
    }
    cur.skip(3);
    let stereo_mode = cur.get_u8();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::St3d(Mp4BoxDataSt3d { stereo_mode });
    }
    true
}

fn mp4_read_box_prhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.get_u8() != 0 {
        return false;
    }
    cur.skip(3);
    let yaw = (cur.get_u32_be() as i32 as f32) / 65536.0;
    let pitch = (cur.get_u32_be() as i32 as f32) / 65536.0;
    let roll = (cur.get_u32_be() as i32 as f32) / 65536.0;
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Prhd(Mp4BoxDataPrhd {
            pose_yaw_degrees: yaw,
            pose_pitch_degrees: pitch,
            pose_roll_degrees: roll,
        });
    }
    true
}

fn mp4_read_box_equi<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.get_u8() != 0 {
        return false;
    }
    cur.skip(3);
    let data = Mp4BoxDataEqui {
        projection_bounds_top: cur.get_u32_be(),
        projection_bounds_bottom: cur.get_u32_be(),
        projection_bounds_left: cur.get_u32_be(),
        projection_bounds_right: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Equi(data);
    }
    true
}

fn mp4_read_box_cbmp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.get_u8() != 0 {
        return false;
    }
    cur.skip(3);
    let data = Mp4BoxDataCbmp {
        layout: cur.get_u32_be(),
        padding: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Cbmp(data);
    }
    true
}

fn mp4_read_box_sidx<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let reference_id = cur.get_u32_be();
    let timescale = cur.get_u32_be();
    let (earliest_presentation_time, first_offset) = if version == 0 {
        (cur.get_u32_be() as u64, cur.get_u32_be() as u64)
    } else {
        (cur.get_u64_be(), cur.get_u64_be())
    };
    cur.skip(2);
    let count = cur.get_u16_be();
    if 12usize * (count as usize) > cur.remaining() {
        return false;
    }
    let mut items = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let tmp1 = cur.get_u32_be();
        let subsegment_duration = cur.get_u32_be();
        let tmp2 = cur.get_u32_be();
        items.push(Mp4BoxSidxItem {
            reference_type: (tmp1 >> 31) as u8,
            referenced_size: tmp1 & 0x7fff_ffff,
            subsegment_duration,
            starts_with_sap: (tmp2 >> 31) as u8,
            sap_type: ((tmp2 >> 24) & 0x70) as u8,
            sap_delta_time: tmp2 & 0x0fff_ffff,
        });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Sidx(Mp4BoxDataSidx {
            version,
            flags,
            reference_id,
            timescale,
            earliest_presentation_time,
            first_offset,
            items,
        });
    }
    true
}

fn mp4_read_box_tfhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    if version != 0 {
        return false;
    }
    let track_id = cur.get_u32_be();
    let empty = (flags & MP4_TFHD_DURATION_IS_EMPTY) != 0;
    let base_data_offset = if (flags & MP4_TFHD_BASE_DATA_OFFSET) != 0 {
        cur.get_u64_be()
    } else {
        0
    };
    let sample_description_index = if (flags & MP4_TFHD_SAMPLE_DESC_INDEX) != 0 {
        cur.get_u32_be()
    } else {
        0
    };
    let default_sample_duration = if (flags & MP4_TFHD_DFLT_SAMPLE_DURATION) != 0 {
        cur.get_u32_be()
    } else {
        0
    };
    let default_sample_size = if (flags & MP4_TFHD_DFLT_SAMPLE_SIZE) != 0 {
        cur.get_u32_be()
    } else {
        0
    };
    let default_sample_flags = if (flags & MP4_TFHD_DFLT_SAMPLE_FLAGS) != 0 {
        cur.get_u32_be()
    } else {
        0
    };

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tfhd(Mp4BoxDataTfhd {
            version,
            empty,
            flags,
            track_id,
            base_data_offset,
            sample_description_index,
            default_sample_duration,
            default_sample_size,
            default_sample_flags,
        });
    }
    true
}

fn mp4_read_box_trun<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.get_u32_be();
    let data_offset = if (flags & MP4_TRUN_DATA_OFFSET) != 0 {
        cur.get_u32_be() as i32
    } else {
        0
    };
    let first_sample_flags = if (flags & MP4_TRUN_FIRST_FLAGS) != 0 {
        cur.get_u32_be()
    } else {
        0
    };

    let entry_fields = ((flags & MP4_TRUN_SAMPLE_DURATION) != 0) as u64
        + ((flags & MP4_TRUN_SAMPLE_SIZE) != 0) as u64
        + ((flags & MP4_TRUN_SAMPLE_FLAGS) != 0) as u64
        + ((flags & MP4_TRUN_SAMPLE_TIME_OFFSET) != 0) as u64;
    if entry_fields * 4 * (count as u64) > (cur.remaining() as u64) {
        return false;
    }

    let mut samples = Vec::with_capacity((count as usize).min(4096));
    for _ in 0..count {
        let duration = if (flags & MP4_TRUN_SAMPLE_DURATION) != 0 {
            cur.get_u32_be()
        } else {
            0
        };
        let size = if (flags & MP4_TRUN_SAMPLE_SIZE) != 0 {
            cur.get_u32_be()
        } else {
            0
        };
        let sflags = if (flags & MP4_TRUN_SAMPLE_FLAGS) != 0 {
            cur.get_u32_be()
        } else {
            0
        };
        let cto = if (flags & MP4_TRUN_SAMPLE_TIME_OFFSET) != 0 {
            cur.get_u32_be()
        } else {
            0
        };
        samples.push(Mp4DescriptorTrunSample {
            duration,
            size,
            flags: sflags,
            composition_time_offset_v0: cto,
        });
    }

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Trun(Mp4BoxDataTrun {
            version,
            flags,
            data_offset,
            first_sample_flags,
            samples,
        });
    }
    true
}

fn mp4_read_box_tfdt<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 8 {
        return false;
    }
    let (version, flags) = cur.get_version_flags();
    let base_media_decode_time = match version {
        0 => cur.get_u32_be() as u64,
        1 => cur.get_u64_be(),
        _ => return false,
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tfdt(Mp4BoxDataTfdt {
            version,
            flags,
            base_media_decode_time,
        });
    }
    true
}

fn mp4_read_box_tkhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let (creation_time, modification_time, track_id, reserved, duration) = if version != 0 {
        (
            cur.get_u64_be(),
            cur.get_u64_be(),
            cur.get_u32_be(),
            cur.get_u32_be(),
            cur.get_u64_be(),
        )
    } else {
        (
            cur.get_u32_be() as u64,
            cur.get_u32_be() as u64,
            cur.get_u32_be(),
            cur.get_u32_be(),
            cur.get_u32_be() as u64,
        )
    };
    let reserved2 = [cur.get_u32_be(), cur.get_u32_be()];
    let layer = cur.get_u16_be() as i16;
    let alternate_group = cur.get_u16_be() as i16;
    let volume = cur.get_u16_be() as i16;
    let reserved3 = cur.get_u16_be();
    let mut matrix = [0i32; 9];
    for m in &mut matrix {
        *m = cur.get_u32_be() as i32;
    }
    let width = cur.get_u32_be();
    let height = cur.get_u32_be();

    let mut flip = 0i32;
    let det = (matrix[0] as i64) * (matrix[4] as i64) - (matrix[1] as i64) * (matrix[3] as i64);
    if det < 0 {
        const FLIP: [i32; 3] = [-1, 1, 1];
        for j in 0..9 {
            matrix[j] = matrix[j].wrapping_mul(FLIP[j % 3]);
        }
        flip = 1;
    }

    let sx = (conv_fx(matrix[0]).powi(2) + conv_fx(matrix[3]).powi(2)).sqrt();
    let sy = (conv_fx(matrix[1]).powi(2) + conv_fx(matrix[4]).powi(2)).sqrt();
    let mut rotation = 0.0f64;
    if sx > 0.0 && sy > 0.0 {
        rotation = (conv_fx(matrix[1]) / sy)
            .atan2(conv_fx(matrix[0]) / sx)
            .to_degrees();
        if rotation < 0.0 {
            rotation += 360.0;
        }
    }

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tkhd(Mp4BoxDataTkhd {
            version,
            flags,
            creation_time,
            modification_time,
            track_id,
            reserved,
            duration,
            reserved2,
            layer,
            alternate_group,
            volume,
            reserved3,
            matrix,
            width,
            height,
            rotation: rotation as f32,
            flip,
        });
    }
    true
}

fn mp4_read_box_load<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    if b.size != 24 {
        return false;
    }
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let data = Mp4BoxDataLoad {
        start_time: cur.get_u32_be(),
        duration: cur.get_u32_be() as i32,
        flags: cur.get_u32_be(),
        hints: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Load(data);
    }
    true
}

fn mp4_read_box_mdhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let (creation_time, modification_time, timescale, duration) = if version != 0 {
        (cur.get_u64_be(), cur.get_u64_be(), cur.get_u32_be(), cur.get_u64_be())
    } else {
        (
            cur.get_u32_be() as u64,
            cur.get_u32_be() as u64,
            cur.get_u32_be(),
            cur.get_u32_be() as u64,
        )
    };
    let lang_code = cur.get_u16_be();
    let (language, mac_encoding, _) = decode_qt_language_code(lang_code);
    let quality = cur.get_u16_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Mdhd(Mp4BoxDataMdhd {
            version,
            flags,
            creation_time,
            modification_time,
            timescale,
            duration,
            language,
            mac_encoding,
            quality,
        });
    }
    true
}

fn mp4_read_box_hdlr<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let predefined = cur.get_fourcc();
    let handler_type = cur.get_fourcc();
    cur.skip(12);
    let mut name = None;
    if cur.remaining() > 0 {
        let copy_len = if predefined == vlc_fourcc(b'm', b'h', b'l', b'r') {
            let l = cur.get_u8() as usize;
            l.min(cur.remaining())
        } else {
            cur.remaining()
        };
        if let Some(bytes) = cur.get_bytes(copy_len) {
            let trimmed = bytes.split(|&c| c == 0).next().unwrap_or(&bytes);
            name = Some(String::from_utf8_lossy(trimmed).into_owned());
        }
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Hdlr(Mp4BoxDataHdlr {
            version,
            flags,
            predefined,
            handler_type,
            name,
        });
    }
    true
}

fn mp4_read_box_vmhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let graphics_mode = cur.get_u16_be();
    let opcolor = [cur.get_u16_be(), cur.get_u16_be(), cur.get_u16_be()];
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Vmhd(Mp4BoxDataVmhd {
            version,
            flags,
            graphics_mode,
            opcolor,
        });
    }
    true
}

fn mp4_read_box_smhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let balance = cur.get_u16_be() as i16;
    let reserved = cur.get_u16_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Smhd(Mp4BoxDataSmhd {
            version,
            flags,
            balance,
            reserved,
        });
    }
    true
}

fn mp4_read_box_hmhd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let data = Mp4BoxDataHmhd {
        version,
        flags,
        max_pdu_size: cur.get_u16_be(),
        avg_pdu_size: cur.get_u16_be(),
        max_bitrate: cur.get_u32_be(),
        avg_bitrate: cur.get_u32_be(),
        reserved: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Hmhd(data);
    }
    true
}

fn mp4_read_box_url<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let location = cur.get_stringz();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Url(Mp4BoxDataUrl {
            version,
            flags,
            location,
        });
    }
    true
}

fn mp4_read_box_urn<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let name = cur.get_stringz();
    let location = cur.get_stringz();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Urn(Mp4BoxDataUrn {
            version,
            flags,
            name,
            location,
        });
    }
    true
}

fn mp4_read_box_ltd_container<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter_partial(stream, &b, 16) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 8 {
        return false;
    }
    let (version, flags) = cur.get_version_flags();
    if version != 0 {
        return false;
    }
    let mut entry_count = cur.get_u32_be();
    let mut i_entry = 0u32;
    let mut i_read = b.size.saturating_sub(16);
    while i_read > 8 && i_entry < entry_count {
        let Some(cid) = mp4_read_box(tree, stream, Some(box_id)) else {
            break;
        };
        tree.add_child(box_id, cid);
        i_entry += 1;
        let csize = tree.get(cid).map(|c| c.size).unwrap_or(0);
        if i_read < csize {
            return false;
        }
        i_read -= csize;
    }
    if i_entry != entry_count {
        entry_count = i_entry;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Lcont(Mp4BoxDataLcont {
            version,
            flags,
            entry_count,
        });
    }
    mp4_seek(stream, b.pos + b.size).is_ok()
}

fn mp4_read_box_stts<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.get_u32_be();
    if 8 * (count as u64) > (cur.remaining() as u64) {
        return false;
    }
    let mut sample_count = Vec::with_capacity(count as usize);
    let mut sample_delta = Vec::with_capacity(count as usize);
    for _ in 0..count {
        sample_count.push(cur.get_u32_be());
        let mut delta = cur.get_u32_be();
        if delta == 0 || delta >= 0xF000_0000 {
            delta = 1;
        }
        sample_delta.push(delta);
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Stts(Mp4BoxDataStts {
            version,
            flags,
            sample_count,
            sample_delta,
        });
    }
    true
}

fn mp4_read_box_ctts<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.get_u32_be();
    if 8 * (count as u64) > (cur.remaining() as u64) {
        return false;
    }
    let mut sample_count = Vec::with_capacity(count as usize);
    let mut sample_offset = Vec::with_capacity(count as usize);
    for _ in 0..count {
        sample_count.push(cur.get_u32_be());
        sample_offset.push(cur.get_u32_be() as i32);
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Ctts(Mp4BoxDataCtts {
            version,
            flags,
            sample_count,
            sample_offset,
        });
    }
    true
}

fn mp4_read_box_cslg<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    cur.skip(3);
    if version > 1 {
        return false;
    }
    let data = if version == 0 {
        Mp4BoxDataCslg {
            ct_to_dts_shift: cur.get_u32_be() as i32 as i64,
            least_delta: cur.get_u32_be() as i32 as i64,
            max_delta: cur.get_u32_be() as i32 as i64,
            composition_starttime: cur.get_u32_be() as i32 as i64,
            composition_endtime: cur.get_u32_be() as i32 as i64,
        }
    } else {
        Mp4BoxDataCslg {
            ct_to_dts_shift: cur.get_u64_be() as i64,
            least_delta: cur.get_u64_be() as i64,
            max_delta: cur.get_u64_be() as i64,
            composition_starttime: cur.get_u64_be() as i64,
            composition_endtime: cur.get_u64_be() as i64,
        }
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Cslg(data);
    }
    true
}

fn mp4_read_box_esds<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let mut es = Mp4DescriptorEs::default();
    let mut tag = cur.get_u8();

    if tag == 0x03 {
        if mp4_read_length_descriptor(&mut cur).is_none() {
            return false;
        }
        es.es_id = cur.get_u16_be();
        let es_flags = cur.get_u8();
        es.stream_dependence = (es_flags & 0x80) != 0;
        es.url_flag = (es_flags & 0x40) != 0;
        es.ocr_stream = (es_flags & 0x20) != 0;
        es.stream_priority = es_flags & 0x1f;
        if es.stream_dependence {
            es.depend_on_es_id = cur.get_u16_be();
        }
        if es.url_flag && cur.remaining() > 0 {
            let url_len = cur.get_u8() as usize;
            if url_len > cur.remaining() {
                if let Some(node) = tree.get_mut(box_id) {
                    node.data = Mp4BoxData::Esds(Mp4BoxDataEsds {
                        version,
                        flags,
                        es_descriptor: es,
                    });
                }
                return true;
            }
            if let Some(bytes) = cur.get_bytes(url_len) {
                es.url = Some(String::from_utf8_lossy(&bytes).into_owned());
            }
        }
        if es.ocr_stream {
            es.ocr_es_id = cur.get_u16_be();
        }
        tag = cur.get_u8();
    }

    if tag != 0x04 {
        if let Some(node) = tree.get_mut(box_id) {
            node.data = Mp4BoxData::Esds(Mp4BoxDataEsds {
                version,
                flags,
                es_descriptor: es,
            });
        }
        return true;
    }

    if mp4_read_length_descriptor(&mut cur).is_none() {
        return false;
    }
    let object_profile_indication = cur.get_u8();
    let dc_flags = cur.get_u8();
    let mut dec = Mp4DescriptorDecoderConfig {
        object_profile_indication,
        stream_type: dc_flags >> 2,
        up_stream: ((dc_flags >> 1) & 0x01) != 0,
        buffer_size_db: cur.get_u24_be(),
        max_bitrate: cur.get_u32_be(),
        avg_bitrate: cur.get_u32_be(),
        decoder_specific_info: Vec::new(),
    };

    let dsi_tag = cur.get_u8();
    if dsi_tag == 0x05 {
        let Some(dsi_len) = mp4_read_length_descriptor(&mut cur) else {
            return false;
        };
        if dsi_len > cur.remaining() as u64 {
            return false;
        }
        dec.decoder_specific_info = cur.get_bytes(dsi_len as usize).unwrap_or_default();
    }

    es.dec_config_descr = Some(dec);
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Esds(Mp4BoxDataEsds {
            version,
            flags,
            es_descriptor: es,
        });
    }
    true
}

fn mp4_read_box_av1c<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let payload = &buf[b.header_size()..];
    if payload.len() < 4 || payload[0] != 0x81 {
        return false;
    }
    let mut cur = ByteCursor::new(payload);
    let _marker = cur.get_u8();
    let b1 = cur.get_u8();
    let _b2 = cur.get_u8();
    let b3 = cur.get_u8();
    let presentation_delay = if (b3 & 0x10) != 0 {
        1 + (b3 & 0x0f)
    } else {
        0
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Av1C(Mp4BoxDataAv1C {
            profile: b1 >> 5,
            level: b1 & 0x1f,
            presentation_delay,
            av1c: payload.to_vec(),
        });
    }
    true
}

fn mp4_read_box_avcc<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let payload = &buf[b.header_size()..];
    let mut cur = ByteCursor::new(payload);
    let data = Mp4BoxDataAvcC {
        version: cur.get_u8(),
        profile: cur.get_u8(),
        profile_compatibility: cur.get_u8(),
        level: cur.get_u8(),
        avcc: payload.to_vec(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::AvcC(data);
    }
    true
}

fn mp4_read_box_vpcc<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    if b.size < 9 {
        return false;
    }
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    if version > 1 {
        return false;
    }
    cur.skip(3);
    let mut data = Mp4BoxDataVpcC {
        version,
        profile: cur.get_u8(),
        level: cur.get_u8(),
        bit_depth: cur.get_u8(),
        ..Mp4BoxDataVpcC::default()
    };
    if version == 0 {
        data.color_primaries = data.bit_depth & 0x0f;
        data.bit_depth >>= 4;
        let b_sub = cur.get_u8();
        data.xfer_function = (b_sub & 0x0f) >> 1;
        data.fullrange = b_sub & 0x01;
        data.chroma_subsampling = b_sub >> 4;
    } else {
        data.chroma_subsampling = (data.bit_depth & 0x0f) >> 1;
        data.fullrange = data.bit_depth & 0x01;
        data.bit_depth >>= 4;
        data.color_primaries = cur.get_u8();
        data.xfer_function = cur.get_u8();
        data.matrix_coeffs = cur.get_u8();
    }
    let init_size = (cur.get_u16_be() as usize).min(cur.remaining());
    if init_size > 0 {
        data.codec_init_data = cur.remaining_slice().to_vec();
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::VpcC(data);
    }
    true
}

fn mp4_read_box_smdm<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let is_mdcv = b.box_type == ATOM_MDCV;
    if !is_mdcv {
        let ver = cur.get_u8();
        cur.skip(3);
        if ver != 0 {
            return false;
        }
    }
    let mut data = Mp4BoxDataSmDm::default();
    const RGB2GBR: [usize; 3] = [2, 0, 1];
    for i in 0..6 {
        let idx = if !is_mdcv { RGB2GBR[i / 2] + (i % 2) } else { i };
        let mut val = cur.get_u16_be();
        if !is_mdcv {
            val = (50000.0 * (val as f64) / 65536.0) as u16;
        }
        data.primaries[idx] = val;
    }
    for i in 0..2 {
        let mut val = cur.get_u16_be();
        if !is_mdcv {
            val = (50000.0 * (val as f64) / 65536.0) as u16;
        }
        data.white_point[i] = val;
    }
    data.luminance_max = cur.get_u32_be();
    data.luminance_min = cur.get_u32_be();
    if !is_mdcv {
        data.luminance_max = (10000.0 * (data.luminance_max as f64) / 256.0) as u32;
        data.luminance_min = (10000.0 * (data.luminance_min as f64) / 16384.0) as u32;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::SmDm(data);
    }
    true
}

fn mp4_read_box_coll<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if b.box_type != ATOM_CLLI {
        let ver = cur.get_u8();
        cur.skip(3);
        if ver != 0 {
            return false;
        }
    }
    let data = Mp4BoxDataCoLL {
        max_cll: cur.get_u16_be(),
        max_fall: cur.get_u16_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::CoLL(data);
    }
    true
}

fn mp4_read_box_wma2<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let format = WaveFormatEx {
        format_tag: cur.get_u16_le(),
        channels: cur.get_u16_le(),
        samples_per_sec: cur.get_u32_le(),
        avg_bytes_per_sec: cur.get_u32_le(),
        block_align: cur.get_u16_le(),
        bits_per_sample: cur.get_u16_le(),
    };
    let cb_size = cur.get_u16_le() as usize;
    if cb_size > cur.remaining() {
        return false;
    }
    let extra = cur.get_bytes(cb_size).unwrap_or_default();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Wma2(Mp4BoxDataWma2 { format, extra });
    }
    true
}

fn mp4_read_box_strf<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 40 {
        return false;
    }
    let bmi_header = VlcBitmapInfoHeader {
        size: cur.get_u32_le(),
        width: cur.get_u32_le(),
        height: cur.get_u32_le(),
        planes: cur.get_u16_le(),
        bit_count: cur.get_u16_le(),
        compression: cur.get_fourcc(),
        size_image: cur.get_u32_le(),
        x_pels_per_meter: cur.get_u32_le(),
        y_pels_per_meter: cur.get_u32_le(),
        clr_used: cur.get_u32_le(),
        clr_important: cur.get_u32_le(),
    };
    if cur.remaining() > u32::MAX as usize {
        return false;
    }
    let extra = cur.remaining_slice().to_vec();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Strf(Mp4BoxDataStrf { bmi_header, extra });
    }
    true
}

fn mp4_read_box_asf<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() != 8 {
        return false;
    }
    let stream_number = cur.get_u32_le();
    let packet_size = cur.get_u32_le();
    if packet_size == 0 {
        return false;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Asf(Mp4BoxDataAsf {
            stream_number,
            packet_size,
        });
    }
    true
}

fn mp4_read_box_sbgp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 12 {
        return false;
    }
    let (version, flags) = cur.get_version_flags();
    if flags != 0 {
        return false;
    }
    let grouping_type = cur.get_fourcc();
    let mut grouping_type_parameter = 0u32;
    if version == 1 {
        if cur.remaining() < 8 {
            return false;
        }
        grouping_type_parameter = cur.get_u32_be();
    }
    let raw_count = cur.get_u32_be() as usize;
    let count = raw_count.min(cur.remaining() / 8);
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        entries.push(Mp4BoxDataSbgpEntry {
            sample_count: cur.get_u32_be(),
            group_description_index: cur.get_u32_be(),
        });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Sbgp(Mp4BoxDataSbgp {
            version,
            grouping_type,
            grouping_type_parameter,
            entries,
        });
    }
    true
}

fn mp4_read_box_sgpd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 8 {
        return false;
    }
    let (version, flags) = cur.get_version_flags();
    if flags != 0 {
        return false;
    }
    let grouping_type = cur.get_fourcc();
    if grouping_type != SAMPLEGROUP_RAP && grouping_type != SAMPLEGROUP_ROLL {
        if let Some(node) = tree.get_mut(box_id) {
            node.data = Mp4BoxData::Sgpd(Mp4BoxDataSgpd {
                version,
                grouping_type,
                ..Mp4BoxDataSgpd::default()
            });
        }
        return true;
    }

    let mut default_length = 0u32;
    let mut default_sample_description_index = 0u32;
    if version == 1 {
        if cur.remaining() < 8 {
            return false;
        }
        default_length = cur.get_u32_be();
    } else if version >= 2 {
        if cur.remaining() < 8 {
            return false;
        }
        default_sample_description_index = cur.get_u32_be();
    }

    let entry_count = cur.get_u32_be();
    let mut entries = Vec::with_capacity((entry_count as usize).min(cur.remaining()));
    for _ in 0..entry_count {
        let mut desc_len = default_length;
        if version == 1 && default_length == 0 {
            if cur.remaining() < 4 {
                break;
            }
            desc_len = cur.get_u32_be();
        }
        if version == 1 && (cur.remaining() as u64) < (desc_len as u64) {
            break;
        }
        match grouping_type {
            SAMPLEGROUP_RAP => {
                if cur.remaining() < 1 {
                    return false;
                }
                let d = cur.get_u8();
                entries.push(Mp4BoxDataSgpdEntry::Rap {
                    num_leading_samples_known: d & 0x80,
                    num_leading_samples: d & 0x7f,
                });
            }
            SAMPLEGROUP_ROLL => {
                if cur.remaining() < 2 {
                    return false;
                }
                let roll_distance = cur.get_u16_be() as i16;
                entries.push(Mp4BoxDataSgpdEntry::Roll { roll_distance });
            }
            _ => return false,
        }
    }

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Sgpd(Mp4BoxDataSgpd {
            version,
            grouping_type,
            default_sample_description_index,
            entries,
        });
    }
    true
}

fn mp4_read_box_stsdext_chan<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 16 {
        return false;
    }
    let (version, channels_flags) = cur.get_version_flags();
    let channels_layout_tag = cur.get_u32_be();
    let channels_bitmap = cur.get_u32_be();
    let desc_count = cur.get_u32_be() as usize;
    if cur.remaining() < desc_count.saturating_mul(20) {
        return false;
    }
    let mut descriptions = Vec::with_capacity(desc_count);
    for _ in 0..desc_count {
        if cur.remaining() < 20 {
            break;
        }
        descriptions.push(CoreAudioChannelDescription {
            channel_label: cur.get_u32_be(),
            channel_flags: cur.get_u32_be(),
            coordinates: [
                f32::from_bits(cur.get_u32_be()),
                f32::from_bits(cur.get_u32_be()),
                f32::from_bits(cur.get_u32_be()),
            ],
        });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Chan(Mp4BoxDataChan {
            version,
            channels_flags,
            layout: CoreAudioLayout {
                channels_layout_tag,
                channels_bitmap,
                descriptions,
            },
        });
    }
    true
}

fn mp4_read_box_stsdext_srat<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() != 8 {
        return false;
    }
    cur.skip(4);
    let sample_rate = cur.get_u32_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Srat(Mp4BoxDataSrat { sample_rate });
    }
    true
}

fn mp4_read_box_dec3<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let hdr = cur.get_u16_be();
    let data_rate = hdr >> 3;
    let num_ind_sub = ((hdr & 0x07) + 1) as u8;
    let mut streams: [Dec3Stream; 8] = Default::default();
    for i in 0..(num_ind_sub as usize).min(8) {
        let sub = cur.get_u24_be();
        let num_dep_sub = ((sub >> 1) & 0x0f) as u8;
        let chan_loc = if num_dep_sub != 0 {
            (cur.get_u8() as u16) | (((sub & 1) as u16) << 8)
        } else {
            0
        };
        streams[i] = Dec3Stream {
            fscod: ((sub >> 22) & 0x03) as u8,
            bsid: ((sub >> 17) & 0x1f) as u8,
            bsmod: ((sub >> 12) & 0x1f) as u8,
            acmod: ((sub >> 9) & 0x07) as u8,
            lfeon: ((sub >> 8) & 0x01) as u8,
            num_dep_sub,
            chan_loc,
        };
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Dec3(Mp4BoxDataDec3 {
            data_rate,
            num_ind_sub,
            streams,
        });
    }
    true
}

fn mp4_read_box_dac3<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let hdr = cur.get_u24_be();
    let data = Mp4BoxDataDac3 {
        fscod: ((hdr >> 22) & 0x03) as u8,
        bsid: ((hdr >> 17) & 0x1f) as u8,
        bsmod: ((hdr >> 14) & 0x07) as u8,
        acmod: ((hdr >> 11) & 0x07) as u8,
        lfeon: ((hdr >> 10) & 0x01) as u8,
        bitrate_code: ((hdr >> 5) & 0x1f) as u8,
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Dac3(data);
    }
    true
}

fn mp4_read_box_dvc1<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 7 {
        return false;
    }
    let profile_level = cur.get_u8();
    let vc1 = cur.remaining_slice().to_vec();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Dvc1(Mp4BoxDataDvc1 { profile_level, vc1 });
    }
    true
}

fn mp4_read_box_fiel<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let payload = &buf[b.header_size()..];
    if payload.len() < 2 {
        return false;
    }
    let mut flags = 0u32;
    if payload[0] == 2 {
        flags = match payload[1] {
            0 => BLOCK_FLAG_SINGLE_FIELD,
            1 | 9 => BLOCK_FLAG_TOP_FIELD_FIRST,
            6 | 14 => BLOCK_FLAG_BOTTOM_FIELD_FIRST,
            _ => 0,
        };
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Fiel(Mp4BoxDataFiel { flags });
    }
    true
}

fn mp4_read_box_enda<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let little_endian = cur.get_u16_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Enda(Mp4BoxDataEnda { little_endian });
    }
    true
}

fn mp4_read_box_pcmc<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() != 6 {
        return false;
    }
    if cur.get_u32_be() != 0 {
        return false;
    }
    let data = Mp4BoxDataPcmC {
        format_flags: cur.get_u8(),
        sample_size: cur.get_u8(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::PcmC(data);
    }
    true
}

fn read_sample_desc_common_8bytes(cur: &mut ByteCursor<'_>) -> Option<([u8; 6], u16)> {
    if cur.remaining() < 8 {
        return None;
    }
    let mut reserved1 = [0u8; 6];
    for r in &mut reserved1 {
        *r = cur.get_u8();
    }
    let data_reference_index = cur.get_u16_be();
    Some((reserved1, data_reference_index))
}

fn mp4_read_box_sample_soun<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    if let Some(node) = tree.get_mut(box_id) {
        node.handler = ATOM_SOUN;
    }
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let header_size = b.header_size();
    let actually_read = buf.len();
    let mut cur = ByteCursor::new(&buf[header_size..]);
    if cur.remaining() < 28 {
        if let Some(node) = tree.get_mut(box_id) {
            node.data = Mp4BoxData::SampleSoun(Mp4BoxDataSampleSoun::default());
        }
        return true;
    }
    let Some((reserved1, data_reference_index)) = read_sample_desc_common_8bytes(&mut cur) else {
        return false;
    };
    let qt_description = cur.remaining_slice().to_vec();
    let mut soun = Mp4BoxDataSampleSoun {
        reserved1,
        data_reference_index,
        qt_description,
        qt_version: cur.get_u16_be(),
        qt_revision_level: cur.get_u16_be(),
        qt_vendor: cur.get_u32_be(),
        channelcount: cur.get_u16_be(),
        samplesize: cur.get_u16_be(),
        compressionid: cur.get_u16_be(),
        reserved3: cur.get_u16_be(),
        sampleratehi: cur.get_u16_be(),
        sampleratelo: cur.get_u16_be(),
        ..Mp4BoxDataSampleSoun::default()
    };

    let mut ext_slice_offset = header_size + cur.offset;

    if soun.qt_version == 1 && cur.remaining() >= 16 {
        soun.sample_per_packet = cur.get_u32_be();
        soun.bytes_per_packet = cur.get_u32_be();
        soun.bytes_per_frame = cur.get_u32_be();
        soun.bytes_per_sample = cur.get_u32_be();
        ext_slice_offset = header_size + cur.offset;
    } else if soun.qt_version == 2 && cur.remaining() >= 36 {
        if soun.channelcount != 0x3
            || soun.samplesize != 0x0010
            || soun.compressionid != 0xFFFE
            || soun.reserved3 != 0x0
            || soun.sampleratehi != 0x1
            || soun.sampleratelo != 0x0
        {
            return false;
        }
        let extoffset = (cur.get_u32_be() as usize).min(actually_read);
        let dummy64 = cur.get_u64_be();
        let f_sample_rate = f64::from_bits(dummy64);
        soun.sampleratehi = f_sample_rate as u16;
        soun.sampleratelo = (f_sample_rate - soun.sampleratehi as f64) as u16;
        soun.channelcount = cur.get_u32_be() as u16;
        if cur.get_u32_be() != 0x7F00_0000 {
            return false;
        }
        soun.constbitsperchannel = cur.get_u32_be();
        soun.formatflags = cur.get_u32_be();
        soun.constbytesperaudiopacket = cur.get_u32_be();
        soun.const_lpcm_frames_per_audio_packet = cur.get_u32_be();
        ext_slice_offset = extoffset;
    }

    if b.box_type == ATOM_DRMS {
        return false;
    }
    if b.box_type == ATOM_SAMR || b.box_type == ATOM_SAWB {
        soun.channelcount = 1;
    }

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::SampleSoun(soun);
    }

    if ext_slice_offset < actually_read {
        mp4_read_box_container_raw_in_box(
            tree,
            box_id,
            &buf[ext_slice_offset..],
            b.pos + (ext_slice_offset as u64),
        );
    }
    true
}

/// Reads a video sample entry (`MP4_ReadBox_sample_vide`).
pub fn mp4_read_box_sample_vide<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    if let Some(node) = tree.get_mut(box_id) {
        node.handler = ATOM_VIDE;
    }
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let header_size = b.header_size();
    let actually_read = buf.len();
    let mut cur = ByteCursor::new(&buf[header_size..]);
    let Some((reserved1, data_reference_index)) = read_sample_desc_common_8bytes(&mut cur) else {
        return false;
    };
    let qt_image_description = cur.remaining_slice().to_vec();
    let mut vide = Mp4BoxDataSampleVide {
        reserved1,
        data_reference_index,
        qt_image_description,
        qt_version: cur.get_u16_be(),
        qt_revision_level: cur.get_u16_be(),
        qt_vendor: cur.get_u32_be(),
        qt_temporal_quality: cur.get_u32_be(),
        qt_spatial_quality: cur.get_u32_be(),
        width: cur.get_u16_be() as i16,
        height: cur.get_u16_be() as i16,
        horizresolution: cur.get_u32_be(),
        vertresolution: cur.get_u32_be(),
        reserved: cur.get_u32_be(),
        qt_frame_count: cur.get_u16_be(),
        ..Mp4BoxDataSampleVide::default()
    };

    if cur.remaining() < 32 {
        return false;
    }
    let comp_slice = cur.remaining_slice();
    let name_len = comp_slice[0] as usize;
    if name_len <= 31 {
        vide.compressorname = String::from_utf8_lossy(&comp_slice[1..1 + name_len]).into_owned();
    }
    cur.skip(32);

    vide.depth = cur.get_u16_be();
    vide.qt_color_table = cur.get_u16_be() as i16;
    if vide.depth == 8 && vide.qt_color_table == 0 {
        let Some(pal) = read_quicktime_palette(&mut cur) else {
            return false;
        };
        vide.palette = Some(pal);
    }

    if b.box_type == ATOM_DRMI {
        return false;
    }

    let consumed = header_size + cur.offset;
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::SampleVide(vide);
    }

    if actually_read > 78 && consumed > 78 && consumed < actually_read {
        mp4_read_box_container_raw_in_box(
            tree,
            box_id,
            &buf[consumed..],
            b.pos + (consumed as u64),
        );
    }
    true
}

fn mp4_read_box_sample_generic<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter_partial(stream, &b, 16) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let Some((reserved1, data_reference_index)) = read_sample_desc_common_8bytes(&mut cur) else {
        return false;
    };
    if b.box_type == ATOM_MP4S {
        if let Some(node) = tree.get_mut(box_id) {
            node.handler = ATOM_TEXT;
        }
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::SampleGeneric(Mp4BoxDataSampleGeneric {
            reserved1,
            data_reference_index,
            data: Vec::new(),
        });
    }
    mp4_read_box_container_children(tree, stream, box_id, &[]);
    mp4_seek(stream, b.pos + b.size).is_ok()
}

fn mp4_read_box_sample_hint8<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter_partial(stream, &b, 24) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let Some((reserved1, data_reference_index)) = read_sample_desc_common_8bytes(&mut cur) else {
        return false;
    };
    let data = cur.get_bytes(8).unwrap_or_else(|| vec![0; 8]);
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::SampleGeneric(Mp4BoxDataSampleGeneric {
            reserved1,
            data_reference_index,
            data,
        });
    }
    mp4_read_box_container_children(tree, stream, box_id, &[]);
    mp4_seek(stream, b.pos + b.size).is_ok()
}

fn mp4_read_box_sample_text<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    if let Some(node) = tree.get_mut(box_id) {
        node.handler = ATOM_TEXT;
    }
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let Some((reserved1, data_reference_index)) = read_sample_desc_common_8bytes(&mut cur) else {
        return false;
    };
    let data = cur.remaining_slice().to_vec();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::SampleGeneric(Mp4BoxDataSampleGeneric {
            reserved1,
            data_reference_index,
            data,
        });
    }
    true
}

fn mp4_read_box_stsd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter_partial(stream, &b, 16) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 8 {
        return false;
    }
    let (version, flags) = cur.get_version_flags();
    if version > 1 {
        return false;
    }
    let mut entry_count = cur.get_u32_be();

    let hdlr_type = tree
        .box_get(box_id, "../../../")
        .filter(|&mid| tree.get(mid).is_some_and(|m| m.box_type == ATOM_MDIA))
        .and_then(|mid| tree.box_get(mid, "hdlr"))
        .and_then(|hid| tree.get(hid))
        .and_then(|h| match &h.data {
            Mp4BoxData::Hdlr(hd) => Some(hd.handler_type),
            _ => None,
        });

    let Some(handler_type) = hdlr_type else {
        if let Some(node) = tree.get_mut(box_id) {
            node.data = Mp4BoxData::Lcont(Mp4BoxDataLcont {
                version,
                flags,
                entry_count,
            });
        }
        return mp4_seek(stream, b.pos + b.size).is_ok();
    };

    if let Some(node) = tree.get_mut(box_id) {
        node.handler = handler_type;
    }

    let pf_read: Option<BoxReaderFn<S>> = match handler_type {
        ATOM_SOUN => Some(mp4_read_box_sample_soun),
        ATOM_VIDE | HANDLER_PICT => Some(mp4_read_box_sample_vide),
        ATOM_HINT => Some(mp4_read_box_sample_hint8),
        ATOM_CLCP | ATOM_TEXT | ATOM_SUBT | ATOM_TX3G | ATOM_SBTL => Some(mp4_read_box_sample_text),
        ATOM_SUBP => Some(mp4_read_box_sample_generic),
        _ => None,
    };

    let mut i_entry = 0u32;
    let mut i_read = b.size.saturating_sub(16);
    if let Some(reader) = pf_read {
        while i_read > 8 && i_entry < entry_count {
            let Some(sample_id) = mp4_read_box_using(tree, stream, box_id, reader) else {
                break;
            };
            let (sample_handler, sample_size) = match tree.get(sample_id) {
                Some(s) => (s.handler, s.size),
                None => break,
            };
            if let Some(node) = tree.get_mut(box_id) {
                node.handler = sample_handler;
            }
            tree.add_child(box_id, sample_id);
            i_entry += 1;
            if i_read < sample_size {
                return false;
            }
            i_read -= sample_size;
        }
    }

    if i_entry != entry_count {
        entry_count = i_entry;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Lcont(Mp4BoxDataLcont {
            version,
            flags,
            entry_count,
        });
    }
    mp4_seek(stream, b.pos + b.size).is_ok()
}

fn mp4_read_box_stsz<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let sample_size = cur.get_u32_be();
    let sample_count = cur.get_u32_be();
    let mut entry_size = Vec::new();
    if sample_size == 0 {
        if 4 * (sample_count as u64) > (cur.remaining() as u64) {
            return false;
        }
        entry_size.reserve(sample_count as usize);
        for _ in 0..sample_count {
            entry_size.push(cur.get_u32_be());
        }
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Stsz(Mp4BoxDataStsz {
            version,
            flags,
            sample_size,
            sample_count,
            entry_size,
        });
    }
    true
}

fn mp4_read_box_stz2<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let _reserved = cur.get_u24_be();
    let field_size = cur.get_u8();
    let sample_count = cur.get_u32_be();

    if field_size != 4 && field_size != 8 && field_size != 16 {
        return false;
    }
    if ((field_size as u64) * (sample_count as u64) + 7) / 8 > (cur.remaining() as u64) {
        return false;
    }

    let mut entry_size = Vec::with_capacity(sample_count as usize);
    match field_size {
        16 => {
            for _ in 0..sample_count {
                entry_size.push(cur.get_u16_be() as u32);
            }
        }
        8 => {
            for _ in 0..sample_count {
                entry_size.push(cur.get_u8() as u32);
            }
        }
        4 => {
            let even_count = sample_count & !1;
            for _ in (0..even_count).step_by(2) {
                let entry = cur.get_u8();
                entry_size.push((entry >> 4) as u32);
                entry_size.push((entry & 0x0f) as u32);
            }
            if even_count < sample_count {
                let entry = cur.get_u8();
                entry_size.push((entry >> 4) as u32);
            }
        }
        _ => return false,
    }

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Stsz(Mp4BoxDataStsz {
            version,
            flags,
            sample_size: 0,
            sample_count,
            entry_size,
        });
    }
    true
}

fn mp4_read_box_stsc<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.get_u32_be();
    if 12 * (count as u64) > (cur.remaining() as u64) {
        return false;
    }
    let mut first_chunk = Vec::with_capacity(count as usize);
    let mut samples_per_chunk = Vec::with_capacity(count as usize);
    let mut sample_description_index = Vec::with_capacity(count as usize);
    for _ in 0..count {
        first_chunk.push(cur.get_u32_be());
        samples_per_chunk.push(cur.get_u32_be());
        sample_description_index.push(cur.get_u32_be());
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Stsc(Mp4BoxDataStsc {
            version,
            flags,
            first_chunk,
            samples_per_chunk,
            sample_description_index,
        });
    }
    true
}

fn mp4_read_box_sdp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let text = cur.get_stringz();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Sdp(Mp4BoxDataSdp { text });
    }
    true
}

fn mp4_read_box_rtp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let description_format = cur.get_u32_be();
    let text = cur.get_stringz();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Rtp(Mp4BoxDataRtp {
            description_format,
            text,
        });
    }
    true
}

fn mp4_read_box_tims<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let timescale = cur.get_u32_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tims(Mp4BoxDataTims { timescale });
    }
    true
}

fn mp4_read_box_tsro<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let offset = cur.get_u32_be() as i32;
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tsro(Mp4BoxDataTsro { offset });
    }
    true
}

fn mp4_read_box_tssy<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let reserved_timestamp_sync = cur.get_u8();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tssy(Mp4BoxDataTssy {
            reserved_timestamp_sync,
        });
    }
    true
}

fn mp4_read_box_stco_co64<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let sixtyfour = b.box_type != ATOM_STCO;
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.get_u32_be();
    let entry_size = if sixtyfour { 8u64 } else { 4u64 };
    if entry_size * (count as u64) > (cur.remaining() as u64) {
        return false;
    }
    let mut chunk_offset = Vec::with_capacity(count as usize);
    for _ in 0..count {
        if sixtyfour {
            chunk_offset.push(cur.get_u64_be());
        } else {
            chunk_offset.push(cur.get_u32_be() as u64);
        }
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Co64(Mp4BoxDataCo64 {
            version,
            flags,
            chunk_offset,
        });
    }
    true
}

fn mp4_read_box_stss<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.get_u32_be();
    if 4 * (count as u64) > (cur.remaining() as u64) {
        return false;
    }
    let mut sample_number = Vec::with_capacity(count as usize);
    for _ in 0..count {
        sample_number.push(cur.get_u32_be());
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Stss(Mp4BoxDataStss {
            version,
            flags,
            sample_number,
        });
    }
    true
}

fn mp4_read_box_stsh<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.get_u32_be();
    if 8 * (count as u64) > (cur.remaining() as u64) {
        return false;
    }
    let mut shadowed_sample_number = Vec::with_capacity(count as usize);
    let mut sync_sample_number = Vec::with_capacity(count as usize);
    for _ in 0..count {
        shadowed_sample_number.push(cur.get_u32_be());
        sync_sample_number.push(cur.get_u32_be());
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Stsh(Mp4BoxDataStsh {
            version,
            flags,
            shadowed_sample_number,
            sync_sample_number,
        });
    }
    true
}

fn mp4_read_box_stdp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let count = cur.remaining() / 2;
    let mut priority = Vec::with_capacity(count);
    for _ in 0..count {
        priority.push(cur.get_u16_be());
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Stdp(Mp4BoxDataStdp {
            version,
            flags,
            priority,
        });
    }
    true
}

fn mp4_read_box_elst<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    cur.skip(3);
    if version > 1 {
        return false;
    }
    let raw_count = cur.get_u32_be() as usize;
    if raw_count == 0 {
        if let Some(node) = tree.get_mut(box_id) {
            node.data = Mp4BoxData::Elst(Mp4BoxDataElst::default());
        }
        return true;
    }
    let entry_bytes = if version == 1 { 20 } else { 12 };
    let count = raw_count.min(cur.remaining() / entry_bytes);
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let (segment_duration, media_time) = if version == 1 {
            (cur.get_u64_be(), cur.get_u64_be() as i64)
        } else {
            (cur.get_u32_be() as u64, cur.get_u32_be() as i32 as i64)
        };
        entries.push(Mp4BoxDataElstEntry {
            segment_duration,
            media_time,
            media_rate_integer: cur.get_u16_be(),
            media_rate_fraction: cur.get_u16_be(),
        });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Elst(Mp4BoxDataElst { entries });
    }
    true
}

fn mp4_read_box_cprt<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let lang_code = cur.get_u16_be();
    let (language, _, _) = decode_qt_language_code(lang_code);
    let notice = cur.get_stringz();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Cprt(Mp4BoxDataCprt {
            version,
            flags,
            language,
            notice,
        });
    }
    true
}

fn mp4_read_box_dcom<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let algorithm = cur.get_fourcc();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Dcom(Mp4BoxDataDcom { algorithm });
    }
    true
}

fn mp4_read_box_cmvd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let uncompressed_size = cur.get_u32_be();
    let data = cur.remaining_slice().to_vec();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Cmvd(Mp4BoxDataCmvd {
            uncompressed_size,
            data,
        });
    }
    true
}

// ---------------------------------------------------------------------------
// Minimal Pure-Rust Zlib (RFC 1950 + RFC 1951) Inflate for `cmov`
// ---------------------------------------------------------------------------

struct DeflateBitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u32,
    bit_cnt: u8,
}

impl<'a> DeflateBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    fn ensure(&mut self, n: u8) -> bool {
        while self.bit_cnt < n {
            if self.byte_pos >= self.data.len() {
                return false;
            }
            self.bit_buf |= (self.data[self.byte_pos] as u32) << self.bit_cnt;
            self.byte_pos += 1;
            self.bit_cnt += 8;
        }
        true
    }

    fn read_bits(&mut self, n: u8) -> Option<u32> {
        if n == 0 {
            return Some(0);
        }
        if !self.ensure(n) {
            return None;
        }
        let mask = (1u32 << n) - 1;
        let val = self.bit_buf & mask;
        self.bit_buf >>= n;
        self.bit_cnt -= n;
        Some(val)
    }

    fn align_byte(&mut self) {
        let discard = self.bit_cnt & 7;
        self.bit_buf >>= discard;
        self.bit_cnt -= discard;
    }

    fn read_aligned_u16_le(&mut self) -> Option<u16> {
        self.align_byte();
        let lo = self.read_bits(8)? as u16;
        let hi = self.read_bits(8)? as u16;
        Some(lo | (hi << 8))
    }

    fn read_aligned_bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        self.align_byte();
        // Push back any whole buffered bytes into byte_pos
        let buffered_bytes = (self.bit_cnt / 8) as usize;
        self.byte_pos -= buffered_bytes;
        self.bit_buf = 0;
        self.bit_cnt = 0;
        if self.byte_pos + n > self.data.len() {
            return None;
        }
        let slice = &self.data[self.byte_pos..self.byte_pos + n];
        self.byte_pos += n;
        Some(slice)
    }
}

struct CanonicalHuffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl CanonicalHuffman {
    fn from_lengths(lengths: &[u8]) -> Option<Self> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            if l as usize > 15 {
                return None;
            }
            if l > 0 {
                counts[l as usize] += 1;
            }
        }
        let mut offsets = [0u16; 16];
        let mut total = 0u16;
        for bits in 1..=15 {
            offsets[bits] = total;
            total = total.checked_add(counts[bits])?;
        }
        let mut symbols = vec![0u16; total as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize] as usize;
                offsets[len as usize] += 1;
                symbols[idx] = sym as u16;
            }
        }
        Some(Self { counts, symbols })
    }

    fn decode(&self, br: &mut DeflateBitReader<'_>) -> Option<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..=15usize {
            let bit = br.read_bits(1)? as i32;
            code |= bit;
            let count = self.counts[len] as i32;
            if code - count < first {
                let sym_idx = (index + (code - first)) as usize;
                return self.symbols.get(sym_idx).copied();
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        None
    }
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % MOD_ADLER;
        b = (b + a) % MOD_ADLER;
    }
    (b << 16) | a
}

/// Decompresses a zlib-wrapped deflate stream (`RFC 1950` + `RFC 1951`) in pure safe Rust.
pub fn zlib_decompress(input: &[u8], max_out: usize) -> Option<Vec<u8>> {
    if input.len() < 6 {
        return None;
    }
    let cmf = input[0];
    let flg = input[1];
    if (cmf & 0x0f) != 8 || (cmf >> 4) > 7 {
        return None;
    }
    if ((cmf as u16) * 256 + (flg as u16)) % 31 != 0 {
        return None;
    }
    let mut start = 2usize;
    if (flg & 0x20) != 0 {
        if input.len() < 10 {
            return None;
        }
        start += 4;
    }

    let mut br = DeflateBitReader::new(&input[start..]);
    let mut out = Vec::with_capacity(max_out.min(65536));

    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    const CL_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;

        match btype {
            0 => {
                let len = br.read_aligned_u16_le()?;
                let nlen = br.read_aligned_u16_le()?;
                if len != !nlen {
                    return None;
                }
                let bytes = br.read_aligned_bytes(len as usize)?;
                if out.len() + bytes.len() > max_out {
                    return None;
                }
                out.extend_from_slice(bytes);
            }
            1 | 2 => {
                let (lit_tree, dist_tree) = if btype == 1 {
                    let mut lit_lens = [0u8; 288];
                    lit_lens[..=143].fill(8);
                    lit_lens[144..=255].fill(9);
                    lit_lens[256..=279].fill(7);
                    lit_lens[280..=287].fill(8);
                    let dist_lens = [5u8; 32];
                    (
                        CanonicalHuffman::from_lengths(&lit_lens)?,
                        CanonicalHuffman::from_lengths(&dist_lens)?,
                    )
                } else {
                    let hlit = (br.read_bits(5)? as usize) + 257;
                    let hdist = (br.read_bits(5)? as usize) + 1;
                    let hclen = (br.read_bits(4)? as usize) + 4;
                    if hlit > 286 || hdist > 30 {
                        return None;
                    }
                    let mut cl_lens = [0u8; 19];
                    for i in 0..hclen {
                        cl_lens[CL_ORDER[i]] = br.read_bits(3)? as u8;
                    }
                    let cl_tree = CanonicalHuffman::from_lengths(&cl_lens)?;
                    let total_codes = hlit + hdist;
                    let mut all_lens = Vec::with_capacity(total_codes);
                    while all_lens.len() < total_codes {
                        let sym = cl_tree.decode(&mut br)?;
                        match sym {
                            0..=15 => all_lens.push(sym as u8),
                            16 => {
                                let prev = *all_lens.last()?;
                                let rep = 3 + (br.read_bits(2)? as usize);
                                if all_lens.len() + rep > total_codes {
                                    return None;
                                }
                                all_lens.resize(all_lens.len() + rep, prev);
                            }
                            17 => {
                                let rep = 3 + (br.read_bits(3)? as usize);
                                if all_lens.len() + rep > total_codes {
                                    return None;
                                }
                                all_lens.resize(all_lens.len() + rep, 0);
                            }
                            18 => {
                                let rep = 11 + (br.read_bits(7)? as usize);
                                if all_lens.len() + rep > total_codes {
                                    return None;
                                }
                                all_lens.resize(all_lens.len() + rep, 0);
                            }
                            _ => return None,
                        }
                    }
                    (
                        CanonicalHuffman::from_lengths(&all_lens[..hlit])?,
                        CanonicalHuffman::from_lengths(&all_lens[hlit..])?,
                    )
                };

                loop {
                    let sym = lit_tree.decode(&mut br)?;
                    if sym < 256 {
                        if out.len() >= max_out {
                            return None;
                        }
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let lidx = (sym as usize).checked_sub(257)?;
                        if lidx >= LEN_BASE.len() {
                            return None;
                        }
                        let length = (LEN_BASE[lidx] as usize)
                            + (br.read_bits(LEN_EXTRA[lidx])? as usize);
                        let dsym = dist_tree.decode(&mut br)? as usize;
                        if dsym >= DIST_BASE.len() {
                            return None;
                        }
                        let dist = (DIST_BASE[dsym] as usize)
                            + (br.read_bits(DIST_EXTRA[dsym])? as usize);
                        if dist == 0 || dist > out.len() || out.len() + length > max_out {
                            return None;
                        }
                        for _ in 0..length {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return None,
        }

        if bfinal != 0 {
            break;
        }
    }

    if let Some(trailer) = br.read_aligned_bytes(4) {
        let expected = u32::from_be_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
        if expected != adler32(&out) {
            return None;
        }
    }

    Some(out)
}

fn mp4_read_box_cmov<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    if !mp4_read_box_container(tree, stream, box_id) {
        return false;
    }
    let dcom_id = tree.box_get(box_id, "dcom");
    let cmvd_id = tree.box_get(box_id, "cmvd");
    let (Some(dcom_id), Some(cmvd_id)) = (dcom_id, cmvd_id) else {
        return false;
    };

    let algo = match tree.get(dcom_id).map(|b| &b.data) {
        Some(Mp4BoxData::Dcom(d)) => d.algorithm,
        _ => return false,
    };
    if algo != ATOM_ZLIB {
        return false;
    }

    let (uncompressed_size, compressed) = match tree.get(cmvd_id).map(|b| &b.data) {
        Some(Mp4BoxData::Cmvd(c)) if !c.data.is_empty() => {
            (c.uncompressed_size as usize, c.data.clone())
        }
        _ => return false,
    };

    let max_out = uncompressed_size.max(compressed.len()).min(64 * 1024 * 1024);
    let Some(decompressed) = zlib_decompress(&compressed, max_out) else {
        return false;
    };

    let mut mem_stream = MemoryStream::new(&decompressed);
    let Some(moov_id) = mp4_read_box(tree, &mut mem_stream, None) else {
        return false;
    };
    tree.add_child(box_id, moov_id);
    true
}

fn mp4_read_box_rdrf<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let ref_type = cur.get_fourcc();
    let len = cur.get_u32_be() as usize;
    if len > cur.remaining() {
        return false;
    }
    let ref_str = if len > 0 {
        cur.get_bytes(len)
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    } else {
        None
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Rdrf(Mp4BoxDataRdrf {
            version,
            flags,
            ref_type,
            ref_str,
        });
    }
    true
}

fn mp4_read_box_rmdr<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let rate = cur.get_u32_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Rmdr(Mp4BoxDataRmdr {
            version,
            flags,
            rate,
        });
    }
    true
}

fn mp4_read_box_rmqu<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let quality = cur.get_u32_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Rmqu(Mp4BoxDataRmqu { quality });
    }
    true
}

fn mp4_read_box_rmvc<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let data = Mp4BoxDataRmvc {
        version,
        flags,
        gestalt_type: cur.get_fourcc(),
        val1: cur.get_u32_be(),
        val2: cur.get_u32_be(),
        check_type: cur.get_u16_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Rmvc(data);
    }
    true
}

fn mp4_read_box_frma<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let codec_type = cur.get_fourcc();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Frma(Mp4BoxDataFrma { codec_type });
    }
    true
}

fn mp4_read_box_skcr<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let data = Mp4BoxDataSkcr {
        init: cur.get_u32_be(),
        encr: cur.get_u32_be(),
        decr: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Skcr(data);
    }
    true
}

fn mp4_read_box_drms<S: Mp4Stream + ?Sized>(
    _tree: &mut Mp4BoxTree,
    _stream: &mut S,
    _box_id: Mp4BoxId,
) -> bool {
    true
}

fn mp4_read_box_binary<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let payload = &buf[b.header_size()..];
    let take = payload.len().min(u32::MAX as usize);
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Binary(Mp4BoxDataBinary {
            blob: payload[..take].to_vec(),
        });
    }
    true
}

fn mp4_read_box_data<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 8 || cur.remaining() - 8 > u32::MAX as usize {
        return false;
    }
    let i_type = cur.get_u8();
    if i_type != 0 {
        return false;
    }
    let wellknown_type = cur.get_u24_be();
    let country = cur.get_u16_be();
    let language = cur.get_u16_be();
    let blob = cur.remaining_slice().to_vec();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Data(Mp4BoxDataData {
            wellknown_type,
            country,
            language,
            blob,
        });
    }
    true
}

fn mp4_read_box_metadata<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let Ok(peek) = stream.peek(16) else {
        return false;
    };
    if peek.len() < 16 {
        return false;
    }
    if stream.skip(8).is_err() {
        return false;
    }
    mp4_read_box_container_children(tree, stream, box_id, &[ATOM_DATA])
}

fn mp4_read_box_chpl<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    if cur.remaining() < 5 || version != 1 {
        return false;
    }
    cur.skip(4);
    let count = cur.get_u8() as usize;
    let mut chapters = Vec::with_capacity(count);
    for _ in 0..count {
        if cur.remaining() < 9 {
            break;
        }
        let start = cur.get_u64_be() as i64;
        let len = cur.get_u8() as usize;
        let copy = len.min(cur.remaining());
        let name = if copy > 0 {
            let bytes = cur.get_bytes(copy).unwrap_or_default();
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::new()
        };
        chapters.push(Mp4ChapterEntry { name, start });
    }
    chapters.sort_by_key(|c| c.start);
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Chpl(Mp4BoxDataChpl {
            version,
            flags,
            chapters,
        });
    }
    true
}

fn mp4_read_box_hmmt<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 4 {
        return false;
    }
    let mut count = cur.get_u32_be();
    if count == 0 {
        if let Some(node) = tree.get_mut(box_id) {
            node.data = Mp4BoxData::Hmmt(Mp4BoxDataHmmt::default());
        }
        return true;
    }
    if (cur.remaining() / 4) < count as usize {
        return false;
    }
    if count > MAX_HMMT_CHAPTER_COUNT {
        count = MAX_HMMT_CHAPTER_COUNT;
    }
    let mut chapter_start = Vec::with_capacity(count as usize);
    for _ in 0..count {
        chapter_start.push(cur.get_u32_be());
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Hmmt(Mp4BoxDataHmmt { chapter_start });
    }
    true
}

fn mp4_read_box_track_reference<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let count = cur.remaining() / 4;
    let mut track_ids = Vec::with_capacity(count);
    for _ in 0..count {
        track_ids.push(cur.get_u32_be());
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::TrackReference(Mp4BoxDataTrackReference { track_ids });
    }
    true
}

fn mp4_read_box_tref<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let header = b.header_size();
    if stream.skip(header as u64).is_err() {
        return false;
    }
    let mut remain = b.size.saturating_sub(8);
    while remain > 8 {
        let Some(cid) = mp4_read_box_using(tree, stream, box_id, mp4_read_box_track_reference) else {
            break;
        };
        let csize = tree.get(cid).map(|c| c.size).unwrap_or(0);
        if remain < csize {
            tree.free_box(cid);
            break;
        }
        tree.add_child(box_id, cid);
        remain -= csize;
    }
    mp4_seek(stream, b.pos + b.size).is_ok()
}

fn mp4_read_box_keys<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 8 {
        return false;
    }
    if cur.get_u32_be() != 0 {
        return false;
    }
    let count = cur.get_u32_be();
    let mut entries = Vec::with_capacity((count as usize).min(cur.remaining() / 8));
    for _ in 0..count {
        if cur.remaining() < 8 {
            break;
        }
        let key_size = cur.get_u32_be() as usize;
        if key_size < 8 || key_size - 4 > cur.remaining() {
            break;
        }
        let namespace = cur.get_fourcc();
        let val_len = key_size - 8;
        let bytes = cur.get_bytes(val_len).unwrap_or_default();
        entries.push(Mp4BoxKeyEntry {
            namespace,
            value: String::from_utf8_lossy(&bytes).into_owned(),
        });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Keys(Mp4BoxDataKeys { entries });
    }
    true
}

fn mp4_read_box_colr<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let colr_type = cur.get_fourcc();
    let mut nclc = Mp4BoxDataColrNclc::default();
    if colr_type == vlc_fourcc(b'n', b'c', b'l', b'c')
        || colr_type == vlc_fourcc(b'n', b'c', b'l', b'x')
    {
        nclc.primary_idx = cur.get_u16_be();
        nclc.transfer_function_idx = cur.get_u16_be();
        nclc.matrix_idx = cur.get_u16_be();
        if colr_type == vlc_fourcc(b'n', b'c', b'l', b'x') {
            nclc.full_range = cur.get_u8();
        }
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Colr(Mp4BoxDataColr { colr_type, nclc });
    }
    true
}

fn mp4_read_box_irot<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let ccw_degrees = ((cur.get_u8() & 0x03) as u16) * 90;
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Irot(Mp4BoxDataIrot { ccw_degrees });
    }
    true
}

fn mp4_read_box_dvcc<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version_major = cur.get_u8();
    let version_minor = cur.get_u8();
    let flags = cur.get_u16_be();
    let compat = cur.get_u8();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::DvcC(Mp4BoxDataDvcC {
            version_major,
            version_minor,
            profile: ((flags >> 9) & 0x7f) as u8,
            level: ((flags >> 3) & 0x3f) as u8,
            rpu_present: ((flags >> 2) & 0x01) as u8,
            el_present: ((flags >> 1) & 0x01) as u8,
            bl_present: (flags & 0x01) as u8,
            bl_signal_compatibility_id: compat >> 4,
            md_compression: (compat >> 2) & 0x03,
        });
    }
    true
}

fn mp4_read_box_meta<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let header_size = b.header_size() as u64;
    if b.size < 16 || b.size - header_size < 8 {
        return false;
    }
    if stream.skip(header_size).is_err() {
        return false;
    }
    let Ok(peek) = stream.peek(8) else {
        return false;
    };
    if peek.len() < 8 {
        return false;
    }
    if &peek[..4] == b"\0\0\0\0" {
        if stream.skip(4).is_err() {
            return false;
        }
    } else if &peek[4..8] != b"hdlr" {
        return false;
    }

    if !mp4_read_box_container_children(tree, stream, box_id, &[ATOM_HDLR]) {
        return false;
    }

    let handler_opt = tree
        .box_get(box_id, "hdlr")
        .and_then(|hid| tree.get(hid))
        .and_then(|h| match &h.data {
            Mp4BoxData::Hdlr(hd) if hd.version == 0 => Some(hd.handler_type),
            _ => None,
        });

    if let Some(handler) = handler_opt {
        if let Some(node) = tree.get_mut(box_id) {
            node.handler = handler;
        }
        match handler {
            HANDLER_PICT | HANDLER_MDTA | HANDLER_MDIR => {
                return mp4_read_box_container_children(tree, stream, box_id, &[]);
            }
            _ => {}
        }
    }
    true
}

fn mp4_read_box_iods<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    cur.skip(2);
    let data = Mp4BoxDataIods {
        version,
        flags,
        object_descriptor: cur.get_u16_be(),
        od_profile_level: cur.get_u8(),
        scene_profile_level: cur.get_u8(),
        audio_profile_level: cur.get_u8(),
        visual_profile_level: cur.get_u8(),
        graphics_profile_level: cur.get_u8(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Iods(data);
    }
    true
}

fn mp4_read_box_btrt<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() != 12 {
        return false;
    }
    let data = Mp4BoxDataBtrt {
        buffer_size: cur.get_u32_be(),
        max_bitrate: cur.get_u32_be(),
        avg_bitrate: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Btrt(data);
    }
    true
}

fn mp4_read_box_pasp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let data = Mp4BoxDataPasp {
        horizontal_spacing: cur.get_u32_be(),
        vertical_spacing: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Pasp(data);
    }
    true
}

fn mp4_read_box_clap<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() != 32 {
        return false;
    }
    let mut read_ratio = || {
        let num = cur.get_u32_be();
        let den = cur.get_u32_be();
        num / if den != 0 { den } else { 1 }
    };
    let width = read_ratio();
    let height = read_ratio();
    let x_offset = read_ratio();
    let y_offset = read_ratio();
    if u32::MAX - width < x_offset || u32::MAX - height < y_offset {
        return false;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Clap(Mp4BoxDataClap {
            width,
            height,
            x_offset,
            y_offset,
        });
    }
    true
}

fn mp4_read_box_mehd<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let fragment_duration = if version == 1 {
        cur.get_u64_be()
    } else {
        cur.get_u32_be() as u64
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Mehd(Mp4BoxDataMehd {
            version,
            flags,
            fragment_duration,
        });
    }
    true
}

fn mp4_read_box_trex<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let data = Mp4BoxDataTrex {
        version,
        flags,
        track_id: cur.get_u32_be(),
        default_sample_description_index: cur.get_u32_be(),
        default_sample_duration: cur.get_u32_be(),
        default_sample_size: cur.get_u32_be(),
        default_sample_flags: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Trex(data);
    }
    true
}

fn mp4_read_box_sdtp<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let sample_table = cur.remaining_slice().to_vec();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Sdtp(Mp4BoxDataSdtp {
            version,
            flags,
            sample_table,
        });
    }
    true
}

fn mp4_read_box_tsel<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u32_be();
    if version != 0 || cur.remaining() < 4 {
        return false;
    }
    let switch_group = cur.get_u32_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tsel(Mp4BoxDataTsel { switch_group });
    }
    true
}

fn mp4_read_box_mfro<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let size = cur.get_u32_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Mfro(Mp4BoxDataMfro {
            version,
            flags,
            size,
        });
    }
    true
}

fn read_variable_length_u32(cur: &mut ByteCursor<'_>, length_var: u8) -> Option<u32> {
    match length_var {
        0 => Some(cur.get_u8() as u32),
        1 => Some(cur.get_u16_be() as u32),
        2 => Some(cur.get_u24_be()),
        3 => Some(cur.get_u32_be()),
        _ => None,
    }
}

fn mp4_read_box_tfra<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    if version > 1 {
        return false;
    }
    let track_id = cur.get_u32_be();
    let lengths = cur.get_u32_be();
    let count = cur.get_u32_be();
    let len_traf = (lengths >> 4) as u8;
    let len_trun = ((lengths & 0x0c) >> 2) as u8;
    let len_sample = (lengths & 0x03) as u8;

    let fields_len = (3 + (len_traf as usize) + (len_trun as usize) + (len_sample as usize))
        + if version == 1 { 16 } else { 8 };

    let cap = (count as usize).min(cur.remaining() / fields_len.max(1));
    let mut time = Vec::with_capacity(cap);
    let mut moof_offset = Vec::with_capacity(cap);
    let mut traf_number = Vec::with_capacity(cap);
    let mut trun_number = Vec::with_capacity(cap);
    let mut sample_number = Vec::with_capacity(cap);

    for _ in 0..count {
        if cur.remaining() < fields_len {
            break;
        }
        if version == 1 {
            time.push(cur.get_u64_be());
            moof_offset.push(cur.get_u64_be());
        } else {
            time.push(cur.get_u32_be() as u64);
            moof_offset.push(cur.get_u32_be() as u64);
        }
        let Some(traf_v) = read_variable_length_u32(&mut cur, len_traf) else {
            return false;
        };
        let Some(trun_v) = read_variable_length_u32(&mut cur, len_trun) else {
            return false;
        };
        let Some(samp_v) = read_variable_length_u32(&mut cur, len_sample) else {
            return false;
        };
        traf_number.push(traf_v);
        trun_number.push(trun_v);
        sample_number.push(samp_v);
    }

    let fix_len = |v: u8| if v == 3 { 4 } else { v };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Tfra(Mp4BoxDataTfra {
            version,
            flags,
            track_id,
            length_size_of_traf_num: fix_len(len_traf),
            length_size_of_trun_num: fix_len(len_trun),
            length_size_of_sample_num: fix_len(len_sample),
            time,
            moof_offset,
            traf_number,
            trun_number,
            sample_number,
        });
    }
    true
}

fn mp4_read_box_pnot<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    if b.size != 20 {
        return false;
    }
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let date = cur.get_u32_be();
    let version = cur.get_u16_be();
    if version != 0 {
        return false;
    }
    let pnot_type = cur.get_fourcc();
    let index = cur.get_u16_be();
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Pnot(Mp4BoxDataPnot {
            date,
            pnot_type,
            index,
        });
    }
    true
}

fn mp4_read_box_sa3d<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.get_u8() != 0 {
        return false;
    }
    let data = Mp4BoxDataSa3d {
        ambisonic_type: cur.get_u8(),
        ambisonic_order: cur.get_u32_be(),
        ambisonic_channel_ordering: cur.get_u8(),
        ambisonic_normalization: cur.get_u8(),
        num_channels: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Sa3d(data);
    }
    true
}

fn mp4_read_box_reference<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let iref_flags = b
        .father
        .and_then(|fid| tree.get(fid))
        .and_then(|f| match &f.data {
            Mp4BoxData::Iref(ir) => Some(ir.flags),
            _ => None,
        })
        .unwrap_or(0);

    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let from_item_id = if iref_flags == 0 {
        cur.get_u16_be() as u32
    } else {
        cur.get_u32_be()
    };
    let ref_count = cur.get_u16_be() as usize;
    let id_size = if iref_flags == 0 { 2 } else { 4 };
    if cur.remaining() / id_size < ref_count {
        return false;
    }
    let mut to_item_ids = Vec::with_capacity(ref_count);
    for _ in 0..ref_count {
        to_item_ids.push(if iref_flags == 0 {
            cur.get_u16_be() as u32
        } else {
            cur.get_u32_be()
        });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Refbox(Mp4BoxDataRefbox {
            from_item_id,
            to_item_ids,
        });
    }
    true
}

fn mp4_read_box_iref<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter_partial(stream, &b, 12) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    if cur.remaining() < 4 {
        return false;
    }
    let (version, flags) = cur.get_version_flags();
    if version > 0 {
        return false;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Iref(Mp4BoxDataIref { version, flags });
    }
    let mut remain = b.size.saturating_sub(12);
    while remain > 8 {
        let Some(cid) = mp4_read_box_using(tree, stream, box_id, mp4_read_box_reference) else {
            break;
        };
        let csize = tree.get(cid).map(|c| c.size).unwrap_or(0);
        if remain < csize {
            tree.free_box(cid);
            break;
        }
        tree.add_child(box_id, cid);
        remain -= csize;
    }
    mp4_seek(stream, b.pos + b.size).is_ok()
}

fn mp4_read_box_iloc<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    cur.skip(3);
    let b0 = cur.get_u8();
    let offset_size = b0 >> 4;
    let length_size = b0 & 0x0f;
    let b1 = cur.get_u8();
    let base_offset_size = b1 >> 4;
    let index_size = if version == 0 { 0 } else { b1 & 0x0f };

    let valid_sz = |s: u8| s == 0 || s == 4 || s == 8;
    if !valid_sz(offset_size)
        || !valid_sz(length_size)
        || !valid_sz(base_offset_size)
        || !valid_sz(index_size)
    {
        return false;
    }

    let item_count = if version < 2 {
        cur.get_u16_be() as u32
    } else if version == 2 {
        cur.get_u32_be()
    } else {
        return false;
    };

    if (cur.remaining() / 6) < item_count as usize {
        return false;
    }

    let read_sized = |c: &mut ByteCursor<'_>, sz: u8| -> u64 {
        match sz {
            4 => c.get_u32_be() as u64,
            8 => c.get_u64_be(),
            _ => 0,
        }
    };

    let mut items = Vec::with_capacity(item_count as usize);
    for _ in 0..item_count {
        let item_id = if version < 2 {
            cur.get_u16_be() as u32
        } else {
            cur.get_u32_be()
        };
        let construction_method = if version > 0 {
            (cur.get_u16_be() & 0x0f) as u8
        } else {
            0
        };
        let data_reference_index = cur.get_u16_be();
        let base_offset = read_sized(&mut cur, base_offset_size);
        let extent_count = cur.get_u16_be();
        if extent_count == 0 {
            return false;
        }
        let entry_size = (if version > 0 { index_size as usize } else { 0 })
            + (offset_size as usize)
            + (length_size as usize);
        if entry_size > 0 && cur.remaining() / entry_size < extent_count as usize {
            return false;
        }
        let mut extents = Vec::with_capacity(extent_count as usize);
        for _ in 0..extent_count {
            let extent_index = if version > 0 {
                read_sized(&mut cur, index_size)
            } else {
                0
            };
            let extent_offset = read_sized(&mut cur, offset_size);
            let extent_length = read_sized(&mut cur, length_size);
            extents.push(Mp4BoxIlocExtent {
                extent_index,
                extent_offset,
                extent_length,
            });
        }
        items.push(Mp4BoxIlocItem {
            item_id,
            construction_method,
            data_reference_index,
            base_offset,
            extents,
        });
    }

    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Iloc(Mp4BoxDataIloc {
            offset_size,
            length_size,
            base_offset_size,
            index_size,
            items,
        });
    }
    true
}

fn mp4_read_box_iinf<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let Ok(vpeek) = stream.peek(9) else {
        return false;
    };
    if vpeek.len() < 9 {
        return false;
    }
    let header_len = 12usize + if vpeek[8] == 0 { 2 } else { 4 };
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter_partial(stream, &b, header_len as u64) else {
        return false;
    };
    if buf.len() < header_len {
        return false;
    }
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    cur.skip(3);
    if version > 2 {
        return false;
    }
    let mut entry_count = if version == 0 {
        cur.get_u16_be() as u32
    } else {
        cur.get_u32_be()
    };

    let mut i = 0u32;
    let mut remain = b.size.saturating_sub(header_len as u64);
    while remain > 8 && i < entry_count {
        let Some(cid) = mp4_read_box(tree, stream, Some(box_id)) else {
            entry_count = i;
            break;
        };
        let csize = tree.get(cid).map(|c| c.size).unwrap_or(0);
        if remain < csize {
            tree.free_box(cid);
            entry_count = i;
            break;
        }
        tree.add_child(box_id, cid);
        remain -= csize;
        i += 1;
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Iinf(Mp4BoxDataIinf { entry_count });
    }
    mp4_seek(stream, b.pos + b.size).is_ok()
}

fn mp4_read_box_infe<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    if version > 3 {
        return false;
    }
    let mut data = Mp4BoxDataInfe {
        flags,
        ..Mp4BoxDataInfe::default()
    };
    if version < 2 {
        data.item_id = cur.get_u16_be() as u32;
        data.item_protection_index = cur.get_u16_be();
        data.item_name = cur.get_stringz();
        if cur.remaining() > 0 {
            data.content_type = cur.get_stringz();
            if cur.remaining() > 0 {
                data.content_encoding = cur.get_stringz();
            }
        }
    } else {
        data.item_id = if version == 2 {
            cur.get_u16_be() as u32
        } else {
            cur.get_u32_be()
        };
        data.item_protection_index = cur.get_u16_be();
        data.item_type = cur.get_fourcc();
        data.item_name = cur.get_stringz();
        if data.item_type == vlc_fourcc(b'm', b'i', b'm', b'e') {
            data.content_type = cur.get_stringz();
            if cur.remaining() > 0 {
                data.content_encoding = cur.get_stringz();
            }
        } else if data.item_type == vlc_fourcc(b'u', b'r', b'i', b' ') {
            data.item_uri_type = cur.get_stringz();
        }
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Infe(data);
    }
    true
}

fn mp4_read_box_pitm<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    cur.skip(3);
    let item_id = if version == 0 {
        cur.get_u16_be() as u32
    } else {
        cur.get_u32_be()
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Pitm(Mp4BoxDataPitm { item_id });
    }
    true
}

fn mp4_read_box_ispe<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let version = cur.get_u8();
    cur.skip(3);
    if version > 0 {
        return false;
    }
    let data = Mp4BoxDataIspe {
        width: cur.get_u32_be(),
        height: cur.get_u32_be(),
    };
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Ispe(data);
    }
    true
}

fn mp4_read_box_ipma<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let b = match tree.get(box_id) {
        Some(b) => b.clone(),
        None => return false,
    };
    let Some(buf) = mp4_readbox_enter(stream, &b) else {
        return false;
    };
    let mut cur = ByteCursor::new(&buf[b.header_size()..]);
    let (version, flags) = cur.get_version_flags();
    let entry_count = cur.get_u32_be();
    let min_entry = if version < 1 { 3 } else { 5 };
    if cur.remaining() / min_entry < entry_count as usize {
        return false;
    }
    let mut entries = Vec::with_capacity(entry_count as usize);
    for _ in 0..entry_count {
        if cur.remaining() < min_entry {
            return false;
        }
        let item_id = if version < 1 {
            cur.get_u16_be() as u32
        } else {
            cur.get_u32_be()
        };
        let assoc_count = cur.get_u8();
        let assoc_sz = if (flags & 0x01) != 0 { 2 } else { 1 };
        if cur.remaining() / assoc_sz < assoc_count as usize {
            return false;
        }
        let mut assocs = Vec::with_capacity(assoc_count as usize);
        for _ in 0..assoc_count {
            let b0 = cur.get_u8();
            let essential = (b0 & 0x80) != 0;
            let mut prop_idx = (b0 & 0x7f) as u16;
            if (flags & 0x01) != 0 {
                prop_idx = (prop_idx << 8) | (cur.get_u8() as u16);
            }
            assocs.push(Mp4BoxIpmaAssoc {
                essential,
                property_index: prop_idx,
            });
        }
        entries.push(Mp4BoxIpmaEntry { item_id, assocs });
    }
    if let Some(node) = tree.get_mut(box_id) {
        node.data = Mp4BoxData::Ipma(Mp4BoxDataIpma { entries });
    }
    true
}

fn mp4_read_box_default<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    _stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    if let Some(node) = tree.get_mut(box_id) {
        node.flags.incomplete = true;
    }
    true
}

fn mp4_read_box_uuid<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
) -> bool {
    let (uuid, size) = match tree.get(box_id) {
        Some(b) => (b.uuid, b.size),
        None => return false,
    };
    if uuid == TFRF_BOX_UUID {
        return mp4_read_box_tfrf(tree, stream, box_id);
    }
    if uuid == TFXD_BOX_UUID {
        return mp4_read_box_tfxd(tree, stream, box_id);
    }
    if uuid == XML360_BOX_UUID {
        return mp4_read_box_xml360(tree, stream, box_id);
    }
    if uuid == PS3DDS_BOX_UUID && size == 28 {
        return mp4_read_box_binary(tree, stream, box_id);
    }
    true
}

// ---------------------------------------------------------------------------
// Dispatch Table (`MP4_Box_Function`)
// ---------------------------------------------------------------------------

type BoxReaderFn<S> = fn(&mut Mp4BoxTree, &mut S, Mp4BoxId) -> bool;

fn lookup_box_reader<S: Mp4Stream + ?Sized>(
    box_type: u32,
    parent_type: Option<u32>,
) -> BoxReaderFn<S> {
    let table: &[(u32, BoxReaderFn<S>, u32)] = &[
        // Containers
        (ATOM_MOOV, mp4_read_box_container, 0),
        (ATOM_TRAK, mp4_read_box_container, ATOM_MOOV),
        (ATOM_TRAK, mp4_read_box_container, ATOM_FOOV),
        (ATOM_MDIA, mp4_read_box_mdia, ATOM_TRAK),
        (ATOM_MOOF, mp4_read_box_container, 0),
        (ATOM_MINF, mp4_read_box_container, ATOM_MDIA),
        (ATOM_STBL, mp4_read_box_container, ATOM_MINF),
        (ATOM_DINF, mp4_read_box_container, ATOM_MINF),
        (ATOM_DINF, mp4_read_box_container, ATOM_META),
        (ATOM_EDTS, mp4_read_box_container, ATOM_TRAK),
        (ATOM_UDTA, mp4_read_box_container, 0),
        (ATOM_NMHD, mp4_read_box_container, ATOM_MINF),
        (ATOM_HNTI, mp4_read_box_container, ATOM_UDTA),
        (ATOM_RMRA, mp4_read_box_container, ATOM_MOOV),
        (ATOM_RMDA, mp4_read_box_container, ATOM_RMRA),
        (ATOM_TREF, mp4_read_box_tref, ATOM_TRAK),
        (ATOM_GMHD, mp4_read_box_container, ATOM_MINF),
        (ATOM_WAVE, mp4_read_box_container, ATOM_STSD),
        (ATOM_WAVE, mp4_read_box_container, ATOM_MP4A),
        (ATOM_WAVE, mp4_read_box_container, ATOM_WMA2),
        (ATOM_WAVE, mp4_read_box_container, ATOM_IN24),
        (ATOM_WAVE, mp4_read_box_container, ATOM_IN32),
        (ATOM_WAVE, mp4_read_box_container, ATOM_FL32),
        (ATOM_WAVE, mp4_read_box_container, ATOM_FL64),
        (ATOM_WAVE, mp4_read_box_container, ATOM_QDMC),
        (ATOM_WAVE, mp4_read_box_container, ATOM_QDM2),
        (ATOM_WAVE, mp4_read_box_container, ATOM_XIFL),
        (ATOM_WAVE, mp4_read_box_container, ATOM_XIVS),
        (ATOM_ILST, mp4_read_box_ilst, ATOM_META),
        (ATOM_MVEX, mp4_read_box_container, ATOM_MOOV),
        (ATOM_MVEX, mp4_read_box_container, ATOM_FTYP),
        // QuickTime compression
        (ATOM_FOOV, mp4_read_box_container, 0),
        (ATOM_CMOV, mp4_read_box_cmov, ATOM_FOOV),
        (ATOM_CMOV, mp4_read_box_cmov, ATOM_MOOV),
        (ATOM_DCOM, mp4_read_box_dcom, ATOM_CMOV),
        (ATOM_CMVD, mp4_read_box_cmvd, ATOM_CMOV),
        // Specific boxes
        (ATOM_FTYP, mp4_read_box_ftyp, 0),
        (ATOM_STYP, mp4_read_box_ftyp, 0),
        (ATOM_MVHD, mp4_read_box_mvhd, ATOM_MOOV),
        (ATOM_MVHD, mp4_read_box_mvhd, ATOM_FOOV),
        (ATOM_TKHD, mp4_read_box_tkhd, ATOM_TRAK),
        (ATOM_LOAD, mp4_read_box_load, ATOM_TRAK),
        (ATOM_MDHD, mp4_read_box_mdhd, ATOM_MDIA),
        (ATOM_HDLR, mp4_read_box_hdlr, ATOM_MDIA),
        (ATOM_HDLR, mp4_read_box_hdlr, ATOM_META),
        (ATOM_HDLR, mp4_read_box_hdlr, ATOM_MINF),
        (ATOM_VMHD, mp4_read_box_vmhd, ATOM_MINF),
        (ATOM_SMHD, mp4_read_box_smhd, ATOM_MINF),
        (ATOM_HMHD, mp4_read_box_hmhd, ATOM_MINF),
        (ATOM_ALIS, mp4_read_box_skip, ATOM_DREF),
        (ATOM_URL, mp4_read_box_url, 0),
        (ATOM_URN, mp4_read_box_urn, 0),
        (ATOM_DREF, mp4_read_box_ltd_container, 0),
        (ATOM_STTS, mp4_read_box_stts, ATOM_STBL),
        (ATOM_CTTS, mp4_read_box_ctts, ATOM_STBL),
        (ATOM_CSLG, mp4_read_box_cslg, ATOM_STBL),
        (ATOM_STSD, mp4_read_box_stsd, ATOM_STBL),
        (ATOM_STSZ, mp4_read_box_stsz, ATOM_STBL),
        (ATOM_STZ2, mp4_read_box_stz2, ATOM_STBL),
        (ATOM_STSC, mp4_read_box_stsc, ATOM_STBL),
        (ATOM_STCO, mp4_read_box_stco_co64, ATOM_STBL),
        (ATOM_CO64, mp4_read_box_stco_co64, ATOM_STBL),
        (ATOM_STSS, mp4_read_box_stss, ATOM_STBL),
        (ATOM_STSH, mp4_read_box_stsh, ATOM_STBL),
        (ATOM_STDP, mp4_read_box_stdp, 0),
        (ATOM_ELST, mp4_read_box_elst, ATOM_EDTS),
        (ATOM_CPRT, mp4_read_box_cprt, 0),
        (ATOM_ESDS, mp4_read_box_esds, ATOM_WAVE),
        (ATOM_ESDS, mp4_read_box_esds, ATOM_MP4A),
        (ATOM_ESDS, mp4_read_box_esds, ATOM_MP4V),
        (ATOM_ESDS, mp4_read_box_esds, ATOM_MP4S),
        (ATOM_DFLA, mp4_read_box_binary, ATOM_FLAC),
        (ATOM_AV1C, mp4_read_box_av1c, ATOM_AV01),
        (ATOM_AVCC, mp4_read_box_avcc, ATOM_AVC1),
        (ATOM_AVCC, mp4_read_box_avcc, ATOM_AVC3),
        (ATOM_VVCC, mp4_read_box_binary, ATOM_VVC1),
        (ATOM_APVC, mp4_read_box_binary, ATOM_APV1),
        (ATOM_HVCC, mp4_read_box_binary, 0),
        (ATOM_JPEC, mp4_read_box_binary, 0),
        (ATOM_AV1C, mp4_read_box_av1c, ATOM_IPCO),
        (ATOM_VPCC, mp4_read_box_vpcc, ATOM_VP08),
        (ATOM_VPCC, mp4_read_box_vpcc, ATOM_VP09),
        (ATOM_VPCC, mp4_read_box_vpcc, ATOM_VP10),
        (ATOM_SMDM, mp4_read_box_smdm, ATOM_VPCC),
        (ATOM_MDCV, mp4_read_box_smdm, 0),
        (ATOM_COLL, mp4_read_box_coll, ATOM_VPCC),
        (ATOM_CLLI, mp4_read_box_coll, 0),
        (ATOM_DAC3, mp4_read_box_dac3, 0),
        (ATOM_DEC3, mp4_read_box_dec3, 0),
        (ATOM_DVC1, mp4_read_box_dvc1, ATOM_VC1),
        (ATOM_FIEL, mp4_read_box_fiel, 0),
        (ATOM_GLBL, mp4_read_box_binary, 0),
        (ATOM_ENDA, mp4_read_box_enda, 0),
        (ATOM_PCMC, mp4_read_box_pcmc, 0),
        (ATOM_IODS, mp4_read_box_iods, 0),
        (ATOM_PASP, mp4_read_box_pasp, 0),
        (ATOM_CLAP, mp4_read_box_clap, 0),
        (ATOM_BTRT, mp4_read_box_btrt, 0),
        (ATOM_KEYS, mp4_read_box_keys, ATOM_META),
        (ATOM_COLR, mp4_read_box_colr, 0),
        (ATOM_IROT, mp4_read_box_irot, 0),
        (ATOM_DVCC, mp4_read_box_dvcc, 0),
        (ATOM_DVVC, mp4_read_box_dvcc, 0),
        (ATOM_DVWC, mp4_read_box_dvcc, 0),
        // XiphQT
        (ATOM_VCTH, mp4_read_box_binary, ATOM_WAVE),
        (ATOM_VCTC, mp4_read_box_binary, ATOM_WAVE),
        (ATOM_VCTD, mp4_read_box_binary, ATOM_WAVE),
        (ATOM_FCTS, mp4_read_box_binary, ATOM_WAVE),
        // Sample groups
        (ATOM_SBGP, mp4_read_box_sbgp, ATOM_STBL),
        (ATOM_SBGP, mp4_read_box_sbgp, ATOM_TRAF),
        (ATOM_SGPD, mp4_read_box_sgpd, ATOM_STBL),
        (ATOM_SGPD, mp4_read_box_sgpd, ATOM_TRAF),
        // QuickTime preview
        (ATOM_PNOT, mp4_read_box_pnot, 0),
        (ATOM_PICT, mp4_read_box_binary, 0),
        (ATOM_PICT_UPPER, mp4_read_box_binary, 0),
        (ATOM_THUM, mp4_read_box_binary, 0),
        // Skipped boxes
        (ATOM_MDAT, mp4_read_box_skip, 0),
        (ATOM_SKIP, mp4_read_box_skip, 0),
        (ATOM_FREE, mp4_read_box_skip, 0),
        (ATOM_WIDE, mp4_read_box_skip, 0),
        (ATOM_BINM, mp4_read_box_skip, 0),
        // WebVTT
        (ATOM_VTTC, mp4_read_box_container, ATOM_WVTT),
        (ATOM_PAYL, mp4_read_box_binary, ATOM_VTTC),
        // Sound extensions
        (ATOM_CHAN, mp4_read_box_stsdext_chan, 0),
        (ATOM_SRAT, mp4_read_box_stsdext_srat, 0),
        (ATOM_WMA2, mp4_read_box_wma2, ATOM_WAVE),
        (ATOM_DOPS, mp4_read_box_binary, ATOM_OPUS),
        (ATOM_WFEX, mp4_read_box_wma2, ATOM_WMA),
        (ATOM_MJQT, mp4_read_box_default, 0),
        (ATOM_MJHT, mp4_read_box_default, 0),
        (ATOM_STRF, mp4_read_box_strf, ATOM_WVC1),
        (ATOM_STRF, mp4_read_box_strf, ATOM_H264),
        (ATOM_STRF, mp4_read_box_strf, ATOM_WMV3),
        (ATOM_ASF, mp4_read_box_asf, ATOM_WMV3),
        (ATOM_ASF, mp4_read_box_asf, ATOM_WAVE),
        (ATOM_HINT, mp4_read_box_default, ATOM_STBL),
        // hnti
        (ATOM_RTP, mp4_read_box_rtp, ATOM_HNTI),
        (ATOM_SDP, mp4_read_box_sdp, ATOM_HNTI),
        // rrtp
        (ATOM_TIMS, mp4_read_box_tims, 0),
        (ATOM_TSRO, mp4_read_box_tsro, 0),
        (ATOM_TSSY, mp4_read_box_tssy, 0),
        // rmra/rmda
        (ATOM_RDRF, mp4_read_box_rdrf, ATOM_RMDA),
        (ATOM_RMDR, mp4_read_box_rmdr, ATOM_RMDA),
        (ATOM_RMQU, mp4_read_box_rmqu, ATOM_RMDA),
        (ATOM_RMVC, mp4_read_box_rmvc, ATOM_RMDA),
        // DRM / sinf
        (ATOM_SINF, mp4_read_box_container, 0),
        (ATOM_SCHI, mp4_read_box_container, 0),
        (ATOM_USER, mp4_read_box_drms, 0),
        (ATOM_KEY, mp4_read_box_drms, 0),
        (ATOM_IVIV, mp4_read_box_drms, 0),
        (ATOM_PRIV, mp4_read_box_drms, 0),
        (ATOM_FRMA, mp4_read_box_frma, ATOM_SINF),
        (ATOM_FRMA, mp4_read_box_frma, ATOM_WAVE),
        (ATOM_SKCR, mp4_read_box_skcr, 0),
        // ilst meta tags
        (ATOM_0XA9ART, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9ALB, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9CMT, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9COM, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9CPY, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9DAY, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9DES, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9ENC, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9GEN, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9GRP, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9LYR, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9NAM, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9TOO, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9TRK, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_0XA9WRT, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_AART, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_ATID, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_CNID, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_COVR, mp4_read_box_container, ATOM_ILST),
        (ATOM_CPIL, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_DESC, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_DISK, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_FLVR, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_GNRE, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_RTNG, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_TRKN, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_XID_, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_GSHH, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_GSPM, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_GSPU, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_GSSD, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_GSST, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_GSTD, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_ITUN, mp4_read_box_metadata, ATOM_ILST),
        (ATOM_PURL, mp4_read_box_metadata, ATOM_ILST),
        // udta
        (ATOM_0X40PRM, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0X40PRQ, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9ART, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9ALB, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9ARD, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9ARG, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9AUT, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9CAK, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9CMT, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9CON, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9COM, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9CPY, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9DAY, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9DES, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9DIR, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9DIS, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9DSA, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9FMT, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9GEN, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9GRP, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9HST, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9INF, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9ISR, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9LAB, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9LAL, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9LNT, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9LYR, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9MAK, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9MAL, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9MOD, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9NAM, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9OPE, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9PHG, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9PRD_UPPER, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9PRD, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9PRF, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9PUB, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9REQ, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9SNE, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9SNM, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9SOL, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9SRC, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9ST3, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9SWR, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9THX, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9TOO, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9TRK, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9URL, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9WRN, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9XPD, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_0XA9XYZ, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_CHPL, mp4_read_box_chpl, ATOM_UDTA),
        (ATOM_MCPS, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_NAME, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_VNDR, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_SDLN, mp4_read_box_binary, ATOM_UDTA),
        (ATOM_HMMT, mp4_read_box_hmmt, ATOM_UDTA),
        (ATOM_TSEL, mp4_read_box_tsel, ATOM_UDTA),
        // iTunes / QuickTime meta
        (ATOM_META, mp4_read_box_meta, 0),
        (ATOM_ID32, mp4_read_box_binary, ATOM_META),
        (ATOM_DATA, mp4_read_box_data, 0),
        (ATOM_MEAN, mp4_read_box_binary, ATOM_ITUN),
        (ATOM_NAME, mp4_read_box_binary, ATOM_ITUN),
        // SmoothStreaming / fMP4
        (ATOM_TRAF, mp4_read_box_container, ATOM_MOOF),
        (ATOM_MFRA, mp4_read_box_container, 0),
        (ATOM_MFHD, mp4_read_box_mfhd, ATOM_MOOF),
        (ATOM_SIDX, mp4_read_box_sidx, 0),
        (ATOM_TFHD, mp4_read_box_tfhd, ATOM_TRAF),
        (ATOM_TRUN, mp4_read_box_trun, ATOM_TRAF),
        (ATOM_TFDT, mp4_read_box_tfdt, ATOM_TRAF),
        (ATOM_TREX, mp4_read_box_trex, ATOM_MVEX),
        (ATOM_MEHD, mp4_read_box_mehd, ATOM_MVEX),
        (ATOM_SDTP, mp4_read_box_sdtp, 0),
        (ATOM_TFRA, mp4_read_box_tfra, ATOM_MFRA),
        (ATOM_MFRO, mp4_read_box_mfro, ATOM_MFRA),
        (ATOM_UUID, mp4_read_box_uuid, 0),
        // Spatial / 360 / VR
        (ATOM_ST3D, mp4_read_box_st3d, 0),
        (ATOM_SV3D, mp4_read_box_container, 0),
        (ATOM_PROJ, mp4_read_box_container, ATOM_SV3D),
        (ATOM_PRHD, mp4_read_box_prhd, ATOM_PROJ),
        (ATOM_EQUI, mp4_read_box_equi, ATOM_PROJ),
        (ATOM_CBMP, mp4_read_box_cbmp, ATOM_PROJ),
        // Ambisonics
        (ATOM_SA3D, mp4_read_box_sa3d, 0),
        // ISO4 / HEIF meta
        (ATOM_IDAT, mp4_read_box_skip, ATOM_META),
        (ATOM_ILOC, mp4_read_box_iloc, ATOM_META),
        (ATOM_IINF, mp4_read_box_iinf, ATOM_META),
        (ATOM_INFE, mp4_read_box_infe, ATOM_IINF),
        (ATOM_IREF, mp4_read_box_iref, ATOM_META),
        (ATOM_PITM, mp4_read_box_pitm, ATOM_META),
        (ATOM_IPRP, mp4_read_box_container, ATOM_META),
        (ATOM_IPCO, mp4_read_box_container, ATOM_IPRP),
        (ATOM_ISPE, mp4_read_box_ispe, ATOM_IPCO),
        (ATOM_IPMA, mp4_read_box_ipma, ATOM_IPRP),
        // Sentinel
        (0, mp4_read_box_default, 0),
    ];

    for &(t, func, req_parent) in table {
        if req_parent != 0 {
            if let Some(pt) = parent_type {
                if pt != req_parent {
                    continue;
                }
            }
        }
        if t == box_type || t == 0 {
            return func;
        }
    }
    mp4_read_box_default
}

fn mp4_box_read_specific<S: Mp4Stream + ?Sized>(
    tree: &mut Mp4BoxTree,
    stream: &mut S,
    box_id: Mp4BoxId,
    father_id: Option<Mp4BoxId>,
) -> VlcResult<()> {
    let box_type = tree
        .get(box_id)
        .map(|b| b.box_type)
        .ok_or(VlcError::NoObj)?;
    let parent_type = father_id.and_then(|fid| tree.get(fid)).map(|f| f.box_type);
    let func = lookup_box_reader::<S>(box_type, parent_type);
    if func(tree, stream, box_id) {
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "failed reading box {}",
            fourcc_to_string(box_type)
        )))
    }
}

// ---------------------------------------------------------------------------
// Top-level Public Entry Points (`MP4_BoxGetNextChunk`, `MP4_BoxGetRoot`)
// ---------------------------------------------------------------------------

/// Parses the next chunk (`moof` / `sidx` / `mdat`) into a virtual root (`MP4_BoxGetNextChunk`).
pub fn mp4_box_get_next_chunk<S: Mp4Stream + ?Sized>(
    stream: &mut S,
) -> Option<(Mp4BoxTree, Mp4BoxId)> {
    let mut tree = Mp4BoxTree::new();
    let fakeroot = tree.alloc_box(ATOM_ROOT);
    if let Some(node) = tree.get_mut(fakeroot) {
        node.short_size = 1;
    }

    mp4_read_box_container_children(tree.by_ref_mut(), stream, fakeroot, &[ATOM_MOOV, ATOM_MOOF]);
    let children = tree.get(fakeroot)?.children.clone();
    if children.is_empty() {
        return None;
    }
    let total_size: u64 = children
        .iter()
        .filter_map(|&cid| tree.get(cid).map(|c| c.size))
        .sum();
    if let Some(node) = tree.get_mut(fakeroot) {
        node.size = total_size;
    }
    Some((tree, fakeroot))
}

trait TreeMutHelper {
    fn by_ref_mut(&mut self) -> &mut Mp4BoxTree;
}

impl TreeMutHelper for Mp4BoxTree {
    fn by_ref_mut(&mut self) -> &mut Mp4BoxTree {
        self
    }
}

/// Parses an entire MP4 stream into an `Mp4BoxTree` rooted at a virtual `root` box (`MP4_BoxGetRoot`).
pub fn mp4_box_get_root<S: Mp4Stream + ?Sized>(
    stream: &mut S,
) -> Option<(Mp4BoxTree, Mp4BoxId)> {
    let mut tree = Mp4BoxTree::new();
    let vroot = tree.alloc_box(ATOM_ROOT);
    let stream_size = stream.size().unwrap_or(0);
    if let Some(node) = tree.get_mut(vroot) {
        node.short_size = 1;
        node.size = stream_size;
    }

    // First get moov or mdat
    let mut result = mp4_read_box_container_children(&mut tree, stream, vroot, &[ATOM_MOOV, ATOM_MDAT]);

    // mdat appeared first
    if result && tree.box_get(vroot, "moov").is_none() {
        if !stream.can_seek() {
            let _ = mp4_seek(stream, 0);
            return None;
        }
        result = mp4_read_box_container_children(&mut tree, stream, vroot, &[ATOM_MOOV]);
    }

    if !result {
        return Some((tree, vroot));
    }

    // Fragmented MP4 if moov/mvex is present
    if tree.box_count(vroot, "moov/mvex") > 0 {
        mp4_read_box_container_restricted(
            &mut tree,
            stream,
            vroot,
            &[ATOM_SIDX],
            &[ATOM_MOOF, ATOM_MDAT],
        );
        return Some((tree, vroot));
    }

    if stream.tell() + 8 < stream_size {
        if !mp4_read_box_container_children(&mut tree, stream, vroot, &[]) {
            let _ = mp4_seek(stream, 0);
            return None;
        }
    }

    // Uncompress cmov if present under moov or foov
    let cmov_opt = tree
        .box_get(vroot, "moov/cmov")
        .or_else(|| tree.box_get(vroot, "foov/cmov"));
    if let Some(cmov_id) = cmov_opt {
        let parent_type = tree
            .get(cmov_id)
            .and_then(|c| c.father)
            .and_then(|fid| tree.get(fid))
            .map(|f| f.box_type);
        if let Some(pt) = parent_type {
            let old_moov = tree.extract_child(vroot, pt);
            if let Some(umoov) = tree.extract_child(cmov_id, ATOM_MOOV) {
                tree.add_child(vroot, umoov);
            }
            if let Some(old_id) = old_moov {
                tree.free_box(old_id);
            }
        }
    }

    Some((tree, vroot))
}

impl fmt::Display for Mp4BoxDataFtyp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ftyp(major={}, minor={}, compat={})",
            VlcFourcc(self.major_brand),
            self.minor_version,
            self.compatible_brands.len()
        )
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn push_box(box_type: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let total = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(total as usize);
        out.extend_from_slice(&total.to_be_bytes());
        out.extend_from_slice(box_type);
        out.extend_from_slice(payload);
        out
    }

    fn push_full_box(box_type: &[u8; 4], version: u8, flags: u32, payload: &[u8]) -> Vec<u8> {
        let mut inner = Vec::with_capacity(4 + payload.len());
        inner.push(version);
        inner.push(((flags >> 16) & 0xff) as u8);
        inner.push(((flags >> 8) & 0xff) as u8);
        inner.push((flags & 0xff) as u8);
        inner.extend_from_slice(payload);
        push_box(box_type, &inner)
    }

    #[test]
    fn test_qt_language_decoding() {
        assert_eq!(decode_qt_language_code(0), (*b"eng", true, true));
        assert_eq!(decode_qt_language_code(1), (*b"fra", true, true));
        assert_eq!(decode_qt_language_code(128), (*b"cym", true, true));
        assert_eq!(decode_qt_language_code(148), (*b"gre", true, true));
        assert_eq!(decode_qt_language_code(200), ([0, 0, 0], true, false));
        // ISO-639-2/T packed "eng": (('e'-0x60)<<10) | (('n'-0x60)<<5) | ('g'-0x60) = 0x15C7
        assert_eq!(decode_qt_language_code(0x15C7), (*b"eng", false, true));
        assert_eq!(decode_qt_language_code(0x55C4), ([0, 0, 0], false, false));
    }

    #[test]
    fn test_box_get_root_and_path_lookup() {
        // ftyp
        let mut ftyp_payload = Vec::new();
        ftyp_payload.extend_from_slice(b"isom");
        ftyp_payload.extend_from_slice(&512u32.to_be_bytes());
        ftyp_payload.extend_from_slice(b"isom");
        ftyp_payload.extend_from_slice(b"iso2");
        let ftyp = push_box(b"ftyp", &ftyp_payload);

        // mvhd v0 (96 bytes payload after version/flags)
        let mut mvhd_payload = vec![0u8; 96];
        mvhd_payload[8..12].copy_from_slice(&1000u32.to_be_bytes()); // timescale
        mvhd_payload[12..16].copy_from_slice(&5000u32.to_be_bytes()); // duration
        mvhd_payload[92..96].copy_from_slice(&2u32.to_be_bytes()); // next_track_id
        let mvhd = push_full_box(b"mvhd", 0, 0, &mvhd_payload);

        // tkhd v0 (80 bytes payload after version/flags)
        let mut tkhd_payload = vec![0u8; 80];
        tkhd_payload[8..12].copy_from_slice(&1u32.to_be_bytes()); // track_id
        tkhd_payload[16..20].copy_from_slice(&5000u32.to_be_bytes()); // duration
        // Identity matrix at offset 36..72: a=65536, e=65536, i=1073741824
        tkhd_payload[36..40].copy_from_slice(&0x0001_0000i32.to_be_bytes());
        tkhd_payload[52..56].copy_from_slice(&0x0001_0000i32.to_be_bytes());
        tkhd_payload[68..72].copy_from_slice(&0x4000_0000i32.to_be_bytes());
        tkhd_payload[72..76].copy_from_slice(&(1920u32 << 16).to_be_bytes());
        tkhd_payload[76..80].copy_from_slice(&(1080u32 << 16).to_be_bytes());
        let tkhd = push_full_box(b"tkhd", 0, MP4_TRACK_ENABLED | MP4_TRACK_IN_MOVIE, &tkhd_payload);

        // mdhd v0 (20 bytes payload after version/flags)
        let mut mdhd_payload = vec![0u8; 20];
        mdhd_payload[8..12].copy_from_slice(&48000u32.to_be_bytes());
        mdhd_payload[12..16].copy_from_slice(&240000u32.to_be_bytes());
        mdhd_payload[16..18].copy_from_slice(&0x15C7u16.to_be_bytes()); // "eng"
        let mdhd = push_full_box(b"mdhd", 0, 0, &mdhd_payload);

        // hdlr
        let mut hdlr_payload = Vec::new();
        hdlr_payload.extend_from_slice(&0u32.to_be_bytes());
        hdlr_payload.extend_from_slice(b"vide");
        hdlr_payload.extend_from_slice(&[0u8; 12]);
        hdlr_payload.extend_from_slice(b"VideoHandler\0");
        let hdlr = push_full_box(b"hdlr", 0, 0, &hdlr_payload);

        // stts with a bogus 0 delta that should be patched to 1
        let mut stts_payload = Vec::new();
        stts_payload.extend_from_slice(&1u32.to_be_bytes());
        stts_payload.extend_from_slice(&10u32.to_be_bytes());
        stts_payload.extend_from_slice(&0u32.to_be_bytes());
        let stts = push_full_box(b"stts", 0, 0, &stts_payload);

        // stco
        let mut stco_payload = Vec::new();
        stco_payload.extend_from_slice(&2u32.to_be_bytes());
        stco_payload.extend_from_slice(&1024u32.to_be_bytes());
        stco_payload.extend_from_slice(&2048u32.to_be_bytes());
        let stco = push_full_box(b"stco", 0, 0, &stco_payload);

        let stbl = push_box(b"stbl", &[stts, stco].concat());
        let vmhd = push_full_box(b"vmhd", 0, 1, &[0u8; 8]);
        let minf = push_box(b"minf", &[vmhd, stbl].concat());
        let mdia = push_box(b"mdia", &[mdhd, hdlr, minf].concat());
        let trak = push_box(b"trak", &[tkhd, mdia].concat());
        let moov = push_box(b"moov", &[mvhd, trak].concat());
        let mdat = push_box(b"mdat", &[0u8; 16]);

        let mut file = Vec::new();
        file.extend_from_slice(&ftyp);
        file.extend_from_slice(&moov);
        file.extend_from_slice(&mdat);

        let mut stream = MemoryStream::new(&file);
        let (tree, root) = mp4_box_get_root(&mut stream).expect("root parse");

        assert_eq!(tree.box_count(root, "/moov/trak"), 1);
        let ftyp_id = tree.box_get(root, "ftyp").expect("ftyp");
        match &tree.get(ftyp_id).unwrap().data {
            Mp4BoxData::Ftyp(f) => {
                assert_eq!(f.major_brand, BRAND_ISOM);
                assert_eq!(f.compatible_brands, vec![BRAND_ISOM, BRAND_ISO2]);
            }
            other => panic!("unexpected ftyp data: {other:?}"),
        }

        let mdhd_id = tree.box_get(root, "/moov/trak[0]/mdia/mdhd").expect("mdhd");
        match &tree.get(mdhd_id).unwrap().data {
            Mp4BoxData::Mdhd(m) => {
                assert_eq!(m.timescale, 48000);
                assert_eq!(m.language, *b"eng");
                assert!(!m.mac_encoding);
            }
            other => panic!("unexpected mdhd data: {other:?}"),
        }

        let hdlr_id = tree.box_get(mdhd_id, "../hdlr").expect("relative hdlr");
        match &tree.get(hdlr_id).unwrap().data {
            Mp4BoxData::Hdlr(h) => {
                assert_eq!(h.handler_type, ATOM_VIDE);
                assert_eq!(h.name.as_deref(), Some("VideoHandler"));
            }
            other => panic!("unexpected hdlr data: {other:?}"),
        }

        let stts_id = tree.box_get(root, "/moov/trak/mdia/minf/stbl/stts").expect("stts");
        match &tree.get(stts_id).unwrap().data {
            Mp4BoxData::Stts(s) => assert_eq!(s.sample_delta, vec![1]),
            other => panic!("unexpected stts: {other:?}"),
        }

        let dump = tree.dump_structure(root);
        assert!(dump[0].contains("root"));
        assert!(dump.iter().any(|l| l.contains("stco")));
    }

    #[test]
    fn test_stz2_esds_and_tfra_parsing() {
        // stz2 with 4-bit field size and 3 samples -> 2 bytes: [0xA5, 0x30] => sizes [10, 5, 3]
        let mut stz2_payload = vec![0u8; 3]; // reserved
        stz2_payload.push(4); // field_size
        stz2_payload.extend_from_slice(&3u32.to_be_bytes());
        stz2_payload.push(0xA5);
        stz2_payload.push(0x30);
        let stz2 = push_full_box(b"stz2", 0, 0, &stz2_payload);

        // esds with ESDescr(0x03) -> DecConfig(0x04) -> DecSpecific(0x05)
        let mut esds_payload = Vec::new();
        esds_payload.push(0x03); // ESDescrTag
        esds_payload.push(25); // len
        esds_payload.extend_from_slice(&1u16.to_be_bytes()); // ES_ID
        esds_payload.push(0x00); // flags
        esds_payload.push(0x04); // DecConfigDescrTag
        esds_payload.push(17); // len
        esds_payload.push(0x40); // AAC objectProfileIndication
        esds_payload.push(0x15); // streamType = 5 (audio)
        esds_payload.extend_from_slice(&[0x00, 0x03, 0x00]); // bufferSizeDB
        esds_payload.extend_from_slice(&128000u32.to_be_bytes());
        esds_payload.extend_from_slice(&128000u32.to_be_bytes());
        esds_payload.push(0x05); // DecSpecificDescrTag
        esds_payload.push(2); // len
        esds_payload.extend_from_slice(&[0x12, 0x10]);
        let esds = push_full_box(b"esds", 0, 0, &esds_payload);

        let mp4a_payload = {
            let mut p = vec![0u8; 28]; // 8 common + 20 soun v0
            p[6..8].copy_from_slice(&1u16.to_be_bytes());
            p[16..18].copy_from_slice(&2u16.to_be_bytes());
            p[18..20].copy_from_slice(&16u16.to_be_bytes());
            p[24..26].copy_from_slice(&44100u16.to_be_bytes());
            p.extend_from_slice(&esds);
            p
        };
        let mp4a = push_box(b"mp4a", &mp4a_payload);
        let stsd = push_full_box(b"stsd", 0, 0, &[&1u32.to_be_bytes()[..], &mp4a].concat());
        let hdlr = push_full_box(
            b"hdlr",
            0,
            0,
            &[&0u32.to_be_bytes()[..], b"soun", &[0u8; 12]].concat(),
        );
        let mut tfra_payload = Vec::new();
        tfra_payload.extend_from_slice(&1u32.to_be_bytes()); // track_ID = 1
        // lengths: traf=0 (1 byte), trun=1 (2 bytes), sample=0 (1 byte) -> 0x04
        tfra_payload.extend_from_slice(&0x0000_0004u32.to_be_bytes());
        tfra_payload.extend_from_slice(&1u32.to_be_bytes()); // 1 entry
        tfra_payload.extend_from_slice(&1000u64.to_be_bytes()); // time
        tfra_payload.extend_from_slice(&4096u64.to_be_bytes()); // moof_offset
        tfra_payload.push(1); // traf_number (1 byte)
        tfra_payload.extend_from_slice(&2u16.to_be_bytes()); // trun_number (2 bytes)
        tfra_payload.push(3); // sample_number (1 byte)
        let tfra = push_full_box(b"tfra", 1, 0, &tfra_payload);
        let mfra = push_box(b"mfra", &tfra);

        let stbl = push_box(b"stbl", &[stsd, stz2].concat());
        let minf = push_box(b"minf", &stbl);
        let mdia = push_box(b"mdia", &[hdlr, minf].concat());
        let trak = push_box(b"trak", &mdia);
        let moov = push_box(b"moov", &trak);
        let file = [moov, mfra].concat();

        let mut stream = MemoryStream::new(&file);
        let (tree, root) = mp4_box_get_root(&mut stream).expect("parse");

        let stz2_id = tree.box_get(root, "/moov/trak/mdia/minf/stbl/stz2").expect("stz2");
        match &tree.get(stz2_id).unwrap().data {
            Mp4BoxData::Stsz(s) => assert_eq!(s.entry_size, vec![10, 5, 3]),
            other => panic!("unexpected stz2: {other:?}"),
        }

        let esds_id = tree
            .box_get(root, "/moov/trak/mdia/minf/stbl/stsd/mp4a/esds")
            .expect("esds");
        match &tree.get(esds_id).unwrap().data {
            Mp4BoxData::Esds(e) => {
                let dec = e.es_descriptor.dec_config_descr.as_ref().expect("dec");
                assert_eq!(dec.object_profile_indication, 0x40);
                assert_eq!(dec.stream_type, 5);
                assert_eq!(dec.decoder_specific_info, vec![0x12, 0x10]);
            }
            other => panic!("unexpected esds: {other:?}"),
        }

        let tfra_id = tree.box_get(root, "/mfra/tfra").expect("tfra");
        match &tree.get(tfra_id).unwrap().data {
            Mp4BoxData::Tfra(t) => {
                assert_eq!(t.track_id, 1);
                assert_eq!(t.time, vec![1000]);
                assert_eq!(t.moof_offset, vec![4096]);
                assert_eq!(t.traf_number, vec![1]);
                assert_eq!(t.trun_number, vec![2]);
                assert_eq!(t.sample_number, vec![3]);
            }
            other => panic!("unexpected tfra: {other:?}"),
        }
    }

    #[test]
    fn test_delayed_stsd_after_missing_hdlr() {
        // Put minf (with stbl/stsd) BEFORE hdlr inside mdia to exercise delayed stsd re-parsing!
        let mut vide_payload = vec![0u8; 78];
        vide_payload[6..8].copy_from_slice(&1u16.to_be_bytes());
        vide_payload[24..26].copy_from_slice(&640u16.to_be_bytes());
        vide_payload[26..28].copy_from_slice(&480u16.to_be_bytes());
        vide_payload[42] = 4;
        vide_payload[43..47].copy_from_slice(b"H264");
        vide_payload[74..76].copy_from_slice(&24u16.to_be_bytes());
        vide_payload[76..78].copy_from_slice(&(-1i16).to_be_bytes());
        let avc1 = push_box(b"avc1", &vide_payload);

        let stsd = push_full_box(b"stsd", 0, 0, &[&1u32.to_be_bytes()[..], &avc1].concat());
        let stbl = push_box(b"stbl", &stsd);
        let minf = push_box(b"minf", &stbl);
        let hdlr = push_full_box(
            b"hdlr",
            0,
            0,
            &[&0u32.to_be_bytes()[..], b"vide", &[0u8; 12]].concat(),
        );
        let mdia = push_box(b"mdia", &[minf, hdlr].concat());
        let trak = push_box(b"trak", &mdia);
        let moov = push_box(b"moov", &trak);

        let mut stream = MemoryStream::new(&moov);
        let (tree, root) = mp4_box_get_root(&mut stream).expect("parse");
        let avc1_id = tree
            .box_get(root, "/moov/trak/mdia/minf/stbl/stsd/avc1")
            .expect("delayed avc1");
        match &tree.get(avc1_id).unwrap().data {
            Mp4BoxData::SampleVide(v) => {
                assert_eq!(v.width, 640);
                assert_eq!(v.height, 480);
                assert_eq!(v.compressorname, "H264");
            }
            other => panic!("unexpected vide: {other:?}"),
        }
    }

    #[test]
    fn test_cmov_zlib_compressed_moov() {
        // Construct a valid moov containing an mvhd, wrap it in a stored-block zlib stream inside cmvd!
        let mut mvhd_payload = vec![0u8; 96];
        mvhd_payload[8..12].copy_from_slice(&90000u32.to_be_bytes());
        mvhd_payload[12..16].copy_from_slice(&180000u32.to_be_bytes());
        let mvhd = push_full_box(b"mvhd", 0, 0, &mvhd_payload);
        let inner_moov = push_box(b"moov", &mvhd);

        // Wrap inner_moov in a valid RFC 1950 + RFC 1951 stored deflate stream
        let mut zlib_bytes = Vec::new();
        zlib_bytes.push(0x78); // CMF: CM=8, CINFO=7
        zlib_bytes.push(0x01); // FLG: (0x7801 % 31 == 0)
        zlib_bytes.push(0x01); // BFINAL=1, BTYPE=00 (stored)
        let len = inner_moov.len() as u16;
        zlib_bytes.extend_from_slice(&len.to_le_bytes());
        zlib_bytes.extend_from_slice(&(!len).to_le_bytes());
        zlib_bytes.extend_from_slice(&inner_moov);
        zlib_bytes.extend_from_slice(&adler32(&inner_moov).to_be_bytes());

        let dcom = push_box(b"dcom", b"zlib");
        let mut cmvd_payload = Vec::new();
        cmvd_payload.extend_from_slice(&(inner_moov.len() as u32).to_be_bytes());
        cmvd_payload.extend_from_slice(&zlib_bytes);
        let cmvd = push_box(b"cmvd", &cmvd_payload);

        let cmov = push_box(b"cmov", &[dcom, cmvd].concat());
        let outer_moov = push_box(b"moov", &cmov);

        let mut stream = MemoryStream::new(&outer_moov);
        let (tree, root) = mp4_box_get_root(&mut stream).expect("parse cmov");
        let mvhd_id = tree.box_get(root, "/moov/mvhd").expect("uncompressed mvhd");
        match &tree.get(mvhd_id).unwrap().data {
            Mp4BoxData::Mvhd(m) => {
                assert_eq!(m.timescale, 90000);
                assert_eq!(m.duration, 180000);
            }
            other => panic!("unexpected mvhd: {other:?}"),
        }
    }
}
