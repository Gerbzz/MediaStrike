//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/h26x.h`.
//!
//! Copyright (C) 2022 VideoLabs, VLC authors and VideoLAN
//!
//! This library is free software; you can redistribute it and/or
//! modify it under the terms of the GNU Lesser General Public License
//! as published by the Free Software Foundation; either version 2.1
//! of the License, or (at your option) any later version.
//!
//! This library is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public
//! License along with this library; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin St, Fifth Floor, Boston, MA  02110-1301  USA

use std::fmt;

use crate::prelude::*;

/// Annex-B NAL unit start code prefix (`{ 0, 0, 0, 1 }`).
pub const ANNEXB_HEADER: [u8; 4] = [0, 0, 0, 1];

/// Frame flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Frame flag indicating the last frame of an access unit (`BLOCK_FLAG_AU_END`).
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;

/// Maximum reorder depth supported by [`DtsGen`] (`DTSGEN_REORDER_MAX`).
pub const DTSGEN_REORDER_MAX: usize = 4;

/// History buffer capacity for [`DtsGen`] (`DTSGEN_HISTORY_COUNT`).
pub const DTSGEN_HISTORY_COUNT: usize = DTSGEN_REORDER_MAX + 2;

/// DTS rebuilder for PTS-only RTP streams (from `live555_dtsgen.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DtsGen {
    pub history: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub ordered_dts: [VlcTick; DTSGEN_HISTORY_COUNT],
    pub starting_dts: VlcTick,
    pub starting_diff: VlcTick,
    pub reorder_depth: usize,
    pub count: usize,
}

impl Default for DtsGen {
    fn default() -> Self {
        Self::new()
    }
}

impl DtsGen {
    /// Creates and initializes a new [`DtsGen`] instance.
    pub fn new() -> Self {
        Self {
            history: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            ordered_dts: [VLC_TICK_INVALID; DTSGEN_HISTORY_COUNT],
            starting_dts: VLC_TICK_INVALID,
            starting_diff: 0,
            reorder_depth: 0,
            count: 0,
        }
    }

    /// Initializes or resets the DTS generator (`dtsgen_Init`).
    pub fn init(&mut self) {
        self.count = 0;
        self.reorder_depth = 0;
    }

    /// Resynchronizes the DTS generator after a discontinuity (`dtsgen_Resync`).
    pub fn resync(&mut self) {
        self.count = 0;
        self.reorder_depth = 0;
    }

    /// Feeds the next presentation timestamp in decode order (`dtsgen_AddNextPTS`).
    pub fn add_next_pts(&mut self, pts: VlcTick) {
        if self.count > 0 && self.count < DTSGEN_HISTORY_COUNT {
            let start = if self.count > 1 + self.reorder_depth {
                self.count - (1 + self.reorder_depth)
            } else {
                0
            };

            if start < self.count {
                if self.history[start] > pts && self.reorder_depth < DTSGEN_REORDER_MAX {
                    self.reorder_depth += 1;
                }
            }
        }

        if self.count == DTSGEN_HISTORY_COUNT {
            self.ordered_dts[0] = pts;
            self.history.copy_within(1..self.count, 0);
        } else {
            self.history[self.count] = pts;
            self.ordered_dts[self.count] = pts;
            self.count += 1;
        }

        self.ordered_dts[..self.count].sort_unstable();
    }

    /// Computes the decoding timestamp for the most recently added PTS (`dtsgen_GetDTS`).
    pub fn get_dts(&mut self) -> VlcTick {
        let mut dts = VLC_TICK_INVALID;

        if self.count > DTSGEN_REORDER_MAX {
            dts = self.ordered_dts[self.count - self.reorder_depth - 1];
        } else if self.count == 1 {
            dts = (self.history[0] - vlc_tick_from_ms(150)).max(VLC_TICK_0);
            self.starting_dts = dts;
            self.starting_diff = self.history[0] - dts;
        } else if self.count > 1 {
            let mut diff = self.ordered_dts[self.count - 1] - self.ordered_dts[0];
            diff = diff.min(self.starting_diff);
            self.starting_dts += diff / (DTSGEN_REORDER_MAX as VlcTick);
            dts = self.starting_dts;
        }

        dts
    }
}

/// Output sink abstraction corresponding to `struct vlc_rtp_es` (`vlc_rtp_es_send`).
pub trait RtpEsSink {
    /// Sends a packetized elementary stream frame downstream.
    fn send(&mut self, block: VlcFrame);
}

/// Stateful packetizer abstraction corresponding to `decoder_t::pf_packetize`.
pub trait H26xPacketizer {
    /// Consumes an optional input block and emits the next packetized output frame, if any.
    ///
    /// When `block` is `None`, drains any buffered frames from the packetizer.
    fn packetize(&mut self, block: &mut Option<VlcFrame>) -> Option<VlcFrame>;
}

/// RTP H.26x depacketizer state (`struct rtp_h26x_sys`).
pub struct RtpH26xSys {
    pub flags: u32,
    pub pts: VlcTick,
    pub packets: Vec<VlcFrame>,
    pub xps: Option<VlcFrame>,
    pub es: Option<Box<dyn RtpEsSink>>,
    pub packetizer: Option<Box<dyn H26xPacketizer>>,
    pub dtsgen: DtsGen,
}

impl Default for RtpH26xSys {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for RtpH26xSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RtpH26xSys")
            .field("flags", &self.flags)
            .field("pts", &self.pts)
            .field("packets_len", &self.packets.len())
            .field("has_xps", &self.xps.is_some())
            .field("has_es", &self.es.is_some())
            .field("has_packetizer", &self.packetizer.is_some())
            .field("dtsgen", &self.dtsgen)
            .finish()
    }
}

impl RtpH26xSys {
    /// Creates an initialized `RtpH26xSys` state (`rtp_h26x_init`).
    pub fn new() -> Self {
        Self {
            flags: 0,
            pts: VLC_TICK_INVALID,
            packets: Vec::new(),
            xps: None,
            es: None,
            packetizer: None,
            dtsgen: DtsGen::new(),
        }
    }

    /// Resets all fields to their initial defaults (`rtp_h26x_init`).
    pub fn init(&mut self) {
        self.flags = 0;
        self.pts = VLC_TICK_INVALID;
        self.packets.clear();
        self.xps = None;
        self.es = None;
        self.packetizer = None;
        self.dtsgen.init();
    }

    /// Releases queued packets and parameter-set blocks (`rtp_h26x_clear`).
    pub fn clear(&mut self) {
        self.packets.clear();
        self.xps = None;
    }

    /// Appends a packet fragment to the pending packet chain.
    pub fn push_packet(&mut self, packet: VlcFrame) {
        self.packets.push(packet);
    }
}

/// Clears queued packets and XPS data in `sys` (`rtp_h26x_clear`).
pub fn rtp_h26x_clear(sys: &mut RtpH26xSys) {
    sys.clear();
}

/// Initializes `sys` to default state (`rtp_h26x_init`).
pub fn rtp_h26x_init(sys: &mut RtpH26xSys) {
    sys.init();
}

/// Decodes a Base64 string into binary bytes, stopping at the first non-Base64 character
/// (matching VLC's `vlc_b64_decode_binary`).
pub fn vlc_b64_decode_binary(src: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity((src.len() * 3) / 4);
    let mut prev: u8 = 0;
    let mut shift: u8 = 0;

    for &b in src.as_bytes() {
        let cur = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => break,
        };

        if shift != 0 {
            out.push((prev << shift) | (cur >> (6 - shift)));
        }

        prev = cur;
        shift = (shift + 2) & 7;
    }

    out
}

/// Extracts comma-separated Base64-encoded parameter sets from `psz64` up to `end`
/// (or the entire slice if `end` is `None`), invoking `output` for each decoded NAL unit
/// (`h26x_extractbase64xps`).
pub fn h26x_extract_base64_xps<F>(psz64: &str, end: Option<usize>, mut output: F)
where
    F: FnMut(Vec<u8>),
{
    let region = match end {
        Some(idx) => &psz64[..idx.min(psz64.len())],
        None => psz64,
    };

    let mut rest = region;
    loop {
        rest = rest.trim_start_matches(' ');
        let decoded = vlc_b64_decode_binary(rest);
        output(decoded);
        match rest.find(',') {
            Some(comma_idx) => {
                rest = &rest[comma_idx + 1..];
                if rest.is_empty() {
                    break;
                }
            }
            None => break,
        }
    }
}

/// Prepends either a 4-byte Annex-B start code (`[0, 0, 0, 1]`) or a 4-byte big-endian
/// NAL length prefix to `block` (`h26x_wrap_prefix`).
pub fn h26x_wrap_prefix(mut block: VlcFrame, annexb: bool) -> VlcFrame {
    let payload_len = block.data.len();
    let prefix = if annexb {
        ANNEXB_HEADER
    } else {
        (payload_len as u32).to_be_bytes()
    };
    let mut new_data = Vec::with_capacity(4 + payload_len);
    new_data.extend_from_slice(&prefix);
    new_data.extend_from_slice(&block.data);
    block.data = new_data;
    block
}

/// Wraps a decoded parameter-set payload with an Annex-B start code and appends it to `chain`
/// (`h26x_add_xps`).
pub fn h26x_add_xps(chain: &mut Vec<VlcFrame>, xps: Vec<u8>) {
    let frame = h26x_wrap_prefix(VlcFrame::new(xps), true);
    chain.push(frame);
}

/// Gathers a chain of frames into a single contiguous `VlcFrame` (`block_ChainGather`).
pub fn block_chain_gather(chain: Vec<VlcFrame>) -> Option<VlcFrame> {
    let mut iter = chain.into_iter();
    let mut first = iter.next()?;
    let extra_len: usize = iter.as_slice().iter().map(|f| f.data.len()).sum();
    if extra_len > 0 {
        first.data.reserve(extra_len);
        for frame in iter {
            first.data.extend_from_slice(&frame.data);
        }
    }
    Some(first)
}

/// Parses Base64-encoded parameter sets (up to `;`) into a single Annex-B extradata frame
/// (`h26x_fillextradata`).
pub fn h26x_fill_extradata(psz: &str) -> Option<VlcFrame> {
    let mut chain = Vec::new();
    let end = psz.find(';');
    h26x_extract_base64_xps(psz, end, |xps| h26x_add_xps(&mut chain, xps));
    block_chain_gather(chain)
}

/// Outputs a frame through the packetizer, DTS rebuilder, and RTP ES sink (`h26x_output`).
pub fn h26x_output(
    sys: &mut RtpH26xSys,
    block: Option<VlcFrame>,
    pts: VlcTick,
    pcr: bool,
    au_end: bool,
) {
    let Some(mut block) = block else {
        return;
    };

    if let Some(xps) = sys.xps.take() {
        h26x_output(sys, Some(xps), pts, pcr, false);
    }

    if (block.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
        sys.dtsgen.resync();
    }

    block.pts = pts;
    block.dts = VLC_TICK_INVALID;
    if au_end {
        block.flags |= BLOCK_FLAG_AU_END;
    }

    let mut pending = Some(block);
    let iterations = if au_end { 2 } else { 1 };
    for _ in 0..iterations {
        loop {
            let next_out = match sys.packetizer.as_mut() {
                Some(packetizer) => packetizer.packetize(&mut pending),
                None => None,
            };
            let Some(mut out_frame) = next_out else {
                break;
            };
            sys.dtsgen.add_next_pts(out_frame.pts);
            out_frame.dts = sys.dtsgen.get_dts();
            if let Some(es) = sys.es.as_mut() {
                es.send(out_frame);
            }
        }
        pending = None;
    }
}

/// Gathers pending fragmented packets, prepends the NAL prefix, and outputs them
/// (`h26x_output_blocks`).
pub fn h26x_output_blocks(sys: &mut RtpH26xSys, annexb: bool) {
    if sys.packets.is_empty() {
        return;
    }
    let packets = std::mem::take(&mut sys.packets);
    let Some(out) = block_chain_gather(packets) else {
        return;
    };
    let out = h26x_wrap_prefix(out, annexb);
    let pts = sys.pts;
    h26x_output(sys, Some(out), pts, true, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct VecSink {
        sent: Rc<RefCell<Vec<VlcFrame>>>,
    }

    impl RtpEsSink for VecSink {
        fn send(&mut self, block: VlcFrame) {
            self.sent.borrow_mut().push(block);
        }
    }

    struct MockAuPacketizer {
        buffered: VecDeque<VlcFrame>,
    }

    impl MockAuPacketizer {
        fn new() -> Self {
            Self {
                buffered: VecDeque::new(),
            }
        }
    }

    impl H26xPacketizer for MockAuPacketizer {
        fn packetize(&mut self, block: &mut Option<VlcFrame>) -> Option<VlcFrame> {
            if let Some(input) = block.take() {
                // Hold AU_END frames until drain pass to test the drain loop.
                if (input.flags & BLOCK_FLAG_AU_END) != 0 {
                    self.buffered.push_back(input);
                    return None;
                }
                return Some(input);
            }
            self.buffered.pop_front()
        }
    }

    #[test]
    fn test_wrap_prefix_annexb_and_length() {
        let mut frame = VlcFrame::new(vec![0x65, 0x88, 0x84]);
        frame.pts = 42_000;
        frame.flags = 0x10;

        let annexb = h26x_wrap_prefix(frame.clone(), true);
        assert_eq!(annexb.data, vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84]);
        assert_eq!(annexb.pts, 42_000);
        assert_eq!(annexb.flags, 0x10);

        let avcc = h26x_wrap_prefix(frame, false);
        assert_eq!(avcc.data, vec![0x00, 0x00, 0x00, 0x03, 0x65, 0x88, 0x84]);
    }

    #[test]
    fn test_fill_extradata_base64_xps() {
        // "Z0IA" -> [0x67, 0x42, 0x00], "aM4G" -> [0x68, 0xCE, 0x06]
        let fmtp = "Z0IA, aM4G;packetization-mode=1";
        let extra = h26x_fill_extradata(fmtp).expect("extradata should be produced");
        assert_eq!(
            extra.data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00,
                0x00, 0x00, 0x00, 0x01, 0x68, 0xCE, 0x06,
            ]
        );

        let no_semi = h26x_fill_extradata("Z0IA,aM4G").expect("without semicolon");
        assert_eq!(no_semi.data, extra.data);
    }

    #[test]
    fn test_dtsgen_monotonic_and_reordered() {
        let mut dtsgen = DtsGen::new();
        let pts_seq = [
            vlc_tick_from_ms(1000),
            vlc_tick_from_ms(1080),
            vlc_tick_from_ms(1120),
            vlc_tick_from_ms(1040),
            vlc_tick_from_ms(1160),
            vlc_tick_from_ms(1200),
            vlc_tick_from_ms(1240),
        ];

        let mut prev_dts = VLC_TICK_INVALID;
        for &pts in &pts_seq {
            dtsgen.add_next_pts(pts);
            let dts = dtsgen.get_dts();
            assert!(dts >= VLC_TICK_0);
            assert!(dts >= prev_dts, "dts went backwards: {dts} < {prev_dts}");
            assert!(dts <= pts, "dts exceeded pts: {dts} > {pts}");
            prev_dts = dts;
        }
        assert!(dtsgen.reorder_depth >= 1);

        dtsgen.resync();
        assert_eq!(dtsgen.count, 0);
        assert_eq!(dtsgen.reorder_depth, 0);
    }

    #[test]
    fn test_h26x_output_xps_and_au_end_drain() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut sys = RtpH26xSys::new();
        sys.es = Some(Box::new(VecSink {
            sent: Rc::clone(&sent),
        }));
        sys.packetizer = Some(Box::new(MockAuPacketizer::new()));
        sys.xps = Some(VlcFrame::new(vec![0, 0, 0, 1, 0x67, 0x42]));

        let mut frame = VlcFrame::new(vec![0, 0, 0, 1, 0x65, 0x88]);
        frame.flags = BLOCK_FLAG_DISCONTINUITY;

        h26x_output(&mut sys, Some(frame), vlc_tick_from_ms(500), true, true);

        assert!(sys.xps.is_none());
        let out = sent.borrow();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data, vec![0, 0, 0, 1, 0x67, 0x42]);
        assert_eq!(out[0].flags & BLOCK_FLAG_AU_END, 0);
        assert_eq!(out[0].pts, vlc_tick_from_ms(500));
        assert!(out[0].dts >= VLC_TICK_0);

        assert_eq!(out[1].data, vec![0, 0, 0, 1, 0x65, 0x88]);
        assert_ne!(out[1].flags & BLOCK_FLAG_AU_END, 0);
        assert_eq!(out[1].pts, vlc_tick_from_ms(500));
        assert!(out[1].dts >= out[0].dts);
    }

    #[test]
    fn test_h26x_output_blocks_and_clear() {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let mut sys = RtpH26xSys::new();
        sys.es = Some(Box::new(VecSink {
            sent: Rc::clone(&sent),
        }));
        sys.packetizer = Some(Box::new(MockAuPacketizer::new()));
        sys.pts = vlc_tick_from_ms(250);
        sys.push_packet(VlcFrame::new(vec![0x41, 0x9A]));
        sys.push_packet(VlcFrame::new(vec![0x01, 0x02]));

        h26x_output_blocks(&mut sys, true);
        assert!(sys.packets.is_empty());
        {
            let out = sent.borrow();
            assert_eq!(out.len(), 1);
            assert_eq!(out[0].data, vec![0, 0, 0, 1, 0x41, 0x9A, 0x01, 0x02]);
            assert_eq!(out[0].pts, vlc_tick_from_ms(250));
        }

        sys.push_packet(VlcFrame::new(vec![0xAA]));
        sys.xps = Some(VlcFrame::new(vec![0xBB]));
        rtp_h26x_clear(&mut sys);
        assert!(sys.packets.is_empty());
        assert!(sys.xps.is_none());
    }
}
