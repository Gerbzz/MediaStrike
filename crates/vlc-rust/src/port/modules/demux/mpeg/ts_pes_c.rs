//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_pes.c` (and `ts_pes.h` declarations).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/mpeg/ts_pes.c`
//! - Copyright (C) 2004-2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::{VLC_TICK_INVALID, VlcFrame, VlcTick};

/// Minimum PES packet header size in bytes (3-byte start code prefix + 1-byte stream_id + 2-byte length).
pub const TS_PES_HEADER_SIZE: usize = 6;

/// 3-byte PES packet start code prefix (`0x00, 0x00, 0x01`).
pub const PES_SYNC: [u8; 3] = [0x00, 0x00, 0x01];

/// 90 kHz MPEG-TS timestamp type (`ts_90khz_t`).
pub type Ts90khz = i64;

/// Sentinel invalid 90 kHz timestamp (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: Ts90khz = -1;

/// Frame/block flag: content does not follow the previous block (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame/block flag: payload is scrambled (`BLOCK_FLAG_SCRAMBLED`).
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;
/// Frame/block flag: block is corrupted or has data loss (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
/// Bit shift for module-private frame flags (`BLOCK_FLAG_PRIVATE_SHIFT`).
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

/// Private flag indicating a source seek/random-access discontinuity (`BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS`).
pub const BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS: u32 = 1 << BLOCK_FLAG_PRIVATE_SHIFT;
/// Private flag indicating explicit TS packet loss (`BLOCK_FLAG_PRIVATE_PACKET_LOSS`).
pub const BLOCK_FLAG_PRIVATE_PACKET_LOSS: u32 = 2 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Elementary stream state referenced during PES gathering (`ts_es_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsEs {
    pub next_block_flags: u32,
}

/// PES reassembly state for an MPEG-TS stream (`ts_stream_t::gather`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsPesGather {
    pub data_size: usize,
    pub gathered: usize,
    pub data: Vec<VlcFrame>,
    pub saved: [u8; 5],
    pub saved_len: usize,
    pub append_pcr: Ts90khz,
    pub block_flags: u32,
}

impl Default for TsPesGather {
    fn default() -> Self {
        Self::new()
    }
}

impl TsPesGather {
    /// Creates an empty PES gatherer state.
    pub fn new() -> Self {
        Self {
            data_size: 0,
            gathered: 0,
            data: Vec::new(),
            saved: [0u8; 5],
            saved_len: 0,
            append_pcr: TS_90KHZ_INVALID,
            block_flags: 0,
        }
    }
}

/// MPEG-TS elementary stream context (`ts_stream_t`) for PES packet gathering.
#[derive(Debug, Clone, PartialEq)]
pub struct TsStream {
    pub es: Option<TsEs>,
    pub stream_type: u8,
    pub gather: TsPesGather,
    pub always_receive: bool,
    pub broken_pusi_conformance: bool,
    pub last_dts: VlcTick,
}

impl Default for TsStream {
    fn default() -> Self {
        Self::new()
    }
}

impl TsStream {
    /// Creates a new `TsStream` initialized with default PES gather state.
    pub fn new() -> Self {
        Self {
            es: None,
            stream_type: 0,
            gather: TsPesGather::new(),
            always_receive: false,
            broken_pusi_conformance: false,
            last_dts: VLC_TICK_INVALID,
        }
    }
}

/// Callback invoked whenever a complete (or flushed) PES packet chain is ready (`ts_pes_parse_callback`).
pub trait TsPesParseCallback {
    /// Receives the gathered PES block chain, accumulated block flags, and the PCR at packet start.
    fn parse(&mut self, blocks: Vec<VlcFrame>, flags: u32, append_pcr: Ts90khz);
}

impl<F> TsPesParseCallback for F
where
    F: FnMut(Vec<VlcFrame>, u32, Ts90khz),
{
    fn parse(&mut self, blocks: Vec<VlcFrame>, flags: u32, append_pcr: Ts90khz) {
        (self)(blocks, flags, append_pcr);
    }
}

/// Splits `block` at `offset`, returning `(head, tail)`.
///
/// Mirrors `block_Split` in `ts_pes.c`, avoiding copying the larger half when possible.
pub fn block_split(mut block: VlcFrame, offset: usize) -> (Option<VlcFrame>, Option<VlcFrame>) {
    if offset == 0 {
        return (None, Some(block));
    }
    if offset >= block.data.len() {
        return (Some(block), None);
    }

    let to_copy = block.data.len() - offset;
    if to_copy > offset {
        let head_data = block.data[..offset].to_vec();
        block.data.drain(..offset);
        (Some(VlcFrame::new(head_data)), Some(block))
    } else {
        let tail_data = block.data.split_off(offset);
        (Some(block), Some(VlcFrame::new(tail_data)))
    }
}

/// Checks whether the final 3 bytes of `buf` could be the start of a PES sync prefix (`0x00, 0x00, <= 0x01`).
///
/// Mirrors `MayHaveStartCodeOnEnd` in `ts_pes.c`.
pub fn may_have_start_code_on_end(buf: &[u8]) -> bool {
    if buf.len() <= 2 {
        return false;
    }
    let len = buf.len();
    !(buf[len - 1] > 1 || buf[len - 2] > 0 || buf[len - 3] > 0)
}

/// Scans `buf` for the next 3-byte PES start code prefix (`0x00, 0x00, 0x01`), returning its byte offset.
///
/// Mirrors `FindNextPESHeader` in `ts_pes.c`.
pub fn find_next_pes_header(buf: &[u8]) -> Option<usize> {
    let mut bitflow: u32 = 0;
    for (idx, &byte) in buf.iter().enumerate() {
        bitflow <<= 1;
        if byte == 0 {
            bitflow |= 1;
        } else if byte == 0x01 && (bitflow & 0x06) == 0x06 {
            return Some(idx - 2);
        }
    }
    None
}

fn pes_packet_total_size(header: &[u8]) -> usize {
    let pes_len = u16::from_be_bytes([header[4], header[5]]) as usize;
    if pes_len > 0 {
        pes_len + TS_PES_HEADER_SIZE
    } else {
        0
    }
}

fn ts_pes_push<C: TsPesParseCallback + ?Sized>(
    cb: &mut C,
    pes: &mut TsStream,
    pkt: Option<VlcFrame>,
    unit_start: bool,
    append_pcr: Ts90khz,
) -> bool {
    let mut ret = false;

    if unit_start && !pes.gather.data.is_empty() {
        let datachain = std::mem::take(&mut pes.gather.data);
        let mut flags = pes.gather.block_flags;
        if pes.gather.data_size != 0 && pes.gather.gathered != pes.gather.data_size {
            // Too early unit start resulting from packet loss, or encoder miscomputed PES size (#28649).
            if pes.gather.gathered < pes.gather.data_size
                || pes.gather.gathered > pes.gather.data_size + 16
            {
                flags |= BLOCK_FLAG_CORRUPTED;
            }
        }
        let flush_pcr = pes.gather.append_pcr;
        pes.gather.data_size = 0;
        pes.gather.gathered = 0;
        pes.gather.block_flags = 0;
        cb.parse(datachain, flags, flush_pcr);
        ret = true;
    }

    if unit_start {
        pes.gather.append_pcr = append_pcr;
    }

    let Some(pkt) = pkt else {
        return ret;
    };

    if pkt.data.is_empty() {
        return ret;
    }

    if !unit_start && pes.gather.data.is_empty() {
        return ret;
    }

    let pkt_len = pkt.data.len();
    pes.gather.data.push(pkt);
    pes.gather.gathered += pkt_len;

    if pes.gather.data_size > 0 && pes.gather.gathered >= pes.gather.data_size {
        return ts_pes_push(cb, pes, None, true, append_pcr) || ret;
    }

    ret
}

/// Flushes any buffered PES payload currently held in `pes` through `cb`.
///
/// Mirrors `ts_pes_Drain` in `ts_pes.c`. Returns `true` if a PES unit was emitted.
pub fn ts_pes_drain<C: TsPesParseCallback + ?Sized>(cb: &mut C, pes: &mut TsStream) -> bool {
    ts_pes_push(cb, pes, None, true, TS_90KHZ_INVALID)
}

/// Gathers a Transport Stream payload chunk `pkt` into `pes` and emits completed PES packets via `cb`.
///
/// Mirrors `ts_pes_Gather` in `ts_pes.c`. Returns `true` if one or more PES packets were emitted.
pub fn ts_pes_gather<C: TsPesParseCallback + ?Sized>(
    cb: &mut C,
    pes: &mut TsStream,
    mut pkt: VlcFrame,
    unit_start: bool,
    valid_scrambling: bool,
    append_pcr: Ts90khz,
) -> bool {
    let mut ret = false;
    let mut single_payload = unit_start;
    let mut aligned_ts_payload = true;

    if pes.broken_pusi_conformance {
        // Stream does not conform to payload_unit_start_indicator applied to PES packets.
        aligned_ts_payload = false;
        single_payload = false;
    }

    // Deal with explicit packet loss.
    if (pkt.flags & BLOCK_FLAG_PRIVATE_PACKET_LOSS) != 0 {
        if pes.gather.gathered != 0 {
            pes.gather.block_flags |= BLOCK_FLAG_CORRUPTED;
        }
        pkt.flags &= !BLOCK_FLAG_PRIVATE_PACKET_LOSS;
    }

    // Cannot parse scrambled PES data.
    if (pkt.flags & BLOCK_FLAG_SCRAMBLED) != 0 && valid_scrambling {
        return ts_pes_push(cb, pes, None, true, append_pcr);
    }

    // Seek discontinuity: drop or output currently gathered data.
    if (pkt.flags & BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS) != 0 {
        pes.gather.saved_len = 0;
        ret |= ts_pes_push(cb, pes, None, true, append_pcr);
        if let Some(es) = pes.es.as_mut() {
            es.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
        }
    } else if (pkt.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
        // On dropped packets detected by continuity counter.
        if pes.gather.gathered != 0
            && (pes.gather.data_size != 0 || (aligned_ts_payload && !unit_start))
        {
            pes.gather.block_flags |= BLOCK_FLAG_CORRUPTED;
        }
        ret |= ts_pes_push(cb, pes, None, true, append_pcr);

        pes.gather.data_size = 0;
        pes.gather.saved_len = 0;
        if let Some(es) = pes.es.as_mut() {
            es.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
        }
        pes.gather.block_flags |= BLOCK_FLAG_DISCONTINUITY;
    } else if (pkt.flags & BLOCK_FLAG_CORRUPTED) != 0 {
        pes.gather.block_flags |= BLOCK_FLAG_CORRUPTED;
        pes.gather.saved_len = 0;
    }

    if pes.gather.saved_len > 0 {
        debug_assert!(pes.gather.saved_len < TS_PES_HEADER_SIZE);
        if !aligned_ts_payload {
            let mut prefixed = Vec::with_capacity(pes.gather.saved_len + pkt.data.len());
            prefixed.extend_from_slice(&pes.gather.saved[..pes.gather.saved_len]);
            prefixed.extend_from_slice(&pkt.data);
            pkt.data = prefixed;
        }
        pes.gather.saved_len = 0;
    }

    let mut maybe_pkt: Option<VlcFrame> = Some(pkt);
    let mut first_sync_done = false;

    while let Some(mut cur_pkt) = maybe_pkt.take() {
        debug_assert_eq!(pes.gather.saved_len, 0);

        if pes.gather.data.is_empty()
            && unit_start
            && !first_sync_done
            && cur_pkt.data.len() >= TS_PES_HEADER_SIZE
        {
            if aligned_ts_payload {
                if cur_pkt.data[..3] != PES_SYNC {
                    return ret;
                }
            } else {
                let search_len = cur_pkt.data.len() - 3;
                match find_next_pes_header(&cur_pkt.data[..search_len]) {
                    None => {
                        if may_have_start_code_on_end(&cur_pkt.data) {
                            let start = cur_pkt.data.len() - 3;
                            pes.gather.saved[..3].copy_from_slice(&cur_pkt.data[start..]);
                            pes.gather.saved_len = 3;
                        }
                        return ret;
                    }
                    Some(offset) => {
                        if offset > 0 {
                            cur_pkt.data.drain(..offset);
                        }
                    }
                }
            }

            pes.gather.data_size = pes_packet_total_size(&cur_pkt.data);
            first_sync_done = true;
            maybe_pkt = Some(cur_pkt);
        } else {
            debug_assert!(
                pes.gather.data_size > pes.gather.gathered || pes.gather.data_size == 0
            );

            if !aligned_ts_payload && pes.gather.data_size > pes.gather.gathered {
                let remain = pes.gather.data_size - pes.gather.gathered;
                if cur_pkt.data.len() <= remain {
                    let is_start = pes.gather.data.is_empty();
                    ret |= ts_pes_push(cb, pes, Some(cur_pkt), is_start, append_pcr);
                } else {
                    let (head, tail) = block_split(cur_pkt, remain);
                    pes.gather.block_flags |= BLOCK_FLAG_CORRUPTED;
                    let is_start = pes.gather.data.is_empty();
                    ret |= ts_pes_push(cb, pes, head, is_start, append_pcr);
                    maybe_pkt = tail;
                    first_sync_done = false;
                }
            } else {
                if aligned_ts_payload && unit_start {
                    ret |= ts_pes_push(cb, pes, None, true, append_pcr);
                    if cur_pkt.data.len() >= TS_PES_HEADER_SIZE {
                        pes.gather.data_size = pes_packet_total_size(&cur_pkt.data);
                    }
                }
                ret |= ts_pes_push(cb, pes, Some(cur_pkt), unit_start, append_pcr);
            }
        }

        if let Some(ref rem_pkt) = maybe_pkt {
            if rem_pkt.data.len() < TS_PES_HEADER_SIZE {
                debug_assert!(!single_payload);
                debug_assert_eq!(pes.gather.saved_len, 0);
                let len = rem_pkt.data.len();
                pes.gather.saved[..len].copy_from_slice(&rem_pkt.data);
                pes.gather.saved_len = len;
                maybe_pkt = None;
            }
        }
    }

    ret
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestSink {
        emitted: Vec<(Vec<u8>, u32, Ts90khz)>,
    }

    impl TsPesParseCallback for TestSink {
        fn parse(&mut self, blocks: Vec<VlcFrame>, flags: u32, append_pcr: Ts90khz) {
            let merged: Vec<u8> = blocks.into_iter().flat_map(|b| b.data).collect();
            self.emitted.push((merged, flags, append_pcr));
        }
    }

    fn make_pes_packet(stream_id: u8, payload: &[u8], declared_len: Option<u16>) -> Vec<u8> {
        let len_field = declared_len.unwrap_or(payload.len() as u16);
        let mut out = Vec::with_capacity(TS_PES_HEADER_SIZE + payload.len());
        out.extend_from_slice(&PES_SYNC);
        out.push(stream_id);
        out.extend_from_slice(&len_field.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn test_find_next_pes_header_and_end_check() {
        assert_eq!(find_next_pes_header(&[0xaa, 0x00, 0x01, 0xe0]), None);
        assert_eq!(
            find_next_pes_header(&[0xaa, 0x00, 0x00, 0x00, 0x01, 0xe0]),
            Some(2)
        );
        assert_eq!(find_next_pes_header(&[0x00, 0x00, 0x01, 0xbd]), Some(0));

        assert!(may_have_start_code_on_end(&[0x99, 0x00, 0x00, 0x01]));
        assert!(may_have_start_code_on_end(&[0x99, 0x00, 0x00, 0x00]));
        assert!(!may_have_start_code_on_end(&[0x99, 0x00, 0x00, 0x02]));
        assert!(!may_have_start_code_on_end(&[0x00, 0x01]));
    }

    #[test]
    fn test_gather_aligned_fixed_and_unbounded_pes() {
        let mut pes = TsStream::new();
        let mut sink = TestSink::default();

        // Invalid sync on unit start is dropped without emitting.
        assert!(!ts_pes_gather(
            &mut sink,
            &mut pes,
            VlcFrame::new(vec![0x11, 0x22, 0x33, 0xe0, 0x00, 0x04]),
            true,
            true,
            1000,
        ));
        assert!(sink.emitted.is_empty());

        // Fixed-size PES split across two TS packets.
        let full_pes = make_pes_packet(0xe0, &[1, 2, 3, 4, 5, 6], Some(6));
        assert!(!ts_pes_gather(
            &mut sink,
            &mut pes,
            VlcFrame::new(full_pes[..8].to_vec()),
            true,
            true,
            2000,
        ));
        assert!(ts_pes_gather(
            &mut sink,
            &mut pes,
            VlcFrame::new(full_pes[8..].to_vec()),
            false,
            true,
            2100,
        ));
        assert_eq!(sink.emitted.len(), 1);
        assert_eq!(sink.emitted[0], (full_pes, 0, 2000));

        // Unbounded PES (length = 0) flushed by next unit_start, then drained.
        let unbounded = make_pes_packet(0xe0, &[10, 20, 30], Some(0));
        assert!(!ts_pes_gather(
            &mut sink,
            &mut pes,
            VlcFrame::new(unbounded.clone()),
            true,
            true,
            3000,
        ));
        assert!(ts_pes_drain(&mut sink, &mut pes));
        assert_eq!(sink.emitted.len(), 2);
        assert_eq!(sink.emitted[1], (unbounded, 0, 3000));
    }

    #[test]
    fn test_gather_discontinuity_scrambling_and_packet_loss() {
        let mut pes = TsStream {
            es: Some(TsEs::default()),
            ..TsStream::new()
        };
        let mut sink = TestSink::default();

        let part1 = make_pes_packet(0xc0, &[1, 2], Some(8));
        assert!(!ts_pes_gather(
            &mut sink,
            &mut pes,
            VlcFrame::new(part1.clone()),
            true,
            true,
            4000,
        ));

        // Packet loss marks ongoing PES corrupted, then scrambling flushes it.
        let mut pkt_loss = VlcFrame::new(vec![3, 4]);
        pkt_loss.flags = BLOCK_FLAG_PRIVATE_PACKET_LOSS;
        assert!(!ts_pes_gather(&mut sink, &mut pes, pkt_loss, false, true, 4100));

        let mut scrambled = VlcFrame::new(vec![5, 6, 7, 8]);
        scrambled.flags = BLOCK_FLAG_SCRAMBLED;
        assert!(ts_pes_gather(&mut sink, &mut pes, scrambled, false, true, 4200));
        assert_eq!(sink.emitted.len(), 1);
        assert_eq!(sink.emitted[0].0, [part1, vec![3, 4]].concat());
        assert_ne!(sink.emitted[0].1 & BLOCK_FLAG_CORRUPTED, 0);

        // Discontinuity on new unit_start sets ES next_block_flags and block_flags.
        let mut disc = VlcFrame::new(make_pes_packet(0xc0, &[9, 10], Some(2)));
        disc.flags = BLOCK_FLAG_DISCONTINUITY;
        assert!(ts_pes_gather(&mut sink, &mut pes, disc, true, true, 5000));
        assert_eq!(sink.emitted.len(), 2);
        assert_ne!(sink.emitted[1].1 & BLOCK_FLAG_DISCONTINUITY, 0);
        assert_ne!(
            pes.es.as_ref().unwrap().next_block_flags & BLOCK_FLAG_DISCONTINUITY,
            0
        );
    }

    #[test]
    fn test_gather_broken_pusi_split_and_saved_tail() {
        let mut pes = TsStream {
            broken_pusi_conformance: true,
            ..TsStream::new()
        };
        let mut sink = TestSink::default();

        let pes1 = make_pes_packet(0xbd, &[0xaa, 0xbb, 0xcc], Some(3));
        let pes2_head = [0x00, 0x00, 0x01]; // < TS_PES_HEADER_SIZE bytes, saved for next packet
        let mut first_pkt = vec![0xff, 0xee]; // leading garbage before PES1 sync
        first_pkt.extend_from_slice(&pes1);
        first_pkt.extend_from_slice(&pes2_head);

        assert!(ts_pes_gather(
            &mut sink,
            &mut pes,
            VlcFrame::new(first_pkt),
            true,
            true,
            9000,
        ));
        assert_eq!(sink.emitted.len(), 1);
        assert_eq!(sink.emitted[0].0, pes1);
        assert_ne!(sink.emitted[0].1 & BLOCK_FLAG_CORRUPTED, 0);
        assert_eq!(pes.gather.saved_len, 3);

        // Next packet completes the 6-byte header + 2-byte payload for PES2.
        let second_pkt = vec![0xbd, 0x00, 0x02, 0x11, 0x22];
        assert!(ts_pes_gather(
            &mut sink,
            &mut pes,
            VlcFrame::new(second_pkt),
            true,
            true,
            9100,
        ));
        assert_eq!(sink.emitted.len(), 2);
        assert_eq!(sink.emitted[1].0, make_pes_packet(0xbd, &[0x11, 0x22], Some(2)));
        assert_eq!(sink.emitted[1].2, 9100);
    }

    #[test]
    fn test_closure_callback_blanket_impl() {
        let mut pes = TsStream::new();
        let mut emitted: Vec<(Vec<u8>, u32, Ts90khz)> = Vec::new();
        let mut cb = |blocks: Vec<VlcFrame>, flags: u32, pcr: Ts90khz| {
            let merged: Vec<u8> = blocks.into_iter().flat_map(|b| b.data).collect();
            emitted.push((merged, flags, pcr));
        };

        let pkt = make_pes_packet(0xe0, &[7, 8, 9], Some(3));
        assert!(ts_pes_gather(
            &mut cb,
            &mut pes,
            VlcFrame::new(pkt.clone()),
            true,
            true,
            1234,
        ));
        assert_eq!(emitted, vec![(pkt, 0, 1234)]);
    }
}
