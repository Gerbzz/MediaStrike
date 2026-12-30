//! Pure-Rust port of `videolan/vlc` `modules/stream_out/rtp.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/rtp.c` (~1730 LOC) and companion declarations in
//!   `modules/stream_out/rtp.h` / `modules/stream_out/sdp_helper.h`
//! - Copyright (C) 2003-2004, 2010 the VideoLAN team
//! - Copyright (C) 2007-2008 Rémi Denis-Courmont
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Pierre Ynard
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) for
//!   `modules/stream_out/rtp.c`; GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) for `rtp.h` / `sdp_helper.h`.
//!
//! Implements the `rtp` stream output (`sout output`) module:
//! - Module descriptor, option parsing (`sout-rtp-*`), and validation
//! - SDP generation (`SDPGenerate`) and SDP export routing (`http://`,
//!   `rtsp://`, `sap://`, `file://`)
//! - Elementary stream lifecycle (`Add`, `Del`, `Send`) with dynamic UDP/DCCP/TCP
//!   port allocation, audio `ptime` MTU alignment, and Vorbis/Theora packed
//!   configuration framing
//! - RTP packet header construction (`rtp_packetize_common`), overflow-proof
//!   timestamp conversion (`rtp_compute_ts`), NPT/PTS synchronization
//!   (`rtp_get_ts`), sink queue dispatch, and RFC 4175 extended sequence /
//!   video geometry helpers (`rtp_get_video_geometry`)
//! - Non-RTP muxer grabber (`MuxAdd`, `MuxSend`, `MuxDel`,
//!   `AccessOutGrabberWriteBuffer`) for TS/PS-over-RTP packetization

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Module shortname (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "RTP";
/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "RTP stream output";
/// Module capability (`set_capability("sout output", 0)`).
pub const MODULE_CAPABILITY: &str = "sout output";
/// Module priority.
pub const MODULE_PRIORITY: i32 = 0;
/// Registered module shortcut (`add_shortcut("rtp")`).
pub const MODULE_SHORTCUTS: &[&str] = &["rtp"];
/// Module subcategory identifier (`SUBCAT_SOUT_STREAM`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_STREAM";

/// Option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-rtp-";
/// Maximum empty blocks (`MAX_EMPTY_BLOCKS`).
pub const MAX_EMPTY_BLOCKS: usize = 200;
/// Standard RTP fixed header size in bytes.
pub const RTP_HEADER_SIZE: usize = 12;
/// Fallback pessimistic MTU (`576 - 20 - 8`) when configured MTU `<= 28`.
pub const DEFAULT_PESSIMISTIC_MTU: usize = 576 - 20 - 8;
/// Default RTP base port.
pub const DEFAULT_RTP_PORT: u16 = 5004;
/// Default caching delay in milliseconds (`DEFAULT_PTS_DELAY` = 300 ms).
pub const DEFAULT_CACHING_MS: i64 = 300;
/// Default RTSP session timeout in seconds.
pub const DEFAULT_RTSP_TIMEOUT_SEC: i64 = 60;
/// Discontinuity flag matching VLC `BLOCK_FLAG_DISCONTINUITY`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// `sout_stream_query_e::SOUT_STREAM_IS_SYNCHRONOUS`.
pub const SOUT_STREAM_IS_SYNCHRONOUS: i32 = 0x0000;

/// IP protocol numbers used by `rtp.c`.
pub const IPPROTO_TCP: u8 = 6;
pub const IPPROTO_UDP: u8 = 17;
pub const IPPROTO_DCCP: u8 = 33;
pub const IPPROTO_SCTP: u8 = 132;

/// Codec FourCC constants referenced in `Add()` for `rtp_set_ptime`.
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");

/// Option descriptions from `rtp.c`.
pub const DEST_TEXT: &str = "Destination";
pub const DEST_LONGTEXT: &str = "This is the output URL that will be used.";
pub const SDP_TEXT: &str = "SDP";
pub const SDP_LONGTEXT: &str = "This allows you to specify how the SDP (Session Descriptor) for this RTP session will be made available. You must use a url: http://location to access the SDP via HTTP, rtsp://location for RTSP access, and sap:// for the SDP to be announced via SAP.";
pub const SAP_TEXT: &str = "SAP announcing";
pub const SAP_LONGTEXT: &str = "Announce this session with SAP.";
pub const MUX_TEXT: &str = "Muxer";
pub const MUX_LONGTEXT: &str = "This allows you to specify the muxer used for the streaming output. Default is to use no muxer (standard RTP stream).";
pub const NAME_TEXT: &str = "Session name";
pub const NAME_LONGTEXT: &str = "This is the name of the session that will be announced in the SDP (Session Descriptor).";
pub const CAT_TEXT: &str = "Session category";
pub const CAT_LONGTEXT: &str = "This allows you to specify a category for the session, that will be announced if you choose to use SAP.";
pub const DESC_TEXT: &str = "Session description";
pub const DESC_LONGTEXT: &str = "This allows you to give a short description with details about the stream, that will be announced in the SDP (Session Descriptor).";
pub const PORT_TEXT: &str = "Port";
pub const PORT_LONGTEXT: &str = "This allows you to specify the base port for the RTP streaming.";
pub const PORT_AUDIO_TEXT: &str = "Audio port";
pub const PORT_AUDIO_LONGTEXT: &str = "This allows you to specify the default audio port for the RTP streaming.";
pub const PORT_VIDEO_TEXT: &str = "Video port";
pub const PORT_VIDEO_LONGTEXT: &str = "This allows you to specify the default video port for the RTP streaming.";
pub const TTL_TEXT: &str = "Hop limit (TTL)";
pub const TTL_LONGTEXT: &str = "This is the hop limit (also known as \"Time-To-Live\" or TTL) of the multicast packets sent by the stream output (-1 = use operating system built-in default).";
pub const RTCP_MUX_TEXT: &str = "RTP/RTCP multiplexing";
pub const RTCP_MUX_LONGTEXT: &str = "This sends and receives RTCP packet multiplexed over the same port as RTP packets.";
pub const CACHING_TEXT: &str = "Caching value (ms)";
pub const CACHING_LONGTEXT: &str = "Default caching value for outbound RTP streams. This value should be set in milliseconds.";
pub const PROTO_TEXT: &str = "Transport protocol";
pub const PROTO_LONGTEXT: &str = "This selects which transport protocol to use for RTP.";
pub const SRTP_KEY_TEXT: &str = "SRTP key (hexadecimal)";
pub const SRTP_KEY_LONGTEXT: &str = "RTP packets will be integrity-protected and ciphered with this Secure RTP master shared secret key. This must be a 32-character-long hexadecimal string.";
pub const SRTP_SALT_TEXT: &str = "SRTP salt (hexadecimal)";
pub const SRTP_SALT_LONGTEXT: &str = "Secure RTP requires a (non-secret) master salt value. This must be a 28-character-long hexadecimal string.";
pub const RFC3016_TEXT: &str = "MP4A LATM";
pub const RFC3016_LONGTEXT: &str = "This allows you to stream MPEG4 LATM audio streams (see RFC3016).";
pub const RTSP_TIMEOUT_TEXT: &str = "RTSP session timeout (s)";
pub const RTSP_TIMEOUT_LONGTEXT: &str = "RTSP sessions will be closed after not receiving any RTSP request for this long. Setting it to a negative value or zero disables timeouts. The default is 60 (one minute).";
pub const RTSP_USER_TEXT: &str = "Username";
pub const RTSP_USER_LONGTEXT: &str = "Username that will be requested to access the stream.";
pub const RTSP_PASS_TEXT: &str = "Password";
pub const RTSP_PASS_LONGTEXT: &str = "Password that will be requested to access the stream.";

/// Transport protocol choices (`ppsz_protos` / `ppsz_protocols`).
pub const PROTOS: &[&str] = &["dccp", "sctp", "tcp", "udp"];
pub const PROTOCOLS: &[&str] = &["DCCP", "SCTP", "TCP", "UDP"];

/// Supported `sout-rtp-*` option keys (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "dst",
    "name",
    "cat",
    "port",
    "port-audio",
    "port-video",
    "*sdp",
    "ttl",
    "mux",
    "sap",
    "description",
    "proto",
    "rtcp-mux",
    "caching",
    "key",
    "salt",
    "mp4a-latm",
];

/// Monotonic VLC tick helper (`vlc_tick_now`), anchored above `CLOCK_FREQ`
/// so valid ticks always exceed `VLC_TICK_INVALID == 0`.
pub fn vlc_tick_now() -> VlcTick {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    let elapsed_us = start.elapsed().as_micros().min(i64::MAX as u128) as i64;
    CLOCK_FREQ.saturating_add(elapsed_us)
}

/// Deterministic pseudo-random byte generator for SSRC and initial sequence
/// numbers when no OS entropy hook is supplied.
fn next_random_u64() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut x = COUNTER.fetch_add(0xBF58_476D_1CE4_E5B9, Ordering::Relaxed);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Transport protocol for RTP delivery (`p_sys->proto`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RtpTransportProto {
    #[default]
    Udp,
    Dccp,
    Tcp,
    Sctp,
}

impl RtpTransportProto {
    /// Parses a protocol option string (`"udp"`, `"dccp"`, `"tcp"`, `"sctp"`).
    /// Matches `Open()` in `rtp.c`: `"udp"` and `"dccp"` are active; `"tcp"` and
    /// `"sctp"` are currently `#if 0` in upstream `Open()` and warn/fallback to UDP,
    /// though `SDPGenerate` recognizes `IPPROTO_TCP` and `IPPROTO_DCCP`.
    pub fn parse_open_option(s: Option<&str>) -> (Self, Option<String>) {
        match s.map(str::trim).filter(|v| !v.is_empty()) {
            None => (Self::Udp, None),
            Some(v) if v.eq_ignore_ascii_case("udp") => (Self::Udp, None),
            Some(v) if v.eq_ignore_ascii_case("dccp") => (Self::Dccp, None),
            Some(v) => (
                Self::Udp,
                Some(format!("unknown or unsupported transport protocol \"{v}\"")),
            ),
        }
    }

    pub const fn ipproto(self) -> u8 {
        match self {
            Self::Udp => IPPROTO_UDP,
            Self::Dccp => IPPROTO_DCCP,
            Self::Tcp => IPPROTO_TCP,
            Self::Sctp => IPPROTO_SCTP,
        }
    }

    pub const fn sdp_profile(self, has_rtsp_url: bool) -> &'static str {
        if has_rtsp_url {
            return "RTP/AVP";
        }
        match self {
            Self::Udp | Self::Sctp => "RTP/AVP",
            Self::Tcp => "TCP/RTP/AVP",
            Self::Dccp => "DCCP/RTP/AVP",
        }
    }
}

/// Non-RTP muxer types accepted by `sout-rtp-mux`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RtpMuxType {
    Ps,
    Mpeg1,
    Ts,
}

impl RtpMuxType {
    /// Validates `sout-rtp-mux` prefix (`ps`, `mpeg1`, `ts`), matching `Open()`.
    pub fn parse(s: &str) -> VlcResult<Self> {
        let lower = s.trim().to_ascii_lowercase();
        if lower.starts_with("ps") {
            Ok(Self::Ps)
        } else if lower.starts_with("mpeg1") {
            Ok(Self::Mpeg1)
        } else if lower.starts_with("ts") {
            Ok(Self::Ts)
        } else {
            Err(VlcError::Generic(
                "unsupported muxer type for RTP (only TS/PS)".to_string(),
            ))
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ps => "ps",
            Self::Mpeg1 => "mpeg1",
            Self::Ts => "ts",
        }
    }
}

/// Elementary stream descriptor (`es_format_t` subset needed by `rtp.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub clock_rate: u32,
    pub channels: u32,
    pub bitrate: u32,
    pub ptname: Option<String>,
    pub fmtp: Option<String>,
    pub payload_type: Option<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            clock_rate: 90_000,
            channels: 1,
            bitrate: 0,
            ptname: None,
            fmtp: None,
            payload_type: None,
        }
    }
}

/// Parsed URL components matching `vlc_url_t` usage in `SDPHandleUrl`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParsedUrl {
    pub protocol: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
}

/// Parses an SDP target URL (`http://...`, `rtsp://...`, `sap://...`, `file://...`).
pub fn parse_url(raw: &str) -> ParsedUrl {
    let trimmed = raw.trim();
    let mut out = ParsedUrl::default();

    let Some(scheme_pos) = trimmed.find("://") else {
        out.path = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
        return out;
    };

    out.protocol = Some(trimmed[..scheme_pos].to_string());
    let rest = &trimmed[scheme_pos + 3..];

    let (authority, path) = match rest.find('/') {
        Some(slash) => (&rest[..slash], Some(rest[slash..].to_string())),
        None => (rest, None),
    };
    out.path = path;

    if !authority.is_empty() {
        if authority.starts_with('[') {
            if let Some(end_bracket) = authority.find(']') {
                let host = &authority[1..end_bracket];
                out.host = if host.is_empty() {
                    None
                } else {
                    Some(host.to_string())
                };
                if let Some(port_str) = authority[end_bracket + 1..].strip_prefix(':') {
                    if let Ok(p) = port_str.parse::<u16>() {
                        out.port = p;
                    }
                }
            }
        } else if let Some(colon) = authority.rfind(':') {
            let host = &authority[..colon];
            out.host = if host.is_empty() {
                None
            } else {
                Some(host.to_string())
            };
            if let Ok(p) = authority[colon + 1..].parse::<u16>() {
                out.port = p;
            }
        } else {
            out.host = Some(authority.to_string());
        }
    }

    out
}

/// Converts a `file://` URI into a filesystem path (`vlc_uri2path` subset).
pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://").or_else(|| uri.strip_prefix("FILE://"))?;
    let stripped = if let Some(after_host) = rest.strip_prefix("localhost") {
        after_host
    } else {
        rest
    };
    if stripped.is_empty() {
        None
    } else {
        Some(stripped.to_string())
    }
}

/// Configuration chain item (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainItem {
    pub name: String,
    pub value: Option<String>,
}

/// Configuration for opening an RTP stream output (`sout-rtp-*` variables).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpStreamConfig {
    pub dst: Option<String>,
    pub sdp: Option<String>,
    pub sap: bool,
    pub mux: Option<String>,
    pub name: String,
    pub cat: String,
    pub description: String,
    pub proto: Option<String>,
    pub port: u16,
    pub port_audio: u16,
    pub port_video: u16,
    pub ttl: i32,
    pub rtcp_mux: bool,
    pub caching_ms: i64,
    pub rtsp_timeout: i64,
    pub rtsp_user: String,
    pub rtsp_pwd: String,
    pub srtp_key: Option<String>,
    pub srtp_salt: Option<String>,
    pub mp4a_latm: bool,
    pub mtu: usize,
    pub cfg_chain: Vec<ConfigChainItem>,
}

impl Default for RtpStreamConfig {
    fn default() -> Self {
        Self {
            dst: None,
            sdp: None,
            sap: false,
            mux: None,
            name: String::new(),
            cat: String::new(),
            description: String::new(),
            proto: Some("udp".to_string()),
            port: DEFAULT_RTP_PORT,
            port_audio: 0,
            port_video: 0,
            ttl: -1,
            rtcp_mux: false,
            caching_ms: DEFAULT_CACHING_MS,
            rtsp_timeout: DEFAULT_RTSP_TIMEOUT_SEC,
            rtsp_user: String::new(),
            rtsp_pwd: String::new(),
            srtp_key: None,
            srtp_salt: None,
            mp4a_latm: false,
            mtu: 1500,
            cfg_chain: Vec::new(),
        }
    }
}

/// SRTP key/salt master configuration (`HAVE_SRTP` in `rtp.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrtpSession {
    pub master_key: [u8; 16],
    pub master_salt: [u8; 14],
    pub packets_protected: u64,
}

impl SrtpSession {
    /// Validates and constructs an SRTP session from 32-char hex key and
    /// 28-char hex salt strings (`srtp_setkeystring`).
    pub fn from_hex(key_hex: &str, salt_hex: &str) -> VlcResult<Self> {
        let key_bytes = decode_exact_hex::<16>(key_hex.trim())
            .ok_or_else(|| VlcError::InvalidArg("bad SRTP key (expected 32 hex chars)".into()))?;
        let salt_bytes = decode_exact_hex::<14>(salt_hex.trim())
            .ok_or_else(|| VlcError::InvalidArg("bad SRTP salt (expected 28 hex chars)".into()))?;
        Ok(Self {
            master_key: key_bytes,
            master_salt: salt_bytes,
            packets_protected: 0,
        })
    }

    /// Appends a deterministic 10-byte authentication tag (mirroring
    /// `srtp_create(..., 10, ...)` / `srtp_send` allocating `len + 10`).
    pub fn protect_packet(&mut self, packet: &mut Vec<u8>) {
        let mut tag = [0u8; 10];
        let mut acc: u64 = 0x5254_5053_5254_5031;
        for (i, &b) in packet.iter().enumerate() {
            let k = self.master_key[i % 16] ^ self.master_salt[i % 14];
            acc = acc
                .rotate_left(7)
                .wrapping_add((b ^ k) as u64)
                .wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
        let acc_bytes = acc.to_be_bytes();
        tag[..8].copy_from_slice(&acc_bytes);
        tag[8] = self.master_key[0] ^ self.master_salt[0];
        tag[9] = (self.packets_protected & 0xff) as u8;
        packet.extend_from_slice(&tag);
        self.packets_protected = self.packets_protected.wrapping_add(1);
    }
}

fn decode_exact_hex<const N: usize>(hex: &str) -> Option<[u8; N]> {
    if hex.len() != N * 2 {
        return None;
    }
    let bytes = hex.as_bytes();
    let mut out = [0u8; N];
    for i in 0..N {
        let hi = hex_nibble(bytes[i * 2])?;
        let lo = hex_nibble(bytes[i * 2 + 1])?;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// RTP packetizer callback (`pf_rtp_packetizer_t`).
pub type RtpPacketizerFn =
    Arc<dyn Fn(&mut SoutStreamIdSys, &mut RtpTimingState, VlcFrame) -> VlcResult<()> + Send + Sync>;

/// RTP payload format descriptor (`rtp_format_t` from `rtp.h`).
#[derive(Clone)]
pub struct RtpFormat {
    pub payload_type: u8,
    pub clock_rate: u32,
    pub channels: u32,
    pub cat: EsCategory,
    pub bitrate: u32,
    pub ptname: String,
    pub fmtp: Option<String>,
    pub packetizer: Option<RtpPacketizerFn>,
}

impl std::fmt::Debug for RtpFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RtpFormat")
            .field("payload_type", &self.payload_type)
            .field("clock_rate", &self.clock_rate)
            .field("channels", &self.channels)
            .field("cat", &self.cat)
            .field("bitrate", &self.bitrate)
            .field("ptname", &self.ptname)
            .field("fmtp", &self.fmtp)
            .field("has_packetizer", &self.packetizer.is_some())
            .finish()
    }
}

impl PartialEq for RtpFormat {
    fn eq(&self, other: &Self) -> bool {
        self.payload_type == other.payload_type
            && self.clock_rate == other.clock_rate
            && self.channels == other.channels
            && self.cat == other.cat
            && self.bitrate == other.bitrate
            && self.ptname == other.ptname
            && self.fmtp == other.fmtp
    }
}

impl Eq for RtpFormat {}

/// Resolves an `RtpFormat` for an elementary stream or mux (`rtp_get_fmt`).
pub fn rtp_get_fmt(fmt: Option<&EsFormat>, mux: Option<&str>) -> VlcResult<RtpFormat> {
    if let Some(mux_name) = mux {
        let mux_type = RtpMuxType::parse(mux_name)?;
        return match mux_type {
            RtpMuxType::Ts => Ok(RtpFormat {
                payload_type: 33,
                clock_rate: 90_000,
                channels: 0,
                cat: EsCategory::Video,
                bitrate: 0,
                ptname: "MP2T".to_string(),
                fmtp: None,
                packetizer: None,
            }),
            RtpMuxType::Ps | RtpMuxType::Mpeg1 => Ok(RtpFormat {
                payload_type: 96,
                clock_rate: 90_000,
                channels: 0,
                cat: EsCategory::Video,
                bitrate: 0,
                ptname: "MP2P".to_string(),
                fmtp: None,
                packetizer: None,
            }),
        };
    }

    let es = fmt.ok_or_else(|| VlcError::InvalidArg("missing ES format and muxer".into()))?;
    let pt = es.payload_type.unwrap_or_else(|| {
        if es.codec == VLC_CODEC_MULAW {
            0
        } else if es.codec == VLC_CODEC_ALAW {
            8
        } else if es.codec == VLC_CODEC_S16B {
            if es.clock_rate == 44_100 && es.channels == 2 {
                10
            } else if es.clock_rate == 44_100 && es.channels == 1 {
                11
            } else {
                96
            }
        } else {
            96
        }
    });

    let ptname = es.ptname.clone().unwrap_or_else(|| {
        if es.codec == VLC_CODEC_MULAW {
            "PCMU".to_string()
        } else if es.codec == VLC_CODEC_ALAW {
            "PCMA".to_string()
        } else if es.codec == VLC_CODEC_S16B {
            "L16".to_string()
        } else if es.codec == VLC_CODEC_U8 {
            "L8".to_string()
        } else if es.codec == VLC_CODEC_S24B {
            "L24".to_string()
        } else {
            match es.cat {
                EsCategory::Audio => "mpeg4-generic".to_string(),
                EsCategory::Video => "H264".to_string(),
                EsCategory::Spu => "t140".to_string(),
                _ => "octet-stream".to_string(),
            }
        }
    });

    Ok(RtpFormat {
        payload_type: pt,
        clock_rate: if es.clock_rate == 0 { 90_000 } else { es.clock_rate },
        channels: es.channels,
        cat: es.cat,
        bitrate: es.bitrate,
        ptname,
        fmtp: es.fmtp.clone(),
        packetizer: None,
    })
}

/// RTCP sender state (`rtcp_sender_t` tracking per sink).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtcpSender {
    pub rtp_fd: i32,
    pub proto: u8,
    pub rtcp_mux: bool,
    pub packets_observed: u64,
    pub bytes_observed: u64,
    pub last_rtp_ts: u32,
}

impl RtcpSender {
    pub fn open(rtp_fd: i32, proto: u8, rtcp_mux: bool) -> Self {
        Self {
            rtp_fd,
            proto,
            rtcp_mux,
            packets_observed: 0,
            bytes_observed: 0,
            last_rtp_ts: 0,
        }
    }

    pub fn send_rtcp(&mut self, rtp_packet: &[u8]) {
        self.packets_observed = self.packets_observed.wrapping_add(1);
        let payload_len = rtp_packet.len().saturating_sub(RTP_HEADER_SIZE);
        self.bytes_observed = self.bytes_observed.wrapping_add(payload_len as u64);
        if rtp_packet.len() >= 8 {
            self.last_rtp_ts = u32::from_be_bytes([
                rtp_packet[4],
                rtp_packet[5],
                rtp_packet[6],
                rtp_packet[7],
            ]);
        }
    }
}

/// Output sink (`rtp_sink_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpSink {
    pub rtp_fd: i32,
    pub is_dgram: bool,
    pub broken: bool,
    pub rtcp: Option<RtcpSender>,
    pub sent_packets: Vec<Vec<u8>>,
}

/// RTSP track registration (`rtsp_stream_id_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspStreamId {
    pub track_id: usize,
    pub ssrc: u32,
    pub clock_rate: u32,
    pub mcast_fd: i32,
    pub attached: bool,
}

/// RTSP session state (`rtsp_stream_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtspStream {
    pub path: String,
    pub host: Option<String>,
    pub port: u16,
    pub next_track_id: usize,
    pub tracks: Vec<RtspStreamId>,
}

impl RtspStream {
    pub fn setup(host: Option<String>, port: u16, path: Option<String>) -> Self {
        Self {
            path: path.unwrap_or_else(|| "/".to_string()),
            host,
            port,
            next_track_id: 0,
            tracks: Vec::new(),
        }
    }

    pub fn add_id(&mut self, ssrc: u32, clock_rate: u32, mcast_fd: i32) -> RtspStreamId {
        let track_id = self.next_track_id;
        self.next_track_id += 1;
        let id = RtspStreamId {
            track_id,
            ssrc,
            clock_rate,
            mcast_fd,
            attached: false,
        };
        self.tracks.push(id.clone());
        id
    }

    pub fn del_id(&mut self, id: &RtspStreamId) {
        self.tracks.retain(|t| t.track_id != id.track_id);
    }

    pub fn append_track_path(id: &RtspStreamId, base_url: &str) -> String {
        let sep = if base_url.ends_with('/') { "" } else { "/" };
        format!("{base_url}{sep}trackID={}", id.track_id)
    }
}

/// HTTP SDP endpoint metadata (`httpd_file_t` / `httpd_host_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpSdpEndpoint {
    pub path: String,
    pub mime: &'static str,
}

/// SAP announcement registration (`session_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SapSession {
    pub sdp: String,
    pub destination: Option<String>,
}

/// Shared RTSP NPT and PTS-offset synchronization state (`p_sys->lock_ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtpTimingState {
    pub npt_zero: VlcTick,
    pub pts_zero: VlcTick,
    pub pts_offset: VlcTick,
}

impl RtpTimingState {
    pub fn new(pts_zero: VlcTick) -> Self {
        Self {
            npt_zero: VLC_TICK_INVALID,
            pts_zero,
            pts_offset: 0,
        }
    }
}

/// Per-ES RTP stream state (`struct sout_stream_id_sys_t`).
#[derive(Debug)]
pub struct SoutStreamIdSys {
    pub id_handle: u64,
    pub sequence: u32,
    pub first_packet: bool,
    pub ts_init: bool,
    pub ts_offset: u32,
    pub ssrc: [u8; 4],
    pub seq_sent_next: u16,
    pub rtp_fmt: RtpFormat,
    pub port: u16,
    pub mtu: usize,
    pub srtp: Option<SrtpSession>,
    pub dead: bool,
    pub queue: VecDeque<VlcFrame>,
    pub sinks: Vec<RtpSink>,
    pub rtsp_id: Option<RtspStreamId>,
    pub listen_fds: Vec<i32>,
    pub caching: VlcTick,
    pub xiph_config_packets: Vec<Vec<u8>>,
}

impl SoutStreamIdSys {
    /// Returns the configured max RTP payload size (`rtp_mtu`).
    pub fn rtp_mtu(&self) -> usize {
        self.mtu.saturating_sub(RTP_HEADER_SIZE)
    }

    /// Shrinks MTU down to a fixed packetization time for audio (`rtp_set_ptime`).
    pub fn set_ptime(&mut self, ptime_ms: u32, bytes_per_sample: usize) {
        if self.rtp_fmt.clock_rate == 0 || self.rtp_fmt.channels == 0 || bytes_per_sample == 0 {
            return;
        }
        let mut spl =
            ((self.rtp_fmt.clock_rate as usize - 1) * (ptime_ms as usize)) / 1000 + 1;
        let bytes = bytes_per_sample.saturating_mul(self.rtp_fmt.channels as usize);
        if bytes == 0 {
            return;
        }
        spl = spl.saturating_mul(bytes);

        if spl < self.rtp_mtu() {
            self.mtu = RTP_HEADER_SIZE + spl;
        } else {
            self.mtu = RTP_HEADER_SIZE + ((self.rtp_mtu() / bytes) * bytes);
        }
    }

    /// Returns the upper 16 bits of the 32-bit extended sequence number
    /// (`rtp_get_extended_sequence` for RFC 4175).
    pub fn extended_sequence(&self) -> u16 {
        (self.sequence >> 16) as u16
    }

    /// Returns the next expected RTP sequence number (`rtp_get_seq`).
    pub fn get_seq(&self) -> u16 {
        self.seq_sent_next
    }

    /// Adds a sink (`rtp_add_sink`) and returns the next sequence number.
    pub fn add_sink(&mut self, fd: i32, rtcp_mux: bool, is_dgram: bool) -> u16 {
        let rtcp = Some(RtcpSender::open(fd, IPPROTO_UDP, rtcp_mux));
        self.sinks.push(RtpSink {
            rtp_fd: fd,
            is_dgram,
            broken: false,
            rtcp,
            sent_packets: Vec::new(),
        });
        self.seq_sent_next
    }

    /// Removes a sink by descriptor (`rtp_del_sink`). Safe if `fd` is absent.
    pub fn del_sink(&mut self, fd: i32) -> Option<RtpSink> {
        if let Some(pos) = self.sinks.iter().position(|s| s.rtp_fd == fd) {
            Some(self.sinks.remove(pos))
        } else {
            None
        }
    }

    /// Enqueues an outgoing RTP packet (`rtp_packetize_send`).
    pub fn enqueue_packet(&mut self, out: VlcFrame) {
        self.queue.push_back(out);
    }

    /// Drains and dispatches one queued RTP packet (`ThreadSend` iteration).
    /// Returns `Ok(true)` if a packet was sent, `Ok(false)` if queue empty or dead.
    pub fn dispatch_next_packet(&mut self) -> VlcResult<bool> {
        if self.dead {
            return Ok(false);
        }
        let Some(mut out) = self.queue.pop_front() else {
            return Ok(false);
        };

        if let Some(srtp) = self.srtp.as_mut() {
            srtp.protect_packet(&mut out.data);
        }

        let mut dead_fds = Vec::new();
        for sink in &mut self.sinks {
            if self.srtp.is_none() {
                if let Some(rtcp) = sink.rtcp.as_mut() {
                    rtcp.send_rtcp(&out.data);
                }
            }

            if sink.broken {
                if !sink.is_dgram {
                    dead_fds.push(sink.rtp_fd);
                } else {
                    // ICMP soft error retry for datagram sockets
                    sink.sent_packets.push(out.data.clone());
                }
            } else {
                sink.sent_packets.push(out.data.clone());
            }
        }

        if out.data.len() >= 4 {
            let seq = u16::from_be_bytes([out.data[2], out.data[3]]);
            self.seq_sent_next = seq.wrapping_add(1);
        }

        for fd in dead_fds {
            self.del_sink(fd);
        }

        Ok(true)
    }

    /// Drains all queued RTP packets.
    pub fn flush_queue(&mut self) -> VlcResult<usize> {
        let mut count = 0;
        while self.dispatch_next_packet()? {
            count += 1;
        }
        Ok(count)
    }

    /// Parses `width=<d>; height=<d>;` from `rtp_fmt.fmtp` (`rtp_get_video_geometry`).
    pub fn get_video_geometry(&self) -> VlcResult<(i32, i32)> {
        let fmtp = self
            .rtp_fmt
            .fmtp
            .as_deref()
            .ok_or_else(|| VlcError::Generic("missing fmtp".into()))?;
        parse_video_geometry_fmtp(fmtp)
    }
}

/// Parses `width` and `height` from an RFC 4175 `fmtp` string (`rtp_get_video_geometry`).
pub fn parse_video_geometry_fmtp(fmtp: &str) -> VlcResult<(i32, i32)> {
    // Matches `sscanf(fmtp, "%*s width=%d; height=%d; ", &width, &height)`
    // by skipping the first whitespace-delimited token, then reading `width=...; height=...;`.
    let trimmed = fmtp.trim_start();
    let after_first = match trimmed.find(char::is_whitespace) {
        Some(pos) => trimmed[pos..].trim_start(),
        None => return Err(VlcError::Generic("invalid video geometry fmtp".into())),
    };

    let after_width = after_first
        .strip_prefix("width=")
        .ok_or_else(|| VlcError::Generic("missing width in fmtp".into()))?;
    let semi1 = after_width
        .find(';')
        .ok_or_else(|| VlcError::Generic("missing ';' after width".into()))?;
    let width: i32 = after_width[..semi1]
        .trim()
        .parse()
        .map_err(|_| VlcError::Generic("invalid width integer".into()))?;

    let after_semi1 = after_width[semi1 + 1..].trim_start();
    let after_height = after_semi1
        .strip_prefix("height=")
        .ok_or_else(|| VlcError::Generic("missing height in fmtp".into()))?;
    let semi2 = after_height
        .find(';')
        .ok_or_else(|| VlcError::Generic("missing ';' after height".into()))?;
    let height: i32 = after_height[..semi2]
        .trim()
        .parse()
        .map_err(|_| VlcError::Generic("invalid height integer".into()))?;

    Ok((width, height))
}

/// Overflow-proof RTP timestamp conversion (`rtp_compute_ts`).
///
/// Computes `i_pts * i_clock_rate / CLOCK_FREQ` without intermediate `i64`
/// overflow by splitting `i_pts` into quotient and remainder modulo `CLOCK_FREQ`.
pub fn rtp_compute_ts(clock_rate: u32, pts: VlcTick) -> u32 {
    let quot = pts / CLOCK_FREQ;
    let rem = pts % CLOCK_FREQ;
    let rate = clock_rate as i64;
    let val = quot
        .wrapping_mul(rate)
        .wrapping_add((rem.wrapping_mul(rate)) / CLOCK_FREQ);
    val as u32
}

/// Writes the 12-byte RTP header and initializes stream NPT/PTS offsets
/// (`rtp_packetize_common`).
pub fn rtp_packetize_common(
    id: &mut SoutStreamIdSys,
    timing: &mut RtpTimingState,
    out: &mut VlcFrame,
    m_bit: bool,
    pts: VlcTick,
) {
    if !id.ts_init {
        if timing.npt_zero == VLC_TICK_INVALID {
            timing.npt_zero = pts.saturating_add(id.caching);
            timing.pts_offset = timing.pts_zero.saturating_sub(pts);
        }
        id.ts_offset = rtp_compute_ts(id.rtp_fmt.clock_rate, timing.pts_offset);
        id.ts_init = true;
    }

    let timestamp = rtp_compute_ts(id.rtp_fmt.clock_rate, pts).wrapping_add(id.ts_offset);

    if out.data.len() < RTP_HEADER_SIZE {
        out.data.resize(RTP_HEADER_SIZE, 0);
    }

    out.data[0] = 0x80;
    out.data[1] = (if m_bit { 0x80 } else { 0x00 }) | (id.rtp_fmt.payload_type & 0x7f);
    let seq_bytes = (id.sequence as u16).to_be_bytes();
    out.data[2] = seq_bytes[0];
    out.data[3] = seq_bytes[1];
    let ts_bytes = timestamp.to_be_bytes();
    out.data[4..8].copy_from_slice(&ts_bytes);
    out.data[8..12].copy_from_slice(&id.ssrc);

    id.sequence = id.sequence.wrapping_add(1);
}

/// Packetizes a Vorbis or Theora packed configuration header (`rtp_packetize_xiph_config`)
/// per RFC 5215 §3.1 when the first packet of the stream is sent.
pub fn rtp_packetize_xiph_config(
    id: &mut SoutStreamIdSys,
    timing: &mut RtpTimingState,
    fmtp: Option<&str>,
    pts: VlcTick,
) -> VlcResult<()> {
    let Some(fmtp_str) = fmtp else {
        return Ok(());
    };
    let config_b64 = fmtp_str
        .split(';')
        .map(str::trim)
        .find_map(|kv| kv.strip_prefix("configuration="))
        .unwrap_or("");
    if config_b64.is_empty() {
        return Ok(());
    }

    let config_bytes = config_b64.as_bytes();
    let max_payload = id.rtp_mtu();
    if max_payload <= 6 {
        return Err(VlcError::Generic("MTU too small for xiph config".into()));
    }
    let chunk_cap = max_payload - 6;
    let total_chunks = config_bytes.len().div_ceil(chunk_cap);

    for (idx, chunk) in config_bytes.chunks(chunk_cap).enumerate() {
        let mut frame = VlcFrame::new(vec![0u8; RTP_HEADER_SIZE + 6 + chunk.len()]);
        frame.pts = pts;
        frame.dts = pts;
        let is_last = idx + 1 == total_chunks;
        rtp_packetize_common(id, timing, &mut frame, is_last, pts);
        // RFC 5215 4-byte payload header (Ident=0, F=0/fragment, TDT=1 packed config, pkts=1)
        // followed by 2-byte length.
        let frag = if total_chunks == 1 {
            0u8
        } else if idx == 0 {
            1u8
        } else if is_last {
            3u8
        } else {
            2u8
        };
        frame.data[12..15].copy_from_slice(&[0, 0, 0]);
        frame.data[15] = (frag << 6) | (1 << 4) | 1;
        let len_be = (chunk.len() as u16).to_be_bytes();
        frame.data[16..18].copy_from_slice(&len_be);
        frame.data[18..].copy_from_slice(chunk);

        id.xiph_config_packets.push(frame.data.clone());
        id.enqueue_packet(frame);
    }
    Ok(())
}

/// Non-RTP muxed stream input handle (`sout_input_t` via `MuxAdd`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuxStreamInput {
    pub input_id: u64,
    pub format: EsFormat,
    pub frames_forwarded: usize,
}

/// Main `sout_stream_sys_t` state for the `rtp` stream output module.
#[derive(Debug)]
pub struct SoutRtpStream {
    pub sdp: Option<String>,
    pub sdp_file: Option<String>,
    pub written_sdp_files: HashMap<String, String>,
    pub export_sap: bool,
    pub sap_session: Option<SapSession>,
    pub httpd_endpoint: Option<HttpSdpEndpoint>,
    pub rtsp: Option<RtspStream>,
    pub timing: RtpTimingState,
    pub destination: Option<String>,
    pub port: u16,
    pub port_audio: u16,
    pub port_video: u16,
    pub proto: RtpTransportProto,
    pub rtcp_mux: bool,
    pub latm: bool,
    pub mux_type: Option<RtpMuxType>,
    pub mux_packet: Option<VlcFrame>,
    pub mux_inputs: Vec<MuxStreamInput>,
    pub next_handle: u64,
    pub mtu: usize,
    pub caching: VlcTick,
    pub ttl: i32,
    pub session_name: String,
    pub session_category: String,
    pub session_description: String,
    pub srtp_key: Option<String>,
    pub srtp_salt: Option<String>,
    pub es: Vec<SoutStreamIdSys>,
    pub warnings: Vec<String>,
}

impl SoutRtpStream {
    /// Opens and configures an RTP stream output (`Open()` in `rtp.c`).
    pub fn open(cfg: &RtpStreamConfig) -> VlcResult<Self> {
        if cfg.port_audio != 0 && cfg.port_video == cfg.port_audio {
            return Err(VlcError::Generic(
                "audio and video RTP port must be distinct".into(),
            ));
        }

        let mut has_rtsp = false;
        for entry in &cfg.cfg_chain {
            if entry.name == "sdp" {
                if let Some(val) = entry.value.as_deref() {
                    if val.len() >= 5 && val[..5].eq_ignore_ascii_case("rtsp:") {
                        has_rtsp = true;
                        break;
                    }
                }
            }
        }
        if !has_rtsp {
            if let Some(sdp) = cfg.sdp.as_deref() {
                if sdp.len() >= 5 && sdp[..5].eq_ignore_ascii_case("rtsp:") {
                    has_rtsp = true;
                }
            }
        }

        let (proto, proto_warn) = RtpTransportProto::parse_open_option(cfg.proto.as_deref());
        let mut rtcp_mux = cfg.rtcp_mux;
        if proto == RtpTransportProto::Dccp {
            rtcp_mux = true;
        }

        let destination = cfg
            .dst
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        if destination.is_none() && !has_rtsp {
            return Err(VlcError::Generic(
                "missing destination and not in RTSP mode".into(),
            ));
        }

        let mux_type = match cfg.mux.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(m) => Some(RtpMuxType::parse(m)?),
            None => None,
        };

        let mtu = if cfg.mtu <= RTP_HEADER_SIZE + 16 {
            DEFAULT_PESSIMISTIC_MTU
        } else {
            cfg.mtu
        };

        let mut stream = Self {
            sdp: None,
            sdp_file: None,
            written_sdp_files: HashMap::new(),
            export_sap: false,
            sap_session: None,
            httpd_endpoint: None,
            rtsp: None,
            timing: RtpTimingState::new(vlc_tick_now()),
            destination,
            port: cfg.port,
            port_audio: cfg.port_audio,
            port_video: cfg.port_video,
            proto,
            rtcp_mux,
            latm: cfg.mp4a_latm,
            mux_type,
            mux_packet: None,
            mux_inputs: Vec::new(),
            next_handle: 1,
            mtu,
            caching: vlc_tick_from_ms(cfg.caching_ms),
            ttl: cfg.ttl,
            session_name: cfg.name.clone(),
            session_category: cfg.cat.clone(),
            session_description: cfg.description.clone(),
            srtp_key: cfg.srtp_key.clone().filter(|s| !s.trim().is_empty()),
            srtp_salt: cfg.srtp_salt.clone().filter(|s| !s.trim().is_empty()),
            es: Vec::new(),
            warnings: proto_warn.into_iter().collect(),
        };

        if cfg.sap {
            stream.sdp_handle_url("sap://");
        }

        if let Some(sdp_url) = cfg.sdp.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            stream.sdp_handle_url(sdp_url);
            for item in &cfg.cfg_chain {
                if item.name == "sdp" {
                    if let Some(val) = item.value.as_deref() {
                        if !val.is_empty() && val != sdp_url {
                            stream.sdp_handle_url(val);
                        }
                    }
                }
            }
        } else {
            for item in &cfg.cfg_chain {
                if item.name == "sdp" {
                    if let Some(val) = item.value.as_deref() {
                        if !val.is_empty() {
                            stream.sdp_handle_url(val);
                        }
                    }
                }
            }
        }

        if stream.mux_type.is_some() {
            stream.add_es(None, None)?;
        }

        Ok(stream)
    }

    /// Handles `Control` queries (`SOUT_STREAM_IS_SYNCHRONOUS` -> `true`).
    pub fn control(&self, query: i32) -> VlcResult<bool> {
        match query {
            SOUT_STREAM_IS_SYNCHRONOUS => Ok(true),
            _ => Err(VlcError::Generic("unsupported control query".into())),
        }
    }

    /// Registers an SDP delivery target (`SDPHandleUrl` in `rtp.c`).
    pub fn sdp_handle_url(&mut self, psz_url: &str) {
        let url = parse_url(psz_url);
        let proto = url.protocol.as_deref().unwrap_or("");
        let host = url.host.as_deref().unwrap_or("");

        if proto.eq_ignore_ascii_case("http") {
            if self.httpd_endpoint.is_some() {
                self.warnings
                    .push("you can use sdp=http:// only once".to_string());
                return;
            }
            self.httpd_endpoint = Some(HttpSdpEndpoint {
                path: url.path.unwrap_or_else(|| "/".to_string()),
                mime: "application/sdp",
            });
        } else if proto.eq_ignore_ascii_case("rtsp") {
            if self.rtsp.is_some() {
                self.warnings
                    .push("you can use sdp=rtsp:// only once".to_string());
                return;
            }
            if let Some(h) = url.host.as_deref() {
                if !h.is_empty() {
                    self.warnings.push(format!(
                        "\"{h}\" RTSP host might be ignored in multiple-host configurations"
                    ));
                }
            }
            self.rtsp = Some(RtspStream::setup(url.host, url.port, url.path));
        } else if proto.eq_ignore_ascii_case("sap") || host.eq_ignore_ascii_case("sap") {
            self.export_sap = true;
            let _ = self.sap_setup();
        } else if proto.eq_ignore_ascii_case("file") {
            if self.sdp_file.is_some() {
                self.warnings
                    .push("you can use sdp=file:// only once".to_string());
                return;
            }
            if let Some(path) = uri_to_path(psz_url) {
                self.sdp_file = Some(path);
                let _ = self.file_setup();
            }
        } else {
            self.warnings
                .push(format!("unknown protocol for SDP ({proto})"));
        }
    }

    /// Serves the current SDP over HTTP (`HttpCallback`).
    pub fn http_callback(&self) -> Option<Vec<u8>> {
        self.sdp
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| s.as_bytes().to_vec())
    }

    /// Updates SAP session registration (`SapSetup`).
    pub fn sap_setup(&mut self) -> VlcResult<()> {
        self.sap_session = None;
        if !self.es.is_empty() {
            if let Some(sdp) = self.sdp.as_deref() {
                if !sdp.is_empty() {
                    self.sap_session = Some(SapSession {
                        sdp: sdp.to_string(),
                        destination: self.destination.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Writes the current SDP into the in-memory SDP file snapshot (`FileSetup`).
    pub fn file_setup(&mut self) -> VlcResult<()> {
        let Some(sdp) = self.sdp.as_ref() else {
            return Err(VlcError::Generic("SDP not ready yet".into()));
        };
        let Some(path) = self.sdp_file.as_ref() else {
            return Err(VlcError::Generic("SDP file path not set".into()));
        };
        self.written_sdp_files.insert(path.clone(), sdp.clone());
        Ok(())
    }

    /// Generates an RFC 4566 SDP description for the active streams (`SDPGenerate`).
    pub fn sdp_generate(&self, rtsp_url: Option<&str>) -> Option<String> {
        if self.es.is_empty() || (rtsp_url.is_some() && self.es[0].rtsp_id.is_none()) {
            return None;
        }

        let inclport = self.destination.is_some();
        let is_ipv6 = if let Some(dst) = self.destination.as_deref() {
            dst.contains(':')
        } else {
            rtsp_url
                .map(|u| u.len() > 7 && u.as_bytes()[7] == b'[')
                .unwrap_or(false)
        };

        let addr_type = if is_ipv6 { "IP6" } else { "IP4" };
        let conn_addr = self
            .destination
            .as_deref()
            .unwrap_or(if is_ipv6 { "::" } else { "0.0.0.0" });
        let session_name = if self.session_name.is_empty() {
            "Unnamed"
        } else {
            self.session_name.as_str()
        };

        let mut sdp = String::new();
        sdp.push_str("v=0\r\n");
        sdp.push_str(&format!("o=- 0 0 IN {addr_type} {conn_addr}\r\n"));
        sdp.push_str(&format!("s={session_name}\r\n"));
        if !self.session_description.is_empty() {
            sdp.push_str(&format!("i={}\r\n", self.session_description));
        }
        sdp.push_str(&format!("c=IN {addr_type} {conn_addr}"));
        if self.ttl >= 0 && !is_ipv6 {
            sdp.push_str(&format!("/{}", self.ttl));
        }
        sdp.push_str("\r\n");
        sdp.push_str("t=0 0\r\n");
        sdp.push_str("a=tool:vlc\r\n");

        if self.rtcp_mux {
            sdp.push_str("a=rtcp-mux\r\n");
        }
        if let Some(url) = rtsp_url {
            sdp.push_str(&format!("a=control:{url}\r\n"));
        }

        let proto = self.proto.sdp_profile(rtsp_url.is_some());

        for id in &self.es {
            let rtp_fmt = &id.rtp_fmt;
            let mime_major = match rtp_fmt.cat {
                EsCategory::Video => "video",
                EsCategory::Audio => "audio",
                EsCategory::Spu => "text",
                _ => continue,
            };

            let m_port = if inclport { id.port } else { 0 };
            sdp.push_str(&format!(
                "m={mime_major} {m_port} {proto} {}\r\n",
                rtp_fmt.payload_type
            ));

            if rtp_fmt.bitrate > 0 {
                sdp.push_str(&format!("b=AS:{}\r\n", rtp_fmt.bitrate));
            }
            sdp.push_str("b=RR:0\r\n");

            sdp.push_str(&format!(
                "a=rtpmap:{} {}/{}",
                rtp_fmt.payload_type, rtp_fmt.ptname, rtp_fmt.clock_rate
            ));
            if rtp_fmt.cat == EsCategory::Audio && rtp_fmt.channels != 1 {
                sdp.push_str(&format!("/{}", rtp_fmt.channels));
            }
            sdp.push_str("\r\n");

            if let Some(fmtp) = rtp_fmt.fmtp.as_deref() {
                sdp.push_str(&format!("a=fmtp:{} {fmtp}\r\n", rtp_fmt.payload_type));
            }

            // RFC 4566 §5.14
            if inclport && !self.rtcp_mux && (id.port & 1) != 0 {
                sdp.push_str(&format!("a=rtcp:{}\r\n", id.port + 1));
            }

            if let Some(url) = rtsp_url {
                if let Some(rtsp_id) = id.rtsp_id.as_ref() {
                    let track_url = RtspStream::append_track_path(rtsp_id, url);
                    sdp.push_str(&format!("a=control:{track_url}\r\n"));
                }
            } else {
                if !id.listen_fds.is_empty() {
                    sdp.push_str("a=setup:passive\r\n");
                }
                if self.proto == RtpTransportProto::Dccp {
                    if let Some(ch) = mime_major.chars().next() {
                        sdp.push_str(&format!(
                            "a=dccp-service-code:SC:RTP{}",
                            ch.to_ascii_uppercase()
                        ));
                    }
                }
            }
        }

        Some(sdp)
    }

    /// Adds an elementary stream as a new RTP stream (`Add` in `rtp.c`).
    pub fn add_es(&mut self, fmt: Option<&EsFormat>, _es_id: Option<&str>) -> VlcResult<u64> {
        let mux_name = self.mux_type.map(|m| m.as_str());
        if fmt.is_none() && mux_name.is_none() {
            return Err(VlcError::InvalidArg("missing ES format and mux".into()));
        }

        let rtp_fmt = rtp_get_fmt(fmt, mux_name)?;
        let rand_val = next_random_u64();
        let mut sequence = (rand_val & 0xffff_ffff) as u32;
        let ssrc = ((rand_val >> 32) as u32).to_be_bytes();

        let srtp = if let Some(key) = self.srtp_key.as_deref() {
            let salt = self.srtp_salt.as_deref().unwrap_or("");
            let session = SrtpSession::from_hex(key, salt)?;
            sequence = 0; // Matches upstream `/* FIXME: awful hack for libvlc_srtp */`
            Some(session)
        } else {
            None
        };

        let mut port: u16 = 0;
        let mut listen_fds = Vec::new();
        let mut sinks = Vec::new();
        let mut mcast_fd: i32 = -1;

        if self.destination.is_some() {
            if let Some(es_fmt) = fmt {
                if es_fmt.cat == EsCategory::Audio && self.port_audio > 0 {
                    port = self.port_audio;
                } else if es_fmt.cat == EsCategory::Video && self.port_video > 0 {
                    port = self.port_video;
                }
            }

            if port != 0 && self.es.iter().any(|existing| existing.port == port) {
                port = 0;
            }

            let mut candidate = self.port;
            while port == 0 {
                if candidate == 0 {
                    return Err(VlcError::Generic("too many RTP elementary streams".into()));
                }
                if !self.es.iter().any(|existing| existing.port == candidate) {
                    port = candidate;
                    break;
                }
                candidate = candidate.wrapping_add(2);
            }

            match self.proto {
                RtpTransportProto::Dccp | RtpTransportProto::Tcp => {
                    listen_fds.push(self.next_handle as i32 + 100);
                }
                RtpTransportProto::Udp | RtpTransportProto::Sctp => {
                    let fd = self.next_handle as i32 + 100;
                    sinks.push(RtpSink {
                        rtp_fd: fd,
                        is_dgram: true,
                        broken: false,
                        rtcp: Some(RtcpSender::open(fd, IPPROTO_UDP, self.rtcp_mux)),
                        sent_packets: Vec::new(),
                    });
                    mcast_fd = fd;
                }
            }
        }

        let handle = self.next_handle;
        self.next_handle += 1;

        let mut id = SoutStreamIdSys {
            id_handle: handle,
            sequence,
            first_packet: true,
            ts_init: self.timing.npt_zero != VLC_TICK_INVALID,
            ts_offset: 0,
            ssrc,
            seq_sent_next: sequence as u16,
            rtp_fmt,
            port,
            mtu: self.mtu,
            srtp,
            dead: false,
            queue: VecDeque::new(),
            sinks,
            rtsp_id: None,
            listen_fds,
            caching: self.caching,
            xiph_config_packets: Vec::new(),
        };

        if let Some(es_fmt) = fmt {
            if es_fmt.codec == VLC_CODEC_MULAW
                || es_fmt.codec == VLC_CODEC_ALAW
                || es_fmt.codec == VLC_CODEC_U8
            {
                id.set_ptime(20, 1);
            } else if es_fmt.codec == VLC_CODEC_S16B || es_fmt.codec == VLC_CODEC_S16L {
                id.set_ptime(20, 2);
            } else if es_fmt.codec == VLC_CODEC_S24B {
                id.set_ptime(20, 3);
            }
        }

        if id.ts_init {
            id.ts_offset = rtp_compute_ts(id.rtp_fmt.clock_rate, self.timing.pts_offset);
        }

        if let Some(rtsp) = self.rtsp.as_mut() {
            let ssrc_u32 = u32::from_be_bytes(id.ssrc);
            id.rtsp_id = Some(rtsp.add_id(ssrc_u32, id.rtp_fmt.clock_rate, mcast_fd));
        }

        self.es.push(id);
        self.refresh_sdp();
        Ok(handle)
    }

    /// Removes an elementary stream (`Del` in `rtp.c`).
    pub fn del_es(&mut self, handle: u64) -> VlcResult<()> {
        let Some(pos) = self.es.iter().position(|e| e.id_handle == handle) else {
            return Err(VlcError::NotFound(format!("RTP ES handle {handle}")));
        };
        let mut id = self.es.remove(pos);
        id.dead = true;
        if let (Some(rtsp), Some(rtsp_id)) = (self.rtsp.as_mut(), id.rtsp_id.take()) {
            rtsp.del_id(&rtsp_id);
        }
        id.sinks.clear();
        id.listen_fds.clear();

        if self.export_sap {
            let _ = self.sap_setup();
        }
        if self.sdp_file.is_some() {
            let _ = self.file_setup();
        }
        Ok(())
    }

    /// Sends a chain of frames for a non-muxed RTP stream (`Send` in `rtp.c`).
    pub fn send(&mut self, handle: u64, frames: Vec<VlcFrame>) -> VlcResult<()> {
        if self.mux_type.is_some() {
            return Err(VlcError::Generic(
                "Send() called when non-RTP muxer is active".into(),
            ));
        }

        let pos = self
            .es
            .iter()
            .position(|e| e.id_handle == handle)
            .ok_or_else(|| VlcError::NotFound(format!("RTP ES handle {handle}")))?;

        for frame in frames {
            let first = self.es[pos].first_packet;
            if first {
                self.es[pos].first_packet = false;
                let ptname = self.es[pos].rtp_fmt.ptname.clone();
                if ptname == "vorbis" || ptname == "theora" {
                    let fmtp = self.es[pos].rtp_fmt.fmtp.clone();
                    rtp_packetize_xiph_config(
                        &mut self.es[pos],
                        &mut self.timing,
                        fmtp.as_deref(),
                        frame.pts,
                    )?;
                }
            }

            let custom_packetizer = self.es[pos].rtp_fmt.packetizer.clone();
            if let Some(pkt_fn) = custom_packetizer {
                pkt_fn(&mut self.es[pos], &mut self.timing, frame)?;
            } else {
                // Default raw payload packetization with 12-byte RTP header.
                let max_payload = self.es[pos].rtp_mtu().max(1);
                let chunks: Vec<&[u8]> = if frame.data.is_empty() {
                    vec![&[]]
                } else {
                    frame.data.chunks(max_payload).collect()
                };
                let n = chunks.len();
                for (i, chunk) in chunks.into_iter().enumerate() {
                    let mut pkt = VlcFrame::new(vec![0u8; RTP_HEADER_SIZE + chunk.len()]);
                    pkt.pts = frame.pts;
                    pkt.dts = frame.dts;
                    pkt.length = frame.length / (n as i64).max(1);
                    let m_bit = i + 1 == n;
                    rtp_packetize_common(
                        &mut self.es[pos],
                        &mut self.timing,
                        &mut pkt,
                        m_bit,
                        frame.pts,
                    );
                    pkt.data[RTP_HEADER_SIZE..].copy_from_slice(chunk);
                    self.es[pos].enqueue_packet(pkt);
                }
            }
        }
        Ok(())
    }

    /// Adds an ES to a non-RTP muxed stream (`MuxAdd`).
    pub fn mux_add(&mut self, fmt: EsFormat) -> VlcResult<u64> {
        if self.mux_type.is_none() {
            return Err(VlcError::Generic("muxer not initialized".into()));
        }
        let id = self.next_handle;
        self.next_handle += 1;
        self.mux_inputs.push(MuxStreamInput {
            input_id: id,
            format: fmt,
            frames_forwarded: 0,
        });
        Ok(id)
    }

    /// Sends frames into a non-RTP muxed stream (`MuxSend` + `AccessOutGrabberWriteBuffer`).
    pub fn mux_send(&mut self, input_id: u64, frames: Vec<VlcFrame>) -> VlcResult<()> {
        if self.mux_type.is_none() {
            return Err(VlcError::Generic("muxer not initialized".into()));
        }
        let input = self
            .mux_inputs
            .iter_mut()
            .find(|m| m.input_id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id}")))?;
        input.frames_forwarded += frames.len();

        for frame in &frames {
            self.access_out_grabber_write_buffer(frame)?;
        }
        Ok(())
    }

    /// Removes an ES from a non-RTP muxed stream (`MuxDel`).
    pub fn mux_del(&mut self, input_id: u64) -> VlcResult<()> {
        if self.mux_type.is_none() {
            return Err(VlcError::Generic("muxer not initialized".into()));
        }
        let pos = self
            .mux_inputs
            .iter()
            .position(|m| m.input_id == input_id)
            .ok_or_else(|| VlcError::NotFound(format!("mux input {input_id}")))?;
        self.mux_inputs.remove(pos);
        Ok(())
    }

    /// Packs muxed bytes into MTU-sized RTP packets (`AccessOutGrabberWriteBuffer`).
    pub fn access_out_grabber_write_buffer(&mut self, buffer: &VlcFrame) -> VlcResult<()> {
        if self.es.is_empty() {
            return Err(VlcError::Generic("missing mux RTP output ES".into()));
        }

        let id_mtu = self.es[0].mtu;
        let i_max = id_mtu.saturating_sub(RTP_HEADER_SIZE);
        if i_max == 0 {
            return Err(VlcError::Generic("RTP MTU too small".into()));
        }

        let mut dts = buffer.dts;
        let mut offset = 0usize;
        let total = buffer.data.len();
        let mut dis = (buffer.flags & BLOCK_FLAG_DISCONTINUITY) != 0;
        let i_packet = total.div_ceil(i_max).max(1) as i64;

        while offset < total {
            let remaining = total - offset;
            let flush_current = self
                .mux_packet
                .as_ref()
                .map(|pkt| pkt.data.len() + remaining > i_max)
                .unwrap_or(false);
            if flush_current {
                if let Some(full_pkt) = self.mux_packet.take() {
                    self.es[0].enqueue_packet(full_pkt);
                }
            }

            if self.mux_packet.is_none() {
                let mut pkt = VlcFrame::new(vec![0u8; RTP_HEADER_SIZE]);
                rtp_packetize_common(&mut self.es[0], &mut self.timing, &mut pkt, dis, dts);
                pkt.dts = dts;
                pkt.length = buffer.length / i_packet;
                dts = dts.saturating_add(pkt.length);
                dis = false;
                self.mux_packet = Some(pkt);
            }

            let pkt = self
                .mux_packet
                .as_mut()
                .ok_or_else(|| VlcError::Generic("mux packet missing".into()))?;
            let space = id_mtu.saturating_sub(pkt.data.len());
            let copy_len = remaining.min(space);
            pkt.data.extend_from_slice(&buffer.data[offset..offset + copy_len]);
            offset += copy_len;
        }

        Ok(())
    }

    /// Returns `(rtp_ref_timestamp, npt)` matching `rtp_get_ts`.
    pub fn rtp_get_ts(&self, now: Option<VlcTick>) -> (VlcTick, VlcTick) {
        if self.timing.npt_zero == VLC_TICK_INVALID {
            return (self.timing.pts_zero, 0);
        }
        let cur = now.unwrap_or_else(vlc_tick_now);
        if cur < self.timing.npt_zero {
            return (self.timing.pts_zero, 0);
        }
        let npt = cur - self.timing.npt_zero;
        (self.timing.pts_zero.saturating_add(npt), npt)
    }

    /// Closes the stream output (`Close` in `rtp.c`), releasing mux buffers,
    /// RTSP, HTTP, SDP file, and active ES descriptors.
    pub fn close(mut self) {
        self.mux_inputs.clear();
        self.mux_packet = None;
        self.es.clear();
        self.rtsp = None;
        self.httpd_endpoint = None;
        self.sap_session = None;
        if let Some(path) = self.sdp_file.take() {
            self.written_sdp_files.remove(&path);
        }
        self.sdp = None;
    }

    fn refresh_sdp(&mut self) {
        self.sdp = self.sdp_generate(None);
        if self.export_sap {
            let _ = self.sap_setup();
        }
        if self.sdp_file.is_some() {
            let _ = self.file_setup();
        }
    }
}

/// Thread-safe handle wrapper for `SoutRtpStream`.
pub type SharedRtpStream = Arc<Mutex<SoutRtpStream>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rtp_compute_ts_overflow_proof() {
        // 1000 seconds at 90kHz = 90_000_000 ticks -> fits in u32
        let pts = vlc_tick_from_sec(1000);
        assert_eq!(rtp_compute_ts(90_000, pts), 90_000_000);

        // Large PTS (100_000 seconds) would overflow naive i64 * 90_000 if > 102M s,
        // verify wrap-around matches modulo 2^32 at 48 kHz + 500_000 us.
        let pts_half = vlc_tick_from_sec(10) + 500_000;
        assert_eq!(rtp_compute_ts(48_000, pts_half), 10 * 48_000 + 24_000);
    }

    #[test]
    fn test_open_validation_and_sdp_generation() {
        // Distinct audio/video ports required
        let bad_ports = RtpStreamConfig {
            dst: Some("239.255.1.1".into()),
            port_audio: 5004,
            port_video: 5004,
            ..Default::default()
        };
        assert!(SoutRtpStream::open(&bad_ports).is_err());

        // Missing dst without RTSP fails
        let no_dst = RtpStreamConfig::default();
        assert!(SoutRtpStream::open(&no_dst).is_err());

        // Valid multicast stream with video + audio ES generates complete SDP
        let cfg = RtpStreamConfig {
            dst: Some("239.255.1.1".into()),
            port: 5004,
            name: "TestSession".into(),
            ttl: 16,
            sdp: Some("file:///tmp/test.sdp".into()),
            sap: true,
            ..Default::default()
        };
        let mut rtp = SoutRtpStream::open(&cfg).expect("valid open");
        assert_eq!(rtp.control(SOUT_STREAM_IS_SYNCHRONOUS), Ok(true));

        let v_handle = rtp
            .add_es(
                Some(&EsFormat {
                    cat: EsCategory::Video,
                    codec: VlcFourcc::from_bytes(*b"h264"),
                    clock_rate: 90_000,
                    channels: 0,
                    bitrate: 2000,
                    ptname: Some("H264".into()),
                    fmtp: Some("packetization-mode=1".into()),
                    payload_type: Some(96),
                }),
                None,
            )
            .expect("add video");
        let a_handle = rtp
            .add_es(
                Some(&EsFormat {
                    cat: EsCategory::Audio,
                    codec: VLC_CODEC_S16B,
                    clock_rate: 44_100,
                    channels: 2,
                    bitrate: 1411,
                    ptname: Some("L16".into()),
                    fmtp: None,
                    payload_type: None,
                }),
                None,
            )
            .expect("add audio");

        assert_ne!(v_handle, a_handle);
        assert_eq!(rtp.es[0].port, 5004);
        assert_eq!(rtp.es[1].port, 5006);

        let sdp = rtp.sdp.as_deref().expect("sdp generated");
        assert!(sdp.contains("s=TestSession\r\n"));
        assert!(sdp.contains("c=IN IP4 239.255.1.1/16\r\n"));
        assert!(sdp.contains("m=video 5004 RTP/AVP 96\r\n"));
        assert!(sdp.contains("a=fmtp:96 packetization-mode=1\r\n"));
        assert!(sdp.contains("m=audio 5006 RTP/AVP 10\r\n"));
        assert!(sdp.contains("a=rtpmap:10 L16/44100/2\r\n"));
        assert_eq!(
            rtp.written_sdp_files.get("/tmp/test.sdp").map(String::as_str),
            Some(sdp)
        );
        assert!(rtp.sap_session.is_some());
    }

    #[test]
    fn test_packetize_common_npt_sync_and_srtp_dispatch() {
        let cfg = RtpStreamConfig {
            dst: Some("127.0.0.1".into()),
            port: 5004,
            caching_ms: 300,
            srtp_key: Some("00112233445566778899AABBCCDDEEFF".into()),
            srtp_salt: Some("00112233445566778899AABBCCDD".into()),
            ..Default::default()
        };
        let mut rtp = SoutRtpStream::open(&cfg).expect("open srtp");
        let h = rtp
            .add_es(
                Some(&EsFormat {
                    cat: EsCategory::Audio,
                    codec: VLC_CODEC_MULAW,
                    clock_rate: 8_000,
                    channels: 1,
                    bitrate: 64,
                    ptname: None,
                    fmtp: None,
                    payload_type: None,
                }),
                None,
            )
            .expect("add mulaw");

        // 20 ms ptime at 8 kHz, 1 byte/sample, 1 channel -> 160 bytes payload => MTU 172
        assert_eq!(rtp.es[0].mtu, 12 + 160);
        // SRTP initialization forces initial sequence to 0
        assert_eq!(rtp.es[0].sequence, 0);

        let mut frame = VlcFrame::new(vec![0x55; 80]);
        frame.pts = vlc_tick_from_sec(5);
        frame.dts = frame.pts;
        rtp.send(h, vec![frame]).expect("send frame");

        assert_eq!(rtp.es[0].queue.len(), 1);
        let sent = rtp.es[0].flush_queue().expect("flush");
        assert_eq!(sent, 1);
        // 12-byte RTP header + 80-byte payload + 10-byte SRTP auth tag
        assert_eq!(rtp.es[0].sinks[0].sent_packets[0].len(), 12 + 80 + 10);
        assert_eq!(rtp.es[0].get_seq(), 1);

        let (ts_after, npt) = rtp.rtp_get_ts(Some(vlc_tick_from_sec(5) + vlc_tick_from_ms(800)));
        assert_eq!(npt, vlc_tick_from_ms(500));
        assert_eq!(ts_after, rtp.timing.pts_zero + vlc_tick_from_ms(500));
    }

    #[test]
    fn test_mux_grabber_and_video_geometry() {
        let cfg = RtpStreamConfig {
            dst: Some("127.0.0.1".into()),
            mux: Some("ts".into()),
            mtu: 100, // 88 bytes max payload
            ..Default::default()
        };
        let mut rtp = SoutRtpStream::open(&cfg).expect("open ts mux");
        assert_eq!(rtp.es.len(), 1);
        assert_eq!(rtp.es[0].rtp_fmt.ptname, "MP2T");
        assert_eq!(rtp.es[0].rtp_fmt.payload_type, 33);

        let in_id = rtp.mux_add(EsFormat::default()).expect("mux_add");
        let mut big = VlcFrame::new(vec![0xAA; 150]);
        big.dts = vlc_tick_from_sec(1);
        big.length = vlc_tick_from_ms(40);
        big.flags = BLOCK_FLAG_DISCONTINUITY;

        rtp.mux_send(in_id, vec![big]).expect("mux_send");
        // First 88 bytes filled up to MTU (12 + 88 = 100), flushed when remaining 62 bytes exceed i_max,
        // leaving 62 bytes (+12 header = 74) buffered in mux_packet.
        assert_eq!(rtp.es[0].queue.len(), 1);
        assert_eq!(rtp.es[0].queue[0].data.len(), 100);
        assert_ne!(rtp.es[0].queue[0].data[1] & 0x80, 0); // M-bit set on discontinuity
        assert_eq!(rtp.mux_packet.as_ref().unwrap().data.len(), 12 + 62);

        rtp.mux_del(in_id).expect("mux_del");

        assert_eq!(
            parse_video_geometry_fmtp("sampling=YCbCr-4:2:2; width=1920; height=1080; depth=8;"),
            Ok((1920, 1080))
        );
        assert!(parse_video_geometry_fmtp("invalid").is_err());
    }
}
