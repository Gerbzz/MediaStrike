//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/inflate.c`.
//!
//! Upstream source: `modules/stream_filter/inflate.c`
//! Copyright © 2016 Rémi Denis-Courmont (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Provides a non-seekable VLC stream filter (`"stream_filter"`, priority 330)
//! that detects RFC 1950 (zlib) and RFC 1952 (gzip) compressed byte streams
//! per RFC 6713 and decompresses them using a pure-Rust streaming RFC 1951
//! DEFLATE engine.

use std::collections::HashMap;

use crate::prelude::*;

/// Input staging buffer size (`unsigned char buffer[16384]` in `stream_sys_t`).
pub const INFLATE_BUFFER_SIZE: usize = 16384;

/// Window bits parameter for raw zlib streams (`inflateInit2(..., 15)`).
pub const ZLIB_WINDOW_BITS: i32 = 15;

/// Window bits parameter for gzip streams (`inflateInit2(..., 15 + 32)`).
pub const GZIP_WINDOW_BITS: i32 = 15 + 32;

/// VLC module capability name (`set_capability("stream_filter", 330)`).
pub const MODULE_CAPABILITY: &str = "stream_filter";

/// VLC module capability priority.
pub const MODULE_PRIORITY: i32 = 330;

/// VLC module description (`N_("Zlib decompression filter")`).
pub const MODULE_DESCRIPTION: &str = "Zlib decompression filter";

/// DEFLATE sliding window size (32 KiB).
const WINDOW_SIZE: usize = 32768;
const WINDOW_MASK: usize = WINDOW_SIZE - 1;
const MAX_HUFF_BITS: usize = 15;
const MOD_ADLER: u32 = 65521;

/// Code length alphabet order for dynamic Huffman headers (RFC 1951 §3.2.7).
const CODELEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Base lengths for literal/length symbols 257..=285 (RFC 1951 §3.2.5).
const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];

/// Extra bits for literal/length symbols 257..=285 (RFC 1951 §3.2.5).
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

/// Base distances for distance symbols 0..=29 (RFC 1951 §3.2.5).
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

/// Extra bits for distance symbols 0..=29 (RFC 1951 §3.2.5).
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// Detected compression container format.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompressionFormat {
    /// RFC 1950 zlib stream (`window_bits = 15`).
    Zlib,
    /// RFC 1952 gzip stream (`window_bits = 15 + 32`).
    Gzip,
}

impl CompressionFormat {
    /// Returns the zlib `inflateInit2` window-bits parameter for this format.
    pub const fn window_bits(self) -> i32 {
        match self {
            Self::Zlib => ZLIB_WINDOW_BITS,
            Self::Gzip => GZIP_WINDOW_BITS,
        }
    }

    /// Parses a zlib `window_bits` parameter (`15` for zlib, `47` for gzip).
    pub const fn from_window_bits(bits: i32) -> Option<Self> {
        match bits {
            ZLIB_WINDOW_BITS => Some(Self::Zlib),
            GZIP_WINDOW_BITS => Some(Self::Gzip),
            _ => None,
        }
    }
}

/// Detects zlib or gzip framing from the first two peeked bytes (RFC 6713).
pub fn detect_format(peek: &[u8]) -> Option<CompressionFormat> {
    if peek.len() < 2 {
        return None;
    }

    let cmf = peek[0];
    let flg = peek[1];
    let check = u16::from_be_bytes([cmf, flg]);

    if (cmf & 0x0F) == 8 && (cmf >> 4) < 8 && (check % 31) == 0 {
        Some(CompressionFormat::Zlib)
    } else if cmf == 0x1F && flg == 0x8B {
        Some(CompressionFormat::Gzip)
    } else {
        None
    }
}

/// Flush mode mirroring zlib `inflate(..., flush)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FlushMode {
    NoFlush,
    SyncFlush,
    Finish,
}

/// Return status mirroring zlib `inflate` return codes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InflateStatus {
    /// `Z_OK`: progress made; call again for more data.
    Ok,
    /// `Z_STREAM_END`: full compressed stream and trailer verified.
    StreamEnd,
    /// `Z_BUF_ERROR`: no progress possible without more input or output space.
    BufError,
    /// `Z_DATA_ERROR`: malformed header, corrupt DEFLATE stream, or bad checksum.
    DataError,
    /// `Z_NEED_DICT`: zlib header requests a preset dictionary (`FDICT` set).
    NeedDict,
}

/// Stream control queries handled by `Control()` in `inflate.c`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    GetMeta,
    GetContentType,
    GetSignal,
    SetPauseState(bool),
    GetMtime,
    GetSize,
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    SetTitle(i32),
    SetSeekpoint(i32),
    SetPrivateIdState { id: i32, state: bool },
    SetPrivateIdCa(Vec<u8>),
    GetPrivateIdState(i32),
    Unknown(i32),
}

/// Typed responses returned by [`UpstreamStream::control`] / [`InflateFilter::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlValue {
    Ack,
    Bool(bool),
    Tick(VlcTick),
    Size(u64),
    Meta(VlcMeta),
    ContentType(String),
    Signal { quality: f64, strength: f64 },
    Mtime(u64),
}

/// Abstraction over the upstream `stream_t *s` accessed by `inflate.c`.
pub trait UpstreamStream {
    /// Peeks up to `len` bytes without consuming them (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;

    /// Reads up to `buf.len()` bytes (`vlc_stream_Read`). Returns `0` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Forwards control queries (`vlc_stream_vaControl`).
    fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlValue>;
}

/// In-memory [`UpstreamStream`] implementation for standalone use and testing.
#[derive(Debug, Clone)]
pub struct SliceStream {
    data: Vec<u8>,
    pos: usize,
    max_read_chunk: usize,
    can_pause: bool,
    can_control_pace: bool,
    pts_delay: VlcTick,
    content_type: Option<String>,
    meta: VlcMeta,
    mtime: u64,
    paused: bool,
}

impl SliceStream {
    /// Creates an upstream stream backed by `data`.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            max_read_chunk: usize::MAX,
            can_pause: true,
            can_control_pace: true,
            pts_delay: vlc_tick_from_ms(300),
            content_type: None,
            meta: VlcMeta::new(),
            mtime: 0,
            paused: false,
        }
    }

    /// Limits each `read` call to at most `chunk` bytes (useful for chunked I/O tests).
    pub fn with_max_read_chunk(mut self, chunk: usize) -> Self {
        self.max_read_chunk = chunk.max(1);
        self
    }

    /// Sets the content-type string returned for `StreamControlQuery::GetContentType`.
    pub fn with_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }
}

impl UpstreamStream for SliceStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let end = self.pos.saturating_add(len).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let remaining = self.data.len().saturating_sub(self.pos);
        let n = remaining.min(buf.len()).min(self.max_read_chunk);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamControlQuery::CanSeek | StreamControlQuery::CanFastSeek => {
                Ok(StreamControlValue::Bool(false))
            }
            StreamControlQuery::CanPause => Ok(StreamControlValue::Bool(self.can_pause)),
            StreamControlQuery::CanControlPace => {
                Ok(StreamControlValue::Bool(self.can_control_pace))
            }
            StreamControlQuery::GetPtsDelay => Ok(StreamControlValue::Tick(self.pts_delay)),
            StreamControlQuery::GetMeta => Ok(StreamControlValue::Meta(self.meta.clone())),
            StreamControlQuery::GetContentType => Ok(StreamControlValue::ContentType(
                self.content_type.clone().unwrap_or_default(),
            )),
            StreamControlQuery::GetSignal => Ok(StreamControlValue::Signal {
                quality: 1.0,
                strength: 1.0,
            }),
            StreamControlQuery::SetPauseState(paused) => {
                self.paused = paused;
                Ok(StreamControlValue::Ack)
            }
            StreamControlQuery::GetMtime => Ok(StreamControlValue::Mtime(self.mtime)),
            _ => Err(VlcError::Generic("unsupported upstream control query".into())),
        }
    }
}

/// Computes standard RFC 1950 Adler-32 checksum.
pub fn adler32_update(state: u32, data: &[u8]) -> u32 {
    let mut s1 = state & 0xFFFF;
    let mut s2 = (state >> 16) & 0xFFFF;
    for &b in data {
        s1 = (s1 + b as u32) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

/// Updates IEEE 802.3 / RFC 1952 CRC-32 checksum (pass `0` initially).
pub fn crc32_update(crc: u32, data: &[u8]) -> u32 {
    let mut c = !crc;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            let mask = (c & 1).wrapping_neg();
            c = (c >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !c
}

/// Canonical Huffman decoding table (RFC 1951 §3.2.2).
#[derive(Debug, Clone)]
struct HuffmanTable {
    counts: [u16; MAX_HUFF_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> Result<Self, ()> {
        let mut counts = [0u16; MAX_HUFF_BITS + 1];
        for &len in lengths {
            if (len as usize) > MAX_HUFF_BITS {
                return Err(());
            }
            counts[len as usize] += 1;
        }

        if counts[0] as usize == lengths.len() {
            // Empty tree (valid for unused distance tree).
            return Ok(Self {
                counts,
                symbols: Vec::new(),
            });
        }

        // Verify codes are not oversubscribed.
        let mut left: i32 = 1;
        for &c in &counts[1..=MAX_HUFF_BITS] {
            left <<= 1;
            left -= c as i32;
            if left < 0 {
                return Err(());
            }
        }

        let mut offsets = [0u16; MAX_HUFF_BITS + 1];
        let mut sum: u16 = 0;
        for len in 1..MAX_HUFF_BITS {
            sum = sum.saturating_add(counts[len]);
            offsets[len + 1] = sum;
        }

        let total_assigned = sum.saturating_add(counts[MAX_HUFF_BITS]) as usize;
        let mut symbols = vec![0u16; total_assigned];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let idx = offsets[len as usize] as usize;
                offsets[len as usize] += 1;
                symbols[idx] = sym as u16;
            }
        }

        Ok(Self { counts, symbols })
    }

    fn fixed_lit() -> Self {
        let mut lengths = [0u8; 288];
        lengths[..144].fill(8);
        lengths[144..256].fill(9);
        lengths[256..280].fill(7);
        lengths[280..288].fill(8);
        Self::from_lengths(&lengths).expect("fixed literal table is valid")
    }

    fn fixed_dist() -> Self {
        let lengths = [5u8; 32];
        Self::from_lengths(&lengths).expect("fixed distance table is valid")
    }
}

/// Incremental canonical Huffman symbol decoder state.
#[derive(Debug, Clone, Copy, Default)]
struct HuffDecodeCursor {
    len: usize,
    code: i32,
    first: i32,
    index: usize,
}

impl HuffDecodeCursor {
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Bitstream, sliding window, and checksum state kept disjoint from `phase`
/// so state-machine arms can borrow both cleanly.
#[derive(Debug, Clone)]
struct InflateCore {
    format: CompressionFormat,
    bfinal: bool,
    bit_buf: u64,
    bit_count: u8,
    huff_cursor: HuffDecodeCursor,
    window: Vec<u8>,
    window_pos: usize,
    window_filled: usize,
    adler32: u32,
    crc32: u32,
    header_crc32: u32,
    total_out: u64,
    total_in: u64,
}

impl InflateCore {
    fn new(format: CompressionFormat) -> Self {
        Self {
            format,
            bfinal: false,
            bit_buf: 0,
            bit_count: 0,
            huff_cursor: HuffDecodeCursor::default(),
            window: vec![0u8; WINDOW_SIZE],
            window_pos: 0,
            window_filled: 0,
            adler32: 1,
            crc32: 0,
            header_crc32: 0,
            total_out: 0,
            total_in: 0,
        }
    }

    fn pull_byte(&mut self, input: &[u8], in_pos: &mut usize) -> Option<u8> {
        if *in_pos < input.len() {
            let b = input[*in_pos];
            *in_pos += 1;
            self.total_in += 1;
            Some(b)
        } else {
            None
        }
    }

    fn ensure_bits(&mut self, n: u8, input: &[u8], in_pos: &mut usize) -> bool {
        while self.bit_count < n {
            let Some(b) = self.pull_byte(input, in_pos) else {
                return false;
            };
            self.bit_buf |= (b as u64) << self.bit_count;
            self.bit_count += 8;
        }
        true
    }

    fn take_bits(&mut self, n: u8) -> u32 {
        let mask = (1u64 << n) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= n;
        self.bit_count -= n;
        val
    }

    fn align_to_byte(&mut self) {
        let discard = self.bit_count & 7;
        self.bit_buf >>= discard;
        self.bit_count -= discard;
    }

    fn read_byte_aligned(&mut self, input: &[u8], in_pos: &mut usize) -> Option<u8> {
        if self.bit_count >= 8 {
            let b = (self.bit_buf & 0xFF) as u8;
            self.bit_buf >>= 8;
            self.bit_count -= 8;
            Some(b)
        } else {
            self.pull_byte(input, in_pos)
        }
    }

    fn copy_from_window(&self, dist: usize) -> u8 {
        let src_idx = (self.window_pos + WINDOW_SIZE - dist) & WINDOW_MASK;
        self.window[src_idx]
    }

    fn emit_byte(&mut self, byte: u8, output: &mut [u8], out_pos: &mut usize) {
        self.window[self.window_pos] = byte;
        self.window_pos = (self.window_pos + 1) & WINDOW_MASK;
        if self.window_filled < WINDOW_SIZE {
            self.window_filled += 1;
        }
        match self.format {
            CompressionFormat::Zlib => self.adler32 = adler32_update(self.adler32, &[byte]),
            CompressionFormat::Gzip => self.crc32 = crc32_update(self.crc32, &[byte]),
        }
        self.total_out += 1;
        output[*out_pos] = byte;
        *out_pos += 1;
    }

    fn decode_huff_symbol(
        &mut self,
        table: &HuffmanTable,
        input: &[u8],
        in_pos: &mut usize,
    ) -> Result<Option<u16>, ()> {
        if table.symbols.is_empty() {
            return Err(());
        }
        if self.huff_cursor.len == 0 {
            self.huff_cursor.len = 1;
        }

        while self.huff_cursor.len <= MAX_HUFF_BITS {
            if !self.ensure_bits(1, input, in_pos) {
                return Ok(None);
            }
            let bit = self.take_bits(1) as i32;
            self.huff_cursor.code |= bit;
            let count = table.counts[self.huff_cursor.len] as i32;
            if self.huff_cursor.code - count < self.huff_cursor.first {
                let sym_idx = self.huff_cursor.index
                    + (self.huff_cursor.code - self.huff_cursor.first) as usize;
                let sym = table.symbols[sym_idx];
                self.huff_cursor.reset();
                return Ok(Some(sym));
            }
            self.huff_cursor.index += count as usize;
            self.huff_cursor.first += count;
            self.huff_cursor.first <<= 1;
            self.huff_cursor.code <<= 1;
            self.huff_cursor.len += 1;
        }

        self.huff_cursor.reset();
        Err(())
    }
}

/// Internal state machine for [`ZStream`].
#[derive(Debug, Clone)]
enum InflatePhase {
    ZlibHeader {
        buf: [u8; 2],
        len: usize,
    },
    GzipFixedHeader {
        buf: [u8; 10],
        len: usize,
    },
    GzipExtraLen {
        flg: u8,
        buf: [u8; 2],
        len: usize,
    },
    GzipExtraData {
        flg: u8,
        rem: usize,
    },
    GzipNullString {
        flg: u8,
        next_flag: u8,
    },
    GzipHcrc {
        buf: [u8; 2],
        len: usize,
    },
    BlockHeader,
    StoredLen {
        buf: [u8; 4],
        len: usize,
    },
    StoredData {
        rem: usize,
    },
    DynCounts,
    DynCodeLenCodes {
        nlits: usize,
        ndist: usize,
        ncode: usize,
        idx: usize,
        cl_lengths: [u8; 19],
    },
    DynDecodeLengths {
        nlits: usize,
        ndist: usize,
        cl_table: HuffmanTable,
        lengths: Vec<u8>,
    },
    DynRepeatExtra {
        nlits: usize,
        ndist: usize,
        cl_table: HuffmanTable,
        lengths: Vec<u8>,
        sym: u16,
    },
    HuffmanSymbol,
    LengthExtra {
        sym: u16,
    },
    DistSymbol {
        copy_len: usize,
    },
    DistExtra {
        copy_len: usize,
        sym: u16,
    },
    CopyMatch {
        copy_dist: usize,
        copy_len: usize,
    },
    Trailer {
        buf: [u8; 8],
        len: usize,
        expected_len: usize,
    },
    StreamEnd,
    Error(InflateStatus),
}

/// Pure-Rust streaming zlib/gzip/DEFLATE decompressor (`z_stream` equivalent).
#[derive(Debug, Clone)]
pub struct ZStream {
    core: InflateCore,
    lit_table: HuffmanTable,
    dist_table: HuffmanTable,
    phase: InflatePhase,
}

impl ZStream {
    /// Initializes a new decompressor for the specified `window_bits` (`15` or `15 + 32`).
    pub fn init2(window_bits: i32) -> VlcResult<Self> {
        let format = CompressionFormat::from_window_bits(window_bits).ok_or_else(|| {
            VlcError::Generic(format!("unsupported zlib window_bits ({window_bits})"))
        })?;
        Ok(Self::new(format))
    }

    /// Creates a new decompressor for `format`.
    pub fn new(format: CompressionFormat) -> Self {
        let phase = match format {
            CompressionFormat::Zlib => InflatePhase::ZlibHeader {
                buf: [0; 2],
                len: 0,
            },
            CompressionFormat::Gzip => InflatePhase::GzipFixedHeader {
                buf: [0; 10],
                len: 0,
            },
        };

        Self {
            core: InflateCore::new(format),
            lit_table: HuffmanTable::fixed_lit(),
            dist_table: HuffmanTable::fixed_dist(),
            phase,
        }
    }

    /// Total compressed input bytes consumed so far.
    pub fn total_in(&self) -> u64 {
        self.core.total_in
    }

    /// Total uncompressed output bytes produced so far.
    pub fn total_out(&self) -> u64 {
        self.core.total_out
    }

    /// Returns `true` when the full stream and trailer have been decoded.
    pub fn is_finished(&self) -> bool {
        matches!(self.phase, InflatePhase::StreamEnd)
    }

    /// Decompresses bytes from `input` into `output`.
    ///
    /// Returns `(bytes_consumed, bytes_written, status)`.
    pub fn inflate(
        &mut self,
        input: &[u8],
        output: &mut [u8],
        _flush: FlushMode,
    ) -> (usize, usize, InflateStatus) {
        let mut in_pos = 0usize;
        let mut out_pos = 0usize;

        let stall_status = |in_p: usize, out_p: usize| -> InflateStatus {
            if in_p > 0 || out_p > 0 {
                InflateStatus::Ok
            } else {
                InflateStatus::BufError
            }
        };

        loop {
            match &mut self.phase {
                InflatePhase::StreamEnd => {
                    return (in_pos, out_pos, InflateStatus::StreamEnd);
                }
                InflatePhase::Error(err) => {
                    let status = *err;
                    return (in_pos, out_pos, status);
                }
                InflatePhase::ZlibHeader { buf, len } => {
                    while *len < 2 {
                        let Some(b) = self.core.pull_byte(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        buf[*len] = b;
                        *len += 1;
                    }
                    let cmf = buf[0];
                    let flg = buf[1];
                    let check = u16::from_be_bytes([cmf, flg]);
                    if (cmf & 0x0F) != 8 || (cmf >> 4) >= 8 || (check % 31) != 0 {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                    if (flg & 0x20) != 0 {
                        self.phase = InflatePhase::Error(InflateStatus::NeedDict);
                        return (in_pos, out_pos, InflateStatus::NeedDict);
                    }
                    self.phase = InflatePhase::BlockHeader;
                }
                InflatePhase::GzipFixedHeader { buf, len } => {
                    while *len < 10 {
                        let Some(b) = self.core.pull_byte(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        buf[*len] = b;
                        *len += 1;
                    }
                    if buf[0] != 0x1F || buf[1] != 0x8B || buf[2] != 8 || (buf[3] & 0xE0) != 0 {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                    let flg = buf[3];
                    self.core.header_crc32 = crc32_update(0, buf);
                    self.phase = if (flg & 0x04) != 0 {
                        InflatePhase::GzipExtraLen {
                            flg,
                            buf: [0; 2],
                            len: 0,
                        }
                    } else if (flg & 0x08) != 0 {
                        InflatePhase::GzipNullString { flg, next_flag: 0x10 }
                    } else if (flg & 0x10) != 0 {
                        InflatePhase::GzipNullString { flg, next_flag: 0x02 }
                    } else if (flg & 0x02) != 0 {
                        InflatePhase::GzipHcrc {
                            buf: [0; 2],
                            len: 0,
                        }
                    } else {
                        InflatePhase::BlockHeader
                    };
                }
                InflatePhase::GzipExtraLen { flg, buf, len } => {
                    while *len < 2 {
                        let Some(b) = self.core.pull_byte(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        buf[*len] = b;
                        *len += 1;
                    }
                    let flg_val = *flg;
                    self.core.header_crc32 = crc32_update(self.core.header_crc32, buf);
                    let xlen = u16::from_le_bytes(*buf) as usize;
                    self.phase = InflatePhase::GzipExtraData {
                        flg: flg_val,
                        rem: xlen,
                    };
                }
                InflatePhase::GzipExtraData { flg, rem } => {
                    while *rem > 0 {
                        let Some(b) = self.core.pull_byte(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        self.core.header_crc32 = crc32_update(self.core.header_crc32, &[b]);
                        *rem -= 1;
                    }
                    let flg_val = *flg;
                    self.phase = if (flg_val & 0x08) != 0 {
                        InflatePhase::GzipNullString {
                            flg: flg_val,
                            next_flag: 0x10,
                        }
                    } else if (flg_val & 0x10) != 0 {
                        InflatePhase::GzipNullString {
                            flg: flg_val,
                            next_flag: 0x02,
                        }
                    } else if (flg_val & 0x02) != 0 {
                        InflatePhase::GzipHcrc {
                            buf: [0; 2],
                            len: 0,
                        }
                    } else {
                        InflatePhase::BlockHeader
                    };
                }
                InflatePhase::GzipNullString { flg, next_flag } => {
                    let flg_val = *flg;
                    let next = *next_flag;
                    loop {
                        let Some(b) = self.core.pull_byte(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        self.core.header_crc32 = crc32_update(self.core.header_crc32, &[b]);
                        if b == 0 {
                            break;
                        }
                    }
                    self.phase = if next == 0x10 && (flg_val & 0x10) != 0 {
                        InflatePhase::GzipNullString {
                            flg: flg_val,
                            next_flag: 0x02,
                        }
                    } else if (flg_val & 0x02) != 0 {
                        InflatePhase::GzipHcrc {
                            buf: [0; 2],
                            len: 0,
                        }
                    } else {
                        InflatePhase::BlockHeader
                    };
                }
                InflatePhase::GzipHcrc { buf, len } => {
                    while *len < 2 {
                        let Some(b) = self.core.pull_byte(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        buf[*len] = b;
                        *len += 1;
                    }
                    let stored_hcrc = u16::from_le_bytes(*buf);
                    let computed_hcrc = (self.core.header_crc32 & 0xFFFF) as u16;
                    if stored_hcrc != computed_hcrc {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                    self.phase = InflatePhase::BlockHeader;
                }
                InflatePhase::BlockHeader => {
                    if !self.core.ensure_bits(3, input, &mut in_pos) {
                        return (in_pos, out_pos, stall_status(in_pos, out_pos));
                    }
                    let hdr = self.core.take_bits(3);
                    self.core.bfinal = (hdr & 1) != 0;
                    let btype = (hdr >> 1) & 3;
                    match btype {
                        0 => {
                            self.core.align_to_byte();
                            self.phase = InflatePhase::StoredLen {
                                buf: [0; 4],
                                len: 0,
                            };
                        }
                        1 => {
                            self.lit_table = HuffmanTable::fixed_lit();
                            self.dist_table = HuffmanTable::fixed_dist();
                            self.core.huff_cursor.reset();
                            self.phase = InflatePhase::HuffmanSymbol;
                        }
                        2 => {
                            self.phase = InflatePhase::DynCounts;
                        }
                        _ => {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        }
                    }
                }
                InflatePhase::StoredLen { buf, len } => {
                    while *len < 4 {
                        let Some(b) = self.core.read_byte_aligned(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        buf[*len] = b;
                        *len += 1;
                    }
                    let block_len = u16::from_le_bytes([buf[0], buf[1]]);
                    let block_nlen = u16::from_le_bytes([buf[2], buf[3]]);
                    if block_len != !block_nlen {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                    self.phase = InflatePhase::StoredData {
                        rem: block_len as usize,
                    };
                }
                InflatePhase::StoredData { rem } => {
                    while *rem > 0 {
                        if out_pos >= output.len() {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        }
                        let Some(b) = self.core.read_byte_aligned(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        *rem -= 1;
                        self.core.emit_byte(b, output, &mut out_pos);
                    }
                    self.phase = if self.core.bfinal {
                        self.core.align_to_byte();
                        InflatePhase::Trailer {
                            buf: [0; 8],
                            len: 0,
                            expected_len: match self.core.format {
                                CompressionFormat::Zlib => 4,
                                CompressionFormat::Gzip => 8,
                            },
                        }
                    } else {
                        InflatePhase::BlockHeader
                    };
                }
                InflatePhase::DynCounts => {
                    if !self.core.ensure_bits(14, input, &mut in_pos) {
                        return (in_pos, out_pos, stall_status(in_pos, out_pos));
                    }
                    let nlits = self.core.take_bits(5) as usize + 257;
                    let ndist = self.core.take_bits(5) as usize + 1;
                    let ncode = self.core.take_bits(4) as usize + 4;
                    if nlits > 286 || ndist > 30 {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                    self.phase = InflatePhase::DynCodeLenCodes {
                        nlits,
                        ndist,
                        ncode,
                        idx: 0,
                        cl_lengths: [0; 19],
                    };
                }
                InflatePhase::DynCodeLenCodes {
                    nlits,
                    ndist,
                    ncode,
                    idx,
                    cl_lengths,
                } => {
                    while *idx < *ncode {
                        if !self.core.ensure_bits(3, input, &mut in_pos) {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        }
                        cl_lengths[CODELEN_ORDER[*idx]] = self.core.take_bits(3) as u8;
                        *idx += 1;
                    }
                    let Ok(cl_table) = HuffmanTable::from_lengths(cl_lengths) else {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    };
                    let total = *nlits + *ndist;
                    let nl = *nlits;
                    let nd = *ndist;
                    self.core.huff_cursor.reset();
                    self.phase = InflatePhase::DynDecodeLengths {
                        nlits: nl,
                        ndist: nd,
                        cl_table,
                        lengths: Vec::with_capacity(total),
                    };
                }
                InflatePhase::DynDecodeLengths {
                    nlits,
                    ndist,
                    cl_table,
                    lengths,
                } => {
                    let target = *nlits + *ndist;
                    let mut transition_repeat: Option<u16> = None;
                    while lengths.len() < target {
                        match self.core.decode_huff_symbol(cl_table, input, &mut in_pos) {
                            Ok(None) => {
                                return (in_pos, out_pos, stall_status(in_pos, out_pos));
                            }
                            Err(()) => {
                                self.phase = InflatePhase::Error(InflateStatus::DataError);
                                return (in_pos, out_pos, InflateStatus::DataError);
                            }
                            Ok(Some(sym)) => {
                                if sym < 16 {
                                    lengths.push(sym as u8);
                                } else {
                                    transition_repeat = Some(sym);
                                    break;
                                }
                            }
                        }
                    }

                    if let Some(sym) = transition_repeat {
                        let nl = *nlits;
                        let nd = *ndist;
                        let clt = cl_table.clone();
                        let lens = std::mem::take(lengths);
                        self.phase = InflatePhase::DynRepeatExtra {
                            nlits: nl,
                            ndist: nd,
                            cl_table: clt,
                            lengths: lens,
                            sym,
                        };
                    } else if lengths.len() == target {
                        if lengths[256] == 0 {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        }
                        let nl = *nlits;
                        let Ok(lit_table) = HuffmanTable::from_lengths(&lengths[..nl]) else {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        };
                        let Ok(dist_table) = HuffmanTable::from_lengths(&lengths[nl..target]) else {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        };
                        self.lit_table = lit_table;
                        self.dist_table = dist_table;
                        self.core.huff_cursor.reset();
                        self.phase = InflatePhase::HuffmanSymbol;
                    }
                }
                InflatePhase::DynRepeatExtra {
                    nlits,
                    ndist,
                    cl_table,
                    lengths,
                    sym,
                } => {
                    let (extra_bits, base_rep) = match *sym {
                        16 => (2u8, 3usize),
                        17 => (3u8, 3usize),
                        18 => (7u8, 11usize),
                        _ => {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        }
                    };
                    if !self.core.ensure_bits(extra_bits, input, &mut in_pos) {
                        return (in_pos, out_pos, stall_status(in_pos, out_pos));
                    }
                    let rep_val = if *sym == 16 {
                        let Some(&prev) = lengths.last() else {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        };
                        prev
                    } else {
                        0
                    };
                    let rep_count = base_rep + self.core.take_bits(extra_bits) as usize;
                    if lengths.len() + rep_count > *nlits + *ndist {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                    lengths.resize(lengths.len() + rep_count, rep_val);

                    let nl = *nlits;
                    let nd = *ndist;
                    let clt = cl_table.clone();
                    let lens = std::mem::take(lengths);
                    self.phase = InflatePhase::DynDecodeLengths {
                        nlits: nl,
                        ndist: nd,
                        cl_table: clt,
                        lengths: lens,
                    };
                }
                InflatePhase::HuffmanSymbol => {
                    if out_pos >= output.len() {
                        return (in_pos, out_pos, stall_status(in_pos, out_pos));
                    }
                    match self
                        .core
                        .decode_huff_symbol(&self.lit_table, input, &mut in_pos)
                    {
                        Ok(None) => {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        }
                        Err(()) => {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        }
                        Ok(Some(sym)) => {
                            if sym < 256 {
                                self.core.emit_byte(sym as u8, output, &mut out_pos);
                            } else if sym == 256 {
                                self.phase = if self.core.bfinal {
                                    self.core.align_to_byte();
                                    InflatePhase::Trailer {
                                        buf: [0; 8],
                                        len: 0,
                                        expected_len: match self.core.format {
                                            CompressionFormat::Zlib => 4,
                                            CompressionFormat::Gzip => 8,
                                        },
                                    }
                                } else {
                                    InflatePhase::BlockHeader
                                };
                            } else if sym <= 285 {
                                self.phase = InflatePhase::LengthExtra { sym };
                            } else {
                                self.phase = InflatePhase::Error(InflateStatus::DataError);
                                return (in_pos, out_pos, InflateStatus::DataError);
                            }
                        }
                    }
                }
                InflatePhase::LengthExtra { sym } => {
                    let idx = (*sym - 257) as usize;
                    let extra = LEN_EXTRA[idx];
                    if !self.core.ensure_bits(extra, input, &mut in_pos) {
                        return (in_pos, out_pos, stall_status(in_pos, out_pos));
                    }
                    let copy_len = LEN_BASE[idx] as usize + self.core.take_bits(extra) as usize;
                    self.core.huff_cursor.reset();
                    self.phase = InflatePhase::DistSymbol { copy_len };
                }
                InflatePhase::DistSymbol { copy_len } => {
                    let clen = *copy_len;
                    match self
                        .core
                        .decode_huff_symbol(&self.dist_table, input, &mut in_pos)
                    {
                        Ok(None) => {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        }
                        Err(()) => {
                            self.phase = InflatePhase::Error(InflateStatus::DataError);
                            return (in_pos, out_pos, InflateStatus::DataError);
                        }
                        Ok(Some(sym)) => {
                            if sym >= 30 {
                                self.phase = InflatePhase::Error(InflateStatus::DataError);
                                return (in_pos, out_pos, InflateStatus::DataError);
                            }
                            self.phase = InflatePhase::DistExtra {
                                copy_len: clen,
                                sym,
                            };
                        }
                    }
                }
                InflatePhase::DistExtra { copy_len, sym } => {
                    let clen = *copy_len;
                    let extra = DIST_EXTRA[*sym as usize];
                    let base = DIST_BASE[*sym as usize] as usize;
                    if !self.core.ensure_bits(extra, input, &mut in_pos) {
                        return (in_pos, out_pos, stall_status(in_pos, out_pos));
                    }
                    let copy_dist = base + self.core.take_bits(extra) as usize;
                    if copy_dist == 0 || copy_dist > self.core.window_filled {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                    self.phase = InflatePhase::CopyMatch {
                        copy_dist,
                        copy_len: clen,
                    };
                }
                InflatePhase::CopyMatch {
                    copy_dist,
                    copy_len,
                } => {
                    let dist = *copy_dist;
                    while *copy_len > 0 {
                        if out_pos >= output.len() {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        }
                        let byte = self.core.copy_from_window(dist);
                        *copy_len -= 1;
                        self.core.emit_byte(byte, output, &mut out_pos);
                    }
                    self.core.huff_cursor.reset();
                    self.phase = InflatePhase::HuffmanSymbol;
                }
                InflatePhase::Trailer {
                    buf,
                    len,
                    expected_len,
                } => {
                    while *len < *expected_len {
                        let Some(b) = self.core.read_byte_aligned(input, &mut in_pos) else {
                            return (in_pos, out_pos, stall_status(in_pos, out_pos));
                        };
                        buf[*len] = b;
                        *len += 1;
                    }
                    let valid = match self.core.format {
                        CompressionFormat::Zlib => {
                            let expected_adler =
                                u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
                            expected_adler == self.core.adler32
                        }
                        CompressionFormat::Gzip => {
                            let expected_crc = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
                            let expected_isize =
                                u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
                            expected_crc == self.core.crc32
                                && expected_isize == (self.core.total_out as u32)
                        }
                    };
                    if valid {
                        self.phase = InflatePhase::StreamEnd;
                        return (in_pos, out_pos, InflateStatus::StreamEnd);
                    } else {
                        self.phase = InflatePhase::Error(InflateStatus::DataError);
                        return (in_pos, out_pos, InflateStatus::DataError);
                    }
                }
            }
        }
    }
}

/// VLC `stream_sys_t` + `stream_t` wrapper implementing the `inflate.c` stream filter.
#[derive(Debug)]
pub struct InflateFilter<S: UpstreamStream> {
    upstream: S,
    zstream: ZStream,
    eof: bool,
    buffer: Vec<u8>,
    in_pos: usize,
    in_len: usize,
    logs: Vec<String>,
}

impl<S: UpstreamStream> InflateFilter<S> {
    /// Opens the decompression filter on `upstream` (mirrors `Open()` in `inflate.c`).
    pub fn open(mut upstream: S) -> VlcResult<Self> {
        let peek = upstream.peek(2)?;
        let format = detect_format(peek).ok_or_else(|| {
            VlcError::Generic("stream does not start with a zlib or gzip header".into())
        })?;

        let zstream = ZStream::init2(format.window_bits())?;
        Ok(Self {
            upstream,
            zstream,
            eof: false,
            buffer: vec![0u8; INFLATE_BUFFER_SIZE],
            in_pos: 0,
            in_len: 0,
            logs: Vec::new(),
        })
    }

    /// Returns `true` if end-of-stream or a fatal stream error has been reached.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Diagnostic messages recorded during decompression (mirrors `msg_Dbg` / `msg_Err`).
    pub fn logs(&self) -> &[String] {
        &self.logs
    }

    /// Closes the filter and returns the wrapped upstream stream (mirrors `Close()`).
    pub fn close(self) -> S {
        self.upstream
    }

    /// Decompresses up to `buf.len()` bytes into `buf` (mirrors `Read()` in `inflate.c`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.eof || buf.is_empty() {
            return Ok(0);
        }

        loop {
            if self.in_pos == self.in_len {
                self.in_pos = 0;
                self.in_len = 0;
            }

            if self.in_len < self.buffer.len() {
                let n = self.upstream.read(&mut self.buffer[self.in_len..])?;
                self.in_len += n;
            }

            if self.in_pos == self.in_len {
                self.logs.push("unexpected end of stream".into());
                return Ok(0);
            }

            let (consumed, written, status) =
                self.zstream
                    .inflate(&self.buffer[self.in_pos..self.in_len], buf, FlushMode::SyncFlush);
            self.in_pos += consumed;

            match status {
                InflateStatus::StreamEnd => {
                    self.logs.push("end of stream".into());
                    self.eof = true;
                    return Ok(written);
                }
                InflateStatus::Ok => {
                    if written > 0 {
                        return Ok(written);
                    }
                    // Header/metadata consumed without producing output yet; continue pumping.
                }
                InflateStatus::DataError => {
                    self.logs.push("corrupt stream".into());
                    self.eof = true;
                    return Err(VlcError::Generic("corrupt stream".into()));
                }
                InflateStatus::BufError => {
                    if self.in_pos == 0 {
                        if self.in_len < self.buffer.len() {
                            // Upstream returned a partial read; try reading more before failing.
                            let prev_len = self.in_len;
                            let n = self.upstream.read(&mut self.buffer[self.in_len..])?;
                            self.in_len += n;
                            if self.in_len > prev_len {
                                continue;
                            }
                        }
                        self.logs
                            .push("unhandled decompression error (buf error)".into());
                        return Err(VlcError::Generic("unhandled decompression error".into()));
                    }
                    self.buffer.copy_within(self.in_pos..self.in_len, 0);
                    self.in_len -= self.in_pos;
                    self.in_pos = 0;
                }
                InflateStatus::NeedDict => {
                    self.logs
                        .push("unhandled decompression error (need dict)".into());
                    return Err(VlcError::Generic("unhandled decompression error".into()));
                }
            }
        }
    }

    /// Seeking is not supported by compressed streams (mirrors `Seek()` returning `-1`).
    pub fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "seeking is not supported on compressed inflate streams".into(),
        ))
    }

    /// Handles VLC stream control queries (mirrors `Control()` in `inflate.c`).
    pub fn control(&mut self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamControlQuery::CanSeek | StreamControlQuery::CanFastSeek => {
                Ok(StreamControlValue::Bool(false))
            }
            StreamControlQuery::CanPause
            | StreamControlQuery::CanControlPace
            | StreamControlQuery::GetPtsDelay
            | StreamControlQuery::GetMeta
            | StreamControlQuery::GetContentType
            | StreamControlQuery::GetSignal
            | StreamControlQuery::SetPauseState(_)
            | StreamControlQuery::GetMtime => self.upstream.control(query),
            StreamControlQuery::GetSize
            | StreamControlQuery::GetTitleInfo
            | StreamControlQuery::GetTitle
            | StreamControlQuery::GetSeekpoint
            | StreamControlQuery::SetTitle(_)
            | StreamControlQuery::SetSeekpoint(_)
            | StreamControlQuery::SetPrivateIdState { .. }
            | StreamControlQuery::SetPrivateIdCa(_)
            | StreamControlQuery::GetPrivateIdState(_) => {
                Err(VlcError::Generic("unsupported stream control query".into()))
            }
            StreamControlQuery::Unknown(code) => {
                self.logs
                    .push(format!("unimplemented query ({code}) in control"));
                Err(VlcError::Generic(format!(
                    "unimplemented query ({code}) in control"
                )))
            }
        }
    }
}

/// Returns a metadata map describing this ported VLC module.
pub fn module_descriptor() -> HashMap<&'static str, &'static str> {
    let mut map = HashMap::new();
    map.insert("capability", MODULE_CAPABILITY);
    map.insert("description", MODULE_DESCRIPTION);
    map.insert("upstream", "modules/stream_filter/inflate.c");
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper to wrap `payload` in a zlib stream using uncompressed DEFLATE block(s).
    fn make_zlib_stored(payload: &[u8]) -> Vec<u8> {
        let mut out = vec![0x78, 0x9C]; // CMF=0x78 (deflate, 32K), FLG=0x9C (check % 31 == 0)
        if payload.is_empty() {
            out.push(0x01); // BFINAL=1, BTYPE=00
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&(!0u16).to_le_bytes());
        } else {
            let chunks: Vec<&[u8]> = payload.chunks(65535).collect();
            for (i, chunk) in chunks.iter().enumerate() {
                let bfinal = if i + 1 == chunks.len() { 0x01 } else { 0x00 };
                out.push(bfinal);
                let len = chunk.len() as u16;
                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(&(!len).to_le_bytes());
                out.extend_from_slice(chunk);
            }
        }
        let adler = adler32_update(1, payload);
        out.extend_from_slice(&adler.to_be_bytes());
        out
    }

    #[test]
    fn detect_format_zlib_gzip_and_invalid() {
        assert_eq!(detect_format(&[0x78, 0x9C]), Some(CompressionFormat::Zlib));
        assert_eq!(detect_format(&[0x78, 0x01]), Some(CompressionFormat::Zlib));
        assert_eq!(detect_format(&[0x1F, 0x8B]), Some(CompressionFormat::Gzip));
        assert_eq!(detect_format(&[0x78]), None);
        assert_eq!(detect_format(&[0x78, 0x9D]), None); // bad RFC 1950 check
        assert_eq!(detect_format(&[0x88, 0x00]), None); // CINFO >= 8
        assert_eq!(detect_format(&[0x00, 0x00]), None);
    }

    #[test]
    fn inflate_filter_zlib_stored_and_chunked() {
        let original = b"MediaStrike VLC inflate.c pure-Rust stream filter test payload!";
        let compressed = make_zlib_stored(original);

        // Exercise 1-byte upstream reads and small 7-byte output reads.
        let upstream = SliceStream::new(compressed).with_max_read_chunk(1);
        let mut filter = InflateFilter::open(upstream).expect("valid zlib header");

        let mut decoded = Vec::new();
        let mut tmp = [0u8; 7];
        loop {
            let n = filter.read(&mut tmp).expect("read should succeed");
            if n == 0 {
                break;
            }
            decoded.extend_from_slice(&tmp[..n]);
        }

        assert_eq!(decoded, original);
        assert!(filter.is_eof());
        assert_eq!(filter.read(&mut tmp).unwrap(), 0);
    }

    #[test]
    fn inflate_filter_fixed_huffman_and_backref() {
        // Real zlib fixed-Huffman stream for "abcabcabcabc":
        // Bitstream (LSB-first):
        //   BFINAL=1, BTYPE=01 -> bits 1,0,1
        //   'a' (97):  8-bit fixed = 0x30+97 = 0x91
        //   'b' (98):  8-bit fixed = 0x92
        //   'c' (99):  8-bit fixed = 0x93
        //   len=9 -> sym 263 (7-bit 0000111), dist=3 -> sym 2 (5-bit 00010)
        //   EOB (256): 7-bit fixed = 0000000
        let mut bits: Vec<u8> = Vec::new();
        let push_lsb = |bits: &mut Vec<u8>, val: u32, count: u8| {
            for i in 0..count {
                bits.push(((val >> i) & 1) as u8);
            }
        };
        let push_msb = |bits: &mut Vec<u8>, val: u32, count: u8| {
            for i in (0..count).rev() {
                bits.push(((val >> i) & 1) as u8);
            }
        };
        push_lsb(&mut bits, 0b01_1, 3); // BFINAL=1, BTYPE=01
        push_msb(&mut bits, 0x30 + b'a' as u32, 8);
        push_msb(&mut bits, 0x30 + b'b' as u32, 8);
        push_msb(&mut bits, 0x30 + b'c' as u32, 8);
        push_msb(&mut bits, 263 - 256, 7); // length 9
        push_msb(&mut bits, 2, 5); // distance 3
        push_msb(&mut bits, 0, 7); // EOB 256
        while bits.len() % 8 != 0 {
            bits.push(0);
        }

        let mut zlib = vec![0x78, 0x9C];
        for chunk in bits.chunks(8) {
            let mut byte = 0u8;
            for (i, &b) in chunk.iter().enumerate() {
                byte |= b << i;
            }
            zlib.push(byte);
        }
        let expected = b"abcabcabcabc";
        zlib.extend_from_slice(&adler32_update(1, expected).to_be_bytes());

        let mut filter = InflateFilter::open(SliceStream::new(zlib)).expect("open fixed huffman");
        let mut out = [0u8; 64];
        let n = filter.read(&mut out).expect("decompress");
        assert_eq!(&out[..n], expected);
        assert!(filter.is_eof());
    }

    #[test]
    fn inflate_filter_gzip_header_and_trailer() {
        let payload = b"hello gzip";
        let crc = crc32_update(0, payload);
        let isize_le = (payload.len() as u32).to_le_bytes();

        // Gzip with FNAME ("test.txt\0") and FHCRC.
        let mut gzip = vec![
            0x1F, 0x8B, 0x08, 0x0A, // ID1, ID2, CM=8, FLG = FNAME(8) | FHCRC(2)
            0, 0, 0, 0, // MTIME
            0, 255, // XFL, OS
        ];
        gzip.extend_from_slice(b"test.txt\0");
        let hcrc = (crc32_update(0, &gzip) & 0xFFFF) as u16;
        gzip.extend_from_slice(&hcrc.to_le_bytes());

        // Stored DEFLATE block for payload.
        gzip.push(0x01);
        let len = payload.len() as u16;
        gzip.extend_from_slice(&len.to_le_bytes());
        gzip.extend_from_slice(&(!len).to_le_bytes());
        gzip.extend_from_slice(payload);
        gzip.extend_from_slice(&crc.to_le_bytes());
        gzip.extend_from_slice(&isize_le);

        let mut filter = InflateFilter::open(SliceStream::new(gzip)).expect("open gzip");
        let mut out = [0u8; 32];
        let n = filter.read(&mut out).expect("read gzip");
        assert_eq!(&out[..n], payload);
        assert!(filter.is_eof());
    }

    #[test]
    fn control_seek_and_corrupt_stream() {
        let mut data = make_zlib_stored(b"checksum check");
        let last = data.len() - 1;
        data[last] ^= 0xFF; // corrupt Adler-32 trailer

        let upstream = SliceStream::new(data).with_content_type("application/x-vlc-test");
        let mut filter = InflateFilter::open(upstream).expect("open zlib");

        assert_eq!(
            filter.control(StreamControlQuery::CanSeek).unwrap(),
            StreamControlValue::Bool(false)
        );
        assert_eq!(
            filter.control(StreamControlQuery::CanFastSeek).unwrap(),
            StreamControlValue::Bool(false)
        );
        assert_eq!(
            filter.control(StreamControlQuery::GetContentType).unwrap(),
            StreamControlValue::ContentType("application/x-vlc-test".into())
        );
        assert!(filter.control(StreamControlQuery::GetSize).is_err());
        assert!(filter.seek(0).is_err());

        let mut out = [0u8; 64];
        let err = filter.read(&mut out).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(filter.is_eof());
    }
}
