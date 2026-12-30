//! Pure-Rust port of `videolan/vlc` `modules/access/http/hpackenc.c`
//! (HPACK Header Compression for HTTP/2 encoder).
//!
//! Upstream provenance:
//! - Original file: `modules/access/http/hpackenc.c` (and `modules/access/http/hpack.h`)
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later as distributed in `videolan/vlc`.
//!
//! Currently implements the stateless HPACK literal never-indexed encoder:
//! header names are encoded as ASCII lowercase raw strings and header values
//! as raw strings without Huffman compression or dynamic/static table indexing.

use crate::prelude::*;
use std::mem;

/// Encodes an unsigned integer `value` with an `n`-bit prefix (`1 <= n <= 8`)
/// per RFC 7541 Section 5.1.
///
/// The low `n` bits of `buf[0]` (if `buf` is non-empty) are ORed with the
/// initial prefix value, preserving any upper flag/prefix bits already set in
/// `buf[0]`. Returns the total number of bytes required for the encoded
/// integer, even when `buf` is too small to hold the full output.
fn hpack_encode_int(buf: &mut [u8], mut value: u64, n: u32) -> usize {
    assert!((1..=8).contains(&n), "HPACK integer prefix width must be in 1..=8");

    let mask = (1u64 << n) - 1;
    let mut ret = 1usize;

    if value < mask {
        if !buf.is_empty() {
            buf[0] |= value as u8;
        }
        return 1;
    }

    if !buf.is_empty() {
        buf[0] |= mask as u8;
    }
    value -= mask;

    while value >= 128 {
        if ret < buf.len() {
            buf[ret] = 0x80 | ((value & 0x7F) as u8);
        }
        ret += 1;
        value >>= 7;
    }

    if ret < buf.len() {
        buf[ret] = value as u8;
    }
    ret += 1;
    ret
}

/// Encodes a raw (uncompressed, `H = 0`) HPACK string literal into `buf`.
///
/// Returns the total number of bytes required, even if `buf` is smaller.
fn hpack_encode_str_raw(buf: &mut [u8], s: &[u8]) -> usize {
    let len = s.len();

    if !buf.is_empty() {
        buf[0] = 0;
    }

    let mut ret = hpack_encode_int(buf, len as u64, 7);
    if ret < buf.len() {
        let rem = &mut buf[ret..];
        let copy_len = len.min(rem.len());
        rem[..copy_len].copy_from_slice(&s[..copy_len]);
    }
    ret += len;
    ret
}

/// Encodes a raw (`H = 0`) HPACK string literal into `buf`, converting ASCII
/// uppercase letters (`'A'..='Z'`) to lowercase (`'a'..='z'`).
///
/// Returns the total number of bytes required, even if `buf` is smaller.
fn hpack_encode_str_raw_lower(buf: &mut [u8], s: &[u8]) -> usize {
    let len = s.len();

    if !buf.is_empty() {
        buf[0] = 0;
    }

    let mut ret = hpack_encode_int(buf, len as u64, 7);
    if ret < buf.len() {
        let rem = &mut buf[ret..];
        let copy_len = len.min(rem.len());
        for (dst, &src) in rem[..copy_len].iter_mut().zip(&s[..copy_len]) {
            *dst = src.to_ascii_lowercase();
        }
    }
    ret += len;
    ret
}

/// Encodes a single HTTP/2 header field `(name, value)` as a Literal Header
/// Field Never Indexed representation (`0x10` prefix, new name, RFC 7541
/// Section 6.2.3).
///
/// `name` is ASCII-lowercased in the encoded output; `value` is written verbatim.
/// Writes at most `buf.len()` bytes and returns the total encoded byte length
/// required (pass `&mut []` to measure without writing).
pub fn hpack_encode_hdr_neverindex(mut buf: &mut [u8], name: &str, value: &str) -> usize {
    let mut ret = 1usize;

    if let Some((first, rest)) = mem::take(&mut buf).split_first_mut() {
        *first = 0x10;
        buf = rest;
    }

    let val = hpack_encode_str_raw_lower(buf, name.as_bytes());
    let rem = mem::take(&mut buf);
    if rem.len() >= val {
        buf = &mut rem[val..];
    }
    ret += val;

    let val = hpack_encode_str_raw(buf, value.as_bytes());
    ret += val;

    ret
}

/// Encodes a slice of `(name, value)` header pairs into `buf` as an HPACK
/// header block using literal never-indexed representations.
///
/// Writes at most `buf.len()` bytes and returns the total encoded byte length
/// required (pass `&mut []` to measure without writing).
pub fn hpack_encode(mut buf: &mut [u8], headers: &[(&str, &str)]) -> usize {
    let mut ret = 0usize;

    for &(name, value) in headers {
        let val = hpack_encode_hdr_neverindex(buf, name, value);
        let rem = mem::take(&mut buf);
        if rem.len() >= val {
            buf = &mut rem[val..];
        }
        ret += val;
    }

    ret
}

/// Allocates a `Vec<u8>` of the exact required size and encodes `headers` into
/// it using [`hpack_encode`].
pub fn hpack_encode_to_vec(headers: &[(&str, &str)]) -> Vec<u8> {
    let len = hpack_encode(&mut [], headers);
    let mut out = vec![0u8; len];
    let written = hpack_encode(&mut out, headers);
    debug_assert_eq!(written, len);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_int_rfc7541_examples_and_truncation() {
        // RFC 7541 C.1.1: 10 with 5-bit prefix, preserving upper 3 bits.
        let mut buf = [0xE0u8; 3];
        assert_eq!(hpack_encode_int(&mut buf, 10, 5), 1);
        assert_eq!(buf[0], 0xEA);

        // RFC 7541 C.1.2: 1337 with 5-bit prefix -> [31, 154, 10].
        let mut buf = [0u8; 3];
        assert_eq!(hpack_encode_int(&mut buf, 1337, 5), 3);
        assert_eq!(buf, [31, 154, 10]);

        // Truncated buffers report full required length without overflowing.
        assert_eq!(hpack_encode_int(&mut [], 1337, 5), 3);
        let mut short = [0u8; 2];
        assert_eq!(hpack_encode_int(&mut short, 1337, 5), 3);
        assert_eq!(short, [31, 154]);

        // RFC 7541 C.1.3: 42 with 8-bit prefix -> [42]; 255 -> [255, 0].
        let mut b1 = [0u8; 2];
        assert_eq!(hpack_encode_int(&mut b1, 42, 8), 1);
        assert_eq!(b1[0], 42);

        let mut b2 = [0u8; 2];
        assert_eq!(hpack_encode_int(&mut b2, 255, 8), 2);
        assert_eq!(b2, [255, 0]);
    }

    #[test]
    fn encode_hdr_neverindex_lowercases_name_only() {
        let mut buf = [0u8; 64];
        let n = hpack_encode_hdr_neverindex(&mut buf, "Cache-Control", "No-Cache");
        assert_eq!(n, 1 + (1 + 13) + (1 + 8));
        assert_eq!(buf[0], 0x10);
        assert_eq!(buf[1], 13);
        assert_eq!(&buf[2..15], b"cache-control");
        assert_eq!(buf[15], 8);
        assert_eq!(&buf[16..24], b"No-Cache");
    }

    #[test]
    fn encode_requests_and_partial_buffer_sizes() {
        assert_eq!(hpack_encode(&mut [], &[]), 0);

        let req_cases: &[&[(&str, &str)]] = &[
            &[
                (":method", "GET"),
                (":scheme", "http"),
                (":path", "/"),
                (":authority", "www.example.com"),
            ],
            &[
                (":method", "GET"),
                (":scheme", "http"),
                (":path", "/"),
                (":authority", "www.example.com"),
                ("Cache-Control", "no-cache"),
            ],
            &[
                (":method", "GET"),
                (":scheme", "https"),
                (":path", "/index.html"),
                (":authority", "www.example.com"),
                ("custom-key", "custom-value"),
            ],
        ];

        for headers in req_cases {
            let length = hpack_encode(&mut [], headers);
            assert!(length > 0);
            for cap in 0..=length + 8 {
                let mut buf = vec![0xAAu8; cap];
                assert_eq!(hpack_encode(&mut buf, headers), length);
                if cap > length {
                    assert!(buf[length..].iter().all(|&b| b == 0xAA));
                }
            }
            let encoded = hpack_encode_to_vec(headers);
            assert_eq!(encoded.len(), length);
        }

        assert_eq!(
            hpack_encode_to_vec(&[(":method", "GET")]),
            vec![
                0x10, 0x07, b':', b'm', b'e', b't', b'h', b'o', b'd', 0x03, b'G', b'E', b'T'
            ]
        );
    }

    #[test]
    fn encode_responses_and_multibyte_string_lengths() {
        let resp = [
            (":status", "200"),
            ("Cache-Control", "private"),
            ("Date", "Mon, 21 Oct 2013 20:13:22 GMT"),
            ("Location", "https://www.example.com"),
            ("Content-Encoding", "gzip"),
            (
                "Set-Cookie",
                "foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
            ),
        ];

        let length = hpack_encode(&mut [], &resp);
        let full = hpack_encode_to_vec(&resp);
        assert_eq!(full.len(), length);
        assert_eq!(full[0], 0x10);

        // String length >= 127 exercises multi-byte 7-bit integer encoding in string header.
        let long_val = "x".repeat(128);
        let long_hdr = [("X-Long", long_val.as_str())];
        let long_enc = hpack_encode_to_vec(&long_hdr);
        // 1 (0x10) + 1 (len 6) + 6 ("x-long") + 2 (128 in 7-bit prefix: 0x7f, 0x01) + 128
        assert_eq!(long_enc.len(), 1 + 1 + 6 + 2 + 128);
        assert_eq!(&long_enc[8..10], [0x7Fu8, 0x01].as_slice());
    }
}
