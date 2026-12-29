//! Pure-Rust port of `videolan/vlc` `modules/demux/avi/libavi.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/avi/libavi.h`
//! - Copyright (C) 2001-2003 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed in `videolan/vlc`.

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Construct a [`VlcFourcc`] from four ASCII/byte characters (little-endian).
#[inline]
pub const fn vlc_fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

/// Construct a little-endian TwoCC (`VLC_TWOCC`) from two bytes.
#[inline]
pub const fn vlc_twocc(a: u8, b: u8) -> u16 {
    u16::from_le_bytes([a, b])
}

/// Maximum number of streams in an AVI file (`AVIF_MAX_STREAMS`).
/// Chunk storage index is twocc + 2 digits, giving a de-facto limit of 100 tracks.
pub const AVIF_MAX_STREAMS: usize = 100;

// Flags for use in <dwFlags> in AVIFileHdr (`avih`)
pub const AVIF_HASINDEX: u32 = 0x0000_0010;
pub const AVIF_MUSTUSEINDEX: u32 = 0x0000_0020;
pub const AVIF_ISINTERLEAVED: u32 = 0x0000_0100;
pub const AVIF_TRUSTCKTYPE: u32 = 0x0000_0800;
pub const AVIF_WASCAPTUREFILE: u32 = 0x0001_0000;
pub const AVIF_COPYRIGHTED: u32 = 0x0002_0000;

// Flags for index (`idx1`)
pub const AVIIF_LIST: u32 = 0x0000_0001;
pub const AVIIF_KEYFRAME: u32 = 0x0000_0010;
pub const AVIIF_NOTIME: u32 = 0x0000_0100;
pub const AVIIF_COMPUSE: u32 = 0x0FFF_0000;

/// Invented flag used to say that the keyframe flag isn't a true flag
/// and has to be verified (`AVIIF_FIXKEYFRAME`).
pub const AVIIF_FIXKEYFRAME: u32 = 0x0000_1000;

// OpenDML `indx` flags and types
pub const AVI_ZEROSIZED_CHUNK: u8 = 0xFF;
pub const AVI_ZERO_FOURCC: u8 = 0xFE;

pub const AVI_INDEX_OF_INDEXES: u8 = 0x00;
pub const AVI_INDEX_OF_CHUNKS: u8 = 0x01;
pub const AVI_INDEX_IS_DATA: u8 = 0x80;

pub const AVI_INDEX_2FIELD: u8 = 0x01;

// *** AVI FourCCs ***

pub const AVIFOURCC_RIFF: VlcFourcc = vlc_fourcc(b'R', b'I', b'F', b'F');
pub const AVIFOURCC_ON2: VlcFourcc = vlc_fourcc(b'O', b'N', b'2', b' ');
pub const AVIFOURCC_LIST: VlcFourcc = vlc_fourcc(b'L', b'I', b'S', b'T');
pub const AVIFOURCC_JUNK: VlcFourcc = vlc_fourcc(b'J', b'U', b'N', b'K');
pub const AVIFOURCC_AVI: VlcFourcc = vlc_fourcc(b'A', b'V', b'I', b' ');
pub const AVIFOURCC_AVIX: VlcFourcc = vlc_fourcc(b'A', b'V', b'I', b'X');
pub const AVIFOURCC_ON2F: VlcFourcc = vlc_fourcc(b'O', b'N', b'2', b'f');
pub const AVIFOURCC_WAVE: VlcFourcc = vlc_fourcc(b'W', b'A', b'V', b'E');
pub const AVIFOURCC_INFO: VlcFourcc = vlc_fourcc(b'I', b'N', b'F', b'O');

pub const AVIFOURCC_AVIH: VlcFourcc = vlc_fourcc(b'a', b'v', b'i', b'h');
pub const AVIFOURCC_ON2H: VlcFourcc = vlc_fourcc(b'O', b'N', b'2', b'h');
pub const AVIFOURCC_HDRL: VlcFourcc = vlc_fourcc(b'h', b'd', b'r', b'l');
pub const AVIFOURCC_MOVI: VlcFourcc = vlc_fourcc(b'm', b'o', b'v', b'i');
pub const AVIFOURCC_IDX1: VlcFourcc = vlc_fourcc(b'i', b'd', b'x', b'1');

pub const AVIFOURCC_STRL: VlcFourcc = vlc_fourcc(b's', b't', b'r', b'l');
pub const AVIFOURCC_STRH: VlcFourcc = vlc_fourcc(b's', b't', b'r', b'h');
pub const AVIFOURCC_STRF: VlcFourcc = vlc_fourcc(b's', b't', b'r', b'f');
pub const AVIFOURCC_STRD: VlcFourcc = vlc_fourcc(b's', b't', b'r', b'd');
pub const AVIFOURCC_STRN: VlcFourcc = vlc_fourcc(b's', b't', b'r', b'n');
pub const AVIFOURCC_INDX: VlcFourcc = vlc_fourcc(b'i', b'n', b'd', b'x');
pub const AVIFOURCC_VPRP: VlcFourcc = vlc_fourcc(b'v', b'p', b'r', b'p');
pub const AVIFOURCC_DMLH: VlcFourcc = vlc_fourcc(b'd', b'm', b'l', b'h');

pub const AVIFOURCC_REC: VlcFourcc = vlc_fourcc(b'r', b'e', b'c', b' ');
pub const AVIFOURCC_AUDS: VlcFourcc = vlc_fourcc(b'a', b'u', b'd', b's');
pub const AVIFOURCC_VIDS: VlcFourcc = vlc_fourcc(b'v', b'i', b'd', b's');
pub const AVIFOURCC_TXTS: VlcFourcc = vlc_fourcc(b't', b'x', b't', b's');
pub const AVIFOURCC_MIDS: VlcFourcc = vlc_fourcc(b'm', b'i', b'd', b's');
pub const AVIFOURCC_IAVS: VlcFourcc = vlc_fourcc(b'i', b'a', b'v', b's');
pub const AVIFOURCC_IVAS: VlcFourcc = vlc_fourcc(b'i', b'v', b'a', b's');

// INFO metadata FourCCs
pub const AVIFOURCC_IARL: VlcFourcc = vlc_fourcc(b'I', b'A', b'R', b'L');
pub const AVIFOURCC_IART: VlcFourcc = vlc_fourcc(b'I', b'A', b'R', b'T');
pub const AVIFOURCC_ICMS: VlcFourcc = vlc_fourcc(b'I', b'C', b'M', b'S');
pub const AVIFOURCC_ICMT: VlcFourcc = vlc_fourcc(b'I', b'C', b'M', b'T');
pub const AVIFOURCC_ICOP: VlcFourcc = vlc_fourcc(b'I', b'C', b'O', b'P');
pub const AVIFOURCC_ICRD: VlcFourcc = vlc_fourcc(b'I', b'C', b'R', b'D');
pub const AVIFOURCC_ICRP: VlcFourcc = vlc_fourcc(b'I', b'C', b'R', b'P');
pub const AVIFOURCC_IDIM: VlcFourcc = vlc_fourcc(b'I', b'D', b'I', b'M');
pub const AVIFOURCC_IDPI: VlcFourcc = vlc_fourcc(b'I', b'D', b'P', b'I');
pub const AVIFOURCC_IENG: VlcFourcc = vlc_fourcc(b'I', b'E', b'N', b'G');
pub const AVIFOURCC_IGNR: VlcFourcc = vlc_fourcc(b'I', b'G', b'N', b'R');
pub const AVIFOURCC_ISGN: VlcFourcc = vlc_fourcc(b'I', b'S', b'G', b'N');
pub const AVIFOURCC_IKEY: VlcFourcc = vlc_fourcc(b'I', b'K', b'E', b'Y');
pub const AVIFOURCC_ILGT: VlcFourcc = vlc_fourcc(b'I', b'L', b'G', b'T');
pub const AVIFOURCC_IMED: VlcFourcc = vlc_fourcc(b'I', b'M', b'E', b'D');
pub const AVIFOURCC_INAM: VlcFourcc = vlc_fourcc(b'I', b'N', b'A', b'M');
pub const AVIFOURCC_IPLT: VlcFourcc = vlc_fourcc(b'I', b'P', b'L', b'T');
pub const AVIFOURCC_IPRD: VlcFourcc = vlc_fourcc(b'I', b'P', b'R', b'D');
pub const AVIFOURCC_ISBJ: VlcFourcc = vlc_fourcc(b'I', b'S', b'B', b'J');
pub const AVIFOURCC_ISFT: VlcFourcc = vlc_fourcc(b'I', b'S', b'F', b'T');
pub const AVIFOURCC_ISHP: VlcFourcc = vlc_fourcc(b'I', b'S', b'H', b'P');
pub const AVIFOURCC_ISRC: VlcFourcc = vlc_fourcc(b'I', b'S', b'R', b'C');
pub const AVIFOURCC_ISRF: VlcFourcc = vlc_fourcc(b'I', b'S', b'R', b'F');
pub const AVIFOURCC_ITCH: VlcFourcc = vlc_fourcc(b'I', b'T', b'C', b'H');
pub const AVIFOURCC_ISMP: VlcFourcc = vlc_fourcc(b'I', b'S', b'M', b'P');
pub const AVIFOURCC_IDIT: VlcFourcc = vlc_fourcc(b'I', b'D', b'I', b'T');
pub const AVIFOURCC_ILNG: VlcFourcc = vlc_fourcc(b'I', b'L', b'N', b'G');
pub const AVIFOURCC_IRTD: VlcFourcc = vlc_fourcc(b'I', b'R', b'T', b'D');
pub const AVIFOURCC_IWEB: VlcFourcc = vlc_fourcc(b'I', b'W', b'E', b'B');
pub const AVIFOURCC_IPRT: VlcFourcc = vlc_fourcc(b'I', b'P', b'R', b'T');
pub const AVIFOURCC_IWRI: VlcFourcc = vlc_fourcc(b'I', b'W', b'R', b'I');
pub const AVIFOURCC_IPRO: VlcFourcc = vlc_fourcc(b'I', b'P', b'R', b'O');
pub const AVIFOURCC_ICNM: VlcFourcc = vlc_fourcc(b'I', b'C', b'N', b'M');
pub const AVIFOURCC_IPDS: VlcFourcc = vlc_fourcc(b'I', b'P', b'D', b'S');
pub const AVIFOURCC_IEDT: VlcFourcc = vlc_fourcc(b'I', b'E', b'D', b'T');
pub const AVIFOURCC_ICDS: VlcFourcc = vlc_fourcc(b'I', b'C', b'D', b'S');
pub const AVIFOURCC_IMUS: VlcFourcc = vlc_fourcc(b'I', b'M', b'U', b'S');
pub const AVIFOURCC_ISTD: VlcFourcc = vlc_fourcc(b'I', b'S', b'T', b'D');
pub const AVIFOURCC_IDST: VlcFourcc = vlc_fourcc(b'I', b'D', b'S', b'T');
pub const AVIFOURCC_ICNT: VlcFourcc = vlc_fourcc(b'I', b'C', b'N', b'T');
pub const AVIFOURCC_ISTR: VlcFourcc = vlc_fourcc(b'I', b'S', b'T', b'R');
pub const AVIFOURCC_IFRM: VlcFourcc = vlc_fourcc(b'I', b'F', b'R', b'M');

pub const AVIFOURCC_IAS1: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'1');
pub const AVIFOURCC_IAS2: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'2');
pub const AVIFOURCC_IAS3: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'3');
pub const AVIFOURCC_IAS4: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'4');
pub const AVIFOURCC_IAS5: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'5');
pub const AVIFOURCC_IAS6: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'6');
pub const AVIFOURCC_IAS7: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'7');
pub const AVIFOURCC_IAS8: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'8');
pub const AVIFOURCC_IAS9: VlcFourcc = vlc_fourcc(b'I', b'A', b'S', b'9');

// TwoCC constants
pub const AVITWOCC_WB: u16 = vlc_twocc(b'w', b'b');
pub const AVITWOCC_DB: u16 = vlc_twocc(b'd', b'b');
pub const AVITWOCC_DC: u16 = vlc_twocc(b'd', b'c');
pub const AVITWOCC_PC: u16 = vlc_twocc(b'p', b'c');
pub const AVITWOCC_AC: u16 = vlc_twocc(b'A', b'C');
pub const AVITWOCC_TX: u16 = vlc_twocc(b't', b'x');
pub const AVITWOCC_SB: u16 = vlc_twocc(b's', b'b');

// *** Codec FourCCs ***

// DivX
pub const FOURCC_DXSB: VlcFourcc = vlc_fourcc(b'D', b'X', b'S', b'B');
pub const FOURCC_XVID: VlcFourcc = vlc_fourcc(b'X', b'V', b'I', b'D');

// DV
pub const FOURCC_DVSD: VlcFourcc = vlc_fourcc(b'd', b'v', b's', b'd');
pub const FOURCC_DVHD: VlcFourcc = vlc_fourcc(b'd', b'v', b'h', b'd');
pub const FOURCC_DVSL: VlcFourcc = vlc_fourcc(b'd', b'v', b's', b'l');
pub const FOURCC_DV25: VlcFourcc = vlc_fourcc(b'd', b'v', b'2', b'5');
pub const FOURCC_DV50: VlcFourcc = vlc_fourcc(b'd', b'v', b'5', b'0');

// QNap
pub const QNAP_FCC_W264: VlcFourcc = vlc_fourcc(b'w', b'2', b'6', b'4');
pub const QNAP_FCC_Q264_LOWER: VlcFourcc = vlc_fourcc(b'q', b'2', b'6', b'4');
pub const QNAP_FCC_Q264: VlcFourcc = vlc_fourcc(b'Q', b'2', b'6', b'4');
pub const QNAP_FCC_WMP4: VlcFourcc = vlc_fourcc(b'w', b'M', b'P', b'4');
pub const QNAP_FCC_QMP4_LOWER: VlcFourcc = vlc_fourcc(b'q', b'M', b'P', b'4');
pub const QNAP_FCC_QMP4: VlcFourcc = vlc_fourcc(b'Q', b'M', b'P', b'4');
pub const QNAP_FCC_WIVG: VlcFourcc = vlc_fourcc(b'w', b'I', b'V', b'G');
pub const QNAP_FCC_QIVG_LOWER: VlcFourcc = vlc_fourcc(b'q', b'I', b'V', b'G');
pub const QNAP_FCC_QIVG: VlcFourcc = vlc_fourcc(b'Q', b'I', b'V', b'G');

/// Common chunk header/tree metadata (`AVI_CHUNK_COMMON` / `avi_chunk_common_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkCommon {
    pub i_chunk_fourcc: VlcFourcc,
    pub i_chunk_size: u64,
    pub i_chunk_pos: u64,
    pub i_depth: u32,
}

/// Entry in an `idx1` chunk (`idx1_entry_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct Idx1Entry {
    pub i_fourcc: VlcFourcc,
    pub i_flags: u32,
    pub i_pos: u32,
    pub i_length: u32,
}

/// Container list chunk (`avi_chunk_list_t`: `RIFF`, `LIST`, `ON2 `).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct AviChunkList {
    pub i_type: VlcFourcc,
}

/// Legacy AVI 1.0 index chunk (`avi_chunk_idx1_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkIdx1 {
    pub entry: Vec<Idx1Entry>,
}

impl AviChunkIdx1 {
    pub fn i_entry_count(&self) -> usize {
        self.entry.len()
    }
}

/// Main AVI header chunk (`avi_chunk_avih_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct AviChunkAvih {
    pub i_microsecperframe: u32,
    pub i_maxbytespersec: u32,
    pub i_reserved1: u32,
    pub i_flags: u32,
    pub i_totalframes: u32,
    pub i_initialframes: u32,
    pub i_streams: u32,
    pub i_suggestedbuffersize: u32,
    pub i_width: u32,
    pub i_height: u32,
    pub i_scale: u32,
    pub i_rate: u32,
    pub i_start: u32,
    pub i_length: u32,
}

/// Stream header chunk (`avi_chunk_strh_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct AviChunkStrh {
    pub i_type: VlcFourcc,
    pub i_handler: u32,
    pub i_flags: u32,
    pub i_reserved1: u32,
    pub i_initialframes: u32,
    pub i_scale: u32,
    pub i_rate: u32,
    pub i_start: u32,
    pub i_length: u32,
    pub i_suggestedbuffersize: u32,
    pub i_quality: u32,
    pub i_samplesize: u32,
}

/// Windows `WAVEFORMATEX` audio format descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
    pub extra_data: Vec<u8>,
}

/// Windows `BITMAPINFOHEADER` (`VLC_BITMAPINFOHEADER`) video format descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcBitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: i32,
    pub bi_y_pels_per_meter: i32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
    pub extra_data: Vec<u8>,
}

/// Audio stream format chunk (`avi_chunk_strf_auds_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkStrfAuds {
    pub i_cat: EsCategory,
    pub wf: Option<WaveFormatEx>,
}

/// Video stream format chunk (`avi_chunk_strf_vids_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkStrfVids {
    pub i_cat: EsCategory,
    pub bih: Option<VlcBitmapInfoHeader>,
}

/// Stream format chunk (`avi_chunk_strf_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AviChunkStrf {
    Auds(AviChunkStrfAuds),
    Vids(AviChunkStrfVids),
    Common { i_cat: EsCategory, data: Vec<u8> },
}

impl Default for AviChunkStrf {
    fn default() -> Self {
        Self::Common {
            i_cat: EsCategory::Unknown,
            data: Vec::new(),
        }
    }
}

/// Stream additional header data chunk (`avi_chunk_strd_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkStrd {
    pub data: Vec<u8>,
}

/// Video field information entry in `vprp` (`field_info[2]`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct AviVprpFieldInfo {
    pub i_compressed_bm_height: u32,
    pub i_compressed_bm_width: u32,
    pub i_valid_bm_height: u32,
    pub i_valid_bm_width: u32,
    pub i_valid_bm_x_offset: u32,
    pub i_valid_bm_y_offset: u32,
    pub i_video_x_offset_in_t: u32,
    pub i_video_y_valid_start_line: u32,
}

/// Video properties header chunk (`avi_chunk_vprp_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct AviChunkVprp {
    pub i_video_format_token: u32,
    pub i_video_standard: u32,
    pub i_vertical_refresh: u32,
    pub i_h_total_in_t: u32,
    pub i_v_total_in_lines: u32,
    pub i_frame_aspect_ratio: u32,
    pub i_frame_width_in_pixels: u32,
    pub i_frame_height_in_pixels: u32,
    pub i_nb_fields_per_frame: u32,
    pub field_info: [AviVprpFieldInfo; 2],
}

/// OpenDML extended AVI header chunk (`avi_chunk_dmlh_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct AviChunkDmlh {
    pub dw_total_frames: u32,
}

/// OpenDML standard index entry (`indx_std_entry_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct IndxStdEntry {
    pub i_offset: u32,
    pub i_size: u32,
}

/// OpenDML field index entry (`indx_field_entry_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct IndxFieldEntry {
    pub i_offset: u32,
    pub i_size: u32,
    pub i_offsetfield2: u32,
}

/// OpenDML super-index entry (`indx_super_entry_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct IndxSuperEntry {
    pub i_offset: u64,
    pub i_size: u32,
    pub i_duration: u32,
}

/// Union payload for `avi_chunk_indx_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AviIndxEntries {
    #[default]
    None,
    Std(Vec<IndxStdEntry>),
    Field(Vec<IndxFieldEntry>),
    Super(Vec<IndxSuperEntry>),
}

/// OpenDML index chunk (`avi_chunk_indx_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkIndx {
    pub i_longsperentry: i16,
    pub i_indexsubtype: u8,
    pub i_indextype: u8,
    pub i_entriesinuse: u32,
    pub i_id: VlcFourcc,
    pub i_baseoffset: u64,
    pub idx: AviIndxEntries,
}

/// String metadata chunk (`avi_chunk_STRING_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkString {
    pub p_type: String,
    pub p_str: String,
}

/// Typed payload of an [`AviChunk`] (mirrors `union avi_chunk_u`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AviChunkKind {
    #[default]
    Common,
    List(AviChunkList),
    Idx1(AviChunkIdx1),
    Avih(AviChunkAvih),
    Strh(AviChunkStrh),
    Strf(AviChunkStrf),
    Strd(AviChunkStrd),
    Vprp(AviChunkVprp),
    Dmlh(AviChunkDmlh),
    Indx(AviChunkIndx),
    Strz(AviChunkString),
}

/// A parsed RIFF/AVI chunk node owning its sub-chunks (`avi_chunk_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunk {
    pub common: AviChunkCommon,
    pub kind: AviChunkKind,
    pub children: Vec<AviChunk>,
}

impl AviChunk {
    /// Initialize an empty chunk at the given tree depth (`AVI_ChunkInit`).
    pub fn init(depth: u32) -> Self {
        Self {
            common: AviChunkCommon {
                i_depth: depth,
                ..Default::default()
            },
            kind: AviChunkKind::Common,
            children: Vec::new(),
        }
    }

    /// Returns `true` if this chunk is a container (`RIFF`, `LIST`, or `ON2 `).
    pub fn is_list(&self) -> bool {
        matches!(self.kind, AviChunkKind::List(_))
    }

    /// Returns the list type FourCC if this chunk is a container.
    pub fn list_type(&self) -> Option<VlcFourcc> {
        match &self.kind {
            AviChunkKind::List(l) => Some(l.i_type),
            _ => None,
        }
    }
}

/// Initialize an `AviChunk` at `depth` (`AVI_ChunkInit`).
pub fn avi_chunk_init(depth: u32) -> AviChunk {
    AviChunk::init(depth)
}

/// Clean a chunk and release its children (`AVI_ChunkClean`).
pub fn avi_chunk_clean(chk: &mut AviChunk) {
    chk.children.clear();
    chk.kind = AviChunkKind::Common;
}

/// Free the root chunk tree (`AVI_ChunkFreeRoot`).
pub fn avi_chunk_free_root(chk: &mut AviChunk) {
    avi_chunk_clean(chk);
}

fn chunk_matches(child: &AviChunk, fourcc: VlcFourcc, is_list: bool) -> bool {
    let wildcard = fourcc.0 == 0;
    if is_list {
        match child.list_type() {
            Some(lt) => wildcard || lt == fourcc,
            None => false,
        }
    } else {
        wildcard || child.common.i_chunk_fourcc == fourcc
    }
}

/// Count direct child chunks matching `fourcc` (`AVI_ChunkCount` / `AVI_ChunkCount_`).
pub fn avi_chunk_count(chk: &AviChunk, fourcc: VlcFourcc, is_list: bool) -> usize {
    chk.children
        .iter()
        .filter(|child| chunk_matches(child, fourcc, is_list))
        .count()
}

/// Find the `number`-th (0-indexed) direct child chunk matching `fourcc` (`AVI_ChunkFind` / `AVI_ChunkFind_`).
pub fn avi_chunk_find(
    chk: &AviChunk,
    fourcc: VlcFourcc,
    number: usize,
    is_list: bool,
) -> Option<&AviChunk> {
    chk.children
        .iter()
        .filter(|child| chunk_matches(child, fourcc, is_list))
        .nth(number)
}

/// Mutable variant of [`avi_chunk_find`].
pub fn avi_chunk_find_mut(
    chk: &mut AviChunk,
    fourcc: VlcFourcc,
    number: usize,
    is_list: bool,
) -> Option<&mut AviChunk> {
    chk.children
        .iter_mut()
        .filter(|child| chunk_matches(child, fourcc, is_list))
        .nth(number)
}

#[inline]
fn read_u16_le(buf: &[u8]) -> u16 {
    u16::from_le_bytes([buf[0], buf[1]])
}

#[inline]
fn read_i16_le(buf: &[u8]) -> i16 {
    i16::from_le_bytes([buf[0], buf[1]])
}

#[inline]
fn read_u32_le(buf: &[u8]) -> u32 {
    u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])
}

#[inline]
fn read_i32_le(buf: &[u8]) -> i32 {
    i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])
}

#[inline]
fn read_u64_le(buf: &[u8]) -> u64 {
    u64::from_le_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ])
}

#[inline]
fn read_fourcc(buf: &[u8]) -> VlcFourcc {
    VlcFourcc::from_bytes([buf[0], buf[1], buf[2], buf[3]])
}

fn is_container_fourcc(fourcc: VlcFourcc) -> bool {
    fourcc == AVIFOURCC_RIFF || fourcc == AVIFOURCC_LIST || fourcc == AVIFOURCC_ON2
}

fn is_info_string_fourcc(fourcc: VlcFourcc) -> bool {
    let b = fourcc.to_bytes();
    fourcc == AVIFOURCC_STRN || (b[0] == b'I' && b[1].is_ascii_uppercase())
}

fn parse_c_string(data: &[u8]) -> String {
    let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
    String::from_utf8_lossy(&data[..end]).into_owned()
}

fn parse_avih(data: &[u8]) -> VlcResult<AviChunkAvih> {
    if data.len() < 56 {
        return Err(VlcError::InvalidArg("avih chunk too short".into()));
    }
    Ok(AviChunkAvih {
        i_microsecperframe: read_u32_le(&data[0..4]),
        i_maxbytespersec: read_u32_le(&data[4..8]),
        i_reserved1: read_u32_le(&data[8..12]),
        i_flags: read_u32_le(&data[12..16]),
        i_totalframes: read_u32_le(&data[16..20]),
        i_initialframes: read_u32_le(&data[20..24]),
        i_streams: read_u32_le(&data[24..28]),
        i_suggestedbuffersize: read_u32_le(&data[28..32]),
        i_width: read_u32_le(&data[32..36]),
        i_height: read_u32_le(&data[36..40]),
        i_scale: read_u32_le(&data[40..44]),
        i_rate: read_u32_le(&data[44..48]),
        i_start: read_u32_le(&data[48..52]),
        i_length: read_u32_le(&data[52..56]),
    })
}

fn parse_strh(data: &[u8]) -> VlcResult<AviChunkStrh> {
    if data.len() < 48 {
        return Err(VlcError::InvalidArg("strh chunk too short".into()));
    }
    Ok(AviChunkStrh {
        i_type: read_fourcc(&data[0..4]),
        i_handler: read_u32_le(&data[4..8]),
        i_flags: read_u32_le(&data[8..12]),
        i_reserved1: read_u32_le(&data[12..16]),
        i_initialframes: read_u32_le(&data[16..20]),
        i_scale: read_u32_le(&data[20..24]),
        i_rate: read_u32_le(&data[24..28]),
        i_start: read_u32_le(&data[28..32]),
        i_length: read_u32_le(&data[32..36]),
        i_suggestedbuffersize: read_u32_le(&data[36..40]),
        i_quality: read_u32_le(&data[40..44]),
        i_samplesize: read_u32_le(&data[44..48]),
    })
}

fn parse_strf(data: &[u8], stream_type: Option<VlcFourcc>) -> AviChunkStrf {
    match stream_type {
        Some(t) if t == AVIFOURCC_AUDS && data.len() >= 16 => {
            let cb_size = if data.len() >= 18 {
                read_u16_le(&data[16..18])
            } else {
                0
            };
            let extra_start = if data.len() >= 18 { 18 } else { 16 };
            let wf = WaveFormatEx {
                w_format_tag: read_u16_le(&data[0..2]),
                n_channels: read_u16_le(&data[2..4]),
                n_samples_per_sec: read_u32_le(&data[4..8]),
                n_avg_bytes_per_sec: read_u32_le(&data[8..12]),
                n_block_align: read_u16_le(&data[12..14]),
                w_bits_per_sample: read_u16_le(&data[14..16]),
                cb_size,
                extra_data: data[extra_start..].to_vec(),
            };
            AviChunkStrf::Auds(AviChunkStrfAuds {
                i_cat: EsCategory::Audio,
                wf: Some(wf),
            })
        }
        Some(t) if t == AVIFOURCC_VIDS && data.len() >= 40 => {
            let bih = VlcBitmapInfoHeader {
                bi_size: read_u32_le(&data[0..4]),
                bi_width: read_i32_le(&data[4..8]),
                bi_height: read_i32_le(&data[8..12]),
                bi_planes: read_u16_le(&data[12..14]),
                bi_bit_count: read_u16_le(&data[14..16]),
                bi_compression: read_u32_le(&data[16..20]),
                bi_size_image: read_u32_le(&data[20..24]),
                bi_x_pels_per_meter: read_i32_le(&data[24..28]),
                bi_y_pels_per_meter: read_i32_le(&data[28..32]),
                bi_clr_used: read_u32_le(&data[32..36]),
                bi_clr_important: read_u32_le(&data[36..40]),
                extra_data: data[40..].to_vec(),
            };
            AviChunkStrf::Vids(AviChunkStrfVids {
                i_cat: EsCategory::Video,
                bih: Some(bih),
            })
        }
        Some(t) if t == AVIFOURCC_TXTS => AviChunkStrf::Common {
            i_cat: EsCategory::Spu,
            data: data.to_vec(),
        },
        _ => AviChunkStrf::Common {
            i_cat: EsCategory::Unknown,
            data: data.to_vec(),
        },
    }
}

fn parse_idx1(data: &[u8]) -> AviChunkIdx1 {
    let count = data.len() / 16;
    let mut entry = Vec::with_capacity(count);
    for chunk in data.chunks_exact(16) {
        entry.push(Idx1Entry {
            i_fourcc: read_fourcc(&chunk[0..4]),
            i_flags: read_u32_le(&chunk[4..8]),
            i_pos: read_u32_le(&chunk[8..12]),
            i_length: read_u32_le(&chunk[12..16]),
        });
    }
    AviChunkIdx1 { entry }
}

fn parse_vprp(data: &[u8]) -> VlcResult<AviChunkVprp> {
    if data.len() < 36 {
        return Err(VlcError::InvalidArg("vprp chunk too short".into()));
    }
    let mut field_info = [AviVprpFieldInfo::default(); 2];
    for (idx, info) in field_info.iter_mut().enumerate() {
        let base = 36 + idx * 32;
        if data.len() >= base + 32 {
            *info = AviVprpFieldInfo {
                i_compressed_bm_height: read_u32_le(&data[base..base + 4]),
                i_compressed_bm_width: read_u32_le(&data[base + 4..base + 8]),
                i_valid_bm_height: read_u32_le(&data[base + 8..base + 12]),
                i_valid_bm_width: read_u32_le(&data[base + 12..base + 16]),
                i_valid_bm_x_offset: read_u32_le(&data[base + 16..base + 20]),
                i_valid_bm_y_offset: read_u32_le(&data[base + 20..base + 24]),
                i_video_x_offset_in_t: read_u32_le(&data[base + 24..base + 28]),
                i_video_y_valid_start_line: read_u32_le(&data[base + 28..base + 32]),
            };
        }
    }
    Ok(AviChunkVprp {
        i_video_format_token: read_u32_le(&data[0..4]),
        i_video_standard: read_u32_le(&data[4..8]),
        i_vertical_refresh: read_u32_le(&data[8..12]),
        i_h_total_in_t: read_u32_le(&data[12..16]),
        i_v_total_in_lines: read_u32_le(&data[16..20]),
        i_frame_aspect_ratio: read_u32_le(&data[20..24]),
        i_frame_width_in_pixels: read_u32_le(&data[24..28]),
        i_frame_height_in_pixels: read_u32_le(&data[28..32]),
        i_nb_fields_per_frame: read_u32_le(&data[32..36]),
        field_info,
    })
}

fn parse_indx(data: &[u8]) -> VlcResult<AviChunkIndx> {
    if data.len() < 24 {
        return Err(VlcError::InvalidArg("indx chunk too short".into()));
    }
    let i_longsperentry = read_i16_le(&data[0..2]);
    let i_indexsubtype = data[2];
    let i_indextype = data[3];
    let i_entriesinuse = read_u32_le(&data[4..8]);
    let i_id = read_fourcc(&data[8..12]);
    let i_baseoffset = read_u64_le(&data[12..20]);
    let payload = &data[24..];

    let max_entries = i_entriesinuse as usize;
    let idx = if i_indextype == AVI_INDEX_OF_INDEXES {
        let count = (payload.len() / 16).min(max_entries);
        let mut v = Vec::with_capacity(count);
        for c in payload.chunks_exact(16).take(count) {
            v.push(IndxSuperEntry {
                i_offset: read_u64_le(&c[0..8]),
                i_size: read_u32_le(&c[8..12]),
                i_duration: read_u32_le(&c[12..16]),
            });
        }
        AviIndxEntries::Super(v)
    } else if i_indextype == AVI_INDEX_OF_CHUNKS {
        if i_indexsubtype == AVI_INDEX_2FIELD {
            let count = (payload.len() / 12).min(max_entries);
            let mut v = Vec::with_capacity(count);
            for c in payload.chunks_exact(12).take(count) {
                v.push(IndxFieldEntry {
                    i_offset: read_u32_le(&c[0..4]),
                    i_size: read_u32_le(&c[4..8]),
                    i_offsetfield2: read_u32_le(&c[8..12]),
                });
            }
            AviIndxEntries::Field(v)
        } else {
            let count = (payload.len() / 8).min(max_entries);
            let mut v = Vec::with_capacity(count);
            for c in payload.chunks_exact(8).take(count) {
                v.push(IndxStdEntry {
                    i_offset: read_u32_le(&c[0..4]),
                    i_size: read_u32_le(&c[4..8]),
                });
            }
            AviIndxEntries::Std(v)
        }
    } else {
        AviIndxEntries::None
    };

    Ok(AviChunkIndx {
        i_longsperentry,
        i_indexsubtype,
        i_indextype,
        i_entriesinuse,
        i_id,
        i_baseoffset,
        idx,
    })
}

fn read_exact_or_eof<R: Read>(reader: &mut R, buf: &mut [u8]) -> VlcResult<()> {
    reader.read_exact(buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            VlcError::Eof
        } else {
            VlcError::Io(e.to_string())
        }
    })
}

/// Read a single chunk (and recursively its non-`movi` header sub-chunks) from `reader` (`AVI_ChunkRead`).
pub fn avi_chunk_read<R: Read + Seek>(
    reader: &mut R,
    depth: u32,
    sibling_strh_type: Option<VlcFourcc>,
) -> VlcResult<AviChunk> {
    let pos = reader
        .stream_position()
        .map_err(|e| VlcError::Io(e.to_string()))?;
    let mut hdr = [0u8; 8];
    read_exact_or_eof(reader, &mut hdr)?;
    let fourcc = read_fourcc(&hdr[0..4]);
    let size = read_u32_le(&hdr[4..8]) as u64;
    let padded_size = size + (size & 1);

    let mut chunk = AviChunk {
        common: AviChunkCommon {
            i_chunk_fourcc: fourcc,
            i_chunk_size: size,
            i_chunk_pos: pos,
            i_depth: depth,
        },
        kind: AviChunkKind::Common,
        children: Vec::new(),
    };

    if is_container_fourcc(fourcc) && size >= 4 {
        let mut type_buf = [0u8; 4];
        read_exact_or_eof(reader, &mut type_buf)?;
        let list_type = read_fourcc(&type_buf);
        chunk.kind = AviChunkKind::List(AviChunkList { i_type: list_type });

        // Do not descend into bulk `movi` payload chunks during header scan.
        let end_pos = pos + 8 + size;
        if list_type != AVIFOURCC_MOVI {
            let mut last_strh_type: Option<VlcFourcc> = None;
            loop {
                let cur = reader
                    .stream_position()
                    .map_err(|e| VlcError::Io(e.to_string()))?;
                if cur + 8 > end_pos {
                    break;
                }
                match avi_chunk_read(reader, depth + 1, last_strh_type) {
                    Ok(child) => {
                        if let AviChunkKind::Strh(ref s) = child.kind {
                            last_strh_type = Some(s.i_type);
                        }
                        chunk.children.push(child);
                    }
                    Err(VlcError::Eof) => break,
                    Err(e) => return Err(e),
                }
            }
        }
        reader
            .seek(SeekFrom::Start(pos + 8 + padded_size))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        return Ok(chunk);
    }

    // Cap single non-container metadata chunk read to 16 MiB for safety.
    const MAX_CHUNK_PAYLOAD: u64 = 16 * 1024 * 1024;
    if size <= MAX_CHUNK_PAYLOAD
        && (fourcc == AVIFOURCC_AVIH
            || fourcc == AVIFOURCC_STRH
            || fourcc == AVIFOURCC_STRF
            || fourcc == AVIFOURCC_STRD
            || fourcc == AVIFOURCC_IDX1
            || fourcc == AVIFOURCC_VPRP
            || fourcc == AVIFOURCC_DMLH
            || fourcc == AVIFOURCC_INDX
            || is_info_string_fourcc(fourcc))
    {
        let mut data = vec![0u8; size as usize];
        read_exact_or_eof(reader, &mut data)?;
        chunk.kind = if fourcc == AVIFOURCC_AVIH {
            AviChunkKind::Avih(parse_avih(&data)?)
        } else if fourcc == AVIFOURCC_STRH {
            AviChunkKind::Strh(parse_strh(&data)?)
        } else if fourcc == AVIFOURCC_STRF {
            AviChunkKind::Strf(parse_strf(&data, sibling_strh_type))
        } else if fourcc == AVIFOURCC_STRD {
            AviChunkKind::Strd(AviChunkStrd { data })
        } else if fourcc == AVIFOURCC_IDX1 {
            AviChunkKind::Idx1(parse_idx1(&data))
        } else if fourcc == AVIFOURCC_VPRP {
            AviChunkKind::Vprp(parse_vprp(&data)?)
        } else if fourcc == AVIFOURCC_DMLH {
            if data.len() < 4 {
                return Err(VlcError::InvalidArg("dmlh chunk too short".into()));
            }
            AviChunkKind::Dmlh(AviChunkDmlh {
                dw_total_frames: read_u32_le(&data[0..4]),
            })
        } else if fourcc == AVIFOURCC_INDX {
            AviChunkKind::Indx(parse_indx(&data)?)
        } else {
            AviChunkKind::Strz(AviChunkString {
                p_type: fourcc.to_string(),
                p_str: parse_c_string(&data),
            })
        };
    }

    reader
        .seek(SeekFrom::Start(pos + 8 + padded_size))
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(chunk)
}

/// Read the root RIFF chunk tree from `reader` (`AVI_ChunkReadRoot`).
pub fn avi_chunk_read_root<R: Read + Seek>(reader: &mut R) -> VlcResult<AviChunk> {
    let mut root = AviChunk::init(0);
    loop {
        match avi_chunk_read(reader, 1, None) {
            Ok(child) => root.children.push(child),
            Err(VlcError::Eof) => break,
            Err(e) => {
                if root.children.is_empty() {
                    return Err(e);
                }
                break;
            }
        }
    }
    if root.children.is_empty() {
        return Err(VlcError::NotFound("no RIFF chunks found".into()));
    }
    Ok(root)
}

/// Fetch OpenDML sub-indexes referenced by `AVI_INDEX_OF_INDEXES` super-indexes (`AVI_ChunkFetchIndexes`).
pub fn avi_chunk_fetch_indexes<R: Read + Seek>(
    reader: &mut R,
    riff: &mut AviChunk,
) -> VlcResult<()> {
    let mut sub_offsets = Vec::new();
    collect_super_index_offsets(riff, &mut sub_offsets);
    for offset in sub_offsets {
        reader
            .seek(SeekFrom::Start(offset))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let sub_chk = avi_chunk_read(reader, riff.common.i_depth + 1, None)?;
        riff.children.push(sub_chk);
    }
    Ok(())
}

fn collect_super_index_offsets(chk: &AviChunk, out: &mut Vec<u64>) {
    if let AviChunkKind::Indx(ref indx) = chk.kind {
        if indx.i_indextype == AVI_INDEX_OF_INDEXES {
            if let AviIndxEntries::Super(ref entries) = indx.idx {
                for e in entries {
                    if e.i_offset > 0 {
                        out.push(e.i_offset);
                    }
                }
            }
        }
    }
    for child in &chk.children {
        collect_super_index_offsets(child, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_chunk(fourcc: VlcFourcc, payload: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&fourcc.to_bytes());
        v.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        v.extend_from_slice(payload);
        if payload.len() % 2 == 1 {
            v.push(0);
        }
        v
    }

    fn make_list(container: VlcFourcc, list_type: VlcFourcc, body: &[u8]) -> Vec<u8> {
        let mut payload = Vec::with_capacity(4 + body.len());
        payload.extend_from_slice(&list_type.to_bytes());
        payload.extend_from_slice(body);
        make_chunk(container, &payload)
    }

    #[test]
    fn fourcc_and_twocc_constants_match_upstream() {
        assert_eq!(AVIFOURCC_RIFF.to_bytes(), *b"RIFF");
        assert_eq!(AVIFOURCC_AVI.to_bytes(), *b"AVI ");
        assert_eq!(AVIFOURCC_AVIH.to_bytes(), *b"avih");
        assert_eq!(AVIFOURCC_STRH.to_bytes(), *b"strh");
        assert_eq!(AVIFOURCC_STRF.to_bytes(), *b"strf");
        assert_eq!(AVIFOURCC_IDX1.to_bytes(), *b"idx1");
        assert_eq!(AVITWOCC_WB, u16::from_le_bytes(*b"wb"));
        assert_eq!(AVITWOCC_DC, u16::from_le_bytes(*b"dc"));
        assert_eq!(AVIF_MAX_STREAMS, 100);
        assert_eq!(AVIF_HASINDEX, 0x0000_0010);
        assert_eq!(AVIIF_KEYFRAME, 0x0000_0010);
        assert_eq!(AVIIF_FIXKEYFRAME, 0x0000_1000);
        assert_eq!(AVI_INDEX_IS_DATA, 0x80);
    }

    #[test]
    fn parse_minimal_avi_riff_tree_and_find_chunks() {
        let mut avih_payload = [0u8; 56];
        avih_payload[0..4].copy_from_slice(&33333u32.to_le_bytes()); // microsecperframe
        avih_payload[12..16].copy_from_slice(&(AVIF_HASINDEX | AVIF_ISINTERLEAVED).to_le_bytes());
        avih_payload[24..28].copy_from_slice(&1u32.to_le_bytes()); // streams
        avih_payload[32..36].copy_from_slice(&1280u32.to_le_bytes()); // width
        avih_payload[36..40].copy_from_slice(&720u32.to_le_bytes()); // height

        let mut strh_payload = [0u8; 48];
        strh_payload[0..4].copy_from_slice(&AVIFOURCC_VIDS.to_bytes());
        strh_payload[20..24].copy_from_slice(&1u32.to_le_bytes()); // scale
        strh_payload[24..28].copy_from_slice(&30u32.to_le_bytes()); // rate

        let mut strf_payload = [0u8; 40];
        strf_payload[0..4].copy_from_slice(&40u32.to_le_bytes());
        strf_payload[4..8].copy_from_slice(&1280i32.to_le_bytes());
        strf_payload[8..12].copy_from_slice(&720i32.to_le_bytes());
        strf_payload[14..16].copy_from_slice(&24u16.to_le_bytes());
        strf_payload[16..20].copy_from_slice(&FOURCC_XVID.to_bytes());

        let mut strl_body = Vec::new();
        strl_body.extend_from_slice(&make_chunk(AVIFOURCC_STRH, &strh_payload));
        strl_body.extend_from_slice(&make_chunk(AVIFOURCC_STRF, &strf_payload));
        strl_body.extend_from_slice(&make_chunk(AVIFOURCC_STRN, b"Video 1\0"));

        let mut hdrl_body = Vec::new();
        hdrl_body.extend_from_slice(&make_chunk(AVIFOURCC_AVIH, &avih_payload));
        hdrl_body.extend_from_slice(&make_list(AVIFOURCC_LIST, AVIFOURCC_STRL, &strl_body));

        let mut idx1_payload = [0u8; 16];
        idx1_payload[0..4].copy_from_slice(&vlc_fourcc(b'0', b'0', b'd', b'c').to_bytes());
        idx1_payload[4..8].copy_from_slice(&AVIIF_KEYFRAME.to_le_bytes());
        idx1_payload[8..12].copy_from_slice(&4u32.to_le_bytes());
        idx1_payload[12..16].copy_from_slice(&512u32.to_le_bytes());

        let mut avi_body = Vec::new();
        avi_body.extend_from_slice(&make_list(AVIFOURCC_LIST, AVIFOURCC_HDRL, &hdrl_body));
        avi_body.extend_from_slice(&make_list(AVIFOURCC_LIST, AVIFOURCC_MOVI, b""));
        avi_body.extend_from_slice(&make_chunk(AVIFOURCC_IDX1, &idx1_payload));

        let riff_bytes = make_list(AVIFOURCC_RIFF, AVIFOURCC_AVI, &avi_body);
        let mut cursor = Cursor::new(riff_bytes);
        let mut root = avi_chunk_read_root(&mut cursor).expect("root parse");

        assert_eq!(avi_chunk_count(&root, AVIFOURCC_AVI, true), 1);
        let riff = avi_chunk_find(&root, AVIFOURCC_AVI, 0, true).expect("AVI RIFF");
        let hdrl = avi_chunk_find(riff, AVIFOURCC_HDRL, 0, true).expect("hdrl");
        let avih = avi_chunk_find(hdrl, AVIFOURCC_AVIH, 0, false).expect("avih");
        match &avih.kind {
            AviChunkKind::Avih(h) => {
                assert_eq!(h.i_width, 1280);
                assert_eq!(h.i_height, 720);
                assert_eq!(h.i_microsecperframe, 33333);
            }
            other => panic!("unexpected avih kind: {other:?}"),
        }

        let strl = avi_chunk_find(hdrl, AVIFOURCC_STRL, 0, true).expect("strl");
        let strf = avi_chunk_find(strl, AVIFOURCC_STRF, 0, false).expect("strf");
        match &strf.kind {
            AviChunkKind::Strf(AviChunkStrf::Vids(v)) => {
                let bih = v.bih.as_ref().expect("bih");
                assert_eq!(bih.bi_width, 1280);
                assert_eq!(bih.bi_compression, FOURCC_XVID.0);
            }
            other => panic!("unexpected strf kind: {other:?}"),
        }

        let strn = avi_chunk_find(strl, AVIFOURCC_STRN, 0, false).expect("strn");
        assert!(matches!(
            &strn.kind,
            AviChunkKind::Strz(s) if s.p_str == "Video 1"
        ));

        let idx1 = avi_chunk_find(riff, AVIFOURCC_IDX1, 0, false).expect("idx1");
        match &idx1.kind {
            AviChunkKind::Idx1(i) => {
                assert_eq!(i.i_entry_count(), 1);
                assert_eq!(i.entry[0].i_flags, AVIIF_KEYFRAME);
                assert_eq!(i.entry[0].i_length, 512);
            }
            other => panic!("unexpected idx1 kind: {other:?}"),
        }

        avi_chunk_free_root(&mut root);
        assert!(root.children.is_empty());
    }

    #[test]
    fn parse_indx_and_fetch_subindexes() {
        // Build a standard chunk index at the end of a synthetic stream.
        let mut std_payload = Vec::new();
        std_payload.extend_from_slice(&4i16.to_le_bytes()); // i_longsperentry
        std_payload.push(0); // i_indexsubtype
        std_payload.push(AVI_INDEX_OF_CHUNKS);
        std_payload.extend_from_slice(&1u32.to_le_bytes()); // i_entriesinuse
        std_payload.extend_from_slice(&vlc_fourcc(b'0', b'0', b'd', b'c').to_bytes());
        std_payload.extend_from_slice(&1024u64.to_le_bytes()); // i_baseoffset
        std_payload.extend_from_slice(&0u32.to_le_bytes()); // reserved
        std_payload.extend_from_slice(&128u32.to_le_bytes()); // entry offset
        std_payload.extend_from_slice(&2048u32.to_le_bytes()); // entry size
        let sub_indx_bytes = make_chunk(AVIFOURCC_INDX, &std_payload);

        // Superindex pointing to sub_indx_bytes (located right after RIFF header + superindex chunk).
        let super_chunk_len = 8 + 24 + 16;
        let sub_offset = 12 + super_chunk_len as u64;

        let mut super_payload = Vec::new();
        super_payload.extend_from_slice(&4i16.to_le_bytes());
        super_payload.push(0);
        super_payload.push(AVI_INDEX_OF_INDEXES);
        super_payload.extend_from_slice(&1u32.to_le_bytes());
        super_payload.extend_from_slice(&vlc_fourcc(b'0', b'0', b'd', b'c').to_bytes());
        super_payload.extend_from_slice(&[0u8; 12]); // dwReserved[3]
        super_payload.extend_from_slice(&sub_offset.to_le_bytes());
        super_payload.extend_from_slice(&(sub_indx_bytes.len() as u32).to_le_bytes());
        super_payload.extend_from_slice(&10u32.to_le_bytes());

        let super_chunk = make_chunk(AVIFOURCC_INDX, &super_payload);
        let mut stream = make_list(AVIFOURCC_RIFF, AVIFOURCC_AVI, &super_chunk);
        assert_eq!(stream.len() as u64, sub_offset);
        stream.extend_from_slice(&sub_indx_bytes);

        let mut cursor = Cursor::new(stream);
        let mut root = avi_chunk_read(&mut cursor, 1, None).expect("read riff");
        avi_chunk_fetch_indexes(&mut cursor, &mut root).expect("fetch indexes");

        assert_eq!(avi_chunk_count(&root, AVIFOURCC_INDX, false), 2);
        let fetched = avi_chunk_find(&root, AVIFOURCC_INDX, 1, false).expect("fetched subindex");
        match &fetched.kind {
            AviChunkKind::Indx(idx) => {
                assert_eq!(idx.i_indextype, AVI_INDEX_OF_CHUNKS);
                assert_eq!(idx.i_baseoffset, 1024);
                assert!(matches!(
                    &idx.idx,
                    AviIndxEntries::Std(v) if v.len() == 1 && v[0].i_offset == 128 && v[0].i_size == 2048
                ));
            }
            other => panic!("unexpected fetched chunk: {other:?}"),
        }
    }

    #[test]
    fn parse_auds_strf_vprp_dmlh_and_field_indx() {
        let mut strh_auds = [0u8; 48];
        strh_auds[0..4].copy_from_slice(&AVIFOURCC_AUDS.to_bytes());
        let mut wf_bytes = [0u8; 20];
        wf_bytes[0..2].copy_from_slice(&0x0001u16.to_le_bytes()); // PCM
        wf_bytes[2..4].copy_from_slice(&2u16.to_le_bytes()); // stereo
        wf_bytes[4..8].copy_from_slice(&48000u32.to_le_bytes());
        wf_bytes[14..16].copy_from_slice(&16u16.to_le_bytes());
        wf_bytes[16..18].copy_from_slice(&2u16.to_le_bytes()); // cbSize
        wf_bytes[18..20].copy_from_slice(&[0xAA, 0xBB]);

        let mut vprp_payload = [0u8; 36 + 64];
        vprp_payload[20..24].copy_from_slice(&0x0010_0009u32.to_le_bytes()); // 16:9
        vprp_payload[24..28].copy_from_slice(&1920u32.to_le_bytes());
        vprp_payload[28..32].copy_from_slice(&1080u32.to_le_bytes());
        vprp_payload[32..36].copy_from_slice(&1u32.to_le_bytes());
        vprp_payload[36..40].copy_from_slice(&1080u32.to_le_bytes());

        let dmlh_payload = 9000u32.to_le_bytes();

        let mut field_indx = Vec::new();
        field_indx.extend_from_slice(&3i16.to_le_bytes());
        field_indx.push(AVI_INDEX_2FIELD);
        field_indx.push(AVI_INDEX_OF_CHUNKS);
        field_indx.extend_from_slice(&1u32.to_le_bytes());
        field_indx.extend_from_slice(&vlc_fourcc(b'0', b'0', b'd', b'c').to_bytes());
        field_indx.extend_from_slice(&0u64.to_le_bytes());
        field_indx.extend_from_slice(&0u32.to_le_bytes());
        field_indx.extend_from_slice(&100u32.to_le_bytes());
        field_indx.extend_from_slice(&500u32.to_le_bytes());
        field_indx.extend_from_slice(&350u32.to_le_bytes());

        let mut body = Vec::new();
        body.extend_from_slice(&make_chunk(AVIFOURCC_STRH, &strh_auds));
        body.extend_from_slice(&make_chunk(AVIFOURCC_STRF, &wf_bytes));
        body.extend_from_slice(&make_chunk(AVIFOURCC_VPRP, &vprp_payload));
        body.extend_from_slice(&make_chunk(AVIFOURCC_DMLH, &dmlh_payload));
        body.extend_from_slice(&make_chunk(AVIFOURCC_INDX, &field_indx));

        let strl = make_list(AVIFOURCC_LIST, AVIFOURCC_STRL, &body);
        let mut cursor = Cursor::new(strl);
        let parsed = avi_chunk_read(&mut cursor, 1, None).expect("parse strl");

        let strf = avi_chunk_find(&parsed, AVIFOURCC_STRF, 0, false).expect("auds strf");
        match &strf.kind {
            AviChunkKind::Strf(AviChunkStrf::Auds(a)) => {
                let wf = a.wf.as_ref().expect("wf");
                assert_eq!(wf.n_channels, 2);
                assert_eq!(wf.n_samples_per_sec, 48000);
                assert_eq!(wf.extra_data, vec![0xAA, 0xBB]);
            }
            other => panic!("unexpected auds strf: {other:?}"),
        }

        let vprp = avi_chunk_find(&parsed, AVIFOURCC_VPRP, 0, false).expect("vprp");
        assert!(matches!(
            &vprp.kind,
            AviChunkKind::Vprp(v) if v.i_frame_width_in_pixels == 1920 && v.field_info[0].i_compressed_bm_height == 1080
        ));

        let dmlh = avi_chunk_find(&parsed, AVIFOURCC_DMLH, 0, false).expect("dmlh");
        assert!(matches!(
            &dmlh.kind,
            AviChunkKind::Dmlh(d) if d.dw_total_frames == 9000
        ));

        let indx = avi_chunk_find(&parsed, AVIFOURCC_INDX, 0, false).expect("field indx");
        assert!(matches!(
            &indx.kind,
            AviChunkKind::Indx(AviChunkIndx { idx: AviIndxEntries::Field(f), .. })
                if f.len() == 1 && f[0].i_offsetfield2 == 350
        ));
    }
}
