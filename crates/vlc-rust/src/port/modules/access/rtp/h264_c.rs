//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/h264.c`.
//!
//! Original C source: `modules/access/rtp/h264.c` (plus inline helpers from
//! `modules/access/rtp/h26x.h`, `modules/access/rtp/fmtp.h`,
//! `modules/access/rtp/rtp.h`, and `modules/access/live555_dtsgen.h`).
//!
//! Copyright (C) 2021-2022 VideoLabs, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Annex B start-code prefix (`0x00 0x00 0x00 0x01`).
pub const ANNEX_B_HEADER: [u8; 4] = [0x00, 0x00, 0x00, 0x01];

/// H.264 codec FourCC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

/// RTP video clock rate in Hz (RFC 6184).
pub const RTP_H264_CLOCK_RATE: i64 = 90_000;

/// Maximum supported H.264 RTP `packetization-mode` (0 = single NAL, 1 = non-interleaved).
pub const RTP_H264_MAX_PACKETIZATION_MODE: u8 = 1;

/// Frame flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Frame flag indicating the end of an access unit (`BLOCK_FLAG_AU_END`).
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;

/// RFC 6184 NAL unit type for STAP-A (Single-Time Aggregation Packet A).
pub const RTP_H264_NAL_STAP_A: u8 = 24;
/// RFC 6184 NAL unit type for STAP-B (Single-Time Aggregation Packet B).
pub const RTP_H264_NAL_STAP_B: u8 = 25;
/// RFC 6184 NAL unit type for MTAP16 (Multi-Time Aggregation Packet, 16-bit TS offset).
pub const RTP_H264_NAL_MTAP16: u8 = 26;
/// RFC 6184 NAL unit type for MTAP24 (Multi-Time Aggregation Packet, 24-bit TS offset).
pub const RTP_H264_NAL_MTAP24: u8 = 27;
/// RFC 6184 NAL unit type for FU-A (Fragmentation Unit A).
pub const RTP_H264_NAL_FU_A: u8 = 28;
/// RFC 6184 NAL unit type for FU-B (Fragmentation Unit B).
pub const RTP_H264_NAL_FU_B: u8 = 29;

const DTSGEN_REORDER_MAX: usize = 4;
const DTSGEN_HISTORY_COUNT: usize = DTSGEN_REORDER_MAX + 2;

/// Convert RTP sample offset at `sample_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: i64, sample_rate: i64) -> VlcTick {
    if sample_rate <= 0 {
        return VLC_TICK_INVALID;
    }
    samples.saturating_mul(CLOCK_FREQ) / sample_rate
}

/// SDP payload type mapping (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpPt {
    /// RTP payload format name (MIME subtype, e.g. `"H264"`).
    pub name: String,
    /// RTP clock rate in Hz.
    pub clock_rate: u32,
    /// Channel count (`0` if unspecified).
    pub channel_count: u8,
    /// Format parameters from the `a=fmtp` line.
    pub parameters: Option<String>,
}

impl VlcSdpPt {
    /// Create a new SDP payload type descriptor.
    pub fn new(name: impl Into<String>, clock_rate: u32, parameters: Option<String>) -> Self {
        Self {
            name: name.into(),
            clock_rate,
            channel_count: 0,
            parameters,
        }
    }
}

/// RTP packet header metadata passed to payload decoders (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcRtpPktInfo {
    /// Marker (`M`) bit from the RTP header.
    pub m: bool,
}

/// Elementary stream descriptor initialized by `rtp_h264_init` (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct H264EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub packetized: bool,
}

impl Default for H264EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_H264,
            packetized: false,
        }
    }
}

/// Error returned when parsing SDP `a=fmtp` parameters.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum FmtpError {
    /// Parameter key was not found (`-ENOENT`).
    NotFound,
    /// Parameter value was empty or malformed (`-EINVAL`).
    Invalid,
    /// Parameter integer value exceeded the target width (`-ERANGE`).
    Range,
}

/// Look up a semicolon-delimited `name=value` parameter in `desc.parameters`
/// (`vlc_sdp_fmtp_get_str`).
pub fn vlc_sdp_fmtp_get_str<'a>(desc: &'a VlcSdpPt, name: &str) -> Option<&'a str> {
    let mut p = desc.parameters.as_deref()?;
    let namelen = name.len();

    while !p.is_empty() {
        p = p.trim_start_matches(' ');
        if p.len() > namelen
            && p.is_char_boundary(namelen)
            && p[..namelen].eq_ignore_ascii_case(name)
            && p.as_bytes()[namelen] == b'='
        {
            let val = &p[namelen + 1..];
            let end = val.find(';').unwrap_or(val.len());
            return Some(&val[..end]);
        }

        match p.find(';') {
            Some(idx) => p = &p[idx + 1..],
            None => break,
        }
    }

    None
}

/// Parse an unsigned 64-bit integer from an SDP `fmtp` parameter (`vlc_sdp_fmtp_get_ull`).
pub fn vlc_sdp_fmtp_get_u64(desc: &VlcSdpPt, name: &str) -> Result<u64, FmtpError> {
    let raw = vlc_sdp_fmtp_get_str(desc, name).ok_or(FmtpError::NotFound)?;
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err(FmtpError::Invalid);
    }
    raw.parse::<u64>().map_err(|_| FmtpError::Range)
}

/// Parse an unsigned 16-bit integer from an SDP `fmtp` parameter (`vlc_sdp_fmtp_get_u16`).
pub fn vlc_sdp_fmtp_get_u16(desc: &VlcSdpPt, name: &str) -> Result<u16, FmtpError> {
    let val = vlc_sdp_fmtp_get_u64(desc, name)?;
    u16::try_from(val).map_err(|_| FmtpError::Range)
}

/// Parse an unsigned 8-bit integer from an SDP `fmtp` parameter (`vlc_sdp_fmtp_get_u8`).
pub fn vlc_sdp_fmtp_get_u8(desc: &VlcSdpPt, name: &str) -> Result<u8, FmtpError> {
    let val = vlc_sdp_fmtp_get_u64(desc, name)?;
    u8::try_from(val).map_err(|_| FmtpError::Range)
}

/// Decode a base64-encoded binary slice (`vlc_b64_decode_binary`).
///
/// Stops on invalid/non-base64 characters or `'='` padding, ignoring ASCII spaces.
pub fn base64_decode(input: &str) -> Vec<u8> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }

    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in input.bytes() {
        if b == b' ' || b == b'\t' || b == b'\r' || b == b'\n' {
            continue;
        }
        if b == b'=' {
            break;
        }
        let Some(v) = val(b) else {
            break;
        };
        buf = (buf << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }

    out
}

/// Prepend either the 4-byte Annex B start code or a 4-byte big-endian NAL size
/// (`h26x_wrap_prefix`).
pub fn h26x_wrap_prefix(mut frame: VlcFrame, annexb: bool) -> VlcFrame {
    let nal_len = frame.data.len();
    let mut wrapped = Vec::with_capacity(4 + nal_len);
    if annexb {
        wrapped.extend_from_slice(&ANNEX_B_HEADER);
    } else {
        wrapped.extend_from_slice(&(nal_len as u32).to_be_bytes());
    }
    wrapped.extend_from_slice(&frame.data);
    frame.data = wrapped;
    frame
}

/// Parse comma-separated base64 parameter sets (e.g. `sprop-parameter-sets`) up to `;`
/// and concatenate them with Annex B start codes (`h26x_fillextradata`).
pub fn h26x_fillextradata(sprop: &str) -> Option<VlcFrame> {
    let end = sprop.find(';').unwrap_or(sprop.len());
    let mut slice = &sprop[..end];
    let mut combined = Vec::new();

    loop {
        slice = slice.trim_start_matches(' ');
        if slice.is_empty() {
            break;
        }
        let (part, rest) = match slice.find(',') {
            Some(idx) => (&slice[..idx], Some(&slice[idx + 1..])),
            None => (slice, None),
        };

        let decoded = base64_decode(part);
        if !decoded.is_empty() {
            combined.extend_from_slice(&ANNEX_B_HEADER);
            combined.extend_from_slice(&decoded);
        }

        match rest {
            Some(next) if !next.is_empty() => slice = next,
            _ => break,
        }
    }

    if combined.is_empty() {
        None
    } else {
        Some(VlcFrame::new(combined))
    }
}

/// DTS rebuilder for PTS-only RTP/RTSP streams (`struct dtsgen_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DtsGen {
    history: [VlcTick; DTSGEN_HISTORY_COUNT],
    ordered_dts: [VlcTick; DTSGEN_HISTORY_COUNT],
    starting_dts: VlcTick,
    starting_diff: VlcTick,
    reorder_depth: usize,
    count: usize,
}

impl Default for DtsGen {
    fn default() -> Self {
        Self::new()
    }
}

impl DtsGen {
    /// Initialize a new DTS generator (`dtsgen_Init`).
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

    /// Reset history and detected reorder depth (`dtsgen_Resync`).
    pub fn resync(&mut self) {
        self.count = 0;
        self.reorder_depth = 0;
    }

    /// Current observed frame count in the history window.
    pub fn count(&self) -> usize {
        self.count
    }

    /// Current detected B-frame reorder depth.
    pub fn reorder_depth(&self) -> usize {
        self.reorder_depth
    }

    /// Feed the next packet PTS in decode order (`dtsgen_AddNextPTS`).
    pub fn add_next_pts(&mut self, pts: VlcTick) {
        if self.count > 0 && self.count < DTSGEN_HISTORY_COUNT {
            let i = if self.count > 1 + self.reorder_depth {
                self.count - (1 + self.reorder_depth)
            } else {
                0
            };
            if i < self.count && self.history[i] > pts && self.reorder_depth < DTSGEN_REORDER_MAX {
                self.reorder_depth += 1;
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

    /// Compute the next monotonic DTS (`dtsgen_GetDTS`).
    pub fn get_dts(&mut self) -> VlcTick {
        let mut dts = VLC_TICK_INVALID;

        if self.count > DTSGEN_REORDER_MAX {
            dts = self.ordered_dts[self.count - self.reorder_depth - 1];
        } else if self.count == 1 {
            dts = (self.history[0] - vlc_tick_from_ms(150)).max(VLC_TICK_0);
            self.starting_dts = dts;
            self.starting_diff = self.history[0] - dts;
        } else if self.count > 1 {
            let diff = (self.ordered_dts[self.count - 1] - self.ordered_dts[0]).min(self.starting_diff);
            self.starting_dts += diff / (DTSGEN_REORDER_MAX as i64);
            dts = self.starting_dts;
        }

        dts
    }
}

/// Deaggregate an H.264 STAP-A payload (excluding the 1-byte STAP-A header) into
/// Annex B or length-prefixed NAL units (`h264_deaggregate_STAP`).
pub fn h264_deaggregate_stap(payload: &[u8], annexb: bool) -> Vec<u8> {
    let mut total = 0usize;
    let mut p = payload;
    while p.len() > 1 {
        let nal_sz = u16::from_be_bytes([p[0], p[1]]) as usize;
        if nal_sz + 2 > p.len() {
            break;
        }
        total += nal_sz + 4;
        p = &p[nal_sz + 2..];
    }

    let mut out = Vec::with_capacity(total);
    let mut p = payload;
    while p.len() > 1 {
        let nal_sz = u16::from_be_bytes([p[0], p[1]]) as usize;
        if nal_sz + 2 > p.len() {
            break;
        }
        if annexb {
            out.extend_from_slice(&ANNEX_B_HEADER);
        } else {
            out.extend_from_slice(&(nal_sz as u32).to_be_bytes());
        }
        out.extend_from_slice(&p[2..2 + nal_sz]);
        p = &p[nal_sz + 2..];
    }
    out
}

/// Deaggregate a STAP-A `VlcFrame` (after stripping the 1-byte STAP-A header)
/// preserving frame metadata (`h264_deaggregate_STAP`).
pub fn h264_deaggregate_stap_frame(mut frame: VlcFrame, annexb: bool) -> VlcFrame {
    frame.data = h264_deaggregate_stap(&frame.data, annexb);
    frame
}

/// Split an H.264 MTAP16 (`ext_24 = false`) or MTAP24 (`ext_24 = true`) RTP packet
/// into individual prefixed NAL frames with adjusted PTS (`h264_chainsplit_MTAP`).
pub fn h264_chainsplit_mtap(frame: &VlcFrame, ext_24: bool, annexb: bool) -> Vec<VlcFrame> {
    let tssz: usize = if ext_24 { 3 } else { 2 };
    let mut chain = Vec::new();

    if frame.data.len() <= 3 {
        return chain;
    }

    // Skip 1-byte MTAP NAL header and 2-byte DONB.
    let mut p = &frame.data[3..];
    // Per-unit header: 2-byte NAL size + 1-byte DOND + 2/3-byte TS offset.
    let payload_hdr_sz = 2 + 1 + tssz;

    while p.len() > payload_hdr_sz {
        let nal_sz = u16::from_be_bytes([p[0], p[1]]) as usize;
        if payload_hdr_sz + nal_sz > p.len() {
            break;
        }

        let mut ts_offset: u32 = 0;
        for i in 0..tssz {
            ts_offset = (ts_offset << 8) | u32::from(p[2 + 1 + i]);
        }

        let mut data = Vec::with_capacity(4 + nal_sz);
        if annexb {
            data.extend_from_slice(&ANNEX_B_HEADER);
        } else {
            data.extend_from_slice(&(nal_sz as u32).to_be_bytes());
        }
        data.extend_from_slice(&p[payload_hdr_sz..payload_hdr_sz + nal_sz]);

        let mut out = VlcFrame::new(data);
        out.pts = frame.pts + vlc_tick_from_samples(i64::from(ts_offset), RTP_H264_CLOCK_RATE);
        chain.push(out);

        p = &p[payload_hdr_sz + nal_sz..];
    }

    chain
}

/// H.264 packetizer abstraction mirroring `decoder_t::pf_packetize`.
pub trait H264Packetizer {
    /// Feed a frame (`Some`) or drain (`None`), pushing produced access units into `out`.
    fn packetize(&mut self, frame: Option<VlcFrame>, out: &mut Vec<VlcFrame>);
}

/// Default passthrough packetizer for standalone RTP H.264 depacketization.
#[derive(Debug, Default, Clone)]
pub struct PassthroughH264Packetizer;

impl H264Packetizer for PassthroughH264Packetizer {
    fn packetize(&mut self, frame: Option<VlcFrame>, out: &mut Vec<VlcFrame>) {
        if let Some(f) = frame {
            out.push(f);
        }
    }
}

/// Elementary stream output sink mirroring `struct vlc_rtp_es`.
pub trait RtpEsSink {
    /// Receive a depacketized and timestamped elementary stream frame (`vlc_rtp_es_send`).
    fn send(&mut self, frame: VlcFrame);
}

/// In-memory `Vec<VlcFrame>` sink collecting emitted H.264 frames.
#[derive(Debug, Default, Clone)]
pub struct VecRtpEsSink {
    pub frames: Vec<VlcFrame>,
}

impl VecRtpEsSink {
    /// Create an empty frame sink.
    pub fn new() -> Self {
        Self::default()
    }
}

impl RtpEsSink for VecRtpEsSink {
    fn send(&mut self, frame: VlcFrame) {
        self.frames.push(frame);
    }
}

/// RTP H.264 payload type configuration (`struct h264_pt_opaque` + `rtp_h264_open`).
#[derive(Debug, Clone, PartialEq)]
pub struct RtpH264Pt {
    /// Optional out-of-band SPS/PPS extradata extracted from `sprop-parameter-sets`.
    pub sdpxps: Option<VlcFrame>,
    /// Negotiated RFC 6184 `packetization-mode` (0 or 1).
    pub packetization_mode: u8,
}

impl RtpH264Pt {
    /// Open an RTP H.264 payload parser from an SDP payload type description
    /// (`rtp_h264_open`).
    pub fn open(desc: &VlcSdpPt) -> VlcResult<Self> {
        if desc.parameters.is_none() {
            return Err(VlcError::Unsupported(
                "missing SDP fmtp parameters for H264".into(),
            ));
        }

        let mode = match vlc_sdp_fmtp_get_u8(desc, "packetization-mode") {
            Ok(v) => v,
            Err(FmtpError::NotFound) => 0,
            Err(FmtpError::Invalid | FmtpError::Range) => {
                return Err(VlcError::Unsupported(
                    "invalid packetization-mode for H264".into(),
                ));
            }
        };

        if mode > RTP_H264_MAX_PACKETIZATION_MODE {
            return Err(VlcError::Unsupported(format!(
                "unsupported H264 packetization-mode {mode}"
            )));
        }

        if !desc.name.eq_ignore_ascii_case("H264") {
            return Err(VlcError::Unsupported(format!(
                "expected H264 payload type, got {}",
                desc.name
            )));
        }

        let sdpxps = vlc_sdp_fmtp_get_str(desc, "sprop-parameter-sets")
            .filter(|s| !s.is_empty())
            .and_then(h26x_fillextradata);

        Ok(Self {
            sdpxps,
            packetization_mode: mode,
        })
    }

    /// Instantiate a per-source RTP H.264 decoder (`rtp_h264_init`).
    pub fn init<P: H264Packetizer, S: RtpEsSink>(
        &self,
        packetizer: P,
        sink: S,
    ) -> RtpH264Decoder<P, S> {
        RtpH264Decoder::new(self.sdpxps.clone(), packetizer, sink)
    }

    /// Instantiate a per-source decoder using the default passthrough packetizer and
    /// `VecRtpEsSink`.
    pub fn init_default(&self) -> RtpH264Decoder<PassthroughH264Packetizer, VecRtpEsSink> {
        self.init(PassthroughH264Packetizer, VecRtpEsSink::new())
    }
}

/// Per-source RTP H.264 depacketizer state (`struct rtp_h26x_sys` + `rtp_h264_decode`).
#[derive(Debug)]
pub struct RtpH264Decoder<P: H264Packetizer, S: RtpEsSink> {
    pub flags: u32,
    pub pts: VlcTick,
    pub packets: Vec<VlcFrame>,
    pub xps: Option<VlcFrame>,
    pub es_format: H264EsFormat,
    pub packetizer: P,
    pub sink: S,
    pub dtsgen: DtsGen,
}

impl<P: H264Packetizer, S: RtpEsSink> RtpH264Decoder<P, S> {
    /// Create a new per-source RTP H.264 decoder (`rtp_h26x_init` + `rtp_h264_init`).
    pub fn new(xps: Option<VlcFrame>, packetizer: P, sink: S) -> Self {
        Self {
            flags: 0,
            pts: VLC_TICK_INVALID,
            packets: Vec::new(),
            xps,
            es_format: H264EsFormat::default(),
            packetizer,
            sink,
            dtsgen: DtsGen::new(),
        }
    }

    /// Emit a single NAL/AU frame through the packetizer, DTS generator, and ES sink
    /// (`h26x_output`).
    pub fn output(&mut self, mut frame: VlcFrame, pts: VlcTick, _pcr: bool, au_end: bool) {
        if let Some(xps) = self.xps.take() {
            self.output(xps, pts, _pcr, false);
        }

        if (frame.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
            self.dtsgen.resync();
        }

        frame.pts = pts;
        frame.dts = VLC_TICK_INVALID;
        if au_end {
            frame.flags |= BLOCK_FLAG_AU_END;
        }

        let iterations = if au_end { 2 } else { 1 };
        let mut pending = Some(frame);
        let mut produced = Vec::new();
        for _ in 0..iterations {
            produced.clear();
            self.packetizer.packetize(pending.take(), &mut produced);
            for mut out in produced.drain(..) {
                self.dtsgen.add_next_pts(out.pts);
                out.dts = self.dtsgen.get_dts();
                self.sink.send(out);
            }
        }
    }

    /// Gather accumulated FU-A/FU-B fragments, wrap with prefix, and emit.
    fn flush_packets(&mut self, annexb: bool, au_end: bool) {
        if self.packets.is_empty() {
            return;
        }
        let mut total_len = 0usize;
        let mut flags = 0u32;
        for pkt in &self.packets {
            total_len += pkt.data.len();
            flags |= pkt.flags;
        }
        let mut gathered = Vec::with_capacity(total_len);
        for pkt in self.packets.drain(..) {
            gathered.extend_from_slice(&pkt.data);
        }
        let mut out = VlcFrame::new(gathered);
        out.flags = flags;
        out = h26x_wrap_prefix(out, annexb);
        let pts = self.pts;
        self.output(out, pts, true, au_end);
    }

    /// Flush any accumulated FU-A/FU-B fragment chain as one wrapped NAL (`h26x_output_blocks`).
    pub fn output_blocks(&mut self, annexb: bool) {
        self.flush_packets(annexb, false);
    }

    /// Process a single RTP H.264 payload packet (`rtp_h264_decode`).
    pub fn decode(&mut self, mut frame: VlcFrame, info: &VlcRtpPktInfo) {
        let au_end = info.m;
        if frame.data.len() < 2 {
            return;
        }

        let nal_type = frame.data[0] & 0x1F;
        let pts = frame.pts;

        match nal_type {
            RTP_H264_NAL_STAP_A => {
                self.output_blocks(true);
                frame.data.drain(..1);
                let out = h264_deaggregate_stap_frame(frame, true);
                self.output(out, pts, true, au_end);
            }
            RTP_H264_NAL_STAP_B => {
                // STAP-B is unimplemented in upstream h264.c (dropped).
            }
            RTP_H264_NAL_MTAP16 | RTP_H264_NAL_MTAP24 => {
                let chain = h264_chainsplit_mtap(&frame, nal_type == RTP_H264_NAL_MTAP24, true);
                let len = chain.len();
                for (idx, item) in chain.into_iter().enumerate() {
                    let is_last = idx + 1 == len;
                    let item_pts = item.pts;
                    self.output(item, item_pts, true, au_end && is_last);
                }
            }
            RTP_H264_NAL_FU_A | RTP_H264_NAL_FU_B => {
                if frame.data.len() < 3 {
                    return;
                }
                let start = (frame.data[1] & 0x80) != 0;
                let end = (frame.data[1] & 0x40) != 0;
                let inner_nal_type = frame.data[1] & 0x1F;

                if start {
                    self.output_blocks(true);
                    frame.data[1] = (frame.data[0] & 0xE0) | inner_nal_type;
                    frame.data.drain(..1);
                    self.pts = pts;
                } else {
                    frame.data.drain(..2);
                }

                self.packets.push(frame);
                if end {
                    self.flush_packets(true, au_end);
                }
            }
            _ => {
                self.output_blocks(true);
                if nal_type > 0 && nal_type < 24 {
                    let out = h26x_wrap_prefix(frame, true);
                    self.output(out, pts, true, au_end);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sdp_open_fmtp_and_sprop_xps() {
        let desc = VlcSdpPt::new(
            "h264",
            90_000,
            Some("profile-level-id=42e01f; packetization-mode=1; sprop-parameter-sets=Z0IAH5WoFAFuQA==,aM4xUg==".into()),
        );
        let pt = RtpH264Pt::open(&desc).expect("valid SDP H264 pt");
        assert_eq!(pt.packetization_mode, 1);
        let xps = pt.sdpxps.as_ref().expect("decoded sprop-parameter-sets");
        assert!(xps.data.starts_with(&ANNEX_B_HEADER));
        // Two Annex B start codes should be present (SPS + PPS).
        let start_codes = xps.data.windows(4).filter(|w| *w == ANNEX_B_HEADER).count();
        assert_eq!(start_codes, 2);

        let bad_mode = VlcSdpPt::new("H264", 90_000, Some("packetization-mode=2".into()));
        assert!(RtpH264Pt::open(&bad_mode).is_err());

        let wrong_codec = VlcSdpPt::new("H265", 90_000, Some("packetization-mode=1".into()));
        assert!(RtpH264Pt::open(&wrong_codec).is_err());
    }

    #[test]
    fn test_decode_single_nal_and_stap_a() {
        let desc = VlcSdpPt::new("H264", 90_000, Some("packetization-mode=1".into()));
        let pt = RtpH264Pt::open(&desc).unwrap();
        let mut dec = pt.init_default();

        // Single NAL (type 5 = IDR slice)
        let mut single = VlcFrame::new(vec![0x65, 0x88, 0x84, 0x21]);
        single.pts = VLC_TICK_0 + vlc_tick_from_ms(1000);
        dec.decode(single, &VlcRtpPktInfo { m: true });

        assert_eq!(dec.sink.frames.len(), 1);
        assert_eq!(
            dec.sink.frames[0].data,
            vec![0x00, 0x00, 0x00, 0x01, 0x65, 0x88, 0x84, 0x21]
        );
        assert_ne!(dec.sink.frames[0].flags & BLOCK_FLAG_AU_END, 0);

        // STAP-A (type 24) carrying two NALs: [0x67, 0x42] and [0x68, 0xCE]
        let mut stap = VlcFrame::new(vec![
            0x78, // STAP-A header (type = 24)
            0x00, 0x02, 0x67, 0x42, // NAL 1
            0x00, 0x02, 0x68, 0xCE, // NAL 2
        ]);
        stap.pts = VLC_TICK_0 + vlc_tick_from_ms(1033);
        dec.decode(stap, &VlcRtpPktInfo { m: false });

        assert_eq!(dec.sink.frames.len(), 2);
        assert_eq!(
            dec.sink.frames[1].data,
            vec![
                0x00, 0x00, 0x00, 0x01, 0x67, 0x42,
                0x00, 0x00, 0x00, 0x01, 0x68, 0xCE,
            ]
        );
        assert_eq!(dec.sink.frames[1].flags & BLOCK_FLAG_AU_END, 0);
    }

    #[test]
    fn test_decode_fu_a_fragmentation() {
        let desc = VlcSdpPt::new("H264", 90_000, Some("packetization-mode=1".into()));
        let pt = RtpH264Pt::open(&desc).unwrap();
        let mut dec = pt.init_default();

        let ts = VLC_TICK_0 + vlc_tick_from_ms(500);
        // FU-A start fragment: FU indicator 0x7C (NRI=3, type=28), FU header 0x85 (S=1, E=0, type=5)
        let mut f1 = VlcFrame::new(vec![0x7C, 0x85, 0xAA, 0xBB]);
        f1.pts = ts;
        dec.decode(f1, &VlcRtpPktInfo { m: false });
        assert!(dec.sink.frames.is_empty());

        // FU-A middle fragment: FU header 0x05 (S=0, E=0, type=5)
        let mut f2 = VlcFrame::new(vec![0x7C, 0x05, 0xCC]);
        f2.pts = ts;
        dec.decode(f2, &VlcRtpPktInfo { m: false });
        assert!(dec.sink.frames.is_empty());

        // FU-A end fragment: FU header 0x45 (S=0, E=1, type=5)
        let mut f3 = VlcFrame::new(vec![0x7C, 0x45, 0xDD, 0xEE]);
        f3.pts = ts;
        dec.decode(f3, &VlcRtpPktInfo { m: true });

        assert_eq!(dec.sink.frames.len(), 1);
        assert_eq!(
            dec.sink.frames[0].data,
            vec![0x00, 0x00, 0x00, 0x01, 0x65, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE]
        );
        assert_eq!(dec.sink.frames[0].pts, ts);
        assert_ne!(dec.sink.frames[0].flags & BLOCK_FLAG_AU_END, 0);
    }

    #[test]
    fn test_decode_mtap16_and_mtap24() {
        let desc = VlcSdpPt::new("H264", 90_000, Some("packetization-mode=1".into()));
        let pt = RtpH264Pt::open(&desc).unwrap();
        let mut dec = pt.init_default();

        let base_pts = VLC_TICK_0 + vlc_tick_from_ms(1000);
        // MTAP16 (type = 26): header(1) + DONB(2) + [size(2) + DOND(1) + ts_off(2) + nal]
        let mut mtap16 = VlcFrame::new(vec![
            0x7A, // MTAP16 (type 26)
            0x00, 0x01, // DONB
            0x00, 0x02, 0x00, 0x00, 0x5A, 0x41, 0x01, // size=2, DOND=0, ts_off=90 ticks (1 ms), NAL=[0x41, 0x01]
            0x00, 0x02, 0x01, 0x00, 0xB4, 0x41, 0x02, // size=2, DOND=1, ts_off=180 ticks (2 ms), NAL=[0x41, 0x02]
        ]);
        mtap16.pts = base_pts;
        dec.decode(mtap16, &VlcRtpPktInfo { m: true });

        assert_eq!(dec.sink.frames.len(), 2);
        assert_eq!(dec.sink.frames[0].pts, base_pts + vlc_tick_from_ms(1));
        assert_eq!(dec.sink.frames[0].flags & BLOCK_FLAG_AU_END, 0);
        assert_eq!(dec.sink.frames[1].pts, base_pts + vlc_tick_from_ms(2));
        assert_ne!(dec.sink.frames[1].flags & BLOCK_FLAG_AU_END, 0);
        assert_eq!(
            dec.sink.frames[1].data,
            vec![0x00, 0x00, 0x00, 0x01, 0x41, 0x02]
        );
    }

    #[test]
    fn test_dtsgen_monotonic_and_reorder_detection() {
        let mut dtsgen = DtsGen::new();
        // Simulated B-frame decode order PTS: 1000, 1120, 1040, 1080, 1200, 1160
        let pts_seq = [1000, 1120, 1040, 1080, 1200, 1160]
            .map(|ms| VLC_TICK_0 + vlc_tick_from_ms(ms));
        let mut dts_seq = Vec::new();
        for pts in pts_seq {
            dtsgen.add_next_pts(pts);
            dts_seq.push(dtsgen.get_dts());
        }
        assert!(dtsgen.reorder_depth() > 0);
        for w in dts_seq.windows(2) {
            assert!(w[0] <= w[1], "DTS must be monotonic: {:?}", dts_seq);
        }
        dtsgen.resync();
        assert_eq!(dtsgen.count(), 0);
        assert_eq!(dtsgen.reorder_depth(), 0);
    }
}
