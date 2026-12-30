//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_pes.h`
//! (Transport Stream PES packet gathering interface and header constants).
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_pes.h` (with PES gathering contract from `ts_pes.c`
//!   and `ts_streams_private.h` / `timestamps.h` dependencies)
//! - Copyright (C) 2004-2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Shift of module-private block flags in `VlcFrame::flags` (`BLOCK_FLAG_PRIVATE_SHIFT`).
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

/// Content does not follow the previous frame (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Frame payload is scrambled (`BLOCK_FLAG_SCRAMBLED`).
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;

/// Frame is corrupted or suffered data loss (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Private TS PES flag marking a source random-access / seek discontinuity.
pub const BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS: u32 = 1 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Private TS PES flag marking explicit transport packet loss.
pub const BLOCK_FLAG_PRIVATE_PACKET_LOSS: u32 = 2 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Fixed 6-byte MPEG-2 PES packet header prefix size (`0x00 0x00 0x01 <stream_id> <len_hi> <len_lo>`).
pub const TS_PES_HEADER_SIZE: usize = 6;

/// 90 kHz MPEG transport stream timestamp (`ts_90khz_t` from `timestamps.h`).
pub type Ts90khz = i64;

/// Sentinel value representing an invalid or absent 90 kHz timestamp (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: Ts90khz = -1;

/// Three-byte PES packet start code prefix.
const PES_SYNC: [u8; 3] = [0x00, 0x00, 0x01];

/// Receiver trait for completed or flushed PES block chains.
pub trait TsPesCallback {
    /// Invoked when a PES packet chain is flushed to the downstream PES parser.
    fn parse(&mut self, blocks: Vec<VlcFrame>, flags: u32, append_pcr: Ts90khz);
}

/// Callback descriptor mirroring `ts_pes_parse_callback` in `modules/demux/mpeg/ts_pes.h`.
pub struct TsPesParseCallback<'a, Ctx = ()> {
    /// Caller context corresponding to `(p_obj, priv)` in upstream C.
    pub ctx: &'a mut Ctx,
    /// Callback function invoked with `(ctx, blocks, flags, append_pcr)`.
    pub pf_parse: fn(&mut Ctx, Vec<VlcFrame>, u32, Ts90khz),
}

impl<'a, Ctx> TsPesParseCallback<'a, Ctx> {
    /// Creates a new `TsPesParseCallback` from a mutable context and function pointer.
    pub fn new(ctx: &'a mut Ctx, pf_parse: fn(&mut Ctx, Vec<VlcFrame>, u32, Ts90khz)) -> Self {
        Self { ctx, pf_parse }
    }
}

impl<Ctx> TsPesCallback for TsPesParseCallback<'_, Ctx> {
    fn parse(&mut self, blocks: Vec<VlcFrame>, flags: u32, append_pcr: Ts90khz) {
        (self.pf_parse)(self.ctx, blocks, flags, append_pcr);
    }
}

/// Minimal elementary-stream state updated by PES discontinuity handling (`ts_es_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsEsState {
    /// Flags propagated to the next output block sent to packetizers/decoders.
    pub next_block_flags: u32,
}

/// Per-PID PES reassembly buffer and parser state (`ts_stream_t::gather`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsPesGatherState {
    /// Expected total PES packet size in bytes (including [`TS_PES_HEADER_SIZE`]), or `0` if unbounded.
    pub data_size: usize,
    /// Total payload bytes accumulated so far in `data`.
    pub gathered: usize,
    /// Ordered chain of accumulated TS payload blocks for the current PES packet.
    pub data: Vec<VlcFrame>,
    /// Trailing bytes saved across unaligned TS packet boundaries (up to 5 bytes).
    pub saved: [u8; 5],
    /// Number of valid bytes currently stored in `saved`.
    pub saved_len: usize,
    /// 90 kHz PCR timestamp attached when the current PES unit started.
    pub append_pcr: Ts90khz,
    /// Accumulated flags (`BLOCK_FLAG_*`) for the current PES unit.
    pub block_flags: u32,
}

impl Default for TsPesGatherState {
    fn default() -> Self {
        Self {
            data_size: 0,
            gathered: 0,
            data: Vec::new(),
            saved: [0; 5],
            saved_len: 0,
            append_pcr: TS_90KHZ_INVALID,
            block_flags: 0,
        }
    }
}

/// Transport Stream elementary PES stream state (`ts_stream_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TsStream {
    /// Associated elementary stream metadata, if attached.
    pub es: Option<TsEsState>,
    /// PES packet gathering accumulator.
    pub gather: TsPesGatherState,
    /// Set when the stream violates `payload_unit_start_indicator` PES alignment rules.
    pub broken_pusi_conformance: bool,
}

/// Scans `buf` for the first `0x00 0x00 0x01` PES start code prefix.
fn find_next_pes_header(buf: &[u8]) -> Option<usize> {
    let mut bitflow: u32 = 0;
    for (idx, &byte) in buf.iter().enumerate() {
        bitflow <<= 1;
        if byte == 0 {
            bitflow |= 1;
        } else if byte == 0x01 && (bitflow & 0x06) == 0x06 {
            return idx.checked_sub(2);
        }
    }
    None
}

/// Computes how many trailing bytes (at most 5) must be saved when an unaligned
/// packet did not contain a complete 6-byte PES header starting in `buf[..len - 3]`.
fn trailing_start_code_prefix_len(buf: &[u8]) -> usize {
    if buf.len() < 3 {
        return buf.len();
    }
    let tail_start = buf.len().saturating_sub(TS_PES_HEADER_SIZE - 1);
    if let Some(rel) = find_next_pes_header(&buf[tail_start..]) {
        return buf.len() - (tail_start + rel);
    }
    let n = buf.len();
    if buf[n - 2] == 0 && buf[n - 1] == 0 {
        2
    } else if buf[n - 1] == 0 {
        1
    } else {
        0
    }
}

/// Parses the 16-bit big-endian PES packet length from a slice of at least
/// [`TS_PES_HEADER_SIZE`] bytes, returning `0` for unbounded PES packets or
/// `length + TS_PES_HEADER_SIZE` otherwise.
fn parse_pes_total_size(header: &[u8]) -> usize {
    if header.len() < TS_PES_HEADER_SIZE {
        return 0;
    }
    let pes_len = u16::from_be_bytes([header[4], header[5]]) as usize;
    if pes_len > 0 {
        pes_len + TS_PES_HEADER_SIZE
    } else {
        0
    }
}

/// Internal push/flush helper mirroring `ts_pes_Push` in `ts_pes.c`.
fn ts_pes_push<C: TsPesCallback + ?Sized>(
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
            // Flag truncated packets or oversized leftovers (>16 bytes tolerance for encoder bugs).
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
        return ts_pes_push(cb, pes, None, true, append_pcr);
    }

    ret
}

/// Flushes any currently gathered PES data in `pes` through `cb`.
///
/// Mirrors `ts_pes_Drain` in `modules/demux/mpeg/ts_pes.h`.
/// Returns `true` if a non-empty PES packet chain was flushed to `cb`.
pub fn ts_pes_drain<C: TsPesCallback + ?Sized>(cb: &mut C, pes: &mut TsStream) -> bool {
    ts_pes_push(cb, pes, None, true, TS_90KHZ_INVALID)
}

/// Gathers a Transport Stream payload packet `pkt` into `pes` and dispatches any
/// completed PES packets to `cb`.
///
/// Mirrors `ts_pes_Gather` in `modules/demux/mpeg/ts_pes.h`.
/// Returns `true` if at least one PES packet chain was flushed to `cb`.
pub fn ts_pes_gather<C: TsPesCallback + ?Sized>(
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
        aligned_ts_payload = false;
        single_payload = false;
    }

    if (pkt.flags & BLOCK_FLAG_PRIVATE_PACKET_LOSS) != 0 {
        if pes.gather.gathered > 0 {
            pes.gather.block_flags |= BLOCK_FLAG_CORRUPTED;
        }
        pkt.flags &= !BLOCK_FLAG_PRIVATE_PACKET_LOSS;
    }

    if (pkt.flags & BLOCK_FLAG_SCRAMBLED) != 0 && valid_scrambling {
        return ts_pes_push(cb, pes, None, true, append_pcr);
    }

    if (pkt.flags & BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS) != 0 {
        pes.gather.saved_len = 0;
        ret |= ts_pes_push(cb, pes, None, true, append_pcr);
        if let Some(es) = pes.es.as_mut() {
            es.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
        }
    } else if (pkt.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
        if pes.gather.gathered > 0
            && (pes.gather.data_size > 0 || (aligned_ts_payload && !unit_start))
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
        let saved_len = pes.gather.saved_len.min(TS_PES_HEADER_SIZE - 1);
        if !aligned_ts_payload {
            let mut merged = Vec::with_capacity(saved_len + pkt.data.len());
            merged.extend_from_slice(&pes.gather.saved[..saved_len]);
            merged.extend_from_slice(&pkt.data);
            pkt.data = merged;
        }
        pes.gather.saved_len = 0;
    }

    let mut maybe_pkt = Some(pkt);
    let mut first_sync_done = false;

    while let Some(mut cur) = maybe_pkt.take() {
        debug_assert_eq!(pes.gather.saved_len, 0);

        if pes.gather.data.is_empty()
            && unit_start
            && !first_sync_done
            && cur.data.len() >= TS_PES_HEADER_SIZE
        {
            if aligned_ts_payload {
                if cur.data[..3] != PES_SYNC {
                    return ret;
                }
            } else {
                let search_end = cur.data.len() - 3;
                match find_next_pes_header(&cur.data[..search_end]) {
                    None => {
                        let save_len = trailing_start_code_prefix_len(&cur.data);
                        if save_len > 0 {
                            let start = cur.data.len() - save_len;
                            pes.gather.saved[..save_len].copy_from_slice(&cur.data[start..]);
                            pes.gather.saved_len = save_len;
                        }
                        return ret;
                    }
                    Some(offset) => {
                        cur.data.drain(..offset);
                    }
                }
            }

            pes.gather.data_size = parse_pes_total_size(&cur.data);
            first_sync_done = true;
            maybe_pkt = Some(cur);
        } else if !aligned_ts_payload && pes.gather.data_size > pes.gather.gathered {
            let remain = pes.gather.data_size - pes.gather.gathered;
            if cur.data.len() <= remain {
                let is_new = pes.gather.data.is_empty();
                ret |= ts_pes_push(cb, pes, Some(cur), is_new, append_pcr);
            } else {
                let tail_bytes = cur.data.split_off(remain);
                let mut tail = VlcFrame::new(tail_bytes);
                tail.pts = cur.pts;
                tail.dts = cur.dts;
                tail.flags = cur.flags;

                pes.gather.block_flags |= BLOCK_FLAG_CORRUPTED;
                let is_new = pes.gather.data.is_empty();
                ret |= ts_pes_push(cb, pes, Some(cur), is_new, append_pcr);
                maybe_pkt = Some(tail);
                first_sync_done = false;
            }
        } else {
            if aligned_ts_payload && unit_start {
                ret |= ts_pes_push(cb, pes, None, true, append_pcr);
                if cur.data.len() >= TS_PES_HEADER_SIZE {
                    pes.gather.data_size = parse_pes_total_size(&cur.data);
                }
            }
            ret |= ts_pes_push(cb, pes, Some(cur), unit_start, append_pcr);
        }

        if let Some(ref rem) = maybe_pkt {
            if rem.data.len() < TS_PES_HEADER_SIZE {
                debug_assert!(!single_payload);
                debug_assert_eq!(pes.gather.saved_len, 0);
                let n = rem.data.len();
                pes.gather.saved[..n].copy_from_slice(&rem.data);
                pes.gather.saved_len = n;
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
    struct RecordedCalls {
        items: Vec<(Vec<u8>, u32, Ts90khz)>,
    }

    fn record_pes(ctx: &mut RecordedCalls, blocks: Vec<VlcFrame>, flags: u32, pcr: Ts90khz) {
        let mut combined = Vec::new();
        for b in blocks {
            combined.extend_from_slice(&b.data);
        }
        ctx.items.push((combined, flags, pcr));
    }

    #[test]
    fn constants_match_upstream_header() {
        assert_eq!(TS_PES_HEADER_SIZE, 6);
        assert_eq!(BLOCK_FLAG_PRIVATE_SHIFT, 24);
        assert_eq!(BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS, 1 << 24);
        assert_eq!(BLOCK_FLAG_PRIVATE_PACKET_LOSS, 2 << 24);
        assert_eq!(TS_90KHZ_INVALID, -1);
    }

    #[test]
    fn aligned_pes_gather_and_drain() {
        let mut rec = RecordedCalls::default();
        let mut cb = TsPesParseCallback::new(&mut rec, record_pes);
        let mut stream = TsStream::default();

        // PES packet with 4-byte payload (total 10 bytes), delivered across two TS packets.
        let pkt1 = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xE0, 0x00, 0x04, 0xAA, 0xBB]);
        let flushed1 = ts_pes_gather(&mut cb, &mut stream, pkt1, true, true, 90_000);
        assert!(!flushed1);
        assert_eq!(stream.gather.data_size, 10);
        assert_eq!(stream.gather.gathered, 8);

        let pkt2 = VlcFrame::new(vec![0xCC, 0xDD]);
        let flushed2 = ts_pes_gather(&mut cb, &mut stream, pkt2, false, true, 90_000);
        assert!(flushed2);
        assert_eq!(stream.gather.gathered, 0);

        // Unbounded PES packet (length field == 0) drained explicitly.
        let pkt3 = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xE0, 0x00, 0x00, 0x11, 0x22]);
        assert!(!ts_pes_gather(&mut cb, &mut stream, pkt3, true, true, 180_000));
        assert!(ts_pes_drain(&mut cb, &mut stream));
        assert!(!ts_pes_drain(&mut cb, &mut stream));

        assert_eq!(rec.items.len(), 2);
        assert_eq!(
            rec.items[0],
            (vec![0x00, 0x00, 0x01, 0xE0, 0x00, 0x04, 0xAA, 0xBB, 0xCC, 0xDD], 0, 90_000)
        );
        assert_eq!(
            rec.items[1],
            (vec![0x00, 0x00, 0x01, 0xE0, 0x00, 0x00, 0x11, 0x22], 0, 180_000)
        );
    }

    #[test]
    fn packet_loss_and_discontinuity_flag_corruption() {
        let mut rec = RecordedCalls::default();
        let mut cb = TsPesParseCallback::new(&mut rec, record_pes);
        let mut stream = TsStream {
            es: Some(TsEsState::default()),
            ..TsStream::default()
        };

        let pkt1 = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xC0, 0x00, 0x10, 0x01, 0x02]);
        assert!(!ts_pes_gather(&mut cb, &mut stream, pkt1, true, true, 1_000));

        // Packet loss on continuation marks the unfinished unit corrupted, then discontinuity flushes.
        let mut pkt2 = VlcFrame::new(vec![0x00, 0x00, 0x01, 0xC0, 0x00, 0x02, 0xAA, 0xBB]);
        pkt2.flags = BLOCK_FLAG_PRIVATE_PACKET_LOSS | BLOCK_FLAG_DISCONTINUITY;
        assert!(ts_pes_gather(&mut cb, &mut stream, pkt2, true, true, 2_000));

        assert_eq!(rec.items.len(), 2);
        assert_ne!(rec.items[0].1 & BLOCK_FLAG_CORRUPTED, 0);
        assert_eq!(rec.items[0].2, 1_000);
        assert_ne!(rec.items[1].1 & BLOCK_FLAG_DISCONTINUITY, 0);
        assert_eq!(rec.items[1].2, 2_000);
        assert_ne!(
            stream.es.as_ref().unwrap().next_block_flags & BLOCK_FLAG_DISCONTINUITY,
            0
        );
    }

    #[test]
    fn broken_pusi_resyncs_across_boundary() {
        let mut rec = RecordedCalls::default();
        let mut cb = TsPesParseCallback::new(&mut rec, record_pes);
        let mut stream = TsStream {
            broken_pusi_conformance: true,
            ..TsStream::default()
        };

        // Junk bytes ending with partial PES sync prefix `0x00, 0x00`.
        let pkt1 = VlcFrame::new(vec![0xFF, 0xEE, 0xDD, 0xCC, 0x00, 0x00]);
        assert!(!ts_pes_gather(&mut cb, &mut stream, pkt1, true, true, 42));
        assert_eq!(stream.gather.saved_len, 2);

        // Next chunk completes `0x01, 0xBD, 0x00, 0x02, 0x77, 0x88`.
        let pkt2 = VlcFrame::new(vec![0x01, 0xBD, 0x00, 0x02, 0x77, 0x88]);
        assert!(ts_pes_gather(&mut cb, &mut stream, pkt2, true, true, 84));
        assert_eq!(rec.items.len(), 1);
        assert_eq!(
            rec.items[0],
            (vec![0x00, 0x00, 0x01, 0xBD, 0x00, 0x02, 0x77, 0x88], 0, 84)
        );
    }
}
