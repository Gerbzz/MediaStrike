//! Pure-Rust port of `videolan/vlc` `modules/demux/xiph_test.c`.
//!
//! Upstream provenance:
//! - File: `modules/demux/xiph_test.c` (and the `modules/demux/xiph.h` helpers it tests)
//! - Copyright (C) 2019 VideoLabs, VideoLAN and VLC Authors
//! - Copyright (C) 2010 Laurent Aimar (`xiph.h`)
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Maximum number of Xiph header packets supported in extradata (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Vorbis codec FourCC (`VLC_CODEC_VORBIS`).
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");

/// Theora codec FourCC (`VLC_CODEC_THEORA`).
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");

/// Unset/null codec FourCC (`0`).
pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);

/// Upstream test vector `xiph0`.
pub const XIPH0: &[u8] = &[0x00, 0x01, 0x02, 0x03, 0x04, 0x05];

/// Upstream test vector `xiph1`.
pub const XIPH1: &[u8] = &[
    0x02, 0x05, 0x01, 0x01, 0x02, 0x03, 0x04, 0x05, 0x01, 0x0A, 0x0B,
];

/// Upstream test vector `xiphlavc0` (37 bytes).
pub const XIPHLAVC0: &[u8] = &[
    0x00, 30, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x01, 0x02, 0x03, 0x04,
    0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A,
    0x00, 0x01, 0x01, 0x00, 0x00,
];

/// Checks whether extradata uses FFmpeg/libavcodec big-endian length-prefixed Xiph framing
/// (`xiph_IsLavcFormat`).
pub fn xiph_is_lavc_format(extra: &[u8], codec: VlcFourcc) -> bool {
    if extra.len() < 6 {
        return false;
    }
    let size = u16::from_be_bytes([extra[0], extra[1]]);
    if codec == VLC_CODEC_VORBIS {
        size == 30
    } else if codec == VLC_CODEC_THEORA {
        size == 42
    } else {
        false
    }
}

/// Counts Xiph headers in lavc format; returns `3` when valid or `0` on error
/// (`xiph_CountLavcHeaders`).
pub fn xiph_count_lavc_headers(extra: &[u8]) -> usize {
    let mut offset = 0usize;
    for _ in 0..3 {
        if extra.len().saturating_sub(offset) < 2 {
            return 0;
        }
        let size = u16::from_be_bytes([extra[offset], extra[offset + 1]]) as usize;
        if offset + 2 + size > extra.len() {
            return 0;
        }
        offset += 2 + size;
    }
    3
}

/// Counts standard Xiph headers in extradata; returns `0` on error (`xiph_CountHeaders`).
pub fn xiph_count_headers(extra: &[u8]) -> usize {
    let Some(&first) = extra.first() else {
        return 0;
    };
    let count_minus_1 = first as usize;
    if 1 + count_minus_1 > extra.len() {
        return 0;
    }
    count_minus_1 + 1
}

/// Counts Xiph headers for either lavc or standard Xiph extradata (`xiph_CountUnknownHeaders`).
pub fn xiph_count_unknown_headers(extra: &[u8], codec: VlcFourcc) -> usize {
    if xiph_is_lavc_format(extra, codec) {
        xiph_count_lavc_headers(extra)
    } else {
        xiph_count_headers(extra)
    }
}

/// Splits FFmpeg/libavcodec Xiph extradata into 3 header packet slices (`xiph_SplitLavcHeaders`).
pub fn xiph_split_lavc_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.len() < 2 {
        return Err(VlcError::Generic("lavc extra data too short".into()));
    }
    let count = xiph_count_lavc_headers(extra);
    if count == 0 {
        return Err(VlcError::Generic("invalid lavc xiph header count".into()));
    }
    let mut packets = Vec::with_capacity(count);
    let mut offset = 0usize;
    for _ in 0..count {
        if extra.len().saturating_sub(offset) < 2 {
            return Err(VlcError::Generic("lavc header truncated".into()));
        }
        let size = u16::from_be_bytes([extra[offset], extra[offset + 1]]) as usize;
        if offset + 2 + size > extra.len() {
            return Err(VlcError::Generic("lavc packet out of bounds".into()));
        }
        packets.push(&extra[offset + 2..offset + 2 + size]);
        offset += 2 + size;
    }
    Ok(packets)
}

/// Splits standard Xiph-laced extradata into individual header packet slices (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty xiph extra data".into()));
    }
    let count = xiph_count_headers(extra);
    if count == 0 {
        return Err(VlcError::Generic("invalid xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count - 1);
    let mut total_payload_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut pkt_size = 0usize;
        loop {
            let Some(&b) = extra.get(pos) else {
                return Err(VlcError::Generic("truncated xiph lacing size".into()));
            };
            pos += 1;
            pkt_size = pkt_size
                .checked_add(b as usize)
                .ok_or_else(|| VlcError::Generic("xiph packet size overflow".into()))?;
            if b != 255 {
                break;
            }
        }
        total_payload_minus_last = total_payload_minus_last
            .checked_add(pkt_size)
            .ok_or_else(|| VlcError::Generic("xiph total payload overflow".into()))?;
        sizes.push(pkt_size);
    }

    let end_minus_last = pos
        .checked_add(total_payload_minus_last)
        .ok_or_else(|| VlcError::Generic("xiph payload offset overflow".into()))?;
    if end_minus_last > extra.len() {
        return Err(VlcError::Generic("xiph payload exceeds extra data".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for pkt_size in sizes {
        packets.push(&extra[pos..pos + pkt_size]);
        pos += pkt_size;
    }
    packets.push(&extra[pos..]);
    Ok(packets)
}

/// Packs 1..=`XIPH_MAX_HEADER_COUNT` header packets into standard Xiph extradata (`xiph_PackHeaders`).
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let packet_count = packets.len();
    if packet_count == 0 || packet_count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid xiph packet count".into()));
    }

    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (i, pkt) in packets.iter().enumerate() {
        payload_size = payload_size.checked_add(pkt.len()).ok_or(VlcError::NoMem)?;
        if i < packet_count - 1 {
            header_size = header_size
                .checked_add(1 + pkt.len() / 255)
                .ok_or(VlcError::NoMem)?;
        }
    }

    let total_size = header_size.checked_add(payload_size).ok_or(VlcError::NoMem)?;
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
        if !pkt.is_empty() {
            out.extend_from_slice(pkt);
        }
    }

    debug_assert_eq!(out.len(), total_size);
    Ok(out)
}

/// Appends one header packet to existing Xiph extradata (`xiph_AppendHeaders`).
pub fn xiph_append_headers(extra: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let mut owned_packets: Vec<Vec<u8>> = if !extra.is_empty() {
        xiph_split_headers(extra)?
            .into_iter()
            .map(|s| s.to_vec())
            .collect()
    } else {
        Vec::new()
    };

    if owned_packets.len() >= XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("too many xiph headers".into()));
    }

    owned_packets.push(data.to_vec());
    let refs: Vec<&[u8]> = owned_packets.iter().map(|v| v.as_slice()).collect();
    *extra = xiph_pack_headers(&refs)?;
    Ok(())
}

/// Expectation parameters mirroring upstream `struct params_s`.
#[derive(Debug, Clone)]
pub struct XiphTestParams<'a> {
    pub packets: Vec<&'a [u8]>,
    pub packets_count: usize,
    pub lavc: bool,
    pub codec: VlcFourcc,
    pub append: Vec<u8>,
}

impl Default for XiphTestParams<'_> {
    fn default() -> Self {
        Self {
            packets: Vec::new(),
            packets_count: 0,
            lavc: false,
            codec: VLC_CODEC_NONE,
            append: Vec::new(),
        }
    }
}

/// Verifies `xiph_is_lavc_format` against `source.lavc` (`test_xiph_IsLavcFormat`).
pub fn test_xiph_is_lavc_format(
    run: &str,
    extra: &[u8],
    source: &XiphTestParams<'_>,
) -> VlcResult<()> {
    let actual = xiph_is_lavc_format(extra, source.codec);
    if actual != source.lavc {
        return Err(VlcError::Generic(format!(
            "{run}: xiph_is_lavc_format expected {}, got {actual}",
            source.lavc
        )));
    }
    Ok(())
}

/// Verifies `xiph_count_headers` against `source.packets_count` (`test_xiph_CountHeaders`).
pub fn test_xiph_count_headers(
    run: &str,
    extra: &[u8],
    source: &XiphTestParams<'_>,
) -> VlcResult<()> {
    let actual = xiph_count_headers(extra);
    if actual != source.packets_count {
        return Err(VlcError::Generic(format!(
            "{run}: xiph_count_headers expected {}, got {actual}",
            source.packets_count
        )));
    }
    Ok(())
}

/// Verifies `xiph_count_lavc_headers` against `source.packets_count` (`test_xiph_CountLavcHeaders`).
pub fn test_xiph_count_lavc_headers(
    run: &str,
    extra: &[u8],
    source: &XiphTestParams<'_>,
) -> VlcResult<()> {
    let actual = xiph_count_lavc_headers(extra);
    if actual != source.packets_count {
        return Err(VlcError::Generic(format!(
            "{run}: xiph_count_lavc_headers expected {}, got {actual}",
            source.packets_count
        )));
    }
    Ok(())
}

/// Compares split packet slices (pointer identity and byte length) against `source` (`SplitCompare`).
pub fn split_compare(run: &str, packets: &[&[u8]], source: &XiphTestParams<'_>) -> VlcResult<()> {
    if source.packets_count != packets.len() || source.packets.len() < packets.len() {
        return Err(VlcError::Generic(format!(
            "{run}: packet count mismatch (expected {}, got {})",
            source.packets_count,
            packets.len()
        )));
    }
    for (i, (&expected, &actual)) in source.packets.iter().zip(packets.iter()).enumerate() {
        if !std::ptr::eq(expected.as_ptr(), actual.as_ptr()) || expected.len() != actual.len() {
            return Err(VlcError::Generic(format!(
                "{run}: packet[{i}] mismatch (expected len {}, got len {})",
                expected.len(),
                actual.len()
            )));
        }
    }
    Ok(())
}

/// Tests `xiph_split_headers` and compares output slices (`test_xiph_SplitHeaders`).
pub fn test_xiph_split_headers(
    run: &str,
    extra: &[u8],
    source: &XiphTestParams<'_>,
) -> VlcResult<()> {
    let packets = xiph_split_headers(extra)?;
    split_compare(run, &packets, source)
}

/// Tests `xiph_split_lavc_headers` and compares output slices (`test_xiph_SplitLavcHeaders`).
pub fn test_xiph_split_lavc_headers(
    run: &str,
    extra: &[u8],
    source: &XiphTestParams<'_>,
) -> VlcResult<()> {
    let packets = xiph_split_lavc_headers(extra)?;
    split_compare(run, &packets, source)
}

/// Tests `xiph_pack_headers` against expected packed bytes (`test_xiph_PackHeaders`).
pub fn test_xiph_pack_headers(
    run: &str,
    extra: &[u8],
    source: &XiphTestParams<'_>,
) -> VlcResult<()> {
    let result = xiph_pack_headers(&source.packets)?;
    if result.as_slice() != extra {
        return Err(VlcError::Generic(format!(
            "{run}: packed bytes mismatch (expected len {}, got len {})",
            extra.len(),
            result.len()
        )));
    }
    Ok(())
}

/// Tests `xiph_append_headers` by appending `source.packets[0]` to `source.append` (`test_xiph_AppendHeaders`).
pub fn test_xiph_append_headers(
    run: &str,
    extra: &[u8],
    source: &mut XiphTestParams<'_>,
) -> VlcResult<()> {
    let pkt = source
        .packets
        .first()
        .copied()
        .ok_or_else(|| VlcError::InvalidArg(format!("{run}: missing packet to append")))?;
    xiph_append_headers(&mut source.append, pkt)?;
    if source.append.as_slice() != extra {
        return Err(VlcError::Generic(format!(
            "{run}: appended bytes mismatch (expected len {}, got len {})",
            extra.len(),
            source.append.len()
        )));
    }
    Ok(())
}

fn expect_result(label: &str, res: VlcResult<()>, should_pass: bool) -> VlcResult<()> {
    match (res, should_pass) {
        (Ok(()), true) | (Err(_), false) => Ok(()),
        (Ok(()), false) => Err(VlcError::Generic(format!(
            "{label}: expected failure, but succeeded"
        ))),
        (Err(err), true) => Err(VlcError::Generic(format!(
            "{label}: expected pass, failed with: {err}"
        ))),
    }
}

/// Executes the complete upstream `xiph_test.c` `main()` test sequence.
pub fn run_xiph_test_suite() -> VlcResult<()> {
    let mut params = XiphTestParams {
        lavc: false,
        codec: VLC_CODEC_VORBIS,
        ..Default::default()
    };

    /* check if we can detect lavc format */
    expect_result("IsLavcFormat 0", test_xiph_is_lavc_format("0", &XIPH0[..0], &params), true)?;
    expect_result("IsLavcFormat 1", test_xiph_is_lavc_format("1", &XIPH0[..1], &params), true)?;
    expect_result("IsLavcFormat 2", test_xiph_is_lavc_format("2", &XIPH0[..2], &params), true)?;
    expect_result("IsLavcFormat 3", test_xiph_is_lavc_format("3", &XIPH0[..6], &params), true)?;
    expect_result("IsLavcFormat lavc0", test_xiph_is_lavc_format("lavc0", &XIPH0[..0], &params), true)?;
    expect_result("IsLavcFormat lavc1", test_xiph_is_lavc_format("lavc1", &XIPH0[..1], &params), true)?;
    expect_result("IsLavcFormat lavc2", test_xiph_is_lavc_format("lavc2", &XIPH0[..6], &params), true)?;
    expect_result("IsLavcFormat lavc3", test_xiph_is_lavc_format("lavc3", &XIPHLAVC0[..0], &params), true)?;
    expect_result("IsLavcFormat lavc4", test_xiph_is_lavc_format("lavc4", &XIPHLAVC0[..1], &params), true)?;
    params.lavc = true;
    expect_result("IsLavcFormat lavc5", test_xiph_is_lavc_format("lavc5", &XIPHLAVC0[..37], &params), true)?;
    params.codec = VLC_CODEC_NONE;
    params.lavc = false;
    expect_result("IsLavcFormat lavc6", test_xiph_is_lavc_format("lavc6", &XIPHLAVC0[..37], &params), true)?;

    /* check count and return 0 on error */
    params.packets_count = 0;
    expect_result("CountHeaders 0", test_xiph_count_headers("0", &XIPH0[..0], &params), true)?;
    params.packets_count = 1;
    expect_result("CountHeaders 1", test_xiph_count_headers("1", &XIPH0[..1], &params), true)?;
    params.packets_count = 3;
    expect_result("CountHeaders 2", test_xiph_count_headers("2", &XIPH1[..11], &params), true)?;

    /* check lavc only valid with count == 3 */
    params.packets_count = 3;
    params.codec = VLC_CODEC_VORBIS;
    expect_result("CountLavcHeaders lavc0", test_xiph_count_lavc_headers("lavc0", &XIPHLAVC0[..37], &params), true)?;
    params.packets_count = 0;
    expect_result("CountLavcHeaders lavc1", test_xiph_count_lavc_headers("lavc1", &XIPHLAVC0[..35], &params), true)?;
    expect_result("CountLavcHeaders lavc2", test_xiph_count_lavc_headers("lavc2", &XIPHLAVC0[..0], &params), true)?;

    /* check split on single/trail packet (no index) */
    params.packets = vec![&XIPH0[1..6]];
    params.packets_count = 1;
    expect_result("SplitHeaders 0", test_xiph_split_headers("0", &XIPH0[..6], &params), true)?;
    params.packets = vec![&XIPH0[1..1]];
    expect_result("SplitHeaders 1", test_xiph_split_headers("1", &XIPH0[..1], &params), true)?;

    /* check split */
    params.packets_count = 3;
    params.packets = vec![&XIPH1[3..8], &XIPH1[8..9], &XIPH1[9..11]];
    expect_result("SplitHeaders 2", test_xiph_split_headers("2", &XIPH1[..11], &params), true)?;
    expect_result("SplitHeaders 3", test_xiph_split_headers("3", &XIPH1[..7], &params), false)?;

    /* check variable length decoding */
    let mut xiph2 = [0xFFu8; 265];
    expect_result("SplitHeaders 4", test_xiph_split_headers("4", &xiph2, &params), false)?;
    xiph2[0] = 1;
    expect_result("SplitHeaders 5", test_xiph_split_headers("5", &xiph2, &params), false)?;
    xiph2[2] = 1;
    {
        let mut varlen_params = XiphTestParams {
            packets_count: 2,
            packets: vec![&xiph2[3..259], &xiph2[259..265]],
            ..Default::default()
        };
        expect_result("SplitHeaders 6", test_xiph_split_headers("6", &xiph2, &varlen_params), true)?;

        /* check lavc split */
        params.packets_count = 3;
        params.packets = vec![&XIPHLAVC0[2..32], &XIPHLAVC0[34..35], &XIPHLAVC0[37..37]];
        expect_result("SplitLavcHeaders lavc0", test_xiph_split_lavc_headers("lavc0", &XIPHLAVC0[..37], &params), true)?;
        expect_result("SplitLavcHeaders lavc1", test_xiph_split_lavc_headers("lavc1", &XIPHLAVC0[..36], &params), false)?;
        expect_result("SplitLavcHeaders lavc2", test_xiph_split_lavc_headers("lavc2", &XIPHLAVC0[..31], &params), false)?;

        /* Test single packet packing */
        params.packets = vec![&[]; XIPH_MAX_HEADER_COUNT + 1];
        params.packets_count = params.packets.len();
        expect_result("PackHeaders 0", test_xiph_pack_headers("0", XIPH0, &params), false)?;
        params.packets_count = 1;
        params.packets = vec![&XIPH0[1..6]];
        expect_result("PackHeaders 1", test_xiph_pack_headers("1", XIPH0, &params), true)?;

        /* Test multiple packets packing */
        params.packets.clear();
        params.packets_count = 0;
        expect_result("PackHeaders 2", test_xiph_pack_headers("2", XIPH1, &params), false)?;
        params.packets_count = 3;
        params.packets = vec![&XIPH1[3..8], &XIPH1[8..9], &XIPH1[9..11]];
        expect_result("PackHeaders 3", test_xiph_pack_headers("3", XIPH1, &params), true)?;

        /* Test multiple packets packing variable length encoding */
        varlen_params.packets_count = 2;
        varlen_params.packets = vec![&xiph2[3..259], &xiph2[259..265]];
        expect_result("PackHeaders 4", test_xiph_pack_headers("4", &xiph2, &varlen_params), true)?;
    }

    /* Appending */
    let mut append_params = XiphTestParams {
        packets: vec![&XIPH0[1..6]],
        ..Default::default()
    };
    expect_result("AppendHeaders 0", test_xiph_append_headers("0", XIPH0, &mut append_params), true)?;

    /* append second time */
    xiph2[0] = 1;
    xiph2[1] = 5;
    xiph2[2..7].copy_from_slice(&XIPH0[1..6]);
    xiph2[7..12].copy_from_slice(&XIPH0[1..6]);
    expect_result("AppendHeaders 1", test_xiph_append_headers("1", &xiph2[..12], &mut append_params), true)?;

    /* check append array overflow */
    append_params.append.clear();
    append_params.packets = vec![&[]];
    for i in 0..=XIPH_MAX_HEADER_COUNT {
        xiph2[0] = i as u8;
        xiph2[1 + i] = 0;
        expect_result(
            "AppendHeaders 2",
            test_xiph_append_headers("2", &xiph2[..1 + i], &mut append_params),
            i < XIPH_MAX_HEADER_COUNT,
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_upstream_xiph_test_suite() {
        run_xiph_test_suite().expect("upstream xiph_test.c test suite failed");
    }

    #[test]
    fn lavc_format_detection_vorbis_and_theora() {
        let mut theora_hdr = [0u8; 6];
        theora_hdr[0..2].copy_from_slice(&42u16.to_be_bytes());
        assert!(xiph_is_lavc_format(&theora_hdr, VLC_CODEC_THEORA));
        assert!(!xiph_is_lavc_format(&theora_hdr, VLC_CODEC_VORBIS));
        assert!(!xiph_is_lavc_format(&theora_hdr[..5], VLC_CODEC_THEORA));
        assert_eq!(xiph_count_unknown_headers(XIPHLAVC0, VLC_CODEC_VORBIS), 3);
        assert_eq!(xiph_count_unknown_headers(XIPH1, VLC_CODEC_VORBIS), 3);
    }

    #[test]
    fn split_and_pack_roundtrip_variable_length() {
        let p0 = vec![0xAAu8; 255];
        let p1 = vec![0xBBu8; 510];
        let p2 = vec![0xCCu8; 17];
        let packed = xiph_pack_headers(&[&p0, &p1, &p2]).expect("pack should succeed");
        let split = xiph_split_headers(&packed).expect("split should succeed");
        assert_eq!(split.len(), 3);
        assert_eq!(split[0], p0.as_slice());
        assert_eq!(split[1], p1.as_slice());
        assert_eq!(split[2], p2.as_slice());
    }

    #[test]
    fn append_headers_rejects_corrupt_existing_data() {
        let mut bad = vec![0x02, 0x05]; // claims 3 packets, too short
        let err = xiph_append_headers(&mut bad, &[1, 2, 3]);
        assert!(err.is_err());
    }
}
