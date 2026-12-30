//! Pure-Rust port of `videolan/vlc` `modules/stream_out/udp.c`
//! ("UDP stream output module").
//!
//! Upstream provenance:
//! - File: `modules/stream_out/udp.c`
//! - Copyright (C) 2003-2011 VLC authors and VideoLAN
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`).

use std::collections::HashMap;
use std::fmt::{self, Write as _};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Configuration prefix used by the `udp` stream output module (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-udp-";

/// Default UDP destination port (`DEFAULT_PORT` in `udp.c`).
pub const DEFAULT_PORT: u16 = 1234;

/// Maximum number of `iovec` entries gathered into a single `sendmsg` datagram.
pub const MAX_IOVEC: usize = 16;

/// Default MTU inherited when no explicit `"mtu"` variable is provided.
pub const DEFAULT_MTU: usize = 1500;

/// Seconds between the NTP epoch (1900-01-01) and the Unix epoch (1970-01-01).
pub const NTP_UNIX_EPOCH_OFFSET: u64 = 2_208_988_800;

/// Module descriptor metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "UDP";
pub const MODULE_DESCRIPTION: &str = "UDP stream output";
pub const MODULE_CAPABILITY: &str = "sout output";
pub const MODULE_SCORE: i32 = 40;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_STREAM";
pub const MODULE_SHORTCUTS: &[&str] = &["standard", "std", "udp"];

/// Chain option names parsed by `config_ChainParse` (`chain_options` in `udp.c`).
pub const CHAIN_OPTIONS: &[&str] = &["avformat", "dst", "sap", "name", "description"];

pub const AVF_TEXT: &str = "Use libavformat";
pub const AVF_LONGTEXT: &str = "Use libavformat instead of dvbpsi to mux MPEG TS.";
pub const DEST_TEXT: &str = "Destination";
pub const DEST_LONGTEXT: &str = "Destination address and port (colon-separated) for the stream.";
pub const SAP_TEXT: &str = "SAP announcement";
pub const SAP_LONGTEXT: &str = "Announce this stream as a session with SAP.";
pub const NAME_TEXT: &str = "SAP name";
pub const NAME_LONGTEXT: &str = "Name of the stream that will be announced with SAP.";
pub const DESC_TEXT: &str = "SAP description";
pub const DESC_LONGTEXT: &str = "Short description of the stream that will be announced with SAP.";

/// Static module option declaration type.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum UdpOptionType {
    Bool(bool),
    String(&'static str),
}

/// Static descriptor for a single module option registered by `udp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UdpModuleOption {
    pub name: &'static str,
    pub kind: UdpOptionType,
    pub short_text: &'static str,
    pub long_text: &'static str,
}

/// Registered configuration options from `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_OPTIONS: &[UdpModuleOption] = &[
    UdpModuleOption {
        name: "sout-udp-avformat",
        kind: UdpOptionType::Bool(false),
        short_text: AVF_TEXT,
        long_text: AVF_LONGTEXT,
    },
    UdpModuleOption {
        name: "sout-udp-dst",
        kind: UdpOptionType::String(""),
        short_text: DEST_TEXT,
        long_text: DEST_LONGTEXT,
    },
    UdpModuleOption {
        name: "sout-udp-sap",
        kind: UdpOptionType::Bool(false),
        short_text: SAP_TEXT,
        long_text: SAP_LONGTEXT,
    },
    UdpModuleOption {
        name: "sout-udp-name",
        kind: UdpOptionType::String(""),
        short_text: NAME_TEXT,
        long_text: NAME_LONGTEXT,
    },
    UdpModuleOption {
        name: "sout-udp-description",
        kind: UdpOptionType::String(""),
        short_text: DESC_TEXT,
        long_text: DESC_LONGTEXT,
    },
];

/// Log severity level corresponding to `msg_Dbg`, `msg_Info`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum UdpLogLevel {
    Debug,
    Info,
    Error,
}

/// Structured diagnostic entry emitted by the UDP stream output module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UdpLogEntry {
    pub level: UdpLogLevel,
    pub message: String,
}

impl UdpLogEntry {
    fn new(level: UdpLogLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
        }
    }
}

/// Key/value entry mirroring VLC's `config_chain_t` linked list node.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: Option<String>,
}

impl ConfigChainEntry {
    pub fn new(name: impl Into<String>, value: Option<&str>) -> Self {
        Self {
            name: name.into(),
            value: value.map(ToOwned::to_owned),
        }
    }
}

/// Elementary stream descriptor passed to `Add` (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub extra: VlcMeta,
    pub pcr_offset: VlcTick,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            bitrate: 0,
            language: None,
            extra: VlcMeta::new(),
            pcr_offset: VLC_TICK_INVALID,
        }
    }
}

/// Parsed destination host and port extracted from `sout-udp-dst`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UdpDestination {
    /// Host string without surrounding IPv6 brackets (e.g. `"::1"` or `"239.0.0.1"`).
    pub host: String,
    /// Original host token as parsed from `dst` (e.g. `"[::1]"` or `"239.0.0.1"`).
    pub raw_host: String,
    /// Destination UDP port (`DEFAULT_PORT` when omitted).
    pub port: u16,
    /// `true` when bracketed IPv6 syntax (`[...]`) was used.
    pub bracketed_ipv6: bool,
}

/// Parses a `dst` specification (`host`, `host:port`, `[ipv6]`, `[ipv6]:port`)
/// following the exact rules of `Open()` in `modules/stream_out/udp.c`.
pub fn parse_destination(dst: &str) -> VlcResult<UdpDestination> {
    let trimmed = dst.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(
            "missing required destination".to_string(),
        ));
    }

    if let Some(rest) = trimmed.strip_prefix('[') {
        let close_idx = rest.find(']').ok_or_else(|| {
            VlcError::InvalidArg(format!("unclosed IPv6 bracket in destination: {dst}"))
        })?;
        let inner_host = &rest[..close_idx];
        if inner_host.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "empty IPv6 host in destination: {dst}"
            )));
        }
        let after_bracket = &rest[close_idx + 1..];
        let port = if after_bracket.is_empty() {
            DEFAULT_PORT
        } else if let Some(port_str) = after_bracket.strip_prefix(':') {
            parse_port(port_str, dst)?
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing characters in IPv6 destination: {dst}"
            )));
        };

        return Ok(UdpDestination {
            host: inner_host.to_string(),
            raw_host: format!("[{inner_host}]"),
            port,
            bracketed_ipv6: true,
        });
    }

    match trimmed.find(':') {
        Some(colon_idx) => {
            let host = &trimmed[..colon_idx];
            if host.is_empty() {
                return Err(VlcError::InvalidArg(format!(
                    "empty host in destination: {dst}"
                )));
            }
            let port_str = &trimmed[colon_idx + 1..];
            let port = parse_port(port_str, dst)?;
            Ok(UdpDestination {
                host: host.to_string(),
                raw_host: host.to_string(),
                port,
                bracketed_ipv6: false,
            })
        }
        None => Ok(UdpDestination {
            host: trimmed.to_string(),
            raw_host: trimmed.to_string(),
            port: DEFAULT_PORT,
            bracketed_ipv6: false,
        }),
    }
}

fn parse_port(port_str: &str, full_dst: &str) -> VlcResult<u16> {
    if port_str.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "missing port after ':' in destination: {full_dst}"
        )));
    }
    port_str.parse::<u16>().map_err(|_| {
        VlcError::InvalidArg(format!(
            "invalid UDP port '{port_str}' in destination: {full_dst}"
        ))
    })
}

/// Applies `CHAIN_OPTIONS` from `chain` into `vars` using `SOUT_CFG_PREFIX`,
/// mirroring `config_ChainParse(stream, SOUT_CFG_PREFIX, chain_options, p_cfg)`.
pub fn parse_chain_options(chain: &[ConfigChainEntry], vars: &mut HashMap<String, VlcValue>) {
    for entry in chain {
        if !CHAIN_OPTIONS.contains(&entry.name.as_str()) {
            continue;
        }
        let key = format!("{SOUT_CFG_PREFIX}{}", entry.name);
        match entry.name.as_str() {
            "avformat" | "sap" => {
                let b = match entry.value.as_deref() {
                    None => true,
                    Some(v) => matches!(
                        v.trim().to_ascii_lowercase().as_str(),
                        "1" | "true" | "yes" | "on"
                    ),
                };
                vars.insert(key, VlcValue::Bool(b));
            }
            "dst" | "name" | "description" => {
                if let Some(v) = &entry.value {
                    vars.insert(key, VlcValue::String(v.clone()));
                }
            }
            _ => {}
        }
    }
}

fn get_non_empty_string<'a>(vars: &'a HashMap<String, VlcValue>, key: &str) -> Option<&'a str> {
    match vars.get(key) {
        Some(VlcValue::String(s)) if !s.is_empty() => Some(s.as_str()),
        _ => None,
    }
}

fn get_bool(vars: &HashMap<String, VlcValue>, key: &str) -> bool {
    match vars.get(key) {
        Some(VlcValue::Bool(b)) => *b,
        Some(VlcValue::Int(i)) => *i != 0,
        _ => false,
    }
}

fn get_mtu(vars: &HashMap<String, VlcValue>) -> usize {
    match vars.get("mtu") {
        Some(VlcValue::Int(v)) if *v > 0 => *v as usize,
        _ => DEFAULT_MTU,
    }
}

/// Abstract UDP datagram transport corresponding to the socket `fd` in `udp.c`.
pub trait UdpTransport {
    /// Sends a single datagram gathered from `slices` (`sendmsg`).
    fn send_datagram(&mut self, slices: &[&[u8]]) -> VlcResult<usize>;
    /// Local bound socket address (`getsockname`).
    fn local_addr(&self) -> VlcResult<SocketAddr>;
    /// Connected peer socket address (`getpeername`).
    fn peer_addr(&self) -> VlcResult<SocketAddr>;
    /// Closes the transport (`net_Close`).
    fn close(&mut self) {}
}

/// Production `UdpTransport` backed by a connected `std::net::UdpSocket`.
#[derive(Debug)]
pub struct StdUdpTransport {
    socket: Option<UdpSocket>,
    peer: SocketAddr,
}

impl StdUdpTransport {
    /// Resolves `dest` and creates a connected UDP socket (`net_ConnectDgram`).
    pub fn connect(dest: &UdpDestination) -> VlcResult<Self> {
        let mut addrs = (dest.host.as_str(), dest.port)
            .to_socket_addrs()
            .map_err(|e| VlcError::Io(format!("cannot reach destination: {e}")))?;
        let peer = addrs.next().ok_or_else(|| {
            VlcError::Io(format!(
                "cannot reach destination: no addresses resolved for {}:{}",
                dest.host, dest.port
            ))
        })?;
        let bind_addr: SocketAddr = match peer {
            SocketAddr::V4(_) => "0.0.0.0:0".parse().expect("valid IPv4 unspecified"),
            SocketAddr::V6(_) => "[::]:0".parse().expect("valid IPv6 unspecified"),
        };
        let socket = UdpSocket::bind(bind_addr)
            .map_err(|e| VlcError::Io(format!("cannot bind UDP socket: {e}")))?;
        socket
            .connect(peer)
            .map_err(|e| VlcError::Io(format!("cannot reach destination: {e}")))?;
        Ok(Self {
            socket: Some(socket),
            peer,
        })
    }

    /// Wraps an already connected `UdpSocket`.
    pub fn from_connected_socket(socket: UdpSocket) -> VlcResult<Self> {
        let peer = socket
            .peer_addr()
            .map_err(|e| VlcError::Io(format!("getpeername failed: {e}")))?;
        Ok(Self {
            socket: Some(socket),
            peer,
        })
    }
}

impl UdpTransport for StdUdpTransport {
    fn send_datagram(&mut self, slices: &[&[u8]]) -> VlcResult<usize> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("UDP socket is closed".to_string()))?;

        if slices.is_empty() {
            return Ok(0);
        }
        if slices.len() == 1 {
            return socket
                .send(slices[0])
                .map_err(|e| VlcError::Io(format!("{e}")));
        }
        let total_len: usize = slices.iter().map(|s| s.len()).sum();
        let mut combined = Vec::with_capacity(total_len);
        for s in slices {
            combined.extend_from_slice(s);
        }
        socket
            .send(&combined)
            .map_err(|e| VlcError::Io(format!("{e}")))
    }

    fn local_addr(&self) -> VlcResult<SocketAddr> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("UDP socket is closed".to_string()))?;
        socket
            .local_addr()
            .map_err(|e| VlcError::Io(format!("{e}")))
    }

    fn peer_addr(&self) -> VlcResult<SocketAddr> {
        let socket = self
            .socket
            .as_ref()
            .ok_or_else(|| VlcError::Io("UDP socket is closed".to_string()))?;
        socket
            .peer_addr()
            .map_err(|_| VlcError::Io("peer address unavailable".to_string()))
            .or(Ok(self.peer))
    }

    fn close(&mut self) {
        self.socket = None;
    }
}

/// Deterministic in-memory `UdpTransport` useful for tests and dry-run pipelines.
#[derive(Debug, Clone)]
pub struct MemoryUdpTransport {
    pub local: SocketAddr,
    pub peer: SocketAddr,
    pub sent_datagrams: Vec<Vec<u8>>,
    pub fail_next_send: Option<String>,
    pub fail_addrs: bool,
    pub closed: bool,
}

impl MemoryUdpTransport {
    pub fn new(local: SocketAddr, peer: SocketAddr) -> Self {
        Self {
            local,
            peer,
            sent_datagrams: Vec::new(),
            fail_next_send: None,
            fail_addrs: false,
            closed: false,
        }
    }
}

impl UdpTransport for MemoryUdpTransport {
    fn send_datagram(&mut self, slices: &[&[u8]]) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::Io("socket closed".to_string()));
        }
        if let Some(err) = self.fail_next_send.take() {
            return Err(VlcError::Io(err));
        }
        let total: usize = slices.iter().map(|s| s.len()).sum();
        let mut datagram = Vec::with_capacity(total);
        for slice in slices {
            datagram.extend_from_slice(slice);
        }
        self.sent_datagrams.push(datagram);
        Ok(total)
    }

    fn local_addr(&self) -> VlcResult<SocketAddr> {
        if self.fail_addrs {
            return Err(VlcError::Io("getsockname failed".to_string()));
        }
        Ok(self.local)
    }

    fn peer_addr(&self) -> VlcResult<SocketAddr> {
        if self.fail_addrs {
            return Err(VlcError::Io("getpeername failed".to_string()));
        }
        Ok(self.peer)
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Registered SAP/SDP announcement handle (`session_descriptor_t *`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SessionDescriptor {
    pub sdp: String,
    pub destination_host: String,
    pub destination_port: u16,
    pub registered: bool,
}

/// Access output sink (`sout_access_out_t`) holding the UDP socket and MTU.
#[derive(Debug)]
pub struct UdpAccessOut<T: UdpTransport> {
    pub psz_access: String,
    pub transport: T,
    pub mtu: usize,
    pub logs: Vec<UdpLogEntry>,
}

impl<T: UdpTransport> UdpAccessOut<T> {
    pub fn new(transport: T, mtu: usize) -> Self {
        Self {
            psz_access: "udp".to_string(),
            transport,
            mtu,
            logs: Vec::new(),
        }
    }

    /// Gathers up to `MAX_IOVEC` (16) blocks per datagram without exceeding `mtu`
    /// (unless the first block alone exceeds `mtu`), mirroring `AccessOutWrite()`
    /// in `modules/stream_out/udp.c`.
    ///
    /// Returns the total byte count across all successfully sent datagrams.
    pub fn write(&mut self, blocks: &[VlcFrame]) -> usize {
        let mut total = 0usize;
        let mut idx = 0usize;

        while idx < blocks.len() {
            let mut slices: Vec<&[u8]> = Vec::with_capacity(MAX_IOVEC);
            let mut tosend = 0usize;

            while idx < blocks.len() {
                if slices.len() >= MAX_IOVEC {
                    break;
                }
                let buf = blocks[idx].data.as_slice();
                if buf.len().saturating_add(tosend) > self.mtu && !slices.is_empty() {
                    break;
                }
                slices.push(buf);
                tosend = tosend.saturating_add(buf.len());
                idx += 1;
            }

            match self.transport.send_datagram(&slices) {
                Ok(sent) => total = total.saturating_add(sent),
                Err(err) => {
                    self.logs.push(UdpLogEntry::new(
                        UdpLogLevel::Error,
                        format!("send error: {err}"),
                    ));
                }
            }
        }

        total
    }
}

/// Abstract muxer interface (`sout_mux_t`) used by `sout_stream_udp`.
pub trait SoutMux<T: UdpTransport> {
    /// Returns the muxer module name (`"ts"`, `"avformat"`, etc.).
    fn name(&self) -> &str;
    /// Adds an elementary stream (`sout_MuxAddStream`).
    fn add_stream(&mut self, fmt: &EsFormat) -> VlcResult<usize>;
    /// Deletes an elementary stream (`sout_MuxDeleteStream`).
    fn delete_stream(&mut self, id: usize);
    /// Muxes frames and writes packetized blocks via `access` (`sout_MuxSendBuffer`).
    fn send_buffer(
        &mut self,
        id: usize,
        blocks: Vec<VlcFrame>,
        access: &mut UdpAccessOut<T>,
    ) -> VlcResult<usize>;
    /// Flushes any buffered data for stream `id` (`sout_MuxFlush`).
    fn flush(&mut self, id: usize, access: &mut UdpAccessOut<T>);
    /// Destroys the muxer (`sout_MuxDelete`).
    fn delete(&mut self) {}
}

/// Built-in default muxer adapter forwarding elementary stream payloads directly
/// to `UdpAccessOut` when no external MPEG-TS/avformat muxer is plugged in.
#[derive(Debug, Default)]
pub struct DefaultUdpMux {
    pub mux_name: String,
    pub next_id: usize,
    pub streams: HashMap<usize, EsFormat>,
    pub pending: HashMap<usize, Vec<VlcFrame>>,
}

impl DefaultUdpMux {
    pub fn new(mux_name: impl Into<String>) -> Self {
        Self {
            mux_name: mux_name.into(),
            next_id: 1,
            streams: HashMap::new(),
            pending: HashMap::new(),
        }
    }

    /// Returns the muxer module name (`"ts"`, `"avformat"`, etc.).
    pub fn name(&self) -> &str {
        &self.mux_name
    }
}

impl<T: UdpTransport> SoutMux<T> for DefaultUdpMux {
    fn name(&self) -> &str {
        DefaultUdpMux::name(self)
    }

    fn add_stream(&mut self, fmt: &EsFormat) -> VlcResult<usize> {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.streams.insert(id, fmt.clone());
        Ok(id)
    }

    fn delete_stream(&mut self, id: usize) {
        self.streams.remove(&id);
        self.pending.remove(&id);
    }

    fn send_buffer(
        &mut self,
        id: usize,
        blocks: Vec<VlcFrame>,
        access: &mut UdpAccessOut<T>,
    ) -> VlcResult<usize> {
        if !self.streams.contains_key(&id) {
            return Err(VlcError::NotFound(format!("unknown mux stream id {id}")));
        }
        Ok(access.write(&blocks))
    }

    fn flush(&mut self, id: usize, access: &mut UdpAccessOut<T>) {
        if let Some(frames) = self.pending.remove(&id) {
            if !frames.is_empty() {
                let _ = access.write(&frames);
            }
        }
    }

    fn delete(&mut self) {
        self.streams.clear();
        self.pending.clear();
    }
}

/// Control queries handled by `Control()` in `modules/stream_out/udp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutStreamControl {
    IsSynchronous,
    Other(i32),
}

/// Control query responses from `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoutControlResponse {
    IsSynchronous(bool),
}

/// Formats an RFC 4566 SDP payload and registers a SAP `SessionDescriptor`
/// mirroring `CreateSDP()` in `modules/stream_out/udp.c`.
pub fn create_sdp<T: UdpTransport>(
    transport: &T,
    vars: &HashMap<String, VlcValue>,
    logs: &mut Vec<UdpLogEntry>,
) -> Option<SessionDescriptor> {
    let src = match transport.local_addr() {
        Ok(addr) => addr,
        Err(err) => {
            logs.push(UdpLogEntry::new(
                UdpLogLevel::Error,
                format!("cannot format SDP: {err}"),
            ));
            return None;
        }
    };
    let dst = match transport.peer_addr() {
        Ok(addr) => addr,
        Err(err) => {
            logs.push(UdpLogEntry::new(
                UdpLogLevel::Error,
                format!("cannot format SDP: {err}"),
            ));
            return None;
        }
    };

    let dhost = dst.ip().to_string();
    let dport = dst.port();
    let ip_ver = match dst.ip() {
        IpAddr::V4(_) => "IP4",
        IpAddr::V6(_) => "IP6",
    };
    let src_ver = match src.ip() {
        IpAddr::V4(_) => "IP4",
        IpAddr::V6(_) => "IP6",
    };

    let session_name = get_non_empty_string(vars, "sout-udp-name").unwrap_or("Unnamed");
    let session_desc = get_non_empty_string(vars, "sout-udp-description");

    let ntp_now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().saturating_add(NTP_UNIX_EPOCH_OFFSET))
        .unwrap_or(NTP_UNIX_EPOCH_OFFSET);

    let mut sdp = String::new();
    let _ = write!(
        sdp,
        "v=0\r\n\
         o=- {ntp_now} {ntp_now} IN {src_ver} {}\r\n\
         s={session_name}\r\n",
        src.ip()
    );
    if let Some(desc) = session_desc {
        let _ = write!(sdp, "i={desc}\r\n");
    }
    let _ = write!(
        sdp,
        "c=IN {ip_ver} {dhost}\r\n\
         t=0 0\r\n\
         a=tool:VLC\r\n\
         m=video {dport} udp mpeg\r\n"
    );

    logs.push(UdpLogEntry::new(
        UdpLogLevel::Debug,
        format!("Generated SDP:\n{sdp}"),
    ));

    Some(SessionDescriptor {
        sdp,
        destination_host: dhost,
        destination_port: dport,
        registered: true,
    })
}

/// Pure-Rust equivalent of `struct sout_stream_udp` and `sout_stream_t`
/// in `modules/stream_out/udp.c`.
pub struct SoutStreamUdp<T: UdpTransport, M: SoutMux<T> = DefaultUdpMux> {
    pub stream_name: String,
    pub access: UdpAccessOut<T>,
    pub mux: M,
    pub sap: Option<SessionDescriptor>,
    pub destination: UdpDestination,
    pub vars: HashMap<String, VlcValue>,
    pub logs: Vec<UdpLogEntry>,
    closed: bool,
}

impl<T: UdpTransport, M: SoutMux<T>> fmt::Debug for SoutStreamUdp<T, M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SoutStreamUdp")
            .field("stream_name", &self.stream_name)
            .field("destination", &self.destination)
            .field("mtu", &self.access.mtu)
            .field("mux", &self.mux.name())
            .field("sap", &self.sap)
            .field("closed", &self.closed)
            .finish()
    }
}

impl SoutStreamUdp<StdUdpTransport, DefaultUdpMux> {
    /// Opens a live UDP stream output connected via `std::net::UdpSocket`
    /// using the default muxer (`Open()` in `modules/stream_out/udp.c`).
    pub fn open(
        stream_name: &str,
        chain: &[ConfigChainEntry],
        initial_vars: HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        Self::open_with(
            stream_name,
            chain,
            initial_vars,
            StdUdpTransport::connect,
            |muxmod| Ok(DefaultUdpMux::new(muxmod)),
        )
    }
}

impl<T: UdpTransport, M: SoutMux<T>> SoutStreamUdp<T, M> {
    /// Opens a UDP stream output with custom transport and mux factories
    /// (`Open()` in `modules/stream_out/udp.c`).
    pub fn open_with<FT, FM>(
        stream_name: &str,
        chain: &[ConfigChainEntry],
        mut vars: HashMap<String, VlcValue>,
        connect_transport: FT,
        create_mux: FM,
    ) -> VlcResult<Self>
    where
        FT: FnOnce(&UdpDestination) -> VlcResult<T>,
        FM: FnOnce(&str) -> VlcResult<M>,
    {
        let mut logs = Vec::new();
        let mut muxmod = "ts";

        // --sout '#std{...}' option backward compatibility
        if stream_name == "std" || stream_name == "standard" {
            let access_entry = chain.iter().find(|c| c.name == "access");
            match access_entry.and_then(|c| c.value.as_deref()) {
                None => {
                    return Err(VlcError::Unsupported(
                        "standard stream output default access is file, not udp".to_string(),
                    ));
                }
                Some(val) if val != "udp" => {
                    return Err(VlcError::Unsupported(format!(
                        "standard stream output access '{val}' is not udp"
                    )));
                }
                Some(_) => {
                    logs.push(UdpLogEntry::new(
                        UdpLogLevel::Info,
                        "\"#standard{access=udp,mux=ts,...}\" is deprecated. \
                         Use \"#udp{...}\" instead.",
                    ));
                }
            }
        }

        // config_ChainParse(stream, SOUT_CFG_PREFIX, chain_options, stream->p_cfg)
        parse_chain_options(chain, &mut vars);

        let dst = get_non_empty_string(&vars, "sout-udp-dst")
            .ok_or_else(|| {
                logs.push(UdpLogEntry::new(
                    UdpLogLevel::Error,
                    "missing required destination",
                ));
                VlcError::InvalidArg("missing required destination".to_string())
            })?
            .to_string();

        let destination = parse_destination(&dst)?;

        let transport = match connect_transport(&destination) {
            Ok(t) => t,
            Err(err) => {
                logs.push(UdpLogEntry::new(
                    UdpLogLevel::Error,
                    format!("cannot reach destination: {err}"),
                ));
                return Err(err);
            }
        };

        if get_bool(&vars, "sout-udp-avformat") {
            vars.insert(
                "sout-avformat-mux".to_string(),
                VlcValue::String("mpegts".to_string()),
            );
            muxmod = "avformat";
        }

        let mtu = get_mtu(&vars);
        let mut access = UdpAccessOut::new(transport, mtu);

        let mux = match create_mux(muxmod) {
            Ok(m) => m,
            Err(err) => {
                access.transport.close();
                return Err(err);
            }
        };

        let sap = if get_bool(&vars, "sout-udp-sap") {
            create_sdp(&access.transport, &vars, &mut logs)
        } else {
            None
        };

        Ok(Self {
            stream_name: stream_name.to_string(),
            access,
            mux,
            sap,
            destination,
            vars,
            logs,
            closed: false,
        })
    }

    /// Registers a new elementary stream with the underlying muxer (`Add()`).
    pub fn add(&mut self, fmt: &EsFormat, _es_id: Option<&str>) -> VlcResult<usize> {
        self.mux.add_stream(fmt)
    }

    /// Removes an elementary stream from the underlying muxer (`Del()`).
    pub fn del(&mut self, id: usize) {
        self.mux.delete_stream(id);
    }

    /// Sends elementary stream blocks through the muxer and UDP access output (`Send()`).
    pub fn send(&mut self, id: usize, blocks: Vec<VlcFrame>) -> VlcResult<usize> {
        self.mux.send_buffer(id, blocks, &mut self.access)
    }

    /// Flushes buffered data for stream `id` (`Flush()`).
    pub fn flush(&mut self, id: usize) {
        self.mux.flush(id, &mut self.access);
    }

    /// Handles stream control queries (`Control()`).
    pub fn control(&self, query: SoutStreamControl) -> VlcResult<SoutControlResponse> {
        match query {
            SoutStreamControl::IsSynchronous => Ok(SoutControlResponse::IsSynchronous(true)),
            SoutStreamControl::Other(code) => Err(VlcError::Generic(format!(
                "unsupported sout stream control query {code}"
            ))),
        }
    }

    /// Returns `true` if `Close()` has already been executed.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Unregisters SAP announcement, deletes muxer, and closes the UDP transport (`Close()`).
    pub fn close(mut self) {
        self.close_inner();
    }

    fn close_inner(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(sap) = self.sap.as_mut() {
            sap.registered = false;
        }
        self.mux.delete();
        self.access.transport.close();
    }
}

impl<T: UdpTransport, M: SoutMux<T>> Drop for SoutStreamUdp<T, M> {
    fn drop(&mut self) {
        self.close_inner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};

    #[test]
    fn test_parse_destination_ipv4_ipv6_and_defaults() {
        let v4_default = parse_destination("239.0.0.1").expect("ipv4 default port");
        assert_eq!(v4_default.host, "239.0.0.1");
        assert_eq!(v4_default.port, DEFAULT_PORT);
        assert!(!v4_default.bracketed_ipv6);

        let v4_port = parse_destination("192.168.1.10:5004").expect("ipv4 explicit port");
        assert_eq!(v4_port.host, "192.168.1.10");
        assert_eq!(v4_port.port, 5004);

        let v6_default = parse_destination("[ff02::1]").expect("ipv6 default port");
        assert_eq!(v6_default.host, "ff02::1");
        assert_eq!(v6_default.raw_host, "[ff02::1]");
        assert_eq!(v6_default.port, DEFAULT_PORT);
        assert!(v6_default.bracketed_ipv6);

        let v6_port = parse_destination("[::1]:9000").expect("ipv6 explicit port");
        assert_eq!(v6_port.host, "::1");
        assert_eq!(v6_port.port, 9000);

        assert!(parse_destination("").is_err());
        assert!(parse_destination("[::1").is_err());
        assert!(parse_destination("127.0.0.1:abc").is_err());
    }

    #[test]
    fn test_access_out_gather_mtu_and_iovec_limits() {
        let local = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 40000));
        let peer = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1234));
        let mut access = UdpAccessOut::new(MemoryUdpTransport::new(local, peer), 100);

        // First two fit (60 + 40 = 100 <= mtu); third (10) splits into next datagram.
        // Fourth is oversized alone (150 > mtu) and is sent in its own datagram.
        let blocks = vec![
            VlcFrame::new(vec![1u8; 60]),
            VlcFrame::new(vec![2u8; 40]),
            VlcFrame::new(vec![3u8; 10]),
            VlcFrame::new(vec![4u8; 150]),
        ];
        let written = access.write(&blocks);
        assert_eq!(written, 260);
        assert_eq!(access.transport.sent_datagrams.len(), 3);
        assert_eq!(access.transport.sent_datagrams[0].len(), 100);
        assert_eq!(access.transport.sent_datagrams[1].len(), 10);
        assert_eq!(access.transport.sent_datagrams[2].len(), 150);

        // Verify MAX_IOVEC (16) cap per datagram even when total bytes < mtu.
        access.transport.sent_datagrams.clear();
        let small_blocks: Vec<VlcFrame> = (0..20).map(|i| VlcFrame::new(vec![i as u8; 2])).collect();
        let small_written = access.write(&small_blocks);
        assert_eq!(small_written, 40);
        assert_eq!(access.transport.sent_datagrams.len(), 2);
        assert_eq!(access.transport.sent_datagrams[0].len(), 32);
        assert_eq!(access.transport.sent_datagrams[1].len(), 8);
    }

    #[test]
    fn test_open_std_compat_avformat_and_control() {
        let local = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 41000, 0, 0));
        let peer = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 5004, 0, 0));

        // Missing access=udp on #std must fail with Unsupported.
        let res = SoutStreamUdp::open_with(
            "std",
            &[ConfigChainEntry::new("dst", Some("[::1]:5004"))],
            HashMap::new(),
            |_| Ok(MemoryUdpTransport::new(local, peer)),
            |m| Ok(DefaultUdpMux::new(m)),
        );
        assert!(matches!(res, Err(VlcError::Unsupported(_))));

        // #standard with access=udp, avformat, and sap succeeds and emits deprecation info.
        let chain = vec![
            ConfigChainEntry::new("access", Some("udp")),
            ConfigChainEntry::new("dst", Some("[::1]:5004")),
            ConfigChainEntry::new("avformat", None),
            ConfigChainEntry::new("sap", Some("true")),
            ConfigChainEntry::new("name", Some("TestStream")),
            ConfigChainEntry::new("description", Some("Loopback test")),
        ];
        let mut vars = HashMap::new();
        vars.insert("mtu".to_string(), VlcValue::Int(1316));

        let mut stream = SoutStreamUdp::open_with(
            "standard",
            &chain,
            vars,
            |_| Ok(MemoryUdpTransport::new(local, peer)),
            |m| Ok(DefaultUdpMux::new(m)),
        )
        .expect("open #standard{access=udp}");

        assert_eq!(stream.mux.name(), "avformat");
        assert_eq!(
            stream.vars.get("sout-avformat-mux"),
            Some(&VlcValue::String("mpegts".to_string()))
        );
        assert_eq!(stream.access.mtu, 1316);
        assert!(
            stream
                .logs
                .iter()
                .any(|l| l.level == UdpLogLevel::Info && l.message.contains("deprecated"))
        );

        let sap = stream.sap.as_ref().expect("SDP/SAP generated");
        assert!(sap.registered);
        assert!(sap.sdp.contains("s=TestStream\r\n"));
        assert!(sap.sdp.contains("i=Loopback test\r\n"));
        assert!(sap.sdp.contains("c=IN IP6 ::1\r\n"));
        assert!(sap.sdp.contains("m=video 5004 udp mpeg\r\n"));

        assert_eq!(
            stream.control(SoutStreamControl::IsSynchronous),
            Ok(SoutControlResponse::IsSynchronous(true))
        );
        assert!(stream.control(SoutStreamControl::Other(999)).is_err());

        let es_id = stream
            .add(&EsFormat::default(), Some("video/0"))
            .expect("add stream");
        let sent = stream
            .send(es_id, vec![VlcFrame::new(vec![0x47; 188])])
            .expect("send TS packet");
        assert_eq!(sent, 188);
        stream.flush(es_id);
        stream.del(es_id);
        stream.close();
    }
}
