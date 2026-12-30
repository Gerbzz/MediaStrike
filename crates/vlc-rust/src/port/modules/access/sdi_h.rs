//! Pure-Rust port of `videolan/vlc` `modules/access/sdi.h` (SDI video/VANC helpers).
//!
//! Upstream provenance:
//! - Header: `modules/access/sdi.h` (declares `v210_convert` and `vanc_to_cc`)
//! - Paired implementation: `modules/access/sdi.c`
//! - Copyright (C) 2014 Rafaël Carré
//! - Copyright (C) 2009 Michael Niedermayer <michaelni@gmx.at>
//! - Copyright (c) 2009 Baptiste Coudurier <baptiste dot coudurier at gmail dot com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Horizontal pixel alignment of packed 10-bit `v210` scanlines (48 pixels).
pub const V210_ALIGN_PIXELS: usize = 48;

/// Number of 32-bit little-endian words per 48-pixel `v210` alignment block (`48 * 8 / 3 / 4 = 32`).
pub const V210_WORDS_PER_ALIGN_BLOCK: usize = 32;

/// Bitmask for a single 10-bit component sample unpacked from `v210`.
pub const V210_SAMPLE_MASK: u32 = 0x3FF;

/// SMPTE 291M 10-bit Ancillary Data Flag (ADF) header words (`0x000`, `0x3FF`, `0x3FF`).
///
/// Mirrors the little-endian byte sequence `{ 0x00, 0x00, 0xff, 0x03, 0xff, 0x03 }`
/// checked in upstream `vanc_to_cc`.
pub const VANC_HEADER_WORDS: [u16; 3] = [0x0000, 0x03FF, 0x03FF];

/// SMPTE 334M Data ID (DID) for EIA/CEA-708 closed captioning packets.
pub const VANC_DID_EIA_708: u16 = 0x61;

/// SMPTE 334M Secondary Data ID (SDID) for CEA-708 Caption Distribution Packets (CDP).
pub const VANC_SDID_CEA_708: u16 = 0x01;

/// CEA-708 Caption Distribution Packet (CDP) identifier magic bytes (`0x96, 0x69`).
pub const CDP_HEADER_MAGIC: [u16; 2] = [0x96, 0x69];

/// CDP section ID preceding closed-caption data (`ccdata_id = 0x72`).
pub const CDP_CCDATA_ID: u16 = 0x72;

/// CDP footer section ID (`0x74`).
pub const CDP_FOOTER_ID: u16 = 0x74;

/// Minimum valid CDP length in bytes (9-byte header + 4-byte footer).
pub const CDP_MIN_LEN: usize = 13;

/// Maximum valid upper-nibble CDP frame rate code defined by SMPTE 334-2.
pub const CDP_MAX_RATE_CODE: u8 = 8;

/// CDP flags mask checked by VLC (`ccdata_present | caption_service_active | reserved`).
pub const CDP_REQUIRED_FLAGS_MASK: u8 = 0x43;

/// Marker bits in the CDP `cc_count` byte (`0xE0`).
pub const CDP_CC_COUNT_MARKER_MASK: u8 = 0xE0;

/// Value mask for the 5-bit `cc_count` field (`0x1F`).
pub const CDP_CC_COUNT_VALUE_MASK: u8 = 0x1F;

/// Diagnostic sink mirroring VLC's `vlc_object_t *` error logging in `vanc_to_cc`.
pub trait SdiLogger {
    /// Records an error diagnostic message (`msg_Err`).
    fn log_err(&mut self, msg: &str);
}

impl SdiLogger for () {
    fn log_err(&mut self, _msg: &str) {}
}

impl SdiLogger for Vec<String> {
    fn log_err(&mut self, msg: &str) {
        self.push(msg.to_owned());
    }
}

/// Detailed validation and parsing errors produced by [`vanc_to_cc_checked`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VancError {
    /// VANC buffer has fewer than the minimum required words.
    LineTooSmall(usize),
    /// Data count (`DC`) implies a packet longer than the provided VANC line.
    DataCountExceedsLine { len: usize, words: usize },
    /// A 10-bit VANC word failed odd-parity / inverted-bit9 validation.
    ParityIncorrect { word_index: usize, word: u16 },
    /// The VANC packet checksum word did not match the 9-bit sum + inverted bit 9.
    ChecksumIncorrect { expected: u16, actual: u16 },
    /// The CDP header did not begin with `0x96, 0x69`.
    InvalidCdpHeader(u16, u16),
    /// The CDP length field or slice length was invalid.
    InvalidCdpLength { actual: usize, expected: usize },
    /// The 8-bit two's-complement CDP checksum failed.
    InvalidCdpChecksum { expected: u8, actual: u8 },
    /// The CDP frame rate byte had a zero lower nibble or rate code > 8.
    InvalidCdpFrameRate(u8),
    /// The CDP flags byte lacked any bit in [`CDP_REQUIRED_FLAGS_MASK`].
    InvalidCdpFlags(u8),
    /// The CDP `ccdata_id` byte was not [`CDP_CCDATA_ID`] (`0x72`).
    InvalidCcDataId(u16),
    /// The CDP `cc_count` byte lacked marker bits (`0xE0`).
    InvalidCcCount(u8),
    /// The declared `cc_count * 3` exceeded the remaining CDP payload bytes.
    CcCountExceedsPayload {
        needed_bytes: usize,
        available_bytes: usize,
    },
    /// The CDP footer ID byte was not [`CDP_FOOTER_ID`] (`0x74`).
    InvalidFooterId(u16),
    /// The CDP header and footer sequence counters did not match.
    SequenceMismatch { header: u16, footer: u16 },
}

impl fmt::Display for VancError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LineTooSmall(words) => write!(f, "VANC line too small ({words} words)"),
            Self::DataCountExceedsLine { len, words } => {
                write!(f, "Data Count ({len}) > line length ({words})")
            }
            Self::ParityIncorrect { word_index, .. } => {
                write!(f, "Parity incorrect for word {word_index}")
            }
            Self::ChecksumIncorrect { expected, actual } => {
                write!(f, "VANC checksum incorrect: 0x{expected:04x} != 0x{actual:04x}")
            }
            Self::InvalidCdpHeader(b0, b1) => {
                write!(f, "Invalid CDP header 0x{b0:02x} 0x{b1:02x}")
            }
            Self::InvalidCdpLength { actual, expected } => {
                write!(f, "CDP len {actual} != {expected}")
            }
            Self::InvalidCdpChecksum { expected, actual } => {
                write!(f, "CDP checksum invalid 0x{expected:04x} != 0x{actual:04x}")
            }
            Self::InvalidCdpFrameRate(rate) => {
                write!(f, "CDP frame rate invalid (0x{rate:02x})")
            }
            Self::InvalidCdpFlags(flags) => {
                write!(f, "CDP flags invalid (0x{flags:02x})")
            }
            Self::InvalidCcDataId(id) => {
                write!(f, "Invalid ccdata_id 0x{id:02x}")
            }
            Self::InvalidCcCount(raw) => {
                write!(f, "Invalid cc_count 0x{raw:02x}")
            }
            Self::CcCountExceedsPayload {
                needed_bytes,
                available_bytes,
            } => {
                write!(f, "Invalid cc_count {needed_bytes} (> {available_bytes})")
            }
            Self::InvalidFooterId(id) => {
                write!(f, "Invalid footer id 0x{id:02x}")
            }
            Self::SequenceMismatch { header, footer } => {
                write!(f, "Header 0x{header:04x} != Footer 0x{footer:04x}")
            }
        }
    }
}

impl std::error::Error for VancError {}

impl From<VancError> for VlcError {
    fn from(err: VancError) -> Self {
        Self::InvalidArg(err.to_string())
    }
}

/// Computes the 1-bit odd parity of an 8-bit value (`1` if odd popcount, `0` if even).
#[inline]
pub const fn vanc_parity(byte: u8) -> u8 {
    (byte.count_ones() & 1) as u8
}

/// Encodes an 8-bit payload byte into a 10-bit SMPTE 291M VANC word with parity bits
/// (`bit 8 = parity(byte)`, `bit 9 = !bit 8`).
#[inline]
pub const fn vanc_encode_word(byte: u8) -> u16 {
    let p = vanc_parity(byte) as u16;
    let inv_p = p ^ 1;
    (inv_p << 9) | (p << 8) | (byte as u16)
}

/// Computes the `v210` source line stride in 32-bit words (`((width + 47) / 48) * 32`).
#[inline]
pub const fn v210_stride_words(width: usize) -> usize {
    let blocks = (width / V210_ALIGN_PIXELS)
        + if width % V210_ALIGN_PIXELS != 0 { 1 } else { 0 };
    blocks.saturating_mul(V210_WORDS_PER_ALIGN_BLOCK)
}

/// Computes the required destination `u16` buffer length for planar 10-bit 4:2:2 (`width * height * 2`).
#[inline]
pub fn v210_dst_len(width: usize, height: usize) -> Option<usize> {
    width.checked_mul(height)?.checked_mul(2)
}

/// Converts packed 10-bit `v210` SDI video words into planar 10-bit YUV 4:2:2 (`I422_10L`).
///
/// Mirrors `void v210_convert(uint16_t *dst, const uint32_t *bytes, const int width, const int height)`
/// from `modules/access/sdi.h` / `sdi.c`.
///
/// Layout of `dst`:
/// - `Y`: `dst[0 .. width * height]`
/// - `U`: `dst[width * height .. width * height * 3 / 2]`
/// - `V`: `dst[width * height * 3 / 2 .. width * height * 2]`
pub fn v210_convert(
    dst: &mut [u16],
    bytes: &[u32],
    width: usize,
    height: usize,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }

    let y_len = width
        .checked_mul(height)
        .ok_or_else(|| VlcError::InvalidArg("v210 dimensions overflow".into()))?;
    let v_start = y_len
        .checked_mul(3)
        .map(|n| n / 2)
        .ok_or_else(|| VlcError::InvalidArg("v210 plane offset overflow".into()))?;
    let required_dst = v210_dst_len(width, height)
        .ok_or_else(|| VlcError::InvalidArg("v210 destination buffer size overflow".into()))?;
    if dst.len() < required_dst {
        return Err(VlcError::InvalidArg(format!(
            "v210 dst buffer too small: {} < {required_dst}",
            dst.len()
        )));
    }

    let stride = v210_stride_words(width);
    let required_src = stride
        .checked_mul(height)
        .ok_or_else(|| VlcError::InvalidArg("v210 source buffer size overflow".into()))?;
    if bytes.len() < required_src {
        return Err(VlcError::InvalidArg(format!(
            "v210 src buffer too small: {} < {required_src}",
            bytes.len()
        )));
    }

    let (y_plane, uv_plane) = dst.split_at_mut(y_len);
    let (u_plane, v_plane) = uv_plane.split_at_mut(v_start - y_len);

    let mut yi = 0usize;
    let mut ui = 0usize;
    let mut vi = 0usize;

    #[inline]
    fn unpack_triplet(word: u32) -> (u16, u16, u16) {
        let val = u32::from_le(word);
        (
            (val & V210_SAMPLE_MASK) as u16,
            ((val >> 10) & V210_SAMPLE_MASK) as u16,
            ((val >> 20) & V210_SAMPLE_MASK) as u16,
        )
    }

    for h in 0..height {
        let row = &bytes[h * stride..(h + 1) * stride];
        let mut s = 0usize;
        let mut w = 0usize;

        while w + 5 < width {
            let (u0, y0, v0) = unpack_triplet(row[s]);
            let (y1, u1, y2) = unpack_triplet(row[s + 1]);
            let (v1, y3, u2) = unpack_triplet(row[s + 2]);
            let (y4, v2, y5) = unpack_triplet(row[s + 3]);

            y_plane[yi] = y0;
            y_plane[yi + 1] = y1;
            y_plane[yi + 2] = y2;
            y_plane[yi + 3] = y3;
            y_plane[yi + 4] = y4;
            y_plane[yi + 5] = y5;
            yi += 6;

            u_plane[ui] = u0;
            u_plane[ui + 1] = u1;
            u_plane[ui + 2] = u2;
            ui += 3;

            v_plane[vi] = v0;
            v_plane[vi + 1] = v1;
            v_plane[vi + 2] = v2;
            vi += 3;

            s += 4;
            w += 6;
        }

        let mut tail_s1 = (0u16, 0u16, 0u16);
        if w + 1 < width {
            let (u0, y0, v0) = unpack_triplet(row[s]);
            u_plane[ui] = u0;
            ui += 1;
            y_plane[yi] = y0;
            yi += 1;
            v_plane[vi] = v0;
            vi += 1;
            s += 1;

            tail_s1 = unpack_triplet(row[s]);
            s += 1;
            y_plane[yi] = tail_s1.0;
            yi += 1;
        }

        if w + 3 < width {
            u_plane[ui] = tail_s1.1;
            ui += 1;
            y_plane[yi] = tail_s1.2;
            yi += 1;

            let (v1, y3, _) = unpack_triplet(row[s]);
            v_plane[vi] = v1;
            vi += 1;
            y_plane[yi] = y3;
            yi += 1;
        }
    }

    Ok(())
}

/// Parses a 10-bit SDI VANC line and extracts CEA-708 closed caption triplets (`VlcFrame`).
///
/// Mirrors `block_t *vanc_to_cc(vlc_object_t *, uint16_t *, size_t)` from `modules/access/sdi.h`,
/// stripping parity bits from the VANC packet header/payload in `buf[3..len - 1]` just like
/// upstream C, while enforcing full bounds and integer-underflow safety.
///
/// Returns `Ok(None)` without logging when the line does not start with the VANC ADF header or
/// carries a non-CEA-708 DID/SDID. Logs diagnostics to `logger` and returns `Err(VancError)` on
/// malformed VANC or CDP packets.
pub fn vanc_to_cc_checked(
    logger: &mut dyn SdiLogger,
    buf: &mut [u16],
) -> Result<Option<VlcFrame>, VancError> {
    let words = buf.len();
    if words < 3 {
        let err = VancError::LineTooSmall(words);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    if buf[..3] != VANC_HEADER_WORDS {
        return Ok(None);
    }

    if words < 6 {
        let err = VancError::LineTooSmall(words);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let len = usize::from(buf[5] & 0xFF) + 6 + 1;
    if len > words {
        let err = VancError::DataCountExceedsLine { len, words };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let mut vanc_sum: u16 = 0;
    for (i, slot) in buf.iter_mut().enumerate().take(len - 1).skip(3) {
        let v = *slot;
        let np = v >> 8;
        let p = vanc_parity((v & 0xFF) as u8);
        if ((p != 0) ^ ((v & 0x100) != 0)) || (np != 1 && np != 2) {
            let err = VancError::ParityIncorrect {
                word_index: i,
                word: v,
            };
            logger.log_err(&err.to_string());
            return Err(err);
        }
        vanc_sum = (vanc_sum + v) & 0x1FF;
        *slot &= 0xFF;
    }

    vanc_sum |= (!vanc_sum & 0x100) << 1;
    if buf[len - 1] != vanc_sum {
        let err = VancError::ChecksumIncorrect {
            expected: vanc_sum,
            actual: buf[len - 1],
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    if buf[3] != VANC_DID_EIA_708 || buf[4] != VANC_SDID_CEA_708 {
        return Ok(None);
    }

    let cdp = &buf[6..len - 1];
    let cdp_len = cdp.len();
    if cdp_len < 2 {
        let err = VancError::InvalidCdpLength {
            actual: cdp_len,
            expected: CDP_MIN_LEN,
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    if cdp[0] != CDP_HEADER_MAGIC[0] || cdp[1] != CDP_HEADER_MAGIC[1] {
        let err = VancError::InvalidCdpHeader(cdp[0], cdp[1]);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    if cdp_len < 3 {
        let err = VancError::InvalidCdpLength {
            actual: cdp_len,
            expected: CDP_MIN_LEN,
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    if usize::from(cdp[2]) != cdp_len {
        let err = VancError::InvalidCdpLength {
            actual: usize::from(cdp[2]),
            expected: cdp_len,
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    if cdp_len < CDP_MIN_LEN {
        let err = VancError::InvalidCdpLength {
            actual: cdp_len,
            expected: CDP_MIN_LEN,
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let mut cdp_sum: u8 = 0;
    for &word in &cdp[..cdp_len - 1] {
        cdp_sum = cdp_sum.wrapping_add(word as u8);
    }
    let expected_cdp_sum = cdp_sum.wrapping_neg();
    if cdp[cdp_len - 1] != u16::from(expected_cdp_sum) {
        let err = VancError::InvalidCdpChecksum {
            expected: expected_cdp_sum,
            actual: cdp[cdp_len - 1] as u8,
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let rate = cdp[3] as u8;
    if (rate & 0x0F) == 0 || (rate >> 4) > CDP_MAX_RATE_CODE {
        let err = VancError::InvalidCdpFrameRate(rate);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let flags = cdp[4] as u8;
    if (flags & CDP_REQUIRED_FLAGS_MASK) == 0 {
        let err = VancError::InvalidCdpFlags(flags);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let hdr = (cdp[5] << 8) | cdp[6];
    if cdp[7] != CDP_CCDATA_ID {
        let err = VancError::InvalidCcDataId(cdp[7]);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let cc_count_raw = cdp[8] as u8;
    if (cc_count_raw & CDP_CC_COUNT_MARKER_MASK) == 0 {
        let err = VancError::InvalidCcCount(cc_count_raw);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let cc_count = usize::from(cc_count_raw & CDP_CC_COUNT_VALUE_MASK);
    let available_bytes = cdp_len - CDP_MIN_LEN;
    let needed_bytes = cc_count * 3;
    if available_bytes < needed_bytes {
        let err = VancError::CcCountExceedsPayload {
            needed_bytes,
            available_bytes,
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    if cdp[cdp_len - 4] != CDP_FOOTER_ID {
        let err = VancError::InvalidFooterId(cdp[cdp_len - 4]);
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let ftr = (cdp[cdp_len - 3] << 8) | cdp[cdp_len - 2];
    if ftr != hdr {
        let err = VancError::SequenceMismatch {
            header: hdr,
            footer: ftr,
        };
        logger.log_err(&err.to_string());
        return Err(err);
    }

    let mut data = Vec::with_capacity(needed_bytes);
    for i in 0..cc_count {
        data.push(cdp[9 + 3 * i] as u8);
        data.push(cdp[9 + 3 * i + 1] as u8);
        data.push(cdp[9 + 3 * i + 2] as u8);
    }

    Ok(Some(VlcFrame::new(data)))
}

/// Convenience wrapper matching the C `vanc_to_cc(obj, buf, words)` signature,
/// returning `Option<VlcFrame>` (`None` on non-VANC/non-CEA-708 lines or logged errors).
pub fn vanc_to_cc(logger: &mut dyn SdiLogger, buf: &mut [u16]) -> Option<VlcFrame> {
    vanc_to_cc_checked(logger, buf).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_v210_word(c0: u16, c1: u16, c2: u16) -> u32 {
        let raw = u32::from(c0 & 0x3FF)
            | (u32::from(c1 & 0x3FF) << 10)
            | (u32::from(c2 & 0x3FF) << 20);
        raw.to_le()
    }

    fn build_vanc_cea708_cdp(seq: u16, cc_triplets: &[[u8; 3]]) -> Vec<u16> {
        let cdp_len = CDP_MIN_LEN + cc_triplets.len() * 3;
        let mut cdp = Vec::with_capacity(cdp_len);
        cdp.push(0x96);
        cdp.push(0x69);
        cdp.push(cdp_len as u8);
        cdp.push(0x4F); // rate code 4 (29.97fps) + lower nibble 0xF
        cdp.push(0x43); // ccdata_present | caption_service_active | reserved
        cdp.push((seq >> 8) as u8);
        cdp.push((seq & 0xFF) as u8);
        cdp.push(0x72); // ccdata_id
        cdp.push(0xE0 | (cc_triplets.len() as u8));
        for t in cc_triplets {
            cdp.extend_from_slice(t);
        }
        cdp.push(0x74); // footer id
        cdp.push((seq >> 8) as u8);
        cdp.push((seq & 0xFF) as u8);

        let sum: u8 = cdp.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        cdp.push(sum.wrapping_neg());

        let mut words = Vec::with_capacity(7 + cdp_len);
        words.extend_from_slice(&VANC_HEADER_WORDS);
        words.push(vanc_encode_word(VANC_DID_EIA_708 as u8));
        words.push(vanc_encode_word(VANC_SDID_CEA_708 as u8));
        words.push(vanc_encode_word(cdp_len as u8));
        for b in cdp {
            words.push(vanc_encode_word(b));
        }

        let mut vanc_sum: u16 = 0;
        for &w in &words[3..] {
            vanc_sum = (vanc_sum + w) & 0x1FF;
        }
        vanc_sum |= (!vanc_sum & 0x100) << 1;
        words.push(vanc_sum);
        words
    }

    #[test]
    fn v210_convert_unpacks_6_pixel_and_tail_blocks() {
        // Width = 10 exercises 1 full 6-pixel group (4 words) + 4-pixel tail (3 words).
        let width = 10;
        let height = 2;
        let stride = v210_stride_words(width);
        assert_eq!(stride, 32);

        let mut src = vec![0u32; stride * height];
        for h in 0..height {
            let base = (h as u16) * 100;
            let row = &mut src[h * stride..(h + 1) * stride];
            // 6-pixel group: (U0,Y0,V0), (Y1,U1,Y2), (V1,Y3,U2), (Y4,V2,Y5)
            row[0] = pack_v210_word(500 + base, 100 + base, 600 + base);
            row[1] = pack_v210_word(101 + base, 501 + base, 102 + base);
            row[2] = pack_v210_word(601 + base, 103 + base, 502 + base);
            row[3] = pack_v210_word(104 + base, 602 + base, 105 + base);
            // 4-pixel tail: (U3,Y6,V3), (Y7,U4,Y8), (V4,Y9,0)
            row[4] = pack_v210_word(503 + base, 106 + base, 603 + base);
            row[5] = pack_v210_word(107 + base, 504 + base, 108 + base);
            row[6] = pack_v210_word(604 + base, 109 + base, 0);
        }

        let mut dst = vec![0u16; v210_dst_len(width, height).unwrap()];
        v210_convert(&mut dst, &src, width, height).unwrap();

        let y_len = width * height;
        let v_start = y_len * 3 / 2;
        assert_eq!(
            &dst[..y_len],
            &[
                100, 101, 102, 103, 104, 105, 106, 107, 108, 109, // row 0 Y
                200, 201, 202, 203, 204, 205, 206, 207, 208, 209, // row 1 Y
            ]
        );
        assert_eq!(
            &dst[y_len..v_start],
            &[
                500, 501, 502, 503, 504, // row 0 U
                600, 601, 602, 603, 604, // row 1 U
            ]
        );
        assert_eq!(
            &dst[v_start..],
            &[
                600, 601, 602, 603, 604, // row 0 V
                700, 701, 702, 703, 704, // row 1 V
            ]
        );
    }

    #[test]
    fn v210_convert_rejects_short_buffers() {
        let mut dst = vec![0u16; 4];
        let src = vec![0u32; 32];
        let err = v210_convert(&mut dst, &src, 6, 1).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn vanc_to_cc_extracts_valid_cea708_cdp_and_logs_errors() {
        let triplets = [[0xFC, 0x80, 0x80], [0xFD, 0x41, 0x42]];
        let mut vanc = build_vanc_cea708_cdp(0x1234, &triplets);
        let mut logs = Vec::new();

        let frame = vanc_to_cc(&mut logs, &mut vanc).expect("expected valid CC frame");
        assert!(logs.is_empty());
        assert_eq!(frame.data, vec![0xFC, 0x80, 0x80, 0xFD, 0x41, 0x42]);

        // Corrupt parity on word 4 -> returns None via vanc_to_cc and records diagnostic.
        let mut bad_parity = build_vanc_cea708_cdp(0x0001, &triplets);
        bad_parity[4] ^= 0x100;
        let err = vanc_to_cc_checked(&mut logs, &mut bad_parity).unwrap_err();
        assert!(matches!(err, VancError::ParityIncorrect { word_index: 4, .. }));
        assert_eq!(logs.len(), 1);
    }

    #[test]
    fn vanc_to_cc_ignores_non_vanc_and_non_cea708_silently() {
        let mut logs = Vec::new();
        let mut non_vanc = [0x0001u16, 0x03FF, 0x03FF, 0x0161];
        assert_eq!(vanc_to_cc_checked(&mut logs, &mut non_vanc), Ok(None));
        assert!(logs.is_empty());

        // Valid VANC packet with DID != 0x61 (e.g. audio / timecode)
        let mut other_vanc = vec![
            VANC_HEADER_WORDS[0],
            VANC_HEADER_WORDS[1],
            VANC_HEADER_WORDS[2],
            vanc_encode_word(0x60),
            vanc_encode_word(0x60),
            vanc_encode_word(0x01),
            vanc_encode_word(0xAA),
        ];
        let mut sum: u16 = 0;
        for &w in &other_vanc[3..] {
            sum = (sum + w) & 0x1FF;
        }
        sum |= (!sum & 0x100) << 1;
        other_vanc.push(sum);

        assert_eq!(vanc_to_cc_checked(&mut logs, &mut other_vanc), Ok(None));
        assert!(logs.is_empty());
    }
}
