//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/xiph.c`:
//! Real-Time Protocol (RTP) Xiph (Vorbis / Theora) payload format parser.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/access/rtp/xiph.c`, `modules/demux/xiph.h`)
//! - Copyright © 2008 Rémi Denis-Courmont (and 2010 Laurent Aimar for `xiph.h` helpers)
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

use crate::prelude::*;

/// FourCC codec identifier for Vorbis audio (`VLC_CODEC_VORBIS` = `'v','o','r','b'`).
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");

/// FourCC codec identifier for Theora video (`VLC_CODEC_THEORA` = `'t','h','e','o'`).
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");

/// Block/frame discontinuity flag (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Block/frame corrupted flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Maximum number of packed Xiph headers (`XIPH_MAX_HEADER_COUNT` from `modules/demux/xiph.h`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Sentinel `ident` value (`0xffffffff`), impossible as a 24-bit wire identifier.
pub const XIPH_IDENT_INVALID: u32 = 0xffff_ffff;

/// Minimum length in bytes of an RTP Xiph payload header (§2.2).
pub const RTP_XIPH_HEADER_LEN: usize = 4;

/// VLC module metadata corresponding to `vlc_module_begin()` in `xiph.c`.
pub const MODULE_SHORTNAME: &str = "RTP Xiph";
pub const MODULE_DESCRIPTION: &str = "RTP Xiph payload parser";
pub const MODULE_VORBIS_CAPABILITY: &str = "rtp audio parser";
pub const MODULE_VORBIS_SHORTCUT: &str = "vorbis";
pub const MODULE_THEORA_CAPABILITY: &str = "rtp video parser";
pub const MODULE_THEORA_SHORTCUT: &str = "theora";
pub const MODULE_PRIORITY: i32 = 0;

/// SDP payload type mapping (`struct vlc_sdp_pt` in `modules/access/rtp/rtp.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpPt {
    /// RTP payload format name, i.e. MIME subtype.
    pub name: String,
    /// RTP clock rate in Hertz.
    pub clock_rate: u32,
    /// Number of channels (`0` if unspecified).
    pub channel_count: u8,
    /// Optional format parameters from the SDP `a=fmtp` line.
    pub parameters: Option<String>,
}

impl VlcSdpPt {
    /// Creates a new SDP payload type mapping descriptor.
    pub fn new(
        name: impl Into<String>,
        clock_rate: u32,
        channel_count: u8,
        parameters: Option<String>,
    ) -> Self {
        Self {
            name: name.into(),
            clock_rate,
            channel_count,
            parameters,
        }
    }
}

/// RTP packet header metadata (`struct vlc_rtp_pktinfo` in `modules/access/rtp/rtp.h`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcRtpPktInfo {
    /// Marker (`M`) bit from the RTP header.
    pub m: bool,
}

/// Elementary stream initialization descriptor (`es_format_t` subset used by `xiph.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpEsFormat {
    /// Elementary stream category (`AUDIO_ES` / `VIDEO_ES`).
    pub category: EsCategory,
    /// Codec FourCC (`VLC_CODEC_VORBIS` or `VLC_CODEC_THEORA`).
    pub codec: VlcFourcc,
    /// Packed VLC Xiph extradata (`p_extra` / `i_extra`).
    pub extra: Vec<u8>,
}

impl RtpEsFormat {
    /// Mirrors `es_format_Init(&fmt, category, codec)` with packed extradata.
    pub fn new(category: EsCategory, codec: VlcFourcc, extra: Vec<u8>) -> Self {
        Self {
            category,
            codec,
            extra,
        }
    }
}

/// Abstract RTP elementary stream output sink (`struct vlc_rtp_es` / `vlc_rtp_es_operations`).
pub trait RtpEsSink {
    /// Sends a decoded RTP payload frame for output (`vlc_rtp_es_send`).
    fn send(&mut self, block: VlcFrame);

    /// Releases resources when the stream is closed (`vlc_rtp_es_destroy`).
    fn destroy(&mut self) {}
}

/// Owner interface used by a payload parser to request an ES (`struct vlc_rtp_pt_owner`).
pub trait VlcRtpPtOwner {
    /// Concrete elementary stream handle returned by `request_es`.
    type Es: RtpEsSink;

    /// Requests an elementary stream configured with `fmt` (`vlc_rtp_pt_request_es`).
    fn request_es(&mut self, fmt: &RtpEsFormat) -> VlcResult<Self::Es>;
}

/// Xiph header lacing helper (`xiph_PackHeaders` from `modules/demux/xiph.h`).
///
/// Packs `1..=XIPH_MAX_HEADER_COUNT` header packets into VLC's Xiph extradata
/// representation: 1 byte `(count - 1)`, followed by Xiph 255-lacing lengths
/// for the first `count - 1` packets, followed by all packet payloads verbatim.
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let packet_count = packets.len();
    if packet_count == 0 || packet_count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic(format!(
            "invalid Xiph header packet count: {packet_count}"
        )));
    }

    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (i, pkt) in packets.iter().enumerate() {
        payload_size += pkt.len();
        if i + 1 < packet_count {
            header_size += 1 + pkt.len() / 255;
        }
    }

    let mut out = Vec::with_capacity(header_size + payload_size);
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

    debug_assert_eq!(out.len(), header_size + payload_size);
    Ok(out)
}

/// Converts a packed Xiph configuration payload from RTP format (§3.1.1) to
/// VLC extradata format (`xiph_header` in `modules/access/rtp/xiph.c`).
pub fn xiph_header(buf: &[u8]) -> VlcResult<Vec<u8>> {
    if buf.is_empty() {
        return Err(VlcError::InvalidArg("empty Xiph configuration frame".into()));
    }
    let hcount = 1u16 + u16::from(buf[0]);
    if hcount != 3 {
        return Err(VlcError::InvalidArg(format!(
            "invalid Xiph header count: expected 3, got {hcount}"
        )));
    }

    let mut pos = 1usize;
    let mut idlen: u16 = 0;
    loop {
        let b = *buf.get(pos).ok_or_else(|| {
            VlcError::InvalidArg("truncated Xiph identification header length".into())
        })?;
        pos += 1;
        idlen = idlen.wrapping_shl(7) | u16::from(b & 0x7f);
        if (b & 0x80) == 0 {
            break;
        }
    }

    let mut cmtlen: u16 = 0;
    loop {
        let b = *buf.get(pos).ok_or_else(|| {
            VlcError::InvalidArg("truncated Xiph comment header length".into())
        })?;
        pos += 1;
        cmtlen = cmtlen.wrapping_shl(7) | u16::from(b & 0x7f);
        if (b & 0x80) == 0 {
            break;
        }
    }

    let id_len = usize::from(idlen);
    let cmt_len = usize::from(cmtlen);
    let prefix_len = id_len + cmt_len;
    if buf.len() - pos < prefix_len {
        return Err(VlcError::InvalidArg(
            "Xiph configuration frame shorter than header lengths".into(),
        ));
    }

    let payloads = [
        &buf[pos..pos + id_len],
        &buf[pos + id_len..pos + prefix_len],
        &buf[pos + prefix_len..],
    ];
    xiph_pack_headers(&payloads)
}

/// RTP Xiph payload type state (`struct rtp_xiph` in `modules/access/rtp/xiph.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpXiph {
    /// Elementary stream category (`EsCategory::Audio` for Vorbis, `EsCategory::Video` for Theora).
    pub category: EsCategory,
    /// Codec FourCC (`VLC_CODEC_VORBIS` or `VLC_CODEC_THEORA`).
    pub fourcc: VlcFourcc,
}

impl RtpXiph {
    /// Generic RTP Xiph opener (`xiph_open`).
    pub fn open(
        _desc: Option<&VlcSdpPt>,
        category: EsCategory,
        fourcc: VlcFourcc,
    ) -> Self {
        Self { category, fourcc }
    }

    /// Opens an RTP Xiph Vorbis audio payload parser (`vorbis_open`, RFC 5215).
    pub fn vorbis_open(desc: Option<&VlcSdpPt>) -> Self {
        Self::open(desc, EsCategory::Audio, VLC_CODEC_VORBIS)
    }

    /// Opens an RTP Xiph Theora video payload parser (`theora_open`, draft-barbato-avt-rtp-theora-01).
    pub fn theora_open(desc: Option<&VlcSdpPt>) -> Self {
        Self::open(desc, EsCategory::Video, VLC_CODEC_THEORA)
    }

    /// Initializes per-source state (`xiph_init`).
    pub fn init<E: RtpEsSink>(&self) -> RtpXiphSource<E> {
        RtpXiphSource::new()
    }
}

/// Per-source RTP Xiph defragmentation and configuration state (`struct rtp_xiph_source`).
#[derive(Debug)]
pub struct RtpXiphSource<E: RtpEsSink> {
    id: Option<E>,
    block: Option<VlcFrame>,
    ident: u32,
}

impl<E: RtpEsSink> Default for RtpXiphSource<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E: RtpEsSink> RtpXiphSource<E> {
    /// Creates a new per-source state matching `xiph_init`.
    pub fn new() -> Self {
        Self {
            id: None,
            block: None,
            ident: XIPH_IDENT_INVALID,
        }
    }

    /// Returns the currently active 24-bit Xiph `ident` (or [`XIPH_IDENT_INVALID`] if unconfigured).
    pub fn ident(&self) -> u32 {
        self.ident
    }

    /// Returns an immutable reference to the active elementary stream sink, if configured.
    pub fn es(&self) -> Option<&E> {
        self.id.as_ref()
    }

    /// Returns a mutable reference to the active elementary stream sink, if configured.
    pub fn es_mut(&mut self) -> Option<&mut E> {
        self.id.as_mut()
    }

    /// Releases per-source state (`xiph_destroy`), forwarding any buffered incomplete
    /// fragment with `BLOCK_FLAG_CORRUPTED` before destroying the ES sink.
    pub fn destroy(mut self) {
        if let Some(mut block) = self.block.take() {
            block.flags |= BLOCK_FLAG_CORRUPTED;
            if let Some(es) = self.id.as_mut() {
                es.send(block);
            }
        }
        if let Some(mut es) = self.id.take() {
            es.destroy();
        }
    }

    /// Processes an RTP Xiph payload packet (`xiph_decode`).
    ///
    /// Handles 32-bit Xiph payload header parsing, RTP packet defragmentation
    /// (`fragtype` 1..=3), packed configuration frames (`datatype == 1`), and
    /// multi-packet raw payload emission (`datatype == 0`).
    ///
    /// Returns `true` if the packet was structurally valid (including buffered
    /// non-final fragments), or `false` if dropped due to framing errors.
    pub fn decode<O: VlcRtpPtOwner<Es = E>>(
        &mut self,
        sys: &RtpXiph,
        owner: &mut O,
        mut block: VlcFrame,
        _info: &VlcRtpPktInfo,
    ) -> bool {
        if block.data.len() < RTP_XIPH_HEADER_LEN {
            return false;
        }

        // 32-bits RTP header (§2.2)
        let header = u32::from_be_bytes([
            block.data[0],
            block.data[1],
            block.data[2],
            block.data[3],
        ]);
        block.data.drain(..RTP_XIPH_HEADER_LEN);

        let fragtype = (header >> 6) & 3;
        let datatype = (header >> 4) & 3;
        let mut pkts = (header & 15) as usize;
        let ident = header >> 8;

        // RTP defragmentation
        if self.block.is_some() && (block.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
            // Screwed! discontinuity within a fragmented packet
            self.block = None;
        }

        if fragtype <= 1 {
            if self.block.is_some() {
                // Invalid first fragment
                self.block = None;
            }
        } else if self.block.is_none() {
            // Invalid non-first fragment
            return false;
        }

        if fragtype > 0 {
            // Fragment
            if pkts > 0 || block.data.len() < 2 {
                return false;
            }

            let fraglen = usize::from(u16::from_be_bytes([block.data[0], block.data[1]]));
            if block.data.len() < fraglen + 2 {
                // Invalid payload length
                return false;
            }

            if fragtype == 1 {
                // Keep first fragment (including its 2-byte length slot at front)
                block.data.truncate(fraglen + 2);
                self.block = Some(block);
            } else if let Some(acc) = self.block.as_mut() {
                // Append non-first fragment payload
                acc.data.extend_from_slice(&block.data[2..2 + fraglen]);
            }

            if fragtype < 3 {
                // Non-last fragment
                return true;
            }

            // Last fragment reached, process it
            let mut assembled = match self.block.take() {
                Some(b) => b,
                None => return false,
            };
            let total_payload_len = (assembled.data.len() - 2) as u16;
            let len_bytes = total_payload_len.to_be_bytes();
            assembled.data[0] = len_bytes[0];
            assembled.data[1] = len_bytes[1];
            block = assembled;
            pkts = 1;
        }

        // RTP payload packets processing
        let mut offset = 0usize;
        while pkts > 0 {
            if block.data.len() - offset < 2 {
                return false;
            }

            let len = usize::from(u16::from_be_bytes([
                block.data[offset],
                block.data[offset + 1],
            ]));
            offset += 2;
            if block.data.len() - offset < len {
                return false;
            }

            let payload = &block.data[offset..offset + len];
            match datatype {
                0 => {
                    // Raw payload
                    if self.ident == ident {
                        let mut raw = VlcFrame::new(payload.to_vec());
                        raw.pts = block.pts;
                        raw.dts = VLC_TICK_INVALID;
                        if let Some(es) = self.id.as_mut() {
                            es.send(raw);
                        }
                    }
                }
                1 => {
                    // Packed configuration frame (§3.1.1)
                    if self.ident != ident {
                        if let Ok(extra) = xiph_header(payload) {
                            let fmt = RtpEsFormat::new(sys.category, sys.fourcc, extra);
                            if let Some(mut old_es) = self.id.take() {
                                old_es.destroy();
                            }
                            self.ident = ident;
                            self.id = owner.request_es(&fmt).ok();
                        }
                    }
                }
                _ => {}
            }

            offset += len;
            pkts -= 1;
        }

        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct MockEsState {
        sent: Vec<VlcFrame>,
        destroyed: usize,
    }

    #[derive(Debug, Clone)]
    struct MockEs {
        state: Rc<RefCell<MockEsState>>,
    }

    impl RtpEsSink for MockEs {
        fn send(&mut self, block: VlcFrame) {
            self.state.borrow_mut().sent.push(block);
        }

        fn destroy(&mut self) {
            self.state.borrow_mut().destroyed += 1;
        }
    }

    #[derive(Debug, Default)]
    struct MockOwner {
        requested: Vec<RtpEsFormat>,
        streams: Vec<Rc<RefCell<MockEsState>>>,
    }

    impl VlcRtpPtOwner for MockOwner {
        type Es = MockEs;

        fn request_es(&mut self, fmt: &RtpEsFormat) -> VlcResult<Self::Es> {
            self.requested.push(fmt.clone());
            let state = Rc::new(RefCell::new(MockEsState::default()));
            self.streams.push(Rc::clone(&state));
            Ok(MockEs { state })
        }
    }

    fn make_rtp_header(ident: u32, fragtype: u8, datatype: u8, pkts: u8) -> [u8; 4] {
        let word = ((ident & 0x00ff_ffff) << 8)
            | (u32::from(fragtype & 3) << 6)
            | (u32::from(datatype & 3) << 4)
            | u32::from(pkts & 15);
        word.to_be_bytes()
    }

    #[test]
    fn test_open_vorbis_and_theora() {
        let sdp = VlcSdpPt::new("VORBIS", 44_100, 2, None);
        let vorbis = RtpXiph::vorbis_open(Some(&sdp));
        assert_eq!(vorbis.category, EsCategory::Audio);
        assert_eq!(vorbis.fourcc, VLC_CODEC_VORBIS);

        let theora = RtpXiph::theora_open(None);
        assert_eq!(theora.category, EsCategory::Video);
        assert_eq!(theora.fourcc, VLC_CODEC_THEORA);

        let src: RtpXiphSource<MockEs> = vorbis.init();
        assert_eq!(src.ident(), XIPH_IDENT_INVALID);
        assert!(src.es().is_none());
    }

    #[test]
    fn test_xiph_header_and_pack_headers_vlq() {
        // Construct RFC 5215 packed configuration with 3 headers:
        // header count = 2 (+1 = 3), id len = 300 (VLQ: 0x82, 0x2c), cmt len = 5 (VLQ: 0x05), setup len = 4.
        let id_pkt = vec![0x11u8; 300];
        let cmt_pkt = vec![0x22u8; 5];
        let setup_pkt = vec![0x33u8; 4];

        let mut cfg = vec![2u8, 0x82, 0x2c, 0x05];
        cfg.extend_from_slice(&id_pkt);
        cfg.extend_from_slice(&cmt_pkt);
        cfg.extend_from_slice(&setup_pkt);

        let packed = xiph_header(&cfg).expect("valid 3-header config");
        // VLC Xiph extradata: [2, 255, 45, 5, <300 bytes>, <5 bytes>, <4 bytes>]
        assert_eq!(&packed[..4], &[2, 255, 45, 5]);
        assert_eq!(&packed[4..304], id_pkt.as_slice());
        assert_eq!(&packed[304..309], cmt_pkt.as_slice());
        assert_eq!(&packed[309..313], setup_pkt.as_slice());

        // Reject wrong header count (hcount != 3) and truncated input.
        assert!(xiph_header(&[]).is_err());
        assert!(xiph_header(&[1, 0x01, 0x01, 0xaa, 0xbb]).is_err());
        assert!(xiph_header(&[2, 0x0a, 0x02, 0x00]).is_err());
    }

    #[test]
    fn test_decode_config_and_multi_packet_raw() {
        let sys = RtpXiph::vorbis_open(None);
        let mut src = sys.init();
        let mut owner = MockOwner::default();
        let info = VlcRtpPktInfo::default();
        let ident = 0x12_3456;

        // Raw packet before config must be ignored.
        let mut pre_raw = Vec::new();
        pre_raw.extend_from_slice(&make_rtp_header(ident, 0, 0, 1));
        pre_raw.extend_from_slice(&3u16.to_be_bytes());
        pre_raw.extend_from_slice(b"abc");
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(pre_raw), &info));
        assert!(owner.requested.is_empty());

        // Packed config frame (datatype = 1).
        let cfg_payload = [2u8, 2, 3, 1, 2, 3, 4, 5, 6, 7];
        let mut cfg_pkt = Vec::new();
        cfg_pkt.extend_from_slice(&make_rtp_header(ident, 0, 1, 1));
        cfg_pkt.extend_from_slice(&(cfg_payload.len() as u16).to_be_bytes());
        cfg_pkt.extend_from_slice(&cfg_payload);
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(cfg_pkt.clone()), &info));
        assert_eq!(owner.requested.len(), 1);
        assert_eq!(owner.requested[0].category, EsCategory::Audio);
        assert_eq!(owner.requested[0].codec, VLC_CODEC_VORBIS);
        assert_eq!(src.ident(), ident);

        // Config retransmission with identical ident is ignored.
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(cfg_pkt), &info));
        assert_eq!(owner.requested.len(), 1);

        // Multi-packet raw payload (datatype = 0, pkts = 2).
        let mut raw_pkt = Vec::new();
        raw_pkt.extend_from_slice(&make_rtp_header(ident, 0, 0, 2));
        raw_pkt.extend_from_slice(&3u16.to_be_bytes());
        raw_pkt.extend_from_slice(b"foo");
        raw_pkt.extend_from_slice(&4u16.to_be_bytes());
        raw_pkt.extend_from_slice(b"bar!");
        let mut frame = VlcFrame::new(raw_pkt);
        frame.pts = vlc_tick_from_ms(120);
        assert!(src.decode(&sys, &mut owner, frame, &info));

        let sent = &owner.streams[0].borrow().sent;
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0].data, b"foo");
        assert_eq!(sent[0].pts, vlc_tick_from_ms(120));
        assert_eq!(sent[0].dts, VLC_TICK_INVALID);
        assert_eq!(sent[1].data, b"bar!");
        assert_eq!(sent[1].pts, vlc_tick_from_ms(120));
    }

    #[test]
    fn test_decode_fragmentation_and_discontinuity() {
        let sys = RtpXiph::theora_open(None);
        let mut src = sys.init();
        let mut owner = MockOwner::default();
        let info = VlcRtpPktInfo::default();
        let ident = 0xab_cdef;

        // Configure ES first.
        let cfg_payload = [2u8, 1, 1, 0xaa, 0xbb, 0xcc];
        let mut cfg_pkt = Vec::new();
        cfg_pkt.extend_from_slice(&make_rtp_header(ident, 0, 1, 1));
        cfg_pkt.extend_from_slice(&(cfg_payload.len() as u16).to_be_bytes());
        cfg_pkt.extend_from_slice(&cfg_payload);
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(cfg_pkt), &info));

        // Non-first fragment without an active buffer is dropped.
        let mut orphan_mid = Vec::new();
        orphan_mid.extend_from_slice(&make_rtp_header(ident, 2, 0, 0));
        orphan_mid.extend_from_slice(&2u16.to_be_bytes());
        orphan_mid.extend_from_slice(b"xx");
        assert!(!src.decode(&sys, &mut owner, VlcFrame::new(orphan_mid), &info));

        // Start a fragment, then trigger discontinuity -> partial buffer discarded.
        let mut f1_bad = Vec::new();
        f1_bad.extend_from_slice(&make_rtp_header(ident, 1, 0, 0));
        f1_bad.extend_from_slice(&2u16.to_be_bytes());
        f1_bad.extend_from_slice(b"zz");
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(f1_bad), &info));

        let mut f2_disc = Vec::new();
        f2_disc.extend_from_slice(&make_rtp_header(ident, 2, 0, 0));
        f2_disc.extend_from_slice(&2u16.to_be_bytes());
        f2_disc.extend_from_slice(b"yy");
        let mut f2_disc_frame = VlcFrame::new(f2_disc);
        f2_disc_frame.flags |= BLOCK_FLAG_DISCONTINUITY;
        assert!(!src.decode(&sys, &mut owner, f2_disc_frame, &info));

        // Valid 3-part fragmented packet: "hel" + "lo " + "world".
        let mut f1 = Vec::new();
        f1.extend_from_slice(&make_rtp_header(ident, 1, 0, 0));
        f1.extend_from_slice(&3u16.to_be_bytes());
        f1.extend_from_slice(b"hel");
        let mut f1_frame = VlcFrame::new(f1);
        f1_frame.pts = vlc_tick_from_ms(500);
        assert!(src.decode(&sys, &mut owner, f1_frame, &info));

        let mut f2 = Vec::new();
        f2.extend_from_slice(&make_rtp_header(ident, 2, 0, 0));
        f2.extend_from_slice(&3u16.to_be_bytes());
        f2.extend_from_slice(b"lo ");
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(f2), &info));

        let mut f3 = Vec::new();
        f3.extend_from_slice(&make_rtp_header(ident, 3, 0, 0));
        f3.extend_from_slice(&5u16.to_be_bytes());
        f3.extend_from_slice(b"world");
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(f3), &info));

        let sent = &owner.streams[0].borrow().sent;
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].data, b"hello world");
        assert_eq!(sent[0].pts, vlc_tick_from_ms(500));
    }

    #[test]
    fn test_destroy_flushes_incomplete_fragment_as_corrupted() {
        let sys = RtpXiph::vorbis_open(None);
        let mut src = sys.init();
        let mut owner = MockOwner::default();
        let info = VlcRtpPktInfo::default();
        let ident = 0x01_0203;

        // Configure ES.
        let cfg_payload = [2u8, 1, 1, 1, 2, 3];
        let mut cfg_pkt = Vec::new();
        cfg_pkt.extend_from_slice(&make_rtp_header(ident, 0, 1, 1));
        cfg_pkt.extend_from_slice(&(cfg_payload.len() as u16).to_be_bytes());
        cfg_pkt.extend_from_slice(&cfg_payload);
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(cfg_pkt), &info));

        // Buffer a first fragment without sending the end fragment.
        let mut f1 = Vec::new();
        f1.extend_from_slice(&make_rtp_header(ident, 1, 0, 0));
        f1.extend_from_slice(&4u16.to_be_bytes());
        f1.extend_from_slice(b"part");
        assert!(src.decode(&sys, &mut owner, VlcFrame::new(f1), &info));

        src.destroy();

        let stream = owner.streams[0].borrow();
        assert_eq!(stream.destroyed, 1);
        assert_eq!(stream.sent.len(), 1);
        assert_ne!(stream.sent[0].flags & BLOCK_FLAG_CORRUPTED, 0);
    }
}
