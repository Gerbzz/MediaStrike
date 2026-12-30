//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/opus.c`:
//! Real-Time Protocol (RTP) Opus payload format parser.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/access/rtp/opus.c`)
//! - Copyright (C) 2022 VideoLabs, VideoLAN and VLC Authors
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

use crate::prelude::*;

/// FourCC codec identifier for Opus (`VLC_CODEC_OPUS`).
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");

/// Required SDP RTP payload format name for Opus (`"OPUS"`, matched ASCII case-insensitively).
pub const OPUS_RTP_PAYLOAD_NAME: &str = "OPUS";

/// Required RTP clock rate in Hz for Opus (`48000`).
pub const OPUS_RTP_CLOCK_RATE: u32 = 48_000;

/// Required SDP channel count for RTP Opus (`2`).
pub const OPUS_RTP_CHANNEL_COUNT: u8 = 2;

/// Canonical 19-byte `OpusHead` extradata header synthesized by `rtp_opus_init`.
///
/// Layout (RFC 7845 / OggOpus identification header):
/// - Bytes `0..8`: `"OpusHead"` magic signature
/// - Byte `8`: version (`0x01`)
/// - Byte `9`: output channel count (`0x02`)
/// - Bytes `10..12`: pre-skip (`0x0000`, little-endian)
/// - Bytes `12..16`: input sample rate (`48000` = `0x0000bb80`, little-endian)
/// - Bytes `16..18`: output gain (`0x0000`, little-endian)
/// - Byte `18`: channel mapping family (`0x00`)
pub const OPUS_HEAD_EXTRA: [u8; 19] = [
    b'O', b'p', b'u', b's', b'H', b'e', b'a', b'd', // magic
    0x01, 0x02, // version / 2 channels
    0x00, 0x00, // preskip
    0x80, 0xbb, 0x00, 0x00, // rate 48000
    0x00, 0x00, 0x00, // gain / mapping
];

/// VLC module metadata corresponding to the `vlc_module_begin()` block in `opus.c`.
pub const MODULE_SHORTNAME: &str = "RTP Opus";
/// VLC module description corresponding to `set_description(...)` in `opus.c`.
pub const MODULE_DESCRIPTION: &str = "RTP Opus audio payload parser";
/// VLC module capability corresponding to `set_rtp_parser_callback(...)`.
pub const MODULE_CAPABILITY: &str = "rtp parser";
/// VLC module capability priority.
pub const MODULE_PRIORITY: i32 = 0;
/// VLC module shortcut corresponding to `add_shortcut("audio/opus")`.
pub const MODULE_SHORTCUT: &str = "audio/opus";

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

/// Elementary stream initialization descriptor (`es_format_t` subset needed by `rtp_opus_init`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpEsFormat {
    /// Elementary stream category (`AUDIO_ES` -> `EsCategory::Audio`).
    pub category: EsCategory,
    /// Codec FourCC (`VLC_CODEC_OPUS`).
    pub codec: VlcFourcc,
    /// Codec extradata (`p_extra` / `i_extra`, containing `OPUS_HEAD_EXTRA`).
    pub extra: Vec<u8>,
}

impl RtpEsFormat {
    /// Mirrors `es_format_Init(&fmt, category, codec)` with optional extradata.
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
    /// Sends a decoded RTP payload packet for output (`vlc_rtp_es_send`).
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

/// Per-source RTP Opus stream state returned by [`rtp_opus_init`].
#[derive(Debug)]
pub struct RtpOpusSource<E: RtpEsSink> {
    es: Option<E>,
}

impl<E: RtpEsSink> RtpOpusSource<E> {
    /// Returns an immutable reference to the underlying elementary stream sink, if active.
    pub fn es(&self) -> Option<&E> {
        self.es.as_ref()
    }

    /// Returns a mutable reference to the underlying elementary stream sink, if active.
    pub fn es_mut(&mut self) -> Option<&mut E> {
        self.es.as_mut()
    }

    /// Processes a single RTP Opus payload packet (`rtp_opus_decode`).
    ///
    /// Empty packets (`block.data.is_empty()`) are discarded immediately without
    /// forwarding to the elementary stream sink, returning `false`. Non-empty
    /// packets are forwarded verbatim to `vlc_rtp_es_send`, returning `true`.
    pub fn decode(&mut self, block: VlcFrame, _info: &VlcRtpPktInfo) -> bool {
        if block.data.is_empty() {
            drop(block);
            return false;
        }

        if let Some(es) = self.es.as_mut() {
            es.send(block);
            true
        } else {
            false
        }
    }

    /// Destroys the per-source elementary stream (`rtp_opus_destroy`).
    pub fn destroy(mut self) {
        if let Some(mut es) = self.es.take() {
            es.destroy();
        }
    }
}

impl<E: RtpEsSink> Drop for RtpOpusSource<E> {
    fn drop(&mut self) {
        if let Some(mut es) = self.es.take() {
            es.destroy();
        }
    }
}

/// Configured RTP Opus payload type parser (`struct vlc_rtp_pt` bound to `rtp_opus_ops`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpOpusParser {
    /// Negotiated RTP clock rate in Hz (always [`OPUS_RTP_CLOCK_RATE`]).
    pub frequency: u32,
    /// Negotiated channel count (always [`OPUS_RTP_CHANNEL_COUNT`]).
    pub channel_count: u8,
}

impl RtpOpusParser {
    /// Opens and validates an RTP Opus payload parser from an SDP mapping (`rtp_opus_open`).
    ///
    /// Matches upstream `opus.c` validation:
    /// - `desc.name` equals `"OPUS"` (ASCII case-insensitive, matching `vlc_ascii_strcasecmp`)
    /// - `desc.clock_rate == 48000`
    /// - `desc.channel_count == 2`
    pub fn open(desc: &VlcSdpPt) -> VlcResult<Self> {
        rtp_opus_open(desc)
    }

    /// Starts a per-source Opus elementary stream (`rtp_opus_init`).
    pub fn init<O: VlcRtpPtOwner>(&self, owner: &mut O) -> VlcResult<RtpOpusSource<O::Es>> {
        rtp_opus_init(self, owner)
    }
}

/// Opens an RTP Opus payload format parser for the given SDP payload descriptor (`rtp_opus_open`).
pub fn rtp_opus_open(desc: &VlcSdpPt) -> VlcResult<RtpOpusParser> {
    if !desc.name.eq_ignore_ascii_case(OPUS_RTP_PAYLOAD_NAME)
        || desc.clock_rate != OPUS_RTP_CLOCK_RATE
        || desc.channel_count != OPUS_RTP_CHANNEL_COUNT
    {
        return Err(VlcError::Unsupported(format!(
            "unsupported RTP payload format for Opus: name={:?}, rate={}, channels={}",
            desc.name, desc.clock_rate, desc.channel_count
        )));
    }

    Ok(RtpOpusParser {
        frequency: desc.clock_rate,
        channel_count: desc.channel_count,
    })
}

/// Initializes a per-source RTP Opus elementary stream with a 19-byte `OpusHead` extradata header (`rtp_opus_init`).
pub fn rtp_opus_init<O: VlcRtpPtOwner>(
    _pt: &RtpOpusParser,
    owner: &mut O,
) -> VlcResult<RtpOpusSource<O::Es>> {
    let fmt = RtpEsFormat::new(
        EsCategory::Audio,
        VLC_CODEC_OPUS,
        OPUS_HEAD_EXTRA.to_vec(),
    );
    let es = owner.request_es(&fmt)?;
    Ok(RtpOpusSource { es: Some(es) })
}

/// Stops using a per-source RTP Opus elementary stream (`rtp_opus_destroy`).
pub fn rtp_opus_destroy<E: RtpEsSink>(_pt: &RtpOpusParser, source: RtpOpusSource<E>) {
    source.destroy();
}

/// Processes an incoming RTP Opus payload block (`rtp_opus_decode`).
///
/// Empty blocks are released and ignored; non-empty blocks are forwarded to `vlc_rtp_es_send`.
pub fn rtp_opus_decode<E: RtpEsSink>(
    _pt: &RtpOpusParser,
    source: &mut RtpOpusSource<E>,
    block: VlcFrame,
    info: &VlcRtpPktInfo,
) -> bool {
    source.decode(block, info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Debug)]
    struct MockEs {
        sent: Vec<VlcFrame>,
        destroyed: Rc<Cell<usize>>,
    }

    impl RtpEsSink for MockEs {
        fn send(&mut self, block: VlcFrame) {
            self.sent.push(block);
        }

        fn destroy(&mut self) {
            self.destroyed.set(self.destroyed.get() + 1);
        }
    }

    struct MockOwner {
        last_fmt: Option<RtpEsFormat>,
        destroyed: Rc<Cell<usize>>,
    }

    impl MockOwner {
        fn new() -> Self {
            Self {
                last_fmt: None,
                destroyed: Rc::new(Cell::new(0)),
            }
        }
    }

    impl VlcRtpPtOwner for MockOwner {
        type Es = MockEs;

        fn request_es(&mut self, fmt: &RtpEsFormat) -> VlcResult<Self::Es> {
            self.last_fmt = Some(fmt.clone());
            Ok(MockEs {
                sent: Vec::new(),
                destroyed: Rc::clone(&self.destroyed),
            })
        }
    }

    #[test]
    fn opus_head_extra_and_fourcc_match_upstream() {
        assert_eq!(VLC_CODEC_OPUS.to_bytes(), *b"Opus");
        assert_eq!(OPUS_HEAD_EXTRA.len(), 19);
        assert_eq!(&OPUS_HEAD_EXTRA[0..8], b"OpusHead");
        assert_eq!(OPUS_HEAD_EXTRA[8], 0x01); // version 1
        assert_eq!(OPUS_HEAD_EXTRA[9], 0x02); // 2 channels
        assert_eq!(u16::from_le_bytes([OPUS_HEAD_EXTRA[10], OPUS_HEAD_EXTRA[11]]), 0);
        assert_eq!(
            u32::from_le_bytes([
                OPUS_HEAD_EXTRA[12],
                OPUS_HEAD_EXTRA[13],
                OPUS_HEAD_EXTRA[14],
                OPUS_HEAD_EXTRA[15],
            ]),
            48_000
        );
        assert_eq!(u16::from_le_bytes([OPUS_HEAD_EXTRA[16], OPUS_HEAD_EXTRA[17]]), 0);
        assert_eq!(OPUS_HEAD_EXTRA[18], 0);
    }

    #[test]
    fn open_validates_name_clock_rate_and_channels() {
        for name in ["OPUS", "opus", "Opus"] {
            let desc = VlcSdpPt::new(name, 48_000, 2, None);
            let pt = rtp_opus_open(&desc).expect("valid Opus SDP PT must succeed");
            assert_eq!(pt.frequency, 48_000);
            assert_eq!(pt.channel_count, 2);
        }

        let bad_name = VlcSdpPt::new("PCMU", 48_000, 2, None);
        assert!(matches!(rtp_opus_open(&bad_name), Err(VlcError::Unsupported(_))));

        let bad_rate = VlcSdpPt::new("opus", 44_100, 2, None);
        assert!(matches!(rtp_opus_open(&bad_rate), Err(VlcError::Unsupported(_))));

        let bad_channels = VlcSdpPt::new("opus", 48_000, 1, None);
        assert!(matches!(
            rtp_opus_open(&bad_channels),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn init_requests_audio_opus_es_with_header() {
        let pt = rtp_opus_open(&VlcSdpPt::new("opus", 48_000, 2, None)).unwrap();
        let mut owner = MockOwner::new();
        let source = rtp_opus_init(&pt, &mut owner).unwrap();

        let fmt = owner.last_fmt.as_ref().expect("request_es must be called");
        assert_eq!(fmt.category, EsCategory::Audio);
        assert_eq!(fmt.codec, VLC_CODEC_OPUS);
        assert_eq!(fmt.extra, OPUS_HEAD_EXTRA);

        rtp_opus_destroy(&pt, source);
        assert_eq!(owner.destroyed.get(), 1);
    }

    #[test]
    fn decode_drops_empty_packets_and_forwards_payloads() {
        let pt = RtpOpusParser::open(&VlcSdpPt::new("OPUS", 48_000, 2, None)).unwrap();
        let mut owner = MockOwner::new();
        let mut source = pt.init(&mut owner).unwrap();
        let info = VlcRtpPktInfo { m: true };

        let empty = VlcFrame::new(Vec::new());
        assert!(!rtp_opus_decode(&pt, &mut source, empty, &info));
        assert!(source.es().unwrap().sent.is_empty());

        let mut payload = VlcFrame::new(vec![0xf8, 0xff, 0xfe]);
        payload.pts = vlc_tick_from_ms(20);
        assert!(rtp_opus_decode(&pt, &mut source, payload.clone(), &info));

        let sent = &source.es().unwrap().sent;
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0], payload);
    }
}
