//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/rtp.c`
//! (and supporting declarations from `rtp.h`, `sdp.h`, and `input.h`).
//!
//! Upstream provenance:
//! - File: `modules/access/rtp/rtp.c`
//! - Copyright (C) 2001-2005 VLC authors and VideoLAN
//! - Copyright (C) 2007-2009 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Real-Time Protocol (RTP) input and SDP/URL demux module.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// IANA protocol number for UDP.
pub const IPPROTO_UDP: u8 = 17;
/// IANA protocol number for DCCP (`#ifndef IPPROTO_DCCP` in `rtp.c`).
pub const IPPROTO_DCCP: u8 = 33;
/// Linux DCCP socket type (`#define SOCK_DCCP 6` in `rtp.c`).
pub const SOCK_DCCP: i32 = 6;

/// Default RTP destination port (`avt-profile-1` port 5004).
pub const RTP_DEFAULT_PORT: u16 = 5004;
/// Maximum accepted SDP payload length in bytes (`65536` in `OpenSDP`).
pub const RTP_MAX_SDP_SIZE: usize = 65_536;
/// Stack buffer size for `"<media>/<name>"` module matching (`char modname[32]`).
pub const RTP_MAX_MODNAME_LEN: usize = 32;
/// UDP-Lite checksum coverage passed to `net_SetCSCov(fd, -1, 12)`.
pub const RTP_CSCOV_BYTES: i32 = 12;

/// Default maximum distinct active RTP sources (`RTP_MAX_SRC_DEFAULT`).
pub const RTP_MAX_SRC_DEFAULT: u8 = 1;
/// Default maximum RTP sequence number dropout (`RTP_MAX_DROPOUT_DEFAULT`).
pub const RTP_MAX_DROPOUT_DEFAULT: u16 = 3000;
/// Default RTP source timeout in seconds (`RTP_MAX_TIMEOUT_DEFAULT`).
pub const RTP_MAX_TIMEOUT_DEFAULT: i64 = 5;
/// Default maximum RTP sequence number misordering (`RTP_MAX_MISORDER_DEFAULT`).
pub const RTP_MAX_MISORDER_DEFAULT: u16 = 100;

/// Module descriptor metadata constants matching `vlc_module_begin()` in `rtp.c`.
pub const RTP_MODULE_SHORTNAME: &str = "RTP";
pub const RTP_MODULE_DESCRIPTION: &str = "Real-Time Protocol (RTP) input";
pub const RTP_DEMUX_CAPABILITY: &str = "demux";
pub const RTP_DEMUX_PRIORITY: i32 = 55;
pub const RTP_ACCESS_CAPABILITY: &str = "access";
pub const RTP_ACCESS_PRIORITY: i32 = 0;
pub const RTP_SHORTCUTS: [&str; 2] = ["dccp", "rtp"];

/// Transport protocol selected by `OpenURL` based on demux/access name.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TransportProtocol {
    Udp,
    Dccp,
}

impl TransportProtocol {
    /// Maps a VLC access/demux name (`"rtp"` or `"dccp"`, case-insensitive)
    /// to its transport protocol.
    pub fn from_demux_name(name: &str) -> VlcResult<Self> {
        if name.eq_ignore_ascii_case("dccp") {
            Ok(Self::Dccp)
        } else if name.eq_ignore_ascii_case("rtp") {
            Ok(Self::Udp)
        } else {
            Err(VlcError::Generic(format!("unsupported RTP scheme: {name}")))
        }
    }

    /// Returns the IANA IP protocol number (`IPPROTO_UDP` or `IPPROTO_DCCP`).
    pub const fn ipproto(self) -> u8 {
        match self {
            Self::Udp => IPPROTO_UDP,
            Self::Dccp => IPPROTO_DCCP,
        }
    }
}

/// Configuration variables defined in `rtp.c`'s `vlc_module_begin()` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpModuleConfig {
    /// `"rtcp-port"` (0..=65535; 0 means multiplexed RTP/RTCP).
    pub rtcp_port: u16,
    /// `"srtp-key"` (32-character hexadecimal master key when SRTP is enabled).
    pub srtp_key: String,
    /// `"srtp-salt"` (28-character hexadecimal master salt when SRTP is enabled).
    pub srtp_salt: String,
    /// `"rtp-max-src"` (1..=255).
    pub rtp_max_src: u8,
    /// `"rtp-timeout"` (seconds before an inactive RTP source expires).
    pub rtp_timeout_sec: i64,
    /// `"rtp-max-dropout"` (0..=32767).
    pub rtp_max_dropout: u16,
    /// `"rtp-max-misorder"` (0..=32767).
    pub rtp_max_misorder: u16,
    /// `"network-caching"` in milliseconds, queried by `DEMUX_GET_PTS_DELAY`.
    pub network_caching_ms: i64,
    /// `"dccp-service"` value set for DCCP connections (`"RTPV"`).
    pub dccp_service: String,
    /// Whether DCCP socket support is compiled/enabled on the host platform.
    pub dccp_supported: bool,
}

impl Default for RtpModuleConfig {
    fn default() -> Self {
        Self {
            rtcp_port: 0,
            srtp_key: String::new(),
            srtp_salt: String::new(),
            rtp_max_src: RTP_MAX_SRC_DEFAULT,
            rtp_timeout_sec: RTP_MAX_TIMEOUT_DEFAULT,
            rtp_max_dropout: RTP_MAX_DROPOUT_DEFAULT,
            rtp_max_misorder: RTP_MAX_MISORDER_DEFAULT,
            network_caching_ms: 1000,
            dccp_service: "RTPV".to_owned(),
            dccp_supported: true,
        }
    }
}

impl RtpModuleConfig {
    /// Validates option ranges declared in `rtp.c`.
    pub fn validate(&self) -> VlcResult<()> {
        if self.rtp_max_src < 1 {
            return Err(VlcError::InvalidArg(
                "rtp-max-src must be in 1..=255".to_owned(),
            ));
        }
        if self.rtp_max_dropout > 32_767 {
            return Err(VlcError::InvalidArg(
                "rtp-max-dropout must be in 0..=32767".to_owned(),
            ));
        }
        if self.rtp_max_misorder > 32_767 {
            return Err(VlcError::InvalidArg(
                "rtp-max-misorder must be in 0..=32767".to_owned(),
            ));
        }
        if self.rtp_timeout_sec < 0 {
            return Err(VlcError::InvalidArg(
                "rtp-timeout must be non-negative".to_owned(),
            ));
        }
        if !self.srtp_key.is_empty()
            && (self.srtp_key.len() != 32 || !self.srtp_key.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(VlcError::InvalidArg(
                "srtp-key must be a 32-character hexadecimal string".to_owned(),
            ));
        }
        if !self.srtp_salt.is_empty()
            && (self.srtp_salt.len() != 28
                || !self.srtp_salt.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(VlcError::InvalidArg(
                "srtp-salt must be a 28-character hexadecimal string".to_owned(),
            ));
        }
        Ok(())
    }

    /// Converts module parameters into `RtpSessionParams`.
    pub const fn session_params(&self) -> RtpSessionParams {
        RtpSessionParams {
            max_dropout: self.rtp_max_dropout,
            max_misorder: self.rtp_max_misorder,
            max_src: self.rtp_max_src,
            timeout: vlc_tick_from_sec(self.rtp_timeout_sec),
        }
    }
}

/// Elementary stream format descriptor passed to `vlc_rtp_es_request`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RtpEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub clock_rate: u32,
    pub channels: u8,
    pub extra: Vec<u8>,
    pub meta: VlcMeta,
}

/// Opaque elementary stream identifier returned by `EsOut::add`.
pub type EsOutId = u64;

/// Abstract elementary stream output sink (`es_out_t`).
pub trait EsOut: Send {
    /// Registers a new elementary stream (`es_out_Add`).
    fn add(&mut self, fmt: &RtpEsFormat) -> Option<EsOutId>;
    /// Deletes a registered elementary stream (`es_out_Del`).
    fn del(&mut self, id: EsOutId);
    /// Updates the program clock reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);
    /// Delivers a media frame to the registered elementary stream (`es_out_Send`).
    fn send(&mut self, id: EsOutId, frame: VlcFrame);
}

/// Abstract chained demuxer sink (`vlc_demux_chained_t`).
pub trait RtpChainedDemux: Send {
    /// Forwards a raw multiplexed packet (`vlc_demux_chained_Send`).
    fn send(&mut self, frame: VlcFrame);
}

/// Factory creating chained demuxers (`vlc_demux_chained_New`).
pub trait DemuxChainedFactory: Send {
    fn create(&mut self, name: &str, out: &Arc<Mutex<dyn EsOut>>)
    -> Option<Box<dyn RtpChainedDemux>>;
}

/// Elementary-stream output handle mirroring `struct vlc_rtp_es_id`.
pub struct RtpEsId {
    out: Arc<Mutex<dyn EsOut>>,
    id: EsOutId,
    destroyed: bool,
}

impl RtpEsId {
    /// Sends a decoded RTP block, updating PCR from `dts` (fallback `pts`)
    /// when valid, matching `vlc_rtp_es_id_send` in `rtp.c`.
    pub fn send(&mut self, frame: VlcFrame) {
        if self.destroyed {
            return;
        }
        let pcr = if frame.dts != VLC_TICK_INVALID {
            frame.dts
        } else {
            frame.pts
        };
        if let Ok(mut guard) = self.out.lock() {
            if pcr != VLC_TICK_INVALID {
                guard.set_pcr(pcr);
            }
            guard.send(self.id, frame);
        }
    }

    /// Explicitly destroys the ES output (`vlc_rtp_es_id_destroy`).
    pub fn destroy(mut self) {
        self.destroy_inner();
    }

    fn destroy_inner(&mut self) {
        if !self.destroyed {
            self.destroyed = true;
            if let Ok(mut guard) = self.out.lock() {
                guard.del(self.id);
            }
        }
    }
}

impl Drop for RtpEsId {
    fn drop(&mut self) {
        self.destroy_inner();
    }
}

/// Chained-demux output handle mirroring `struct vlc_rtp_es_mux`.
pub struct RtpEsMux {
    chained_demux: Option<Box<dyn RtpChainedDemux>>,
}

impl RtpEsMux {
    /// Forwards a block to the chained demuxer (`vlc_rtp_es_mux_send`).
    pub fn send(&mut self, frame: VlcFrame) {
        if let Some(demux) = self.chained_demux.as_mut() {
            demux.send(frame);
        }
    }

    /// Releases the chained demuxer (`vlc_rtp_es_mux_destroy`).
    pub fn destroy(mut self) {
        self.chained_demux.take();
    }
}

/// Polymorphic RTP output stream (`struct vlc_rtp_es`), including `vlc_rtp_es_dummy`.
pub enum RtpEs {
    Id(RtpEsId),
    Mux(RtpEsMux),
    Dummy,
}

impl RtpEs {
    /// Sends a block to the underlying ES, chained demuxer, or discards it if `Dummy`.
    pub fn send(&mut self, frame: VlcFrame) {
        match self {
            Self::Id(es) => es.send(frame),
            Self::Mux(mux) => mux.send(frame),
            Self::Dummy => {}
        }
    }

    /// Explicitly destroys the RTP output stream.
    pub fn destroy(self) {
        match self {
            Self::Id(es) => es.destroy(),
            Self::Mux(mux) => mux.destroy(),
            Self::Dummy => {}
        }
    }
}

/// Owner callbacks for RTP payload types (`struct vlc_rtp_pt_owner`).
#[derive(Clone)]
pub struct RtpPtOwner {
    pub out: Arc<Mutex<dyn EsOut>>,
    pub chained_factory: Option<Arc<Mutex<dyn DemuxChainedFactory>>>,
}

impl RtpPtOwner {
    /// Mirrors `vlc_rtp_es_request`: adds an elementary stream on `out`,
    /// falling back to `RtpEs::Dummy` if `es_out_Add` fails.
    pub fn request_es(&self, fmt: &RtpEsFormat) -> RtpEs {
        let maybe_id = self.out.lock().ok().and_then(|mut guard| guard.add(fmt));
        match maybe_id {
            Some(id) => RtpEs::Id(RtpEsId {
                out: Arc::clone(&self.out),
                id,
                destroyed: false,
            }),
            None => RtpEs::Dummy,
        }
    }

    /// Mirrors `vlc_rtp_mux_request`: creates a chained demuxer for `name`,
    /// returning `None` (`NULL` in C) if creation fails.
    pub fn request_mux(&self, name: &str) -> Option<RtpEs> {
        let factory = self.chained_factory.as_ref()?;
        let chained = factory
            .lock()
            .ok()
            .and_then(|mut guard| guard.create(name, &self.out))?;
        Some(RtpEs::Mux(RtpEsMux {
            chained_demux: Some(chained),
        }))
    }
}

/// Per-packet header info passed to payload decoders (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RtpPktInfo {
    /// Marker bit (`M`) from the RTP fixed header.
    pub m: bool,
}

/// Operations implemented by a payload format parser (`struct vlc_rtp_pt_operations`).
pub trait RtpPtOperations: Send {
    fn init(&mut self, pt: &RtpPtMeta) -> Box<dyn std::any::Any + Send>;
    fn destroy(&mut self, _pt: &RtpPtMeta, _state: Box<dyn std::any::Any + Send>) {}
    fn decode(
        &mut self,
        pt: &RtpPtMeta,
        state: &mut dyn std::any::Any,
        frame: VlcFrame,
        info: &RtpPktInfo,
    );
}

/// Static metadata fields of `struct vlc_rtp_pt`.
#[derive(Clone)]
pub struct RtpPtMeta {
    pub owner: RtpPtOwner,
    pub frequency: u32,
    pub number: u8,
    pub channel_count: u8,
}

/// Instantiated RTP payload type (`struct vlc_rtp_pt`).
pub struct RtpPt {
    pub meta: RtpPtMeta,
    pub ops: Option<Box<dyn RtpPtOperations>>,
    pub module_name: Option<String>,
}

impl RtpPt {
    /// Creates an unbound RTP payload type with the given owner and number.
    pub fn new(owner: RtpPtOwner, number: u8, frequency: u32, channel_count: u8) -> Self {
        Self {
            meta: RtpPtMeta {
                owner,
                frequency,
                number,
                channel_count,
            },
            ops: None,
            module_name: None,
        }
    }
}

/// Payload format descriptor passed to parser instantiation (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpPtDesc<'a> {
    pub media_type: &'a str,
    pub name: &'a str,
    pub clock_rate: u32,
    pub channel_count: u8,
    pub parameters: Option<&'a str>,
}

/// Callback interface for `"rtp parser"` capability modules.
pub trait RtpParserModule {
    /// Module name for diagnostics (`module_get_name`).
    fn module_name(&self) -> &str;
    /// Returns true if this module handles the `"<media_type>/<name>"` capability key.
    fn matches(&self, modname: &str) -> bool;
    /// Attempts to bind `pt` for `desc` (`vlc_rtp_parser_cb`).
    fn probe(&self, pt: &mut RtpPt, desc: &SdpPtDesc<'_>) -> VlcResult<()>;
}

/// Ports `vlc_rtp_pt_instantiate`:
/// - Rejects payload names containing `','` (`VLC_EINVAL`), since commas have
///   special meaning in `vlc_module_match()`.
/// - Rejects formatted `"<media>/<name>"` >= `RTP_MAX_MODNAME_LEN` (`VLC_ENOTSUP`).
/// - Probes matching parser modules in order and returns the matched module name.
pub fn vlc_rtp_pt_instantiate(
    pt: &mut RtpPt,
    desc: &SdpPtDesc<'_>,
    modules: &[&dyn RtpParserModule],
) -> VlcResult<String> {
    if desc.name.contains(',') {
        return Err(VlcError::InvalidArg(
            "RTP payload name must not contain ','".to_owned(),
        ));
    }

    let modname = format!("{}/{}", desc.media_type, desc.name);
    if modname.len() >= RTP_MAX_MODNAME_LEN {
        return Err(VlcError::Unsupported(format!(
            "RTP payload format name too long: {modname}"
        )));
    }

    for module in modules {
        if !module.matches(&modname) {
            continue;
        }
        if module.probe(pt, desc).is_ok() {
            if pt.ops.is_none() {
                return Err(VlcError::Generic(format!(
                    "RTP parser module \"{}\" succeeded without setting ops",
                    module.module_name()
                )));
            }
            let matched = module.module_name().to_owned();
            pt.module_name = Some(matched.clone());
            return Ok(matched);
        }
    }

    Err(VlcError::Unsupported(format!(
        "no RTP parser module for {modname}"
    )))
}

/// SDP attribute (`struct vlc_sdp_attr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpAttr {
    pub name: String,
    pub value: Option<String>,
}

/// SDP connection address (`struct vlc_sdp_conn`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpConn {
    pub family: i32,
    pub ttl: u8,
    pub addr_count: u16,
    pub addr: String,
}

/// SDP media description (`struct vlc_sdp_media`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdpMedia {
    pub media_type: String,
    pub port: u16,
    pub port_count: u16,
    pub proto: String,
    pub format: String,
    pub conns: Vec<SdpConn>,
    pub attrs: Vec<SdpAttr>,
}

impl SdpMedia {
    /// Checks whether attribute `name` is present (`vlc_sdp_media_attr_present`).
    pub fn attr_present(&self, name: &str) -> bool {
        self.attrs.iter().any(|a| a.name == name)
    }

    /// Returns the first value for attribute `name` (`vlc_sdp_media_attr_value`).
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name == name)
            .and_then(|a| a.value.as_deref())
    }
}

/// Parsed SDP session description (`struct vlc_sdp`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SdpDocument {
    pub name: String,
    pub info: Option<String>,
    pub conn: Option<SdpConn>,
    pub attrs: Vec<SdpAttr>,
    pub media: Vec<SdpMedia>,
}

impl SdpDocument {
    /// Returns the first session-level attribute value for `name` (`vlc_sdp_attr_value`).
    pub fn attr_value(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name == name)
            .and_then(|a| a.value.as_deref())
    }
}

/// Parses an RFC 4566 SDP description into `SdpDocument` for `open_sdp`.
pub fn parse_sdp(data: &[u8]) -> VlcResult<SdpDocument> {
    let text = std::str::from_utf8(data)
        .map_err(|_| VlcError::Generic("SDP description is not valid UTF-8".to_owned()))?;

    let mut doc = SdpDocument::default();
    let mut saw_version = false;

    for raw_line in text.lines() {
        let line = raw_line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let Some((tag, val)) = line.split_once('=') else {
            return Err(VlcError::Generic(format!("malformed SDP line: {line}")));
        };
        if tag.len() != 1 {
            return Err(VlcError::Generic(format!("invalid SDP line tag: {tag}")));
        }
        match tag {
            "v" => {
                if val.trim() != "0" {
                    return Err(VlcError::Generic(format!("unsupported SDP version: {val}")));
                }
                saw_version = true;
            }
            "s" => doc.name = val.to_owned(),
            "i" => {
                if doc.media.is_empty() {
                    doc.info = Some(val.to_owned());
                }
            }
            "c" => {
                let conn = parse_sdp_conn(val)?;
                if let Some(last_media) = doc.media.last_mut() {
                    last_media.conns.push(conn);
                } else {
                    doc.conn = Some(conn);
                }
            }
            "a" => {
                let attr = match val.split_once(':') {
                    Some((k, v)) => SdpAttr {
                        name: k.to_owned(),
                        value: Some(v.to_owned()),
                    },
                    None => SdpAttr {
                        name: val.to_owned(),
                        value: None,
                    },
                };
                if let Some(last_media) = doc.media.last_mut() {
                    last_media.attrs.push(attr);
                } else {
                    doc.attrs.push(attr);
                }
            }
            "m" => {
                let media = parse_sdp_media(val)?;
                doc.media.push(media);
            }
            _ => {}
        }
    }

    if !saw_version {
        return Err(VlcError::Generic("missing SDP v=0 line".to_owned()));
    }
    Ok(doc)
}

fn parse_sdp_conn(val: &str) -> VlcResult<SdpConn> {
    let mut parts = val.split_whitespace();
    let nettype = parts
        .next()
        .ok_or_else(|| VlcError::Generic("missing SDP c= nettype".to_owned()))?;
    let addrtype = parts
        .next()
        .ok_or_else(|| VlcError::Generic("missing SDP c= addrtype".to_owned()))?;
    let addr_spec = parts
        .next()
        .ok_or_else(|| VlcError::Generic("missing SDP c= address".to_owned()))?;
    if nettype != "IN" {
        return Err(VlcError::Generic(format!(
            "unsupported SDP nettype: {nettype}"
        )));
    }
    let family = match addrtype {
        "IP4" => 4,
        "IP6" => 6,
        _ => 0,
    };
    let mut slashes = addr_spec.split('/');
    let addr = slashes.next().unwrap_or_default().to_owned();
    let ttl = slashes
        .next()
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(0);
    let addr_count = slashes
        .next()
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(1);

    Ok(SdpConn {
        family,
        ttl,
        addr_count,
        addr,
    })
}

fn parse_sdp_media(val: &str) -> VlcResult<SdpMedia> {
    let mut parts = val.splitn(4, char::is_whitespace);
    let media_type = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| VlcError::Generic("missing SDP m= media type".to_owned()))?
        .to_owned();
    let port_spec = parts
        .next()
        .ok_or_else(|| VlcError::Generic("missing SDP m= port".to_owned()))?;
    let proto = parts
        .next()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| VlcError::Generic("missing SDP m= proto".to_owned()))?
        .to_owned();
    let format = parts.next().unwrap_or_default().trim_start().to_owned();

    let (port_str, count_str) = match port_spec.split_once('/') {
        Some((p, c)) => (p, Some(c)),
        None => (port_spec, None),
    };
    let port = port_str
        .parse::<u16>()
        .map_err(|_| VlcError::Generic(format!("invalid SDP m= port: {port_spec}")))?;
    let port_count = match count_str {
        Some(c) => c
            .parse::<u16>()
            .map_err(|_| VlcError::Generic(format!("invalid SDP m= port count: {port_spec}")))?,
        None => 1,
    };

    Ok(SdpMedia {
        media_type,
        port,
        port_count,
        proto,
        format,
        conns: Vec::new(),
        attrs: Vec::new(),
    })
}

/// Parses `a=source-filter` values matching `sscanf(sfilter, " incl IN IP%*1[46] %*s %255s", srcbuf) == 1`.
pub fn parse_source_filter(value: &str) -> Option<String> {
    let mut tokens = value.split_whitespace();
    if tokens.next()? != "incl" {
        return None;
    }
    if tokens.next()? != "IN" {
        return None;
    }
    let ip_ver = tokens.next()?;
    if ip_ver != "IP4" && ip_ver != "IP6" {
        return None;
    }
    let _dest = tokens.next()?;
    let src = tokens.next()?;
    let truncated: String = src.chars().take(255).collect();
    if truncated.is_empty() {
        None
    } else {
        Some(truncated)
    }
}

/// Resolves `(rtp_port, rtcp_port)` for an SDP media block following `OpenSDP` in `rtp.c`.
pub fn resolve_sdp_ports(media: &SdpMedia) -> VlcResult<(u16, u16)> {
    if media.attr_present("rtcp-mux") {
        return Ok((media.port, 0));
    }

    if let Some(rtcp) = media.attr_value("rtcp") {
        let port = rtcp.parse::<u32>().ok().filter(|&x| x >= 1 && x <= 65_535);
        let Some(valid_port) = port else {
            return Err(VlcError::Generic(format!(
                "invalid RTCP port specification {rtcp}"
            )));
        };
        return Ok((media.port, valid_port as u16));
    }

    let rtp_port = media.port.wrapping_add(1) & !1;
    let rtcp_port = media.port | 1;
    Ok((rtp_port, rtcp_port))
}

/// Extracts port number from `"[host]:port"` or `"host:port"` strings and
/// strips IPv6 brackets, mirroring `extract_port()` in `rtp.c`.
///
/// Returns `(host_without_brackets, port)` where `port == 0` when missing or invalid.
pub fn extract_port(input: &str) -> (&str, u16) {
    if let Some(after_open) = input.strip_prefix('[') {
        if let Some((host, after_close)) = after_open.split_once(']') {
            let port = after_close
                .strip_prefix(':')
                .map(c_atoi_port)
                .unwrap_or(0);
            return (host, port);
        }
        return (after_open, 0);
    }

    if let Some((host, port_str)) = input.split_once(':') {
        (host, c_atoi_port(port_str))
    } else {
        (input, 0)
    }
}

fn c_atoi_port(s: &str) -> u16 {
    let trimmed = s.trim_start();
    let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0;
    }
    digits.parse::<u16>().unwrap_or(0)
}

/// Parsed `[shost[:sport]@]dhost[:dport]` location components from `OpenURL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRtpLocation {
    pub source_host: Option<String>,
    pub source_port: u16,
    pub dest_host: String,
    pub dest_port: u16,
}

/// Splits an RTP/DCCP location string into source and destination endpoints,
/// defaulting `dest_port` to `RTP_DEFAULT_PORT` (5004) when omitted or zero.
pub fn parse_rtp_location(location: &str) -> ParsedRtpLocation {
    let (shost_raw, dhost_raw) = match location.split_once('@') {
        Some((src, dst)) => (Some(src), dst),
        None => (None, location),
    };

    let (source_host, source_port) = match shost_raw {
        Some(s) => {
            let (h, p) = extract_port(s);
            (Some(h.to_owned()), p)
        }
        None => (None, 0),
    };

    let (dhost, mut dport) = extract_port(dhost_raw);
    if dport == 0 {
        dport = RTP_DEFAULT_PORT;
    }

    ParsedRtpLocation {
        source_host,
        source_port,
        dest_host: dhost.to_owned(),
        dest_port: dport,
    }
}

/// Demux control queries handled by `Control()` in `rtp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    GetPtsDelay,
    CanPause,
    CanSeek,
    CanControlPace,
    GetPosition,
    GetLength,
    GetTime,
    Other(i32),
}

/// Control reply values produced by `Control()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlReply {
    Tick(VlcTick),
    Bool(bool),
    Float(f32),
}

/// Session parameters passed to `rtp_session_create_custom`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RtpSessionParams {
    pub max_dropout: u16,
    pub max_misorder: u16,
    pub max_src: u8,
    pub timeout: VlcTick,
}

/// Socket descriptor handle tracked by `rtp_input_sys_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpSocketHandle {
    pub fd: i32,
    pub is_dccp: bool,
    pub cscov: Option<(i32, i32)>,
    pub closed: bool,
}

/// SRTP context metadata when `srtp-key` is configured in `OpenURL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrtpContext {
    pub key: String,
    pub salt: String,
}

/// Input socket/crypto state mirroring `rtp_input_sys_t` in `input.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RtpInputSys {
    pub srtp: Option<SrtpContext>,
    pub rtp_sock: Option<RtpSocketHandle>,
    pub rtcp_sock: Option<RtpSocketHandle>,
}

/// Active RTP session state mirroring `rtp_session_t` interactions in `rtp.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpSessionState {
    pub params: RtpSessionParams,
    pub payload_types: Vec<String>,
    pub autodetected: bool,
    pub destroyed: bool,
}

/// Host abstraction enabling deterministic, pure-Rust execution of `open_sdp`,
/// `open_url`, and `close` without direct OS socket calls.
pub trait RtpHostEnv {
    /// Returns the total stream size if known (`vlc_stream_GetSize`), or `None`
    /// if unknown/unbounded.
    fn stream_size(&self) -> Option<u64>;

    /// Peeks up to `len` bytes from the stream (`vlc_stream_Peek`).
    fn stream_peek(&self, len: usize) -> VlcResult<Vec<u8>>;

    /// Opens a datagram socket (`net_OpenDgram`).
    fn open_dgram(
        &mut self,
        dest_host: &str,
        dest_port: u16,
        src_host: Option<&str>,
        src_port: u16,
        proto: u8,
    ) -> VlcResult<i32>;

    /// Opens a connected DCCP socket (`net_Connect(..., SOCK_DCCP, IPPROTO_DCCP)`).
    fn connect_dccp(&mut self, dest_host: &str, dest_port: u16, service: &str) -> VlcResult<i32>;

    /// Sets UDP-Lite checksum coverage (`net_SetCSCov`).
    fn set_cscov(&mut self, _fd: i32, _rx_cov: i32, _tx_cov: i32) {}

    /// Closes a raw descriptor on early failure (`net_Close`).
    fn close_raw_fd(&mut self, _fd: i32) {}

    /// Closes a DTLS/datagram wrapper (`vlc_dtls_Close`).
    fn close_dtls(&mut self, sock: &mut RtpSocketHandle) {
        sock.closed = true;
    }

    /// Checks whether a module such as `"live555"` exists (`module_exists`).
    fn module_exists(&self, _name: &str) -> bool {
        false
    }

    /// Returns the elementary stream sink (`demux->out`).
    fn es_out(&self) -> Option<Arc<Mutex<dyn EsOut>>>;

    /// Returns the optional chained demux factory (`vlc_demux_chained_New`).
    fn chained_factory(&self) -> Option<Arc<Mutex<dyn DemuxChainedFactory>>> {
        None
    }

    /// Registers media payload types for an SDP `m=` section (`vlc_rtp_add_media_types`).
    /// Returns `Ok(unrecognized_count)` or `Err(...)` on fatal parse error.
    fn add_media_types(
        &self,
        _media: &SdpMedia,
        _owner: &RtpPtOwner,
        _session: &mut RtpSessionState,
    ) -> VlcResult<usize> {
        Ok(0)
    }

    /// Configures default static payload types (`rtp_autodetect`).
    fn autodetect(&self, _owner: &RtpPtOwner, session: &mut RtpSessionState) {
        session.autodetected = true;
    }
}

/// Top-level RTP demux instance mirroring `rtp_sys_t` + `demux_t` callbacks in `rtp.c`.
pub struct RtpDemux {
    pub config: RtpModuleConfig,
    pub session: RtpSessionState,
    pub input_sys: RtpInputSys,
    pub thread_active: bool,
}

impl RtpDemux {
    /// Probes and opens an SDP stream (`OpenSDP` in `rtp.c`).
    pub fn open_sdp<E: RtpHostEnv>(env: &mut E, config: RtpModuleConfig) -> VlcResult<Self> {
        config.validate()?;
        let out = env
            .es_out()
            .ok_or_else(|| VlcError::Generic("missing demux es_out".to_owned()))?;

        let head = env.stream_peek(3)?;
        if head.len() < 3 || &head[..3] != b"v=0" {
            return Err(VlcError::Generic("not an SDP description".to_owned()));
        }

        let size = match env.stream_size() {
            Some(sz) if sz > RTP_MAX_SDP_SIZE as u64 => {
                return Err(VlcError::Generic(format!(
                    "SDP description too large: {sz} bytes"
                )));
            }
            Some(sz) => sz as usize,
            None => RTP_MAX_SDP_SIZE,
        };

        let raw_sdp = env.stream_peek(size)?;
        let sdp = parse_sdp(&raw_sdp)?;

        if sdp.media.len() != 1 {
            return Err(VlcError::Generic(
                "only one SDP m= line supported".to_owned(),
            ));
        }
        let media = &sdp.media[0];

        if media.attr_present("control") || sdp.attr_value("control").is_some() {
            return Err(VlcError::Generic("RTSP not supported".to_owned()));
        }

        if media.conns.len() > 1 {
            return Err(VlcError::Generic(
                "only one SDP c= line supported".to_owned(),
            ));
        }
        let conn = media
            .conns
            .first()
            .or(sdp.conn.as_ref())
            .ok_or_else(|| VlcError::Generic("missing SDP c= line".to_owned()))?;

        let (rtp_port, rtcp_port) = resolve_sdp_ports(media)?;

        if media.proto != "RTP/AVP" {
            return Err(VlcError::Generic(format!(
                "unsupported protocol {}",
                media.proto
            )));
        }

        let sfilter = media
            .attr_value("source-filter")
            .or_else(|| sdp.attr_value("source-filter"));
        let src = sfilter.and_then(parse_source_filter);

        let rtp_fd = env.open_dgram(&conn.addr, rtp_port, src.as_deref(), 0, IPPROTO_UDP)?;
        let mut rtp_sock = RtpSocketHandle {
            fd: rtp_fd,
            is_dccp: false,
            cscov: None,
            closed: false,
        };

        let mut rtcp_sock = if rtcp_port > 0 {
            match env.open_dgram(&conn.addr, rtcp_port, src.as_deref(), 0, IPPROTO_UDP) {
                Ok(fd) => Some(RtpSocketHandle {
                    fd,
                    is_dccp: false,
                    cscov: None,
                    closed: false,
                }),
                Err(e) => {
                    env.close_dtls(&mut rtp_sock);
                    return Err(e);
                }
            }
        } else {
            None
        };

        let mut session = RtpSessionState {
            params: config.session_params(),
            payload_types: Vec::new(),
            autodetected: false,
            destroyed: false,
        };

        let owner = RtpPtOwner {
            out,
            chained_factory: env.chained_factory(),
        };

        match env.add_media_types(media, &owner, &mut session) {
            Ok(unhandled) if unhandled > 0 && env.module_exists("live555") => {
                if let Some(ref mut s) = rtcp_sock {
                    env.close_dtls(s);
                }
                env.close_dtls(&mut rtp_sock);
                return Err(VlcError::Generic(
                    "unhandled SDP media types; delegating to live555".to_owned(),
                ));
            }
            Ok(_) => {}
            Err(e) => {
                if let Some(ref mut s) = rtcp_sock {
                    env.close_dtls(s);
                }
                env.close_dtls(&mut rtp_sock);
                return Err(e);
            }
        }

        Ok(Self {
            config,
            session,
            input_sys: RtpInputSys {
                srtp: None,
                rtp_sock: Some(rtp_sock),
                rtcp_sock,
            },
            thread_active: true,
        })
    }

    /// Probes and opens an `rtp://` or `dccp://` URL (`OpenURL` in `rtp.c`).
    pub fn open_url<E: RtpHostEnv>(
        env: &mut E,
        scheme: &str,
        location: &str,
        config: RtpModuleConfig,
    ) -> VlcResult<Self> {
        config.validate()?;
        let out = env
            .es_out()
            .ok_or_else(|| VlcError::Generic("missing demux es_out".to_owned()))?;
        let tp = TransportProtocol::from_demux_name(scheme)?;
        let parsed = parse_rtp_location(location);

        let (rtp_fd, rtcp_fd, is_dccp) = match tp {
            TransportProtocol::Udp => {
                let fd = env.open_dgram(
                    &parsed.dest_host,
                    parsed.dest_port,
                    parsed.source_host.as_deref(),
                    parsed.source_port,
                    tp.ipproto(),
                )?;
                let rtcp_fd = if config.rtcp_port > 0 {
                    env.open_dgram(
                        &parsed.dest_host,
                        config.rtcp_port,
                        parsed.source_host.as_deref(),
                        0,
                        tp.ipproto(),
                    )
                    .ok()
                } else {
                    None
                };
                (fd, rtcp_fd, false)
            }
            TransportProtocol::Dccp => {
                if !config.dccp_supported {
                    return Err(VlcError::Unsupported(
                        "DCCP support not included".to_owned(),
                    ));
                }
                let fd =
                    env.connect_dccp(&parsed.dest_host, parsed.dest_port, &config.dccp_service)?;
                (fd, None, true)
            }
        };

        env.set_cscov(rtp_fd, -1, RTP_CSCOV_BYTES);
        let rtp_sock = RtpSocketHandle {
            fd: rtp_fd,
            is_dccp,
            cscov: Some((-1, RTP_CSCOV_BYTES)),
            closed: false,
        };
        let rtcp_sock = rtcp_fd.map(|fd| RtpSocketHandle {
            fd,
            is_dccp: false,
            cscov: None,
            closed: false,
        });

        let mut session = RtpSessionState {
            params: config.session_params(),
            payload_types: Vec::new(),
            autodetected: false,
            destroyed: false,
        };
        let owner = RtpPtOwner {
            out,
            chained_factory: env.chained_factory(),
        };
        env.autodetect(&owner, &mut session);

        let srtp = if !config.srtp_key.is_empty() {
            Some(SrtpContext {
                key: config.srtp_key.clone(),
                salt: config.srtp_salt.clone(),
            })
        } else {
            None
        };

        Ok(Self {
            config,
            session,
            input_sys: RtpInputSys {
                srtp,
                rtp_sock: Some(rtp_sock),
                rtcp_sock,
            },
            thread_active: true,
        })
    }

    /// Demux control handler mirroring `Control()` in `rtp.c`.
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxQuery::GetPtsDelay => Ok(DemuxControlReply::Tick(vlc_tick_from_ms(
                self.config.network_caching_ms,
            ))),
            DemuxQuery::CanPause | DemuxQuery::CanSeek | DemuxQuery::CanControlPace => {
                Ok(DemuxControlReply::Bool(false))
            }
            DemuxQuery::GetPosition => Ok(DemuxControlReply::Float(0.0)),
            DemuxQuery::GetLength | DemuxQuery::GetTime => Ok(DemuxControlReply::Tick(0)),
            DemuxQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported demux control query: {code}"
            ))),
        }
    }

    /// Releases session, SRTP state, and sockets (`Close()` in `rtp.c`).
    pub fn close<E: RtpHostEnv>(&mut self, env: &mut E) {
        self.thread_active = false;
        self.input_sys.srtp = None;
        self.session.destroyed = true;
        if let Some(ref mut rtcp_sock) = self.input_sys.rtcp_sock {
            env.close_dtls(rtcp_sock);
        }
        if let Some(ref mut rtp_sock) = self.input_sys.rtp_sock {
            env.close_dtls(rtp_sock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockEsOut {
        next_id: EsOutId,
        pcrs: Vec<VlcTick>,
        sent: Vec<(EsOutId, VlcFrame)>,
        deleted: Vec<EsOutId>,
        reject_add: bool,
    }

    impl EsOut for MockEsOut {
        fn add(&mut self, _fmt: &RtpEsFormat) -> Option<EsOutId> {
            if self.reject_add {
                return None;
            }
            self.next_id += 1;
            Some(self.next_id)
        }

        fn del(&mut self, id: EsOutId) {
            self.deleted.push(id);
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn send(&mut self, id: EsOutId, frame: VlcFrame) {
            self.sent.push((id, frame));
        }
    }

    struct MockParser {
        name: &'static str,
        accept: &'static str,
        fail_probe: bool,
    }

    struct DummyOps;
    impl RtpPtOperations for DummyOps {
        fn init(&mut self, _pt: &RtpPtMeta) -> Box<dyn std::any::Any + Send> {
            Box::new(())
        }
        fn decode(
            &mut self,
            _pt: &RtpPtMeta,
            _state: &mut dyn std::any::Any,
            _frame: VlcFrame,
            _info: &RtpPktInfo,
        ) {
        }
    }

    impl RtpParserModule for MockParser {
        fn module_name(&self) -> &str {
            self.name
        }
        fn matches(&self, modname: &str) -> bool {
            self.accept == modname
        }
        fn probe(&self, pt: &mut RtpPt, _desc: &SdpPtDesc<'_>) -> VlcResult<()> {
            if self.fail_probe {
                return Err(VlcError::Unsupported("probe rejected".to_owned()));
            }
            pt.ops = Some(Box::new(DummyOps));
            Ok(())
        }
    }

    struct MockHostEnv {
        sdp_bytes: Vec<u8>,
        stream_size_override: Option<u64>,
        next_fd: i32,
        opened_dgrams: Vec<(String, u16, Option<String>, u16, u8)>,
        connected_dccp: Vec<(String, u16, String)>,
        closed_fds: Vec<i32>,
        out: Arc<Mutex<MockEsOut>>,
        live555: bool,
        unhandled_media_types: usize,
    }

    impl MockHostEnv {
        fn new(sdp: &str) -> Self {
            Self {
                sdp_bytes: sdp.as_bytes().to_vec(),
                stream_size_override: Some(sdp.len() as u64),
                next_fd: 10,
                opened_dgrams: Vec::new(),
                connected_dccp: Vec::new(),
                closed_fds: Vec::new(),
                out: Arc::new(Mutex::new(MockEsOut::default())),
                live555: false,
                unhandled_media_types: 0,
            }
        }
    }

    impl RtpHostEnv for MockHostEnv {
        fn stream_size(&self) -> Option<u64> {
            self.stream_size_override
        }

        fn stream_peek(&self, len: usize) -> VlcResult<Vec<u8>> {
            let end = len.min(self.sdp_bytes.len());
            Ok(self.sdp_bytes[..end].to_vec())
        }

        fn open_dgram(
            &mut self,
            dest_host: &str,
            dest_port: u16,
            src_host: Option<&str>,
            src_port: u16,
            proto: u8,
        ) -> VlcResult<i32> {
            self.opened_dgrams.push((
                dest_host.to_owned(),
                dest_port,
                src_host.map(str::to_owned),
                src_port,
                proto,
            ));
            let fd = self.next_fd;
            self.next_fd += 1;
            Ok(fd)
        }

        fn connect_dccp(
            &mut self,
            dest_host: &str,
            dest_port: u16,
            service: &str,
        ) -> VlcResult<i32> {
            self.connected_dccp
                .push((dest_host.to_owned(), dest_port, service.to_owned()));
            let fd = self.next_fd;
            self.next_fd += 1;
            Ok(fd)
        }

        fn close_dtls(&mut self, sock: &mut RtpSocketHandle) {
            if !sock.closed {
                sock.closed = true;
                self.closed_fds.push(sock.fd);
            }
        }

        fn module_exists(&self, name: &str) -> bool {
            name == "live555" && self.live555
        }

        fn es_out(&self) -> Option<Arc<Mutex<dyn EsOut>>> {
            Some(self.out.clone())
        }

        fn add_media_types(
            &self,
            media: &SdpMedia,
            _owner: &RtpPtOwner,
            session: &mut RtpSessionState,
        ) -> VlcResult<usize> {
            session.payload_types.push(media.format.clone());
            Ok(self.unhandled_media_types)
        }
    }

    #[test]
    fn test_extract_port_and_parse_rtp_location() {
        assert_eq!(extract_port("[2001:db8::1]:5006"), ("2001:db8::1", 5006));
        assert_eq!(extract_port("[::1]"), ("::1", 0));
        assert_eq!(extract_port("239.255.1.1:1234"), ("239.255.1.1", 1234));
        assert_eq!(extract_port("example.com"), ("example.com", 0));

        let loc_default = parse_rtp_location("239.255.1.1");
        assert_eq!(loc_default.source_host, None);
        assert_eq!(loc_default.dest_host, "239.255.1.1");
        assert_eq!(loc_default.dest_port, RTP_DEFAULT_PORT);

        let loc_ssm = parse_rtp_location("[fe80::1]:4000@[ff15::1]:6000");
        assert_eq!(loc_ssm.source_host.as_deref(), Some("fe80::1"));
        assert_eq!(loc_ssm.source_port, 4000);
        assert_eq!(loc_ssm.dest_host, "ff15::1");
        assert_eq!(loc_ssm.dest_port, 6000);
    }

    #[test]
    fn test_vlc_rtp_pt_instantiate_guards_and_matching() {
        let out: Arc<Mutex<dyn EsOut>> = Arc::new(Mutex::new(MockEsOut::default()));
        let owner = RtpPtOwner {
            out,
            chained_factory: None,
        };
        let mut pt = RtpPt::new(owner, 96, 90_000, 0);

        let comma_desc = SdpPtDesc {
            media_type: "video",
            name: "H264,BAD",
            clock_rate: 90_000,
            channel_count: 0,
            parameters: None,
        };
        assert!(matches!(
            vlc_rtp_pt_instantiate(&mut pt, &comma_desc, &[]),
            Err(VlcError::InvalidArg(_))
        ));

        let long_desc = SdpPtDesc {
            media_type: "application",
            name: "very-long-custom-payload-name",
            clock_rate: 90_000,
            channel_count: 0,
            parameters: None,
        };
        assert!(matches!(
            vlc_rtp_pt_instantiate(&mut pt, &long_desc, &[]),
            Err(VlcError::Unsupported(_))
        ));

        let mod_fail = MockParser {
            name: "rtp_h264_fail",
            accept: "video/H264",
            fail_probe: true,
        };
        let mod_ok = MockParser {
            name: "rtp_h264_ok",
            accept: "video/H264",
            fail_probe: false,
        };
        let h264_desc = SdpPtDesc {
            media_type: "video",
            name: "H264",
            clock_rate: 90_000,
            channel_count: 0,
            parameters: None,
        };
        let matched = vlc_rtp_pt_instantiate(&mut pt, &h264_desc, &[&mod_fail, &mod_ok]).unwrap();
        assert_eq!(matched, "rtp_h264_ok");
        assert!(pt.ops.is_some());
    }

    #[test]
    fn test_es_request_pcr_and_destroy() {
        let mock_out = Arc::new(Mutex::new(MockEsOut::default()));
        let owner = RtpPtOwner {
            out: mock_out.clone(),
            chained_factory: None,
        };

        let mut es = owner.request_es(&RtpEsFormat::default());
        let mut f1 = VlcFrame::new(vec![1, 2, 3]);
        f1.pts = vlc_tick_from_ms(200);
        f1.dts = vlc_tick_from_ms(150);
        es.send(f1);

        let mut f2 = VlcFrame::new(vec![4, 5]);
        f2.pts = vlc_tick_from_ms(250);
        es.send(f2);
        es.destroy();

        let guard = mock_out.lock().unwrap();
        assert_eq!(
            guard.pcrs,
            vec![vlc_tick_from_ms(150), vlc_tick_from_ms(250)]
        );
        assert_eq!(guard.sent.len(), 2);
        assert_eq!(guard.deleted, vec![1]);
    }

    #[test]
    fn test_open_sdp_ports_source_filter_control_and_close() {
        let sdp = "\
v=0\r\n\
o=- 1 1 IN IP4 127.0.0.1\r\n\
s=Test RTP\r\n\
c=IN IP4 239.255.42.1/16\r\n\
m=video 5005 RTP/AVP 96\r\n\
a=source-filter: incl IN IP4 239.255.42.1 192.0.2.10\r\n";

        let mut env = MockHostEnv::new(sdp);
        let cfg = RtpModuleConfig {
            network_caching_ms: 1500,
            ..RtpModuleConfig::default()
        };
        let mut demux = RtpDemux::open_sdp(&mut env, cfg).unwrap();

        // Implicit port pairing: 5005 -> RTP 5006 (even), RTCP 5005 (odd).
        assert_eq!(env.opened_dgrams.len(), 2);
        assert_eq!(
            env.opened_dgrams[0],
            (
                "239.255.42.1".to_owned(),
                5006,
                Some("192.0.2.10".to_owned()),
                0,
                IPPROTO_UDP
            )
        );
        assert_eq!(
            env.opened_dgrams[1],
            (
                "239.255.42.1".to_owned(),
                5005,
                Some("192.0.2.10".to_owned()),
                0,
                IPPROTO_UDP
            )
        );

        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_ms(1500))
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPosition).unwrap(),
            DemuxControlReply::Float(0.0)
        );

        demux.close(&mut env);
        assert!(!demux.thread_active);
        assert!(demux.session.destroyed);
        assert_eq!(env.closed_fds, vec![11, 10]);
    }

    #[test]
    fn test_open_url_udp_and_dccp() {
        let mut env = MockHostEnv::new("");
        let cfg = RtpModuleConfig {
            rtcp_port: 5005,
            srtp_key: "0123456789abcdef0123456789abcdef".to_owned(),
            srtp_salt: "0123456789abcdef0123456789ab".to_owned(),
            ..RtpModuleConfig::default()
        };
        let mut demux = RtpDemux::open_url(&mut env, "rtp", "239.1.2.3", cfg).unwrap();
        assert_eq!(env.opened_dgrams[0].1, RTP_DEFAULT_PORT);
        assert_eq!(env.opened_dgrams[1].1, 5005);
        assert!(demux.input_sys.srtp.is_some());
        demux.close(&mut env);

        let mut dccp_demux = RtpDemux::open_url(
            &mut env,
            "DCCP",
            "192.0.2.50:7000",
            RtpModuleConfig::default(),
        )
        .unwrap();
        assert_eq!(
            env.connected_dccp,
            vec![("192.0.2.50".to_owned(), 7000, "RTPV".to_owned())]
        );
        assert!(dccp_demux.input_sys.rtp_sock.as_ref().unwrap().is_dccp);
        dccp_demux.close(&mut env);
    }
}
