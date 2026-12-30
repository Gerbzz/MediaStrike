//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/libmp4.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mp4/libmp4.h` (Laurent Aimar, VideoLAN / VLC authors)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Defines MP4/ISO-BMFF/QuickTime/HEIF brand and atom FourCC constants, handler
//! identifiers, sample-group identifiers, box/track/fragment flags, well-known
//! UUIDs, all typed `MP4_Box_data_*` payload structures, the `Mp4Box` tree node,
//! and safe tree-query/header-size helpers.

#![allow(non_upper_case_globals, non_camel_case_types, non_snake_case, dead_code)]

use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::prelude::*;

/// Alias for scaled MP4 media/movie time (`stime_t`).
pub type Stime = i64;
pub type stime_t = Stime;

pub const BLOCK16x16: usize = 1 << 16;
pub const MP4_MFRO_BOXSIZE: usize = 16;

/// Helper to construct a `VlcFourcc` from 4 ASCII/byte components.
pub const fn mp4_fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

// ============================================================================
// Brands (`BRAND_*`)
// ============================================================================

pub const BRAND_3gp4: VlcFourcc = mp4_fourcc(b'3', b'g', b'p', b'4');
pub const BRAND_3gp5: VlcFourcc = mp4_fourcc(b'3', b'g', b'p', b'5');
pub const BRAND_3gp6: VlcFourcc = mp4_fourcc(b'3', b'g', b'p', b'6');
pub const BRAND_3gp7: VlcFourcc = mp4_fourcc(b'3', b'g', b'p', b'7');
pub const BRAND_isml: VlcFourcc = mp4_fourcc(b'i', b's', b'm', b'l');
pub const BRAND_isom: VlcFourcc = mp4_fourcc(b'i', b's', b'o', b'm');
pub const BRAND_iso2: VlcFourcc = mp4_fourcc(b'i', b's', b'o', b'2');
pub const BRAND_iso6: VlcFourcc = mp4_fourcc(b'i', b's', b'o', b'6');
pub const BRAND_qt__: VlcFourcc = mp4_fourcc(b'q', b't', b' ', b' ');
pub const BRAND_f4v: VlcFourcc = mp4_fourcc(b'f', b'4', b'v', b' ');
pub const BRAND_dash: VlcFourcc = mp4_fourcc(b'd', b'a', b's', b'h');
pub const BRAND_smoo: VlcFourcc = mp4_fourcc(b's', b'm', b'o', b'o');
pub const BRAND_mp41: VlcFourcc = mp4_fourcc(b'm', b'p', b'4', b'1');
pub const BRAND_av01: VlcFourcc = mp4_fourcc(b'a', b'v', b'0', b'1');
pub const BRAND_avc1: VlcFourcc = mp4_fourcc(b'a', b'v', b'c', b'1');
pub const BRAND_M4A: VlcFourcc = mp4_fourcc(b'M', b'4', b'A', b' ');
pub const BRAND_piff: VlcFourcc = mp4_fourcc(b'p', b'i', b'f', b'f');
pub const BRAND_mif1: VlcFourcc = mp4_fourcc(b'm', b'i', b'f', b'1');
pub const BRAND_msf1: VlcFourcc = mp4_fourcc(b'm', b's', b'f', b'1');
pub const BRAND_heic: VlcFourcc = mp4_fourcc(b'h', b'e', b'i', b'c');
pub const BRAND_heix: VlcFourcc = mp4_fourcc(b'h', b'e', b'i', b'x');
pub const BRAND_hevc: VlcFourcc = mp4_fourcc(b'h', b'e', b'v', b'c');
pub const BRAND_hevx: VlcFourcc = mp4_fourcc(b'h', b'e', b'v', b'x');
pub const BRAND_jpeg: VlcFourcc = mp4_fourcc(b'j', b'p', b'e', b'g');
pub const BRAND_jpgs: VlcFourcc = mp4_fourcc(b'j', b'p', b'g', b's');
pub const BRAND_avci: VlcFourcc = mp4_fourcc(b'a', b'v', b'c', b'i');
pub const BRAND_avcs: VlcFourcc = mp4_fourcc(b'a', b'v', b'c', b's');
pub const BRAND_avif: VlcFourcc = mp4_fourcc(b'a', b'v', b'i', b'f');
pub const BRAND_avis: VlcFourcc = mp4_fourcc(b'a', b'v', b'i', b's');

// ============================================================================
// Box / Atom FourCCs (`ATOM_*`)
// ============================================================================

pub const ATOM_root: VlcFourcc = mp4_fourcc(b'r', b'o', b'o', b't');
pub const ATOM_uuid: VlcFourcc = mp4_fourcc(b'u', b'u', b'i', b'd');

pub const ATOM_ftyp: VlcFourcc = mp4_fourcc(b'f', b't', b'y', b'p');
pub const ATOM_moov: VlcFourcc = mp4_fourcc(b'm', b'o', b'o', b'v');
pub const ATOM_foov: VlcFourcc = mp4_fourcc(b'f', b'o', b'o', b'v');
pub const ATOM_cmov: VlcFourcc = mp4_fourcc(b'c', b'm', b'o', b'v');
pub const ATOM_dcom: VlcFourcc = mp4_fourcc(b'd', b'c', b'o', b'm');
pub const ATOM_cmvd: VlcFourcc = mp4_fourcc(b'c', b'm', b'v', b'd');

pub const ATOM_styp: VlcFourcc = mp4_fourcc(b's', b't', b'y', b'p');
pub const ATOM_moof: VlcFourcc = mp4_fourcc(b'm', b'o', b'o', b'f');
pub const ATOM_mdat: VlcFourcc = mp4_fourcc(b'm', b'd', b'a', b't');
pub const ATOM_skip: VlcFourcc = mp4_fourcc(b's', b'k', b'i', b'p');
pub const ATOM_free: VlcFourcc = mp4_fourcc(b'f', b'r', b'e', b'e');
pub const ATOM_udta: VlcFourcc = mp4_fourcc(b'u', b'd', b't', b'a');
pub const ATOM_wide: VlcFourcc = mp4_fourcc(b'w', b'i', b'd', b'e');
pub const ATOM_binm: VlcFourcc = mp4_fourcc(0x82, 0x82, 0x7f, 0x7d);

pub const ATOM_pnot: VlcFourcc = mp4_fourcc(b'p', b'n', b'o', b't');
pub const ATOM_pict: VlcFourcc = mp4_fourcc(b'p', b'i', b'c', b't');
pub const ATOM_PICT: VlcFourcc = mp4_fourcc(b'P', b'I', b'C', b'T');
pub const ATOM_data: VlcFourcc = mp4_fourcc(b'd', b'a', b't', b'a');

pub const ATOM_trak: VlcFourcc = mp4_fourcc(b't', b'r', b'a', b'k');
pub const ATOM_mvhd: VlcFourcc = mp4_fourcc(b'm', b'v', b'h', b'd');
pub const ATOM_tkhd: VlcFourcc = mp4_fourcc(b't', b'k', b'h', b'd');
pub const ATOM_tref: VlcFourcc = mp4_fourcc(b't', b'r', b'e', b'f');
pub const ATOM_load: VlcFourcc = mp4_fourcc(b'l', b'o', b'a', b'd');
pub const ATOM_mdia: VlcFourcc = mp4_fourcc(b'm', b'd', b'i', b'a');
pub const ATOM_mdhd: VlcFourcc = mp4_fourcc(b'm', b'd', b'h', b'd');
pub const ATOM_hdlr: VlcFourcc = mp4_fourcc(b'h', b'd', b'l', b'r');
pub const ATOM_minf: VlcFourcc = mp4_fourcc(b'm', b'i', b'n', b'f');
pub const ATOM_vmhd: VlcFourcc = mp4_fourcc(b'v', b'm', b'h', b'd');
pub const ATOM_smhd: VlcFourcc = mp4_fourcc(b's', b'm', b'h', b'd');
pub const ATOM_hmhd: VlcFourcc = mp4_fourcc(b'h', b'm', b'h', b'd');
pub const ATOM_dinf: VlcFourcc = mp4_fourcc(b'd', b'i', b'n', b'f');
pub const ATOM_url: VlcFourcc = mp4_fourcc(b'u', b'r', b'l', b' ');
pub const ATOM_urn: VlcFourcc = mp4_fourcc(b'u', b'r', b'n', b' ');
pub const ATOM_dref: VlcFourcc = mp4_fourcc(b'd', b'r', b'e', b'f');
pub const ATOM_stbl: VlcFourcc = mp4_fourcc(b's', b't', b'b', b'l');
pub const ATOM_stts: VlcFourcc = mp4_fourcc(b's', b't', b't', b's');
pub const ATOM_ctts: VlcFourcc = mp4_fourcc(b'c', b't', b't', b's');
pub const ATOM_cslg: VlcFourcc = mp4_fourcc(b'c', b's', b'l', b'g');
pub const ATOM_stsd: VlcFourcc = mp4_fourcc(b's', b't', b's', b'd');
pub const ATOM_stsz: VlcFourcc = mp4_fourcc(b's', b't', b's', b'z');
pub const ATOM_stz2: VlcFourcc = mp4_fourcc(b's', b't', b'z', b'2');
pub const ATOM_stsc: VlcFourcc = mp4_fourcc(b's', b't', b's', b'c');
pub const ATOM_stco: VlcFourcc = mp4_fourcc(b's', b't', b'c', b'o');
pub const ATOM_co64: VlcFourcc = mp4_fourcc(b'c', b'o', b'6', b'4');
pub const ATOM_sbgp: VlcFourcc = mp4_fourcc(b's', b'b', b'g', b'p');
pub const ATOM_sgpd: VlcFourcc = mp4_fourcc(b's', b'g', b'p', b'd');
pub const ATOM_stss: VlcFourcc = mp4_fourcc(b's', b't', b's', b's');
pub const ATOM_stsh: VlcFourcc = mp4_fourcc(b's', b't', b's', b'h');
pub const ATOM_stdp: VlcFourcc = mp4_fourcc(b's', b't', b'd', b'p');
pub const ATOM_edts: VlcFourcc = mp4_fourcc(b'e', b'd', b't', b's');
pub const ATOM_elst: VlcFourcc = mp4_fourcc(b'e', b'l', b's', b't');
pub const ATOM_mvex: VlcFourcc = mp4_fourcc(b'm', b'v', b'e', b'x');
pub const ATOM_sdtp: VlcFourcc = mp4_fourcc(b's', b'd', b't', b'p');
pub const ATOM_trex: VlcFourcc = mp4_fourcc(b't', b'r', b'e', b'x');
pub const ATOM_mehd: VlcFourcc = mp4_fourcc(b'm', b'e', b'h', b'd');
pub const ATOM_mfhd: VlcFourcc = mp4_fourcc(b'm', b'f', b'h', b'd');
pub const ATOM_traf: VlcFourcc = mp4_fourcc(b't', b'r', b'a', b'f');
pub const ATOM_sidx: VlcFourcc = mp4_fourcc(b's', b'i', b'd', b'x');
pub const ATOM_tfhd: VlcFourcc = mp4_fourcc(b't', b'f', b'h', b'd');
pub const ATOM_tfdt: VlcFourcc = mp4_fourcc(b't', b'f', b'd', b't');
pub const ATOM_trun: VlcFourcc = mp4_fourcc(b't', b'r', b'u', b'n');
pub const ATOM_cprt: VlcFourcc = mp4_fourcc(b'c', b'p', b'r', b't');
pub const ATOM_iods: VlcFourcc = mp4_fourcc(b'i', b'o', b'd', b's');
pub const ATOM_pasp: VlcFourcc = mp4_fourcc(b'p', b'a', b's', b'p');
pub const ATOM_clap: VlcFourcc = mp4_fourcc(b'c', b'l', b'a', b'p');
pub const ATOM_mfra: VlcFourcc = mp4_fourcc(b'm', b'f', b'r', b'a');
pub const ATOM_mfro: VlcFourcc = mp4_fourcc(b'm', b'f', b'r', b'o');
pub const ATOM_tfra: VlcFourcc = mp4_fourcc(b't', b'f', b'r', b'a');
pub const ATOM_keys: VlcFourcc = mp4_fourcc(b'k', b'e', b'y', b's');

pub const ATOM_st3d: VlcFourcc = mp4_fourcc(b's', b't', b'3', b'd');
pub const ATOM_sv3d: VlcFourcc = mp4_fourcc(b's', b'v', b'3', b'd');
pub const ATOM_proj: VlcFourcc = mp4_fourcc(b'p', b'r', b'o', b'j');
pub const ATOM_prhd: VlcFourcc = mp4_fourcc(b'p', b'r', b'h', b'd');
pub const ATOM_cbmp: VlcFourcc = mp4_fourcc(b'c', b'b', b'm', b'p');
pub const ATOM_equi: VlcFourcc = mp4_fourcc(b'e', b'q', b'u', b'i');

pub const ATOM_nmhd: VlcFourcc = mp4_fourcc(b'n', b'm', b'h', b'd');
pub const ATOM_mp2v: VlcFourcc = mp4_fourcc(b'm', b'p', b'2', b'v');
pub const ATOM_mp4v: VlcFourcc = mp4_fourcc(b'm', b'p', b'4', b'v');
pub const ATOM_mp4a: VlcFourcc = mp4_fourcc(b'm', b'p', b'4', b'a');
pub const ATOM_mp4s: VlcFourcc = mp4_fourcc(b'm', b'p', b'4', b's');
pub const ATOM_vide: VlcFourcc = mp4_fourcc(b'v', b'i', b'd', b'e');
pub const ATOM_soun: VlcFourcc = mp4_fourcc(b's', b'o', b'u', b'n');
pub const ATOM_hint: VlcFourcc = mp4_fourcc(b'h', b'i', b'n', b't');
pub const ATOM_hdv2: VlcFourcc = mp4_fourcc(b'h', b'd', b'v', b'2');
pub const ATOM_rrtp: VlcFourcc = mp4_fourcc(b'r', b'r', b't', b'p');

pub const ATOM_hnti: VlcFourcc = mp4_fourcc(b'h', b'n', b't', b'i');
pub const ATOM_rtp: VlcFourcc = mp4_fourcc(b'r', b't', b'p', b' ');
pub const ATOM_btrt: VlcFourcc = mp4_fourcc(b'b', b't', b'r', b't');
pub const ATOM_sdp: VlcFourcc = mp4_fourcc(b's', b'd', b'p', b' ');

pub const ATOM_tims: VlcFourcc = mp4_fourcc(b't', b'i', b'm', b's');
pub const ATOM_tsro: VlcFourcc = mp4_fourcc(b't', b's', b'r', b'o');
pub const ATOM_tssy: VlcFourcc = mp4_fourcc(b't', b's', b's', b'y');

pub const ATOM_esds: VlcFourcc = mp4_fourcc(b'e', b's', b'd', b's');

pub const ATOM_lpcm: VlcFourcc = mp4_fourcc(b'l', b'p', b'c', b'm');
pub const ATOM__mp3: VlcFourcc = mp4_fourcc(b'.', b'm', b'p', b'3');
pub const ATOM_ms02: VlcFourcc = mp4_fourcc(b'm', b's', 0x00, 0x02);
pub const ATOM_ms11: VlcFourcc = mp4_fourcc(b'm', b's', 0x00, 0x11);
pub const ATOM_ms55: VlcFourcc = mp4_fourcc(b'm', b's', 0x00, 0x55);
pub const ATOM_twos: VlcFourcc = mp4_fourcc(b't', b'w', b'o', b's');
pub const ATOM_sowt: VlcFourcc = mp4_fourcc(b's', b'o', b'w', b't');
pub const ATOM_QDMC: VlcFourcc = mp4_fourcc(b'Q', b'D', b'M', b'C');
pub const ATOM_QDM2: VlcFourcc = mp4_fourcc(b'Q', b'D', b'M', b'2');
pub const ATOM_XiFL: VlcFourcc = mp4_fourcc(b'X', b'i', b'F', b'L');
pub const ATOM_XiVs: VlcFourcc = mp4_fourcc(b'X', b'i', b'V', b's');
pub const ATOM_ima4: VlcFourcc = mp4_fourcc(b'i', b'm', b'a', b'4');
pub const ATOM_IMA4: VlcFourcc = mp4_fourcc(b'I', b'M', b'A', b'4');
pub const ATOM_dvi: VlcFourcc = mp4_fourcc(b'd', b'v', b'i', b' ');
pub const ATOM_MAC3: VlcFourcc = mp4_fourcc(b'M', b'A', b'C', b'3');
pub const ATOM_MAC6: VlcFourcc = mp4_fourcc(b'M', b'A', b'C', b'6');
pub const ATOM_alaw: VlcFourcc = mp4_fourcc(b'a', b'l', b'a', b'w');
pub const ATOM_ulaw: VlcFourcc = mp4_fourcc(b'u', b'l', b'a', b'w');
pub const ATOM_Qclp: VlcFourcc = mp4_fourcc(b'Q', b'c', b'l', b'p');
pub const ATOM_samr: VlcFourcc = mp4_fourcc(b's', b'a', b'm', b'r');
pub const ATOM_sawb: VlcFourcc = mp4_fourcc(b's', b'a', b'w', b'b');
pub const ATOM_OggS: VlcFourcc = mp4_fourcc(b'O', b'g', b'g', b'S');
pub const ATOM_agsm: VlcFourcc = mp4_fourcc(b'a', b'g', b's', b'm');
pub const ATOM_alac: VlcFourcc = mp4_fourcc(b'a', b'l', b'a', b'c');
pub const ATOM_AC3: VlcFourcc = mp4_fourcc(b'A', b'C', b'-', b'3');
pub const ATOM_ac3: VlcFourcc = mp4_fourcc(b'a', b'c', b'-', b'3');
pub const ATOM_eac3: VlcFourcc = mp4_fourcc(b'e', b'c', b'-', b'3');
pub const ATOM_dac3: VlcFourcc = mp4_fourcc(b'd', b'a', b'c', b'3');
pub const ATOM_dec3: VlcFourcc = mp4_fourcc(b'd', b'e', b'c', b'3');
pub const ATOM_ddts: VlcFourcc = mp4_fourcc(b'd', b'd', b't', b's');
pub const ATOM_dtsc: VlcFourcc = mp4_fourcc(b'd', b't', b's', b'c');
pub const ATOM_dtsh: VlcFourcc = mp4_fourcc(b'd', b't', b's', b'h');
pub const ATOM_dtsl: VlcFourcc = mp4_fourcc(b'd', b't', b's', b'l');
pub const ATOM_dtse: VlcFourcc = mp4_fourcc(b'd', b't', b's', b'e');
pub const ATOM_dtsm: VlcFourcc = mp4_fourcc(b'd', b't', b's', b'-');
pub const ATOM_dtsp: VlcFourcc = mp4_fourcc(b'd', b't', b's', b'+');
pub const ATOM_vc1: VlcFourcc = mp4_fourcc(b'v', b'c', b'-', b'1');
pub const ATOM_dvc1: VlcFourcc = mp4_fourcc(b'd', b'v', b'c', b'1');
pub const ATOM_WMA2: VlcFourcc = mp4_fourcc(b'W', b'M', b'A', b'2');
pub const ATOM_wma: VlcFourcc = mp4_fourcc(b'w', b'm', b'a', b' ');
pub const ATOM_enda: VlcFourcc = mp4_fourcc(b'e', b'n', b'd', b'a');
pub const ATOM_gnre: VlcFourcc = mp4_fourcc(b'g', b'n', b'r', b'e');
pub const ATOM_trkn: VlcFourcc = mp4_fourcc(b't', b'r', b'k', b'n');
pub const ATOM_chan: VlcFourcc = mp4_fourcc(b'c', b'h', b'a', b'n');
pub const ATOM_srat: VlcFourcc = mp4_fourcc(b's', b'r', b'a', b't');
pub const ATOM_in24: VlcFourcc = mp4_fourcc(b'i', b'n', b'2', b'4');
pub const ATOM_in32: VlcFourcc = mp4_fourcc(b'i', b'n', b'3', b'2');
pub const ATOM_fl32: VlcFourcc = mp4_fourcc(b'f', b'l', b'3', b'2');
pub const ATOM_fl64: VlcFourcc = mp4_fourcc(b'f', b'l', b'6', b'4');
pub const ATOM_Opus: VlcFourcc = mp4_fourcc(b'O', b'p', b'u', b's');
pub const ATOM_fLaC: VlcFourcc = mp4_fourcc(b'f', b'L', b'a', b'C');
pub const ATOM_dfLa: VlcFourcc = mp4_fourcc(b'd', b'f', b'L', b'a');

// ISO-IEC 23003-5
pub const ATOM_fpcm: VlcFourcc = mp4_fourcc(b'f', b'p', b'c', b'm');
pub const ATOM_ipcm: VlcFourcc = mp4_fourcc(b'i', b'p', b'c', b'm');
pub const ATOM_pcmC: VlcFourcc = mp4_fourcc(b'p', b'c', b'm', b'C');

// XiphQT
pub const ATOM_fCtS: VlcFourcc = mp4_fourcc(b'f', b'C', b't', b'S');
pub const ATOM_vCtH: VlcFourcc = mp4_fourcc(b'v', b'C', b't', b'H');
pub const ATOM_vCtC: VlcFourcc = mp4_fourcc(b'v', b'C', b't', b'C');
pub const ATOM_vCtd: VlcFourcc = mp4_fourcc(b'v', b'C', b't', b'#');

pub const ATOM_zlib: VlcFourcc = mp4_fourcc(b'z', b'l', b'i', b'b');
pub const ATOM_SVQ1: VlcFourcc = mp4_fourcc(b'S', b'V', b'Q', b'1');
pub const ATOM_SVQ3: VlcFourcc = mp4_fourcc(b'S', b'V', b'Q', b'3');
pub const ATOM_ZyGo: VlcFourcc = mp4_fourcc(b'Z', b'y', b'G', b'o');
pub const ATOM_3IV1: VlcFourcc = mp4_fourcc(b'3', b'I', b'V', b'1');
pub const ATOM_3iv1: VlcFourcc = mp4_fourcc(b'3', b'i', b'v', b'1');
pub const ATOM_3IV2: VlcFourcc = mp4_fourcc(b'3', b'I', b'V', b'2');
pub const ATOM_3iv2: VlcFourcc = mp4_fourcc(b'3', b'i', b'v', b'2');
pub const ATOM_3IVD: VlcFourcc = mp4_fourcc(b'3', b'I', b'V', b'D');
pub const ATOM_3ivd: VlcFourcc = mp4_fourcc(b'3', b'i', b'v', b'd');
pub const ATOM_3VID: VlcFourcc = mp4_fourcc(b'3', b'V', b'I', b'D');
pub const ATOM_3vid: VlcFourcc = mp4_fourcc(b'3', b'v', b'i', b'd');
pub const ATOM_FFV1: VlcFourcc = mp4_fourcc(b'F', b'F', b'V', b'1');
pub const ATOM_h263: VlcFourcc = mp4_fourcc(b'h', b'2', b'6', b'3');
pub const ATOM_s263: VlcFourcc = mp4_fourcc(b's', b'2', b'6', b'3');
pub const ATOM_DIVX: VlcFourcc = mp4_fourcc(b'D', b'I', b'V', b'X');
pub const ATOM_XVID: VlcFourcc = mp4_fourcc(b'X', b'V', b'I', b'D');
pub const ATOM_cvid: VlcFourcc = mp4_fourcc(b'c', b'v', b'i', b'd');
pub const ATOM_mjpa: VlcFourcc = mp4_fourcc(b'm', b'j', b'p', b'a');
pub const ATOM_mjpb: VlcFourcc = mp4_fourcc(b'm', b'j', b'q', b't');
pub const ATOM_mjqt: VlcFourcc = mp4_fourcc(b'm', b'j', b'h', b't');
pub const ATOM_mjht: VlcFourcc = mp4_fourcc(b'm', b'j', b'p', b'b');
pub const ATOM_VP31: VlcFourcc = mp4_fourcc(b'V', b'P', b'3', b'1');
pub const ATOM_vp31: VlcFourcc = mp4_fourcc(b'v', b'p', b'3', b'1');
pub const ATOM_h264: VlcFourcc = mp4_fourcc(b'h', b'2', b'6', b'4');
pub const ATOM_H264: VlcFourcc = mp4_fourcc(b'H', b'2', b'6', b'4');
pub const ATOM_qdrw: VlcFourcc = mp4_fourcc(b'q', b'd', b'r', b'w');
pub const ATOM_vp08: VlcFourcc = mp4_fourcc(b'v', b'p', b'0', b'8');
pub const ATOM_vp09: VlcFourcc = mp4_fourcc(b'v', b'p', b'0', b'9');
pub const ATOM_vp10: VlcFourcc = mp4_fourcc(b'v', b'p', b'1', b'0');
pub const ATOM_WMV3: VlcFourcc = mp4_fourcc(b'W', b'M', b'V', b'3');
pub const ATOM_WVC1: VlcFourcc = mp4_fourcc(b'W', b'V', b'C', b'1');

pub const ATOM_av01: VlcFourcc = mp4_fourcc(b'a', b'v', b'0', b'1');
pub const ATOM_avc1: VlcFourcc = mp4_fourcc(b'a', b'v', b'c', b'1');
pub const ATOM_avc3: VlcFourcc = mp4_fourcc(b'a', b'v', b'c', b'3');
pub const ATOM_av1C: VlcFourcc = mp4_fourcc(b'a', b'v', b'1', b'C');
pub const ATOM_avcC: VlcFourcc = mp4_fourcc(b'a', b'v', b'c', b'C');
pub const ATOM_vpcC: VlcFourcc = mp4_fourcc(b'v', b'p', b'c', b'C');
pub const ATOM_vvc1: VlcFourcc = mp4_fourcc(b'v', b'v', b'c', b'1');
pub const ATOM_vvcC: VlcFourcc = mp4_fourcc(b'v', b'v', b'c', b'C');
pub const ATOM_apv1: VlcFourcc = mp4_fourcc(b'a', b'p', b'v', b'1');
pub const ATOM_apvC: VlcFourcc = mp4_fourcc(b'a', b'p', b'v', b'C');
pub const ATOM_m4ds: VlcFourcc = mp4_fourcc(b'm', b'4', b'd', b's');

pub const ATOM_fiel: VlcFourcc = mp4_fourcc(b'f', b'i', b'e', b'l');
pub const ATOM_glbl: VlcFourcc = mp4_fourcc(b'g', b'l', b'b', b'l');
pub const ATOM_hvcC: VlcFourcc = mp4_fourcc(b'h', b'v', b'c', b'C');
pub const ATOM_jpeC: VlcFourcc = mp4_fourcc(b'j', b'p', b'e', b'C');

pub const ATOM_dvc: VlcFourcc = mp4_fourcc(b'd', b'v', b'c', b' ');
pub const ATOM_dvp: VlcFourcc = mp4_fourcc(b'd', b'v', b'p', b' ');
pub const ATOM_dv5n: VlcFourcc = mp4_fourcc(b'd', b'v', b'5', b'n');
pub const ATOM_dv5p: VlcFourcc = mp4_fourcc(b'd', b'v', b'5', b'p');
pub const ATOM_raw: VlcFourcc = mp4_fourcc(b'r', b'a', b'w', b' ');
pub const ATOM_dOps: VlcFourcc = mp4_fourcc(b'd', b'O', b'p', b's');
pub const ATOM_wfex: VlcFourcc = mp4_fourcc(b'w', b'f', b'e', b'x');

pub const ATOM_jpeg: VlcFourcc = mp4_fourcc(b'j', b'p', b'e', b'g');

pub const ATOM_yv12: VlcFourcc = mp4_fourcc(b'y', b'v', b'1', b'2');
pub const ATOM_yuv2: VlcFourcc = mp4_fourcc(b'y', b'u', b'v', b'2');

pub const ATOM_rmra: VlcFourcc = mp4_fourcc(b'r', b'm', b'r', b'a');
pub const ATOM_rmda: VlcFourcc = mp4_fourcc(b'r', b'm', b'd', b'a');
pub const ATOM_rdrf: VlcFourcc = mp4_fourcc(b'r', b'd', b'r', b'f');
pub const ATOM_rmdr: VlcFourcc = mp4_fourcc(b'r', b'm', b'd', b'r');
pub const ATOM_rmvc: VlcFourcc = mp4_fourcc(b'r', b'm', b'v', b'c');
pub const ATOM_rmcd: VlcFourcc = mp4_fourcc(b'r', b'm', b'c', b'd');
pub const ATOM_rmqu: VlcFourcc = mp4_fourcc(b'r', b'm', b'q', b'u');
pub const ATOM_alis: VlcFourcc = mp4_fourcc(b'a', b'l', b'i', b's');

pub const ATOM_gmhd: VlcFourcc = mp4_fourcc(b'g', b'm', b'h', b'd');
pub const ATOM_wave: VlcFourcc = mp4_fourcc(b'w', b'a', b'v', b'e');
pub const ATOM_strf: VlcFourcc = mp4_fourcc(b's', b't', b'r', b'f');

pub const ATOM_drms: VlcFourcc = mp4_fourcc(b'd', b'r', b'm', b's');
pub const ATOM_sinf: VlcFourcc = mp4_fourcc(b's', b'i', b'n', b'f');
pub const ATOM_schi: VlcFourcc = mp4_fourcc(b's', b'c', b'h', b'i');
pub const ATOM_user: VlcFourcc = mp4_fourcc(b'u', b's', b'e', b'r');
pub const ATOM_key: VlcFourcc = mp4_fourcc(b'k', b'e', b'y', b' ');
pub const ATOM_iviv: VlcFourcc = mp4_fourcc(b'i', b'v', b'i', b'v');
pub const ATOM_mean: VlcFourcc = mp4_fourcc(b'm', b'e', b'a', b'n');
pub const ATOM_name: VlcFourcc = mp4_fourcc(b'n', b'a', b'm', b'e');
pub const ATOM_priv: VlcFourcc = mp4_fourcc(b'p', b'r', b'i', b'v');
pub const ATOM_drmi: VlcFourcc = mp4_fourcc(b'd', b'r', b'm', b'i');
pub const ATOM_frma: VlcFourcc = mp4_fourcc(b'f', b'r', b'm', b'a');
pub const ATOM_skcr: VlcFourcc = mp4_fourcc(b's', b'k', b'c', b'r');
pub const ATOM_ASF: VlcFourcc = mp4_fourcc(b'A', b'S', b'F', b' ');

pub const ATOM_text: VlcFourcc = mp4_fourcc(b't', b'e', b'x', b't');
pub const ATOM_tx3g: VlcFourcc = mp4_fourcc(b't', b'x', b'3', b'g');
pub const ATOM_subp: VlcFourcc = mp4_fourcc(b's', b'u', b'b', b'p');
pub const ATOM_subt: VlcFourcc = mp4_fourcc(b's', b'u', b'b', b't');
pub const ATOM_sbtl: VlcFourcc = mp4_fourcc(b's', b'b', b't', b'l');
pub const ATOM_clcp: VlcFourcc = mp4_fourcc(b'c', b'l', b'c', b'p');
pub const ATOM_c608: VlcFourcc = mp4_fourcc(b'c', b'6', b'0', b'8');
pub const ATOM_c708: VlcFourcc = mp4_fourcc(b'c', b'7', b'0', b'8');
pub const ATOM_wvtt: VlcFourcc = mp4_fourcc(b'w', b'v', b't', b't');

// In sample for WebVTT
pub const ATOM_vttc: VlcFourcc = mp4_fourcc(b'v', b't', b't', b'c');
pub const ATOM_payl: VlcFourcc = mp4_fourcc(b'p', b'a', b'y', b'l');

pub const ATOM_0xa9nam: VlcFourcc = mp4_fourcc(0xa9, b'n', b'a', b'm');
pub const ATOM_0xa9aut: VlcFourcc = mp4_fourcc(0xa9, b'a', b'u', b't');
pub const ATOM_0xa9cpy: VlcFourcc = mp4_fourcc(0xa9, b'c', b'p', b'y');
pub const ATOM_0xa9inf: VlcFourcc = mp4_fourcc(0xa9, b'i', b'n', b'f');
pub const ATOM_0xa9isr: VlcFourcc = mp4_fourcc(0xa9, b'i', b's', b'r');
pub const ATOM_0xa9lab: VlcFourcc = mp4_fourcc(0xa9, b'l', b'a', b'b');
pub const ATOM_0xa9lal: VlcFourcc = mp4_fourcc(0xa9, b'l', b'a', b'l');
pub const ATOM_0xa9ART: VlcFourcc = mp4_fourcc(0xa9, b'A', b'R', b'T');
pub const ATOM_0xa9des: VlcFourcc = mp4_fourcc(0xa9, b'd', b'e', b's');
pub const ATOM_0xa9dir: VlcFourcc = mp4_fourcc(0xa9, b'd', b'i', b'r');
pub const ATOM_0xa9cmt: VlcFourcc = mp4_fourcc(0xa9, b'c', b'm', b't');
pub const ATOM_0xa9req: VlcFourcc = mp4_fourcc(0xa9, b'r', b'e', b'q');
pub const ATOM_0xa9day: VlcFourcc = mp4_fourcc(0xa9, b'd', b'a', b'y');
pub const ATOM_0xa9fmt: VlcFourcc = mp4_fourcc(0xa9, b'f', b'm', b't');
pub const ATOM_0xa9prd: VlcFourcc = mp4_fourcc(0xa9, b'p', b'r', b'd');
pub const ATOM_0xa9prf: VlcFourcc = mp4_fourcc(0xa9, b'p', b'r', b'f');
pub const ATOM_0xa9src: VlcFourcc = mp4_fourcc(0xa9, b's', b'r', b'c');
pub const ATOM_0xa9alb: VlcFourcc = mp4_fourcc(0xa9, b'a', b'l', b'b');
pub const ATOM_0xa9dis: VlcFourcc = mp4_fourcc(0xa9, b'd', b'i', b's');
pub const ATOM_0xa9enc: VlcFourcc = mp4_fourcc(0xa9, b'e', b'n', b'c');
pub const ATOM_0xa9trk: VlcFourcc = mp4_fourcc(0xa9, b't', b'r', b'k');
pub const ATOM_0xa9url: VlcFourcc = mp4_fourcc(0xa9, b'u', b'r', b'l');
pub const ATOM_0xa9dsa: VlcFourcc = mp4_fourcc(0xa9, b'd', b's', b'a');
pub const ATOM_0xa9hst: VlcFourcc = mp4_fourcc(0xa9, b'h', b's', b't');
pub const ATOM_0xa9ope: VlcFourcc = mp4_fourcc(0xa9, b'o', b'p', b'e');
pub const ATOM_0xa9wrt: VlcFourcc = mp4_fourcc(0xa9, b'w', b'r', b't');
pub const ATOM_0xa9com: VlcFourcc = mp4_fourcc(0xa9, b'c', b'o', b'm');
pub const ATOM_0xa9gen: VlcFourcc = mp4_fourcc(0xa9, b'g', b'e', b'n');
pub const ATOM_0xa9too: VlcFourcc = mp4_fourcc(0xa9, b't', b'o', b'o');
pub const ATOM_0xa9wrn: VlcFourcc = mp4_fourcc(0xa9, b'w', b'r', b'n');
pub const ATOM_0xa9swr: VlcFourcc = mp4_fourcc(0xa9, b's', b'w', b'r');
pub const ATOM_0xa9mak: VlcFourcc = mp4_fourcc(0xa9, b'm', b'a', b'k');
pub const ATOM_0xa9mal: VlcFourcc = mp4_fourcc(0xa9, b'm', b'a', b'l');
pub const ATOM_0xa9mod: VlcFourcc = mp4_fourcc(0xa9, b'm', b'o', b'd');
pub const ATOM_0xa9PRD: VlcFourcc = mp4_fourcc(0xa9, b'P', b'R', b'D');
pub const ATOM_0xa9grp: VlcFourcc = mp4_fourcc(0xa9, b'g', b'r', b'p');
pub const ATOM_0xa9lyr: VlcFourcc = mp4_fourcc(0xa9, b'l', b'y', b'r');
pub const ATOM_0xa9st3: VlcFourcc = mp4_fourcc(0xa9, b's', b't', b'3');
pub const ATOM_0xa9ard: VlcFourcc = mp4_fourcc(0xa9, b'a', b'r', b'd');
pub const ATOM_0xa9arg: VlcFourcc = mp4_fourcc(0xa9, b'a', b'r', b'g');
pub const ATOM_0xa9cak: VlcFourcc = mp4_fourcc(0xa9, b'c', b'a', b'k');
pub const ATOM_0xa9con: VlcFourcc = mp4_fourcc(0xa9, b'c', b'o', b'n');
pub const ATOM_0xa9lnt: VlcFourcc = mp4_fourcc(0xa9, b'l', b'n', b't');
pub const ATOM_0xa9phg: VlcFourcc = mp4_fourcc(0xa9, b'p', b'h', b'g');
pub const ATOM_0xa9pub: VlcFourcc = mp4_fourcc(0xa9, b'p', b'u', b'b');
pub const ATOM_0xa9sne: VlcFourcc = mp4_fourcc(0xa9, b's', b'n', b'e');
pub const ATOM_0xa9snm: VlcFourcc = mp4_fourcc(0xa9, b's', b'n', b'm');
pub const ATOM_0xa9sol: VlcFourcc = mp4_fourcc(0xa9, b's', b'o', b'l');
pub const ATOM_0xa9thx: VlcFourcc = mp4_fourcc(0xa9, b't', b'h', b'x');
pub const ATOM_0xa9xpd: VlcFourcc = mp4_fourcc(0xa9, b'x', b'p', b'd');
pub const ATOM_0xa9xyz: VlcFourcc = mp4_fourcc(0xa9, b'x', b'y', b'z');

pub const ATOM_aART: VlcFourcc = mp4_fourcc(b'a', b'A', b'R', b'T');
pub const ATOM_chpl: VlcFourcc = mp4_fourcc(b'c', b'h', b'p', b'l');
pub const ATOM_cpil: VlcFourcc = mp4_fourcc(b'c', b'p', b'i', b'l');
pub const ATOM_HMMT: VlcFourcc = mp4_fourcc(b'H', b'M', b'M', b'T');
pub const ATOM_desc: VlcFourcc = mp4_fourcc(b'd', b'e', b's', b'c');
pub const ATOM_disk: VlcFourcc = mp4_fourcc(b'd', b'i', b's', b'k');
pub const ATOM_ID32: VlcFourcc = mp4_fourcc(b'I', b'D', b'3', b'2');
pub const ATOM_WLOC: VlcFourcc = mp4_fourcc(b'W', b'L', b'O', b'C');
pub const ATOM_ITUN: VlcFourcc = mp4_fourcc(b'-', b'-', b'-', b'-');

pub const ATOM_meta: VlcFourcc = mp4_fourcc(b'm', b'e', b't', b'a');
pub const ATOM_atID: VlcFourcc = mp4_fourcc(b'a', b't', b'I', b'D');
pub const ATOM_ilst: VlcFourcc = mp4_fourcc(b'i', b'l', b's', b't');
pub const ATOM_cnID: VlcFourcc = mp4_fourcc(b'c', b'n', b'I', b'D');
pub const ATOM_covr: VlcFourcc = mp4_fourcc(b'c', b'o', b'v', b'r');
pub const ATOM_flvr: VlcFourcc = mp4_fourcc(b'f', b'l', b'v', b'r');
pub const ATOM_rtng: VlcFourcc = mp4_fourcc(b'r', b't', b'n', b'g');
pub const ATOM_thum: VlcFourcc = mp4_fourcc(b't', b'h', b'u', b'm');
pub const ATOM_tsel: VlcFourcc = mp4_fourcc(b't', b's', b'e', b'l');
pub const ATOM_xid_: VlcFourcc = mp4_fourcc(b'x', b'i', b'd', b' ');
pub const ATOM_gshh: VlcFourcc = mp4_fourcc(b'g', b's', b'h', b'h');
pub const ATOM_gspm: VlcFourcc = mp4_fourcc(b'g', b's', b'p', b'm');
pub const ATOM_gspu: VlcFourcc = mp4_fourcc(b'g', b's', b'p', b'u');
pub const ATOM_gssd: VlcFourcc = mp4_fourcc(b'g', b's', b's', b'd');
pub const ATOM_gsst: VlcFourcc = mp4_fourcc(b'g', b's', b's', b't');
pub const ATOM_gstd: VlcFourcc = mp4_fourcc(b'g', b's', b't', b'd');
pub const ATOM_colr: VlcFourcc = mp4_fourcc(b'c', b'o', b'l', b'r');
pub const ATOM_irot: VlcFourcc = mp4_fourcc(b'i', b'r', b'o', b't');
pub const ATOM_SmDm: VlcFourcc = mp4_fourcc(b'S', b'm', b'D', b'm');
pub const ATOM_CoLL: VlcFourcc = mp4_fourcc(b'C', b'o', b'L', b'L');
pub const ATOM_mdcv: VlcFourcc = mp4_fourcc(b'm', b'd', b'c', b'v');
pub const ATOM_clli: VlcFourcc = mp4_fourcc(b'c', b'l', b'l', b'i');
pub const ATOM_purl: VlcFourcc = mp4_fourcc(b'p', b'u', b'r', b'l');
pub const ATOM_dvcC: VlcFourcc = mp4_fourcc(b'd', b'v', b'c', b'C');
pub const ATOM_dvvC: VlcFourcc = mp4_fourcc(b'd', b'v', b'v', b'C');
pub const ATOM_dvwC: VlcFourcc = mp4_fourcc(b'd', b'v', b'w', b'C');

pub const ATOM_0x40PRM: VlcFourcc = mp4_fourcc(b'@', b'P', b'R', b'M');
pub const ATOM_0x40PRQ: VlcFourcc = mp4_fourcc(b'@', b'P', b'R', b'Q');
pub const ATOM_MCPS: VlcFourcc = mp4_fourcc(b'M', b'C', b'P', b'S');
pub const ATOM_SDLN: VlcFourcc = mp4_fourcc(b'S', b'D', b'L', b'N');
pub const ATOM_vndr: VlcFourcc = mp4_fourcc(b'v', b'n', b'd', b'r');

pub const ATOM_SA3D: VlcFourcc = mp4_fourcc(b'S', b'A', b'3', b'D');

// iso4 meta references
pub const ATOM_idat: VlcFourcc = mp4_fourcc(b'i', b'd', b'a', b't');
pub const ATOM_iloc: VlcFourcc = mp4_fourcc(b'i', b'l', b'o', b'c');
pub const ATOM_iinf: VlcFourcc = mp4_fourcc(b'i', b'i', b'n', b'f');
pub const ATOM_infe: VlcFourcc = mp4_fourcc(b'i', b'n', b'f', b'e');
pub const ATOM_iref: VlcFourcc = mp4_fourcc(b'i', b'r', b'e', b'f');
pub const ATOM_pitm: VlcFourcc = mp4_fourcc(b'p', b'i', b't', b'm');
// HEIF specific meta
pub const ATOM_iprp: VlcFourcc = mp4_fourcc(b'i', b'p', b'r', b'p');
pub const ATOM_ipco: VlcFourcc = mp4_fourcc(b'i', b'p', b'c', b'o');
pub const ATOM_ispe: VlcFourcc = mp4_fourcc(b'i', b's', b'p', b'e');
pub const ATOM_ipma: VlcFourcc = mp4_fourcc(b'i', b'p', b'm', b'a');

// Handlers & sample groups
pub const HANDLER_mdta: VlcFourcc = mp4_fourcc(b'm', b'd', b't', b'a');
pub const HANDLER_mdir: VlcFourcc = mp4_fourcc(b'm', b'd', b'i', b'r');
pub const HANDLER_ID32: VlcFourcc = ATOM_ID32;

pub const SAMPLEGROUP_rap: VlcFourcc = mp4_fourcc(b'r', b'a', b'p', b' ');
pub const SAMPLEGROUP_roll: VlcFourcc = mp4_fourcc(b'r', b'o', b'l', b'l');

// tref reference type boxes (ATOM_hint already defined above)
pub const ATOM_chap: VlcFourcc = mp4_fourcc(b'c', b'h', b'a', b'p');
pub const ATOM_dpnd: VlcFourcc = mp4_fourcc(b'd', b'p', b'n', b'd');
pub const ATOM_ipir: VlcFourcc = mp4_fourcc(b'i', b'p', b'i', b'r');
pub const ATOM_mpod: VlcFourcc = mp4_fourcc(b'm', b'p', b'o', b'd');
pub const ATOM_cdsc: VlcFourcc = mp4_fourcc(b'c', b'd', b's', b'c');

// mpeg or mpeg PS m1v, m1s
pub const HANDLER_m1v: VlcFourcc = mp4_fourcc(b'm', b'1', b'v', b' ');
pub const HANDLER_m1s: VlcFourcc = mp4_fourcc(b'm', b'1', b's', b' ');
pub const HANDLER_mpeg: VlcFourcc = mp4_fourcc(b'M', b'P', b'E', b'G');

// HEIF Specific
pub const HANDLER_pict: VlcFourcc = mp4_fourcc(b'p', b'i', b'c', b't');

// ============================================================================
// Flags & Constants
// ============================================================================

pub const MP4_TRACK_ENABLED: u32 = 0x000001;
pub const MP4_TRACK_IN_MOVIE: u32 = 0x000002;
pub const MP4_TRACK_IN_PREVIEW: u32 = 0x000004;

pub const MP4_TEXT_DISPLAY_FLAG_DONT_DISPLAY: u32 = 1 << 0;
pub const MP4_TEXT_DISPLAY_FLAG_AUTO_SCALE: u32 = 1 << 1;
pub const MP4_TEXT_DISPLAY_FLAG_CLIP_TO_TEXT_BOX: u32 = 1 << 2;
pub const MP4_TEXT_DISPLAY_FLAG_USE_MOVIE_BG_COLOR: u32 = 1 << 3;
pub const MP4_TEXT_DISPLAY_FLAG_SHRINK_TEXT_BOX_TO_FIT: u32 = 1 << 4;
pub const MP4_TEXT_DISPLAY_FLAG_SCROLL_IN: u32 = 1 << 5;
pub const MP4_TEXT_DISPLAY_FLAG_SCROLL_OUT: u32 = 1 << 6;
pub const MP4_TEXT_DISPLAY_FLAG_HORIZONTAL_SCROLL: u32 = 1 << 7;
pub const MP4_TEXT_DISPLAY_FLAG_REVERSE_SCROLL: u32 = 1 << 8;
pub const MP4_TEXT_DISPLAY_FLAG_CONTINUOUS_SCROLL: u32 = 1 << 9;
pub const MP4_TEXT_DISPLAY_FLAG_FLOW_HORIZONTAL: u32 = 1 << 10;
pub const MP4_TEXT_DISPLAY_FLAG_CONTINUOUS_KARAOKE: u32 = 1 << 11;
pub const MP4_TEXT_DISPLAY_FLAG_DROP_SHADOW: u32 = 1 << 12;
pub const MP4_TEXT_DISPLAY_FLAG_ANTI_ALIAS: u32 = 1 << 13;
pub const MP4_TEXT_DISPLAY_FLAG_KEYED_TEXT: u32 = 1 << 14;
pub const MP4_TEXT_DISPLAY_FLAG_INVERSE_HILITE: u32 = 1 << 15;
pub const MP4_TEXT_DISPLAY_FLAG_COLOR_HILITE: u32 = 1 << 16;
pub const MP4_TEXT_DISPLAY_FLAG_WRITE_VERTICALLY: u32 = 1 << 17;

pub const MP4_TFHD_BASE_DATA_OFFSET: u32 = 1 << 0;
pub const MP4_TFHD_SAMPLE_DESC_INDEX: u32 = 1 << 1;
pub const MP4_TFHD_DFLT_SAMPLE_DURATION: u32 = 1 << 3;
pub const MP4_TFHD_DFLT_SAMPLE_SIZE: u32 = 1 << 4;
pub const MP4_TFHD_DFLT_SAMPLE_FLAGS: u32 = 1 << 5;
pub const MP4_TFHD_DURATION_IS_EMPTY: u32 = 1 << 16;
pub const MP4_TFHD_DEFAULT_BASE_IS_MOOF: u32 = 1 << 17;

pub const MP4_TRUN_DATA_OFFSET: u32 = 1 << 0;
pub const MP4_TRUN_FIRST_FLAGS: u32 = 1 << 2;
pub const MP4_TRUN_SAMPLE_DURATION: u32 = 1 << 8;
pub const MP4_TRUN_SAMPLE_SIZE: u32 = 1 << 9;
pub const MP4_TRUN_SAMPLE_FLAGS: u32 = 1 << 10;
pub const MP4_TRUN_SAMPLE_TIME_OFFSET: u32 = 1 << 11;

// ============================================================================
// UUIDs (`UUID_t`)
// ============================================================================

/// Universal Unique Identifier (`UUID_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Uuid {
    pub b: [u8; 16],
}
pub type UUID_t = Uuid;

impl Uuid {
    pub const fn new(b: [u8; 16]) -> Self {
        Self { b }
    }
}

/// Compare two UUIDs lexicographically (`CmpUUID`).
pub fn cmp_uuid(u1: &Uuid, u2: &Uuid) -> Ordering {
    u1.b.cmp(&u2.b)
}

/// C-compatible integer comparison (`CmpUUID`: 0 if equal, <0 or >0 otherwise).
pub fn CmpUUID(u1: &Uuid, u2: &Uuid) -> i32 {
    match cmp_uuid(u1, u2) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

pub const TfrfBoxUUID: Uuid = Uuid::new([
    0xd4, 0x80, 0x7e, 0xf2, 0xca, 0x39, 0x46, 0x95,
    0x8e, 0x54, 0x26, 0xcb, 0x9e, 0x46, 0xa7, 0x9f,
]);

pub const TfxdBoxUUID: Uuid = Uuid::new([
    0x6d, 0x1d, 0x9b, 0x05, 0x42, 0xd5, 0x44, 0xe6,
    0x80, 0xe2, 0x14, 0x1d, 0xaf, 0xf7, 0x57, 0xb2,
]);

pub const XML360BoxUUID: Uuid = Uuid::new([
    0xff, 0xcc, 0x82, 0x63, 0xf8, 0x55, 0x4a, 0x93,
    0x88, 0x14, 0x58, 0x7a, 0x02, 0x52, 0x1f, 0xdd,
]);

/// PS3 3D by HMMP video encoder.
pub const PS3DDSBoxUUID: Uuid = Uuid::new([
    0x33, 0x44, 0x44, 0x53, 0x21, 0xd2, 0x4f, 0xce,
    0xbb, 0x88, 0x69, 0x5c, 0xfa, 0xc9, 0xc7, 0x40,
]);

// ============================================================================
// Supporting Codec / Layout Types (from `vlc_es.h`, `vlc_codecs.h`, `coreaudio.h`)
// ============================================================================

pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Video palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub i_entries: i32,
    pub palette: Vec<[u8; 4]>,
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            i_entries: 0,
            palette: Vec::new(),
        }
    }
}

/// WAVEFORMATEX (`vlc_codecs.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub wFormatTag: u16,
    pub nChannels: u16,
    pub nSamplesPerSec: u32,
    pub nAvgBytesPerSec: u32,
    pub nBlockAlign: u16,
    pub wBitsPerSample: u16,
    pub cbSize: u16,
}

/// VLC_BITMAPINFOHEADER (`vlc_codecs.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcBitmapInfoHeader {
    pub biSize: u32,
    pub biWidth: u32,
    pub biHeight: u32,
    pub biPlanes: u16,
    pub biBitCount: u16,
    pub biCompression: u32,
    pub biSizeImage: u32,
    pub biXPelsPerMeter: u32,
    pub biYPelsPerMeter: u32,
    pub biClrUsed: u32,
    pub biClrImportant: u32,
}

/// CoreAudio channel description inside `struct CoreAudio_layout_s`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CoreAudioChannelDescription {
    pub i_channel_label: u32,
    pub i_channel_flags: u32,
    pub f_coordinates: [f32; 3],
}

/// CoreAudio channel layout (`struct CoreAudio_layout_s`).
#[derive(Debug, Clone, PartialEq)]
pub struct CoreAudioLayout {
    pub i_channels_layout_tag: u32,
    pub i_channels_bitmap: u32,
    pub p_descriptions: Vec<CoreAudioChannelDescription>,
}

impl Default for CoreAudioLayout {
    fn default() -> Self {
        Self {
            i_channels_layout_tag: 0xFFFF_0000,
            i_channels_bitmap: 0,
            p_descriptions: Vec::new(),
        }
    }
}

// ============================================================================
// Box Data Structures (`MP4_Box_data_*_t`)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tfxd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_fragment_duration: u64,
    pub i_fragment_abs_time: u64,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TfrfBoxDataFields_t {
    pub i_fragment_duration: u64,
    pub i_fragment_abs_time: u64,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tfrf_t {
    pub i_version: u8,
    pub i_fragment_count: u8,
    pub i_flags: u32,
    pub p_tfrf_data_fields: Vec<TfrfBoxDataFields_t>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_ftyp_t {
    pub i_major_brand: VlcFourcc,
    pub i_minor_version: u32,
    pub i_compatible_brands: Vec<VlcFourcc>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_mvhd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_creation_time: u64,
    pub i_modification_time: u64,
    pub i_timescale: u32,
    pub i_duration: u64,
    pub i_rate: i32,
    pub i_volume: i16,
    pub i_reserved1: u16,
    pub i_reserved2: [u32; 2],
    pub i_matrix: [i32; 9],
    pub i_predefined: [u32; 6],
    pub i_next_track_id: u32,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct MP4_Box_data_tkhd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_creation_time: u64,
    pub i_modification_time: u64,
    pub i_track_ID: u32,
    pub i_reserved: u32,
    pub i_duration: u64,
    pub i_reserved2: [u32; 2],
    pub i_layer: i16,
    pub i_alternate_group: i16,
    pub i_volume: i16,
    pub i_reserved3: u16,
    pub i_matrix: [i32; 9],
    pub i_width: u32,
    pub i_height: u32,
    pub f_rotation: f32,
    pub i_flip: i32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_load_t {
    pub i_start_time: u32,
    pub i_duration: i32,
    pub i_flags: u32,
    pub i_hints: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_mdhd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_creation_time: u64,
    pub i_modification_time: u64,
    pub i_timescale: u32,
    pub i_duration: u64,
    pub rgs_language: [u8; 3],
    pub b_mac_encoding: bool,
    pub i_quality: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_hdlr_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_predefined: u32,
    pub i_handler_type: u32,
    pub psz_name: Option<String>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_vmhd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_graphics_mode: u16,
    pub i_opcolor: [u16; 3],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_smhd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_balance: i16,
    pub i_reserved: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_hmhd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_max_PDU_size: u16,
    pub i_avg_PDU_size: u16,
    pub i_max_bitrate: u32,
    pub i_avg_bitrate: u32,
    pub i_reserved: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_url_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub psz_location: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_urn_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub psz_name: Option<String>,
    pub psz_location: Option<String>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_lcont_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_stts_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
    pub pi_sample_count: Vec<u32>,
    pub pi_sample_delta: Vec<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_ctts_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
    pub pi_sample_count: Vec<u32>,
    pub pi_sample_offset: Vec<i32>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_cslg_t {
    pub ct_to_dts_shift: i64,
    pub i_least_delta: i64,
    pub i_max_delta: i64,
    pub i_composition_starttime: i64,
    pub i_composition_endtime: i64,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_colr_nclc_t {
    pub i_primary_idx: u16,
    pub i_transfer_function_idx: u16,
    pub i_matrix_idx: u16,
    pub i_full_range: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_colr_t {
    pub i_type: u32,
    pub nclc: MP4_Box_data_colr_nclc_t,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_irot_t {
    pub i_ccw_degrees: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_dvcC_t {
    pub i_version_major: u8,
    pub i_version_minor: u8,
    pub i_profile: u8,
    pub i_level: u8,
    pub i_rpu_present: u8,
    pub i_el_present: u8,
    pub i_bl_present: u8,
    pub i_bl_signal_compatibility_id: u8,
    pub i_md_compression: u8,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sample_soun_t {
    pub i_reserved1: [u8; 6],
    pub i_data_reference_index: u16,
    pub i_qt_version: u16,
    pub i_qt_revision_level: u16,
    pub i_qt_vendor: u32,
    pub i_channelcount: u16,
    pub i_samplesize: u16,
    pub i_compressionid: u16,
    pub i_reserved3: u16,
    pub i_sampleratehi: u16,
    pub i_sampleratelo: u16,
    // version 1
    pub i_sample_per_packet: u32,
    pub i_bytes_per_packet: u32,
    pub i_bytes_per_frame: u32,
    pub i_bytes_per_sample: u32,
    // version 2
    pub i_constbitsperchannel: u32,
    pub i_formatflags: u32,
    pub i_constbytesperaudiopacket: u32,
    pub i_constLPCMframesperaudiopacket: u32,
    // hack
    pub p_qt_description: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MP4_Box_data_sample_vide_t {
    pub i_reserved1: [u8; 6],
    pub i_data_reference_index: u16,
    pub i_qt_version: u16,
    pub i_qt_revision_level: u16,
    pub i_qt_vendor: u32,
    pub i_qt_temporal_quality: u32,
    pub i_qt_spatial_quality: u32,
    pub i_width: i16,
    pub i_height: i16,
    pub i_horizresolution: u32,
    pub i_vertresolution: u32,
    pub reserved: u32,
    pub i_qt_frame_count: u16,
    pub sz_compressorname: [u8; 32],
    pub i_depth: u16,
    pub i_qt_color_table: i16,
    pub p_palette: Option<VideoPalette>,
    pub p_qt_image_description: Vec<u8>,
}

impl Default for MP4_Box_data_sample_vide_t {
    fn default() -> Self {
        Self {
            i_reserved1: [0; 6],
            i_data_reference_index: 0,
            i_qt_version: 0,
            i_qt_revision_level: 0,
            i_qt_vendor: 0,
            i_qt_temporal_quality: 0,
            i_qt_spatial_quality: 0,
            i_width: 0,
            i_height: 0,
            i_horizresolution: 0,
            i_vertresolution: 0,
            reserved: 0,
            i_qt_frame_count: 0,
            sz_compressorname: [0; 32],
            i_depth: 0,
            i_qt_color_table: 0,
            p_palette: None,
            p_qt_image_description: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sample_generic_t {
    pub i_reserved1: [u8; 6],
    pub i_data_reference_index: u16,
    pub p_data: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_rrtp_sample_t {
    pub i_hinttrackversion: u16,
    pub i_highestcompatibleversion: u16,
    pub i_maxpacketsize: u32,
    pub p_additionaldata: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_timescale_entry_t {
    pub i_timescale: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_time_offset_t {
    pub i_offset: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_timestampsynchrony_t {
    pub i_reserved_timestamp_sync: u8,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_moviehintinformation_rtp_t {
    pub i_description_format: u32,
    pub psz_text: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sdp_t {
    pub psz_text: Option<String>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tims_t {
    pub i_timescale: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tsro_t {
    pub i_offset: i32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tssy_t {
    pub i_reserved_timestamp_sync: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_stsd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_stsz_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_sample_size: u32,
    pub i_sample_count: u32,
    pub i_entry_size: Vec<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_stsc_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
    pub i_first_chunk: Vec<u32>,
    pub i_samples_per_chunk: Vec<u32>,
    pub i_sample_description_index: Vec<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_co64_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
    pub i_chunk_offset: Vec<u64>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_stss_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
    pub i_sample_number: Vec<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_stsh_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_entry_count: u32,
    pub i_shadowed_sample_number: Vec<u32>,
    pub i_sync_sample_number: Vec<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_stdp_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_priority: Vec<u16>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_elst_entry_t {
    pub i_segment_duration: u64,
    pub i_media_time: i64,
    pub i_media_rate_integer: u16,
    pub i_media_rate_fraction: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_elst_t {
    pub i_entry_count: u32,
    pub entries: Vec<MP4_Box_data_elst_entry_t>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_cprt_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub rgs_language: [u8; 3],
    pub psz_notice: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_descriptor_decoder_config_t {
    pub i_objectProfileIndication: u8,
    pub i_streamType: u8,
    pub b_upStream: bool,
    pub i_buffer_sizeDB: u32,
    pub i_max_bitrate: u32,
    pub i_avg_bitrate: u32,
    pub p_decoder_specific_info: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_descriptor_SL_config_t {
    pub i_dummy: i32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_descriptor_ES_t {
    pub i_ES_ID: u16,
    pub b_stream_dependence: bool,
    pub b_url: bool,
    pub b_OCRstream: bool,
    pub i_stream_priority: i32,
    pub i_depend_on_ES_ID: u16,
    pub psz_URL: Option<String>,
    pub i_OCR_ES_ID: u16,
    pub p_decConfigDescr: Option<MP4_descriptor_decoder_config_t>,
    pub p_slConfigDescr: Option<MP4_descriptor_SL_config_t>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_esds_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub es_descriptor: MP4_descriptor_ES_t,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_dcom_t {
    pub i_algorithm: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_cmvd_t {
    pub i_uncompressed_size: u32,
    pub i_compressed_size: u32,
    pub p_data: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_frma_t {
    pub i_type: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_skcr_t {
    pub i_init: u32,
    pub i_encr: u32,
    pub i_decr: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_rdrf_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_ref_type: u32,
    pub psz_ref: Option<String>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_rmdr_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_rate: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_rmvc_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_gestaltType: u32,
    pub i_val1: u32,
    pub i_val2: u32,
    pub i_checkType: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_rmcd_t {
    pub i_version: u8,
    pub i_flags: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_rmqu_t {
    pub i_quality: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_mfhd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_sequence_number: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_sidx_item_t {
    pub i_referenced_size: u32,
    pub i_subsegment_duration: u32,
    pub b_reference_type: u8,
    pub b_starts_with_SAP: u8,
    pub i_SAP_type: u8,
    pub i_SAP_delta_time: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sidx_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_reference_ID: u32,
    pub i_timescale: u32,
    pub i_earliest_presentation_time: u64,
    pub i_first_offset: u64,
    pub i_reference_count: u16,
    pub p_items: Vec<MP4_Box_sidx_item_t>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tfhd_t {
    pub i_version: u8,
    pub b_empty: bool,
    pub i_flags: u32,
    pub i_track_ID: u32,
    pub i_base_data_offset: u64,
    pub i_sample_description_index: u32,
    pub i_default_sample_duration: u32,
    pub i_default_sample_size: u32,
    pub i_default_sample_flags: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TrunCompositionTimeOffset {
    V0(u32),
    V1(i32),
}

impl Default for TrunCompositionTimeOffset {
    fn default() -> Self {
        Self::V0(0)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_descriptor_trun_sample_t {
    pub i_duration: u32,
    pub i_size: u32,
    pub i_flags: u32,
    pub i_composition_time_offset: TrunCompositionTimeOffset,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_trun_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_sample_count: u32,
    pub i_data_offset: i32,
    pub i_first_sample_flags: u32,
    pub p_samples: Vec<MP4_descriptor_trun_sample_t>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tfdt_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_base_media_decode_time: u64,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_pnot_t {
    pub i_date: u32,
    pub i_type: u32,
    pub i_index: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_string_t {
    pub psz_text: Option<String>,
    pub i_length: u64,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_binary_t {
    pub p_blob: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_trak_reference_t {
    pub i_entry_count: u32,
    pub i_track_ID: Vec<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4ChplChapter {
    pub psz_name: Option<String>,
    pub i_start: i64,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_chpl_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_chapter: u8,
    pub chapter: Vec<Mp4ChplChapter>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_HMMT_t {
    pub i_chapter_count: u32,
    pub pi_chapter_start: Vec<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_avcC_t {
    pub i_version: u8,
    pub i_profile: u8,
    pub i_profile_compatibility: u8,
    pub i_level: u8,
    pub p_avcC: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_av1C_t {
    pub i_profile: u8,
    pub i_level: u8,
    pub i_presentation_delay: u8,
    pub p_av1C: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_vpcC_t {
    pub i_version: u8,
    pub i_profile: u8,
    pub i_level: u8,
    pub i_bit_depth: u8,
    pub i_chroma_subsampling: u8,
    pub i_color_primaries: u8,
    pub i_xfer_function: u8,
    pub i_matrix_coeffs: u8,
    pub i_fullrange: u8,
    pub p_codec_init_data: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_SmDm_t {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub i_luminanceMax: u32,
    pub i_luminanceMin: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_CoLL_t {
    pub i_maxCLL: u16,
    pub i_maxFALL: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_WMA2_t {
    pub Format: WaveFormatEx,
    pub p_extra: Vec<u8>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_strf_t {
    pub bmiHeader: VlcBitmapInfoHeader,
    pub p_extra: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_ASF_t {
    pub i_stream_number: u32,
    pub i_packet_size: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MP4_Box_data_sgpd_entry_t {
    Rap {
        i_num_leading_samples_known: u8,
        i_num_leading_samples: u8,
    },
    Roll {
        i_roll_distance: i16,
    },
}

impl Default for MP4_Box_data_sgpd_entry_t {
    fn default() -> Self {
        Self::Rap {
            i_num_leading_samples_known: 0,
            i_num_leading_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sgpd_t {
    pub i_version: u8,
    pub i_grouping_type: u32,
    pub i_default_sample_description_index: u32,
    pub i_entry_count: u32,
    pub p_entries: Vec<MP4_Box_data_sgpd_entry_t>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sbgp_entry_t {
    pub i_sample_count: u32,
    pub i_group_description_index: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sbgp_t {
    pub i_version: u8,
    pub i_grouping_type: u32,
    pub i_grouping_type_parameter: u32,
    pub i_entry_count: u32,
    pub p_entries: Vec<MP4_Box_data_sbgp_entry_t>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MP4_Box_data_chan_t {
    pub i_version: u8,
    pub i_channels_flags: u32,
    pub layout: CoreAudioLayout,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_srat_t {
    pub i_sample_rate: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_dec3_stream_t {
    pub i_fscod: u8,
    pub i_bsid: u8,
    pub i_bsmod: u8,
    pub i_acmod: u8,
    pub i_lfeon: u8,
    pub i_num_dep_sub: u8,
    pub i_chan_loc: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_dec3_t {
    pub i_data_rate: u16,
    pub i_num_ind_sub: u8,
    pub stream: [MP4_Box_data_dec3_stream_t; 8],
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_dac3_t {
    pub i_fscod: u8,
    pub i_bsid: u8,
    pub i_bsmod: u8,
    pub i_acmod: u8,
    pub i_lfeon: u8,
    pub i_bitrate_code: u8,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_dvc1_t {
    pub i_profile_level: u8,
    pub p_vc1: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_fiel_t {
    pub i_flags: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_enda_t {
    pub i_little_endian: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_pcmC_t {
    pub i_format_flags: u8,
    pub i_sample_size: u8,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4KeysEntry {
    pub i_namespace: u32,
    pub psz_value: Option<String>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_keys_t {
    pub i_entry_count: u32,
    pub p_entries: Vec<Mp4KeysEntry>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_iods_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_object_descriptor: u16,
    pub i_OD_profile_level: u8,
    pub i_scene_profile_level: u8,
    pub i_audio_profile_level: u8,
    pub i_visual_profile_level: u8,
    pub i_graphics_profile_level: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_btrt_t {
    pub i_buffer_size: u32,
    pub i_max_bitrate: u32,
    pub i_avg_bitrate: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_pasp_t {
    pub i_horizontal_spacing: u32,
    pub i_vertical_spacing: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_clap_t {
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_mehd_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_fragment_duration: u64,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_trex_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_track_ID: u32,
    pub i_default_sample_description_index: u32,
    pub i_default_sample_duration: u32,
    pub i_default_sample_size: u32,
    pub i_default_sample_flags: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_sdtp_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub p_sample_table: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tsel_t {
    pub i_switch_group: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_mfro_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_size: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_tfra_t {
    pub i_version: u8,
    pub i_flags: u32,
    pub i_track_ID: u32,
    pub i_number_of_entries: u32,
    pub i_length_size_of_traf_num: u8,
    pub i_length_size_of_trun_num: u8,
    pub i_length_size_of_sample_num: u8,
    pub p_time: Vec<u64>,
    pub p_moof_offset: Vec<u64>,
    pub p_traf_number: Vec<u8>,
    pub p_trun_number: Vec<u8>,
    pub p_sample_number: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u32)]
pub enum DataWellKnownType {
    #[default]
    DATA_WKT_RESERVED = 0,
    DATA_WKT_UTF8 = 1,
    DATA_WKT_UTF16 = 2,
    DATA_WKT_SJIS = 3,
    DATA_WKT_UTF8_SORT = 4,
    DATA_WKT_UTF16_SORT = 5,
    DATA_WKT_JPEG = 13,
    DATA_WKT_PNG = 14,
    DATA_WKT_BE_SIGNED = 21,
    DATA_WKT_BE_UNSIGNED = 22,
    DATA_WKT_BE_FLOAT32 = 23,
    DATA_WKT_BE_FLOAT64 = 24,
    DATA_WKT_BMP = 27,
    DATA_WKT_QUICKTIME_METADATA_ATOM = 28,
}

impl DataWellKnownType {
    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::DATA_WKT_RESERVED),
            1 => Some(Self::DATA_WKT_UTF8),
            2 => Some(Self::DATA_WKT_UTF16),
            3 => Some(Self::DATA_WKT_SJIS),
            4 => Some(Self::DATA_WKT_UTF8_SORT),
            5 => Some(Self::DATA_WKT_UTF16_SORT),
            13 => Some(Self::DATA_WKT_JPEG),
            14 => Some(Self::DATA_WKT_PNG),
            21 => Some(Self::DATA_WKT_BE_SIGNED),
            22 => Some(Self::DATA_WKT_BE_UNSIGNED),
            23 => Some(Self::DATA_WKT_BE_FLOAT32),
            24 => Some(Self::DATA_WKT_BE_FLOAT64),
            27 => Some(Self::DATA_WKT_BMP),
            28 => Some(Self::DATA_WKT_QUICKTIME_METADATA_ATOM),
            _ => None,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DataLocale {
    pub i_country: u16,
    pub i_language: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_data_t {
    pub e_wellknowntype: DataWellKnownType,
    pub locale: DataLocale,
    pub p_blob: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u32)]
pub enum Xml360StereoMode {
    #[default]
    XML360_MONOSCOPIC = 0,
    XML360_STEREOSCOPIC_TOP_BOTTOM = 1,
    XML360_STEREOSCOPIC_LEFT_RIGHT = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_360_t {
    pub i_projection_mode: u32,
    pub e_stereo_mode: Xml360StereoMode,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u8)]
pub enum St3dStereoMode {
    #[default]
    ST3D_MONOSCOPIC = 0,
    ST3D_STEREOSCOPIC_TOP_BOTTOM = 1,
    ST3D_STEREOSCOPIC_LEFT_RIGHT = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_st3d_t {
    pub e_stereo_mode: St3dStereoMode,
    pub i_stereo_mode: u8,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct MP4_Box_data_prhd_t {
    pub f_pose_yaw_degrees: f32,
    pub f_pose_pitch_degrees: f32,
    pub f_pose_roll_degrees: f32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_equi_t {
    pub i_projection_bounds_top: u32,
    pub i_projection_bounds_bottom: u32,
    pub i_projection_bounds_left: u32,
    pub i_projection_bounds_right: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_cbmp_t {
    pub i_layout: u32,
    pub i_padding: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_SA3D_t {
    pub i_ambisonic_type: u8,
    pub i_ambisonic_order: u32,
    pub i_ambisonic_channel_ordering: u8,
    pub i_ambisonic_normalization: u8,
    pub i_num_channels: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_refbox_t {
    pub i_from_item_id: u32,
    pub i_reference_count: u16,
    pub p_references: Vec<u32>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_iref_t {
    pub i_version: u8,
    pub i_flags: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4IlocExtent {
    pub i_extent_index: u64,
    pub i_extent_offset: u64,
    pub i_extent_length: u64,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4IlocItem {
    pub i_item_id: u32,
    pub i_construction_method: u8,
    pub i_data_reference_index: u16,
    pub i_base_offset: u64,
    pub i_extent_count: u16,
    pub p_extents: Vec<Mp4IlocExtent>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_iloc_t {
    pub i_offset_size: u8,
    pub i_length_size: u8,
    pub i_base_offset_size: u8,
    pub i_index_size: u8,
    pub i_item_count: u32,
    pub p_items: Vec<Mp4IlocItem>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_iinf_t {
    pub i_entry_count: u32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_infe_t {
    pub i_flags: u32,
    pub i_item_id: u32,
    pub i_item_protection_index: u16,
    pub item_type: VlcFourcc,
    pub psz_item_name: Option<String>,
    pub psz_content_type: Option<String>,
    pub psz_content_encoding: Option<String>,
    pub psz_item_uri_type: Option<String>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_pitm_t {
    pub i_item_id: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_ispe_t {
    pub i_width: u32,
    pub i_height: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4IpmaAssoc {
    pub b_essential: bool,
    pub i_property_index: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4IpmaEntry {
    pub i_item_id: u32,
    pub i_association_count: u8,
    pub p_assocs: Vec<Mp4IpmaAssoc>,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MP4_Box_data_ipma_t {
    pub i_entry_count: u32,
    pub p_entries: Vec<Mp4IpmaEntry>,
}

// ============================================================================
// Typed Box Payload Enum (`MP4_Box_data_t`) & `Mp4Box` (`MP4_Box_t`)
// ============================================================================

/// Safe Rust representation of `union MP4_Box_data_s`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Mp4BoxData {
    #[default]
    None,
    Ftyp(Box<MP4_Box_data_ftyp_t>),
    Mvhd(Box<MP4_Box_data_mvhd_t>),
    Mfhd(Box<MP4_Box_data_mfhd_t>),
    Sidx(Box<MP4_Box_data_sidx_t>),
    Tfhd(Box<MP4_Box_data_tfhd_t>),
    Trun(Box<MP4_Box_data_trun_t>),
    Tfdt(Box<MP4_Box_data_tfdt_t>),
    Tkhd(Box<MP4_Box_data_tkhd_t>),
    Mdhd(Box<MP4_Box_data_mdhd_t>),
    Hdlr(Box<MP4_Box_data_hdlr_t>),
    Vmhd(Box<MP4_Box_data_vmhd_t>),
    Smhd(Box<MP4_Box_data_smhd_t>),
    Hmhd(Box<MP4_Box_data_hmhd_t>),
    Url(Box<MP4_Box_data_url_t>),
    Urn(Box<MP4_Box_data_urn_t>),
    Lcont(Box<MP4_Box_data_lcont_t>),
    Stts(Box<MP4_Box_data_stts_t>),
    Ctts(Box<MP4_Box_data_ctts_t>),
    Cslg(Box<MP4_Box_data_cslg_t>),
    Colr(Box<MP4_Box_data_colr_t>),
    Irot(Box<MP4_Box_data_irot_t>),
    Sbgp(Box<MP4_Box_data_sbgp_t>),
    Sgpd(Box<MP4_Box_data_sgpd_t>),
    SampleVide(Box<MP4_Box_data_sample_vide_t>),
    SampleSoun(Box<MP4_Box_data_sample_soun_t>),
    SampleGen(Box<MP4_Box_data_sample_generic_t>),
    Esds(Box<MP4_Box_data_esds_t>),
    Av1C(Box<MP4_Box_data_av1C_t>),
    AvcC(Box<MP4_Box_data_avcC_t>),
    Dac3(Box<MP4_Box_data_dac3_t>),
    Dec3(Box<MP4_Box_data_dec3_t>),
    Dvc1(Box<MP4_Box_data_dvc1_t>),
    Fiel(Box<MP4_Box_data_fiel_t>),
    Chan(Box<MP4_Box_data_chan_t>),
    Srat(Box<MP4_Box_data_srat_t>),
    Enda(Box<MP4_Box_data_enda_t>),
    PcmC(Box<MP4_Box_data_pcmC_t>),
    Keys(Box<MP4_Box_data_keys_t>),
    Iods(Box<MP4_Box_data_iods_t>),
    Btrt(Box<MP4_Box_data_btrt_t>),
    Pasp(Box<MP4_Box_data_pasp_t>),
    Clap(Box<MP4_Box_data_clap_t>),
    Trex(Box<MP4_Box_data_trex_t>),
    Mehd(Box<MP4_Box_data_mehd_t>),
    Sdtp(Box<MP4_Box_data_sdtp_t>),
    Tsel(Box<MP4_Box_data_tsel_t>),
    Load(Box<MP4_Box_data_load_t>),
    VpcC(Box<MP4_Box_data_vpcC_t>),
    SmDm(Box<MP4_Box_data_SmDm_t>),
    CoLL(Box<MP4_Box_data_CoLL_t>),
    DvcC(Box<MP4_Box_data_dvcC_t>),
    Tfra(Box<MP4_Box_data_tfra_t>),
    Mfro(Box<MP4_Box_data_mfro_t>),
    Sdp(Box<MP4_Box_data_sdp_t>),
    Tims(Box<MP4_Box_data_tims_t>),
    Tsro(Box<MP4_Box_data_tsro_t>),
    Tssy(Box<MP4_Box_data_tssy_t>),
    Stsz(Box<MP4_Box_data_stsz_t>),
    Stsc(Box<MP4_Box_data_stsc_t>),
    Co64(Box<MP4_Box_data_co64_t>),
    Stss(Box<MP4_Box_data_stss_t>),
    Stsh(Box<MP4_Box_data_stsh_t>),
    Stdp(Box<MP4_Box_data_stdp_t>),
    Elst(Box<MP4_Box_data_elst_t>),
    Cprt(Box<MP4_Box_data_cprt_t>),
    Dcom(Box<MP4_Box_data_dcom_t>),
    Cmvd(Box<MP4_Box_data_cmvd_t>),
    MovieHintInformationRtp(Box<MP4_Box_data_moviehintinformation_rtp_t>),
    Frma(Box<MP4_Box_data_frma_t>),
    Skcr(Box<MP4_Box_data_skcr_t>),
    Rdrf(Box<MP4_Box_data_rdrf_t>),
    Rmdr(Box<MP4_Box_data_rmdr_t>),
    Rmqu(Box<MP4_Box_data_rmqu_t>),
    Rmvc(Box<MP4_Box_data_rmvc_t>),
    Pnot(Box<MP4_Box_data_pnot_t>),
    Chpl(Box<MP4_Box_data_chpl_t>),
    Hmmt(Box<MP4_Box_data_HMMT_t>),
    TrackReference(Box<MP4_Box_data_trak_reference_t>),
    Tfrf(Box<MP4_Box_data_tfrf_t>),
    Tfxd(Box<MP4_Box_data_tfxd_t>),
    Wma2(Box<MP4_Box_data_WMA2_t>),
    Strf(Box<MP4_Box_data_strf_t>),
    Asf(Box<MP4_Box_data_ASF_t>),
    Box360(Box<MP4_Box_data_360_t>),
    St3d(Box<MP4_Box_data_st3d_t>),
    Prhd(Box<MP4_Box_data_prhd_t>),
    Equi(Box<MP4_Box_data_equi_t>),
    Cbmp(Box<MP4_Box_data_cbmp_t>),
    Sa3d(Box<MP4_Box_data_SA3D_t>),
    Refbox(Box<MP4_Box_data_refbox_t>),
    Iref(Box<MP4_Box_data_iref_t>),
    Iloc(Box<MP4_Box_data_iloc_t>),
    Iinf(Box<MP4_Box_data_iinf_t>),
    Infe(Box<MP4_Box_data_infe_t>),
    Pitm(Box<MP4_Box_data_pitm_t>),
    Ispe(Box<MP4_Box_data_ispe_t>),
    Ipma(Box<MP4_Box_data_ipma_t>),
    Binary(Box<MP4_Box_data_binary_t>),
    Data(Box<MP4_Box_data_data_t>),
    String(Box<MP4_Box_data_string_t>),
    Payload(Vec<u8>),
}

pub type MP4_Box_data_t = Mp4BoxData;

/// Box parsing completeness flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u32)]
pub enum Mp4BoxFlags {
    #[default]
    BOX_FLAG_NONE = 0,
    BOX_FLAG_INCOMPLETE = 1,
}

/// Core MP4 box node (`MP4_Box_t` / `struct MP4_Box_s`).
#[derive(Debug, Clone, PartialEq)]
pub struct Mp4Box {
    pub i_pos: u64,
    pub i_type: VlcFourcc,
    pub i_shortsize: u32,
    pub i_handler: u32,
    pub i_index: u32,
    pub e_flags: Mp4BoxFlags,
    pub i_uuid: Uuid,
    pub i_size: u64,
    pub children: Vec<Mp4Box>,
    pub data: Mp4BoxData,
}

pub type MP4_Box_t = Mp4Box;

impl Default for Mp4Box {
    fn default() -> Self {
        Self::new(ATOM_root)
    }
}

impl Mp4Box {
    /// Allocate and initialize a new `Mp4Box` with its atom type (`MP4_BoxNew`).
    pub fn new(i_type: VlcFourcc) -> Self {
        Self {
            i_pos: 0,
            i_type,
            i_shortsize: 0,
            i_handler: 0,
            i_index: 0,
            e_flags: Mp4BoxFlags::BOX_FLAG_NONE,
            i_uuid: Uuid::default(),
            i_size: 0,
            children: Vec::new(),
            data: Mp4BoxData::None,
        }
    }

    /// Compute the serialized header size in bytes (`mp4_box_headersize`).
    pub fn header_size(&self) -> usize {
        8 + if self.i_shortsize == 1 { 8 } else { 0 }
            + if self.i_type == ATOM_uuid { 16 } else { 0 }
    }

    /// Append a child box to this container.
    pub fn push_child(&mut self, child: Mp4Box) {
        self.children.push(child);
    }

    /// Find a descendant box given a path relative to `self` (`MP4_BoxGet`).
    ///
    /// Supports `/` separators, `.` (self), fourcc atom names (`moov`, `trak`),
    /// and optional `[index]` selectors (`trak[1]`, `stts[0]`).
    /// Leading `/` skips straight into children from `self`.
    pub fn get(&self, path: &str) -> Option<&Mp4Box> {
        let mut current = self;
        let trimmed = path.trim();
        if trimmed.is_empty() || trimmed == "." || trimmed == "/" {
            return Some(current);
        }
        for segment in trimmed.split('/') {
            if segment.is_empty() || segment == "." {
                continue;
            }
            if segment == ".." {
                // Without parent pointers in a safe owned tree, `..` cannot walk upward.
                return None;
            }
            let (fourcc, index) = parse_path_segment(segment)?;
            current = current
                .children
                .iter()
                .filter(|c| c.i_type == fourcc)
                .nth(index)?;
        }
        Some(current)
    }

    /// Mutable variant of [`Mp4Box::get`].
    pub fn get_mut(&mut self, path: &str) -> Option<&mut Mp4Box> {
        let trimmed = path.trim();
        if trimmed.is_empty() || trimmed == "." || trimmed == "/" {
            return Some(self);
        }
        let mut current = self;
        for segment in trimmed.split('/') {
            if segment.is_empty() || segment == "." {
                continue;
            }
            if segment == ".." {
                return None;
            }
            let (fourcc, index) = parse_path_segment(segment)?;
            current = current
                .children
                .iter_mut()
                .filter(|c| c.i_type == fourcc)
                .nth(index)?;
        }
        Some(current)
    }

    /// Count matching boxes at a path relative to `self` (`MP4_BoxCount`).
    pub fn count(&self, path: &str) -> usize {
        let trimmed = path.trim();
        if trimmed.is_empty() || trimmed == "." || trimmed == "/" {
            return 1;
        }
        let mut segments: Vec<&str> = trimmed
            .split('/')
            .filter(|s| !s.is_empty() && *s != ".")
            .collect();
        let Some(last) = segments.pop() else {
            return 1;
        };
        let mut container = self;
        for segment in segments {
            if segment == ".." {
                return 0;
            }
            let Some((fourcc, index)) = parse_path_segment(segment) else {
                return 0;
            };
            let Some(next) = container
                .children
                .iter()
                .filter(|c| c.i_type == fourcc)
                .nth(index)
            else {
                return 0;
            };
            container = next;
        }
        if last == ".." {
            return 0;
        }
        let Some((fourcc, _)) = parse_path_segment_allow_plain(last) else {
            return 0;
        };
        if has_explicit_index(last) {
            usize::from(self.get(path).is_some())
        } else {
            container.children.iter().filter(|c| c.i_type == fourcc).count()
        }
    }

    /// Remove and return the first direct child matching `box_type` (`MP4_BoxExtract`).
    pub fn extract_child(&mut self, box_type: VlcFourcc) -> Option<Mp4Box> {
        let idx = self.children.iter().position(|c| c.i_type == box_type)?;
        Some(self.children.remove(idx))
    }

    /// Render a human-readable dump of the box tree (`MP4_BoxDumpStructure`).
    pub fn dump_structure(&self) -> String {
        let mut out = String::new();
        dump_box_recursive(self, 0, &mut out);
        out
    }
}

/// Free-function wrapper matching `mp4_box_headersize`.
pub fn mp4_box_headersize(p_box: &Mp4Box) -> usize {
    p_box.header_size()
}

/// Free-function wrapper matching `MP4_BoxNew`.
pub fn MP4_BoxNew(i_type: VlcFourcc) -> Mp4Box {
    Mp4Box::new(i_type)
}

/// Free-function wrapper matching `MP4_BoxGet`.
pub fn MP4_BoxGet<'a>(p_box: &'a Mp4Box, psz_fmt: &str) -> Option<&'a Mp4Box> {
    p_box.get(psz_fmt)
}

/// Free-function wrapper matching `MP4_BoxCount`.
pub fn MP4_BoxCount(p_box: &Mp4Box, psz_fmt: &str) -> usize {
    p_box.count(psz_fmt)
}

/// Free-function wrapper matching `MP4_BoxExtract`.
pub fn MP4_BoxExtract(children: &mut Vec<Mp4Box>, i_type: VlcFourcc) -> Option<Mp4Box> {
    let idx = children.iter().position(|c| c.i_type == i_type)?;
    Some(children.remove(idx))
}

fn has_explicit_index(segment: &str) -> bool {
    segment.contains('[')
}

fn parse_path_segment_allow_plain(segment: &str) -> Option<(VlcFourcc, usize)> {
    parse_path_segment(segment)
}

fn parse_path_segment(segment: &str) -> Option<(VlcFourcc, usize)> {
    let (atom_str, index) = if let Some(open) = segment.find('[') {
        let close = segment.strip_suffix(']')?;
        let idx_str = &close[open + 1..];
        let idx = idx_str.parse::<usize>().ok()?;
        (&segment[..open], idx)
    } else {
        (segment, 0)
    };
    let bytes = atom_str.as_bytes();
    if bytes.len() != 4 {
        return None;
    }
    Some((mp4_fourcc(bytes[0], bytes[1], bytes[2], bytes[3]), index))
}

fn dump_box_recursive(node: &Mp4Box, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("|   ");
    }
    let _ = writeln!(
        out,
        "+ '{}' size {} pos {}{}",
        node.i_type,
        node.i_size,
        node.i_pos,
        if node.e_flags == Mp4BoxFlags::BOX_FLAG_INCOMPLETE {
            " (incomplete)"
        } else {
            ""
        }
    );
    for child in &node.children {
        dump_box_recursive(child, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourcc_and_headersize_match_upstream() {
        assert_eq!(ATOM_moov.to_bytes(), *b"moov");
        assert_eq!(BRAND_isom.to_bytes(), *b"isom");
        assert_eq!(ATOM_0xa9nam.to_bytes(), [0xa9, b'n', b'a', b'm']);

        let mut standard = Mp4Box::new(ATOM_moov);
        assert_eq!(mp4_box_headersize(&standard), 8);

        standard.i_shortsize = 1;
        assert_eq!(mp4_box_headersize(&standard), 16);

        let mut uuid_box = Mp4Box::new(ATOM_uuid);
        assert_eq!(mp4_box_headersize(&uuid_box), 24);
        uuid_box.i_shortsize = 1;
        assert_eq!(mp4_box_headersize(&uuid_box), 32);
    }

    #[test]
    fn uuid_comparison_and_well_known_types() {
        assert_eq!(CmpUUID(&TfrfBoxUUID, &TfrfBoxUUID), 0);
        assert_ne!(CmpUUID(&TfrfBoxUUID, &TfxdBoxUUID), 0);
        assert_eq!(
            DataWellKnownType::from_u32(1),
            Some(DataWellKnownType::DATA_WKT_UTF8)
        );
        assert_eq!(
            DataWellKnownType::from_u32(28),
            Some(DataWellKnownType::DATA_WKT_QUICKTIME_METADATA_ATOM)
        );
        assert_eq!(DataWellKnownType::from_u32(999), None);
    }

    #[test]
    fn box_tree_get_count_and_extract() {
        let mut root = Mp4Box::new(ATOM_root);
        let mut moov = Mp4Box::new(ATOM_moov);

        let mut trak0 = Mp4Box::new(ATOM_trak);
        let mut tkhd0 = Mp4Box::new(ATOM_tkhd);
        tkhd0.data = Mp4BoxData::Tkhd(Box::new(MP4_Box_data_tkhd_t {
            i_track_ID: 1,
            ..Default::default()
        }));
        trak0.push_child(tkhd0);

        let mut trak1 = Mp4Box::new(ATOM_trak);
        let mut tkhd1 = Mp4Box::new(ATOM_tkhd);
        tkhd1.data = Mp4BoxData::Tkhd(Box::new(MP4_Box_data_tkhd_t {
            i_track_ID: 2,
            ..Default::default()
        }));
        trak1.push_child(tkhd1);

        moov.push_child(trak0);
        moov.push_child(trak1);
        root.push_child(moov);

        assert_eq!(MP4_BoxCount(&root, "/moov/trak"), 2);
        assert_eq!(MP4_BoxCount(&root, "/moov/trak[1]"), 1);
        assert_eq!(MP4_BoxCount(&root, "/moov/trak[2]"), 0);

        let found = MP4_BoxGet(&root, "/moov/trak[1]/tkhd").expect("second tkhd");
        match &found.data {
            Mp4BoxData::Tkhd(tkhd) => assert_eq!(tkhd.i_track_ID, 2),
            other => panic!("unexpected box data: {other:?}"),
        }

        let extracted = root.extract_child(ATOM_moov).expect("extract moov");
        assert_eq!(extracted.i_type, ATOM_moov);
        assert_eq!(MP4_BoxCount(&root, "/moov"), 0);

        let dump = extracted.dump_structure();
        assert!(dump.contains("'moov'"));
        assert!(dump.contains("'trak'"));
    }
}
