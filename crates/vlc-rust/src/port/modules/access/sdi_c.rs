//! Pure-Rust port of `videolan/vlc` `modules/access/sdi.c` (SDI V210 video & VANC/CEA-708 helpers).
//!
//! Upstream provenance:
//! - Source: `modules/access/sdi.c` (paired with `modules/access/sdi.h`)
//! - Copyright (C) 2014 Rafaël Carré
//! - Copyright (C) 2009 Michael Niedermayer <michaelni@gmx.at>
//! - Copyright (c) 2009 Baptiste Coudurier <baptiste dot coudurier at gmail dot com>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use crate::prelude::*;

/// 10-bit SMPTE 291M Ancillary Data Flag (ADF) header words (`0x000, 0x3ff, 0x3ff`),
/// matching `{ 0x00, 0x00, 0xff, 0x03, 0xff, 0x03 }` little-endian bytes in `sdi.c`.
pub const VANC_HEADER: [u16; 3] = [0x0000, 0x03ff, 0x03ff];

/// SMPTE 291M Data Identifier (DID) for CEA-708/608 ancillary captions.
pub const VANC_DID_CEA708: u8 = 0x61;

/// SMPTE 291M Secondary Data Identifier (SDID) for CEA-708 CDP packets.
pub const VANC_SDID_CEA708: u8 = 0x01;

/// SMPTE 334-2 Caption Distribution Packet (CDP) header identifier (`0x96, 0x69`).
pub const CDP_HEADER_MAGIC: [u8; 2] = [0x96, 0x69];

/// SMPTE 334-2 `ccdata_id` section marker (`0x72`).
pub const CDP_CCDATA_ID: u8 = 0x72;

/// SMPTE 334-2 `cdp_footer_id` section marker (`0x74`).
pub const CDP_FOOTER_ID: u8 = 0x74;

/// Converts a 32-bit little-endian word stored in native byte order into host `u32`
/// (`av_le2ne32` in `modules/access/sdi.c`).
#[inline]
pub const fn av_le2ne32(val: u32) -> u32 {
    u32::from_le_bytes(val.to_ne_bytes())
}

/// Computes the odd/even bit parity of a byte (`parity` from `vlc_common.h`):
/// returns `0` if `x` has an even number of set bits, `1` if odd.
#[inline]
pub const fn vlc_parity(x: u8) -> u8 {
    (x.count_ones() & 1) as u8
}

/// Computes the v210 line stride in 32-bit words (`((width + 47) / 48) * 48 * 8 / 3 / 4`).
#[inline]
pub const fn v210_stride_words(width: usize) -> usize {
    ((width + 47) / 48) * 32
}

/// Unpacks 10-bit packed `v210` YUV 4:2:2 words from `bytes` into planar 10-bit `dst`
/// (`Y`, then `U`, then `V` planes) (`v210_convert` in `modules/access/sdi.c`).
pub fn v210_convert(
    dst: &mut [u16],
    bytes: &[u32],
    width: usize,
    height: usize,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }

    let stride = v210_stride_words(width);
    let full_blocks = width / 6;
    let rem = width - full_blocks * 6;

    let mut words_per_row = full_blocks * 4;
    let mut y_per_row = full_blocks * 6;
    let mut u_per_row = full_blocks * 3;
    let mut v_per_row = full_blocks * 3;

    if rem > 1 {
        words_per_row += 2;
        y_per_row += 2;
        u_per_row += 1;
        v_per_row += 1;
    }
    if rem > 3 {
        words_per_row += 1;
        y_per_row += 2;
        u_per_row += 1;
        v_per_row += 1;
    }

    let required_words = (height - 1)
        .checked_mul(stride)
        .and_then(|n| n.checked_add(words_per_row))
        .ok_or_else(|| VlcError::InvalidArg("v210 source dimensions overflow".to_string()))?;
    if bytes.len() < required_words {
        return Err(VlcError::InvalidArg(format!(
            "v210 input buffer too small: {} words < {} required",
            bytes.len(),
            required_words
        )));
    }

    let total_pixels = width
        .checked_mul(height)
        .ok_or_else(|| VlcError::InvalidArg("v210 output dimensions overflow".to_string()))?;
    let u_offset = total_pixels;
    let v_offset = total_pixels
        .checked_mul(3)
        .map(|n| n / 2)
        .ok_or_else(|| VlcError::InvalidArg("v210 output offset overflow".to_string()))?;
    let required_dst = v_offset
        .checked_add(v_per_row * height)
        .ok_or_else(|| VlcError::InvalidArg("v210 destination size overflow".to_string()))?;
    if dst.len() < required_dst
        || u_offset < y_per_row * height
        || (v_offset - u_offset) < u_per_row * height
    {
        return Err(VlcError::InvalidArg(format!(
            "v210 destination buffer too small: {} samples < {} required",
            dst.len(),
            required_dst
        )));
    }

    let (y_plane, uv_planes) = dst.split_at_mut(u_offset);
    let (u_plane, v_plane) = uv_planes.split_at_mut(v_offset - u_offset);

    let mut y_idx = 0usize;
    let mut u_idx = 0usize;
    let mut v_idx = 0usize;

    for h in 0..height {
        let row = &bytes[h * stride..];
        let mut src_idx = 0usize;
        let mut val: u32;
        let mut w = 0usize;

        while w + 5 < width {
            val = av_le2ne32(row[src_idx]);
            src_idx += 1;
            u_plane[u_idx] = (val & 0x3FF) as u16;
            u_idx += 1;
            y_plane[y_idx] = ((val >> 10) & 0x3FF) as u16;
            y_idx += 1;
            v_plane[v_idx] = ((val >> 20) & 0x3FF) as u16;
            v_idx += 1;

            val = av_le2ne32(row[src_idx]);
            src_idx += 1;
            y_plane[y_idx] = (val & 0x3FF) as u16;
            y_idx += 1;
            u_plane[u_idx] = ((val >> 10) & 0x3FF) as u16;
            u_idx += 1;
            y_plane[y_idx] = ((val >> 20) & 0x3FF) as u16;
            y_idx += 1;

            val = av_le2ne32(row[src_idx]);
            src_idx += 1;
            v_plane[v_idx] = (val & 0x3FF) as u16;
            v_idx += 1;
            y_plane[y_idx] = ((val >> 10) & 0x3FF) as u16;
            y_idx += 1;
            u_plane[u_idx] = ((val >> 20) & 0x3FF) as u16;
            u_idx += 1;

            val = av_le2ne32(row[src_idx]);
            src_idx += 1;
            y_plane[y_idx] = (val & 0x3FF) as u16;
            y_idx += 1;
            v_plane[v_idx] = ((val >> 10) & 0x3FF) as u16;
            v_idx += 1;
            y_plane[y_idx] = ((val >> 20) & 0x3FF) as u16;
            y_idx += 1;

            w += 6;
        }

        if w + 1 < width {
            val = av_le2ne32(row[src_idx]);
            src_idx += 1;
            u_plane[u_idx] = (val & 0x3FF) as u16;
            u_idx += 1;
            y_plane[y_idx] = ((val >> 10) & 0x3FF) as u16;
            y_idx += 1;
            v_plane[v_idx] = ((val >> 20) & 0x3FF) as u16;
            v_idx += 1;

            val = av_le2ne32(row[src_idx]);
            src_idx += 1;
            y_plane[y_idx] = (val & 0x3FF) as u16;
            y_idx += 1;

            if w + 3 < width {
                u_plane[u_idx] = ((val >> 10) & 0x3FF) as u16;
                u_idx += 1;
                y_plane[y_idx] = ((val >> 20) & 0x3FF) as u16;
                y_idx += 1;

                val = av_le2ne32(row[src_idx]);
                v_plane[v_idx] = (val & 0x3FF) as u16;
                v_idx += 1;
                y_plane[y_idx] = ((val >> 10) & 0x3FF) as u16;
                y_idx += 1;
            }
        }
    }

    Ok(())
}

/// Parses a 10-bit SDI VANC line and extracts CEA-708 closed-caption triplets from an
/// encapsulated SMPTE 334-2 CDP packet (`vanc_to_cc` in `modules/access/sdi.c`).
///
/// Returns `Ok(None)` when the line does not begin with the VANC ADF header or carries a
/// valid non-CEA-708 DID/SDID packet. Returns `Err(_)` on malformed VANC or CDP data.
pub fn vanc_to_cc(buf: &[u16]) -> VlcResult<Option<VlcFrame>> {
    let words = buf.len();
    if words < 3 {
        return Err(VlcError::InvalidArg(format!(
            "VANC line too small ({words} words)"
        )));
    }

    if buf[..3] != VANC_HEADER {
        return Ok(None);
    }

    if words < 7 {
        return Err(VlcError::InvalidArg(format!(
            "VANC line too small for packet header ({words} words)"
        )));
    }

    let len = (buf[5] & 0xff) as usize + 6 + 1;
    if len > words {
        return Err(VlcError::InvalidArg(format!(
            "Data Count ({len}) > line length ({words})"
        )));
    }

    let mut vanc_sum: u16 = 0;
    for (i, &v) in buf.iter().enumerate().take(len - 1).skip(3) {
        let np = v >> 8;
        let p = vlc_parity((v & 0xff) as u8);
        let bit8_set = (v & 0x100) != 0;
        if ((p != 0) ^ bit8_set) || (np != 1 && np != 2) {
            return Err(VlcError::InvalidArg(format!(
                "Parity incorrect for word {i}"
            )));
        }
        vanc_sum = (vanc_sum + v) & 0x1ff;
    }

    vanc_sum |= (!vanc_sum & 0x100) << 1;
    if buf[len - 1] != vanc_sum {
        return Err(VlcError::InvalidArg(format!(
            "VANC checksum incorrect: 0x{vanc_sum:04x} != 0x{:04x}",
            buf[len - 1]
        )));
    }

    let did = (buf[3] & 0xff) as u8;
    let sdid = (buf[4] & 0xff) as u8;
    if did != VANC_DID_CEA708 || sdid != VANC_SDID_CEA708 {
        return Ok(None);
    }

    let cdp: Vec<u8> = buf[6..len - 1].iter().map(|&w| (w & 0xff) as u8).collect();
    let cdp_len = cdp.len();

    if cdp_len < 3 {
        return Err(VlcError::InvalidArg(format!(
            "CDP packet too small ({cdp_len} bytes)"
        )));
    }

    if cdp[0] != CDP_HEADER_MAGIC[0] || cdp[1] != CDP_HEADER_MAGIC[1] {
        return Err(VlcError::InvalidArg(format!(
            "Invalid CDP header 0x{:02x} 0x{:02x}",
            cdp[0], cdp[1]
        )));
    }

    if cdp[2] as usize != cdp_len {
        return Err(VlcError::InvalidArg(format!(
            "CDP len {} != {cdp_len}",
            cdp[2]
        )));
    }

    let mut cdp_sum: u8 = 0;
    for &b in &cdp[..cdp_len - 1] {
        cdp_sum = cdp_sum.wrapping_add(b);
    }
    let expected_cdp_sum = if cdp_sum != 0 {
        cdp_sum.wrapping_neg()
    } else {
        0
    };
    if cdp[cdp_len - 1] != expected_cdp_sum {
        return Err(VlcError::InvalidArg(format!(
            "CDP checksum invalid 0x{expected_cdp_sum:04x} != 0x{:04x}",
            cdp[cdp_len - 1]
        )));
    }

    if cdp_len < 13 {
        return Err(VlcError::InvalidArg(format!(
            "CDP packet too small for header and footer ({cdp_len} bytes)"
        )));
    }

    let rate = cdp[3];
    if (rate & 0x0f) == 0 {
        return Err(VlcError::InvalidArg(format!(
            "CDP frame rate invalid (0x{rate:02x})"
        )));
    }
    let rate_code = rate >> 4;
    if rate_code > 8 {
        return Err(VlcError::InvalidArg(format!(
            "CDP frame rate invalid (0x{rate_code:02x})"
        )));
    }

    // ccdata_present | caption_service_active | reserved
    if (cdp[4] & 0x43) == 0 {
        return Err(VlcError::InvalidArg(format!(
            "CDP flags invalid (0x{:02x})",
            cdp[4]
        )));
    }

    let hdr = ((cdp[5] as u16) << 8) | (cdp[6] as u16);
    if cdp[7] != CDP_CCDATA_ID {
        return Err(VlcError::InvalidArg(format!(
            "Invalid ccdata_id 0x{:02x}",
            cdp[7]
        )));
    }

    let cc_count_raw = cdp[8];
    if (cc_count_raw & 0xe0) == 0 {
        return Err(VlcError::InvalidArg(format!(
            "Invalid cc_count 0x{cc_count_raw:02x}"
        )));
    }

    let cc_count = (cc_count_raw & 0x1f) as usize;
    if (cdp_len - 13) < cc_count * 3 {
        return Err(VlcError::InvalidArg(format!(
            "Invalid cc_count {} (> {})",
            cc_count * 3,
            cdp_len - 13
        )));
    }

    if cdp[cdp_len - 4] != CDP_FOOTER_ID {
        return Err(VlcError::InvalidArg(format!(
            "Invalid footer id 0x{:02x}",
            cdp[cdp_len - 4]
        )));
    }

    let ftr = ((cdp[cdp_len - 3] as u16) << 8) | (cdp[cdp_len - 2] as u16);
    if ftr != hdr {
        return Err(VlcError::InvalidArg(format!(
            "Header 0x{hdr:04x} != Footer 0x{ftr:04x}"
        )));
    }

    let cc_bytes = cdp[9..9 + cc_count * 3].to_vec();
    Ok(Some(VlcFrame::new(cc_bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_v210_triplet(a: u16, b: u16, c: u16) -> u32 {
        let le = (a as u32 & 0x3FF) | ((b as u32 & 0x3FF) << 10) | ((c as u32 & 0x3FF) << 20);
        u32::from_ne_bytes(le.to_le_bytes())
    }

    fn encode_vanc_word(byte: u8) -> u16 {
        let p = vlc_parity(byte) as u16;
        let b8 = p << 8;
        let b9 = (1 - p) << 9;
        b9 | b8 | (byte as u16)
    }

    fn build_vanc_line(did: u8, sdid: u8, udw: &[u8]) -> Vec<u16> {
        let mut line = Vec::with_capacity(7 + udw.len());
        line.extend_from_slice(&VANC_HEADER);
        line.push(encode_vanc_word(did));
        line.push(encode_vanc_word(sdid));
        line.push(encode_vanc_word(udw.len() as u8));
        for &b in udw {
            line.push(encode_vanc_word(b));
        }
        let mut sum: u16 = 0;
        for &w in &line[3..] {
            sum = (sum + w) & 0x1ff;
        }
        sum |= (!sum & 0x100) << 1;
        line.push(sum);
        line
    }

    fn build_cdp(rate: u8, flags: u8, hdr_seq: u16, ftr_seq: u16, triplets: &[[u8; 3]]) -> Vec<u8> {
        let cdp_len = 13 + triplets.len() * 3;
        let mut cdp = Vec::with_capacity(cdp_len);
        cdp.push(CDP_HEADER_MAGIC[0]);
        cdp.push(CDP_HEADER_MAGIC[1]);
        cdp.push(cdp_len as u8);
        cdp.push(rate);
        cdp.push(flags);
        cdp.push((hdr_seq >> 8) as u8);
        cdp.push((hdr_seq & 0xff) as u8);
        cdp.push(CDP_CCDATA_ID);
        cdp.push(0xe0 | (triplets.len() as u8));
        for t in triplets {
            cdp.extend_from_slice(t);
        }
        cdp.push(CDP_FOOTER_ID);
        cdp.push((ftr_seq >> 8) as u8);
        cdp.push((ftr_seq & 0xff) as u8);

        let sum = cdp.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        cdp.push(if sum != 0 { sum.wrapping_neg() } else { 0 });
        cdp
    }

    #[test]
    fn test_v210_convert_6px_and_partial_lines() {
        let width = 10usize;
        let height = 2usize;
        let stride = v210_stride_words(width);
        assert_eq!(stride, 32);

        let mut src = vec![0u32; height * stride];
        for row in 0..height {
            let base = (row * 100) as u16;
            let off = row * stride;
            // First 6 pixels (4 u32 words)
            src[off] = pack_v210_triplet(10 + base, 1 + base, 20 + base);
            src[off + 1] = pack_v210_triplet(2 + base, 11 + base, 3 + base);
            src[off + 2] = pack_v210_triplet(21 + base, 4 + base, 12 + base);
            src[off + 3] = pack_v210_triplet(5 + base, 22 + base, 6 + base);
            // Remaining 4 pixels (3 u32 words)
            src[off + 4] = pack_v210_triplet(13 + base, 7 + base, 23 + base);
            src[off + 5] = pack_v210_triplet(8 + base, 14 + base, 9 + base);
            src[off + 6] = pack_v210_triplet(24 + base, 10 + base, 0);
        }

        let mut dst = vec![0u16; width * height * 2];
        v210_convert(&mut dst, &src, width, height).unwrap();

        // Row 0 Y: 1..=10, Row 1 Y: 101..=110
        assert_eq!(&dst[0..10], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        assert_eq!(
            &dst[10..20],
            &[101, 102, 103, 104, 105, 106, 107, 108, 109, 110]
        );
        // U plane (offset 20): 5 per row
        assert_eq!(&dst[20..25], &[10, 11, 12, 13, 14]);
        assert_eq!(&dst[25..30], &[110, 111, 112, 113, 114]);
        // V plane (offset 30): 5 per row
        assert_eq!(&dst[30..35], &[20, 21, 22, 23, 24]);
        assert_eq!(&dst[35..40], &[120, 121, 122, 123, 124]);

        // Small buffer error check
        let mut tiny_dst = vec![0u16; 8];
        assert!(v210_convert(&mut tiny_dst, &src, width, height).is_err());
    }

    #[test]
    fn test_vanc_to_cc_valid_cea708() {
        let triplets = [[0xfc, 0x80, 0x80], [0xfe, 0x41, 0x42]];
        let cdp = build_cdp(0x4f, 0x43, 0x1234, 0x1234, &triplets);
        let vanc = build_vanc_line(VANC_DID_CEA708, VANC_SDID_CEA708, &cdp);

        let frame = vanc_to_cc(&vanc).unwrap().expect("expected CEA-708 frame");
        assert_eq!(frame.data, vec![0xfc, 0x80, 0x80, 0xfe, 0x41, 0x42]);
    }

    #[test]
    fn test_vanc_to_cc_non_vanc_and_non_cea708() {
        // Non-VANC header returns Ok(None)
        let non_vanc = [0x0040, 0x0200, 0x0200, 0x0161];
        assert_eq!(vanc_to_cc(&non_vanc).unwrap(), None);

        // Valid VANC packet with SDID = 0x02 (CEA-608) returns Ok(None)
        let vanc_608 = build_vanc_line(0x61, 0x02, &[0x80, 0x80]);
        assert_eq!(vanc_to_cc(&vanc_608).unwrap(), None);
    }

    #[test]
    fn test_vanc_to_cc_rejects_corrupt_packets() {
        assert!(vanc_to_cc(&[0x0000, 0x03ff]).is_err());

        let triplets = [[0xfc, 0x20, 0x20]];
        let cdp = build_cdp(0x3f, 0x43, 0x0001, 0x0001, &triplets);

        // Corrupt parity on DID word
        let mut bad_parity = build_vanc_line(VANC_DID_CEA708, VANC_SDID_CEA708, &cdp);
        bad_parity[3] ^= 0x100;
        assert!(vanc_to_cc(&bad_parity).is_err());

        // Corrupt VANC checksum
        let mut bad_vanc_sum = build_vanc_line(VANC_DID_CEA708, VANC_SDID_CEA708, &cdp);
        let last = bad_vanc_sum.len() - 1;
        bad_vanc_sum[last] ^= 0x01;
        assert!(vanc_to_cc(&bad_vanc_sum).is_err());

        // Header / footer sequence counter mismatch
        let mismatched_seq = build_cdp(0x3f, 0x43, 0x0001, 0x0002, &triplets);
        let bad_seq_vanc = build_vanc_line(VANC_DID_CEA708, VANC_SDID_CEA708, &mismatched_seq);
        assert!(vanc_to_cc(&bad_seq_vanc).is_err());

        // Short CDP (< 13 bytes)
        let short_vanc = build_vanc_line(VANC_DID_CEA708, VANC_SDID_CEA708, &[0x96, 0x69, 0x03]);
        assert!(vanc_to_cc(&short_vanc).is_err());
    }
}
