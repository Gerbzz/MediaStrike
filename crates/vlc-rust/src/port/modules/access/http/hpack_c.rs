//! Pure-Rust port of `videolan/vlc` `modules/access/http/hpack.c`
//! (HPACK Header Compression for HTTP/2, RFC 7541).
//!
//! Upstream provenance:
//! - Source file: `modules/access/http/hpack.c` (Copyright (C) 2015 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;

use crate::prelude::*;

/// Per-entry dynamic table overhead in octets (RFC 7541 Section 4.1).
pub const HPACK_ENTRY_OVERHEAD: usize = 32;

/// Maximum permitted decoded string literal length in octets (matches C `65535`).
pub const HPACK_MAX_STRING_LEN: usize = 65_535;

/// HPACK Static Table header names (RFC 7541 Appendix A, indices 1..=61).
pub const HPACK_NAMES: [&str; 61] = [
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

/// HPACK Static Table header values (RFC 7541 Appendix A, indices 1..=16).
pub const HPACK_VALUES: [&str; 16] = [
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

/// Canonical HPACK Huffman symbol table ordered by code bit-length (RFC 7541 Appendix B).
const HPACK_HUFFMAN_TAB: [u8; 256] = [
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

/// Number of Huffman symbols at each code bit-length from 1 to 30 bits.
const HPACK_HUFFMAN_VALUES: [u8; 30] = [
    0, 0, 0, 0, 10, 26, 32, 6, 0, 5, 3, 2, 6, 2, 3, 0, 0, 0, 3, 8, 13, 26, 29, 12, 4, 15, 19, 29,
    0, 3,
];

/// Sentinel returned by `hpack_decode_byte_huffman` when End-of-String (EOS) is decoded.
const HPACK_HUFFMAN_EOS: u16 = 256;

/// HPACK HTTP/2 header decoder (`struct hpack_decoder`).
#[derive(Debug, Clone)]
pub struct HpackDecoder {
    table: VecDeque<(Vec<u8>, Vec<u8>)>,
    size: usize,
    max_size: usize,
}

impl HpackDecoder {
    /// Initializes an HPACK decoder with the given initial dynamic table size limit.
    ///
    /// Mirrors `hpack_decode_init` in `modules/access/http/hpack.c`.
    pub fn new(header_table_size: usize) -> Self {
        Self {
            table: VecDeque::new(),
            size: 0,
            max_size: header_table_size,
        }
    }

    /// Returns the current dynamic table maximum size in octets.
    pub fn max_size(&self) -> usize {
        self.max_size
    }

    /// Returns the current dynamic table occupancy in octets.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Returns the number of entries currently stored in the dynamic table.
    pub fn entries(&self) -> usize {
        self.table.len()
    }

    /// Looks up a header name by 1-based HPACK static/dynamic table index.
    fn lookup_name(&self, idx: u32) -> VlcResult<Vec<u8>> {
        if idx == 0 {
            return Err(VlcError::InvalidArg("HPACK index 0 is invalid".to_string()));
        }

        let idx = (idx - 1) as usize;
        if let Some(name) = HPACK_NAMES.get(idx) {
            return Ok(name.as_bytes().to_vec());
        }

        let dyn_idx = idx - HPACK_NAMES.len();
        if dyn_idx < self.table.len() {
            let pos = self.table.len() - (dyn_idx + 1);
            return Ok(self.table[pos].0.clone());
        }

        Err(VlcError::InvalidArg(format!(
            "HPACK header index {} out of bounds",
            idx + 1
        )))
    }

    /// Looks up a header value by 1-based HPACK static/dynamic table index.
    fn lookup_value(&self, idx: u32) -> VlcResult<Vec<u8>> {
        if idx == 0 {
            return Err(VlcError::InvalidArg("HPACK index 0 is invalid".to_string()));
        }

        let idx = (idx - 1) as usize;
        if let Some(value) = HPACK_VALUES.get(idx) {
            return Ok(value.as_bytes().to_vec());
        }
        if idx < HPACK_NAMES.len() {
            return Ok(Vec::new());
        }

        let dyn_idx = idx - HPACK_NAMES.len();
        if dyn_idx < self.table.len() {
            let pos = self.table.len() - (dyn_idx + 1);
            return Ok(self.table[pos].1.clone());
        }

        Err(VlcError::InvalidArg(format!(
            "HPACK header index {} out of bounds",
            idx + 1
        )))
    }

    /// Evicts oldest dynamic table entries until `size <= max_size`.
    fn evict(&mut self) {
        while self.size > self.max_size {
            if let Some((name, value)) = self.table.pop_front() {
                let entry_size = HPACK_ENTRY_OVERHEAD + name.len() + value.len();
                self.size = self.size.saturating_sub(entry_size);
            } else {
                self.size = 0;
                break;
            }
        }
    }

    /// Inserts a header field at the logical front of the dynamic table and evicts overflow.
    fn append_hdr(&mut self, name: Vec<u8>, value: Vec<u8>) {
        let entry_size = HPACK_ENTRY_OVERHEAD + name.len() + value.len();
        self.table.push_back((name, value));
        self.size = self.size.saturating_add(entry_size);
        self.evict();
    }

    /// Decodes an Indexed Header Field Representation (prefix bit `1`).
    fn decode_hdr_indexed(&mut self, data: &mut &[u8]) -> VlcResult<Option<(Vec<u8>, Vec<u8>)>> {
        let idx = hpack_decode_int(7, data)?;
        let name = self.lookup_name(idx)?;
        let value = self.lookup_value(idx)?;
        Ok(Some((name, value)))
    }

    /// Decodes a Literal Header Field with Incremental Indexing (prefix bits `01`).
    fn decode_hdr_index(&mut self, data: &mut &[u8]) -> VlcResult<Option<(Vec<u8>, Vec<u8>)>> {
        let idx = hpack_decode_int(6, data)?;
        let name = if idx != 0 {
            self.lookup_name(idx)?
        } else {
            hpack_decode_str(data)?
        };
        let value = hpack_decode_str(data)?;
        self.append_hdr(name.clone(), value.clone());
        Ok(Some((name, value)))
    }

    /// Decodes a Literal Header Field without Indexing or Never Indexed (`0000` / `0001`).
    fn decode_hdr_noindex(&mut self, data: &mut &[u8]) -> VlcResult<Option<(Vec<u8>, Vec<u8>)>> {
        let idx = hpack_decode_int(4, data)?;
        let name = if idx != 0 {
            self.lookup_name(idx)?
        } else {
            hpack_decode_str(data)?
        };
        let value = hpack_decode_str(data)?;
        Ok(Some((name, value)))
    }

    /// Decodes a Dynamic Table Size Update (prefix bits `001`).
    fn decode_tbl_update(&mut self, data: &mut &[u8]) -> VlcResult<Option<(Vec<u8>, Vec<u8>)>> {
        let max = hpack_decode_int(5, data)? as usize;
        if max > self.max_size {
            // Increasing the maximum beyond the configured limit is not permitted.
            return Err(VlcError::InvalidArg(
                "HPACK dynamic table size increase is not permitted".to_string(),
            ));
        }

        self.max_size = max;
        self.evict();
        Ok(None)
    }

    /// Decodes a single HPACK header field or dynamic table size update into raw octets.
    ///
    /// Mirrors `hpack_decode_hdr` in `modules/access/http/hpack.c`.
    pub fn decode_hdr_raw(&mut self, data: &mut &[u8]) -> VlcResult<Option<(Vec<u8>, Vec<u8>)>> {
        let Some(&b) = data.first() else {
            return Err(VlcError::InvalidArg("empty HPACK header block".to_string()));
        };

        if (b & 0x80) != 0 {
            self.decode_hdr_indexed(data)
        } else if (b & 0x40) != 0 {
            self.decode_hdr_index(data)
        } else if (b & 0x20) != 0 {
            self.decode_tbl_update(data)
        } else {
            // NOTE: never indexed and not indexed are treated identically.
            self.decode_hdr_noindex(data)
        }
    }

    /// Decodes a single HPACK header field or dynamic table size update as UTF-8 strings.
    pub fn decode_hdr(&mut self, data: &mut &[u8]) -> VlcResult<Option<(String, String)>> {
        match self.decode_hdr_raw(data)? {
            Some((name, value)) => Ok(Some((bytes_to_string(&name), bytes_to_string(&value)))),
            None => Ok(None),
        }
    }

    /// Decodes an entire HPACK header block into raw `(name, value)` byte pairs.
    pub fn decode_raw(&mut self, mut data: &[u8]) -> VlcResult<Vec<(Vec<u8>, Vec<u8>)>> {
        let mut headers = Vec::new();
        while !data.is_empty() {
            if let Some(pair) = self.decode_hdr_raw(&mut data)? {
                headers.push(pair);
            }
        }
        Ok(headers)
    }

    /// Decodes an entire HPACK header block into `(name, value)` string pairs.
    pub fn decode(&mut self, data: &[u8]) -> VlcResult<Vec<(String, String)>> {
        let raw = self.decode_raw(data)?;
        Ok(raw
            .into_iter()
            .map(|(n, v)| (bytes_to_string(&n), bytes_to_string(&v)))
            .collect())
    }

    /// Decodes an HPACK header block, storing up to `max` headers and returning `(headers, total_count)`.
    ///
    /// Mirrors `hpack_decode` in `modules/access/http/hpack.c`: all headers in the block are
    /// validated and applied to the dynamic table, while at most `max` pairs are retained.
    pub fn decode_bounded(
        &mut self,
        mut data: &[u8],
        max: usize,
    ) -> VlcResult<(Vec<(String, String)>, usize)> {
        let mut headers = Vec::with_capacity(max.min(64));
        let mut count = 0usize;

        while !data.is_empty() {
            let Some((name, value)) = self.decode_hdr_raw(&mut data)? else {
                continue;
            };

            if headers.len() < max {
                headers.push((bytes_to_string(&name), bytes_to_string(&value)));
            }
            count += 1;
        }

        Ok((headers, count))
    }
}

/// Converts decoded header bytes to `String` (preserving ASCII/UTF-8 losslessly and replacing
/// invalid sequences without failing, matching C's byte-transparent `char *` handling).
fn bytes_to_string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Initializes a new [`HpackDecoder`] with `header_table_size` maximum dynamic table size.
///
/// Mirrors `hpack_decode_init` in `modules/access/http/hpack.c`.
pub fn hpack_decode_init(header_table_size: usize) -> HpackDecoder {
    HpackDecoder::new(header_table_size)
}

/// Destroys an [`HpackDecoder`] instance.
///
/// Mirrors `hpack_decode_destroy` in `modules/access/http/hpack.c`.
pub fn hpack_decode_destroy(_dec: HpackDecoder) {}

/// Decodes an HPACK header block using `dec`, returning up to `max` decoded `(name, value)` pairs
/// alongside the total decoded header count.
///
/// Mirrors `hpack_decode` in `modules/access/http/hpack.c`.
pub fn hpack_decode(
    dec: &mut HpackDecoder,
    data: &[u8],
    max: usize,
) -> VlcResult<(Vec<(String, String)>, usize)> {
    dec.decode_bounded(data, max)
}

/// Decodes an HPACK unsigned variable-length integer with an `n`-bit prefix (`1 <= n <= 8`),
/// advancing `data` past the consumed bytes.
///
/// Mirrors `hpack_decode_int` in `modules/access/http/hpack.c`.
pub fn hpack_decode_int(n: u32, data: &mut &[u8]) -> VlcResult<u32> {
    if !(1..=8).contains(&n) {
        return Err(VlcError::InvalidArg(format!(
            "HPACK integer prefix bits out of range: {n}"
        )));
    }
    if data.is_empty() {
        return Err(VlcError::InvalidArg(
            "truncated HPACK integer input".to_string(),
        ));
    }

    let mask = (1u32 << n) - 1;
    let mut rest = *data;
    let mut i = (rest[0] as u32) & mask;
    rest = &rest[1..];

    if i == mask {
        let mut shift = 0u32;
        loop {
            if rest.is_empty() {
                return Err(VlcError::InvalidArg(
                    "truncated multi-byte HPACK integer".to_string(),
                ));
            }
            if shift >= 28 {
                return Err(VlcError::InvalidArg(
                    "HPACK integer exceeds maximum range".to_string(),
                ));
            }

            let b = rest[0];
            rest = &rest[1..];
            i = i
                .checked_add(((b & 0x7F) as u32) << shift)
                .ok_or_else(|| VlcError::InvalidArg("HPACK integer overflow".to_string()))?;
            shift += 7;

            if (b & 0x80) == 0 {
                break;
            }
        }
    }

    *data = rest;
    Ok(i)
}

/// Decodes a raw (uncompressed) HPACK string literal.
///
/// Mirrors `hpack_decode_str_raw` in `modules/access/http/hpack.c`.
pub fn hpack_decode_str_raw(data: &[u8]) -> Vec<u8> {
    data.to_vec()
}

/// Decodes a single Huffman-encoded symbol from `data` starting at `bit_pos`,
/// returning `0..=255` for a byte or `256` for EOS.
///
/// Mirrors `hpack_decode_byte_huffman` in `modules/access/http/hpack.c`.
fn hpack_decode_byte_huffman(data: &[u8], bit_pos: &mut usize) -> VlcResult<u16> {
    let total_bits = data.len() * 8;
    let mut p_idx = 0usize;
    let mut code = 0u32;
    let mut offset = 0u32;

    for &count in &HPACK_HUFFMAN_VALUES {
        code <<= 1;

        if *bit_pos < total_bits {
            let byte_idx = *bit_pos >> 3;
            let bit_shift = 7 - (*bit_pos & 7);
            code |= ((data[byte_idx] >> bit_shift) & 1) as u32;
            *bit_pos += 1;
        } else {
            // EOS padding is all ones.
            code |= 1;
        }

        let count_u32 = count as u32;
        if code < offset {
            return Err(VlcError::InvalidArg("invalid HPACK Huffman state".to_string()));
        }
        let delta = code - offset;
        if delta < count_u32 {
            return Ok(HPACK_HUFFMAN_TAB[p_idx + delta as usize] as u16);
        }

        p_idx += count as usize;
        offset = (offset + count_u32) * 2;
    }

    if code == 0x3fff_ffff {
        return Ok(HPACK_HUFFMAN_EOS);
    }

    Err(VlcError::InvalidArg(
        "invalid HPACK Huffman code or padding".to_string(),
    ))
}

/// Decodes a Huffman-encoded HPACK string literal.
///
/// Mirrors `hpack_decode_str_huffman` in `modules/access/http/hpack.c`.
pub fn hpack_decode_str_huffman(data: &[u8]) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() * 2);
    let mut bit_pos = 0usize;

    loop {
        let sym = hpack_decode_byte_huffman(data, &mut bit_pos)?;
        if sym == HPACK_HUFFMAN_EOS {
            break;
        }
        out.push(sym as u8);
    }

    Ok(out)
}

/// Decodes an HPACK string literal (raw or Huffman-encoded), advancing `data`.
///
/// Mirrors `hpack_decode_str` in `modules/access/http/hpack.c`.
pub fn hpack_decode_str(data: &mut &[u8]) -> VlcResult<Vec<u8>> {
    let Some(&first) = data.first() else {
        return Err(VlcError::InvalidArg("empty HPACK string".to_string()));
    };

    let huffman = (first & 0x80) != 0;
    let len = hpack_decode_int(7, data)? as usize;

    if len > data.len() {
        return Err(VlcError::InvalidArg(
            "truncated HPACK string payload".to_string(),
        ));
    }
    if len > HPACK_MAX_STRING_LEN {
        return Err(VlcError::InvalidArg(format!(
            "HPACK string length {len} exceeds limit {HPACK_MAX_STRING_LEN}"
        )));
    }

    let (buf, rest) = data.split_at(len);
    *data = rest;

    if huffman {
        hpack_decode_str_huffman(buf)
    } else {
        Ok(hpack_decode_str_raw(buf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_decode_int(n: u32, buf: &[u8], expected: u32) {
        for cut in 1..buf.len() {
            let mut slice = &buf[..cut];
            assert!(hpack_decode_int(n, &mut slice).is_err());
        }
        let mut slice = buf;
        assert_eq!(hpack_decode_int(n, &mut slice).unwrap(), expected);
        assert!(slice.is_empty());
    }

    #[test]
    fn test_integers_and_errors() {
        for i in 0u8..8 {
            let data = [(i << 5) | 0x0A];
            assert_decode_int(5, &data, 10);
        }
        for i in 0u8..8 {
            let data = [(i << 5) | 0x1F, 0x9A, 0x0A];
            assert_decode_int(5, &data, 1337);
        }
        assert_decode_int(8, &[42], 42);

        // Overflow (shift >= 28)
        let mut overflow = &[0x1F, 0xFF, 0xFF, 0xFF, 0xFF, 0x00][..];
        assert!(hpack_decode_int(5, &mut overflow).is_err());

        // Invalid prefix size
        let mut buf = &[0x01][..];
        assert!(hpack_decode_int(0, &mut buf).is_err());
        assert!(hpack_decode_int(9, &mut buf).is_err());
    }

    #[test]
    fn test_single_headers_and_table_limits() {
        let cases: &[(&[u8], &str, &str)] = &[
            (
                b"@\x0acustom-key\x0dcustom-header",
                "custom-key",
                "custom-header",
            ),
            (b"\x04\x0c/sample/path", ":path", "/sample/path"),
            (b"\x10\x08password\x06secret", "password", "secret"),
            (b"\x82", ":method", "GET"),
        ];

        for &(bytes, exp_name, exp_val) in cases {
            let mut dec = hpack_decode_init(4096);
            for cut in 1..bytes.len() {
                let mut slice = &bytes[..cut];
                assert!(dec.decode_hdr(&mut slice).is_err());
            }
            let mut slice = bytes;
            let decoded = dec.decode_hdr(&mut slice).unwrap().unwrap();
            assert_eq!(decoded, (exp_name.to_string(), exp_val.to_string()));
            assert!(slice.is_empty());
            hpack_decode_destroy(dec);
        }

        // Reject index 0, out-of-range index, and table size increase beyond max_size.
        let mut dec = hpack_decode_init(64);
        assert!(dec.decode(b"\x80").is_err());
        assert!(dec.decode(b"\xfe").is_err());
        assert!(dec.decode(b"\x3f\x22").is_err()); // 65 > 64

        // Dynamic table size update to 0 evicts entries.
        let hdrs = dec.decode(b"\x40\x01a\x01b").unwrap();
        assert_eq!(hdrs, vec![("a".to_string(), "b".to_string())]);
        assert_eq!(dec.entries(), 1);
        assert_eq!(dec.size(), 34);
        assert!(dec.decode(b"\x20").unwrap().is_empty());
        assert_eq!(dec.max_size(), 0);
        assert_eq!(dec.entries(), 0);
        assert_eq!(dec.size(), 0);
    }

    #[test]
    fn test_requests_raw_and_huffman() {
        let mut dec_raw = hpack_decode_init(4096);
        assert!(dec_raw.decode(b"").unwrap().is_empty());
        assert_eq!(
            dec_raw
                .decode(b"\x82\x86\x84\x41\x0fwww.example.com")
                .unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "http".into()),
                (":path".into(), "/".into()),
                (":authority".into(), "www.example.com".into()),
            ]
        );
        assert_eq!(
            dec_raw.decode(b"\x82\x86\x84\xbe\x58\x08no-cache").unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "http".into()),
                (":path".into(), "/".into()),
                (":authority".into(), "www.example.com".into()),
                ("cache-control".into(), "no-cache".into()),
            ]
        );
        assert_eq!(
            dec_raw
                .decode(b"\x82\x87\x85\xbf\x40\x0acustom-key\x0ccustom-value")
                .unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "https".into()),
                (":path".into(), "/index.html".into()),
                (":authority".into(), "www.example.com".into()),
                ("custom-key".into(), "custom-value".into()),
            ]
        );

        let mut dec_huff = hpack_decode_init(4096);
        assert_eq!(
            dec_huff
                .decode(b"\x82\x86\x84\x41\x8c\xf1\xe3\xc2\xe5\xf2\x3a\x6b\xa0\xab\x90\xf4\xff")
                .unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "http".into()),
                (":path".into(), "/".into()),
                (":authority".into(), "www.example.com".into()),
            ]
        );
        assert_eq!(
            dec_huff
                .decode(b"\x82\x86\x84\xbe\x58\x86\xa8\xeb\x10\x64\x9c\xbf")
                .unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "http".into()),
                (":path".into(), "/".into()),
                (":authority".into(), "www.example.com".into()),
                ("cache-control".into(), "no-cache".into()),
            ]
        );
        assert_eq!(
            dec_huff
                .decode(
                    b"\x82\x87\x85\xbf\x40\x88\x25\xa8\x49\xe9\x5b\xa9\x7d\x7f\x89\x25\xa8\x49\xe9\x5b\xb8\xe8\xb4\xbf"
                )
                .unwrap(),
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "https".into()),
                (":path".into(), "/index.html".into()),
                (":authority".into(), "www.example.com".into()),
                ("custom-key".into(), "custom-value".into()),
            ]
        );
    }

    #[test]
    fn test_responses_raw_and_huffman_with_eviction() {
        let mut dec_raw = hpack_decode_init(256);
        assert_eq!(
            dec_raw
                .decode(
                    b"\x48\x03302\x58\x07private\x61\x1dMon, 21 Oct 2013 20:13:21 GMT\x6e\x17https://www.example.com"
                )
                .unwrap(),
            vec![
                (":status".into(), "302".into()),
                ("cache-control".into(), "private".into()),
                ("date".into(), "Mon, 21 Oct 2013 20:13:21 GMT".into()),
                ("location".into(), "https://www.example.com".into()),
            ]
        );
        assert_eq!(
            dec_raw.decode(b"\x48\x03307\xc1\xc0\xbf").unwrap(),
            vec![
                (":status".into(), "307".into()),
                ("cache-control".into(), "private".into()),
                ("date".into(), "Mon, 21 Oct 2013 20:13:21 GMT".into()),
                ("location".into(), "https://www.example.com".into()),
            ]
        );
        assert_eq!(
            dec_raw
                .decode(
                    b"\x88\xc1\x61\x1dMon, 21 Oct 2013 20:13:22 GMT\xc0\x5a\x04gzip\x77\x38foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1"
                )
                .unwrap(),
            vec![
                (":status".into(), "200".into()),
                ("cache-control".into(), "private".into()),
                ("date".into(), "Mon, 21 Oct 2013 20:13:22 GMT".into()),
                ("location".into(), "https://www.example.com".into()),
                ("content-encoding".into(), "gzip".into()),
                (
                    "set-cookie".into(),
                    "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1".into(),
                ),
            ]
        );

        let mut dec_huff = hpack_decode_init(256);
        assert_eq!(
            dec_huff
                .decode(
                    b"\x48\x82\x64\x02\x58\x85\xae\xc3\x77\x1a\x4b\x61\x96\xd0\x7a\xbe\x94\x10\x54\xd4\x44\xa8\x20\x05\x95\x04\x0b\x81\x66\xe0\x82\xa6\x2d\x1b\xff\x6e\x91\x9d\x29\xad\x17\x18\x63\xc7\x8f\x0b\x97\xc8\xe9\xae\x82\xae\x43\xd3"
                )
                .unwrap(),
            vec![
                (":status".into(), "302".into()),
                ("cache-control".into(), "private".into()),
                ("date".into(), "Mon, 21 Oct 2013 20:13:21 GMT".into()),
                ("location".into(), "https://www.example.com".into()),
            ]
        );
        assert_eq!(
            dec_huff.decode(b"\x48\x83\x64\x0e\xff\xc1\xc0\xbf").unwrap(),
            vec![
                (":status".into(), "307".into()),
                ("cache-control".into(), "private".into()),
                ("date".into(), "Mon, 21 Oct 2013 20:13:21 GMT".into()),
                ("location".into(), "https://www.example.com".into()),
            ]
        );
        assert_eq!(
            dec_huff
                .decode(
                    b"\x88\xc1\x61\x96\xd0\x7a\xbe\x94\x10\x54\xd4\x44\xa8\x20\x05\x95\x04\x0b\x81\x66\xe0\x84\xa6\x2d\x1b\xff\xc0\x5a\x83\x9b\xd9\xab\x77\xad\x94\xe7\x82\x1d\xd7\xf2\xe6\xc7\xb3\x35\xdf\xdf\xcd\x5b\x39\x60\xd5\xaf\x27\x08\x7f\x36\x72\xc1\xab\x27\x0f\xb5\x29\x1f\x95\x87\x31\x60\x65\xc0\x03\xed\x4e\xe5\xb1\x06\x3d\x50\x07"
                )
                .unwrap(),
            vec![
                (":status".into(), "200".into()),
                ("cache-control".into(), "private".into()),
                ("date".into(), "Mon, 21 Oct 2013 20:13:22 GMT".into()),
                ("location".into(), "https://www.example.com".into()),
                ("content-encoding".into(), "gzip".into()),
                (
                    "set-cookie".into(),
                    "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1".into(),
                ),
            ]
        );
    }

    #[test]
    fn test_bounded_decode_and_huffman_empty() {
        let mut dec = hpack_decode_init(4096);
        let (headers, total) = hpack_decode(&mut dec, b"\x82\x86\x84", 2).unwrap();
        assert_eq!(total, 3);
        assert_eq!(
            headers,
            vec![
                (":method".into(), "GET".into()),
                (":scheme".into(), "http".into()),
            ]
        );
        assert_eq!(hpack_decode_str_huffman(b"").unwrap(), Vec::<u8>::new());
    }
}
