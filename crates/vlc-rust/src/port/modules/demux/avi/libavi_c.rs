//! Pure-Rust port of `videolan/vlc` `modules/demux/avi/libavi.c` (and its
//! companion definitions from `modules/demux/avi/libavi.h`).
//!
//! Upstream provenance:
//! - File: `modules/demux/avi/libavi.c`
//! - Copyright (C) 2001-2003 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: LGPL-2.1-or-later

use crate::prelude::*;
use std::fmt;

/// Maximum nesting depth of RIFF/LIST chunks (`AVI_MAX_DEPTH`).
pub const AVI_MAX_DEPTH: u32 = 32;

/// Maximum chunk buffer size accepted by `AVI_READCHUNK_ENTER` (100 MB).
pub const AVI_MAX_CHUNK_READ_SIZE: u64 = 100_000_000;

/// Maximum number of AVI streams (`AVIF_MAX_STREAMS`).
pub const AVIF_MAX_STREAMS: usize = 100;

/// Maximum palette entries retained in `VLC_BITMAPINFO` (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: u32 = 256;

/// Size of the fixed `WAVEFORMATEX` header in bytes.
pub const WAVEFORMATEX_SIZE: usize = 18;

/// Size of the fixed `VLC_BITMAPINFOHEADER` in bytes.
pub const BITMAPINFOHEADER_SIZE: usize = 40;

/// PCM wave format tag (`WAVE_FORMAT_PCM`).
pub const WAVE_FORMAT_PCM: u16 = 0x0001;

/// Extensible wave format tag (`WAVE_FORMAT_EXTENSIBLE`).
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

// Flags for use in `dwFlags` in `AVIFileHdr` (`avih`).
pub const AVIF_HASINDEX: u32 = 0x0000_0010;
pub const AVIF_MUSTUSEINDEX: u32 = 0x0000_0020;
pub const AVIF_ISINTERLEAVED: u32 = 0x0000_0100;
pub const AVIF_TRUSTCKTYPE: u32 = 0x0000_0800;
pub const AVIF_WASCAPTUREFILE: u32 = 0x0001_0000;
pub const AVIF_COPYRIGHTED: u32 = 0x0002_0000;

// Flags for `idx1` index entries.
pub const AVIIF_LIST: u32 = 0x0000_0001;
pub const AVIIF_KEYFRAME: u32 = 0x0000_0010;
pub const AVIIF_NOTIME: u32 = 0x0000_0100;
pub const AVIIF_COMPUSE: u32 = 0x0FFF_0000;
pub const AVIIF_FIXKEYFRAME: u32 = 0x0000_1000;

// Special non-fatal / sentinel chunk read codes.
pub const AVI_ZEROSIZED_CHUNK: u8 = 0xFF;
pub const AVI_ZERO_FOURCC: u8 = 0xFE;

// OpenDML `indx` type/subtype constants.
pub const AVI_INDEX_OF_INDEXES: u8 = 0x00;
pub const AVI_INDEX_OF_CHUNKS: u8 = 0x01;
pub const AVI_INDEX_IS_DATA: u8 = 0x80;
pub const AVI_INDEX_2FIELD: u8 = 0x01;

// Helper for FourCC constants.
const fn fcc(b: &[u8; 4]) -> VlcFourcc {
    VlcFourcc::from_bytes(*b)
}

// RIFF / AVI container FourCCs.
pub const AVIFOURCC_RIFF: VlcFourcc = fcc(b"RIFF");
pub const AVIFOURCC_ON2: VlcFourcc = fcc(b"ON2 ");
pub const AVIFOURCC_LIST: VlcFourcc = fcc(b"LIST");
pub const AVIFOURCC_JUNK: VlcFourcc = fcc(b"JUNK");
pub const AVIFOURCC_AVI: VlcFourcc = fcc(b"AVI ");
pub const AVIFOURCC_AVIX: VlcFourcc = fcc(b"AVIX");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_ON2f: VlcFourcc = fcc(b"ON2f");
pub const AVIFOURCC_WAVE: VlcFourcc = fcc(b"WAVE");
pub const AVIFOURCC_INFO: VlcFourcc = fcc(b"INFO");

#[allow(non_upper_case_globals)]
pub const AVIFOURCC_avih: VlcFourcc = fcc(b"avih");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_ON2h: VlcFourcc = fcc(b"ON2h");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_hdrl: VlcFourcc = fcc(b"hdrl");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_movi: VlcFourcc = fcc(b"movi");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_idx1: VlcFourcc = fcc(b"idx1");

#[allow(non_upper_case_globals)]
pub const AVIFOURCC_strl: VlcFourcc = fcc(b"strl");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_strh: VlcFourcc = fcc(b"strh");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_strf: VlcFourcc = fcc(b"strf");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_strd: VlcFourcc = fcc(b"strd");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_strn: VlcFourcc = fcc(b"strn");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_indx: VlcFourcc = fcc(b"indx");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_vprp: VlcFourcc = fcc(b"vprp");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_dmlh: VlcFourcc = fcc(b"dmlh");

#[allow(non_upper_case_globals)]
pub const AVIFOURCC_rec: VlcFourcc = fcc(b"rec ");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_auds: VlcFourcc = fcc(b"auds");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_vids: VlcFourcc = fcc(b"vids");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_txts: VlcFourcc = fcc(b"txts");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_mids: VlcFourcc = fcc(b"mids");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_iavs: VlcFourcc = fcc(b"iavs");
#[allow(non_upper_case_globals)]
pub const AVIFOURCC_ivas: VlcFourcc = fcc(b"ivas");

// INFO metadata FourCCs.
pub const AVIFOURCC_IARL: VlcFourcc = fcc(b"IARL");
pub const AVIFOURCC_IART: VlcFourcc = fcc(b"IART");
pub const AVIFOURCC_ICMS: VlcFourcc = fcc(b"ICMS");
pub const AVIFOURCC_ICMT: VlcFourcc = fcc(b"ICMT");
pub const AVIFOURCC_ICOP: VlcFourcc = fcc(b"ICOP");
pub const AVIFOURCC_ICRD: VlcFourcc = fcc(b"ICRD");
pub const AVIFOURCC_ICRP: VlcFourcc = fcc(b"ICRP");
pub const AVIFOURCC_IDIM: VlcFourcc = fcc(b"IDIM");
pub const AVIFOURCC_IDPI: VlcFourcc = fcc(b"IDPI");
pub const AVIFOURCC_IENG: VlcFourcc = fcc(b"IENG");
pub const AVIFOURCC_IGNR: VlcFourcc = fcc(b"IGNR");
pub const AVIFOURCC_ISGN: VlcFourcc = fcc(b"ISGN");
pub const AVIFOURCC_IKEY: VlcFourcc = fcc(b"IKEY");
pub const AVIFOURCC_ILGT: VlcFourcc = fcc(b"ILGT");
pub const AVIFOURCC_IMED: VlcFourcc = fcc(b"IMED");
pub const AVIFOURCC_INAM: VlcFourcc = fcc(b"INAM");
pub const AVIFOURCC_IPLT: VlcFourcc = fcc(b"IPLT");
pub const AVIFOURCC_IPRD: VlcFourcc = fcc(b"IPRD");
pub const AVIFOURCC_ISBJ: VlcFourcc = fcc(b"ISBJ");
pub const AVIFOURCC_ISFT: VlcFourcc = fcc(b"ISFT");
pub const AVIFOURCC_ISHP: VlcFourcc = fcc(b"ISHP");
pub const AVIFOURCC_ISRC: VlcFourcc = fcc(b"ISRC");
pub const AVIFOURCC_ISRF: VlcFourcc = fcc(b"ISRF");
pub const AVIFOURCC_ITCH: VlcFourcc = fcc(b"ITCH");
pub const AVIFOURCC_ISMP: VlcFourcc = fcc(b"ISMP");
pub const AVIFOURCC_IDIT: VlcFourcc = fcc(b"IDIT");
pub const AVIFOURCC_ILNG: VlcFourcc = fcc(b"ILNG");
pub const AVIFOURCC_IRTD: VlcFourcc = fcc(b"IRTD");
pub const AVIFOURCC_IWEB: VlcFourcc = fcc(b"IWEB");
pub const AVIFOURCC_IPRT: VlcFourcc = fcc(b"IPRT");
pub const AVIFOURCC_IWRI: VlcFourcc = fcc(b"IWRI");
pub const AVIFOURCC_IPRO: VlcFourcc = fcc(b"IPRO");
pub const AVIFOURCC_ICNM: VlcFourcc = fcc(b"ICNM");
pub const AVIFOURCC_IPDS: VlcFourcc = fcc(b"IPDS");
pub const AVIFOURCC_IEDT: VlcFourcc = fcc(b"IEDT");
pub const AVIFOURCC_ICDS: VlcFourcc = fcc(b"ICDS");
pub const AVIFOURCC_IMUS: VlcFourcc = fcc(b"IMUS");
pub const AVIFOURCC_ISTD: VlcFourcc = fcc(b"ISTD");
pub const AVIFOURCC_IDST: VlcFourcc = fcc(b"IDST");
pub const AVIFOURCC_ICNT: VlcFourcc = fcc(b"ICNT");
pub const AVIFOURCC_ISTR: VlcFourcc = fcc(b"ISTR");
pub const AVIFOURCC_IFRM: VlcFourcc = fcc(b"IFRM");

pub const AVIFOURCC_IAS1: VlcFourcc = fcc(b"IAS1");
pub const AVIFOURCC_IAS2: VlcFourcc = fcc(b"IAS2");
pub const AVIFOURCC_IAS3: VlcFourcc = fcc(b"IAS3");
pub const AVIFOURCC_IAS4: VlcFourcc = fcc(b"IAS4");
pub const AVIFOURCC_IAS5: VlcFourcc = fcc(b"IAS5");
pub const AVIFOURCC_IAS6: VlcFourcc = fcc(b"IAS6");
pub const AVIFOURCC_IAS7: VlcFourcc = fcc(b"IAS7");
pub const AVIFOURCC_IAS8: VlcFourcc = fcc(b"IAS8");
pub const AVIFOURCC_IAS9: VlcFourcc = fcc(b"IAS9");

// TwoCC stream data chunk suffixes.
pub const AVITWOCC_WB: [u8; 2] = *b"wb";
pub const AVITWOCC_DB: [u8; 2] = *b"db";
pub const AVITWOCC_DC: [u8; 2] = *b"dc";
pub const AVITWOCC_PC: [u8; 2] = *b"pc";
pub const AVITWOCC_AC: [u8; 2] = *b"AC";
pub const AVITWOCC_TX: [u8; 2] = *b"tx";
pub const AVITWOCC_SB: [u8; 2] = *b"sb";

// Codec FourCCs from `libavi.h`.
pub const FOURCC_DXSB: VlcFourcc = fcc(b"DXSB");
pub const FOURCC_XVID: VlcFourcc = fcc(b"XVID");
pub const FOURCC_DVSD: VlcFourcc = fcc(b"dvsd");
pub const FOURCC_DVHD: VlcFourcc = fcc(b"dvhd");
pub const FOURCC_DVSL: VlcFourcc = fcc(b"dvsl");
pub const FOURCC_DV25: VlcFourcc = fcc(b"dv25");
pub const FOURCC_DV50: VlcFourcc = fcc(b"dv50");
pub const QNAP_FCC_W264: VlcFourcc = fcc(b"w264");
pub const QNAP_FCC_Q264_LOWER: VlcFourcc = fcc(b"q264");
pub const QNAP_FCC_Q264_UPPER: VlcFourcc = fcc(b"Q264");
pub const QNAP_FCC_WMP4: VlcFourcc = fcc(b"wMP4");
pub const QNAP_FCC_QMP4_LOWER: VlcFourcc = fcc(b"qMP4");
pub const QNAP_FCC_QMP4_UPPER: VlcFourcc = fcc(b"QMP4");
pub const QNAP_FCC_WIVG: VlcFourcc = fcc(b"wIVG");
pub const QNAP_FCC_QIVG_LOWER: VlcFourcc = fcc(b"qIVG");
pub const QNAP_FCC_QIVG_UPPER: VlcFourcc = fcc(b"QIVG");

pub const AVIFOURCC_ROOT: VlcFourcc = fcc(b"root");

/// Rounds `x` up to the next even integer (`__EVEN(x)` in `libavi.c`).
#[inline]
pub const fn avi_even(x: u64) -> Option<u64> {
    match x.checked_add(1) {
        Some(v) => Some(v & !1u64),
        None => None,
    }
}

/// Reads a 4-byte FourCC from a byte slice (`GetFOURCC`).
#[inline]
pub fn get_fourcc(buf: &[u8]) -> Option<VlcFourcc> {
    if buf.len() < 4 {
        return None;
    }
    Some(VlcFourcc::from_bytes([buf[0], buf[1], buf[2], buf[3]]))
}

/// Outcome of reading an AVI chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AviReadError {
    /// Zero-sized `strd` chunk (`AVI_ZEROSIZED_CHUNK`).
    ZeroSizedChunk,
    /// Null FourCC chunk `0x00000000` (`AVI_ZERO_FOURCC`).
    ZeroFourcc,
    /// Standard VLC error (`VLC_EGENERIC` / `VLC_ENOMEM` / I/O error).
    Vlc(VlcError),
}

impl From<VlcError> for AviReadError {
    fn from(err: VlcError) -> Self {
        Self::Vlc(err)
    }
}

impl fmt::Display for AviReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroSizedChunk => write!(f, "zero-sized AVI chunk"),
            Self::ZeroFourcc => write!(f, "null FourCC chunk"),
            Self::Vlc(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AviReadError {}

/// Stream abstraction mirroring VLC's `stream_t` operations needed by `libavi.c`.
pub trait AviStream {
    fn tell(&self) -> u64;
    fn size(&self) -> Option<u64>;
    fn can_seek(&self) -> bool;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Discards `len` bytes from the stream (`vlc_stream_Read(s, NULL, len)`).
    fn skip(&mut self, len: u64) -> VlcResult<u64> {
        let mut remaining = len;
        let mut scratch = [0u8; 4096];
        let mut skipped = 0u64;
        while remaining > 0 {
            let chunk = remaining.min(scratch.len() as u64) as usize;
            let n = self.read(&mut scratch[..chunk])?;
            if n == 0 {
                break;
            }
            skipped += n as u64;
            remaining -= n as u64;
        }
        Ok(skipped)
    }
}

/// In-memory `AviStream` backed by an immutable byte slice, useful for parsing and tests.
#[derive(Debug, Clone)]
pub struct SliceAviStream<'a> {
    data: &'a [u8],
    pos: usize,
    seekable: bool,
}

impl<'a> SliceAviStream<'a> {
    pub fn new(data: &'a [u8], seekable: bool) -> Self {
        Self {
            data,
            pos: 0,
            seekable,
        }
    }
}

impl<'a> AviStream for SliceAviStream<'a> {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(pos)
            .map_err(|_| VlcError::InvalidArg("seek position overflows usize".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos = target;
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let available = self.data.len().saturating_sub(self.pos);
        let take = len.min(available);
        Ok(self.data[self.pos..self.pos + take].to_vec())
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let available = self.data.len().saturating_sub(self.pos);
        let take = buf.len().min(available);
        buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
        self.pos += take;
        Ok(take)
    }
}

/// Common header fields shared by every AVI chunk (`avi_chunk_common_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkCommon {
    pub fourcc: VlcFourcc,
    pub size: u64,
    pub pos: u64,
    pub depth: u32,
}

impl AviChunkCommon {
    /// Total on-disk byte size including the 8-byte header and even padding (`AVI_ChunkSize`).
    pub fn chunk_size(&self) -> Option<u64> {
        avi_even(self.size)?.checked_add(8)
    }

    /// Byte offset immediately following this chunk (`AVI_ChunkEnd`).
    pub fn chunk_end(&self) -> Option<u64> {
        self.pos.checked_add(self.chunk_size()?)
    }
}

/// Legacy `idx1` entry (`idx1_entry_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Idx1Entry {
    pub fourcc: VlcFourcc,
    pub flags: u32,
    pub pos: u32,
    pub length: u32,
}

/// `idx1` chunk payload (`avi_chunk_idx1_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkIdx1 {
    pub entries: Vec<Idx1Entry>,
}

/// Main AVI header `avih` (`avi_chunk_avih_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AviChunkAvih {
    pub microsec_per_frame: u32,
    pub max_bytes_per_sec: u32,
    pub reserved1: u32,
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

/// Stream header `strh` (`avi_chunk_strh_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AviChunkStrh {
    pub stream_type: VlcFourcc,
    pub handler: VlcFourcc,
    pub flags: u32,
    pub reserved1: u32,
    pub initial_frames: u32,
    pub scale: u32,
    pub rate: u32,
    pub start: u32,
    pub length: u32,
    pub suggested_buffer_size: u32,
    pub quality: u32,
    pub sample_size: u32,
}

/// Audio stream format `WAVEFORMATEX` (`strf` for `auds`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
    pub extra_data: Vec<u8>,
}

/// Video stream format `VLC_BITMAPINFOHEADER` (`strf` for `vids`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcBitmapInfoHeader {
    pub size: u32,
    pub width: u32,
    pub height: u32,
    pub planes: u16,
    pub bit_count: u16,
    pub compression: VlcFourcc,
    pub size_image: u32,
    pub x_pels_per_meter: u32,
    pub y_pels_per_meter: u32,
    pub clr_used: u32,
    pub clr_important: u32,
    /// Trailing color palette or codec extra bytes.
    pub extra_data: Vec<u8>,
}

/// Stream format `strf` (`avi_chunk_strf_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AviChunkStrf {
    Audio {
        cat: EsCategory,
        wf: WaveFormatEx,
    },
    Video {
        cat: EsCategory,
        bih: VlcBitmapInfoHeader,
    },
    Other {
        cat: EsCategory,
    },
}

impl AviChunkStrf {
    pub fn category(&self) -> EsCategory {
        match self {
            Self::Audio { cat, .. } | Self::Video { cat, .. } | Self::Other { cat } => *cat,
        }
    }
}

/// Codec additional header data `strd` (`avi_chunk_strd_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkStrd {
    pub data: Vec<u8>,
}

/// OpenDML video field info entry inside `vprp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VprpFieldInfo {
    pub compressed_bm_height: u32,
    pub compressed_bm_width: u32,
    pub valid_bm_height: u32,
    pub valid_bm_width: u32,
    pub valid_bm_x_offset: u32,
    pub valid_bm_y_offset: u32,
    pub video_x_offset_in_t: u32,
    pub video_y_valid_start_line: u32,
}

/// OpenDML video properties header `vprp` (`avi_chunk_vprp_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
    pub field_info: [VprpFieldInfo; 2],
}

/// OpenDML extended header `dmlh` (`avi_chunk_dmlh_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AviChunkDmlh {
    pub total_frames: u32,
}

/// Standard OpenDML index entry (`indx_std_entry_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IndxStdEntry {
    pub offset: u32,
    pub size: u32,
}

/// Fielded OpenDML index entry (`indx_field_entry_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IndxFieldEntry {
    pub offset: u32,
    pub size: u32,
    pub offset_field2: u32,
}

/// Super-index OpenDML entry (`indx_super_entry_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IndxSuperEntry {
    pub offset: u64,
    pub size: u32,
    pub duration: u32,
}

/// OpenDML `indx` index entries variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AviIndxData {
    None,
    Std(Vec<IndxStdEntry>),
    Field(Vec<IndxFieldEntry>),
    Super(Vec<IndxSuperEntry>),
}

impl Default for AviIndxData {
    fn default() -> Self {
        Self::None
    }
}

/// OpenDML index chunk `indx` (`avi_chunk_indx_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkIndx {
    pub longs_per_entry: i16,
    pub index_subtype: i8,
    pub index_type: i8,
    pub entries_in_use: u32,
    pub id: u32,
    pub base_offset: u64,
    pub idx: AviIndxData,
}

/// Metadata/stream-name string chunk (`avi_chunk_STRING_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AviChunkString {
    pub str_type: String,
    pub text: String,
}

/// Parsed payload of an `AviChunk` (`union avi_chunk_u`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AviChunkPayload {
    List { list_type: VlcFourcc },
    Avih(AviChunkAvih),
    Strh(AviChunkStrh),
    Strf(AviChunkStrf),
    Strd(AviChunkStrd),
    Idx1(AviChunkIdx1),
    Indx(AviChunkIndx),
    Vprp(AviChunkVprp),
    Dmlh(AviChunkDmlh),
    String(AviChunkString),
    Skipped,
}

/// An AVI RIFF chunk node and its parsed children (`avi_chunk_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AviChunk {
    pub common: AviChunkCommon,
    pub payload: AviChunkPayload,
    pub children: Vec<AviChunk>,
}

impl AviChunk {
    pub fn new(common: AviChunkCommon, payload: AviChunkPayload) -> Self {
        Self {
            common,
            payload,
            children: Vec::new(),
        }
    }

    pub fn list_type(&self) -> Option<VlcFourcc> {
        match self.payload {
            AviChunkPayload::List { list_type } => Some(list_type),
            _ => None,
        }
    }
}

/// Lookup table mapping INFO / `strn` FourCCs to human-readable labels (`AVI_strz_type`).
pub const AVI_STRZ_TYPE: &[(VlcFourcc, &str)] = &[
    (AVIFOURCC_IARL, "Archive location"),
    (AVIFOURCC_IART, "Artist"),
    (AVIFOURCC_ICMS, "Commisioned"),
    (AVIFOURCC_ICMT, "Comments"),
    (AVIFOURCC_ICOP, "Copyright"),
    (AVIFOURCC_ICRD, "Creation date"),
    (AVIFOURCC_ICRP, "Cropped"),
    (AVIFOURCC_IDIM, "Dimensions"),
    (AVIFOURCC_IDPI, "Dots per inch"),
    (AVIFOURCC_IENG, "Engineer"),
    (AVIFOURCC_IGNR, "Genre"),
    (AVIFOURCC_ISGN, "Secondary Genre"),
    (AVIFOURCC_IKEY, "Keywords"),
    (AVIFOURCC_ILGT, "Lightness"),
    (AVIFOURCC_IMED, "Medium"),
    (AVIFOURCC_INAM, "Name"),
    (AVIFOURCC_IPLT, "Palette setting"),
    (AVIFOURCC_IPRD, "Product"),
    (AVIFOURCC_ISBJ, "Subject"),
    (AVIFOURCC_ISFT, "Software"),
    (AVIFOURCC_ISHP, "Sharpness"),
    (AVIFOURCC_ISRC, "Source"),
    (AVIFOURCC_ISRF, "Source form"),
    (AVIFOURCC_ITCH, "Technician"),
    (AVIFOURCC_ISMP, "Time code"),
    (AVIFOURCC_IDIT, "Digitalization time"),
    (AVIFOURCC_IWRI, "Writer"),
    (AVIFOURCC_IPRO, "Producer"),
    (AVIFOURCC_ICNM, "Cinematographer"),
    (AVIFOURCC_IPDS, "Production designer"),
    (AVIFOURCC_IEDT, "Editor"),
    (AVIFOURCC_ICDS, "Costume designer"),
    (AVIFOURCC_IMUS, "Music"),
    (AVIFOURCC_ISTD, "Production studio"),
    (AVIFOURCC_IDST, "Distributor"),
    (AVIFOURCC_ICNT, "Country"),
    (AVIFOURCC_ISTR, "Starring"),
    (AVIFOURCC_IFRM, "Total number of parts"),
    (AVIFOURCC_strn, "Stream name"),
    (AVIFOURCC_IAS1, "First Language"),
    (AVIFOURCC_IAS2, "Second Language"),
    (AVIFOURCC_IAS3, "Third Language"),
    (AVIFOURCC_IAS4, "Fourth Language"),
    (AVIFOURCC_IAS5, "Fifth Language"),
    (AVIFOURCC_IAS6, "Sixth Language"),
    (AVIFOURCC_IAS7, "Seventh Language"),
    (AVIFOURCC_IAS8, "Eighth Language"),
    (AVIFOURCC_IAS9, "Ninth Language"),
];

/// Returns the descriptive string label for an `strz` FourCC (`AVI_strz_type`).
pub fn avi_strz_type_name(fourcc: VlcFourcc) -> &'static str {
    for &(fcc_entry, label) in AVI_STRZ_TYPE {
        if fcc_entry == fourcc {
            return label;
        }
    }
    "???"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChunkKind {
    List,
    Avih,
    Strh,
    Strf,
    Strd,
    Idx1,
    Indx,
    Vprp,
    Nothing,
    Dmlh,
    Strz,
}

fn avi_chunk_kind_find(fourcc: VlcFourcc) -> Option<ChunkKind> {
    match fourcc {
        AVIFOURCC_RIFF | AVIFOURCC_ON2 | AVIFOURCC_LIST => Some(ChunkKind::List),
        AVIFOURCC_avih | AVIFOURCC_ON2h => Some(ChunkKind::Avih),
        AVIFOURCC_strh => Some(ChunkKind::Strh),
        AVIFOURCC_strf => Some(ChunkKind::Strf),
        AVIFOURCC_strd => Some(ChunkKind::Strd),
        AVIFOURCC_idx1 => Some(ChunkKind::Idx1),
        AVIFOURCC_indx => Some(ChunkKind::Indx),
        AVIFOURCC_vprp => Some(ChunkKind::Vprp),
        AVIFOURCC_JUNK => Some(ChunkKind::Nothing),
        AVIFOURCC_dmlh => Some(ChunkKind::Dmlh),
        AVIFOURCC_IARL | AVIFOURCC_IART | AVIFOURCC_ICMS | AVIFOURCC_ICMT | AVIFOURCC_ICOP
        | AVIFOURCC_ICRD | AVIFOURCC_ICRP | AVIFOURCC_IDIM | AVIFOURCC_IDPI | AVIFOURCC_IENG
        | AVIFOURCC_IGNR | AVIFOURCC_ISGN | AVIFOURCC_IKEY | AVIFOURCC_ILGT | AVIFOURCC_IMED
        | AVIFOURCC_INAM | AVIFOURCC_IPLT | AVIFOURCC_IPRD | AVIFOURCC_ISBJ | AVIFOURCC_ISFT
        | AVIFOURCC_ISHP | AVIFOURCC_ISRC | AVIFOURCC_ISRF | AVIFOURCC_ITCH | AVIFOURCC_ISMP
        | AVIFOURCC_IDIT | AVIFOURCC_ILNG | AVIFOURCC_IRTD | AVIFOURCC_IWEB | AVIFOURCC_IPRT
        | AVIFOURCC_IWRI | AVIFOURCC_IPRO | AVIFOURCC_ICNM | AVIFOURCC_IPDS | AVIFOURCC_IEDT
        | AVIFOURCC_ICDS | AVIFOURCC_IMUS | AVIFOURCC_ISTD | AVIFOURCC_IDST | AVIFOURCC_ICNT
        | AVIFOURCC_ISTR | AVIFOURCC_IFRM | AVIFOURCC_IAS1 | AVIFOURCC_IAS2 | AVIFOURCC_IAS3
        | AVIFOURCC_IAS4 | AVIFOURCC_IAS5 | AVIFOURCC_IAS6 | AVIFOURCC_IAS7 | AVIFOURCC_IAS8
        | AVIFOURCC_IAS9 | AVIFOURCC_strn => Some(ChunkKind::Strz),
        _ => None,
    }
}

/// Safe little-endian cursor over an in-memory chunk buffer.
struct ChunkCursor<'a> {
    data: &'a [u8],
    offset: usize,
}

impl<'a> ChunkCursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    fn read_bytes(&mut self, n: usize) -> Result<&'a [u8], AviReadError> {
        if self.remaining() < n {
            return Err(AviReadError::Vlc(VlcError::Generic(
                "truncated AVI chunk".into(),
            )));
        }
        let slice = &self.data[self.offset..self.offset + n];
        self.offset += n;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, AviReadError> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_u16_le(&mut self) -> Result<u16, AviReadError> {
        let b = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32_le(&mut self) -> Result<u32, AviReadError> {
        let b = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u64_le(&mut self) -> Result<u64, AviReadError> {
        let b = self.read_bytes(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_fourcc(&mut self) -> Result<VlcFourcc, AviReadError> {
        let b = self.read_bytes(4)?;
        Ok(VlcFourcc::from_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// Parent metadata passed down during recursive chunk parsing.
#[derive(Debug, Clone, Copy)]
struct ParentCtx<'a> {
    common: &'a AviChunkCommon,
    /// True iff `common` is a direct child of `root` (depth == 1).
    is_root_child: bool,
}

fn avi_chunk_read_common(
    s: &mut dyn AviStream,
    parent: Option<ParentCtx<'_>>,
    depth: u32,
) -> Result<AviChunkCommon, AviReadError> {
    let pos = s.tell();
    let peek = s.peek(8)?;
    if peek.len() < 8 {
        return Err(AviReadError::Vlc(VlcError::Generic(format!(
            "cannot peek 8 bytes at {pos}"
        ))));
    }

    let fourcc = get_fourcc(&peek[0..4]).ok_or_else(|| {
        AviReadError::Vlc(VlcError::Generic("failed to decode FourCC".into()))
    })?;
    let size = u32::from_le_bytes([peek[4], peek[5], peek[6], peek[7]]) as u64;

    if size >= u64::MAX - 8 || pos > u64::MAX - 8 {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "chunk size/pos overflow".into(),
        )));
    }
    let even_sz = avi_even(size).ok_or_else(|| {
        AviReadError::Vlc(VlcError::Generic("chunk size overflow".into()))
    })?;
    if u64::MAX - pos - 8 < even_sz {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "chunk end overflow".into(),
        )));
    }

    let common = AviChunkCommon {
        fourcc,
        size,
        pos,
        depth,
    };

    if let Some(p) = parent {
        let chk_end = common.chunk_end().ok_or_else(|| {
            AviReadError::Vlc(VlcError::Generic("chunk end overflow".into()))
        })?;
        let parent_end = p.common.chunk_end().ok_or_else(|| {
            AviReadError::Vlc(VlcError::Generic("parent end overflow".into()))
        })?;
        if chk_end > parent_end {
            // Root > RIFF only is allowed to exceed its declared parent size.
            if p.common.fourcc != AVIFOURCC_RIFF || !p.is_root_child {
                return Err(AviReadError::Vlc(VlcError::Generic(format!(
                    "chunk {fourcc} does not fit into parent {parent_end}"
                ))));
            }
        }
    }

    Ok(common)
}

fn avi_goto_next_chunk(s: &mut dyn AviStream, common: &AviChunkCommon) -> Result<(), AviReadError> {
    let offset = common.chunk_end().ok_or_else(|| {
        AviReadError::Vlc(VlcError::Generic("chunk end overflow".into()))
    })?;
    if s.can_seek() {
        return Ok(s.seek(offset)?);
    }
    let cur = s.tell();
    if offset < cur {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "negative skip offset in non-seekable stream".into(),
        )));
    }
    let to_skip = offset - cur;
    let skipped = s.skip(to_skip)?;
    if skipped != to_skip {
        return Err(AviReadError::Vlc(VlcError::Eof));
    }
    Ok(())
}

fn avi_next_chunk(
    s: &mut dyn AviStream,
    common: Option<&AviChunkCommon>,
) -> Result<(), AviReadError> {
    match common {
        Some(c) => avi_goto_next_chunk(s, c),
        None => {
            let chk = avi_chunk_read_common(s, None, 0)?;
            avi_goto_next_chunk(s, &chk)
        }
    }
}

fn enter_chunk_payload(
    s: &mut dyn AviStream,
    common: &AviChunkCommon,
) -> Result<Vec<u8>, AviReadError> {
    let total = common.chunk_size().ok_or_else(|| {
        AviReadError::Vlc(VlcError::Generic("Invalid chunk size ignored".into()))
    })?;
    if total > AVI_MAX_CHUNK_READ_SIZE {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "Invalid chunk size ignored".into(),
        )));
    }
    let total_usize = total as usize;
    let mut buf = vec![0u8; total_usize];
    let mut filled = 0usize;
    while filled < total_usize {
        let n = s.read(&mut buf[filled..])?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    if filled < total_usize {
        return Err(AviReadError::Vlc(VlcError::Eof));
    }
    Ok(buf)
}

fn avi_chunk_read_list(
    s: &mut dyn AviStream,
    mut common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    if common.size > 0 && common.size < 4 {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "empty list chunk".into(),
        )));
    }

    let peek = s.peek(12)?;
    if peek.len() < 12 {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "unexpected end of file while reading list chunk".into(),
        )));
    }

    let seekable = s.can_seek();
    let mut list_type = get_fourcc(&peek[8..12]).ok_or_else(|| {
        AviReadError::Vlc(VlcError::Generic("failed to read list type".into()))
    })?;

    // Fixed for ON2 hack.
    if common.fourcc == AVIFOURCC_ON2 && list_type == AVIFOURCC_ON2f {
        common.fourcc = AVIFOURCC_RIFF;
        list_type = AVIFOURCC_AVI;
    }

    if common.fourcc == AVIFOURCC_LIST && list_type == AVIFOURCC_movi {
        if !seekable {
            return Ok(AviChunk::new(common, AviChunkPayload::List { list_type }));
        }
        avi_next_chunk(s, Some(&common))?;
        return Ok(AviChunk::new(common, AviChunkPayload::List { list_type }));
    }

    if s.skip(12)? != 12 {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "cannot enter chunk".into(),
        )));
    }

    let mut container = AviChunk::new(common, AviChunkPayload::List { list_type });
    let mut last_err: Option<AviReadError> = None;

    loop {
        let parent_ctx = ParentCtx {
            common: &container.common,
            is_root_child: container.common.depth == 1,
        };
        match avi_chunk_read_with_siblings(s, Some(parent_ctx), &mut container.children) {
            Ok(child) => {
                last_err = None;
                let stop_movi = child.common.fourcc == AVIFOURCC_LIST
                    && child.list_type() == Some(AVIFOURCC_movi)
                    && (!seekable || child.common.size == 0);
                container.children.push(child);

                if container.common.size > 0 {
                    if let Some(end) = container.common.chunk_end() {
                        if s.tell() >= end {
                            break;
                        }
                    }
                }
                if stop_movi {
                    break;
                }
            }
            Err(AviReadError::ZeroSizedChunk) => {
                last_err = Some(AviReadError::ZeroSizedChunk);
                if container.common.size > 0 {
                    if let Some(end) = container.common.chunk_end() {
                        if s.tell() >= end {
                            break;
                        }
                    }
                }
            }
            Err(err) => {
                last_err = Some(err);
                break;
            }
        }
    }

    if matches!(
        last_err,
        Some(AviReadError::ZeroFourcc) | Some(AviReadError::ZeroSizedChunk)
    ) {
        avi_goto_next_chunk(s, &container.common)?;
    }

    Ok(container)
}

fn avi_chunk_read_avih(
    s: &mut dyn AviStream,
    mut common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    let mut cur = ChunkCursor::new(&raw[8..]);

    common.fourcc = AVIFOURCC_avih;
    let avih = AviChunkAvih {
        microsec_per_frame: cur.read_u32_le()?,
        max_bytes_per_sec: cur.read_u32_le()?,
        reserved1: cur.read_u32_le()?,
        flags: cur.read_u32_le()?,
        total_frames: cur.read_u32_le()?,
        initial_frames: cur.read_u32_le()?,
        streams: cur.read_u32_le()?,
        suggested_buffer_size: cur.read_u32_le()?,
        width: cur.read_u32_le()?,
        height: cur.read_u32_le()?,
        scale: cur.read_u32_le()?,
        rate: cur.read_u32_le()?,
        start: cur.read_u32_le()?,
        length: cur.read_u32_le()?,
    };
    Ok(AviChunk::new(common, AviChunkPayload::Avih(avih)))
}

fn avi_chunk_read_strh(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    let mut cur = ChunkCursor::new(&raw[8..]);

    let strh = AviChunkStrh {
        stream_type: cur.read_fourcc()?,
        handler: cur.read_fourcc()?,
        flags: cur.read_u32_le()?,
        reserved1: cur.read_u32_le()?,
        initial_frames: cur.read_u32_le()?,
        scale: cur.read_u32_le()?,
        rate: cur.read_u32_le()?,
        start: cur.read_u32_le()?,
        length: cur.read_u32_le()?,
        suggested_buffer_size: cur.read_u32_le()?,
        quality: cur.read_u32_le()?,
        sample_size: cur.read_u32_le()?,
    };
    Ok(AviChunk::new(common, AviChunkPayload::Strh(strh)))
}

fn avi_chunk_read_strf(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
    parent_exists: bool,
    siblings: &mut [AviChunk],
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    if !parent_exists {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "malformed avi file".into(),
        )));
    }

    let strh_idx = siblings
        .iter()
        .position(|c| c.common.fourcc == AVIFOURCC_strh)
        .ok_or_else(|| {
            if common.size > 0 {
                AviReadError::Vlc(VlcError::Generic("malformed avi file (missing strh)".into()))
            } else {
                AviReadError::ZeroSizedChunk
            }
        })?;

    let stream_type = match &siblings[strh_idx].payload {
        AviChunkPayload::Strh(h) => h.stream_type,
        _ => {
            return Err(AviReadError::Vlc(VlcError::Generic(
                "malformed strh chunk".into(),
            )));
        }
    };

    let payload_bytes = &raw[8..];
    let mut cur = ChunkCursor::new(payload_bytes);

    let strf = match stream_type {
        AVIFOURCC_auds => {
            let mut wf = WaveFormatEx {
                format_tag: cur.read_u16_le()?,
                channels: cur.read_u16_le()?,
                samples_per_sec: cur.read_u32_le()?,
                avg_bytes_per_sec: cur.read_u32_le()?,
                block_align: cur.read_u16_le()?,
                bits_per_sample: cur.read_u16_le()?,
                cb_size: 0,
                extra_data: Vec::new(),
            };

            if wf.format_tag != WAVE_FORMAT_PCM && common.size > WAVEFORMATEX_SIZE as u64 {
                let mut cb = cur.read_u16_le()?;
                let max_extra = common.size - WAVEFORMATEX_SIZE as u64;
                if (cb as u64) > max_extra {
                    cb = max_extra.min(u16::MAX as u64) as u16;
                }
                wf.cb_size = cb;
            }

            if wf.cb_size > 0 {
                let start = WAVEFORMATEX_SIZE;
                let end = start + wf.cb_size as usize;
                if end <= payload_bytes.len() {
                    wf.extra_data.extend_from_slice(&payload_bytes[start..end]);
                } else {
                    return Err(AviReadError::Vlc(VlcError::Generic(
                        "truncated WAVEFORMATEX extra data".into(),
                    )));
                }
            }

            AviChunkStrf::Audio {
                cat: EsCategory::Audio,
                wf,
            }
        }
        AVIFOURCC_vids => {
            // XXX for ffmpeg avi file: clear sample_size on strh.
            if let AviChunkPayload::Strh(ref mut h) = siblings[strh_idx].payload {
                h.sample_size = 0;
            }

            let mut bih = VlcBitmapInfoHeader {
                size: cur.read_u32_le()?,
                width: cur.read_u32_le()?,
                height: cur.read_u32_le()?,
                planes: cur.read_u16_le()?,
                bit_count: cur.read_u16_le()?,
                compression: cur.read_fourcc()?,
                size_image: cur.read_u32_le()?,
                x_pels_per_meter: cur.read_u32_le()?,
                y_pels_per_meter: cur.read_u32_le()?,
                clr_used: cur.read_u32_le()?,
                clr_important: cur.read_u32_le()?,
                extra_data: Vec::new(),
            };

            if (bih.size as u64) > common.size {
                bih.size = common.size as u32;
            }

            if common.size > BITMAPINFOHEADER_SIZE as u64 {
                let extrasize = common.size - BITMAPINFOHEADER_SIZE as u64;
                let end = BITMAPINFOHEADER_SIZE + extrasize as usize;
                if end <= payload_bytes.len() {
                    bih.extra_data
                        .extend_from_slice(&payload_bytes[BITMAPINFOHEADER_SIZE..end]);
                } else {
                    return Err(AviReadError::Vlc(VlcError::Generic(
                        "truncated BITMAPINFOHEADER extra data".into(),
                    )));
                }

                if bih.clr_used == 0 {
                    if bih.bit_count < 32 {
                        bih.clr_used = 1u32 << bih.bit_count;
                    } else {
                        bih.bit_count = u16::MAX;
                    }
                }

                let palette_cap = extrasize / 4;
                if palette_cap > u32::MAX as u64 {
                    bih.clr_used = u32::MAX;
                } else {
                    bih.clr_used = (palette_cap as u32).min(bih.clr_used);
                }

                bih.clr_used = VIDEO_PALETTE_COLORS_MAX.min(bih.clr_used);
            } else {
                bih.clr_used = 0;
            }

            AviChunkStrf::Video {
                cat: EsCategory::Video,
                bih,
            }
        }
        AVIFOURCC_iavs | AVIFOURCC_ivas => AviChunkStrf::Other {
            cat: EsCategory::Unknown,
        },
        AVIFOURCC_txts => AviChunkStrf::Other {
            cat: EsCategory::Spu,
        },
        _ => AviChunkStrf::Other {
            cat: EsCategory::Unknown,
        },
    };

    Ok(AviChunk::new(common, AviChunkPayload::Strf(strf)))
}

fn avi_chunk_read_strd(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    if common.size == 0 {
        return Err(AviReadError::ZeroSizedChunk);
    }
    let size = common.size as usize;
    let payload = &raw[8..];
    if payload.len() < size {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "truncated strd chunk".into(),
        )));
    }
    Ok(AviChunk::new(
        common,
        AviChunkPayload::Strd(AviChunkStrd {
            data: payload[..size].to_vec(),
        }),
    ))
}

fn avi_chunk_read_idx1(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    let mut cur = ChunkCursor::new(&raw[8..]);

    let count = (common.size.min(cur.remaining() as u64) / 16) as usize;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        entries.push(Idx1Entry {
            fourcc: cur.read_fourcc()?,
            flags: cur.read_u32_le()?,
            pos: cur.read_u32_le()?,
            length: cur.read_u32_le()?,
        });
    }

    Ok(AviChunk::new(
        common,
        AviChunkPayload::Idx1(AviChunkIdx1 { entries }),
    ))
}

fn avi_chunk_read_indx(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    let mut cur = ChunkCursor::new(&raw[8..]);

    let longs_per_entry = cur.read_u16_le()? as i16;
    let index_subtype = cur.read_u8()? as i8;
    let index_type = cur.read_u8()? as i8;
    let mut entries_in_use = cur.read_u32_le()?;
    let id = cur.read_u32_le()?;

    let mut base_offset = 0u64;
    let mut idx = AviIndxData::None;

    let itype = index_type as u8;
    let isubtype = index_subtype as u8;

    if itype == AVI_INDEX_OF_CHUNKS && isubtype == 0 {
        base_offset = cur.read_u64_le()?;
        let _dummy = cur.read_u32_le()?;

        let count = (entries_in_use as usize).min(cur.remaining() / 8);
        entries_in_use = count as u32;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            entries.push(IndxStdEntry {
                offset: cur.read_u32_le()?,
                size: cur.read_u32_le()?,
            });
        }
        idx = AviIndxData::Std(entries);
    } else if itype == AVI_INDEX_OF_CHUNKS && isubtype == AVI_INDEX_2FIELD {
        base_offset = cur.read_u64_le()?;
        let _dummy = cur.read_u32_le()?;

        let count = (entries_in_use as usize).min(cur.remaining() / 12);
        entries_in_use = count as u32;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            entries.push(IndxFieldEntry {
                offset: cur.read_u32_le()?,
                size: cur.read_u32_le()?,
                offset_field2: cur.read_u32_le()?,
            });
        }
        idx = AviIndxData::Field(entries);
    } else if itype == AVI_INDEX_OF_INDEXES {
        base_offset = 0;
        let _ = cur.read_u32_le()?;
        let _ = cur.read_u32_le()?;
        let _ = cur.read_u32_le()?;

        let count = (entries_in_use as usize).min(cur.remaining() / 16);
        entries_in_use = count as u32;
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            entries.push(IndxSuperEntry {
                offset: cur.read_u64_le()?,
                size: cur.read_u32_le()?,
                duration: cur.read_u32_le()?,
            });
        }
        idx = AviIndxData::Super(entries);
    }

    Ok(AviChunk::new(
        common,
        AviChunkPayload::Indx(AviChunkIndx {
            longs_per_entry,
            index_subtype,
            index_type,
            entries_in_use,
            id,
            base_offset,
            idx,
        }),
    ))
}

fn avi_chunk_read_vprp(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    let mut cur = ChunkCursor::new(&raw[8..]);

    let mut vprp = AviChunkVprp {
        video_format_token: cur.read_u32_le()?,
        video_standard: cur.read_u32_le()?,
        vertical_refresh: cur.read_u32_le()?,
        h_total_in_t: cur.read_u32_le()?,
        v_total_in_lines: cur.read_u32_le()?,
        frame_aspect_ratio: cur.read_u32_le()?,
        frame_width_in_pixels: cur.read_u32_le()?,
        frame_height_in_pixels: cur.read_u32_le()?,
        nb_fields_per_frame: cur.read_u32_le()?,
        field_info: [VprpFieldInfo::default(); 2],
    };

    let fields = vprp.nb_fields_per_frame.min(2) as usize;
    for slot in vprp.field_info.iter_mut().take(fields) {
        *slot = VprpFieldInfo {
            compressed_bm_height: cur.read_u32_le()?,
            compressed_bm_width: cur.read_u32_le()?,
            valid_bm_height: cur.read_u32_le()?,
            valid_bm_width: cur.read_u32_le()?,
            valid_bm_x_offset: cur.read_u32_le()?,
            valid_bm_y_offset: cur.read_u32_le()?,
            video_x_offset_in_t: cur.read_u32_le()?,
            video_y_valid_start_line: cur.read_u32_le()?,
        };
    }

    Ok(AviChunk::new(common, AviChunkPayload::Vprp(vprp)))
}

fn avi_chunk_read_dmlh(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    let mut cur = ChunkCursor::new(&raw[8..]);
    let total_frames = cur.read_u32_le()?;
    Ok(AviChunk::new(
        common,
        AviChunkPayload::Dmlh(AviChunkDmlh { total_frames }),
    ))
}

fn avi_chunk_read_strz(
    s: &mut dyn AviStream,
    common: AviChunkCommon,
) -> Result<AviChunk, AviReadError> {
    let raw = enter_chunk_payload(s, &common)?;
    let str_type = avi_strz_type_name(common.fourcc).to_string();
    let payload = &raw[8..];
    let size = common.size as usize;
    if payload.len() < size {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "truncated strz chunk".into(),
        )));
    }
    let slice = &payload[..size];
    let nul_pos = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    let text = String::from_utf8_lossy(&slice[..nul_pos]).into_owned();

    Ok(AviChunk::new(
        common,
        AviChunkPayload::String(AviChunkString { str_type, text }),
    ))
}

fn avi_chunk_read_with_siblings(
    s: &mut dyn AviStream,
    parent: Option<ParentCtx<'_>>,
    siblings: &mut [AviChunk],
) -> Result<AviChunk, AviReadError> {
    let depth = parent.map_or(0, |p| p.common.depth + 1);
    if depth >= AVI_MAX_DEPTH {
        return Err(AviReadError::Vlc(VlcError::Generic(
            "maximum AVI chunk depth exceeded".into(),
        )));
    }

    let mut common = avi_chunk_read_common(s, parent, depth)?;
    if common.fourcc == VlcFourcc(0) {
        return Err(AviReadError::ZeroFourcc);
    }

    match avi_chunk_kind_find(common.fourcc) {
        Some(ChunkKind::List) => avi_chunk_read_list(s, common),
        Some(ChunkKind::Avih) => avi_chunk_read_avih(s, common),
        Some(ChunkKind::Strh) => avi_chunk_read_strh(s, common),
        Some(ChunkKind::Strf) => avi_chunk_read_strf(s, common, parent.is_some(), siblings),
        Some(ChunkKind::Strd) => avi_chunk_read_strd(s, common),
        Some(ChunkKind::Idx1) => avi_chunk_read_idx1(s, common),
        Some(ChunkKind::Indx) => avi_chunk_read_indx(s, common),
        Some(ChunkKind::Vprp) => avi_chunk_read_vprp(s, common),
        Some(ChunkKind::Dmlh) => avi_chunk_read_dmlh(s, common),
        Some(ChunkKind::Strz) => avi_chunk_read_strz(s, common),
        Some(ChunkKind::Nothing) => {
            avi_next_chunk(s, Some(&common))?;
            Ok(AviChunk::new(common, AviChunkPayload::Skipped))
        }
        None => {
            let b = common.fourcc.to_bytes();
            if (b[0] == b'i' && b[1] == b'x') || (b[2] == b'i' && b[3] == b'x') {
                common.fourcc = AVIFOURCC_indx;
                return avi_chunk_read_indx(s, common);
            }
            avi_next_chunk(s, Some(&common))?;
            Ok(AviChunk::new(common, AviChunkPayload::Skipped))
        }
    }
}

/// Reads a single chunk from `s` (`AVI_ChunkRead`).
pub fn avi_chunk_read(
    s: &mut dyn AviStream,
    parent: Option<(&AviChunkCommon, bool)>,
) -> Result<AviChunk, AviReadError> {
    let ctx = parent.map(|(common, is_root_child)| ParentCtx {
        common,
        is_root_child,
    });
    avi_chunk_read_with_siblings(s, ctx, &mut [])
}

/// Reads the top-level `root` container and all discoverable RIFF chunks (`AVI_ChunkReadRoot`).
pub fn avi_chunk_read_root(s: &mut dyn AviStream) -> Result<AviChunk, AviReadError> {
    let seekable = s.can_seek();
    let initial_size = ((u64::MAX - 12) >> 1) << 1;

    let mut root = AviChunk::new(
        AviChunkCommon {
            fourcc: AVIFOURCC_LIST,
            size: initial_size,
            pos: 0,
            depth: 0,
        },
        AviChunkPayload::List {
            list_type: AVIFOURCC_ROOT,
        },
    );

    loop {
        let parent_ctx = ParentCtx {
            common: &root.common,
            is_root_child: false,
        };
        let child = match avi_chunk_read_with_siblings(s, Some(parent_ctx), &mut root.children) {
            Ok(c) => c,
            Err(_) => break,
        };

        let is_nonseekable_avi = child.common.fourcc == AVIFOURCC_RIFF
            && child.list_type() == Some(AVIFOURCC_AVI)
            && !seekable;

        root.children.push(child);

        if let Some(even_root) = avi_even(root.common.size) {
            if s.tell() >= root.common.pos.saturating_add(even_root) {
                break;
            }
        }
        if is_nonseekable_avi {
            break;
        }
    }

    root.common.size = s.size().unwrap_or(0);
    Ok(root)
}

/// Appends trailing `indx` / `idx1` index chunks following `LIST movi` (`AVI_ChunkFetchIndexes`).
pub fn avi_chunk_fetch_indexes(
    s: &mut dyn AviStream,
    riff: &mut AviChunk,
) -> Result<(), AviReadError> {
    let movi_end = avi_chunk_find(riff, AVIFOURCC_movi, 0, true)
        .and_then(|m| m.common.chunk_end())
        .ok_or_else(|| AviReadError::Vlc(VlcError::Generic("missing movi chunk".into())))?;

    if !s.can_seek() {
        return Err(AviReadError::Vlc(VlcError::Unsupported(
            "stream is not seekable".into(),
        )));
    }
    s.seek(movi_end)?;

    loop {
        let parent_ctx = ParentCtx {
            common: &riff.common,
            is_root_child: riff.common.depth == 1,
        };
        let child = avi_chunk_read_with_siblings(s, Some(parent_ctx), &mut riff.children)?;
        let is_index =
            child.common.fourcc == AVIFOURCC_indx || child.common.fourcc == AVIFOURCC_idx1;
        riff.children.push(child);

        if riff.common.size > 0 {
            if let Some(even_riff) = avi_even(riff.common.size) {
                if s.tell() > riff.common.pos.saturating_add(even_riff) {
                    break;
                }
            }
        }
        if is_index {
            break;
        }
    }

    Ok(())
}

#[inline]
fn chunk_matches(child: &AviChunk, fourcc: VlcFourcc, is_list: bool) -> bool {
    let ltype = child.list_type().unwrap_or(VlcFourcc(0));
    if is_list && ltype.0 == 0 {
        return false;
    }
    child.common.fourcc == fourcc || (is_list && ltype == fourcc)
}

/// Counts direct children of `chunk` matching `fourcc` (`AVI_ChunkCount`).
pub fn avi_chunk_count(chunk: &AviChunk, fourcc: VlcFourcc, is_list: bool) -> usize {
    chunk
        .children
        .iter()
        .filter(|child| chunk_matches(child, fourcc, is_list))
        .count()
}

/// Finds the `index`-th direct child of `chunk` matching `fourcc` (`AVI_ChunkFind`).
pub fn avi_chunk_find(
    chunk: &AviChunk,
    fourcc: VlcFourcc,
    index: usize,
    is_list: bool,
) -> Option<&AviChunk> {
    chunk
        .children
        .iter()
        .filter(|child| chunk_matches(child, fourcc, is_list))
        .nth(index)
}

/// Mutable variant of [`avi_chunk_find`].
pub fn avi_chunk_find_mut(
    chunk: &mut AviChunk,
    fourcc: VlcFourcc,
    index: usize,
    is_list: bool,
) -> Option<&mut AviChunk> {
    chunk
        .children
        .iter_mut()
        .filter(|child| chunk_matches(child, fourcc, is_list))
        .nth(index)
}

/// Formats an indented debug tree matching `AVI_ChunkDumpDebug_level`.
pub fn avi_chunk_dump_debug(chunk: &AviChunk) -> Vec<String> {
    fn walk(chk: &AviChunk, level: usize, out: &mut Vec<String>) {
        if level >= 127 {
            return;
        }
        let mut prefix = vec![b' '; level * 4];
        for i in 1..level {
            prefix[i * 4] = b'|';
        }
        let prefix_str = String::from_utf8_lossy(&prefix);
        let line = match chk.payload {
            AviChunkPayload::List { list_type }
                if chk.common.fourcc == AVIFOURCC_RIFF
                    || chk.common.fourcc == AVIFOURCC_ON2
                    || chk.common.fourcc == AVIFOURCC_LIST =>
            {
                let marker = if level > 0 { '+' } else { '*' };
                format!(
                    "{prefix_str}{marker} {}-{} size:{} pos:{}",
                    chk.common.fourcc, list_type, chk.common.size, chk.common.pos
                )
            }
            _ => format!(
                "{prefix_str}+ {} size:{} pos:{}",
                chk.common.fourcc, chk.common.size, chk.common.pos
            ),
        };
        out.push(line);
        for child in &chk.children {
            walk(child, level + 1, out);
        }
    }

    let mut lines = Vec::new();
    walk(chunk, 0, &mut lines);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_chunk(dst: &mut Vec<u8>, fourcc: &[u8; 4], payload: &[u8]) {
        dst.extend_from_slice(fourcc);
        dst.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        dst.extend_from_slice(payload);
        if payload.len() % 2 != 0 {
            dst.push(0);
        }
    }

    fn build_list(list_fcc: &[u8; 4], list_type: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(list_fcc);
        out.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
        out.extend_from_slice(list_type);
        out.extend_from_slice(body);
        if body.len() % 2 != 0 {
            out.push(0);
        }
        out
    }

    #[test]
    fn parses_riff_avi_headers_and_metadata() {
        let mut avih = Vec::new();
        for v in [
            33_333u32,
            1_000_000,
            0,
            AVIF_HASINDEX | AVIF_ISINTERLEAVED,
            120,
            0,
            1,
            65536,
            1920,
            1080,
            1,
            30,
            0,
            120,
        ] {
            avih.extend_from_slice(&v.to_le_bytes());
        }

        let mut strh = Vec::new();
        strh.extend_from_slice(b"vids");
        strh.extend_from_slice(b"XVID");
        for v in [0u32, 0, 0, 1, 30, 0, 120, 65536, 10000, 999] {
            strh.extend_from_slice(&v.to_le_bytes());
        }

        let mut strf = Vec::new();
        strf.extend_from_slice(&40u32.to_le_bytes());
        strf.extend_from_slice(&1920u32.to_le_bytes());
        strf.extend_from_slice(&1080u32.to_le_bytes());
        strf.extend_from_slice(&1u16.to_le_bytes());
        strf.extend_from_slice(&24u16.to_le_bytes());
        strf.extend_from_slice(b"XVID");
        for v in [0u32, 0, 0, 0, 0] {
            strf.extend_from_slice(&v.to_le_bytes());
        }

        let mut strl_body = Vec::new();
        push_chunk(&mut strl_body, b"strh", &strh);
        push_chunk(&mut strl_body, b"strf", &strf);
        let strl = build_list(b"LIST", b"strl", &strl_body);

        let mut hdrl_body = Vec::new();
        push_chunk(&mut hdrl_body, b"avih", &avih);
        hdrl_body.extend_from_slice(&strl);
        let hdrl = build_list(b"LIST", b"hdrl", &hdrl_body);

        let mut info_body = Vec::new();
        push_chunk(&mut info_body, b"INAM", b"Test Clip\0");
        let info = build_list(b"LIST", b"INFO", &info_body);

        let movi = build_list(b"LIST", b"movi", &[]);

        let mut idx1_body = Vec::new();
        idx1_body.extend_from_slice(b"00dc");
        idx1_body.extend_from_slice(&AVIIF_KEYFRAME.to_le_bytes());
        idx1_body.extend_from_slice(&4u32.to_le_bytes());
        idx1_body.extend_from_slice(&512u32.to_le_bytes());

        let mut riff_body = Vec::new();
        riff_body.extend_from_slice(&hdrl);
        riff_body.extend_from_slice(&info);
        riff_body.extend_from_slice(&movi);
        push_chunk(&mut riff_body, b"idx1", &idx1_body);

        let file = build_list(b"RIFF", b"AVI ", &riff_body);
        let mut stream = SliceAviStream::new(&file, true);
        let root = avi_chunk_read_root(&mut stream).expect("root parse succeeds");

        let riff = avi_chunk_find(&root, AVIFOURCC_RIFF, 0, true).expect("RIFF present");
        let hdrl_chk = avi_chunk_find(riff, AVIFOURCC_hdrl, 0, true).expect("hdrl present");
        let avih_chk = avi_chunk_find(hdrl_chk, AVIFOURCC_avih, 0, false).expect("avih present");
        match avih_chk.payload {
            AviChunkPayload::Avih(h) => {
                assert_eq!(h.width, 1920);
                assert_eq!(h.height, 1080);
                assert_eq!(h.total_frames, 120);
            }
            _ => panic!("expected avih payload"),
        }

        let strl_chk = avi_chunk_find(hdrl_chk, AVIFOURCC_strl, 0, true).expect("strl present");
        let strh_chk = avi_chunk_find(strl_chk, AVIFOURCC_strh, 0, false).expect("strh present");
        match strh_chk.payload {
            // Video strf clears sample_size on sibling strh for ffmpeg compatibility.
            AviChunkPayload::Strh(h) => assert_eq!(h.sample_size, 0),
            _ => panic!("expected strh payload"),
        }

        let info_chk = avi_chunk_find(riff, AVIFOURCC_INFO, 0, true).expect("INFO present");
        let inam_chk = avi_chunk_find(info_chk, AVIFOURCC_INAM, 0, false).expect("INAM present");
        match &inam_chk.payload {
            AviChunkPayload::String(s) => {
                assert_eq!(s.str_type, "Name");
                assert_eq!(s.text, "Test Clip");
            }
            _ => panic!("expected string payload"),
        }

        let idx1_chk = avi_chunk_find(riff, AVIFOURCC_idx1, 0, false).expect("idx1 present");
        match &idx1_chk.payload {
            AviChunkPayload::Idx1(idx) => {
                assert_eq!(idx.entries.len(), 1);
                assert_eq!(idx.entries[0].fourcc, fcc(b"00dc"));
                assert_eq!(idx.entries[0].flags, AVIIF_KEYFRAME);
            }
            _ => panic!("expected idx1 payload"),
        }
    }

    #[test]
    fn parses_opendml_indx_and_ix_alias() {
        let mut indx_body = Vec::new();
        indx_body.extend_from_slice(&2u16.to_le_bytes()); // longs_per_entry
        indx_body.push(0); // subtype
        indx_body.push(AVI_INDEX_OF_CHUNKS); // type
        indx_body.extend_from_slice(&2u32.to_le_bytes()); // entries_in_use
        indx_body.extend_from_slice(b"00dc");
        indx_body.extend_from_slice(&0x1000u64.to_le_bytes()); // base_offset
        indx_body.extend_from_slice(&0u32.to_le_bytes()); // reserved
        // Entry 0
        indx_body.extend_from_slice(&16u32.to_le_bytes());
        indx_body.extend_from_slice(&1024u32.to_le_bytes());
        // Entry 1
        indx_body.extend_from_slice(&1048u32.to_le_bytes());
        indx_body.extend_from_slice(&512u32.to_le_bytes());

        let mut raw = Vec::new();
        push_chunk(&mut raw, b"ix00", &indx_body);

        let mut stream = SliceAviStream::new(&raw, true);
        let chk = avi_chunk_read(&mut stream, None).expect("ix00 parses as indx");
        assert_eq!(chk.common.fourcc, AVIFOURCC_indx);
        match chk.payload {
            AviChunkPayload::Indx(indx) => {
                assert_eq!(indx.base_offset, 0x1000);
                assert_eq!(indx.entries_in_use, 2);
                match indx.idx {
                    AviIndxData::Std(entries) => {
                        assert_eq!(entries.len(), 2);
                        assert_eq!(entries[1].offset, 1048);
                        assert_eq!(entries[1].size, 512);
                    }
                    _ => panic!("expected std indx entries"),
                }
            }
            _ => panic!("expected indx payload"),
        }
    }

    #[test]
    fn nonseekable_fetch_and_chunk_helpers() {
        let mut movi_body = Vec::new();
        push_chunk(&mut movi_body, b"00dc", &[1, 2, 3, 4]);
        let movi = build_list(b"LIST", b"movi", &movi_body);

        let mut idx1_body = Vec::new();
        idx1_body.extend_from_slice(b"00dc");
        idx1_body.extend_from_slice(&AVIIF_KEYFRAME.to_le_bytes());
        idx1_body.extend_from_slice(&4u32.to_le_bytes());
        idx1_body.extend_from_slice(&4u32.to_le_bytes());

        let mut riff_body = Vec::new();
        riff_body.extend_from_slice(&movi);
        push_chunk(&mut riff_body, b"idx1", &idx1_body);
        let file = build_list(b"RIFF", b"AVI ", &riff_body);

        // Non-seekable read stops at LIST-movi without reading idx1.
        let mut nonseek = SliceAviStream::new(&file, false);
        let mut root_ns = avi_chunk_read_root(&mut nonseek).expect("non-seekable root ok");
        let riff_ns = avi_chunk_find_mut(&mut root_ns, AVIFOURCC_RIFF, 0, true).unwrap();
        assert_eq!(avi_chunk_count(riff_ns, AVIFOURCC_movi, true), 1);
        assert_eq!(avi_chunk_count(riff_ns, AVIFOURCC_idx1, false), 0);

        // Seekable fetch appends trailing idx1 after LIST-movi.
        let mut seekable = SliceAviStream::new(&file, true);
        avi_chunk_fetch_indexes(&mut seekable, riff_ns).expect("fetch indexes ok");
        assert_eq!(avi_chunk_count(riff_ns, AVIFOURCC_idx1, false), 1);

        let dump = avi_chunk_dump_debug(&root_ns);
        assert!(!dump.is_empty());
        assert!(dump[0].starts_with("* LIST-root"));
        assert_eq!(avi_even(5), Some(6));
        assert_eq!(avi_even(u64::MAX), None);
        assert_eq!(avi_strz_type_name(AVIFOURCC_IART), "Artist");
        assert_eq!(avi_strz_type_name(AVIFOURCC_ILNG), "???");
    }

    #[test]
    fn parses_audio_strf_dmlh_vprp_and_zero_strd() {
        let mut auds_strh = Vec::new();
        auds_strh.extend_from_slice(b"auds");
        auds_strh.extend_from_slice(&[0u8; 44]);

        let mut wf = Vec::new();
        wf.extend_from_slice(&0x0055u16.to_le_bytes()); // MP3
        wf.extend_from_slice(&2u16.to_le_bytes());
        wf.extend_from_slice(&44_100u32.to_le_bytes());
        wf.extend_from_slice(&16_000u32.to_le_bytes());
        wf.extend_from_slice(&1u16.to_le_bytes());
        wf.extend_from_slice(&0u16.to_le_bytes());
        wf.extend_from_slice(&4u16.to_le_bytes()); // cbSize
        wf.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);

        let mut dmlh = Vec::new();
        dmlh.extend_from_slice(&9876u32.to_le_bytes());

        let mut vprp = Vec::new();
        for v in [1u32, 2, 60, 858, 525, 0x0004_0003, 720, 480, 1] {
            vprp.extend_from_slice(&v.to_le_bytes());
        }
        for v in [480u32, 720, 480, 720, 0, 0, 0, 0] {
            vprp.extend_from_slice(&v.to_le_bytes());
        }

        let mut strl_body = Vec::new();
        push_chunk(&mut strl_body, b"strh", &auds_strh);
        push_chunk(&mut strl_body, b"strf", &wf);
        push_chunk(&mut strl_body, b"strd", &[]); // zero-sized strd ignored by list reader
        push_chunk(&mut strl_body, b"dmlh", &dmlh);
        push_chunk(&mut strl_body, b"vprp", &vprp);
        let strl = build_list(b"LIST", b"strl", &strl_body);

        let mut stream = SliceAviStream::new(&strl, true);
        let chk = avi_chunk_read(&mut stream, None).expect("strl parses cleanly");
        let strf_chk = avi_chunk_find(&chk, AVIFOURCC_strf, 0, false).expect("audio strf");
        match &strf_chk.payload {
            AviChunkPayload::Strf(AviChunkStrf::Audio { cat, wf }) => {
                assert_eq!(*cat, EsCategory::Audio);
                assert_eq!(wf.format_tag, 0x0055);
                assert_eq!(wf.channels, 2);
                assert_eq!(wf.samples_per_sec, 44_100);
                assert_eq!(wf.cb_size, 4);
                assert_eq!(wf.extra_data, vec![0xAA, 0xBB, 0xCC, 0xDD]);
            }
            _ => panic!("expected audio strf"),
        }
        assert_eq!(avi_chunk_count(&chk, AVIFOURCC_strd, false), 0);
        let dmlh_chk = avi_chunk_find(&chk, AVIFOURCC_dmlh, 0, false).expect("dmlh");
        assert_eq!(
            dmlh_chk.payload,
            AviChunkPayload::Dmlh(AviChunkDmlh { total_frames: 9876 })
        );
        let vprp_chk = avi_chunk_find(&chk, AVIFOURCC_vprp, 0, false).expect("vprp");
        match vprp_chk.payload {
            AviChunkPayload::Vprp(v) => {
                assert_eq!(v.frame_width_in_pixels, 720);
                assert_eq!(v.nb_fields_per_frame, 1);
                assert_eq!(v.field_info[0].valid_bm_height, 480);
            }
            _ => panic!("expected vprp"),
        }
    }
}
