//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/rtp.h` (RTP demux module shared declarations).
//!
//! Upstream provenance: `modules/access/rtp/rtp.h` (Copyright © 2008 Rémi Denis-Courmont),
//! licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::any::Any;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of distinct 7-bit RTP payload types (0..=127) per session.
pub const RTP_PT_MAX: usize = 128;

/// Maximum MIME subtype length in upstream `vlc_sdp_pt::name[16]` excluding NUL terminator.
pub const RTP_PT_NAME_MAX_LEN: usize = 15;

/// RTP protocol version required by RFC 3550.
pub const RTP_VERSION: u8 = 2;

/// Minimum fixed RTP header size in bytes (RFC 3550 Section 5.1).
pub const RTP_HEADER_MIN_LEN: usize = 12;

/// Default maximum number of active RTP sources (`RTP_MAX_SRC_DEFAULT`).
pub const RTP_MAX_SRC_DEFAULT: u8 = 1;

/// Default maximum forward sequence-number jump (`RTP_MAX_DROPOUT_DEFAULT`).
pub const RTP_MAX_DROPOUT_DEFAULT: u16 = 3000;

/// Default RTP source inactivity timeout in seconds (`RTP_MAX_TIMEOUT_DEFAULT`).
pub const RTP_MAX_TIMEOUT_DEFAULT: i64 = 5;

/// Default maximum backward misordered sequence distance (`RTP_MAX_MISORDER_DEFAULT`).
pub const RTP_MAX_MISORDER_DEFAULT: u16 = 100;

/// Metadata describing an SDP media section (`struct vlc_sdp_media`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcSdpMediaDesc {
    /// Media type (e.g. `"audio"`, `"video"`, `"text"`, `"application"`).
    pub media_type: String,
    /// Base transport port.
    pub port: u16,
    /// Number of contiguous transport ports (1 if unspecified).
    pub port_count: u16,
    /// Transport protocol (e.g. `"RTP/AVP"`, `"RTP/SAVP"`).
    pub protocol: String,
}

/// Container SDP media description with its associated payload type mappings (`struct vlc_sdp_media`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSdpMedia {
    /// Shared media header descriptor.
    pub desc: Arc<VlcSdpMediaDesc>,
    /// Payload type mappings declared in this SDP media section.
    pub formats: Vec<VlcSdpPt>,
}

impl Default for VlcSdpMedia {
    fn default() -> Self {
        Self {
            desc: Arc::new(VlcSdpMediaDesc::default()),
            formats: Vec::new(),
        }
    }
}

/// Payload type mapping extracted from an SDP description (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcSdpPt {
    /// Containing SDP media description (`vlc_sdp_pt::media`).
    pub media: Option<Arc<VlcSdpMediaDesc>>,
    /// RTP payload format name / MIME subtype (`vlc_sdp_pt::name`, up to 15 chars in C).
    pub name: String,
    /// RTP clock rate in Hertz (`vlc_sdp_pt::clock_rate`).
    pub clock_rate: u32,
    /// Number of channels, or `0` if unspecified (`vlc_sdp_pt::channel_count`).
    pub channel_count: u8,
    /// Format parameters from the `a=fmtp` line (`vlc_sdp_pt::parameters`).
    pub parameters: Option<String>,
}

impl VlcSdpPt {
    /// Constructs a new SDP payload type mapping, truncating `name` if it exceeds `RTP_PT_NAME_MAX_LEN`.
    pub fn new(
        media: Option<Arc<VlcSdpMediaDesc>>,
        name: impl Into<String>,
        clock_rate: u32,
        channel_count: u8,
        parameters: Option<String>,
    ) -> Self {
        let mut name_str = name.into();
        if name_str.len() > RTP_PT_NAME_MAX_LEN {
            let mut end = RTP_PT_NAME_MAX_LEN;
            while !name_str.is_char_boundary(end) {
                end -= 1;
            }
            name_str.truncate(end);
        }
        Self {
            media,
            name: name_str,
            clock_rate,
            channel_count,
            parameters,
        }
    }
}

/// Per-packet header flags passed to RTP payload parsers (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcRtpPktInfo {
    /// Marker (`M`) bit from the RTP header.
    pub m: bool,
}

/// Elementary stream format descriptor passed to `VlcRtpPtOwnerOps::request_es`.
#[derive(Debug, Clone, PartialEq)]
pub struct RtpEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub sample_rate: u32,
    pub channels: u8,
    pub frame_rate: VlcRational,
    pub language: Option<String>,
    pub extra: Vec<u8>,
}

impl Default for RtpEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            bitrate: 0,
            profile: -1,
            level: -1,
            sample_rate: 0,
            channels: 0,
            frame_rate: VlcRational::default(),
            language: None,
            extra: Vec::new(),
        }
    }
}

impl RtpEsFormat {
    /// Initializes an elementary stream format descriptor with category and codec fourcc.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }
}

/// RTP abstract output stream operations (`struct vlc_rtp_es` + `struct vlc_rtp_es_operations`).
pub trait VlcRtpEs: Send {
    /// Passes coded data for processing (`vlc_rtp_es_send`).
    fn send(&mut self, block: VlcFrame);

    /// Releases stream resources before drop (`vlc_rtp_es_destroy`).
    fn destroy(&mut self) {}
}

/// Dummy output stream that discards all packets (`vlc_rtp_es_dummy`).
#[derive(Debug, Copy, Clone, Default)]
pub struct VlcRtpEsDummy;

impl VlcRtpEs for VlcRtpEsDummy {
    fn send(&mut self, _block: VlcFrame) {}
}

/// Returns a boxed dummy RTP ES sink matching upstream `vlc_rtp_es_dummy`.
pub fn vlc_rtp_es_dummy() -> Box<dyn VlcRtpEs> {
    Box::new(VlcRtpEsDummy)
}

/// Sends a coded frame to an `VlcRtpEs` (`vlc_rtp_es_send`).
pub fn vlc_rtp_es_send(es: &mut dyn VlcRtpEs, block: VlcFrame) {
    es.send(block);
}

/// Destroys an `VlcRtpEs` (`vlc_rtp_es_destroy`).
pub fn vlc_rtp_es_destroy(mut es: Box<dyn VlcRtpEs>) {
    es.destroy();
    drop(es);
}

/// Snapshot of immutable RTP payload type metadata passed to owner callbacks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcRtpPtParams {
    /// RTP clock rate in Hertz.
    pub frequency: u32,
    /// RTP payload type number within the session (0..=127).
    pub number: u8,
    /// Channel count (0 if unspecified).
    pub channel_count: u8,
}

/// Callbacks provided by the owner of a payload type (`struct vlc_rtp_pt_owner_operations`).
pub trait VlcRtpPtOwnerOps: Send {
    /// Starts an elementary stream (`request_es`).
    fn request_es(&mut self, pt: &VlcRtpPtParams, fmt: &RtpEsFormat) -> VlcResult<Box<dyn VlcRtpEs>>;

    /// Starts a complete multiplexed stream (`request_mux`).
    fn request_mux(&mut self, pt: &VlcRtpPtParams, name: &str) -> VlcResult<Box<dyn VlcRtpEs>>;
}

/// Dummy owner implementation returning `vlc_rtp_es_dummy` for any ES/mux request.
#[derive(Debug, Copy, Clone, Default)]
pub struct VlcRtpPtDummyOwner;

impl VlcRtpPtOwnerOps for VlcRtpPtDummyOwner {
    fn request_es(&mut self, _pt: &VlcRtpPtParams, _fmt: &RtpEsFormat) -> VlcResult<Box<dyn VlcRtpEs>> {
        Ok(vlc_rtp_es_dummy())
    }

    fn request_mux(&mut self, _pt: &VlcRtpPtParams, _name: &str) -> VlcResult<Box<dyn VlcRtpEs>> {
        Ok(vlc_rtp_es_dummy())
    }
}

/// Payload type owner handle (`struct vlc_rtp_pt_owner`).
pub struct VlcRtpPtOwner {
    ops: Box<dyn VlcRtpPtOwnerOps>,
}

impl fmt::Debug for VlcRtpPtOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcRtpPtOwner").finish_non_exhaustive()
    }
}

impl Default for VlcRtpPtOwner {
    fn default() -> Self {
        Self::new(Box::new(VlcRtpPtDummyOwner))
    }
}

impl VlcRtpPtOwner {
    /// Creates an owner wrapper from concrete owner operations.
    pub fn new(ops: Box<dyn VlcRtpPtOwnerOps>) -> Self {
        Self { ops }
    }

    /// Requests an elementary stream from the owner.
    pub fn request_es(&mut self, pt: &VlcRtpPtParams, fmt: &RtpEsFormat) -> VlcResult<Box<dyn VlcRtpEs>> {
        self.ops.request_es(pt, fmt)
    }

    /// Requests a multiplexed stream from the owner.
    pub fn request_mux(&mut self, pt: &VlcRtpPtParams, name: &str) -> VlcResult<Box<dyn VlcRtpEs>> {
        self.ops.request_mux(pt, name)
    }
}

/// Payload type configuration and owner context passed into `VlcRtpPtOps`.
#[derive(Debug)]
pub struct VlcRtpPtContext {
    /// Owner callbacks (`vlc_rtp_pt::owner`).
    pub owner: VlcRtpPtOwner,
    /// RTP clock rate in Hertz (`vlc_rtp_pt::frequency`).
    pub frequency: u32,
    /// 7-bit RTP payload type number (0..=127) (`vlc_rtp_pt::number`).
    pub number: u8,
    /// Channel count, or `0` if unspecified (`vlc_rtp_pt::channel_count`).
    pub channel_count: u8,
}

impl VlcRtpPtContext {
    /// Returns a copy of the scalar payload type parameters.
    pub const fn params(&self) -> VlcRtpPtParams {
        VlcRtpPtParams {
            frequency: self.frequency,
            number: self.number,
            channel_count: self.channel_count,
        }
    }

    /// Requests an elementary stream from this payload type's owner (`vlc_rtp_pt_request_es`).
    pub fn request_es(&mut self, fmt: &RtpEsFormat) -> VlcResult<Box<dyn VlcRtpEs>> {
        let params = self.params();
        self.owner.request_es(&params, fmt)
    }

    /// Requests a multiplexed stream from this payload type's owner (`vlc_rtp_pt_request_mux`).
    pub fn request_mux(&mut self, name: &str) -> VlcResult<Box<dyn VlcRtpEs>> {
        let params = self.params();
        self.owner.request_mux(&params, name)
    }
}

/// Payload format operations (`struct vlc_rtp_pt_operations`).
pub trait VlcRtpPtOps: Send {
    /// Releases any resources owned by the payload type itself (`release`).
    fn release(&mut self, _ctx: &mut VlcRtpPtContext) {}

    /// Initializes per-source state for an active SSRC+PT association (`init`).
    fn init(&mut self, ctx: &mut VlcRtpPtContext) -> Box<dyn Any + Send>;

    /// Deinitializes per-source state (`destroy`).
    fn destroy(&mut self, _ctx: &mut VlcRtpPtContext, _data: Box<dyn Any + Send>) {}

    /// Processes a received RTP packet payload (`decode`).
    fn decode(
        &mut self,
        ctx: &mut VlcRtpPtContext,
        data: &mut (dyn Any + Send),
        block: VlcFrame,
        info: &VlcRtpPktInfo,
    );
}

/// RTP payload type within a session (`struct vlc_rtp_pt` / `rtp_pt_t`).
pub struct VlcRtpPt {
    pub ctx: VlcRtpPtContext,
    ops: Box<dyn VlcRtpPtOps>,
}

impl fmt::Debug for VlcRtpPt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcRtpPt")
            .field("number", &self.ctx.number)
            .field("frequency", &self.ctx.frequency)
            .field("channel_count", &self.ctx.channel_count)
            .finish_non_exhaustive()
    }
}

impl VlcRtpPt {
    /// Constructs a validated `VlcRtpPt` (payload type number must be 0..=127).
    pub fn new(
        ops: Box<dyn VlcRtpPtOps>,
        owner: VlcRtpPtOwner,
        frequency: u32,
        number: u8,
        channel_count: u8,
    ) -> VlcResult<Self> {
        if usize::from(number) >= RTP_PT_MAX {
            return Err(VlcError::InvalidArg(format!(
                "RTP payload type {number} exceeds 7-bit maximum (127)"
            )));
        }
        Ok(Self {
            ctx: VlcRtpPtContext {
                owner,
                frequency,
                number,
                channel_count,
            },
            ops,
        })
    }

    /// Binds this payload type to a source (`vlc_rtp_pt_begin`).
    pub fn begin(&mut self) -> Box<dyn Any + Send> {
        self.ops.init(&mut self.ctx)
    }

    /// Unbinds this payload type from a source (`vlc_rtp_pt_end`).
    pub fn end(&mut self, data: Box<dyn Any + Send>) {
        self.ops.destroy(&mut self.ctx, data);
    }

    /// Decodes a packet payload for an active source binding (`vlc_rtp_pt_decode`).
    pub fn decode(&mut self, data: &mut (dyn Any + Send), pkt: VlcFrame, info: &VlcRtpPktInfo) {
        self.ops.decode(&mut self.ctx, data, pkt, info);
    }

    /// Requests an elementary stream (`vlc_rtp_pt_request_es`).
    pub fn request_es(&mut self, fmt: &RtpEsFormat) -> VlcResult<Box<dyn VlcRtpEs>> {
        self.ctx.request_es(fmt)
    }

    /// Requests a multiplexed stream (`vlc_rtp_pt_request_mux`).
    pub fn request_mux(&mut self, name: &str) -> VlcResult<Box<dyn VlcRtpEs>> {
        self.ctx.request_mux(name)
    }

    /// Destroys the payload type (`vlc_rtp_pt_release`).
    pub fn release(mut self) {
        self.ops.release(&mut self.ctx);
    }
}

/// Alias matching upstream `rtp_pt_t`.
pub type RtpPt = VlcRtpPt;

/// Destroys a payload type parameter set (`vlc_rtp_pt_release`).
pub fn vlc_rtp_pt_release(pt: VlcRtpPt) {
    pt.release();
}

/// Binds a payload type to an RTP source (`vlc_rtp_pt_begin`).
pub fn vlc_rtp_pt_begin(pt: &mut VlcRtpPt) -> Box<dyn Any + Send> {
    pt.begin()
}

/// Unbinds a payload type from an RTP source (`vlc_rtp_pt_end`).
pub fn vlc_rtp_pt_end(pt: &mut VlcRtpPt, data: Box<dyn Any + Send>) {
    pt.end(data);
}

/// Processes an RTP payload packet (`vlc_rtp_pt_decode`).
pub fn vlc_rtp_pt_decode(pt: &mut VlcRtpPt, data: &mut (dyn Any + Send), pkt: VlcFrame, info: &VlcRtpPktInfo) {
    pt.decode(data, pkt, info);
}

/// Requests an elementary stream from the payload type's owner (`vlc_rtp_pt_request_es`).
pub fn vlc_rtp_pt_request_es(pt: &mut VlcRtpPt, fmt: &RtpEsFormat) -> VlcResult<Box<dyn VlcRtpEs>> {
    pt.request_es(fmt)
}

/// Requests a multiplexed stream from the payload type's owner (`vlc_rtp_pt_request_mux`).
pub fn vlc_rtp_pt_request_mux(pt: &mut VlcRtpPt, name: &str) -> VlcResult<Box<dyn VlcRtpEs>> {
    pt.request_mux(name)
}

/// Extracts the 7-bit RTP payload type number from a raw RTP packet (`rtp_ptype`).
pub fn rtp_ptype(block: &VlcFrame) -> Option<u8> {
    block.data.get(1).map(|b| b & 0x7F)
}

/// Callback prototype for an RTP payload format parser (`vlc_rtp_parser_cb`).
pub type VlcRtpParserCb = fn(desc: &VlcSdpPt, owner: VlcRtpPtOwner, number: u8) -> VlcResult<VlcRtpPt>;

/// Registry of RTP payload format parser callbacks mapped by `media/name` or MIME subtype.
#[derive(Default)]
pub struct VlcRtpParserRegistry {
    parsers: HashMap<String, VlcRtpParserCb>,
}

impl VlcRtpParserRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a parser callback under an SDP subtype key (matched case-insensitively).
    pub fn register(&mut self, name: impl AsRef<str>, cb: VlcRtpParserCb) {
        self.parsers.insert(name.as_ref().to_ascii_lowercase(), cb);
    }

    /// Instantiates a payload type from an SDP description (`vlc_rtp_pt_instantiate`).
    pub fn instantiate(
        &self,
        desc: &VlcSdpPt,
        owner: VlcRtpPtOwner,
        number: u8,
    ) -> VlcResult<VlcRtpPt> {
        if desc.clock_rate == 0 {
            return Err(VlcError::InvalidArg("SDP payload clock_rate must be non-zero".into()));
        }
        let media_prefix = desc
            .media
            .as_ref()
            .map(|m| m.media_type.to_ascii_lowercase())
            .unwrap_or_default();
        let subtype = desc.name.to_ascii_lowercase();
        let qualified = if media_prefix.is_empty() {
            subtype.clone()
        } else {
            format!("{media_prefix}/{subtype}")
        };

        let cb = self
            .parsers
            .get(&qualified)
            .or_else(|| self.parsers.get(&subtype))
            .copied()
            .ok_or_else(|| VlcError::NotFound(format!("no RTP parser registered for {qualified}")))?;

        cb(desc, owner, number)
    }
}

/// Instantiates an RTP payload type from an SDP descriptor (`vlc_rtp_pt_instantiate`).
pub fn vlc_rtp_pt_instantiate(
    registry: &VlcRtpParserRegistry,
    desc: &VlcSdpPt,
    owner: VlcRtpPtOwner,
    number: u8,
) -> VlcResult<VlcRtpPt> {
    registry.instantiate(desc, owner, number)
}

/// Parsed RFC 3550 fixed + optional header fields and payload slice bounds.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RtpPacketHeader {
    pub version: u8,
    pub padding: bool,
    pub extension: bool,
    pub csrc_count: u8,
    pub marker: bool,
    pub payload_type: u8,
    pub sequence_number: u16,
    pub timestamp: u32,
    pub ssrc: u32,
    pub payload_offset: usize,
    pub payload_end: usize,
}

impl RtpPacketHeader {
    /// Parses and validates an RFC 3550 RTP packet header and computes payload slice bounds.
    pub fn parse(raw: &[u8]) -> VlcResult<Self> {
        if raw.len() < RTP_HEADER_MIN_LEN {
            return Err(VlcError::InvalidArg(format!(
                "RTP packet too short: {} bytes < {RTP_HEADER_MIN_LEN}",
                raw.len()
            )));
        }

        let b0 = raw[0];
        let version = b0 >> 6;
        if version != RTP_VERSION {
            return Err(VlcError::Unsupported(format!(
                "unsupported RTP version {version} (expected {RTP_VERSION})"
            )));
        }

        let padding = (b0 & 0x20) != 0;
        let extension = (b0 & 0x10) != 0;
        let csrc_count = b0 & 0x0F;

        let b1 = raw[1];
        let marker = (b1 & 0x80) != 0;
        let payload_type = b1 & 0x7F;
        let sequence_number = u16::from_be_bytes([raw[2], raw[3]]);
        let timestamp = u32::from_be_bytes([raw[4], raw[5], raw[6], raw[7]]);
        let ssrc = u32::from_be_bytes([raw[8], raw[9], raw[10], raw[11]]);

        let mut offset = RTP_HEADER_MIN_LEN + usize::from(csrc_count) * 4;
        if raw.len() < offset {
            return Err(VlcError::InvalidArg("RTP packet truncated inside CSRC list".into()));
        }

        if extension {
            if raw.len() < offset + 4 {
                return Err(VlcError::InvalidArg("RTP packet truncated inside extension header".into()));
            }
            let ext_words = usize::from(u16::from_be_bytes([raw[offset + 2], raw[offset + 3]]));
            offset += 4 + ext_words * 4;
            if raw.len() < offset {
                return Err(VlcError::InvalidArg("RTP packet truncated inside extension body".into()));
            }
        }

        let mut end = raw.len();
        if padding {
            let pad_len = usize::from(*raw.last().ok_or_else(|| {
                VlcError::InvalidArg("RTP packet empty when checking padding".into())
            })?);
            if pad_len == 0 || end < offset + pad_len {
                return Err(VlcError::InvalidArg("invalid RTP padding length".into()));
            }
            end -= pad_len;
        }

        Ok(Self {
            version,
            padding,
            extension,
            csrc_count,
            marker,
            payload_type,
            sequence_number,
            timestamp,
            ssrc,
            payload_offset: offset,
            payload_end: end,
        })
    }
}

/// Configuration for `RtpSession`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RtpSessionConfig {
    pub max_dropout: u16,
    pub max_misorder: u16,
    pub max_src: u8,
    pub timeout: VlcTick,
}

impl Default for RtpSessionConfig {
    fn default() -> Self {
        Self {
            max_dropout: RTP_MAX_DROPOUT_DEFAULT,
            max_misorder: RTP_MAX_MISORDER_DEFAULT,
            max_src: RTP_MAX_SRC_DEFAULT,
            timeout: vlc_tick_from_sec(RTP_MAX_TIMEOUT_DEFAULT),
        }
    }
}

#[derive(Debug)]
struct QueuedRtpPacket {
    payload_type: u8,
    marker: bool,
    deadline: VlcTick,
    payload: VlcFrame,
}

struct RtpSource {
    ssrc: u32,
    max_seq: u16,
    cycles: u32,
    last_rx: VlcTick,
    active_pt: Option<(u8, Box<dyn Any + Send>)>,
    queue: BTreeMap<u32, QueuedRtpPacket>,
}

impl RtpSource {
    fn new(ssrc: u32, seq: u16, rx_time: VlcTick) -> Self {
        Self {
            ssrc,
            max_seq: seq,
            cycles: 0,
            last_rx: rx_time,
            active_pt: None,
            queue: BTreeMap::new(),
        }
    }

    fn update_seq(&mut self, seq: u16, max_dropout: u16, max_misorder: u16) -> VlcResult<u32> {
        let udelta = seq.wrapping_sub(self.max_seq);
        if udelta < max_dropout {
            if seq < self.max_seq {
                self.cycles = self.cycles.wrapping_add(1);
            }
            self.max_seq = seq;
            Ok((self.cycles << 16) | u32::from(seq))
        } else if udelta <= u16::MAX.wrapping_sub(max_misorder) {
            Err(VlcError::InvalidArg(format!(
                "RTP sequence {seq} outside dropout({max_dropout})/misorder({max_misorder}) window from {}",
                self.max_seq
            )))
        } else {
            let cycles = if seq > self.max_seq {
                self.cycles.wrapping_sub(1)
            } else {
                self.cycles
            };
            Ok((cycles << 16) | u32::from(seq))
        }
    }
}

/// RTP session state managing registered payload types and active sources (`rtp_session_t`).
pub struct RtpSession {
    config: RtpSessionConfig,
    payload_types: Vec<Option<VlcRtpPt>>,
    sources: Vec<RtpSource>,
}

impl fmt::Debug for RtpSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let pt_count = self.payload_types.iter().filter(|pt| pt.is_some()).count();
        f.debug_struct("RtpSession")
            .field("config", &self.config)
            .field("registered_payload_types", &pt_count)
            .field("active_sources", &self.sources.len())
            .finish()
    }
}

impl Default for RtpSession {
    fn default() -> Self {
        Self::new()
    }
}

impl RtpSession {
    /// Creates an RTP session with default parameters (`rtp_session_create`).
    pub fn new() -> Self {
        Self::with_config(RtpSessionConfig::default())
    }

    /// Creates an RTP session with custom parameters (`rtp_session_create_custom`).
    pub fn with_config(config: RtpSessionConfig) -> Self {
        let mut payload_types = Vec::with_capacity(RTP_PT_MAX);
        payload_types.resize_with(RTP_PT_MAX, || None);
        Self {
            config,
            payload_types,
            sources: Vec::new(),
        }
    }

    /// Returns the session configuration.
    pub const fn config(&self) -> RtpSessionConfig {
        self.config
    }

    /// Returns the number of currently active RTP sources.
    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    /// Registers a payload type in this session (`rtp_add_type`).
    pub fn add_type(&mut self, pt: VlcRtpPt) -> VlcResult<()> {
        let idx = usize::from(pt.ctx.number);
        if idx >= RTP_PT_MAX {
            return Err(VlcError::InvalidArg(format!(
                "RTP payload type {} out of range 0..128",
                pt.ctx.number
            )));
        }
        if pt.ctx.frequency == 0 {
            return Err(VlcError::InvalidArg("RTP payload type frequency must be non-zero".into()));
        }
        if self.payload_types[idx].is_some() {
            return Err(VlcError::InvalidArg(format!(
                "RTP payload type {} already registered",
                pt.ctx.number
            )));
        }
        self.payload_types[idx] = Some(pt);
        Ok(())
    }

    /// Parses an incoming RTP packet and queues it for its SSRC (`rtp_queue`).
    pub fn queue(&mut self, block: VlcFrame) -> VlcResult<()> {
        let hdr = RtpPacketHeader::parse(&block.data)?;
        let rx_time = if block.pts != VLC_TICK_INVALID {
            block.pts
        } else {
            VLC_TICK_0
        };

        let src_idx = if let Some(pos) = self.sources.iter().position(|s| s.ssrc == hdr.ssrc) {
            pos
        } else {
            if self.config.max_src == 0 {
                return Err(VlcError::InvalidArg("RTP session max_src is 0".into()));
            }
            if self.sources.len() >= usize::from(self.config.max_src) {
                if let Some((oldest_idx, _)) = self
                    .sources
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, s)| s.last_rx)
                {
                    let mut evicted = self.sources.remove(oldest_idx);
                    self.release_source_pt(&mut evicted);
                }
            }
            self.sources
                .push(RtpSource::new(hdr.ssrc, hdr.sequence_number, rx_time));
            self.sources.len() - 1
        };

        let ext_seq = {
            let src = &mut self.sources[src_idx];
            src.last_rx = rx_time;
            src.update_seq(
                hdr.sequence_number,
                self.config.max_dropout,
                self.config.max_misorder,
            )?
        };

        let mut payload = VlcFrame::new(block.data[hdr.payload_offset..hdr.payload_end].to_vec());
        payload.pts = block.pts;
        payload.dts = block.dts;
        payload.length = block.length;
        payload.flags = block.flags;
        payload.nb_samples = block.nb_samples;

        let src = &mut self.sources[src_idx];
        src.queue.entry(ext_seq).or_insert(QueuedRtpPacket {
            payload_type: hdr.payload_type,
            marker: hdr.marker,
            deadline: block.pts,
            payload,
        });

        Ok(())
    }

    /// Dequeues and decodes packets whose deadline is `<= now`, returning `(has_more, next_deadline)` (`rtp_dequeue`).
    pub fn dequeue(&mut self, now: VlcTick) -> (bool, Option<VlcTick>) {
        // Expire timed-out sources first.
        if self.config.timeout > 0 {
            let mut idx = 0;
            while idx < self.sources.len() {
                let expired = self.sources[idx].last_rx != VLC_TICK_INVALID
                    && now.saturating_sub(self.sources[idx].last_rx) >= self.config.timeout;
                if expired {
                    let mut src = self.sources.remove(idx);
                    self.release_source_pt(&mut src);
                } else {
                    idx += 1;
                }
            }
        }

        let mut next_deadline: Option<VlcTick> = None;

        for src_idx in 0..self.sources.len() {
            loop {
                let next_key = match self.sources[src_idx].queue.first_key_value() {
                    Some((&seq, pkt)) => {
                        if pkt.deadline != VLC_TICK_INVALID && pkt.deadline > now {
                            next_deadline = Some(match next_deadline {
                                Some(cur) => cur.min(pkt.deadline),
                                None => pkt.deadline,
                            });
                            None
                        } else {
                            Some(seq)
                        }
                    }
                    None => None,
                };

                let Some(seq) = next_key else {
                    break;
                };

                let Some(pkt) = self.sources[src_idx].queue.remove(&seq) else {
                    break;
                };

                let pt_idx = usize::from(pkt.payload_type);
                if self.payload_types.get(pt_idx).and_then(|p| p.as_ref()).is_none() {
                    continue;
                }

                let need_rebind = match self.sources[src_idx].active_pt.as_ref() {
                    Some((cur_pt, _)) => *cur_pt != pkt.payload_type,
                    None => true,
                };

                if need_rebind {
                    if let Some((old_pt, old_data)) = self.sources[src_idx].active_pt.take() {
                        if let Some(Some(pt)) = self.payload_types.get_mut(usize::from(old_pt)) {
                            pt.end(old_data);
                        }
                    }
                    if let Some(Some(pt)) = self.payload_types.get_mut(pt_idx) {
                        let data = pt.begin();
                        self.sources[src_idx].active_pt = Some((pkt.payload_type, data));
                    }
                }

                if let (Some(Some(pt)), Some((_, data))) = (
                    self.payload_types.get_mut(pt_idx),
                    self.sources[src_idx].active_pt.as_mut(),
                ) {
                    let info = VlcRtpPktInfo { m: pkt.marker };
                    pt.decode(&mut **data, pkt.payload, &info);
                }
            }
        }

        (next_deadline.is_some(), next_deadline)
    }

    /// Releases all active source bindings and registered payload types (`rtp_session_destroy`).
    pub fn destroy(mut self) {
        let mut sources = std::mem::take(&mut self.sources);
        for src in &mut sources {
            self.release_source_pt(src);
        }
        for pt in self.payload_types.drain(..).flatten() {
            pt.release();
        }
    }

    fn release_source_pt(&mut self, src: &mut RtpSource) {
        if let Some((pt_num, data)) = src.active_pt.take() {
            if let Some(Some(pt)) = self.payload_types.get_mut(usize::from(pt_num)) {
                pt.end(data);
            }
        }
    }
}

/// Creates a default `RtpSession` (`rtp_session_create`).
pub fn rtp_session_create() -> RtpSession {
    RtpSession::new()
}

/// Creates a custom `RtpSession` (`rtp_session_create_custom`).
pub fn rtp_session_create_custom(
    max_dropout: u16,
    max_misorder: u16,
    max_src: u8,
    timeout: VlcTick,
) -> RtpSession {
    RtpSession::with_config(RtpSessionConfig {
        max_dropout,
        max_misorder,
        max_src,
        timeout,
    })
}

/// Destroys an `RtpSession` (`rtp_session_destroy`).
pub fn rtp_session_destroy(ses: RtpSession) {
    ses.destroy();
}

/// Queues a raw RTP packet into `ses` (`rtp_queue`).
pub fn rtp_queue(ses: &mut RtpSession, block: VlcFrame) -> VlcResult<()> {
    ses.queue(block)
}

/// Dequeues packets ready by `now` from `ses` (`rtp_dequeue`).
pub fn rtp_dequeue(ses: &mut RtpSession, now: VlcTick) -> (bool, Option<VlcTick>) {
    ses.dequeue(now)
}

/// Registers a payload type in `ses` (`rtp_add_type`).
pub fn rtp_add_type(ses: &mut RtpSession, pt: VlcRtpPt) -> VlcResult<()> {
    ses.add_type(pt)
}

/// Instantiates and registers all matching SDP media payload types into `ses` (`vlc_rtp_add_media_types`).
pub fn vlc_rtp_add_media_types(
    registry: &VlcRtpParserRegistry,
    ses: &mut RtpSession,
    media: &VlcSdpMedia,
    owner_factory: &mut dyn FnMut() -> VlcRtpPtOwner,
) -> VlcResult<usize> {
    let mut added = 0usize;
    for (idx, desc) in media.formats.iter().enumerate() {
        let number = u8::try_from(idx).map_err(|_| {
            VlcError::InvalidArg("SDP media exceeds 128 payload types".into())
        })?;
        if usize::from(number) >= RTP_PT_MAX {
            break;
        }
        if let Ok(pt) = vlc_rtp_pt_instantiate(registry, desc, owner_factory(), number) {
            ses.add_type(pt)?;
            added += 1;
        }
    }
    Ok(added)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct RecordingEs {
        frames: Arc<Mutex<Vec<(Vec<u8>, VlcTick)>>>,
    }

    impl VlcRtpEs for RecordingEs {
        fn send(&mut self, block: VlcFrame) {
            self.frames
                .lock()
                .expect("mutex poisoned")
                .push((block.data, block.pts));
        }
    }

    struct RecordingOwner {
        frames: Arc<Mutex<Vec<(Vec<u8>, VlcTick)>>>,
        requested_codecs: Arc<Mutex<Vec<VlcFourcc>>>,
    }

    impl VlcRtpPtOwnerOps for RecordingOwner {
        fn request_es(
            &mut self,
            _pt: &VlcRtpPtParams,
            fmt: &RtpEsFormat,
        ) -> VlcResult<Box<dyn VlcRtpEs>> {
            self.requested_codecs
                .lock()
                .expect("mutex poisoned")
                .push(fmt.codec);
            Ok(Box::new(RecordingEs {
                frames: Arc::clone(&self.frames),
            }))
        }

        fn request_mux(&mut self, _pt: &VlcRtpPtParams, _name: &str) -> VlcResult<Box<dyn VlcRtpEs>> {
            Ok(vlc_rtp_es_dummy())
        }
    }

    struct TestPtOps {
        released: Arc<Mutex<bool>>,
        markers: Arc<Mutex<Vec<bool>>>,
    }

    struct TestSourceState {
        es: Box<dyn VlcRtpEs>,
    }

    impl VlcRtpPtOps for TestPtOps {
        fn release(&mut self, _ctx: &mut VlcRtpPtContext) {
            *self.released.lock().expect("mutex poisoned") = true;
        }

        fn init(&mut self, ctx: &mut VlcRtpPtContext) -> Box<dyn Any + Send> {
            let fmt = RtpEsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"opus"));
            let es = ctx.request_es(&fmt).unwrap_or_else(|_| vlc_rtp_es_dummy());
            Box::new(TestSourceState { es })
        }

        fn destroy(&mut self, _ctx: &mut VlcRtpPtContext, data: Box<dyn Any + Send>) {
            if let Ok(state) = data.downcast::<TestSourceState>() {
                vlc_rtp_es_destroy(state.es);
            }
        }

        fn decode(
            &mut self,
            _ctx: &mut VlcRtpPtContext,
            data: &mut (dyn Any + Send),
            block: VlcFrame,
            info: &VlcRtpPktInfo,
        ) {
            self.markers.lock().expect("mutex poisoned").push(info.m);
            if let Some(state) = data.downcast_mut::<TestSourceState>() {
                vlc_rtp_es_send(&mut *state.es, block);
            }
        }
    }

    fn make_rtp_packet(pt: u8, marker: bool, seq: u16, ts: u32, ssrc: u32, payload: &[u8]) -> Vec<u8> {
        let mut pkt = Vec::with_capacity(RTP_HEADER_MIN_LEN + payload.len());
        pkt.push(RTP_VERSION << 6);
        pkt.push((u8::from(marker) << 7) | (pt & 0x7F));
        pkt.extend_from_slice(&seq.to_be_bytes());
        pkt.extend_from_slice(&ts.to_be_bytes());
        pkt.extend_from_slice(&ssrc.to_be_bytes());
        pkt.extend_from_slice(payload);
        pkt
    }

    #[test]
    fn constants_and_rtp_ptype() {
        assert_eq!(RTP_MAX_SRC_DEFAULT, 1);
        assert_eq!(RTP_MAX_DROPOUT_DEFAULT, 3000);
        assert_eq!(RTP_MAX_TIMEOUT_DEFAULT, 5);
        assert_eq!(RTP_MAX_MISORDER_DEFAULT, 100);

        let raw = make_rtp_packet(96, true, 1, 1000, 0x1234_5678, b"abc");
        let frame = VlcFrame::new(raw);
        assert_eq!(rtp_ptype(&frame), Some(96));
        assert_eq!(rtp_ptype(&VlcFrame::new(vec![0x80])), None);
    }

    #[test]
    fn rtp_header_parsing_with_csrc_extension_and_padding() {
        let mut raw = Vec::new();
        // V=2, P=1, X=1, CC=1
        raw.push((RTP_VERSION << 6) | 0x20 | 0x10 | 0x01);
        // M=1, PT=111
        raw.push(0x80 | 111);
        raw.extend_from_slice(&42u16.to_be_bytes());
        raw.extend_from_slice(&90_000u32.to_be_bytes());
        raw.extend_from_slice(&0xCAFE_BABEu32.to_be_bytes());
        // 1 CSRC
        raw.extend_from_slice(&0x0102_0304u32.to_be_bytes());
        // Extension header: profile 0xBEDE, length = 1 word (4 bytes)
        raw.extend_from_slice(&0xBEDEu16.to_be_bytes());
        raw.extend_from_slice(&1u16.to_be_bytes());
        raw.extend_from_slice(&[0xAA, 0xBB, 0xCC, 0xDD]);
        // Payload + 3 bytes padding
        raw.extend_from_slice(b"hello");
        raw.extend_from_slice(&[0x00, 0x00, 0x03]);

        let hdr = RtpPacketHeader::parse(&raw).expect("valid RTP packet");
        assert!(hdr.marker);
        assert_eq!(hdr.payload_type, 111);
        assert_eq!(hdr.sequence_number, 42);
        assert_eq!(hdr.timestamp, 90_000);
        assert_eq!(hdr.ssrc, 0xCAFE_BABE);
        assert_eq!(&raw[hdr.payload_offset..hdr.payload_end], b"hello");
    }

    #[test]
    fn session_reorders_and_dispatches_to_payload_type() {
        let frames = Arc::new(Mutex::new(Vec::new()));
        let codecs = Arc::new(Mutex::new(Vec::new()));
        let released = Arc::new(Mutex::new(false));
        let markers = Arc::new(Mutex::new(Vec::new()));

        let owner = VlcRtpPtOwner::new(Box::new(RecordingOwner {
            frames: Arc::clone(&frames),
            requested_codecs: Arc::clone(&codecs),
        }));
        let pt = VlcRtpPt::new(
            Box::new(TestPtOps {
                released: Arc::clone(&released),
                markers: Arc::clone(&markers),
            }),
            owner,
            48_000,
            96,
            2,
        )
        .expect("valid PT");

        let mut ses = rtp_session_create();
        rtp_add_type(&mut ses, pt).expect("register PT 96");

        // Enqueue seq 11 (later) then seq 10 (earlier) out of order.
        let mut f11 = VlcFrame::new(make_rtp_packet(96, true, 11, 960, 0x1111, b"second"));
        f11.pts = vlc_tick_from_ms(20);
        let mut f10 = VlcFrame::new(make_rtp_packet(96, false, 10, 480, 0x1111, b"first"));
        f10.pts = vlc_tick_from_ms(10);

        rtp_queue(&mut ses, f11).expect("queue seq 11");
        rtp_queue(&mut ses, f10).expect("queue seq 10");

        let (has_more, next_deadline) = rtp_dequeue(&mut ses, vlc_tick_from_ms(15));
        assert!(has_more);
        assert_eq!(next_deadline, Some(vlc_tick_from_ms(20)));
        assert_eq!(
            *frames.lock().expect("mutex poisoned"),
            vec![(b"first".to_vec(), vlc_tick_from_ms(10))]
        );

        let (has_more, next_deadline) = rtp_dequeue(&mut ses, vlc_tick_from_ms(25));
        assert!(!has_more);
        assert_eq!(next_deadline, None);
        assert_eq!(
            *frames.lock().expect("mutex poisoned"),
            vec![
                (b"first".to_vec(), vlc_tick_from_ms(10)),
                (b"second".to_vec(), vlc_tick_from_ms(20)),
            ]
        );
        assert_eq!(*markers.lock().expect("mutex poisoned"), vec![false, true]);
        assert_eq!(
            *codecs.lock().expect("mutex poisoned"),
            vec![VlcFourcc::from_bytes(*b"opus")]
        );

        rtp_session_destroy(ses);
        assert!(*released.lock().expect("mutex poisoned"));
    }

    #[test]
    fn parser_registry_and_media_instantiation() {
        fn opus_parser(desc: &VlcSdpPt, owner: VlcRtpPtOwner, number: u8) -> VlcResult<VlcRtpPt> {
            struct NoopOps;
            impl VlcRtpPtOps for NoopOps {
                fn init(&mut self, _ctx: &mut VlcRtpPtContext) -> Box<dyn Any + Send> {
                    Box::new(())
                }
                fn decode(
                    &mut self,
                    _ctx: &mut VlcRtpPtContext,
                    _data: &mut (dyn Any + Send),
                    _block: VlcFrame,
                    _info: &VlcRtpPktInfo,
                ) {
                }
            }
            VlcRtpPt::new(Box::new(NoopOps), owner, desc.clock_rate, number, desc.channel_count)
        }

        let mut registry = VlcRtpParserRegistry::new();
        registry.register("audio/opus", opus_parser);

        let media_desc = Arc::new(VlcSdpMediaDesc {
            media_type: "audio".into(),
            port: 5004,
            port_count: 1,
            protocol: "RTP/AVP".into(),
        });
        let pt_desc = VlcSdpPt::new(Some(Arc::clone(&media_desc)), "opus", 48_000, 2, None);
        let media = VlcSdpMedia {
            desc: media_desc,
            formats: vec![pt_desc],
        };

        let mut ses = rtp_session_create_custom(
            RTP_MAX_DROPOUT_DEFAULT,
            RTP_MAX_MISORDER_DEFAULT,
            2,
            vlc_tick_from_sec(RTP_MAX_TIMEOUT_DEFAULT),
        );
        let count = vlc_rtp_add_media_types(
            &registry,
            &mut ses,
            &media,
            &mut || VlcRtpPtOwner::default(),
        )
        .expect("register media types");
        assert_eq!(count, 1);
        rtp_session_destroy(ses);
    }
}
