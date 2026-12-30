//! Pure-Rust port of `videolan/vlc` `modules/codec/ttml/ttmlpes.h`
//! (TTML subtitles in EN 303 560 PES encapsulation).
//!
//! Upstream provenance:
//! - Source: `modules/codec/ttml/ttmlpes.h`
//! - Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// FourCC identifying TTML subtitles encapsulated in MPEG-TS PES (EN 303 560).
/// Matches `VLC_CODEC_TTML_TS` (`VLC_FOURCC('s','t','p','P')`).
pub const VLC_CODEC_TTML_TS: VlcFourcc = VlcFourcc::from_bytes(*b"stpP");

/// Uncompressed TTML document segment type (`TTML_UNCOMPRESSED_DOCUMENT`).
pub const TTML_UNCOMPRESSED_DOCUMENT: u8 = 0x01;

/// Gzip/deflate-compressed TTML document segment type (`TTML_GZIP_COMPRESSED_DOCUMENT`).
pub const TTML_GZIP_COMPRESSED_DOCUMENT: u8 = 0x02;

/// Maximum allowed decompressed TTML segment payload size (64 MiB safety cap).
const MAX_DECOMPRESSED_BYTES: usize = 64 * 1024 * 1024;

/// Maximum Huffman code bit length in RFC 1951 DEFLATE.
const MAX_HUFFMAN_BITS: usize = 15;

/// Segment payload encoding in EN 303 560 TTML PES packets.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TtmlPesSegmentType {
    UncompressedDocument = TTML_UNCOMPRESSED_DOCUMENT,
    GzipCompressedDocument = TTML_GZIP_COMPRESSED_DOCUMENT,
}

impl TryFrom<u8> for TtmlPesSegmentType {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            TTML_UNCOMPRESSED_DOCUMENT => Ok(Self::UncompressedDocument),
            TTML_GZIP_COMPRESSED_DOCUMENT => Ok(Self::GzipCompressedDocument),
            other => Err(VlcError::Unsupported(format!(
                "unsupported TTML PES segment type: 0x{other:02x}"
            ))),
        }
    }
}

/// Decoder state for TTML-in-PES streams (`struct ttml_in_pes_ctx`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtmlInPesCtx {
    /// Relative segment offset to apply (`i_offset`).
    pub offset: VlcTick,
    /// Previous PES block DTS used to filter duplicated blocks (`i_prev_block_time`).
    pub prev_block_time: VlcTick,
    /// Previous segment start time used because content can overlap (`i_prev_segment_start_time`).
    pub prev_segment_start_time: VlcTick,
}

impl Default for TtmlInPesCtx {
    fn default() -> Self {
        Self::new()
    }
}

impl TtmlInPesCtx {
    /// Creates an initialized `TtmlInPesCtx` matching `ttml_in_pes_Init`.
    pub const fn new() -> Self {
        Self {
            offset: 0,
            prev_block_time: -1,
            prev_segment_start_time: -1,
        }
    }

    /// Resets the context to initial state (`ttml_in_pes_Init`).
    pub fn init(&mut self) {
        *self = Self::new();
    }
}

/// Initializes a `TtmlInPesCtx` (`ttml_in_pes_Init`).
pub fn ttml_in_pes_init(ctx: &mut TtmlInPesCtx) {
    ctx.init();
}

/// Returns `true` when the input codec is EN 303 560 TTML-in-PES (`TTML_in_PES`).
pub const fn ttml_in_pes(codec: VlcFourcc) -> bool {
    codec.0 == VLC_CODEC_TTML_TS.0
}

/// Copies frame timing/flag properties from `src` onto `dst` (`block_CopyProperties`).
fn copy_frame_properties(dst: &mut VlcFrame, src: &VlcFrame) {
    dst.pts = src.pts;
    dst.dts = src.dts;
    dst.length = src.length;
    dst.flags = src.flags;
    dst.nb_samples = src.nb_samples;
}

/// Decompresses a gzip (RFC 1952) or zlib (RFC 1950) compressed TTML payload,
/// matching VLC's `"inflate"` stream filter behavior used in `DecompressTTML`.
pub fn decompress_ttml(data: &[u8]) -> VlcResult<Vec<u8>> {
    if data.len() < 2 {
        return Err(VlcError::InvalidArg(
            "compressed TTML payload too short".to_string(),
        ));
    }

    if data[0] == 0x1f && data[1] == 0x8b {
        decompress_gzip(data)
    } else if (data[0] & 0x0f) == 8
        && (data[0] >> 4) < 8
        && u16::from_be_bytes([data[0], data[1]]) % 31 == 0
    {
        decompress_zlib(data)
    } else {
        Err(VlcError::Unsupported(
            "unrecognized compressed TTML stream header".to_string(),
        ))
    }
}

/// Decompresses a compressed TTML payload into a `VlcFrame` (`DecompressTTML`).
/// Returns `None` if decompression fails, matching upstream `DecompressTTML` returning `NULL`.
pub fn decompress_ttml_frame(data: &[u8]) -> Option<VlcFrame> {
    decompress_ttml(data).ok().map(VlcFrame::new)
}

/// Parses an EN 303 560 TTML PES payload and dispatches each decoded segment to `decode`
/// (`ParsePESEncap`).
///
/// - Passing `None` represents a drain call and returns `Ok(())` immediately.
/// - Payloads shorter than 7 bytes return `Err(VlcError::Generic(...))`.
/// - Duplicate blocks whose `dts == ctx.prev_block_time` are dropped and return `Ok(())`.
/// - Individual segment `decode` results are ignored after invocation, matching upstream
///   `pf_decode(p_dec, p_segment);`.
pub fn parse_pes_encap<F>(
    ctx: &mut TtmlInPesCtx,
    block: Option<VlcFrame>,
    mut decode: F,
) -> VlcResult<()>
where
    F: FnMut(VlcFrame) -> VlcResult<()>,
{
    let Some(block) = block else {
        return Ok(());
    };

    if block.data.len() < 7 {
        return Err(VlcError::Generic(
            "TTML PES packet shorter than 7-byte header".to_string(),
        ));
    }

    if block.dts == ctx.prev_block_time {
        return Ok(());
    }

    let hi = i64::from(u32::from_be_bytes([
        block.data[0],
        block.data[1],
        block.data[2],
        block.data[3],
    ]));
    let lo = i64::from(u16::from_be_bytes([block.data[4], block.data[5]]));
    let segment_base = ((hi << 16) | lo).saturating_mul(100);
    let num_segments = block.data[6];

    ctx.offset = block
        .dts
        .wrapping_sub(VLC_TICK_0)
        .wrapping_sub(segment_base);

    let mut data = &block.data[7..];
    for _ in 0..num_segments {
        if data.len() < 3 {
            break;
        }
        let seg_type = data[0];
        let seg_size = usize::from(u16::from_be_bytes([data[1], data[2]]));
        if seg_size > data.len() - 3 {
            break;
        }

        let payload = &data[3..3 + seg_size];
        let segment = match seg_type {
            TTML_UNCOMPRESSED_DOCUMENT => Some(VlcFrame::new(payload.to_vec())),
            TTML_GZIP_COMPRESSED_DOCUMENT => decompress_ttml_frame(payload),
            _ => None,
        };

        if let Some(mut seg_frame) = segment {
            copy_frame_properties(&mut seg_frame, &block);
            let _ = decode(seg_frame);
        }

        data = &data[3 + seg_size..];
    }

    ctx.prev_block_time = block.dts;
    Ok(())
}

// ---------------------------------------------------------------------------
// Pure-Rust RFC 1952 (gzip) + RFC 1950 (zlib) + RFC 1951 (DEFLATE) decoder
// ---------------------------------------------------------------------------

fn decompress_gzip(data: &[u8]) -> VlcResult<Vec<u8>> {
    // Minimum gzip size: 10-byte header + 8-byte trailer.
    if data.len() < 18 {
        return Err(VlcError::Generic("truncated gzip stream".to_string()));
    }
    if data[2] != 8 {
        return Err(VlcError::Unsupported(format!(
            "unsupported gzip compression method: {}",
            data[2]
        )));
    }

    let flg = data[3];
    if (flg & 0xe0) != 0 {
        return Err(VlcError::Generic("invalid reserved gzip header flags".to_string()));
    }

    let mut pos = 10usize;

    // FEXTRA
    if (flg & 0x04) != 0 {
        if pos + 2 > data.len() {
            return Err(VlcError::Generic("truncated gzip FEXTRA".to_string()));
        }
        let xlen = usize::from(u16::from_le_bytes([data[pos], data[pos + 1]]));
        pos += 2;
        if pos + xlen > data.len() {
            return Err(VlcError::Generic("truncated gzip FEXTRA payload".to_string()));
        }
        pos += xlen;
    }

    // FNAME
    if (flg & 0x08) != 0 {
        let nul = data[pos..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| VlcError::Generic("unterminated gzip FNAME".to_string()))?;
        pos += nul + 1;
    }

    // FCOMMENT
    if (flg & 0x10) != 0 {
        let nul = data[pos..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| VlcError::Generic("unterminated gzip FCOMMENT".to_string()))?;
        pos += nul + 1;
    }

    // FHCRC
    if (flg & 0x02) != 0 {
        if pos + 2 > data.len() {
            return Err(VlcError::Generic("truncated gzip FHCRC".to_string()));
        }
        let expected_hcrc = u16::from_le_bytes([data[pos], data[pos + 1]]);
        let actual_hcrc = (crc32(&data[..pos]) & 0xffff) as u16;
        if expected_hcrc != actual_hcrc {
            return Err(VlcError::Generic("gzip header CRC16 mismatch".to_string()));
        }
        pos += 2;
    }

    if pos + 8 > data.len() {
        return Err(VlcError::Generic("truncated gzip deflate stream".to_string()));
    }

    let (out, consumed) = inflate_deflate(&data[pos..data.len() - 8])?;
    let trailer_pos = pos + consumed;
    if trailer_pos + 8 > data.len() {
        return Err(VlcError::Generic("missing gzip trailer".to_string()));
    }

    let expected_crc = u32::from_le_bytes([
        data[trailer_pos],
        data[trailer_pos + 1],
        data[trailer_pos + 2],
        data[trailer_pos + 3],
    ]);
    let expected_isize = u32::from_le_bytes([
        data[trailer_pos + 4],
        data[trailer_pos + 5],
        data[trailer_pos + 6],
        data[trailer_pos + 7],
    ]);

    if crc32(&out) != expected_crc {
        return Err(VlcError::Generic("gzip CRC32 mismatch".to_string()));
    }
    if (out.len() as u32) != expected_isize {
        return Err(VlcError::Generic("gzip ISIZE mismatch".to_string()));
    }

    Ok(out)
}

fn decompress_zlib(data: &[u8]) -> VlcResult<Vec<u8>> {
    // Minimum zlib size: 2-byte header + 4-byte Adler-32 trailer.
    if data.len() < 6 {
        return Err(VlcError::Generic("truncated zlib stream".to_string()));
    }
    let fdict = (data[1] & 0x20) != 0;
    if fdict {
        return Err(VlcError::Unsupported(
            "zlib preset dictionary is not supported".to_string(),
        ));
    }

    let (out, consumed) = inflate_deflate(&data[2..data.len() - 4])?;
    let trailer_pos = 2 + consumed;
    if trailer_pos + 4 > data.len() {
        return Err(VlcError::Generic("missing zlib Adler-32 trailer".to_string()));
    }

    let expected_adler = u32::from_be_bytes([
        data[trailer_pos],
        data[trailer_pos + 1],
        data[trailer_pos + 2],
        data[trailer_pos + 3],
    ]);
    if adler32(&out) != expected_adler {
        return Err(VlcError::Generic("zlib Adler-32 mismatch".to_string()));
    }

    Ok(out)
}

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u64,
    bit_count: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_count: 0,
        }
    }

    fn ensure_bits(&mut self, n: u8) -> VlcResult<()> {
        while self.bit_count < n {
            if self.byte_pos >= self.data.len() {
                return Err(VlcError::Eof);
            }
            self.bit_buf |= u64::from(self.data[self.byte_pos]) << self.bit_count;
            self.byte_pos += 1;
            self.bit_count += 8;
        }
        Ok(())
    }

    fn read_bits(&mut self, n: u8) -> VlcResult<u32> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let mask = (1u64 << n) - 1;
        let val = (self.bit_buf & mask) as u32;
        self.bit_buf >>= n;
        self.bit_count -= n;
        Ok(val)
    }

    fn align_to_byte(&mut self) {
        let discard = self.bit_count % 8;
        self.bit_buf >>= discard;
        self.bit_count -= discard;
    }

    fn rewind_buffered_bytes(&mut self) {
        let buffered = usize::from(self.bit_count / 8);
        self.byte_pos = self.byte_pos.saturating_sub(buffered);
        self.bit_buf = 0;
        self.bit_count = 0;
    }

    fn read_aligned_bytes(&mut self, len: usize) -> VlcResult<&'a [u8]> {
        self.align_to_byte();
        self.rewind_buffered_bytes();
        if self.byte_pos + len > self.data.len() {
            return Err(VlcError::Eof);
        }
        let slice = &self.data[self.byte_pos..self.byte_pos + len];
        self.byte_pos += len;
        Ok(slice)
    }

    fn bytes_consumed(&mut self) -> usize {
        self.align_to_byte();
        self.rewind_buffered_bytes();
        self.byte_pos
    }
}

struct HuffmanTable {
    counts: [u16; MAX_HUFFMAN_BITS + 1],
    symbols: Vec<u16>,
}

impl HuffmanTable {
    fn from_lengths(lengths: &[u8]) -> VlcResult<Self> {
        let mut counts = [0u16; MAX_HUFFMAN_BITS + 1];
        for &len in lengths {
            let l = usize::from(len);
            if l > MAX_HUFFMAN_BITS {
                return Err(VlcError::Generic("Huffman code length > 15".to_string()));
            }
            counts[l] += 1;
        }

        // Check for oversubscribed Huffman tree.
        let mut left: i32 = 1;
        for &count in &counts[1..] {
            left <<= 1;
            left -= i32::from(count);
            if left < 0 {
                return Err(VlcError::Generic("oversubscribed Huffman tree".to_string()));
            }
        }

        let mut offsets = [0u16; MAX_HUFFMAN_BITS + 1];
        for len in 1..MAX_HUFFMAN_BITS {
            offsets[len + 1] = offsets[len] + counts[len];
        }

        let total = usize::from(offsets[MAX_HUFFMAN_BITS] + counts[MAX_HUFFMAN_BITS]);
        let mut symbols = vec![0u16; total];
        for (sym, &len) in lengths.iter().enumerate() {
            if len != 0 {
                let l = usize::from(len);
                symbols[usize::from(offsets[l])] = sym as u16;
                offsets[l] += 1;
            }
        }

        Ok(Self { counts, symbols })
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> VlcResult<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;

        for len in 1..=MAX_HUFFMAN_BITS {
            code |= reader.read_bits(1)? as i32;
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }

        Err(VlcError::Generic("invalid Huffman symbol".to_string()))
    }
}

fn fixed_huffman_tables() -> VlcResult<(HuffmanTable, HuffmanTable)> {
    let mut litlen_lengths = [0u8; 288];
    litlen_lengths[..144].fill(8);
    litlen_lengths[144..256].fill(9);
    litlen_lengths[256..280].fill(7);
    litlen_lengths[280..288].fill(8);

    let dist_lengths = [5u8; 32];
    Ok((
        HuffmanTable::from_lengths(&litlen_lengths)?,
        HuffmanTable::from_lengths(&dist_lengths)?,
    ))
}

fn dynamic_huffman_tables(reader: &mut BitReader<'_>) -> VlcResult<(HuffmanTable, HuffmanTable)> {
    const CODELEN_ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let hlit = reader.read_bits(5)? as usize + 257;
    let hdist = reader.read_bits(5)? as usize + 1;
    let hclen = reader.read_bits(4)? as usize + 4;

    if hlit > 286 || hdist > 32 {
        return Err(VlcError::Generic(
            "invalid dynamic Huffman table sizes".to_string(),
        ));
    }

    let mut codelen_lengths = [0u8; 19];
    for &idx in &CODELEN_ORDER[..hclen] {
        codelen_lengths[idx] = reader.read_bits(3)? as u8;
    }
    let codelen_table = HuffmanTable::from_lengths(&codelen_lengths)?;

    let total = hlit + hdist;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let sym = codelen_table.decode(reader)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let Some(&prev) = lengths.last() else {
                    return Err(VlcError::Generic(
                        "repeat code 16 with no previous length".to_string(),
                    ));
                };
                let repeat = reader.read_bits(2)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(VlcError::Generic(
                        "dynamic Huffman code lengths overflow".to_string(),
                    ));
                }
                lengths.resize(lengths.len() + repeat, prev);
            }
            17 => {
                let repeat = reader.read_bits(3)? as usize + 3;
                if lengths.len() + repeat > total {
                    return Err(VlcError::Generic(
                        "dynamic Huffman code lengths overflow".to_string(),
                    ));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            18 => {
                let repeat = reader.read_bits(7)? as usize + 11;
                if lengths.len() + repeat > total {
                    return Err(VlcError::Generic(
                        "dynamic Huffman code lengths overflow".to_string(),
                    ));
                }
                lengths.resize(lengths.len() + repeat, 0);
            }
            _ => {
                return Err(VlcError::Generic(
                    "invalid code length Huffman symbol".to_string(),
                ));
            }
        }
    }

    Ok((
        HuffmanTable::from_lengths(&lengths[..hlit])?,
        HuffmanTable::from_lengths(&lengths[hlit..])?,
    ))
}

fn inflate_huffman_block(
    reader: &mut BitReader<'_>,
    litlen: &HuffmanTable,
    dist: &HuffmanTable,
    out: &mut Vec<u8>,
) -> VlcResult<()> {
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

    loop {
        let sym = litlen.decode(reader)?;
        if sym < 256 {
            if out.len() >= MAX_DECOMPRESSED_BYTES {
                return Err(VlcError::Generic(
                    "decompressed TTML payload exceeds safety limit".to_string(),
                ));
            }
            out.push(sym as u8);
        } else if sym == 256 {
            break;
        } else {
            let len_idx = usize::from(sym) - 257;
            if len_idx >= LEN_BASE.len() {
                return Err(VlcError::Generic("invalid DEFLATE length symbol".to_string()));
            }
            let length = usize::from(LEN_BASE[len_idx])
                + reader.read_bits(LEN_EXTRA[len_idx])? as usize;

            let dist_sym = usize::from(dist.decode(reader)?);
            if dist_sym >= DIST_BASE.len() {
                return Err(VlcError::Generic(
                    "invalid DEFLATE distance symbol".to_string(),
                ));
            }
            let distance = usize::from(DIST_BASE[dist_sym])
                + reader.read_bits(DIST_EXTRA[dist_sym])? as usize;

            if distance == 0 || distance > out.len() {
                return Err(VlcError::Generic(
                    "invalid DEFLATE backreference distance".to_string(),
                ));
            }
            if out.len() + length > MAX_DECOMPRESSED_BYTES {
                return Err(VlcError::Generic(
                    "decompressed TTML payload exceeds safety limit".to_string(),
                ));
            }

            // Copy byte-by-byte to handle overlapping matches (distance < length).
            for _ in 0..length {
                let b = out[out.len() - distance];
                out.push(b);
            }
        }
    }

    Ok(())
}

fn inflate_deflate(data: &[u8]) -> VlcResult<(Vec<u8>, usize)> {
    let mut reader = BitReader::new(data);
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
                    return Err(VlcError::Generic(
                        "corrupt DEFLATE stored block length".to_string(),
                    ));
                }
                let len_usize = usize::from(len);
                if out.len() + len_usize > MAX_DECOMPRESSED_BYTES {
                    return Err(VlcError::Generic(
                        "decompressed TTML payload exceeds safety limit".to_string(),
                    ));
                }
                let raw = reader.read_aligned_bytes(len_usize)?;
                out.extend_from_slice(raw);
            }
            1 => {
                let (litlen, dist) = fixed_huffman_tables()?;
                inflate_huffman_block(&mut reader, &litlen, &dist, &mut out)?;
            }
            2 => {
                let (litlen, dist) = dynamic_huffman_tables(&mut reader)?;
                inflate_huffman_block(&mut reader, &litlen, &dist, &mut out)?;
            }
            _ => {
                return Err(VlcError::Generic(
                    "reserved DEFLATE block type 3".to_string(),
                ));
            }
        }

        if bfinal == 1 {
            break;
        }
    }

    let consumed = reader.bytes_consumed();
    Ok((out, consumed))
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in data {
        s1 = (s1 + u32::from(b)) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_pes_packet(dts: VlcTick, segment_base_100us: u64, segments: &[(u8, &[u8])]) -> VlcFrame {
        let mut buf = Vec::new();
        // 48-bit big-endian segment_base (high 32 bits, then low 16 bits)
        let hi = ((segment_base_100us >> 16) & 0xffff_ffff) as u32;
        let lo = (segment_base_100us & 0xffff) as u16;
        buf.extend_from_slice(&hi.to_be_bytes());
        buf.extend_from_slice(&lo.to_be_bytes());
        buf.push(segments.len() as u8);
        for &(seg_type, payload) in segments {
            buf.push(seg_type);
            buf.extend_from_slice(&(payload.len() as u16).to_be_bytes());
            buf.extend_from_slice(payload);
        }
        let mut frame = VlcFrame::new(buf);
        frame.dts = dts;
        frame.pts = dts + 100;
        frame.length = 2_000_000;
        frame.flags = 0x10;
        frame
    }

    fn build_gzip_stored(payload: &[u8]) -> Vec<u8> {
        assert!(payload.len() <= u16::MAX as usize);
        let mut out = vec![0x1f, 0x8b, 0x08, 0x00, 0, 0, 0, 0, 0x00, 0x03];
        out.push(0x01); // BFINAL=1, BTYPE=00 (stored)
        let len = payload.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(payload);
        out.extend_from_slice(&crc32(payload).to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out
    }

    #[test]
    fn context_init_and_codec_detection() {
        let mut ctx = TtmlInPesCtx::new();
        assert_eq!(ctx.offset, 0);
        assert_eq!(ctx.prev_block_time, -1);
        assert_eq!(ctx.prev_segment_start_time, -1);

        ctx.offset = 42;
        ctx.prev_block_time = 99;
        ctx.prev_segment_start_time = 123;
        ttml_in_pes_init(&mut ctx);
        assert_eq!(ctx, TtmlInPesCtx::default());

        assert!(ttml_in_pes(VLC_CODEC_TTML_TS));
        assert!(ttml_in_pes(VlcFourcc::from_bytes(*b"stpP")));
        assert!(!ttml_in_pes(VlcFourcc::from_bytes(*b"ttml")));
        assert_eq!(
            TtmlPesSegmentType::try_from(TTML_UNCOMPRESSED_DOCUMENT),
            Ok(TtmlPesSegmentType::UncompressedDocument)
        );
        assert_eq!(
            TtmlPesSegmentType::try_from(TTML_GZIP_COMPRESSED_DOCUMENT),
            Ok(TtmlPesSegmentType::GzipCompressedDocument)
        );
    }

    #[test]
    fn parse_pes_encap_drain_short_and_duplicate_blocks() {
        let mut ctx = TtmlInPesCtx::new();
        let mut decoded = Vec::new();

        // Drain (None) succeeds without modifying state.
        assert_eq!(
            parse_pes_encap(&mut ctx, None, |f| {
                decoded.push(f);
                Ok(())
            }),
            Ok(())
        );
        assert!(decoded.is_empty());

        // Short packet (< 7 bytes) fails with Generic error.
        let short = VlcFrame::new(vec![0u8; 6]);
        assert!(matches!(
            parse_pes_encap(&mut ctx, Some(short), |_| Ok(())),
            Err(VlcError::Generic(_))
        ));

        // Valid packet sets prev_block_time and offset; duplicate dts is dropped.
        let xml = b"<tt>hi</tt>";
        let pkt = build_pes_packet(5_000_001, 10_000, &[(TTML_UNCOMPRESSED_DOCUMENT, xml)]);
        let dup = pkt.clone();

        parse_pes_encap(&mut ctx, Some(pkt), |f| {
            decoded.push(f);
            Ok(())
        })
        .unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].data, xml);
        assert_eq!(decoded[0].dts, 5_000_001);
        assert_eq!(decoded[0].pts, 5_000_101);
        assert_eq!(decoded[0].length, 2_000_000);
        assert_eq!(decoded[0].flags, 0x10);
        // offset = (dts - VLC_TICK_0) - (segment_base_100us * 100)
        assert_eq!(ctx.offset, (5_000_001 - VLC_TICK_0) - 1_000_000);
        assert_eq!(ctx.prev_block_time, 5_000_001);

        parse_pes_encap(&mut ctx, Some(dup), |f| {
            decoded.push(f);
            Ok(())
        })
        .unwrap();
        assert_eq!(decoded.len(), 1);
    }

    #[test]
    fn parse_pes_encap_decompresses_gzip_and_skips_bad_segments() {
        let mut ctx = TtmlInPesCtx::new();
        let xml1 = b"<tt xml:lang=\"en\"><body><p>Hello</p></body></tt>";
        let xml2 = b"<tt xml:lang=\"en\"><body><p>World</p></body></tt>";
        let gz = build_gzip_stored(xml1);
        let bad_gz = b"not-a-gzip-stream";

        let pkt = build_pes_packet(
            2_000_001,
            5_000,
            &[
                (TTML_GZIP_COMPRESSED_DOCUMENT, &gz),
                (TTML_GZIP_COMPRESSED_DOCUMENT, bad_gz),
                (0x99, b"ignored"),
                (TTML_UNCOMPRESSED_DOCUMENT, xml2),
            ],
        );

        let mut decoded = Vec::new();
        parse_pes_encap(&mut ctx, Some(pkt), |f| {
            decoded.push(f);
            Ok(())
        })
        .unwrap();

        assert_eq!(decoded.len(), 2);
        assert_eq!(decoded[0].data, xml1);
        assert_eq!(decoded[1].data, xml2);
    }

    #[test]
    fn decompress_zlib_fixed_huffman_lz77() {
        // Zlib-wrapped fixed-Huffman DEFLATE encoding "aaaa" via literal 'a' + (len=3, dist=1).
        let zlib_aaaa = [0x78u8, 0x9c, 0x4b, 0x04, 0x02, 0x00, 0x03, 0xce, 0x01, 0x85];
        let out = decompress_ttml(&zlib_aaaa).expect("valid zlib stream");
        assert_eq!(out, b"aaaa");
    }
}
