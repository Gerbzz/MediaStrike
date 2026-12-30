//! Pure-Rust port of `videolan/vlc` [`modules/demux/xiph.h`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/demux/xiph.h).
//!
//! Xiph codec extradata header packing, splitting, counting, and libavcodec
//! extradata detection helpers (Vorbis, Theora, etc.).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/xiph.h` (Laurent Aimar, 2010)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Maximum number of Xiph header packets supported in packed extradata.
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Vorbis four-character codec code (`VLC_FOURCC('v','o','r','b')`).
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");

/// Theora four-character codec code (`VLC_FOURCC('t','h','e','o')`).
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");

/// Returns `true` if `extra` uses the temporary FFmpeg/libavcodec big-endian
/// 16-bit size-prefixed Xiph extradata layout for `codec`.
pub fn xiph_is_lavc_format(extra: &[u8], codec: VlcFourcc) -> bool {
    if extra.len() < 6 {
        return false;
    }
    let first_size = u16::from_be_bytes([extra[0], extra[1]]);
    match codec {
        VLC_CODEC_VORBIS => first_size == 30,
        VLC_CODEC_THEORA => first_size == 42,
        _ => false,
    }
}

/// Counts the number of Xiph header packets in libavcodec-formatted `extra`.
///
/// Libavcodec Xiph extradata always contains 3 consecutive packets, each
/// prefixed with a 16-bit big-endian byte length. Returns `3` if valid, or `0`
/// if truncated or malformed.
pub fn xiph_count_lavc_headers(extra: &[u8]) -> usize {
    let mut offset = 0usize;
    for _ in 0..3 {
        if extra.len().saturating_sub(offset) < 2 {
            return 0;
        }
        let size = u16::from_be_bytes([extra[offset], extra[offset + 1]]) as usize;
        let next = match offset.checked_add(2).and_then(|v| v.checked_add(size)) {
            Some(n) if n <= extra.len() => n,
            _ => return 0,
        };
        offset = next;
    }
    3
}

/// Counts the number of Xiph header packets in standard Xiph-laced `extra`.
///
/// The first byte stores `packet_count - 1`. Returns `0` if `extra` is empty
/// or shorter than `1 + extra[0]`.
pub fn xiph_count_headers(extra: &[u8]) -> usize {
    let Some(&first) = extra.first() else {
        return 0;
    };
    let count_minus_one = first as usize;
    if 1 + count_minus_one > extra.len() {
        return 0;
    }
    count_minus_one + 1
}

/// Counts Xiph header packets in `extra`, auto-detecting libavcodec format vs.
/// standard Xiph lacing based on `codec`.
pub fn xiph_count_unknown_headers(extra: &[u8], codec: VlcFourcc) -> usize {
    if xiph_is_lavc_format(extra, codec) {
        xiph_count_lavc_headers(extra)
    } else {
        xiph_count_headers(extra)
    }
}

/// Splits libavcodec-formatted Xiph extradata into its 3 payload slices.
pub fn xiph_split_lavc_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.len() < 2 {
        return Err(VlcError::Generic(
            "extra data too short for lavc Xiph headers".into(),
        ));
    }

    let count = xiph_count_lavc_headers(extra);
    if count == 0 {
        return Err(VlcError::Generic("invalid lavc Xiph headers".into()));
    }

    let mut packets = Vec::with_capacity(count);
    let mut offset = 0usize;
    for _ in 0..count {
        if extra.len().saturating_sub(offset) < 2 {
            return Err(VlcError::Generic(
                "truncated lavc Xiph header size".into(),
            ));
        }
        let size = u16::from_be_bytes([extra[offset], extra[offset + 1]]) as usize;
        let start = offset + 2;
        let end = start
            .checked_add(size)
            .ok_or_else(|| VlcError::Generic("lavc Xiph header size overflow".into()))?;
        if end > extra.len() {
            return Err(VlcError::Generic(
                "truncated lavc Xiph header payload".into(),
            ));
        }
        packets.push(&extra[start..end]);
        offset = end;
    }

    Ok(packets)
}

/// Splits standard Xiph-laced extradata into its component packet slices.
///
/// Format:
/// - 1 byte: `N - 1`
/// - `N - 1` variable-length Xiph-laced sizes (sum of bytes ending at `< 255`)
/// - `N - 1` payloads of those sizes
/// - `N`th payload occupying the remaining bytes of `extra`
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty Xiph extradata".into()));
    }

    let count = xiph_count_headers(extra);
    if count == 0 {
        return Err(VlcError::Generic("invalid Xiph header count".into()));
    }

    let mut offset = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_payload_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut pkt_size = 0usize;
        loop {
            let Some(&byte) = extra.get(offset) else {
                return Err(VlcError::Generic(
                    "truncated Xiph header size lacing".into(),
                ));
            };
            offset += 1;
            pkt_size = pkt_size
                .checked_add(byte as usize)
                .ok_or_else(|| VlcError::Generic("Xiph header size overflow".into()))?;
            if byte != 255 {
                break;
            }
        }
        total_payload_minus_last = total_payload_minus_last
            .checked_add(pkt_size)
            .ok_or_else(|| VlcError::Generic("Xiph total header size overflow".into()))?;
        sizes.push(pkt_size);
    }

    let required_end = offset
        .checked_add(total_payload_minus_last)
        .ok_or_else(|| VlcError::Generic("Xiph extradata end overflow".into()))?;
    if required_end > extra.len() {
        return Err(VlcError::Generic(
            "Xiph extradata truncated before payload end".into(),
        ));
    }

    let mut packets = Vec::with_capacity(count);
    for size in sizes {
        let end = offset + size;
        packets.push(&extra[offset..end]);
        offset = end;
    }
    packets.push(&extra[offset..]);

    Ok(packets)
}

/// Packs `packets` (`1..=XIPH_MAX_HEADER_COUNT`) into standard Xiph-laced
/// extradata bytes.
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let packet_count = packets.len();
    if packet_count == 0 || packet_count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic(format!(
            "invalid Xiph header count: {packet_count}"
        )));
    }

    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (i, pkt) in packets.iter().enumerate() {
        payload_size = payload_size
            .checked_add(pkt.len())
            .ok_or(VlcError::NoMem)?;
        if i < packet_count - 1 {
            header_size = header_size
                .checked_add(1 + pkt.len() / 255)
                .ok_or(VlcError::NoMem)?;
        }
    }

    let total_size = header_size
        .checked_add(payload_size)
        .ok_or(VlcError::NoMem)?;
    let mut out = Vec::with_capacity(total_size);

    out.push((packet_count - 1) as u8);
    for pkt in &packets[..packet_count - 1] {
        let mut t = pkt.len();
        loop {
            if t >= 255 {
                out.push(255);
                t -= 255;
            } else {
                out.push(t as u8);
                break;
            }
        }
    }

    for pkt in packets {
        out.extend_from_slice(pkt);
    }

    debug_assert_eq!(out.len(), total_size);
    Ok(out)
}

/// Appends `data` as a new Xiph header packet to existing Xiph-laced `extra`.
///
/// If `extra` is empty, creates a 1-packet Xiph header block containing `data`.
pub fn xiph_append_headers(extra: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let packed = {
        let mut packets: Vec<&[u8]> = if !extra.is_empty() {
            xiph_split_headers(extra)?
        } else {
            Vec::new()
        };

        if packets.len() >= XIPH_MAX_HEADER_COUNT {
            return Err(VlcError::Generic(format!(
                "cannot append Xiph header beyond max count {XIPH_MAX_HEADER_COUNT}"
            )));
        }

        packets.push(data);
        xiph_pack_headers(&packets)?
    };

    *extra = packed;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_lavc_extra(p0: &[u8], p1: &[u8], p2: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        for p in [p0, p1, p2] {
            out.extend_from_slice(&(p.len() as u16).to_be_bytes());
            out.extend_from_slice(p);
        }
        out
    }

    #[test]
    fn lavc_format_detection_count_and_split() {
        let p0_vorbis = vec![0xAA; 30];
        let p1 = b"vorbis-comments".as_slice();
        let p2 = b"codebooks".as_slice();
        let vorbis_lavc = build_lavc_extra(&p0_vorbis, p1, p2);

        assert!(xiph_is_lavc_format(&vorbis_lavc, VLC_CODEC_VORBIS));
        assert!(!xiph_is_lavc_format(&vorbis_lavc, VLC_CODEC_THEORA));
        assert_eq!(xiph_count_lavc_headers(&vorbis_lavc), 3);
        assert_eq!(
            xiph_count_unknown_headers(&vorbis_lavc, VLC_CODEC_VORBIS),
            3
        );

        let split = xiph_split_lavc_headers(&vorbis_lavc).expect("valid lavc headers");
        assert_eq!(split, vec![p0_vorbis.as_slice(), p1, p2]);

        let p0_theora = vec![0xBB; 42];
        let theora_lavc = build_lavc_extra(&p0_theora, p1, p2);
        assert!(xiph_is_lavc_format(&theora_lavc, VLC_CODEC_THEORA));
        assert!(!xiph_is_lavc_format(&theora_lavc, VLC_CODEC_VORBIS));
        let split_theora = xiph_split_lavc_headers(&theora_lavc).expect("valid theora lavc");
        assert_eq!(split_theora[0], p0_theora.as_slice());

        // Truncated lavc header must fail cleanly.
        let truncated = &vorbis_lavc[..vorbis_lavc.len() - 1];
        assert_eq!(xiph_count_lavc_headers(truncated), 0);
        assert!(xiph_split_lavc_headers(truncated).is_err());
    }

    #[test]
    fn pack_and_split_roundtrip_and_lacing_boundaries() {
        // Test exact 255-byte and 510-byte lacing boundaries plus empty and trailing packet.
        let p0 = vec![1u8; 255];
        let p1 = vec![2u8; 510];
        let p2: Vec<u8> = Vec::new();
        let p3 = vec![3u8; 7];
        let inputs = [p0.as_slice(), p1.as_slice(), p2.as_slice(), p3.as_slice()];

        let packed = xiph_pack_headers(&inputs).expect("pack succeeds");
        // Header bytes: count-1 (3), 255->[255,0], 510->[255,255,0], 0->[0] => 7 header bytes
        assert_eq!(&packed[..7], &[3, 255, 0, 255, 255, 0, 0]);
        assert_eq!(xiph_count_headers(&packed), 4);
        assert_eq!(
            xiph_count_unknown_headers(&packed, VLC_CODEC_VORBIS),
            4
        );

        let unpacked = xiph_split_headers(&packed).expect("split succeeds");
        assert_eq!(unpacked, inputs);

        // Single-packet pack/split.
        let single = xiph_pack_headers(&[b"solo"]).expect("single pack");
        assert_eq!(single, vec![0, b's', b'o', b'l', b'o']);
        assert_eq!(xiph_split_headers(&single).unwrap(), vec![b"solo".as_slice()]);
    }

    #[test]
    fn append_headers_incremental_and_max_limit() {
        let mut extra = Vec::new();
        xiph_append_headers(&mut extra, b"ident").expect("append 1");
        xiph_append_headers(&mut extra, b"comment").expect("append 2");
        xiph_append_headers(&mut extra, b"setup").expect("append 3");

        let split = xiph_split_headers(&extra).expect("split appended");
        assert_eq!(
            split,
            vec![b"ident".as_slice(), b"comment".as_slice(), b"setup".as_slice()]
        );

        // Pack exactly XIPH_MAX_HEADER_COUNT (256) headers, then verify appending a 257th fails.
        let ones = [0x42u8; 1];
        let max_packets = vec![ones.as_slice(); XIPH_MAX_HEADER_COUNT];
        let mut maxed = xiph_pack_headers(&max_packets).expect("256 headers allowed");
        assert_eq!(xiph_count_headers(&maxed), XIPH_MAX_HEADER_COUNT);
        assert_eq!(xiph_split_headers(&maxed).unwrap().len(), XIPH_MAX_HEADER_COUNT);
        assert!(xiph_append_headers(&mut maxed, b"overflow").is_err());
    }

    #[test]
    fn rejects_invalid_inputs() {
        assert_eq!(xiph_count_headers(&[]), 0);
        assert!(xiph_split_headers(&[]).is_err());
        assert!(xiph_pack_headers(&[]).is_err());

        let too_many_slice = vec![b"x".as_slice(); XIPH_MAX_HEADER_COUNT + 1];
        assert!(xiph_pack_headers(&too_many_slice).is_err());

        // Count says 2 packets (byte 0 == 1), but lacing byte is 255 with no terminator.
        assert!(xiph_split_headers(&[1, 255]).is_err());

        // Count says 2 packets, first size is 10, but buffer only has 3 payload bytes.
        assert!(xiph_split_headers(&[1, 10, 0xaa, 0xbb, 0xcc]).is_err());

        // Count says 3 packets (byte 0 == 2), total len < 1 + 2.
        assert_eq!(xiph_count_headers(&[2, 0]), 0);
        assert!(xiph_split_headers(&[2, 0]).is_err());
    }
}
