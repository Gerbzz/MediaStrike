//! Pure-Rust port of `videolan/vlc` `modules/access/http/hpack.h`
//! (HPACK Header Compression for HTTP/2 — RFC 7541).
//!
//! Upstream provenance:
//! - Header: `modules/access/http/hpack.h`
//! - Implementations: `modules/access/http/hpack.c`, `modules/access/http/hpackenc.c`
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`).

use std::collections::VecDeque;

use crate::prelude::*;

/// Default HPACK dynamic header table size limit (RFC 7541 Section 6.5.2).
pub const HPACK_DEFAULT_HEADER_TABLE_SIZE: usize = 4096;

/// Per-entry dynamic table overhead in bytes (RFC 7541 Section 4.1).
const HPACK_ENTRY_OVERHEAD: usize = 32;

/// Sane upper bound for a decoded string literal, matching upstream `hpack.c`.
pub const HPACK_MAX_STRING_LEN: usize = 65_535;

/// Static Table header names (RFC 7541 Appendix A, indices 1..=61).
const HPACK_STATIC_NAMES: [&str; 61] = [
    ":authority",
    ":method",
    ":method",
    ":path",
    ":path",
    ":scheme",
    ":scheme",
    ":status",
    ":status",
    ":status",
    ":status",
    ":status",
    ":status",
    ":status",
    "accept-charset",
    "accept-encoding",
    "accept-language",
    "accept-ranges",
    "accept",
    "access-control-allow-origin",
    "age",
    "allow",
    "authorization",
    "cache-control",
    "content-disposition",
    "content-encoding",
    "content-language",
    "content-length",
    "content-location",
    "content-range",
    "content-type",
    "cookie",
    "date",
    "etag",
    "expect",
    "expires",
    "from",
    "host",
    "if-match",
    "if-modified-since",
    "if-none-match",
    "if-range",
    "if-unmodified-since",
    "last-modified",
    "link",
    "location",
    "max-forwards",
    "proxy-authenticate",
    "proxy-authorization",
    "range",
    "referer",
    "refresh",
    "retry-after",
    "server",
    "set-cookie",
    "strict-transport-security",
    "transfer-encoding",
    "user-agent",
    "vary",
    "via",
    "www-authenticate",
];

/// Static Table header values (RFC 7541 Appendix A, indices 1..=16; 17..=61 are `""`).
const HPACK_STATIC_VALUES: [&str; 16] = [
    "",
    "GET",
    "POST",
    "/",
    "/index.html",
    "http",
    "https",
    "200",
    "204",
    "206",
    "304",
    "400",
    "404",
    "500",
    "",
    "gzip, deflate",
];

/// Canonical HPACK Huffman symbol table sorted by code length (RFC 7541 Appendix B).
const HPACK_HUFFMAN_SYMBOLS: [u8; 256] = [
    // 5 bits
    48, 49, 50, 97, 99, 101, 105, 111, 115, 116,
    // 6 bits
    32, 37, 45, 46, 47, 51, 52, 53, 54, 55, 56, 57, 61, 65, 95, 98, 100, 102, 103, 104, 108, 109,
    110, 112, 114, 117,
    // 7 bits
    58, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 89,
    106, 107, 113, 118, 119, 120, 121, 122,
    // 8 bits
    38, 42, 44, 59, 88, 90,
    // 10 bits
    33, 34, 40, 41, 63,
    // 11 bits
    39, 43, 124,
    // 12 bits
    35, 62,
    // 13 bits
    0, 36, 64, 91, 93, 126,
    // 14 bits
    94, 125,
    // 15 bits
    60, 96, 123,
    // 19 bits
    92, 195, 208,
    // 20 bits
    128, 130, 131, 162, 184, 194, 224, 226,
    // 21 bits
    153, 161, 167, 172, 176, 177, 179, 209, 216, 217, 227, 229, 230,
    // 22 bits
    129, 132, 133, 134, 136, 146, 154, 156, 160, 163, 164, 169, 170, 173, 178, 181, 185, 186, 187,
    189, 190, 196, 198, 228, 232, 233,
    // 23 bits
    1, 135, 137, 138, 139, 140, 141, 143, 147, 149, 150, 151, 152, 155, 157, 158, 165, 166, 168,
    174, 175, 180, 182, 183, 188, 191, 197, 231, 239,
    // 24 bits
    9, 142, 144, 145, 148, 159, 171, 206, 215, 225, 236, 237,
    // 25 bits
    199, 207, 234, 235,
    // 26 bits
    192, 193, 200, 201, 202, 205, 210, 213, 218, 219, 238, 240, 242, 243, 255,
    // 27 bits
    203, 204, 211, 212, 214, 221, 222, 223, 241, 244, 245, 246, 247, 248, 250, 251, 252, 253, 254,
    // 28 bits
    2, 3, 4, 5, 6, 7, 8, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21, 23, 24, 25, 26, 27, 28, 29, 30,
    31, 127, 220, 249,
    // 30 bits
    10, 13, 22,
];

/// Number of Huffman codes at each bit length `1..=30`.
const HPACK_HUFFMAN_COUNTS: [u8; 30] = [
    0, 0, 0, 0, 10, 26, 32, 6, 0, 5, 3, 2, 6, 2, 3, 0, 0, 0, 3, 8, 13, 26, 29, 12, 4, 15, 19, 29,
    0, 3,
];

/// Stateful HTTP/2 HPACK header decoder (`struct hpack_decoder`).
#[derive(Debug, Clone)]
pub struct HpackDecoder {
    table: VecDeque<(String, String)>,
    size: usize,
    max_size: usize,
}

impl Default for HpackDecoder {
    fn default() -> Self {
        Self::new(HPACK_DEFAULT_HEADER_TABLE_SIZE)
    }
}

impl HpackDecoder {
    /// Creates a new HPACK decoder with the given initial dynamic header table limit.
    pub fn new(header_table_size: usize) -> Self {
        Self {
            table: VecDeque::new(),
            size: 0,
            max_size: header_table_size,
        }
    }

    /// Returns the current maximum dynamic table size in bytes.
    pub fn max_table_size(&self) -> usize {
        self.max_size
    }

    /// Returns the current occupied dynamic table size in bytes.
    pub fn current_table_size(&self) -> usize {
        self.size
    }

    /// Returns the number of entries currently stored in the dynamic table.
    pub fn dynamic_entry_count(&self) -> usize {
        self.table.len()
    }

    /// Decodes an HPACK header block into a newly allocated vector of `(name, value)` pairs.
    pub fn decode(&mut self, data: &[u8]) -> VlcResult<Vec<(String, String)>> {
        let mut headers = Vec::new();
        let _count = self.decode_into(data, &mut headers, usize::MAX)?;
        Ok(headers)
    }

    /// Decodes an HPACK header block, appending at most `max` headers to `headers` and
    /// returning the total number of header fields decoded from the block.
    ///
    /// On error, `headers` is rolled back to its original length so no partial block
    /// entries remain.
    pub fn decode_into(
        &mut self,
        mut data: &[u8],
        headers: &mut Vec<(String, String)>,
        max: usize,
    ) -> VlcResult<usize> {
        let initial_len = headers.len();
        let mut stored = 0usize;
        let mut count = 0usize;

        while !data.is_empty() {
            match self.decode_hdr(&mut data) {
                Ok(Some((name, value))) => {
                    if stored < max {
                        headers.push((name, value));
                        stored += 1;
                    }
                    count += 1;
                }
                Ok(None) => {
                    // Dynamic table size update produces no header entry.
                }
                Err(err) => {
                    headers.truncate(initial_len);
                    return Err(err);
                }
            }
        }

        Ok(count)
    }

    fn lookup_name(&self, idx: u32) -> VlcResult<String> {
        if idx == 0 {
            return Err(VlcError::InvalidArg("HPACK index 0 is invalid".into()));
        }
        let zero_based = (idx - 1) as usize;
        if let Some(&name) = HPACK_STATIC_NAMES.get(zero_based) {
            return Ok(name.to_owned());
        }
        let dyn_idx = zero_based - HPACK_STATIC_NAMES.len();
        self.table
            .get(dyn_idx)
            .map(|(name, _)| name.clone())
            .ok_or_else(|| VlcError::InvalidArg(format!("HPACK header index out of range: {idx}")))
    }

    fn lookup_value(&self, idx: u32) -> VlcResult<String> {
        if idx == 0 {
            return Err(VlcError::InvalidArg("HPACK index 0 is invalid".into()));
        }
        let zero_based = (idx - 1) as usize;
        if let Some(&val) = HPACK_STATIC_VALUES.get(zero_based) {
            return Ok(val.to_owned());
        }
        if zero_based < HPACK_STATIC_NAMES.len() {
            return Ok(String::new());
        }
        let dyn_idx = zero_based - HPACK_STATIC_NAMES.len();
        self.table
            .get(dyn_idx)
            .map(|(_, val)| val.clone())
            .ok_or_else(|| VlcError::InvalidArg(format!("HPACK header index out of range: {idx}")))
    }

    fn evict(&mut self) {
        while self.size > self.max_size {
            if let Some((name, value)) = self.table.pop_back() {
                let entry_size = HPACK_ENTRY_OVERHEAD + name.len() + value.len();
                self.size = self.size.saturating_sub(entry_size);
            } else {
                self.size = 0;
                break;
            }
        }
    }

    fn append_hdr(&mut self, name: String, value: String) {
        let entry_size = HPACK_ENTRY_OVERHEAD
            .saturating_add(name.len())
            .saturating_add(value.len());
        self.table.push_front((name, value));
        self.size = self.size.saturating_add(entry_size);
        self.evict();
    }

    fn decode_hdr(&mut self, data: &mut &[u8]) -> VlcResult<Option<(String, String)>> {
        let first = *data
            .first()
            .ok_or_else(|| VlcError::InvalidArg("empty HPACK header field".into()))?;

        if (first & 0x80) != 0 {
            self.decode_hdr_indexed(data).map(Some)
        } else if (first & 0x40) != 0 {
            self.decode_hdr_index(data).map(Some)
        } else if (first & 0x20) != 0 {
            self.decode_tbl_update(data)?;
            Ok(None)
        } else {
            // Both literal without indexing (0x00) and never indexed (0x10) share this path.
            self.decode_hdr_noindex(data).map(Some)
        }
    }

    fn decode_hdr_indexed(&self, data: &mut &[u8]) -> VlcResult<(String, String)> {
        let idx = decode_int(7, data)?;
        let name = self.lookup_name(idx)?;
        let value = self.lookup_value(idx)?;
        Ok((name, value))
    }

    fn decode_hdr_index(&mut self, data: &mut &[u8]) -> VlcResult<(String, String)> {
        let idx = decode_int(6, data)?;
        let name = if idx != 0 {
            self.lookup_name(idx)?
        } else {
            decode_str(data)?
        };
        let value = decode_str(data)?;
        self.append_hdr(name.clone(), value.clone());
        Ok((name, value))
    }

    fn decode_hdr_noindex(&self, data: &mut &[u8]) -> VlcResult<(String, String)> {
        let idx = decode_int(4, data)?;
        let name = if idx != 0 {
            self.lookup_name(idx)?
        } else {
            decode_str(data)?
        };
        let value = decode_str(data)?;
        Ok((name, value))
    }

    fn decode_tbl_update(&mut self, data: &mut &[u8]) -> VlcResult<()> {
        let new_max = decode_int(5, data)? as usize;
        if new_max > self.max_size {
            return Err(VlcError::InvalidArg(format!(
                "HPACK dynamic table size {new_max} exceeds limit {}",
                self.max_size
            )));
        }
        self.max_size = new_max;
        self.evict();
        Ok(())
    }
}

/// Allocates and initializes an HPACK decoder (`hpack_decode_init`).
pub fn hpack_decode_init(header_table_size: usize) -> HpackDecoder {
    HpackDecoder::new(header_table_size)
}

/// Releases an HPACK decoder (`hpack_decode_destroy`).
pub fn hpack_decode_destroy(_dec: HpackDecoder) {}

/// Decodes an HPACK header block (`hpack_decode`), storing up to `max` `(name, value)`
/// pairs into `headers` and returning the total number of decoded headers.
pub fn hpack_decode(
    dec: &mut HpackDecoder,
    data: &[u8],
    headers: &mut Vec<(String, String)>,
    max: usize,
) -> VlcResult<usize> {
    dec.decode_into(data, headers, max)
}

/// Encodes a single header field using literal never-indexed representation
/// (`hpack_encode_hdr_neverindex`).
///
/// Header names are lowercased ASCII as required by HTTP/2 (RFC 9113). If `buf` is
/// `None` or shorter than the encoded length, writes at most the available slice bytes
/// and returns the full encoded byte count required.
pub fn hpack_encode_hdr_neverindex(
    buf: Option<&mut [u8]>,
    name: &str,
    value: &str,
) -> usize {
    let mut writer = HpackWriter::new(buf);
    writer.encode_hdr_neverindex(name, value);
    writer.written()
}

/// Encodes a slice of `(name, value)` header pairs into `buf` (`hpack_encode`).
///
/// Uses literal never-indexed representation (matching upstream `hpackenc.c`). If `buf`
/// is `None` or smaller than the required output, writes up to `buf.len()` bytes and
/// returns the total encoded byte count.
pub fn hpack_encode(buf: Option<&mut [u8]>, headers: &[(&str, &str)]) -> usize {
    let mut writer = HpackWriter::new(buf);
    for &(name, value) in headers {
        writer.encode_hdr_neverindex(name, value);
    }
    writer.written()
}

/// Convenience helper returning an owned buffer encoded via `hpack_encode_hdr_neverindex`.
pub fn hpack_encode_hdr_neverindex_vec(name: &str, value: &str) -> Vec<u8> {
    let len = hpack_encode_hdr_neverindex(None, name, value);
    let mut out = vec![0u8; len];
    let written = hpack_encode_hdr_neverindex(Some(&mut out), name, value);
    debug_assert_eq!(written, len);
    out
}

/// Convenience helper returning an owned buffer encoded via `hpack_encode`.
pub fn hpack_encode_vec(headers: &[(&str, &str)]) -> Vec<u8> {
    let len = hpack_encode(None, headers);
    let mut out = vec![0u8; len];
    let written = hpack_encode(Some(&mut out), headers);
    debug_assert_eq!(written, len);
    out
}

/// Decodes an HPACK variable-length unsigned integer with an `n`-bit prefix (`1..=8`).
fn decode_int(n: u8, data: &mut &[u8]) -> VlcResult<u32> {
    debug_assert!((1..=8).contains(&n));
    let (&first, rest) = data
        .split_first()
        .ok_or_else(|| VlcError::InvalidArg("truncated HPACK integer".into()))?;
    *data = rest;

    let mask = ((1u32 << n) - 1) as u32;
    let mut value = (first as u32) & mask;

    if value == mask {
        let mut shift = 0u32;
        loop {
            let (&b, next) = data
                .split_first()
                .ok_or_else(|| VlcError::InvalidArg("truncated HPACK integer continuation".into()))?;
            *data = next;

            if shift >= 28 {
                return Err(VlcError::InvalidArg("HPACK integer overflow".into()));
            }

            value = value
                .checked_add(((b & 0x7F) as u32) << shift)
                .ok_or_else(|| VlcError::InvalidArg("HPACK integer overflow".into()))?;
            shift += 7;

            if (b & 0x80) == 0 {
                break;
            }
        }
    }

    Ok(value)
}

/// Decodes an HPACK string literal (raw or Huffman-coded).
fn decode_str(data: &mut &[u8]) -> VlcResult<String> {
    let &first = data
        .first()
        .ok_or_else(|| VlcError::InvalidArg("truncated HPACK string header".into()))?;
    let huffman = (first & 0x80) != 0;
    let len = decode_int(7, data)? as usize;

    if len > data.len() {
        return Err(VlcError::InvalidArg("truncated HPACK string literal".into()));
    }
    if len > HPACK_MAX_STRING_LEN {
        return Err(VlcError::InvalidArg(format!(
            "HPACK string literal length {len} exceeds {HPACK_MAX_STRING_LEN}"
        )));
    }

    let (raw, rest) = data.split_at(len);
    *data = rest;

    let bytes = if huffman {
        decode_str_huffman(raw)?
    } else {
        raw.to_vec()
    };

    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

fn decode_str_huffman(data: &[u8]) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(2));
    let mut bit_pos = 0usize;

    while let Some(sym) = decode_byte_huffman(data, &mut bit_pos)? {
        out.push(sym);
    }

    Ok(out)
}

fn decode_byte_huffman(data: &[u8], bit_pos: &mut usize) -> VlcResult<Option<u8>> {
    let total_bits = data.len() * 8;
    if *bit_pos >= total_bits {
        return Ok(None);
    }

    let start_bit = *bit_pos;
    let mut p_idx = 0usize;
    let mut code = 0u32;
    let mut offset = 0u32;

    for (i, &count_u8) in HPACK_HUFFMAN_COUNTS.iter().enumerate() {
        code <<= 1;
        if *bit_pos < total_bits {
            let bit = (data[*bit_pos >> 3] >> (7 - (*bit_pos & 7))) & 1;
            code |= bit as u32;
            *bit_pos += 1;
        } else {
            // Remaining bits are padded with EOS prefix (all 1s).
            code |= 1;
        }

        let count = count_u8 as u32;
        if code >= offset && (code - offset) < count {
            if start_bit + i + 1 > total_bits {
                return Err(VlcError::InvalidArg("invalid HPACK Huffman padding".into()));
            }
            return Ok(Some(HPACK_HUFFMAN_SYMBOLS[p_idx + (code - offset) as usize]));
        }

        p_idx += count as usize;
        offset = (offset + count) * 2;
    }

    if code == 0x3FFF_FFFF {
        if total_bits - start_bit > 7 {
            return Err(VlcError::InvalidArg(
                "HPACK Huffman stream contains explicit or overlong EOS".into(),
            ));
        }
        return Ok(None);
    }

    Err(VlcError::InvalidArg("invalid HPACK Huffman code".into()))
}

struct HpackWriter<'a> {
    buf: Option<&'a mut [u8]>,
    pos: usize,
}

impl<'a> HpackWriter<'a> {
    fn new(buf: Option<&'a mut [u8]>) -> Self {
        Self { buf, pos: 0 }
    }

    fn written(&self) -> usize {
        self.pos
    }

    fn write_byte(&mut self, byte: u8) {
        if let Some(slice) = self.buf.as_deref_mut() {
            if let Some(slot) = slice.get_mut(self.pos) {
                *slot = byte;
            }
        }
        self.pos += 1;
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        if let Some(slice) = self.buf.as_deref_mut() {
            if self.pos < slice.len() {
                let copy_len = bytes.len().min(slice.len() - self.pos);
                slice[self.pos..self.pos + copy_len].copy_from_slice(&bytes[..copy_len]);
            }
        }
        self.pos += bytes.len();
    }

    fn write_bytes_lower(&mut self, bytes: &[u8]) {
        if let Some(slice) = self.buf.as_deref_mut() {
            if self.pos < slice.len() {
                let copy_len = bytes.len().min(slice.len() - self.pos);
                for (dst, &src) in slice[self.pos..self.pos + copy_len]
                    .iter_mut()
                    .zip(&bytes[..copy_len])
                {
                    *dst = src.to_ascii_lowercase();
                }
            }
        }
        self.pos += bytes.len();
    }

    fn encode_int(&mut self, mut value: usize, n: u8, top_bits: u8) {
        debug_assert!((1..=8).contains(&n));
        let mask = (1usize << n) - 1;

        if value < mask {
            self.write_byte(top_bits | (value as u8));
            return;
        }

        self.write_byte(top_bits | (mask as u8));
        value -= mask;

        while value >= 128 {
            self.write_byte(0x80 | ((value & 0x7F) as u8));
            value >>= 7;
        }

        self.write_byte(value as u8);
    }

    fn encode_str_raw(&mut self, bytes: &[u8]) {
        self.encode_int(bytes.len(), 7, 0x00);
        self.write_bytes(bytes);
    }

    fn encode_str_raw_lower(&mut self, bytes: &[u8]) {
        self.encode_int(bytes.len(), 7, 0x00);
        self.write_bytes_lower(bytes);
    }

    fn encode_hdr_neverindex(&mut self, name: &str, value: &str) {
        self.write_byte(0x10);
        self.encode_str_raw_lower(name.as_bytes());
        self.encode_str_raw(value.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_integers_rfc7541_examples() {
        // RFC 7541 C.1.1: 10 with 5-bit prefix across arbitrary top 3 bits
        for top in 0u8..8 {
            let data = [(top << 5) | 0x0A];
            let mut slice = &data[..];
            assert_eq!(decode_int(5, &mut slice).unwrap(), 10);
            assert!(slice.is_empty());
        }

        // RFC 7541 C.1.2: 1337 with 5-bit prefix
        for top in 0u8..8 {
            let data = [(top << 5) | 0x1F, 0x9A, 0x0A];
            let mut slice = &data[..];
            assert_eq!(decode_int(5, &mut slice).unwrap(), 1337);
            assert!(slice.is_empty());
            // Truncated buffer must error
            for cut in 0..data.len() {
                let mut short = &data[..cut];
                assert!(decode_int(5, &mut short).is_err());
            }
        }

        // RFC 7541 C.1.3: 42 with 8-bit prefix
        let data = [42u8];
        let mut slice = &data[..];
        assert_eq!(decode_int(8, &mut slice).unwrap(), 42);

        // Overflow guard (shift >= 28)
        let overflow = [0x1F, 0x80, 0x80, 0x80, 0x80, 0x01];
        let mut slice = &overflow[..];
        assert!(decode_int(5, &mut slice).is_err());
    }

    #[test]
    fn decode_requests_raw_and_huffman_rfc7541() {
        let mut dec = hpack_decode_init(4096);
        assert_eq!(dec.decode(&[]).unwrap(), Vec::<(String, String)>::new());

        // RFC 7541 C.3.1 (raw)
        let req1 = b"\x82\x86\x84\x41\x0fwww.example.com";
        assert_eq!(
            dec.decode(req1).unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "http".into()),
                (":path".into(), "/".into()),
                (":authority".into(), "www.example.com".into()),
            ]
        );
        // RFC 7541 C.3.2 (uses dynamic table index 62 -> 0xbe)
        let req2 = b"\x82\x86\x84\xbe\x58\x08no-cache";
        assert_eq!(
            dec.decode(req2).unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "http".into()),
                (":path".into(), "/".into()),
                (":authority".into(), "www.example.com".into()),
                ("cache-control".into(), "no-cache".into()),
            ]
        );
        hpack_decode_destroy(dec);

        // RFC 7541 C.4.1..C.4.3 (Huffman)
        let mut hdec = hpack_decode_init(4096);
        let hreq1 = b"\x82\x86\x84\x41\x8c\xf1\xe3\xc2\xe5\xf2\x3a\x6b\xa0\xab\x90\xf4\xff";
        let hreq2 = b"\x82\x86\x84\xbe\x58\x86\xa8\xeb\x10\x64\x9c\xbf";
        let hreq3 = b"\x82\x87\x85\xbf\x40\x88\x25\xa8\x49\xe9\x5b\xa9\x7d\x7f\x89\x25\xa8\x49\xe9\x5b\xb8\xe8\xb4\xbf";
        assert_eq!(hdec.decode(hreq1).unwrap()[3], (":authority".into(), "www.example.com".into()));
        assert_eq!(hdec.decode(hreq2).unwrap()[4], ("cache-control".into(), "no-cache".into()));
        let parsed3 = hdec.decode(hreq3).unwrap();
        assert_eq!(parsed3[2], (":path".into(), "/index.html".into()));
        assert_eq!(parsed3[4], ("custom-key".into(), "custom-value".into()));
    }

    #[test]
    fn decode_responses_with_eviction_and_table_updates() {
        // RFC 7541 C.6 (Huffman responses with 256-byte table)
        let mut dec = hpack_decode_init(256);
        let resp1 = b"\x48\x82\x64\x02\x58\x85\xae\xc3\x77\x1a\x4b\x61\x96\xd0\x7a\xbe\x94\x10\x54\xd4\x44\xa8\x20\x05\x95\x04\x0b\x81\x66\xe0\x82\xa6\x2d\x1b\xff\x6e\x91\x9d\x29\xad\x17\x18\x63\xc7\x8f\x0b\x97\xc8\xe9\xae\x82\xae\x43\xd3";
        let resp2 = b"\x48\x83\x64\x0e\xff\xc1\xc0\xbf";
        let resp3 = b"\x88\xc1\x61\x96\xd0\x7a\xbe\x94\x10\x54\xd4\x44\xa8\x20\x05\x95\x04\x0b\x81\x66\xe0\x84\xa6\x2d\x1b\xff\xc0\x5a\x83\x9b\xd9\xab\x77\xad\x94\xe7\x82\x1d\xd7\xf2\xe6\xc7\xb3\x35\xdf\xdf\xcd\x5b\x39\x60\xd5\xaf\x27\x08\x7f\x36\x72\xc1\xab\x27\x0f\xb5\x29\x1f\x95\x87\x31\x60\x65\xc0\x03\xed\x4e\xe5\xb1\x06\x3d\x50\x07";

        assert_eq!(dec.decode(resp1).unwrap().len(), 4);
        let r2 = dec.decode(resp2).unwrap();
        assert_eq!(r2[0], (":status".into(), "307".into()));
        assert_eq!(r2[3], ("location".into(), "https://www.example.com".into()));
        let r3 = dec.decode(resp3).unwrap();
        assert_eq!(r3[5].0, "set-cookie");
        assert_eq!(
            r3[5].1,
            "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1"
        );
        assert!(dec.current_table_size() <= 256);

        // Table size update: shrinking to 0 evicts everything, growing above max fails
        assert_eq!(dec.decode(&[0x20]).unwrap().len(), 0);
        assert_eq!(dec.current_table_size(), 0);
        assert_eq!(dec.dynamic_entry_count(), 0);
        assert!(dec.decode(&[0x3f, 0x01]).is_err());
    }

    #[test]
    fn encode_roundtrip_and_buffer_sizing() {
        let long_val = "v".repeat(200);
        let headers = [
            (":method", "GET"),
            (":scheme", "https"),
            (":path", "/index.html"),
            ("Cache-Control", "no-cache"),
            ("X-Custom-Header", long_val.as_str()),
        ];

        let needed = hpack_encode(None, &headers);
        // Every truncated length must return `needed` without panicking
        let mut scratch = vec![0u8; needed + 16];
        for cap in 0..=needed {
            assert_eq!(hpack_encode(Some(&mut scratch[..cap]), &headers), needed);
        }

        let encoded = hpack_encode_vec(&headers);
        assert_eq!(encoded.len(), needed);

        let single = hpack_encode_hdr_neverindex_vec("Host", "example.com");
        assert_eq!(single[0], 0x10);

        let mut dec = hpack_decode_init(4096);
        let mut decoded = Vec::new();
        // Also verify `max` cap returns total count while limiting stored headers
        let total = hpack_decode(&mut dec, &encoded, &mut decoded, 4).unwrap();
        assert_eq!(total, 5);
        assert_eq!(decoded.len(), 4);
        assert_eq!(decoded[3], ("cache-control".into(), "no-cache".into()));

        decoded.clear();
        let total_all = hpack_decode(&mut dec, &encoded, &mut decoded, 16).unwrap();
        assert_eq!(total_all, 5);
        assert_eq!(decoded[4].0, "x-custom-header");
        assert_eq!(decoded[4].1.len(), 200);
    }

    #[test]
    fn decode_rejects_invalid_inputs_atomically() {
        let mut dec = hpack_decode_init(4096);
        let mut headers = vec![("existing".into(), "kept".into())];

        // Index 0 in indexed header representation (0x80) followed by valid header would fail;
        // valid header followed by invalid index 0 must roll back the new entry.
        let bad_block = [0x82, 0x80];
        assert!(hpack_decode(&mut dec, &bad_block, &mut headers, 10).is_err());
        assert_eq!(headers, vec![("existing".into(), "kept".into())]);

        // Invalid Huffman zero padding (0x00 -> 5-bit '0' + 3 zero bits) must fail
        let bad_huff = [0x40, 0x01, b'k', 0x81, 0x00];
        assert!(dec.decode(&bad_huff).is_err());
    }
}
