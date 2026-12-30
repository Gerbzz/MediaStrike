//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/util.cpp` (and `util.hpp`).
//!
//! Matroska demuxer utility routines: zlib & LZO1X payload/extradata
//! decompression, RealAudio/Cook subpacket deinterleaving, WebVTT cue
//! repacking to ISOBMFF `vttc` boxes, WavPack block packetization, PCR
//! tracking, block dispatch with audio channel reordering, and MKV parse-tree
//! logging helpers.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mkv/util.cpp` (with declarations from `util.hpp`,
//!   WebVTT packing helpers from `modules/codec/webvtt/helpers.h`, and LZO1X
//!   decompression from `modules/demux/mkv/lzokay.cpp`)
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Frame flag indicating discontinuity (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame flag indicating an intra/key frame (`BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// Maximum audio channels supported by VLC's channel reorder table (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// Default Matroska segment timescale (1 ms in nanoseconds, `MKVD_TIMECODESCALE`).
pub const MKVD_TIMECODESCALE: u64 = 1_000_000;

/// Size of the fixed `real_audio_private` header in bytes (`SIZEOF_REALAUDIO_PRIVATE`).
pub const SIZEOF_REALAUDIO_PRIVATE: usize = 4 + 2 + 2 + 12 + 2 + 2 + 4 + (3 * 4) + 2 + 2 + 2 + 2;

/// RealAudio Cook codec FourCC (`VLC_CODEC_COOK`).
pub const VLC_CODEC_COOK: VlcFourcc = VlcFourcc::from_bytes(*b"cook");
/// Sony ATRAC3 codec FourCC (`VLC_CODEC_ATRAC3`).
pub const VLC_CODEC_ATRAC3: VlcFourcc = VlcFourcc::from_bytes(*b"atrc");

/// Standard PCM FourCCs used for audio channel reordering.
const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// WavPack block header flags (`WV_INITIAL_BLOCK | WV_FINAL_BLOCK`).
const WV_INITIAL_FINAL_MASK: u32 = 0x1800;
const WV_DEFAULT_VERSION: u16 = 0x0403;

/// Convert nanoseconds to `VlcTick` (`VLC_TICK_FROM_NS`).
pub const fn vlc_tick_from_ns(ns: i64) -> VlcTick {
    ns / (1_000_000_000 / CLOCK_FREQ)
}

/// Logging sink for Matroska demuxer utilities.
pub trait MkvLogger {
    fn log_dbg(&mut self, msg: &str);
    fn log_err(&mut self, msg: &str);
}

/// Elementary stream output sink for Matroska demuxer utilities.
pub trait EsOutSink {
    fn set_pcr(&mut self, pcr: VlcTick) -> VlcResult<()>;
    fn send(&mut self, es_id: usize, frame: VlcFrame);
}

/// Simple in-memory logger useful for diagnostics and unit tests.
#[derive(Debug, Default, Clone)]
pub struct VecLogger {
    pub dbg_messages: Vec<String>,
    pub err_messages: Vec<String>,
}

impl MkvLogger for VecLogger {
    fn log_dbg(&mut self, msg: &str) {
        self.dbg_messages.push(msg.to_string());
    }

    fn log_err(&mut self, msg: &str) {
        self.err_messages.push(msg.to_string());
    }
}

/// Recording ES output sink useful for unit tests and standalone pipelines.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOut {
    pub pcrs: Vec<VlcTick>,
    pub sent: Vec<(usize, VlcFrame)>,
    pub fail_set_pcr: bool,
}

impl EsOutSink for RecordingEsOut {
    fn set_pcr(&mut self, pcr: VlcTick) -> VlcResult<()> {
        if self.fail_set_pcr {
            return Err(VlcError::Generic("ES_OUT_SET_PCR failed".to_string()));
        }
        self.pcrs.push(pcr);
        Ok(())
    }

    fn send(&mut self, es_id: usize, frame: VlcFrame) {
        self.sent.push((es_id, frame));
    }
}

/// Representation of a Matroska track (`mkv_track_t`) for demux utilities.
#[derive(Debug, Clone)]
pub struct MkvTrack {
    pub number: u32,
    pub extra_data: Vec<u8>,
    pub codec_name: String,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub last_dts: VlcTick,
    pub no_duration: bool,
    pub timecodescale: f32,
    pub discontinuity: bool,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    pub es_id: usize,
    pub sys: Option<CookPrivateTrackData>,
}

impl MkvTrack {
    /// Creates a new `MkvTrack` with sensible defaults for the given category.
    pub fn new(number: u32, cat: EsCategory) -> Self {
        Self {
            number,
            extra_data: Vec::new(),
            codec_name: String::new(),
            cat,
            codec: VlcFourcc::default(),
            last_dts: VLC_TICK_INVALID,
            no_duration: false,
            timecodescale: 1.0,
            discontinuity: false,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            es_id: 0,
            sys: None,
        }
    }
}

/// Minimal representation of `matroska_segment_c` needed by `update_pcr` and `send_block`.
#[derive(Debug, Clone)]
pub struct MatroskaSegment {
    pub timescale: u64,
    pub tracks: BTreeMap<u32, MkvTrack>,
}

impl Default for MatroskaSegment {
    fn default() -> Self {
        Self {
            timescale: MKVD_TIMECODESCALE,
            tracks: BTreeMap::new(),
        }
    }
}

/// Minimal representation of `demux_sys_t` needed by `update_pcr` and `send_block`.
#[derive(Debug, Clone)]
pub struct DemuxSys {
    pub pcr: VlcTick,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            pcr: VLC_TICK_INVALID,
        }
    }
}

/// Combined demuxer context passed to `update_pcr`, `send_block`, and `handle_real_audio`.
pub struct DemuxContext<'a, O: EsOutSink, L: MkvLogger> {
    pub sys: &'a mut DemuxSys,
    pub segment: &'a mut MatroskaSegment,
    pub out: &'a mut O,
    pub logger: &'a mut L,
}

// ---------------------------------------------------------------------------
// LZO1X Decompression (pure-Rust port of lzokay::decompress)
// ---------------------------------------------------------------------------

/// Result codes mirroring `lzokay::EResult`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum LzoResult {
    LookbehindOverrun = -4,
    OutputOverrun = -3,
    InputOverrun = -2,
    Error = -1,
    Success = 0,
    InputNotConsumed = 1,
}

impl fmt::Display for LzoResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} ({})", self, *self as i32)
    }
}

const LZO_MAX_255_COUNT: usize = usize::MAX / 255 - 2;
const LZO_M3_MARKER: u8 = 0x20;
const LZO_M4_MARKER: u8 = 0x10;

/// Decompresses an LZO1X stream into a caller-provided buffer `dst`.
/// Returns `Ok(written_bytes)` or `Err(LzoResult)`.
pub fn lzo1x_decompress_into(src: &[u8], dst: &mut [u8]) -> Result<usize, LzoResult> {
    if src.len() < 3 {
        return Err(LzoResult::InputOverrun);
    }

    let mut inp = 0usize;
    let mut outp = 0usize;
    let mut lblen: usize = 0;
    let mut state: usize = 0;
    let mut nstate: usize;

    let first = src[inp];
    if first >= 22 {
        let len = (first - 17) as usize;
        inp += 1;
        if inp + len > src.len() {
            return Err(LzoResult::InputOverrun);
        }
        if outp + len > dst.len() {
            return Err(LzoResult::OutputOverrun);
        }
        dst[outp..outp + len].copy_from_slice(&src[inp..inp + len]);
        inp += len;
        outp += len;
        state = 4;
    } else if first >= 18 {
        nstate = (first - 17) as usize;
        state = nstate;
        inp += 1;
        if inp + nstate > src.len() {
            return Err(LzoResult::InputOverrun);
        }
        if outp + nstate > dst.len() {
            return Err(LzoResult::OutputOverrun);
        }
        dst[outp..outp + nstate].copy_from_slice(&src[inp..inp + nstate]);
        inp += nstate;
        outp += nstate;
    }

    loop {
        if inp >= src.len() {
            return Err(LzoResult::InputOverrun);
        }
        let inst = src[inp];
        inp += 1;

        let lbdist: usize;
        if (inst & 0xC0) != 0 {
            if inp >= src.len() {
                return Err(LzoResult::InputOverrun);
            }
            let h = src[inp] as usize;
            inp += 1;
            lbdist = (h << 3) + (((inst >> 2) & 0x7) as usize) + 1;
            lblen = (inst >> 5) as usize + 1;
            nstate = (inst & 0x3) as usize;
        } else if (inst & LZO_M3_MARKER) != 0 {
            lblen = (inst & 0x1F) as usize + 2;
            if lblen == 2 {
                let extra = consume_lzo_zero_bytes(src, &mut inp)?;
                if inp >= src.len() {
                    return Err(LzoResult::InputOverrun);
                }
                let nz = src[inp] as usize;
                inp += 1;
                lblen = lblen
                    .checked_add(extra.checked_mul(255).ok_or(LzoResult::Error)?)
                    .and_then(|v| v.checked_add(31 + nz))
                    .ok_or(LzoResult::Error)?;
            }
            if inp + 2 > src.len() {
                return Err(LzoResult::InputOverrun);
            }
            let raw = u16::from_le_bytes([src[inp], src[inp + 1]]) as usize;
            inp += 2;
            lbdist = (raw >> 2) + 1;
            nstate = raw & 0x3;
        } else if (inst & LZO_M4_MARKER) != 0 {
            lblen = (inst & 0x7) as usize + 2;
            if lblen == 2 {
                let extra = consume_lzo_zero_bytes(src, &mut inp)?;
                if inp >= src.len() {
                    return Err(LzoResult::InputOverrun);
                }
                let nz = src[inp] as usize;
                inp += 1;
                lblen = lblen
                    .checked_add(extra.checked_mul(255).ok_or(LzoResult::Error)?)
                    .and_then(|v| v.checked_add(7 + nz))
                    .ok_or(LzoResult::Error)?;
            }
            if inp + 2 > src.len() {
                return Err(LzoResult::InputOverrun);
            }
            let raw = u16::from_le_bytes([src[inp], src[inp + 1]]) as usize;
            inp += 2;
            let dist_part = (((inst & 0x8) as usize) << 11) + (raw >> 2);
            if dist_part == 0 {
                break;
            }
            lbdist = dist_part + 16384;
            nstate = raw & 0x3;
        } else if state == 0 {
            let mut len = (inst as usize) + 3;
            if len == 3 {
                let extra = consume_lzo_zero_bytes(src, &mut inp)?;
                if inp >= src.len() {
                    return Err(LzoResult::InputOverrun);
                }
                let nz = src[inp] as usize;
                inp += 1;
                len = len
                    .checked_add(extra.checked_mul(255).ok_or(LzoResult::Error)?)
                    .and_then(|v| v.checked_add(15 + nz))
                    .ok_or(LzoResult::Error)?;
            }
            if inp + len > src.len() {
                return Err(LzoResult::InputOverrun);
            }
            if outp + len > dst.len() {
                return Err(LzoResult::OutputOverrun);
            }
            dst[outp..outp + len].copy_from_slice(&src[inp..inp + len]);
            inp += len;
            outp += len;
            state = 4;
            continue;
        } else if state != 4 {
            if inp >= src.len() {
                return Err(LzoResult::InputOverrun);
            }
            nstate = (inst & 0x3) as usize;
            lbdist = ((inst >> 2) as usize) + ((src[inp] as usize) << 2) + 1;
            inp += 1;
            lblen = 2;
        } else {
            if inp >= src.len() {
                return Err(LzoResult::InputOverrun);
            }
            nstate = (inst & 0x3) as usize;
            lbdist = ((inst >> 2) as usize) + ((src[inp] as usize) << 2) + 2049;
            inp += 1;
            lblen = 3;
        }

        if lbdist > outp {
            return Err(LzoResult::LookbehindOverrun);
        }
        if inp + nstate > src.len() {
            return Err(LzoResult::InputOverrun);
        }
        if outp + lblen + nstate > dst.len() {
            return Err(LzoResult::OutputOverrun);
        }

        let mut lbcur = outp - lbdist;
        for _ in 0..lblen {
            dst[outp] = dst[lbcur];
            outp += 1;
            lbcur += 1;
        }
        state = nstate;
        if nstate > 0 {
            dst[outp..outp + nstate].copy_from_slice(&src[inp..inp + nstate]);
            inp += nstate;
            outp += nstate;
        }
    }

    if lblen != 3 {
        return Err(LzoResult::Error);
    }
    if inp == src.len() {
        Ok(outp)
    } else if inp < src.len() {
        Err(LzoResult::InputNotConsumed)
    } else {
        Err(LzoResult::InputOverrun)
    }
}

fn consume_lzo_zero_bytes(src: &[u8], inp: &mut usize) -> Result<usize, LzoResult> {
    let old_inp = *inp;
    while *inp < src.len() && src[*inp] == 0 {
        *inp += 1;
    }
    if *inp >= src.len() {
        return Err(LzoResult::InputOverrun);
    }
    let offset = *inp - old_inp;
    if offset > LZO_MAX_255_COUNT {
        return Err(LzoResult::Error);
    }
    Ok(offset)
}

/// Decompresses LZO1X data into a dynamically grown buffer (`lzo1x_decompress_extra` / `block_lzo1x_decompress`).
pub fn lzo1x_decompress_vec(src: &[u8], chunk_size: usize) -> Result<Vec<u8>, LzoResult> {
    let step = chunk_size.max(1024);
    let mut n = 0usize;
    loop {
        n = n.checked_add(1).ok_or(LzoResult::OutputOverrun)?;
        let cap = n.checked_mul(step).ok_or(LzoResult::OutputOverrun)?;
        let mut buf = vec![0u8; cap];
        match lzo1x_decompress_into(src, &mut buf) {
            Ok(out_size) => {
                buf.truncate(out_size);
                return Ok(buf);
            }
            Err(LzoResult::OutputOverrun) => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Decompresses LZO1X track private data (`lzo1x_decompress_extra`).
pub fn lzo1x_decompress_extra(logger: &mut dyn MkvLogger, tk: &mut MkvTrack) -> bool {
    logger.log_dbg("Inflating private data");
    match lzo1x_decompress_vec(&tk.extra_data, 1024) {
        Ok(decompressed) => {
            tk.extra_data = decompressed;
            true
        }
        Err(err) => {
            logger.log_err(&format!(
                "LZO1X private data decompression failed. Result: {}",
                err as i32
            ));
            false
        }
    }
}

/// Decompresses an LZO1X-compressed `VlcFrame` (`block_lzo1x_decompress`).
///
/// Matches upstream behavior: on failure, logs an error and returns the original frame.
pub fn block_lzo1x_decompress(logger: &mut dyn MkvLogger, in_block: VlcFrame) -> VlcFrame {
    match lzo1x_decompress_vec(&in_block.data, 1000) {
        Ok(decompressed) => {
            let mut out = VlcFrame::new(decompressed);
            copy_frame_properties(&mut out, &in_block);
            out
        }
        Err(err) => {
            logger.log_err(&format!(
                "LZO1X decompression failed. Result: {}",
                err as i32
            ));
            in_block
        }
    }
}

// ---------------------------------------------------------------------------
// Zlib / DEFLATE Decompression (RFC 1950 + RFC 1951 pure-Rust inflate)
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

    fn ensure_bits(&mut self, n: u8) -> VlcResult<()> {
        while self.bit_cnt < n {
            if self.byte_pos >= self.data.len() {
                return Err(VlcError::Generic("deflate unexpected EOF".to_string()));
            }
            self.bit_buf |= (self.data[self.byte_pos] as u32) << self.bit_cnt;
            self.byte_pos += 1;
            self.bit_cnt += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> VlcResult<u32> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let mask = (1u32 << n) - 1;
        let val = self.bit_buf & mask;
        self.bit_buf >>= n;
        self.bit_cnt -= n;
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        let discard = self.bit_cnt % 8;
        self.bit_buf >>= discard;
        self.bit_cnt -= discard;
    }

    fn read_aligned_bytes(&mut self, len: usize) -> VlcResult<&'a [u8]> {
        self.align_to_byte();
        let buffered_bytes = (self.bit_cnt / 8) as usize;
        if buffered_bytes > 0 {
            self.byte_pos -= buffered_bytes;
            self.bit_buf = 0;
            self.bit_cnt = 0;
        }
        let end = self
            .byte_pos
            .checked_add(len)
            .ok_or_else(|| VlcError::Generic("deflate length overflow".to_string()))?;
        if end > self.data.len() {
            return Err(VlcError::Generic("deflate stored block EOF".to_string()));
        }
        let slice = &self.data[self.byte_pos..end];
        self.byte_pos = end;
        Ok(slice)
    }

    fn remaining_aligned_bytes(&mut self) -> &'a [u8] {
        self.align_to_byte();
        let buffered_bytes = (self.bit_cnt / 8) as usize;
        let start = self.byte_pos.saturating_sub(buffered_bytes);
        &self.data[start..]
    }
}

const DEFLATE_MAX_BITS: usize = 15;

#[derive(Clone)]
struct HuffmanTable {
    counts: [u16; DEFLATE_MAX_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> VlcResult<Self> {
        let mut counts = [0u16; DEFLATE_MAX_BITS + 1];
        for &len in lengths {
            if len as usize > DEFLATE_MAX_BITS {
                return Err(VlcError::Generic("invalid Huffman code length".to_string()));
            }
            if len > 0 {
                counts[len as usize] += 1;
            }
        }

        let mut left: i32 = 1;
        for &count in counts.iter().skip(1) {
            left <<= 1;
            left -= count as i32;
            if left < 0 {
                return Err(VlcError::Generic("oversubscribed Huffman tree".to_string()));
            }
        }

        let mut offsets = [0u16; DEFLATE_MAX_BITS + 1];
        let mut total = 0u16;
        for bits in 1..=DEFLATE_MAX_BITS {
            offsets[bits] = total;
            total += counts[bits];
        }

        let mut symbols = vec![0u16; total as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize] as usize;
                offsets[len as usize] += 1;
                symbols[idx] = sym as u16;
            }
        }

        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut DeflateBitReader<'_>) -> VlcResult<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;

        for len in 1..=DEFLATE_MAX_BITS {
            code |= reader.read_bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                let sym_idx = (index + (code - first)) as usize;
                return self
                    .symbols
                    .get(sym_idx)
                    .copied()
                    .ok_or_else(|| VlcError::Generic("Huffman symbol out of bounds".to_string()));
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(VlcError::Generic("invalid Huffman code".to_string()))
    }
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in data {
        s1 = (s1 + b as u32) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

/// Decompresses a zlib-wrapped DEFLATE stream (`zlib_decompress_extra` / `block_zlib_decompress`).
pub fn zlib_decompress(src: &[u8]) -> VlcResult<Vec<u8>> {
    if src.len() < 6 {
        return Err(VlcError::Generic("zlib stream too short".to_string()));
    }
    let cmf = src[0];
    let flg = src[1];
    if (cmf & 0x0F) != 8 || (cmf >> 4) > 7 {
        return Err(VlcError::Generic("unsupported zlib compression method".to_string()));
    }
    if (((cmf as u16) << 8) | (flg as u16)) % 31 != 0 {
        return Err(VlcError::Generic("invalid zlib header checksum".to_string()));
    }
    if (flg & 0x20) != 0 {
        return Err(VlcError::Unsupported("zlib preset dictionary not supported".to_string()));
    }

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

    let mut reader = DeflateBitReader::new(&src[2..]);
    let mut out = Vec::new();

    loop {
        let bfinal = reader.read_bits(1)?;
        let btype = reader.read_bits(2)?;

        match btype {
            0 => {
                let hdr = reader.read_aligned_bytes(4)?;
                let len = u16::from_le_bytes([hdr[0], hdr[1]]);
                let nlen = u16::from_le_bytes([hdr[2], hdr[3]]);
                if len != !nlen {
                    return Err(VlcError::Generic("zlib stored block length mismatch".to_string()));
                }
                let payload = reader.read_aligned_bytes(len as usize)?;
                out.extend_from_slice(payload);
            }
            1 | 2 => {
                let (lit_tree, dist_tree) = if btype == 1 {
                    let mut lit_lens = [0u8; 288];
                    lit_lens[..144].fill(8);
                    lit_lens[144..256].fill(9);
                    lit_lens[256..280].fill(7);
                    lit_lens[280..288].fill(8);
                    let dist_lens = [5u8; 32];
                    (
                        HuffmanTable::from_lengths(&lit_lens)?,
                        HuffmanTable::from_lengths(&dist_lens)?,
                    )
                } else {
                    let hlit = reader.read_bits(5)? as usize + 257;
                    let hdist = reader.read_bits(5)? as usize + 1;
                    let hclen = reader.read_bits(4)? as usize + 4;
                    if hlit > 286 || hdist > 30 {
                        return Err(VlcError::Generic("invalid dynamic Huffman counts".to_string()));
                    }
                    let mut cl_lens = [0u8; 19];
                    for i in 0..hclen {
                        cl_lens[CL_ORDER[i]] = reader.read_bits(3)? as u8;
                    }
                    let cl_tree = HuffmanTable::from_lengths(&cl_lens)?;
                    let total_codes = hlit + hdist;
                    let mut lengths = Vec::with_capacity(total_codes);
                    while lengths.len() < total_codes {
                        let sym = cl_tree.decode(&mut reader)?;
                        match sym {
                            0..=15 => lengths.push(sym as u8),
                            16 => {
                                let prev = *lengths.last().ok_or_else(|| {
                                    VlcError::Generic("invalid repeat code 16".to_string())
                                })?;
                                let repeat = reader.read_bits(2)? as usize + 3;
                                lengths.resize(lengths.len() + repeat, prev);
                            }
                            17 => {
                                let repeat = reader.read_bits(3)? as usize + 3;
                                lengths.resize(lengths.len() + repeat, 0);
                            }
                            18 => {
                                let repeat = reader.read_bits(7)? as usize + 11;
                                lengths.resize(lengths.len() + repeat, 0);
                            }
                            _ => {
                                return Err(VlcError::Generic(
                                    "invalid code-length symbol".to_string(),
                                ));
                            }
                        }
                        if lengths.len() > total_codes {
                            return Err(VlcError::Generic(
                                "dynamic Huffman lengths exceeded table size".to_string(),
                            ));
                        }
                    }
                    (
                        HuffmanTable::from_lengths(&lengths[..hlit])?,
                        HuffmanTable::from_lengths(&lengths[hlit..])?,
                    )
                };

                loop {
                    let sym = lit_tree.decode(&mut reader)?;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let len_idx = (sym - 257) as usize;
                        if len_idx >= LEN_BASE.len() {
                            return Err(VlcError::Generic("invalid deflate length code".to_string()));
                        }
                        let length = LEN_BASE[len_idx] as usize
                            + reader.read_bits(LEN_EXTRA[len_idx])? as usize;
                        let dist_sym = dist_tree.decode(&mut reader)? as usize;
                        if dist_sym >= DIST_BASE.len() {
                            return Err(VlcError::Generic(
                                "invalid deflate distance code".to_string(),
                            ));
                        }
                        let distance = DIST_BASE[dist_sym] as usize
                            + reader.read_bits(DIST_EXTRA[dist_sym])? as usize;
                        if distance == 0 || distance > out.len() {
                            return Err(VlcError::Generic(
                                "deflate lookbehind out of bounds".to_string(),
                            ));
                        }
                        for _ in 0..length {
                            let b = out[out.len() - distance];
                            out.push(b);
                        }
                    }
                }
            }
            _ => return Err(VlcError::Generic("reserved deflate block type".to_string())),
        }

        if bfinal == 1 {
            break;
        }
    }

    let trailer = reader.remaining_aligned_bytes();
    if trailer.len() < 4 {
        return Err(VlcError::Generic("missing zlib Adler-32 trailer".to_string()));
    }
    let expected_adler = u32::from_be_bytes([trailer[0], trailer[1], trailer[2], trailer[3]]);
    let actual_adler = adler32(&out);
    if expected_adler != actual_adler {
        return Err(VlcError::Generic("zlib Adler-32 checksum mismatch".to_string()));
    }

    Ok(out)
}

/// Decompresses zlib-compressed track private data (`zlib_decompress_extra`).
///
/// Returns `0` on success and `1` on failure, matching the upstream `int` return contract.
pub fn zlib_decompress_extra(logger: &mut dyn MkvLogger, tk: &mut MkvTrack) -> i32 {
    logger.log_dbg("Inflating private data");
    match zlib_decompress(&tk.extra_data) {
        Ok(decompressed) => {
            tk.extra_data = decompressed;
            0
        }
        Err(err) => {
            logger.log_err(&format!(
                "Zlib decompression failed for track {}: {err}",
                tk.number
            ));
            1
        }
    }
}

/// Decompresses a zlib-compressed `VlcFrame` (`block_zlib_decompress`).
///
/// Matches upstream behavior: on failure, logs an error and returns the original frame.
pub fn block_zlib_decompress(logger: &mut dyn MkvLogger, in_block: VlcFrame) -> VlcFrame {
    match zlib_decompress(&in_block.data) {
        Ok(decompressed) => {
            let mut out = VlcFrame::new(decompressed);
            copy_frame_properties(&mut out, &in_block);
            out
        }
        Err(err) => {
            logger.log_err(&format!("Zlib decompression failed: {err}"));
            in_block
        }
    }
}

// ---------------------------------------------------------------------------
// MemToBlock & Frame Helpers
// ---------------------------------------------------------------------------

/// Copies `mem` into a newly allocated `VlcFrame` starting at `offset` (`MemToBlock`).
pub fn mem_to_block(mem: &[u8], offset: usize) -> VlcResult<VlcFrame> {
    let total = mem
        .len()
        .checked_add(offset)
        .ok_or_else(|| VlcError::InvalidArg("MemToBlock size overflow".to_string()))?;
    let mut data = vec![0u8; total];
    data[offset..].copy_from_slice(mem);
    Ok(VlcFrame::new(data))
}

fn copy_frame_properties(dst: &mut VlcFrame, src: &VlcFrame) {
    dst.pts = src.pts;
    dst.dts = src.dts;
    dst.length = src.length;
    dst.flags = src.flags;
    dst.nb_samples = src.nb_samples;
}

// ---------------------------------------------------------------------------
// RealAudio / Cook Private Data & Deinterleaving
// ---------------------------------------------------------------------------

/// Big-endian cursor helper (`ByteReader` from `util.hpp`).
#[derive(Debug, Clone)]
pub struct ByteReader<'a> {
    reader: &'a [u8],
    error: bool,
}

impl<'a> ByteReader<'a> {
    pub fn new(reader: &'a [u8]) -> Self {
        Self {
            reader,
            error: false,
        }
    }

    pub fn skip(&mut self, bytes: usize) -> bool {
        if self.error {
            return false;
        }
        if self.reader.len() < bytes {
            self.reader = &[];
            self.error = true;
            return false;
        }
        self.reader = &self.reader[bytes..];
        true
    }

    pub fn get_be16(&mut self) -> u16 {
        if self.error {
            return 0;
        }
        if self.reader.len() < 2 {
            self.reader = &[];
            self.error = true;
            return 0;
        }
        let v = u16::from_be_bytes([self.reader[0], self.reader[1]]);
        self.reader = &self.reader[2..];
        v
    }

    pub fn get_be32(&mut self) -> u32 {
        if self.error {
            return 0;
        }
        if self.reader.len() < 4 {
            self.reader = &[];
            self.error = true;
            return 0;
        }
        let v = u32::from_be_bytes([
            self.reader[0],
            self.reader[1],
            self.reader[2],
            self.reader[3],
        ]);
        self.reader = &self.reader[4..];
        v
    }

    pub fn has_errors(&self) -> bool {
        self.error
    }
}

/// RealAudio common header layout (`real_audio_private`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RealAudioPrivate {
    pub fourcc: u32,
    pub version: u16,
    pub unknown1: u16,
    pub unknown2: [u8; 12],
    pub unknown3: u16,
    pub flavor: u16,
    pub coded_frame_size: u32,
    pub unknown4: [u32; 3],
    pub sub_packet_h: u16,
    pub frame_size: u16,
    pub sub_packet_size: u16,
    pub unknown5: u16,
}

/// RealAudio v4 header layout (`real_audio_private_v4`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RealAudioPrivateV4 {
    pub header: RealAudioPrivate,
    pub sample_rate: u16,
    pub unknown: u16,
    pub sample_size: u16,
    pub channels: u16,
}

/// RealAudio v5 header layout (`real_audio_private_v5`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RealAudioPrivateV5 {
    pub header: RealAudioPrivate,
    pub unknown1: u32,
    pub unknown2: u16,
    pub sample_rate: u16,
    pub unknown3: u16,
    pub sample_size: u16,
    pub channels: u16,
}

/// RealAudio Cook/ATRAC3 private track data (`Cook_PrivateTrackData`).
#[derive(Debug, Clone, Default)]
pub struct CookPrivateTrackData {
    pub raw_extra: Vec<u8>,
    pub coded_frame_size: u32,
    pub sub_packet_h: u16,
    pub frame_size: u16,
    pub subpacket_size: u16,
    pub rate: u16,
    pub bits_per_sample: u16,
    pub channels: u16,
    pub subpackets: Vec<Option<VlcFrame>>,
    pub subpacket_idx: usize,
}

impl CookPrivateTrackData {
    pub fn new(extra_data: &[u8]) -> Self {
        Self {
            raw_extra: extra_data.to_vec(),
            ..Self::default()
        }
    }

    /// Parses the RealAudio Cook/ATRAC3 private header (`Cook_PrivateTrackData::Init`).
    pub fn init(&mut self) -> bool {
        let mut bytes = ByteReader::new(&self.raw_extra);

        // real_audio_private
        bytes.skip(4); // fourcc
        let version = bytes.get_be16();
        bytes.skip(2); // unknown1
        bytes.skip(12); // unknown2
        bytes.skip(2); // unknown3
        bytes.skip(2); // flavor
        self.coded_frame_size = bytes.get_be32();
        bytes.skip(3 * 4); // unknown4
        self.sub_packet_h = bytes.get_be16();
        self.frame_size = bytes.get_be16();
        self.subpacket_size = bytes.get_be16();
        bytes.skip(2); // unknown5

        if self.subpacket_size == 0 {
            return false;
        }

        if version == 4 {
            self.rate = bytes.get_be16();
            bytes.skip(2); // unknown
            self.bits_per_sample = bytes.get_be16();
            self.channels = bytes.get_be16();
        } else if version == 5 {
            bytes.skip(4); // unknown1
            bytes.skip(2); // unknown2
            self.rate = bytes.get_be16();
            bytes.skip(2); // unknown3
            self.bits_per_sample = bytes.get_be16();
            self.channels = bytes.get_be16();
        } else {
            return false;
        }

        if bytes.has_errors() {
            return false;
        }

        let count = (self.sub_packet_h as usize)
            .saturating_mul(self.frame_size as usize)
            / (self.subpacket_size as usize);
        self.subpackets.clear();
        self.subpackets.resize(count, None);
        self.subpacket_idx = 0;

        true
    }
}

/// Deinterleaves and dispatches RealAudio Cook / ATRAC3 packets (`handle_real_audio`).
pub fn handle_real_audio<O: EsOutSink, L: MkvLogger>(
    demux: &mut DemuxContext<'_, O, L>,
    tk: &mut MkvTrack,
    blk: &VlcFrame,
    pts: VlcTick,
) {
    let Some(mut sys) = tk.sys.take() else {
        return;
    };

    if tk.last_dts == VLC_TICK_INVALID {
        for slot in &mut sys.subpackets {
            *slot = None;
        }
        sys.subpacket_idx = 0;

        if (blk.flags & BLOCK_FLAG_TYPE_I) == 0 {
            demux.logger.log_dbg(&format!(
                "discard non-key preroll block in track {} at {}",
                tk.number, pts
            ));
            tk.sys = Some(sys);
            return;
        }
    }

    let mut ready_frames: Vec<VlcFrame> = Vec::new();
    let mut abort_early = false;

    if tk.codec == VLC_CODEC_COOK || tk.codec == VLC_CODEC_ATRAC3 {
        if sys.subpacket_size == 0 {
            tk.sys = Some(sys);
            return;
        }
        let num = sys.frame_size / sys.subpacket_size;
        if num == 0 {
            tk.sys = Some(sys);
            return;
        }
        let y = sys.subpacket_idx / (num as usize);
        let subpacket_size = sys.subpacket_size as usize;
        let sub_packet_h = sys.sub_packet_h as usize;
        let mut offset = 0usize;

        for i in 0..(num as usize) {
            let index = sub_packet_h * i + ((sub_packet_h + 1) / 2) * (y & 1) + (y >> 1);
            if index >= sys.subpackets.len() || blk.data.len().saturating_sub(offset) < subpacket_size {
                abort_early = true;
                break;
            }

            if sys.subpackets[index].is_none() {
                let mut frame = VlcFrame::new(blk.data[offset..offset + subpacket_size].to_vec());
                frame.dts = VLC_TICK_INVALID;
                frame.pts = VLC_TICK_INVALID;
                if sys.subpacket_idx == 0 {
                    tk.last_dts = pts;
                    frame.pts = pts;
                }
                sys.subpackets[index] = Some(frame);
            }

            offset += subpacket_size;
            sys.subpacket_idx += 1;
        }
    }

    if !abort_early && sys.subpacket_idx == sys.subpackets.len() {
        for slot in &mut sys.subpackets {
            if let Some(frame) = slot.take() {
                ready_frames.push(frame);
            }
        }
        sys.subpacket_idx = 0;
    }

    tk.sys = Some(sys);

    for frame in ready_frames {
        send_block(demux, tk, frame, 1, 0);
    }
}

// ---------------------------------------------------------------------------
// WebVTT Cue Repacking (from util.cpp + modules/codec/webvtt/helpers.h)
// ---------------------------------------------------------------------------

/// Slices for WebVTT cue boxes (`struct webvtt_cueelements_s`).
#[derive(Debug, Default, Copy, Clone)]
pub struct WebVttCueElements<'a> {
    pub iden: &'a [u8],
    pub sttg: &'a [u8],
    pub payl: &'a [u8],
}

/// Computes the packed ISOBMFF `vttc` sample byte length (`WEBVTT_Pack_CueElementsGetNewSize`).
pub fn webvtt_pack_cue_elements_get_new_size(els: &WebVttCueElements<'_>) -> usize {
    8 + if !els.iden.is_empty() {
        els.iden.len() + 8
    } else {
        0
    } + if !els.sttg.is_empty() {
        els.sttg.len() + 8
    } else {
        0
    } + els.payl.len()
        + 8
}

/// Packs WebVTT cue elements into an ISOBMFF `vttc` box (`WEBVTT_Pack_CueElements`).
pub fn webvtt_pack_cue_elements(els: &WebVttCueElements<'_>, dst: &mut [u8]) {
    let total = webvtt_pack_cue_elements_get_new_size(els);
    let mut pos = 0usize;

    // root container: vttc
    dst[pos..pos + 4].copy_from_slice(&(total as u32).to_be_bytes());
    dst[pos + 4..pos + 8].copy_from_slice(b"vttc");
    pos += 8;

    // id child: iden
    if !els.iden.is_empty() {
        dst[pos..pos + 4].copy_from_slice(&((8 + els.iden.len()) as u32).to_be_bytes());
        dst[pos + 4..pos + 8].copy_from_slice(b"iden");
        dst[pos + 8..pos + 8 + els.iden.len()].copy_from_slice(els.iden);
        pos += 8 + els.iden.len();
    }

    // cue settings child: sttg
    if !els.sttg.is_empty() {
        dst[pos..pos + 4].copy_from_slice(&((8 + els.sttg.len()) as u32).to_be_bytes());
        dst[pos + 4..pos + 8].copy_from_slice(b"sttg");
        dst[pos + 8..pos + 8 + els.sttg.len()].copy_from_slice(els.sttg);
        pos += 8 + els.sttg.len();
    }

    // payload child: payl
    dst[pos..pos + 4].copy_from_slice(&((8 + els.payl.len()) as u32).to_be_bytes());
    dst[pos + 4..pos + 8].copy_from_slice(b"payl");
    dst[pos + 8..pos + 8 + els.payl.len()].copy_from_slice(els.payl);
}

/// Repacks Matroska (`S_TEXT/WEBVTT`) or WebM (`D_WEBVTT/`) cue samples into ISOBMFF `vttc` format (`WEBVTT_Repack_Sample`).
pub fn webvtt_repack_sample(block: VlcFrame, is_webm: bool, add: &[u8]) -> Option<VlcFrame> {
    let mut els = WebVttCueElements::default();

    if !is_webm {
        // S_TEXT/WEBVTT: settings and identifier live in BlockAdditions (`add`).
        if !add.is_empty() {
            if let Some(nl1) = add.iter().position(|&b| b == b'\n') {
                let iden_start = nl1 + 1;
                if iden_start < add.len() {
                    els.sttg = &add[..nl1];
                    let rest = &add[iden_start..];
                    els.iden = match rest.iter().position(|&b| b == b'\n') {
                        Some(nl2) => &rest[..nl2],
                        None => rest,
                    };
                }
            }
        }
        els.payl = &block.data;
    } else {
        // Deprecated D_WEBVTT/: iden\nsttg\npayl all inside the block.
        let data = &block.data;
        let nl1 = data.iter().position(|&b| b == b'\n')?;
        let sttg_start = nl1 + 1;
        if sttg_start == data.len() {
            return None;
        }
        let after_nl1 = &data[sttg_start..];
        let nl2 = after_nl1.iter().position(|&b| b == b'\n')?;
        let payl_start = sttg_start + nl2 + 1;
        if payl_start == data.len() {
            return None;
        }
        els.iden = &data[..nl1];
        els.sttg = &data[sttg_start..sttg_start + nl2];
        els.payl = &data[payl_start..];
    }

    let new_size = webvtt_pack_cue_elements_get_new_size(&els);
    let mut buf = vec![0u8; new_size];
    webvtt_pack_cue_elements(&els, &mut buf);

    let mut new_block = VlcFrame::new(buf);
    copy_frame_properties(&mut new_block, &block);
    Some(new_block)
}

// ---------------------------------------------------------------------------
// PCR Update & Block Dispatch
// ---------------------------------------------------------------------------

fn update_pcr_with_extra<O: EsOutSink, L: MkvLogger>(
    demux: &mut DemuxContext<'_, O, L>,
    extra: Option<(EsCategory, VlcTick)>,
) -> VlcResult<()> {
    let mut min_pcr: VlcTick = VLC_TICK_INVALID;

    for track in demux.segment.tracks.values() {
        if track.last_dts == VLC_TICK_INVALID {
            continue;
        }
        if track.cat != EsCategory::Video && track.cat != EsCategory::Audio {
            continue;
        }
        if min_pcr == VLC_TICK_INVALID || track.last_dts < min_pcr {
            min_pcr = track.last_dts;
        }
    }

    if let Some((cat, last_dts)) = extra {
        if last_dts != VLC_TICK_INVALID && (cat == EsCategory::Video || cat == EsCategory::Audio) {
            if min_pcr == VLC_TICK_INVALID || last_dts < min_pcr {
                min_pcr = last_dts;
            }
        }
    }

    if min_pcr != VLC_TICK_INVALID && min_pcr > demux.sys.pcr {
        if let Err(err) = demux.out.set_pcr(min_pcr) {
            demux.logger.log_err("ES_OUT_SET_PCR failed, aborting.");
            return Err(err);
        }
        demux.sys.pcr = min_pcr;
    }

    Ok(())
}

/// Computes the minimum `last_dts` across active audio/video tracks and updates ES PCR (`UpdatePCR`).
pub fn update_pcr<O: EsOutSink, L: MkvLogger>(
    demux: &mut DemuxContext<'_, O, L>,
) -> VlcResult<()> {
    update_pcr_with_extra(demux, None)
}

/// Reorders interleaved audio samples in place according to `chan_table` (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chan_table: &[u8; AOUT_CHAN_MAX],
    fourcc: VlcFourcc,
) {
    if buf.is_empty() || channels == 0 || (channels as usize) > AOUT_CHAN_MAX {
        return;
    }
    let sample_size = match fourcc {
        VLC_CODEC_U8 | VLC_CODEC_S8 => 1usize,
        VLC_CODEC_S16L | VLC_CODEC_S16B | VLC_CODEC_U16L | VLC_CODEC_U16B => 2usize,
        VLC_CODEC_S24L | VLC_CODEC_S24B | VLC_CODEC_U24L | VLC_CODEC_U24B => 3usize,
        VLC_CODEC_S32L | VLC_CODEC_S32B | VLC_CODEC_U32L | VLC_CODEC_U32B | VLC_CODEC_F32L
        | VLC_CODEC_F32B => 4usize,
        VLC_CODEC_F64L | VLC_CODEC_F64B => 8usize,
        _ => return,
    };

    let ch = channels as usize;
    let frame_bytes = sample_size * ch;
    let frames = buf.len() / frame_bytes;
    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];

    for f in 0..frames {
        let base = f * frame_bytes;
        let frame_slice = &mut buf[base..base + frame_bytes];
        for j in 0..ch {
            let dst_ch = chan_table[j] as usize;
            if dst_ch < ch {
                let src_off = j * sample_size;
                let dst_off = dst_ch * sample_size;
                tmp[dst_off..dst_off + sample_size]
                    .copy_from_slice(&frame_slice[src_off..src_off + sample_size]);
            }
        }
        frame_slice.copy_from_slice(&tmp[..frame_bytes]);
    }
}

/// Applies channel reordering, duration computation, discontinuity tagging, PCR initialization,
/// and sends `block` to the ES output (`send_Block`).
pub fn send_block<O: EsOutSink, L: MkvLogger>(
    demux: &mut DemuxContext<'_, O, L>,
    tk: &mut MkvTrack,
    mut block: VlcFrame,
    number_frames: u32,
    duration: u64,
) {
    if tk.cat == EsCategory::Audio && tk.chans_to_reorder != 0 {
        aout_channel_reorder(&mut block.data, tk.chans_to_reorder, &tk.chan_table, tk.codec);
    }

    if block.dts != VLC_TICK_INVALID
        && (tk.cat == EsCategory::Video || tk.cat == EsCategory::Audio)
    {
        tk.last_dts = block.dts;
    }

    if !tk.no_duration && number_frames > 0 {
        let ns = (duration as f64) * (tk.timecodescale as f64) * (demux.segment.timescale as f64);
        block.length = vlc_tick_from_ns(ns as i64) / (number_frames as i64);
    }

    if tk.discontinuity {
        block.flags |= BLOCK_FLAG_DISCONTINUITY;
        tk.discontinuity = false;
    }

    if demux.sys.pcr == VLC_TICK_INVALID {
        let _ = update_pcr_with_extra(demux, Some((tk.cat, tk.last_dts)));
    }

    demux.out.send(tk.es_id, block);
}

// ---------------------------------------------------------------------------
// WavPack Packetizer
// ---------------------------------------------------------------------------

/// Writes a 32-byte WavPack (`wvpk`) block header followed by `src` into `dst` (`fill_wvpk_block`).
///
/// `dst` must have length at least `32 + src.len()`.
pub fn fill_wvpk_block(
    version: u16,
    block_samples: u32,
    flags: u32,
    crc: u32,
    src: &[u8],
    dst: &mut [u8],
) {
    const WVPK_HEADER: [u8; 20] = [
        b'w', b'v', b'p', b'k', // ckId
        0x0, 0x0, 0x0, 0x0, // ckSize
        0x0, 0x0, // version
        0x0, // track_no
        0x0, // index_no
        0xFF, 0xFF, 0xFF, 0xFF, // total_samples
        0x0, 0x0, 0x0, 0x0, // block_index
    ];
    dst[..20].copy_from_slice(&WVPK_HEADER);
    let ck_size = (src.len() as u32).saturating_add(24);
    dst[4..8].copy_from_slice(&ck_size.to_le_bytes());
    dst[8..10].copy_from_slice(&version.to_le_bytes());
    dst[20..24].copy_from_slice(&block_samples.to_le_bytes());
    dst[24..28].copy_from_slice(&flags.to_le_bytes());
    dst[28..32].copy_from_slice(&crc.to_le_bytes());
    dst[32..32 + src.len()].copy_from_slice(src);
}

/// Packetizes Matroska WavPack blocks (single or multi-block) into standard `wvpk` frames (`packetize_wavpack`).
pub fn packetize_wavpack(tk: &MkvTrack, buffer: &[u8]) -> Option<VlcFrame> {
    let mut version = WV_DEFAULT_VERSION;
    if tk.extra_data.len() >= 2 {
        version = u16::from_le_bytes([tk.extra_data[0], tk.extra_data[1]]);
    }

    if buffer.len() < 12 {
        return None;
    }

    let block_samples = u32::from_le_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]);
    let mut pos = 4usize;
    let initial_flags = u32::from_le_bytes([
        buffer[pos],
        buffer[pos + 1],
        buffer[pos + 2],
        buffer[pos + 3],
    ]);

    if (initial_flags & WV_INITIAL_FINAL_MASK) == WV_INITIAL_FINAL_MASK {
        let crc = u32::from_le_bytes([
            buffer[pos + 4],
            buffer[pos + 5],
            buffer[pos + 6],
            buffer[pos + 7],
        ]);
        pos += 8;
        let payload = &buffer[pos..];
        let mut out = vec![0u8; payload.len() + 32];
        fill_wvpk_block(version, block_samples, initial_flags, crc, payload, &mut out);
        Some(VlcFrame::new(out))
    } else {
        let mut out = Vec::new();
        while buffer.len().saturating_sub(pos) >= 12 {
            let flags = u32::from_le_bytes([
                buffer[pos],
                buffer[pos + 1],
                buffer[pos + 2],
                buffer[pos + 3],
            ]);
            let crc = u32::from_le_bytes([
                buffer[pos + 4],
                buffer[pos + 5],
                buffer[pos + 6],
                buffer[pos + 7],
            ]);
            let bsz_raw = u32::from_le_bytes([
                buffer[pos + 8],
                buffer[pos + 9],
                buffer[pos + 10],
                buffer[pos + 11],
            ]) as usize;
            pos += 12;

            let rem = buffer.len() - pos;
            let bsz = bsz_raw.min(rem);
            let old_len = out.len();
            out.resize(old_len + bsz + 32, 0);
            fill_wvpk_block(
                version,
                block_samples,
                flags,
                crc,
                &buffer[pos..pos + bsz],
                &mut out[old_len..],
            );
            pos += bsz;
        }
        Some(VlcFrame::new(out))
    }
}

// ---------------------------------------------------------------------------
// MkvTree Logging Helpers
// ---------------------------------------------------------------------------

/// Formats a Matroska parse-tree log line with `log_depth` indentation levels (`MkvTree_va`).
pub fn format_mkv_tree(log_depth: usize, info: bool, msg: &str) -> String {
    const INDENT: &str = "|   ";
    const PREFIX_CHILD: &str = "+ ";
    const PREFIX_INFO: &str = "- ";

    let prefix = if info { PREFIX_INFO } else { PREFIX_CHILD };
    let mut out = String::with_capacity(log_depth * INDENT.len() + prefix.len() + msg.len());
    for _ in 0..log_depth {
        out.push_str(INDENT);
    }
    out.push_str(prefix);
    out.push_str(msg);
    out
}

/// Logs a child node line in the Matroska parse tree (`MkvTree`).
pub fn mkv_tree(logger: &mut dyn MkvLogger, log_depth: usize, msg: &str) {
    let line = format_mkv_tree(log_depth, false, msg);
    logger.log_dbg(&line);
}

/// Logs an info leaf line in the Matroska parse tree (`MkvTreeInfo`).
pub fn mkv_tree_info(logger: &mut dyn MkvLogger, log_depth: usize, msg: &str) {
    let line = format_mkv_tree(log_depth, true, msg);
    logger.log_dbg(&line);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_webvtt_repack_matroska_and_webm() {
        // S_TEXT/WEBVTT with settings + identifier in BlockAdditions
        let block = VlcFrame {
            data: b"Hello WebVTT".to_vec(),
            pts: 1000,
            dts: 900,
            length: 500,
            flags: BLOCK_FLAG_TYPE_I,
            nb_samples: 0,
        };
        let repacked = webvtt_repack_sample(block, false, b"line:50%\ncue-1\ncomment")
            .expect("S_TEXT/WEBVTT should repack");
        assert_eq!(repacked.pts, 1000);
        assert_eq!(repacked.dts, 900);
        assert_eq!(repacked.flags, BLOCK_FLAG_TYPE_I);
        assert_eq!(&repacked.data[4..8], b"vttc");
        let total = u32::from_be_bytes([
            repacked.data[0],
            repacked.data[1],
            repacked.data[2],
            repacked.data[3],
        ]) as usize;
        assert_eq!(total, repacked.data.len());

        // D_WEBVTT/ deprecated format with iden\nsttg\npayl in block
        let webm_blk = VlcFrame::new(b"id1\nalign:start\nLine text".to_vec());
        let webm_out =
            webvtt_repack_sample(webm_blk, true, &[]).expect("D_WEBVTT/ should repack");
        assert_eq!(&webm_out.data[4..8], b"vttc");
        assert!(webm_out.data.windows(4).any(|w| w == b"iden"));
        assert!(webm_out.data.windows(4).any(|w| w == b"sttg"));
        assert!(webm_out.data.windows(4).any(|w| w == b"payl"));

        // Invalid D_WEBVTT/ missing second newline returns None
        let invalid_webm = VlcFrame::new(b"onlyone\n".to_vec());
        assert!(webvtt_repack_sample(invalid_webm, true, &[]).is_none());
    }

    #[test]
    fn test_wavpack_single_and_multiblock() {
        let mut tk = MkvTrack::new(1, EsCategory::Audio);
        tk.extra_data = vec![0x05, 0x04]; // version 0x0405

        // Single block: block_samples=1024, flags=0x1800, crc=0x12345678, payload=[1,2,3,4]
        let mut single = Vec::new();
        single.extend_from_slice(&1024u32.to_le_bytes());
        single.extend_from_slice(&0x1800u32.to_le_bytes());
        single.extend_from_slice(&0x1234_5678u32.to_le_bytes());
        single.extend_from_slice(&[1, 2, 3, 4]);

        let pkt = packetize_wavpack(&tk, &single).expect("single wavpack block");
        assert_eq!(pkt.data.len(), 32 + 4);
        assert_eq!(&pkt.data[0..4], b"wvpk");
        assert_eq!(u32::from_le_bytes(pkt.data[4..8].try_into().unwrap()), 28);
        assert_eq!(u16::from_le_bytes(pkt.data[8..10].try_into().unwrap()), 0x0405);
        assert_eq!(u32::from_le_bytes(pkt.data[20..24].try_into().unwrap()), 1024);
        assert_eq!(u32::from_le_bytes(pkt.data[24..28].try_into().unwrap()), 0x1800);
        assert_eq!(u32::from_le_bytes(pkt.data[28..32].try_into().unwrap()), 0x1234_5678);
        assert_eq!(&pkt.data[32..36], &[1, 2, 3, 4]);

        // Multiblock: flags=0x0800 (not both 0x1800), 2 sub-blocks
        let mut multi = Vec::new();
        multi.extend_from_slice(&512u32.to_le_bytes()); // block_samples
        multi.extend_from_slice(&0x0800u32.to_le_bytes()); // sub-block 1 flags
        multi.extend_from_slice(&0xAAAA_BBBBu32.to_le_bytes()); // crc1
        multi.extend_from_slice(&2u32.to_le_bytes()); // bsz1 = 2
        multi.extend_from_slice(&[0xAA, 0xBB]);
        multi.extend_from_slice(&0x1000u32.to_le_bytes()); // sub-block 2 flags
        multi.extend_from_slice(&0xCCCC_DDDDu32.to_le_bytes()); // crc2
        multi.extend_from_slice(&3u32.to_le_bytes()); // bsz2 = 3
        multi.extend_from_slice(&[0x11, 0x22, 0x33]);

        let mpkt = packetize_wavpack(&tk, &multi).expect("multi wavpack block");
        assert_eq!(mpkt.data.len(), (32 + 2) + (32 + 3));
        assert_eq!(&mpkt.data[0..4], b"wvpk");
        assert_eq!(&mpkt.data[34..38], b"wvpk");
        assert_eq!(&mpkt.data[66..69], &[0x11, 0x22, 0x33]);
    }

    #[test]
    fn test_cook_private_init_and_real_audio_deinterleave() {
        // Construct RealAudio v5 private header (54 bytes)
        let mut hdr = Vec::new();
        hdr.extend_from_slice(b".ra5"); // fourcc
        hdr.extend_from_slice(&5u16.to_be_bytes()); // version = 5
        hdr.extend_from_slice(&[0u8; 2]); // unknown1
        hdr.extend_from_slice(&[0u8; 12]); // unknown2
        hdr.extend_from_slice(&[0u8; 2]); // unknown3
        hdr.extend_from_slice(&[0u8; 2]); // flavor
        hdr.extend_from_slice(&128u32.to_be_bytes()); // coded_frame_size
        hdr.extend_from_slice(&[0u8; 12]); // unknown4
        hdr.extend_from_slice(&2u16.to_be_bytes()); // sub_packet_h = 2
        hdr.extend_from_slice(&4u16.to_be_bytes()); // frame_size = 4
        hdr.extend_from_slice(&2u16.to_be_bytes()); // subpacket_size = 2
        hdr.extend_from_slice(&[0u8; 2]); // unknown5
        hdr.extend_from_slice(&[0u8; 4]); // v5 unknown1
        hdr.extend_from_slice(&[0u8; 2]); // v5 unknown2
        hdr.extend_from_slice(&44100u16.to_be_bytes()); // sample_rate
        hdr.extend_from_slice(&[0u8; 2]); // v5 unknown3
        hdr.extend_from_slice(&16u16.to_be_bytes()); // sample_size
        hdr.extend_from_slice(&2u16.to_be_bytes()); // channels

        let mut cook = CookPrivateTrackData::new(&hdr);
        assert!(cook.init());
        assert_eq!(cook.coded_frame_size, 128);
        assert_eq!(cook.sub_packet_h, 2);
        assert_eq!(cook.frame_size, 4);
        assert_eq!(cook.subpacket_size, 2);
        assert_eq!(cook.rate, 44100);
        assert_eq!(cook.bits_per_sample, 16);
        assert_eq!(cook.channels, 2);
        assert_eq!(cook.subpackets.len(), 4); // 2 * 4 / 2 = 4

        let mut tk = MkvTrack::new(1, EsCategory::Audio);
        tk.codec = VLC_CODEC_COOK;
        tk.es_id = 7;
        tk.sys = Some(cook);

        let mut sys = DemuxSys::default();
        let mut segment = MatroskaSegment::default();
        let mut out = RecordingEsOut::default();
        let mut logger = VecLogger::default();
        let mut demux = DemuxContext {
            sys: &mut sys,
            segment: &mut segment,
            out: &mut out,
            logger: &mut logger,
        };

        // First block without key flag is discarded as preroll
        let preroll = VlcFrame::new(vec![1, 2, 3, 4]);
        handle_real_audio(&mut demux, &mut tk, &preroll, 1000);
        assert!(demux.out.sent.is_empty());

        // First key block fills 2 subpackets (index 0, 2)
        let mut blk1 = VlcFrame::new(vec![10, 11, 12, 13]);
        blk1.flags = BLOCK_FLAG_TYPE_I;
        handle_real_audio(&mut demux, &mut tk, &blk1, 2000);
        assert!(demux.out.sent.is_empty());

        // Second block fills remaining 2 subpackets (index 1, 3) and flushes all 4
        let blk2 = VlcFrame::new(vec![20, 21, 22, 23]);
        handle_real_audio(&mut demux, &mut tk, &blk2, 3000);
        assert_eq!(demux.out.sent.len(), 4);
        assert_eq!(demux.out.sent[0].1.pts, 2000);
        assert_eq!(demux.out.sent[0].1.data, vec![10, 11]);
        assert_eq!(demux.out.sent[1].1.data, vec![20, 21]);
        assert_eq!(demux.out.sent[2].1.data, vec![12, 13]);
        assert_eq!(demux.out.sent[3].1.data, vec![22, 23]);
        assert_eq!(demux.sys.pcr, 2000);
    }

    #[test]
    fn test_zlib_and_lzo1x_decompression_and_mkv_tree() {
        // Zlib stored block for b"Hello" (Adler-32 = 0x058C01F5)
        let zlib_stored = [
            0x78, 0x01, // CMF/FLG (no dict, fastest)
            0x01, // BFINAL=1, BTYPE=00 (stored)
            0x05, 0x00, 0xFA, 0xFF, // LEN=5, NLEN=!5
            b'H', b'e', b'l', b'l', b'o', // payload
            0x05, 0x8C, 0x01, 0xF5, // Adler-32("Hello")
        ];
        let mut logger = VecLogger::default();
        let mut tk = MkvTrack::new(2, EsCategory::Video);
        tk.extra_data = zlib_stored.to_vec();
        assert_eq!(zlib_decompress_extra(&mut logger, &mut tk), 0);
        assert_eq!(tk.extra_data, b"Hello");

        // LZO1X stream encoding b"ABCD" then M4 EOS (0x11, 0x00, 0x00)
        // First byte: 17 + 4 = 21 -> copies 4? No: 18..21 copies (byte-17)=1..4?
        // Actually in lzokay: 22..255 copies (byte-17)=5..238; 18..21 copies (byte-17)=1..4 with state=1..4.
        // Wait: 21 - 17 = 4 literals (state=4). Then M4 EOS (0x11, 0x00, 0x00) has lblen = (0x11 & 0x7)+2 = 3.
        let lzo_stream = [21u8, b'A', b'B', b'C', b'D', 0x11, 0x00, 0x00];
        let blk = VlcFrame::new(lzo_stream.to_vec());
        let out = block_lzo1x_decompress(&mut logger, blk);
        assert_eq!(out.data, b"ABCD");

        // MkvTree formatting
        mkv_tree(&mut logger, 2, "Tracks");
        mkv_tree_info(&mut logger, 1, "SegmentUID");
        assert_eq!(
            logger.dbg_messages.last().unwrap(),
            "|   - SegmentUID"
        );
        assert_eq!(
            logger.dbg_messages[logger.dbg_messages.len() - 2],
            "|   |   + Tracks"
        );
    }

    #[test]
    fn test_mem_to_block_and_send_block_pcr() {
        let blk = mem_to_block(b"payload", 3).expect("mem_to_block");
        assert_eq!(blk.data, b"\0\0\0payload");
        assert!(mem_to_block(b"a", usize::MAX).is_err());

        let mut sys = DemuxSys::default();
        let mut segment = MatroskaSegment::default();
        let mut t1 = MkvTrack::new(1, EsCategory::Video);
        t1.last_dts = 5_000;
        let mut t2 = MkvTrack::new(2, EsCategory::Audio);
        t2.es_id = 3;
        t2.discontinuity = true;
        t2.chans_to_reorder = 2;
        t2.chan_table[0] = 1;
        t2.chan_table[1] = 0;
        t2.codec = VLC_CODEC_S16L;
        segment.tracks.insert(1, t1);

        let mut out = RecordingEsOut::default();
        let mut logger = VecLogger::default();
        let mut demux = DemuxContext {
            sys: &mut sys,
            segment: &mut segment,
            out: &mut out,
            logger: &mut logger,
        };

        let mut frame = VlcFrame::new(vec![1, 0, 2, 0]);
        frame.dts = 3_000;
        send_block(&mut demux, &mut t2, frame, 2, 4);

        assert_eq!(demux.sys.pcr, 3_000);
        assert_eq!(demux.out.pcrs, vec![3_000]);
        assert!(!t2.discontinuity);
        let (es_id, sent) = &demux.out.sent[0];
        assert_eq!(*es_id, 3);
        assert_eq!(sent.data, vec![2, 0, 1, 0]);
        assert_eq!(sent.length, 2_000);
        assert_ne!(sent.flags & BLOCK_FLAG_DISCONTINUITY, 0);
    }
}
