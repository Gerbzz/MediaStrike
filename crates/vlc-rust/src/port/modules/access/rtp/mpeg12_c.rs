//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/mpeg12.c`.
//!
//! Real-Time Protocol (RTP) MPEG-1/2 payload format parser (RFC 2250):
//! - `audio/MPA`: MPEG-1/2 Audio Layer I/II/III elementary stream (RFC 2250 §3.2)
//! - `video/MPV`: MPEG-1/2 Video elementary stream (RFC 2250 §3.1, §3.4)
//! - `video/MP1S` / `video/MP2P`: MPEG-1/2 Program/System stream (RFC 2250 §2)
//! - `video/MP2T`: MPEG-2 Transport stream (RFC 2250 §2)
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/access/rtp/mpeg12.c`
//! - Copyright © 2021 Rémi Denis-Courmont
//! - Licensed under LGPL-2.1-or-later (and compatible with GPL-2.0-or-later).

use crate::prelude::*;

/// Maximum reassembled packet size before forced flush (`1 << 18` = 256 KiB).
pub const MAX_PACKET_SIZE: usize = 1 << 18;

/// MPEG-2 Transport Stream packet size in bytes.
pub const MPEG_TS_PACKET_SIZE: usize = 188;

/// FourCC for MPEG-1/2 Audio (`'m','p','g','a'`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

/// FourCC for MPEG-1/2 Video (`'m','p','g','v'`).
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");

/// Block/frame flags matching `vlc_frame.h` / `vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Audio channel masks and mode flags matching `vlc_es.h`.
pub const AOUT_CHANS_MONO: u16 = 1 << 0;
pub const AOUT_CHANS_STEREO: u16 = (1 << 1) | (1 << 2);
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;

/// RFC 2250 §3.4 MPEG Video-specific RTP header fields.
pub const MPV_TWO_BIT: u32 = 0x0400_0000;
pub const MPV_TR_MASK: u32 = 0x03ff_0000;
pub const MPV_AN_BIT: u32 = 0x0000_8000;
pub const MPV_N_BIT: u32 = 0x0000_4000;
pub const MPV_S_BIT: u32 = 0x0000_2000;
pub const MPV_BS_BIT: u32 = 0x0000_1000;
pub const MPV_ES_BIT: u32 = 0x0000_0800;
pub const MPV_PT_MASK: u32 = 0x0000_0700;
pub const MPV_FBV_BIT: u32 = 0x0000_0080;
pub const MPV_FBC_MASK: u32 = 0x0000_0070;
pub const MPV_FFV_BIT: u32 = 0x0000_0008;
pub const MPV_FFC_MASK: u32 = 0x0000_0007;

/// Picture coding type to VLC frame flag mapping (`RFC 2250 §3.4` P-bits).
pub const PIC_TYPES: [u32; 8] = [
    BLOCK_FLAG_CORRUPTED, // 0: forbidden
    BLOCK_FLAG_TYPE_I,    // 1: I-frame
    BLOCK_FLAG_TYPE_P,    // 2: P-frame
    BLOCK_FLAG_TYPE_B,    // 3: B-frame
    BLOCK_FLAG_TYPE_I,    // 4: D-frame (DC intra)
    0,
    0,
    0,
];

/// Module metadata mirroring `vlc_module_begin()` in `mpeg12.c`.
pub const MODULE_SHORTNAME: &str = "RTP MPEG";
pub const MODULE_DESCRIPTION: &str = "RTP MPEG-1/2 payload parser";
pub const MODULE_SHORTCUTS: [&str; 5] = [
    "audio/MPA",
    "video/MPV",
    "video/MP1S",
    "video/MP2P",
    "video/MP2T",
];

/// Extracts a bitfield from `x` defined by contiguous mask `mask`.
#[inline]
pub const fn extract_field(x: u32, mask: u32) -> u32 {
    if mask == 0 {
        0
    } else {
        (x & mask) >> mask.trailing_zeros()
    }
}

/// Decoded MPEG Audio frame header (`struct mpga_frameheader_s` from `mpegaudio.h`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpgaFrameHeader {
    pub layer: u8,
    pub channels: u8,
    pub channels_conf: u16,
    pub chan_mode: u16,
    pub bit_rate: u16,
    pub sample_rate: u16,
    pub samples_per_frame: u16,
    pub frame_size: u32,
    pub max_frame_size: u32,
}

const MPGA_BITRATE_TABLE: [[[u16; 16]; 3]; 2] = [
    [
        // MPEG-1 Layer I
        [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448, 0],
        // MPEG-1 Layer II
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 0],
        // MPEG-1 Layer III
        [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0],
    ],
    [
        // MPEG-2 Layer I
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256, 0],
        // MPEG-2 Layer II
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
        // MPEG-2 Layer III
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
    ],
];

const MPGA_SAMPLERATE_TABLE: [[u16; 4]; 2] = [
    [44100, 48000, 32000, 0], // MPEG-1
    [22050, 24000, 16000, 0], // MPEG-2
];

/// Parses a big-endian 32-bit MPEG Audio frame header (`mpga_decode_frameheader`).
pub fn mpga_decode_frameheader(header: u32) -> VlcResult<MpgaFrameHeader> {
    let mpeg_2_5 = (header & 0x0010_0000) == 0;
    let version_index = if (header & 0x0008_0000) != 0 { 0usize } else { 1usize };
    let layer = (4 - ((header & 0x0006_0000) >> 17)) as u8;
    let bitrate_index = ((header & 0x0000_f000) >> 12) as usize;
    let samplerate_index = ((header & 0x0000_0c00) >> 10) as usize;
    let padding = u32::from((header & 0x0000_0200) != 0);
    let mode = ((header & 0x0000_00c0) >> 6) as u8;
    let emphasis = (header & 0x0000_0003) as u8;

    if layer == 4 || bitrate_index == 0x0f || samplerate_index == 0x03 || emphasis == 0x02 {
        return Err(VlcError::InvalidArg("invalid MPEG audio header".to_string()));
    }

    let (channels, channels_conf, chan_mode) = match mode {
        2 => (2, AOUT_CHANS_STEREO, AOUT_CHANMODE_DUALMONO),
        0 | 1 => (2, AOUT_CHANS_STEREO, 0),
        3 => (1, AOUT_CHANS_MONO, 0),
        _ => unreachable!(),
    };

    let layer_idx = (layer - 1) as usize;
    let max_bit_rate = MPGA_BITRATE_TABLE[version_index][layer_idx][14];
    let bit_rate = MPGA_BITRATE_TABLE[version_index][layer_idx][bitrate_index];
    let mut sample_rate = MPGA_SAMPLERATE_TABLE[version_index][samplerate_index];

    if mpeg_2_5 {
        sample_rate /= 2;
    }

    let sr = u32::from(sample_rate);
    let (frame_size, mut max_frame_size, samples_per_frame) = match layer {
        1 => (
            (12_000 * u32::from(bit_rate) / sr + padding) * 4,
            (12_000 * u32::from(max_bit_rate) / sr + 1) * 4,
            384,
        ),
        2 => (
            144_000 * u32::from(bit_rate) / sr + padding,
            144_000 * u32::from(max_bit_rate) / sr + 1,
            1152,
        ),
        3 => {
            let factor = if version_index != 0 { 72_000 } else { 144_000 };
            (
                factor * u32::from(bit_rate) / sr + padding,
                factor * u32::from(max_bit_rate) / sr + 1,
                if version_index != 0 { 576 } else { 1152 },
            )
        }
        _ => unreachable!(),
    };

    if bit_rate == 0 {
        max_frame_size *= 2;
    }

    Ok(MpgaFrameHeader {
        layer,
        channels,
        channels_conf,
        chan_mode,
        bit_rate,
        sample_rate,
        samples_per_frame,
        frame_size,
        max_frame_size,
    })
}

/// RTP packet header metadata (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RtpPktInfo {
    /// Marker bit (`M`) from the RTP header.
    pub m: bool,
}

/// SDP payload type description (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RtpSdpPt {
    /// MIME subtype / payload format name (e.g., `"MPA"`, `"MPV"`, `"MP1S"`, `"MP2P"`, `"MP2T"`).
    pub name: String,
    /// RTP clock rate in Hz.
    pub clock_rate: u32,
    /// Number of channels (0 if unspecified).
    pub channel_count: u8,
    /// Optional `a=fmtp` parameters.
    pub parameters: Option<String>,
}

/// Downstream stream creation request issued by an RTP payload parser on `init`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtpStreamRequest {
    Es {
        category: EsCategory,
        codec: VlcFourcc,
    },
    Mux {
        name: &'static str,
    },
}

/// Sink interface representing `struct vlc_rtp_es`.
pub trait RtpEsOutput {
    fn send(&mut self, frame: VlcFrame);
    fn destroy(&mut self) {}
}

/// In-memory collecting sink implementing `RtpEsOutput`.
#[derive(Debug, Default, Clone)]
pub struct VecRtpEsOutput {
    pub frames: Vec<VlcFrame>,
    pub destroyed: bool,
}

impl VecRtpEsOutput {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RtpEsOutput for VecRtpEsOutput {
    fn send(&mut self, frame: VlcFrame) {
        self.frames.push(frame);
    }

    fn destroy(&mut self) {
        self.destroyed = true;
    }
}

/// Extracts up to `max_len` bytes across a fragment list (`block_ChainExtract`).
pub fn block_chain_extract(frags: &[VlcFrame], max_len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(max_len);
    let mut remaining = max_len;

    for frag in frags {
        if remaining == 0 {
            break;
        }
        let take = remaining.min(frag.data.len());
        out.extend_from_slice(&frag.data[..take]);
        remaining -= take;
    }

    out
}

/// Gathers a chain of fragments into a single `VlcFrame` (`block_ChainGather`).
pub fn block_chain_gather(mut frags: Vec<VlcFrame>) -> Option<VlcFrame> {
    if frags.is_empty() {
        return None;
    }
    if frags.len() == 1 {
        return frags.pop();
    }

    let total_len: usize = frags.iter().map(|f| f.data.len()).sum();
    let total_duration: VlcTick = frags.iter().fold(0i64, |acc, f| acc.saturating_add(f.length));
    let mut data = Vec::with_capacity(total_len);
    for frag in &frags {
        data.extend_from_slice(&frag.data);
    }

    let first = &frags[0];
    let mut gathered = VlcFrame::new(data);
    gathered.flags = first.flags;
    gathered.pts = first.pts;
    gathered.dts = first.dts;
    gathered.length = total_duration;
    Some(gathered)
}

/// `audio/MPA`: MPEG-1/2 Audio Layer I/II/III RTP payload parser (`struct rtp_mpa`).
#[derive(Debug, Default, Clone)]
pub struct RtpMpaParser {
    frags: Vec<VlcFrame>,
    offset: usize,
    warnings: Vec<String>,
}

impl RtpMpaParser {
    /// Initializes an `audio/MPA` parser and returns its ES request (`Audio`, `MPGA`).
    pub fn init() -> (Self, RtpStreamRequest) {
        (
            Self::default(),
            RtpStreamRequest::Es {
                category: EsCategory::Audio,
                codec: VLC_CODEC_MPGA,
            },
        )
    }

    /// Creates a new `audio/MPA` parser.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the expected next fragment byte offset.
    pub fn pending_offset(&self) -> usize {
        self.offset
    }

    /// Returns recorded parser warnings.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Gathers and sends any buffered fragments (`rtp_mpa_send`).
    pub fn flush(&mut self, out: &mut dyn RtpEsOutput) {
        let frags = std::mem::take(&mut self.frags);
        if let Some(frame) = block_chain_gather(frags) {
            out.send(frame);
        }
        self.offset = 0;
    }

    /// Flushes remaining fragments and destroys the output stream (`rtp_mpa_destroy`).
    pub fn destroy(&mut self, out: &mut dyn RtpEsOutput) {
        if !self.frags.is_empty() {
            self.flush(out);
        }
        out.destroy();
    }

    /// Decodes a single `audio/MPA` RTP payload packet (`rtp_mpa_decode`).
    pub fn decode(&mut self, mut block: VlcFrame, info: &RtpPktInfo, out: &mut dyn RtpEsOutput) {
        if block.data.len() < 4 {
            self.warnings
                .push(format!("malformatted packet ({} bytes)", block.data.len()));
            return;
        }

        // 2 bytes unused, 2 bytes fragment offset, then MPEG frame fragment.
        let offset = usize::from(u16::from_be_bytes([block.data[2], block.data[3]]));
        block.data.drain(..4);

        if offset < self.offset {
            // New frame started: send pending frame if any.
            self.flush(out);
        }

        if offset != self.offset {
            self.warnings.push(format!(
                "offset discontinuity: expected {}, got {}",
                self.offset, offset
            ));
            block.flags |= BLOCK_FLAG_CORRUPTED;
        }

        if block.data.is_empty() {
            return;
        }

        if info.m {
            block.flags |= BLOCK_FLAG_DISCONTINUITY;
        }

        let payload_len = block.data.len();
        self.frags.push(block);
        self.offset = offset + payload_len;

        // Extract full MPEG Audio frames.
        loop {
            let hdr_bytes = block_chain_extract(&self.frags, 4);
            if hdr_bytes.len() < 4 {
                break;
            }
            let header = u32::from_be_bytes([hdr_bytes[0], hdr_bytes[1], hdr_bytes[2], hdr_bytes[3]]);

            let fh = match mpga_decode_frameheader(header) {
                Ok(fh) => fh,
                Err(_) => {
                    self.warnings.push("malformatted header".to_string());
                    if let Some(first) = self.frags.first_mut() {
                        first.flags |= BLOCK_FLAG_CORRUPTED;
                    }
                    break;
                }
            };

            let frame_size = fh.frame_size as usize;
            if frame_size == 0 {
                // Free bit rate: frame completion is only known when the next frame starts.
                if self.offset >= MAX_PACKET_SIZE {
                    self.warnings
                        .push(format!("oversized packet ({} bytes)", self.offset));
                    self.flush(out);
                }
                break;
            }

            if frame_size == self.offset {
                self.flush(out);
                break;
            }

            if frame_size > self.offset {
                // Wait for the next fragment.
                break;
            }

            if offset != 0 {
                self.warnings.push("invalid frame fragmentation".to_string());
                if let Some(first) = self.frags.first_mut() {
                    first.flags |= BLOCK_FLAG_CORRUPTED;
                }
                break;
            }

            // The RTP packet contains multiple small frames inside one block.
            if self.frags.len() != 1 || self.frags[0].data.len() < frame_size {
                self.warnings.push("invalid frame fragmentation".to_string());
                if let Some(first) = self.frags.first_mut() {
                    first.flags |= BLOCK_FLAG_CORRUPTED;
                }
                break;
            }

            let mut frame = VlcFrame::new(self.frags[0].data[..frame_size].to_vec());
            frame.flags = self.frags[0].flags;
            frame.pts = self.frags[0].pts;
            out.send(frame);

            self.frags[0].flags = 0;
            self.frags[0].data.drain(..frame_size);
            self.frags[0].pts = VLC_TICK_INVALID;
            self.offset -= frame_size;
        }
    }
}

/// `video/MPV`: MPEG-1/2 Video RTP payload parser (`struct rtp_mpv`).
#[derive(Debug, Default, Clone)]
pub struct RtpMpvParser {
    frags: Vec<VlcFrame>,
    size: usize,
    warnings: Vec<String>,
}

impl RtpMpvParser {
    /// Initializes a `video/MPV` parser and returns its ES request (`Video`, `MPGV`).
    pub fn init() -> (Self, RtpStreamRequest) {
        (
            Self::default(),
            RtpStreamRequest::Es {
                category: EsCategory::Video,
                codec: VLC_CODEC_MPGV,
            },
        )
    }

    /// Creates a new `video/MPV` parser.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the accumulated frame byte size.
    pub fn pending_size(&self) -> usize {
        self.size
    }

    /// Returns recorded parser warnings.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Gathers and sends any buffered video fragments (`rtp_mpv_send`).
    pub fn flush(&mut self, out: &mut dyn RtpEsOutput) {
        let frags = std::mem::take(&mut self.frags);
        if let Some(frame) = block_chain_gather(frags) {
            out.send(frame);
        }
        self.size = 0;
    }

    /// Flushes remaining fragments and destroys the output stream (`rtp_mpv_destroy`).
    pub fn destroy(&mut self, out: &mut dyn RtpEsOutput) {
        if !self.frags.is_empty() {
            self.flush(out);
        }
        out.destroy();
    }

    /// Decodes a single `video/MPV` RTP payload packet (`rtp_mpv_decode`).
    pub fn decode(&mut self, mut block: VlcFrame, info: &RtpPktInfo, out: &mut dyn RtpEsOutput) {
        if block.data.len() < 4 {
            self.warnings
                .push(format!("malformatted packet ({} bytes)", block.data.len()));
            return;
        }

        let header =
            u32::from_be_bytes([block.data[0], block.data[1], block.data[2], block.data[3]]);
        let mut hlen = 4usize;

        if (header & MPV_TWO_BIT) != 0 {
            if block.data.len() < 8 {
                self.warnings
                    .push(format!("malformatted packet ({} bytes)", block.data.len()));
                return;
            }
            hlen += 4;
        }

        block.data.drain(..hlen);
        block.flags |= PIC_TYPES[extract_field(header, MPV_PT_MASK) as usize];

        self.size += block.data.len();
        self.frags.push(block);

        if self.size >= MAX_PACKET_SIZE {
            self.warnings
                .push(format!("oversized packet ({} bytes)", self.size));
            self.flush(out);
        } else if info.m {
            self.flush(out);
        }
    }
}

/// `video/MP1S` / `video/MP2P`: MPEG-1/2 System/Program stream RTP payload parser.
#[derive(Debug, Default, Clone, Copy)]
pub struct RtpMp2pParser;

impl RtpMp2pParser {
    /// Initializes an `MP1S`/`MP2P` parser and returns its mux request (`"ps"`).
    pub fn init() -> (Self, RtpStreamRequest) {
        (Self, RtpStreamRequest::Mux { name: "ps" })
    }

    /// Creates a new `MP1S`/`MP2P` parser.
    pub fn new() -> Self {
        Self
    }

    /// Destroys the output stream (`rtp_mp2p_destroy`).
    pub fn destroy(&mut self, out: &mut dyn RtpEsOutput) {
        out.destroy();
    }

    /// Decodes a single `MP1S`/`MP2P` RTP payload packet (`rtp_mp2p_decode`).
    pub fn decode(&mut self, mut block: VlcFrame, info: &RtpPktInfo, out: &mut dyn RtpEsOutput) {
        if info.m {
            block.flags |= BLOCK_FLAG_DISCONTINUITY;
        }
        out.send(block);
    }
}

/// `video/MP2T`: MPEG-2 Transport Stream RTP payload parser.
#[derive(Debug, Default, Clone, Copy)]
pub struct RtpMp2tParser;

impl RtpMp2tParser {
    /// Initializes an `MP2T` parser and returns its mux request (`"ts"`).
    pub fn init() -> (Self, RtpStreamRequest) {
        (Self, RtpStreamRequest::Mux { name: "ts" })
    }

    /// Creates a new `MP2T` parser.
    pub fn new() -> Self {
        Self
    }

    /// Destroys the output stream (`rtp_mp2t_destroy`).
    pub fn destroy(&mut self, out: &mut dyn RtpEsOutput) {
        out.destroy();
    }

    /// Decodes a single `MP2T` RTP payload packet (`rtp_mp2t_decode`).
    pub fn decode(&mut self, mut block: VlcFrame, info: &RtpPktInfo, out: &mut dyn RtpEsOutput) {
        if info.m {
            block.flags |= BLOCK_FLAG_DISCONTINUITY;
        }
        let aligned_len = block.data.len() - (block.data.len() % MPEG_TS_PACKET_SIZE);
        block.data.truncate(aligned_len);
        out.send(block);
    }
}

/// Unified RTP MPEG-1/2 payload parser selected by `rtp_mpeg12_open`.
#[derive(Debug, Clone)]
pub enum RtpMpeg12Parser {
    Mpa(RtpMpaParser),
    Mpv(RtpMpvParser),
    Mp2p(RtpMp2pParser),
    Mp2t(RtpMp2tParser),
}

impl RtpMpeg12Parser {
    /// Dispatches a received RTP payload block to the active parser (`vlc_rtp_pt_decode`).
    pub fn decode(&mut self, block: VlcFrame, info: &RtpPktInfo, out: &mut dyn RtpEsOutput) {
        match self {
            Self::Mpa(p) => p.decode(block, info, out),
            Self::Mpv(p) => p.decode(block, info, out),
            Self::Mp2p(p) => p.decode(block, info, out),
            Self::Mp2t(p) => p.decode(block, info, out),
        }
    }

    /// Flushes and releases resources for the active parser (`vlc_rtp_pt_end`).
    pub fn destroy(&mut self, out: &mut dyn RtpEsOutput) {
        match self {
            Self::Mpa(p) => p.destroy(out),
            Self::Mpv(p) => p.destroy(out),
            Self::Mp2p(p) => p.destroy(out),
            Self::Mp2t(p) => p.destroy(out),
        }
    }
}

/// Opens an RTP MPEG-1/2 payload parser for the given SDP payload type (`rtp_mpeg12_open`).
pub fn rtp_mpeg12_open(desc: &RtpSdpPt) -> VlcResult<(RtpMpeg12Parser, RtpStreamRequest)> {
    if desc.name.eq_ignore_ascii_case("MPA") {
        let (p, req) = RtpMpaParser::init();
        Ok((RtpMpeg12Parser::Mpa(p), req))
    } else if desc.name.eq_ignore_ascii_case("MPV") {
        let (p, req) = RtpMpvParser::init();
        Ok((RtpMpeg12Parser::Mpv(p), req))
    } else if desc.name.eq_ignore_ascii_case("MP1S") || desc.name.eq_ignore_ascii_case("MP2P") {
        let (p, req) = RtpMp2pParser::init();
        Ok((RtpMpeg12Parser::Mp2p(p), req))
    } else if desc.name.eq_ignore_ascii_case("MP2T") {
        let (p, req) = RtpMp2tParser::init();
        Ok((RtpMpeg12Parser::Mp2t(p), req))
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported RTP MPEG-1/2 payload type: {}",
            desc.name
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sdp(name: &str) -> RtpSdpPt {
        RtpSdpPt {
            name: name.to_string(),
            clock_rate: 90_000,
            channel_count: 0,
            parameters: None,
        }
    }

    #[test]
    fn open_dispatches_all_rfc2250_formats() {
        let (_, req) = rtp_mpeg12_open(&sdp("mpa")).expect("MPA should open");
        assert_eq!(
            req,
            RtpStreamRequest::Es {
                category: EsCategory::Audio,
                codec: VLC_CODEC_MPGA
            }
        );

        let (_, req) = rtp_mpeg12_open(&sdp("MPV")).expect("MPV should open");
        assert_eq!(
            req,
            RtpStreamRequest::Es {
                category: EsCategory::Video,
                codec: VLC_CODEC_MPGV
            }
        );

        let (_, req) = rtp_mpeg12_open(&sdp("MP1S")).expect("MP1S should open");
        assert_eq!(req, RtpStreamRequest::Mux { name: "ps" });

        let (_, req) = rtp_mpeg12_open(&sdp("mp2p")).expect("MP2P should open");
        assert_eq!(req, RtpStreamRequest::Mux { name: "ps" });

        let (_, req) = rtp_mpeg12_open(&sdp("MP2T")).expect("MP2T should open");
        assert_eq!(req, RtpStreamRequest::Mux { name: "ts" });

        assert!(matches!(
            rtp_mpeg12_open(&sdp("H264")),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn mpa_splits_multiple_small_frames_and_reassembles_fragments() {
        // MPEG-1 Layer III, 128 kbps (index 9), 44100 Hz (index 0), no padding, stereo:
        // frame_size = 144000 * 128 / 44100 = 417 bytes.
        let hdr: u32 = 0xfffb_9000;
        let fh = mpga_decode_frameheader(hdr).expect("valid MP3 header");
        assert_eq!(fh.layer, 3);
        assert_eq!(fh.bit_rate, 128);
        assert_eq!(fh.sample_rate, 44100);
        assert_eq!(fh.frame_size, 417);

        let hdr_bytes = hdr.to_be_bytes();
        let mut out = VecRtpEsOutput::new();
        let mut mpa = RtpMpaParser::new();

        // Single RTP packet holding two 417-byte MP3 frames (offset = 0).
        let mut pkt1 = vec![0u8, 0, 0, 0];
        let mut f1 = vec![0xAAu8; 417];
        f1[0..4].copy_from_slice(&hdr_bytes);
        let mut f2 = vec![0xBBu8; 417];
        f2[0..4].copy_from_slice(&hdr_bytes);
        pkt1.extend_from_slice(&f1);
        pkt1.extend_from_slice(&f2);

        let mut frame1 = VlcFrame::new(pkt1);
        frame1.pts = 1000;
        mpa.decode(frame1, &RtpPktInfo { m: false }, &mut out);

        assert_eq!(out.frames.len(), 2);
        assert_eq!(out.frames[0].data.len(), 417);
        assert_eq!(out.frames[0].pts, 1000);
        assert_eq!(out.frames[1].data.len(), 417);
        assert_eq!(out.frames[1].pts, VLC_TICK_INVALID);
        assert_eq!(mpa.pending_offset(), 0);

        // Fragmented single frame across two RTP packets (200 + 217 bytes).
        let mut frag1 = vec![0u8, 0, 0, 0];
        frag1.extend_from_slice(&f1[..200]);
        mpa.decode(VlcFrame::new(frag1), &RtpPktInfo { m: false }, &mut out);
        assert_eq!(out.frames.len(), 2);
        assert_eq!(mpa.pending_offset(), 200);

        let mut frag2 = vec![0u8, 0, 0, 200];
        frag2.extend_from_slice(&f1[200..]);
        mpa.decode(VlcFrame::new(frag2), &RtpPktInfo { m: true }, &mut out);
        assert_eq!(out.frames.len(), 3);
        assert_eq!(out.frames[2].data, f1);
        assert_eq!(mpa.pending_offset(), 0);
    }

    #[test]
    fn mpv_strips_header_with_optional_extension_and_sets_picture_type() {
        let mut out = VecRtpEsOutput::new();
        let mut mpv = RtpMpvParser::new();

        // 4-byte header: P=1 (I-frame => 0x0100), T=0.
        let hdr1: u32 = 0x0000_0100;
        let mut pkt1 = hdr1.to_be_bytes().to_vec();
        pkt1.extend_from_slice(&[1, 2, 3]);
        mpv.decode(VlcFrame::new(pkt1), &RtpPktInfo { m: false }, &mut out);
        assert!(out.frames.is_empty());
        assert_eq!(mpv.pending_size(), 3);

        // 8-byte header (TWO bit set = 0x0400_0000) + P=3 (B-frame => 0x0300) + marker bit.
        let hdr2: u32 = MPV_TWO_BIT | 0x0000_0300;
        let mut pkt2 = hdr2.to_be_bytes().to_vec();
        pkt2.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]); // 4-byte MPEG-2 extension
        pkt2.extend_from_slice(&[4, 5]);
        mpv.decode(VlcFrame::new(pkt2), &RtpPktInfo { m: true }, &mut out);

        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].data, vec![1, 2, 3, 4, 5]);
        assert_ne!(out.frames[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(mpv.pending_size(), 0);
    }

    #[test]
    fn mp2t_truncates_trailing_partial_ts_packet_and_marks_discontinuity() {
        let mut out = VecRtpEsOutput::new();
        let (mut parser, _) = rtp_mpeg12_open(&sdp("MP2T")).unwrap();

        let payload = vec![0x47u8; MPEG_TS_PACKET_SIZE * 2 + 17];
        parser.decode(VlcFrame::new(payload), &RtpPktInfo { m: true }, &mut out);

        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].data.len(), MPEG_TS_PACKET_SIZE * 2);
        assert_ne!(out.frames[0].flags & BLOCK_FLAG_DISCONTINUITY, 0);

        parser.destroy(&mut out);
        assert!(out.destroyed);
    }
}
