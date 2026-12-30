//! Pure-Rust port of `videolan/vlc` `modules/access_output/http.c` (HTTP stream output).
//!
//! Upstream provenance:
//! - Source file: `modules/access_output/http.c` (~459 LOC)
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Rémi Denis-Courmont
//! - Metacube2 utility functions relicensed by the author from Cubemap to LGPL-2.1-or-later.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-http-";

/// Supported `sout-http-*` option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &["user", "pwd", "mime", "metacube"];

/// Module capability and shortcuts.
pub const MODULE_CAPABILITY: &str = "sout access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTNAME: &str = "HTTP";
pub const MODULE_DESCRIPTION: &str = "HTTP stream output";
pub const MODULE_SHORTCUTS: &[&str] = &["http", "https", "mmsh"];

/// Option descriptor text strings.
pub const USER_TEXT: &str = "Username";
pub const USER_LONGTEXT: &str = "Username that will be requested to access the stream.";
pub const PASS_TEXT: &str = "Password";
pub const PASS_LONGTEXT: &str = "Password that will be requested to access the stream.";
pub const MIME_TEXT: &str = "Mime";
pub const MIME_LONGTEXT: &str = "MIME returned by the server (autodetected if not specified).";
pub const METACUBE_TEXT: &str = "Metacube";
pub const METACUBE_LONGTEXT: &str =
    "Use the Metacube protocol. Needed for streaming to the Cubemap reflector.";

/// Forced MIME type when access scheme is `mmsh`.
pub const MMSH_MIME_TYPE: &str = "video/x-ms-asf-stream";

/// Initial header accumulation buffer capacity (bytes).
pub const INITIAL_HEADER_CAPACITY: usize = 1024;

/// VLC frame/block flags used by `http.c` (matching `include/vlc_frame.h`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Metacube2 sync magic (`METACUBE2_SYNC`).
pub const METACUBE2_SYNC: [u8; 8] = *b"cube!map";

/// Metacube2 block header flags.
pub const METACUBE_FLAGS_HEADER: u16 = 0x1;
pub const METACUBE_FLAGS_NOT_SUITABLE_FOR_STREAM_START: u16 = 0x2;

/// Metacube2 CRC16 parameters (Koopman polynomial `0x8FDB`, seed `0x1234`).
pub const METACUBE2_CRC_POLYNOMIAL: u16 = 0x8FDB;
pub const METACUBE2_CRC_START: u16 = 0x1234;

/// Wire size in bytes of `struct metacube2_block_header`.
pub const METACUBE2_HEADER_LEN: usize = 16;

/// Descriptor metadata mirroring the `vlc_module_begin()` block in `http.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortname: &'static str,
    pub shortcuts: &'static [&'static str],
    pub options: &'static [&'static str],
}

/// Returns the static module descriptor for `access_output/http`.
pub const fn module_descriptor() -> HttpModuleDescriptor {
    HttpModuleDescriptor {
        description: MODULE_DESCRIPTION,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        shortname: MODULE_SHORTNAME,
        shortcuts: MODULE_SHORTCUTS,
        options: SOUT_OPTIONS,
    }
}

/// Wire representation of `struct metacube2_block_header`.
///
/// All numeric fields are serialized in network (big-endian) byte order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Metacube2BlockHeader {
    pub sync: [u8; 8],
    pub size: u32,
    pub flags: u16,
    pub csum: u16,
}

impl Metacube2BlockHeader {
    /// Builds a new Metacube2 block header and computes its CRC16 checksum.
    pub fn new(size: u32, flags: u16) -> Self {
        let csum = metacube2_compute_crc(size, flags);
        Self {
            sync: METACUBE2_SYNC,
            size,
            flags,
            csum,
        }
    }

    /// Serializes the header to its 16-byte network-byte-order wire representation.
    pub fn to_bytes(self) -> [u8; METACUBE2_HEADER_LEN] {
        let mut out = [0u8; METACUBE2_HEADER_LEN];
        out[0..8].copy_from_slice(&self.sync);
        out[8..12].copy_from_slice(&self.size.to_be_bytes());
        out[12..14].copy_from_slice(&self.flags.to_be_bytes());
        out[14..16].copy_from_slice(&self.csum.to_be_bytes());
        out
    }

    /// Parses and validates a 16-byte Metacube2 header.
    pub fn from_bytes(bytes: &[u8; METACUBE2_HEADER_LEN]) -> VlcResult<Self> {
        let mut sync = [0u8; 8];
        sync.copy_from_slice(&bytes[0..8]);
        if sync != METACUBE2_SYNC {
            return Err(VlcError::InvalidArg("invalid Metacube2 sync magic".into()));
        }
        let size = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let flags = u16::from_be_bytes([bytes[12], bytes[13]]);
        let csum = u16::from_be_bytes([bytes[14], bytes[15]]);
        let hdr = Self {
            sync,
            size,
            flags,
            csum,
        };
        if !hdr.verify_crc() {
            return Err(VlcError::InvalidArg("invalid Metacube2 CRC16 checksum".into()));
        }
        Ok(hdr)
    }

    /// Checks whether `self.csum` matches the computed CRC16 for `(self.size, self.flags)`.
    pub fn verify_crc(&self) -> bool {
        metacube2_compute_crc(self.size, self.flags) == self.csum
    }
}

/// Computes the Metacube2 CRC16 checksum over network-order `(size, flags)`.
///
/// Mirrors `metacube2_compute_crc` in `modules/access_output/http.c`.
pub fn metacube2_compute_crc(size: u32, flags: u16) -> u16 {
    let size_be = size.to_be_bytes();
    let flags_be = flags.to_be_bytes();
    let data = [
        size_be[0],
        size_be[1],
        size_be[2],
        size_be[3],
        flags_be[0],
        flags_be[1],
    ];

    let mut crc: u16 = METACUBE2_CRC_START;

    for &c in &data {
        for j in 0..8 {
            let bit = crc & 0x8000;
            crc = (crc << 1) | u16::from((c >> (7 - j)) & 0x01);
            if bit != 0 {
                crc ^= METACUBE2_CRC_POLYNOMIAL;
            }
        }
    }

    // Finalize with 16 zero bits.
    for _ in 0..16 {
        let bit = crc & 0x8000;
        crc <<= 1;
        if bit != 0 {
            crc ^= METACUBE2_CRC_POLYNOMIAL;
        }
    }

    crc
}

/// HTTP header key/value pair (`httpd_header`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpdHeader {
    pub name: String,
    pub value: String,
}

impl HttpdHeader {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Abstraction over a VLC `httpd_stream_t`.
pub trait HttpdStream {
    fn set_http_headers(&mut self, headers: &[HttpdHeader]) -> VlcResult<()>;
    fn set_stream_header(&mut self, header: &[u8]);
    fn send_frame(&mut self, frame: &VlcFrame) -> VlcResult<()>;
}

/// Abstraction over a VLC `httpd_host_t`.
pub trait HttpdHost {
    type Stream: HttpdStream;

    fn new_stream(
        &mut self,
        path: &str,
        mime: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<Self::Stream>;
}

/// Factory creating HTTP or HTTPS `httpd_host_t` instances (`vlc_http_HostNew` / `vlc_https_HostNew`).
pub trait HttpdHostFactory {
    type Host: HttpdHost;

    fn new_http_host(&mut self, vars: &HashMap<String, VlcValue>) -> VlcResult<Self::Host>;
    fn new_https_host(&mut self, vars: &HashMap<String, VlcValue>) -> VlcResult<Self::Host>;
}

/// In-memory `HttpdStream` implementation recording headers and sent frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InMemoryHttpdStream {
    pub path: String,
    pub mime: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub http_headers: Vec<HttpdHeader>,
    pub stream_header: Vec<u8>,
    pub sent_frames: Vec<VlcFrame>,
}

impl HttpdStream for InMemoryHttpdStream {
    fn set_http_headers(&mut self, headers: &[HttpdHeader]) -> VlcResult<()> {
        self.http_headers = headers.to_vec();
        Ok(())
    }

    fn set_stream_header(&mut self, header: &[u8]) {
        self.stream_header = header.to_vec();
    }

    fn send_frame(&mut self, frame: &VlcFrame) -> VlcResult<()> {
        self.sent_frames.push(frame.clone());
        Ok(())
    }
}

/// In-memory `HttpdHost` implementation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryHttpdHost {
    pub is_tls: bool,
    pub host_var: Option<String>,
    pub port_var: Option<i64>,
}

impl HttpdHost for InMemoryHttpdHost {
    type Stream = InMemoryHttpdStream;

    fn new_stream(
        &mut self,
        path: &str,
        mime: Option<&str>,
        user: Option<&str>,
        password: Option<&str>,
    ) -> VlcResult<Self::Stream> {
        Ok(InMemoryHttpdStream {
            path: path.to_string(),
            mime: mime.map(ToString::to_string),
            user: user.map(ToString::to_string),
            password: password.map(ToString::to_string),
            ..Default::default()
        })
    }
}

/// In-memory `HttpdHostFactory` implementation.
#[derive(Debug, Clone, Copy, Default)]
pub struct InMemoryHttpdFactory;

impl HttpdHostFactory for InMemoryHttpdFactory {
    type Host = InMemoryHttpdHost;

    fn new_http_host(&mut self, vars: &HashMap<String, VlcValue>) -> VlcResult<Self::Host> {
        let host_var = match vars.get("http-host") {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        };
        let port_var = match vars.get("http-port") {
            Some(VlcValue::Int(p)) => Some(*p),
            _ => None,
        };
        Ok(InMemoryHttpdHost {
            is_tls: false,
            host_var,
            port_var,
        })
    }

    fn new_https_host(&mut self, vars: &HashMap<String, VlcValue>) -> VlcResult<Self::Host> {
        let host_var = match vars.get("http-host") {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        };
        let port_var = match vars.get("https-port") {
            Some(VlcValue::Int(p)) => Some(*p),
            _ => None,
        };
        Ok(InMemoryHttpdHost {
            is_tls: true,
            host_var,
            port_var,
        })
    }
}

/// Options parsed for `sout-http-*`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpAccessOutConfig {
    pub user: String,
    pub pwd: String,
    pub mime: String,
    pub metacube: bool,
}

impl HttpAccessOutConfig {
    /// Extracts `sout-http-*` options from a VLC variable map.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let get_str = |name: &str| -> String {
            let full = format!("{SOUT_CFG_PREFIX}{name}");
            match vars.get(&full) {
                Some(VlcValue::String(s)) => s.clone(),
                _ => String::new(),
            }
        };
        let metacube = matches!(
            vars.get(&format!("{SOUT_CFG_PREFIX}metacube")),
            Some(VlcValue::Bool(true))
        );
        Self {
            user: get_str("user"),
            pwd: get_str("pwd"),
            mime: get_str("mime"),
            metacube,
        }
    }
}

/// Result of parsing `p_access->psz_path` as done in `Open()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedHttpTarget {
    pub host: Option<String>,
    pub port_var: Option<(&'static str, i64)>,
    pub stream_path: String,
}

/// Parses C `atoi`-style leading positive integer from a port substring.
fn parse_c_atoi_positive(s: &str) -> Option<i64> {
    let trimmed = s.trim_start();
    let mut digits = trimmed.strip_prefix('+').unwrap_or(trimmed);
    if digits.starts_with('-') {
        return None;
    }
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    digits = &digits[..end];
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i64>().ok().filter(|&v| v > 0)
}

/// Parses `access` and `psz_path` into optional `http-host`, `http-port`/`https-port`,
/// and normalized stream path (`"/"` when empty).
pub fn parse_http_target(access: &str, raw_path: &str) -> ParsedHttpTarget {
    let slash_idx = raw_path.find('/').unwrap_or(raw_path.len());
    let authority = &raw_path[..slash_idx];
    let mut stream_path = &raw_path[slash_idx..];

    let mut host = None;
    let mut port_var = None;

    if !authority.is_empty() {
        let port_idx = authority
            .rfind(':')
            // IPv6 numeral without explicit port, e.g. `[::1]/stream`.
            .filter(|&idx| !authority[idx..].contains(']'));

        if port_idx != Some(0) {
            let host_end = port_idx.unwrap_or(slash_idx);
            host = Some(authority[..host_end].to_string());
        }

        if let Some(idx) = port_idx {
            if let Some(bind_port) = parse_c_atoi_positive(&authority[idx + 1..]) {
                let var_name = if access.eq_ignore_ascii_case("https") {
                    "https-port"
                } else {
                    "http-port"
                };
                port_var = Some((var_name, bind_port));
            }
        }
    }

    if stream_path.is_empty() {
        stream_path = "/";
    }

    ParsedHttpTarget {
        host,
        port_var,
        stream_path: stream_path.to_string(),
    }
}

/// Access output control queries (`enum access_out_query_e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessOutControlQuery {
    ControlsPace,
    Other(i32),
}

/// Access output control query responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessOutControlReply {
    Bool(bool),
}

/// State for the HTTP stream output (`sout_access_out_sys_t`).
#[derive(Debug)]
pub struct HttpAccessOut<H: HttpdHost> {
    host: H,
    stream: H::Stream,
    vars: HashMap<String, VlcValue>,
    stream_path: String,
    header: Vec<u8>,
    header_complete: bool,
    metacube: bool,
    has_keyframes: bool,
}

impl<H: HttpdHost> HttpAccessOut<H> {
    /// Opens the HTTP/HTTPS/MMSH stream output (`Open` in `http.c`).
    pub fn open<F: HttpdHostFactory<Host = H>>(
        factory: &mut F,
        access: &str,
        raw_path: &str,
        config: &HttpAccessOutConfig,
    ) -> VlcResult<Self> {
        let parsed = parse_http_target(access, raw_path);
        let mut vars = HashMap::new();

        if let Some(ref host_name) = parsed.host {
            vars.insert("http-host".to_string(), VlcValue::String(host_name.clone()));
        }
        if let Some((port_key, port_val)) = parsed.port_var {
            vars.insert(port_key.to_string(), VlcValue::Int(port_val));
        }

        let mut host = if access == "https" {
            factory.new_https_host(&vars)
        } else {
            factory.new_http_host(&vars)
        }
        .map_err(|_| VlcError::Generic("cannot start HTTP server".into()))?;

        let user = (!config.user.is_empty()).then_some(config.user.as_str());
        let pwd = (!config.pwd.is_empty()).then_some(config.pwd.as_str());
        let mime = if access == "mmsh" {
            Some(MMSH_MIME_TYPE)
        } else {
            (!config.mime.is_empty()).then_some(config.mime.as_str())
        };

        let mut stream = host
            .new_stream(&parsed.stream_path, mime, user, pwd)
            .map_err(|_| {
                VlcError::Generic(format!("cannot add stream {}", parsed.stream_path))
            })?;

        if config.metacube {
            let headers = [HttpdHeader::new("Content-encoding", "metacube")];
            stream.set_http_headers(&headers)?;
        }

        Ok(Self {
            host,
            stream,
            vars,
            stream_path: parsed.stream_path,
            header: Vec::with_capacity(INITIAL_HEADER_CAPACITY),
            header_complete: false,
            metacube: config.metacube,
            has_keyframes: false,
        })
    }

    /// Handles `sout_access_out_t::pf_control` (`Control` in `http.c`).
    pub fn control(&self, query: AccessOutControlQuery) -> VlcResult<AccessOutControlReply> {
        match query {
            AccessOutControlQuery::ControlsPace => Ok(AccessOutControlReply::Bool(false)),
            AccessOutControlQuery::Other(_) => {
                Err(VlcError::Generic("unsupported access_out control".into()))
            }
        }
    }

    /// Writes a chain of frames/blocks to the HTTP stream (`Write` in `http.c`).
    ///
    /// Returns the total payload byte length of all input frames processed.
    pub fn write(&mut self, frames: Vec<VlcFrame>) -> VlcResult<usize> {
        let mut total_len: usize = 0;

        for mut frame in frames {
            let is_header = (frame.flags & BLOCK_FLAG_HEADER) != 0;
            let is_keyframe = (frame.flags & BLOCK_FLAG_TYPE_I) != 0;

            if is_header {
                if self.header_complete {
                    self.header.clear();
                    self.header_complete = false;
                }
                self.header.extend_from_slice(&frame.data);
            } else if !self.header_complete {
                self.header_complete = true;

                if self.metacube {
                    let header_size = u32::try_from(self.header.len()).map_err(|_| {
                        VlcError::InvalidArg("header size exceeds Metacube2 u32 limit".into())
                    })?;
                    let hdr = Metacube2BlockHeader::new(header_size, METACUBE_FLAGS_HEADER);
                    let mut combined =
                        Vec::with_capacity(METACUBE2_HEADER_LEN + self.header.len());
                    combined.extend_from_slice(&hdr.to_bytes());
                    combined.extend_from_slice(&self.header);

                    let hdr_frame = VlcFrame::new(combined);
                    self.stream.set_stream_header(&hdr_frame.data);
                    if self.stream.send_frame(&hdr_frame).is_err() {
                        return Err(VlcError::Generic("httpd_StreamSend failed".into()));
                    }
                } else {
                    self.stream.set_stream_header(&self.header);
                }
            }

            total_len += frame.data.len();

            if is_keyframe {
                self.has_keyframes = true;
            }

            if self.metacube {
                // Header data is combined into one packet and sent before the first non-header frame.
                if is_header {
                    continue;
                }

                let payload_size = u32::try_from(frame.data.len()).map_err(|_| {
                    VlcError::InvalidArg("frame size exceeds Metacube2 u32 limit".into())
                })?;
                let mut flags: u16 = 0;
                if self.has_keyframes && !is_keyframe {
                    flags |= METACUBE_FLAGS_NOT_SUITABLE_FOR_STREAM_START;
                }

                let hdr = Metacube2BlockHeader::new(payload_size, flags);
                let mut packet = Vec::with_capacity(METACUBE2_HEADER_LEN + frame.data.len());
                packet.extend_from_slice(&hdr.to_bytes());
                packet.extend_from_slice(&frame.data);
                frame.data = packet;
            }

            if self.stream.send_frame(&frame).is_err() {
                return Err(VlcError::Generic("httpd_StreamSend failed".into()));
            }
        }

        Ok(total_len)
    }

    /// Closes the stream output (`Close` in `http.c`), releasing host and stream resources.
    pub fn close(self) {
        drop(self);
    }

    /// Returns the created VLC host/port variables (`http-host`, `http-port`, `https-port`).
    pub fn vars(&self) -> &HashMap<String, VlcValue> {
        &self.vars
    }

    /// Returns the normalized HTTP stream path.
    pub fn stream_path(&self) -> &str {
        &self.stream_path
    }

    /// Returns whether Metacube2 framing is enabled.
    pub fn is_metacube(&self) -> bool {
        self.metacube
    }

    /// Returns whether any keyframe (`BLOCK_FLAG_TYPE_I`) has been observed.
    pub fn has_keyframes(&self) -> bool {
        self.has_keyframes
    }

    /// Returns whether the accumulated stream header has been flushed.
    pub fn is_header_complete(&self) -> bool {
        self.header_complete
    }

    /// Returns the currently accumulated header bytes.
    pub fn buffered_header(&self) -> &[u8] {
        &self.header
    }

    /// Borrows the underlying `HttpdStream`.
    pub fn stream(&self) -> &H::Stream {
        &self.stream
    }

    /// Mutably borrows the underlying `HttpdStream`.
    pub fn stream_mut(&mut self) -> &mut H::Stream {
        &mut self.stream
    }

    /// Borrows the underlying `HttpdHost`.
    pub fn host(&self) -> &H {
        &self.host
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metacube2_crc_and_roundtrip() {
        let hdr = Metacube2BlockHeader::new(1024, METACUBE_FLAGS_HEADER);
        assert_eq!(hdr.sync, METACUBE2_SYNC);
        assert!(hdr.verify_crc());

        // Ensure non-zero start prevents all-zero size+flags from producing a zero CRC.
        let zero_crc = metacube2_compute_crc(0, 0);
        assert_ne!(zero_crc, 0);
        assert_ne!(
            metacube2_compute_crc(1024, METACUBE_FLAGS_HEADER),
            metacube2_compute_crc(1024, 0)
        );

        let wire = hdr.to_bytes();
        let decoded = Metacube2BlockHeader::from_bytes(&wire).expect("valid Metacube2 header");
        assert_eq!(decoded, hdr);

        let mut corrupted = wire;
        corrupted[10] ^= 0x01;
        assert!(Metacube2BlockHeader::from_bytes(&corrupted).is_err());
    }

    #[test]
    fn parse_http_target_variants() {
        let ipv4 = parse_http_target("http", "127.0.0.1:8080/live.ts");
        assert_eq!(ipv4.host.as_deref(), Some("127.0.0.1"));
        assert_eq!(ipv4.port_var, Some(("http-port", 8080)));
        assert_eq!(ipv4.stream_path, "/live.ts");

        let ipv6_no_port = parse_http_target("https", "[::1]/secure");
        assert_eq!(ipv6_no_port.host.as_deref(), Some("[::1]"));
        assert_eq!(ipv6_no_port.port_var, None);
        assert_eq!(ipv6_no_port.stream_path, "/secure");

        let ipv6_with_port = parse_http_target("https", "[::1]:8443");
        assert_eq!(ipv6_with_port.host.as_deref(), Some("[::1]"));
        assert_eq!(ipv6_with_port.port_var, Some(("https-port", 8443)));
        assert_eq!(ipv6_with_port.stream_path, "/");

        let port_only = parse_http_target("http", ":9000/stream");
        assert_eq!(port_only.host, None);
        assert_eq!(port_only.port_var, Some(("http-port", 9000)));
        assert_eq!(port_only.stream_path, "/stream");

        let path_only = parse_http_target("http", "");
        assert_eq!(path_only.host, None);
        assert_eq!(path_only.port_var, None);
        assert_eq!(path_only.stream_path, "/");
    }

    #[test]
    fn open_mmsh_and_control_pace() {
        let mut factory = InMemoryHttpdFactory;
        let cfg = HttpAccessOutConfig {
            user: String::new(),
            pwd: String::new(),
            mime: "application/octet-stream".to_string(),
            metacube: false,
        };
        let ao = HttpAccessOut::open(&mut factory, "mmsh", "0.0.0.0:8080/asf", &cfg)
            .expect("open mmsh");

        assert_eq!(ao.stream().mime.as_deref(), Some(MMSH_MIME_TYPE));
        assert_eq!(ao.stream().user, None);
        assert_eq!(ao.stream().password, None);
        assert_eq!(
            ao.control(AccessOutControlQuery::ControlsPace),
            Ok(AccessOutControlReply::Bool(false))
        );
        assert!(ao.control(AccessOutControlQuery::Other(99)).is_err());
    }

    #[test]
    fn write_metacube_combines_headers_and_marks_non_keyframes() {
        let mut factory = InMemoryHttpdFactory;
        let cfg = HttpAccessOutConfig {
            metacube: true,
            ..Default::default()
        };
        let mut ao = HttpAccessOut::open(&mut factory, "http", ":8094/stream", &cfg)
            .expect("open metacube");

        assert_eq!(
            ao.stream().http_headers,
            vec![HttpdHeader::new("Content-encoding", "metacube")]
        );

        let mut hdr1 = VlcFrame::new(b"HDR1".to_vec());
        hdr1.flags = BLOCK_FLAG_HEADER;
        let mut hdr2 = VlcFrame::new(b"HDR2".to_vec());
        hdr2.flags = BLOCK_FLAG_HEADER;
        let mut keyframe = VlcFrame::new(b"KEY".to_vec());
        keyframe.flags = BLOCK_FLAG_TYPE_I;
        let pframe = VlcFrame::new(b"DELTA".to_vec());

        let written = ao
            .write(vec![hdr1, hdr2, keyframe, pframe])
            .expect("write succeeds");
        assert_eq!(written, 4 + 4 + 3 + 5);
        assert!(ao.has_keyframes());
        assert!(ao.is_header_complete());

        // Stream header must be the combined Metacube header block ("HDR1HDR2").
        let stream = ao.stream();
        assert_eq!(stream.stream_header.len(), METACUBE2_HEADER_LEN + 8);
        assert_eq!(&stream.stream_header[METACUBE2_HEADER_LEN..], b"HDR1HDR2");

        // Sent frames: [combined header, keyframe, non-keyframe].
        assert_eq!(stream.sent_frames.len(), 3);

        let f0_hdr: [u8; METACUBE2_HEADER_LEN] =
            stream.sent_frames[0].data[..METACUBE2_HEADER_LEN].try_into().unwrap();
        let parsed0 = Metacube2BlockHeader::from_bytes(&f0_hdr).unwrap();
        assert_eq!(parsed0.size, 8);
        assert_eq!(parsed0.flags, METACUBE_FLAGS_HEADER);

        let f1_hdr: [u8; METACUBE2_HEADER_LEN] =
            stream.sent_frames[1].data[..METACUBE2_HEADER_LEN].try_into().unwrap();
        let parsed1 = Metacube2BlockHeader::from_bytes(&f1_hdr).unwrap();
        assert_eq!(parsed1.size, 3);
        assert_eq!(parsed1.flags, 0);

        let f2_hdr: [u8; METACUBE2_HEADER_LEN] =
            stream.sent_frames[2].data[..METACUBE2_HEADER_LEN].try_into().unwrap();
        let parsed2 = Metacube2BlockHeader::from_bytes(&f2_hdr).unwrap();
        assert_eq!(parsed2.size, 5);
        assert_eq!(parsed2.flags, METACUBE_FLAGS_NOT_SUITABLE_FOR_STREAM_START);
    }

    #[test]
    fn write_plain_http_resets_header_on_new_header_sequence() {
        let mut factory = InMemoryHttpdFactory;
        let cfg = HttpAccessOutConfig::default();
        let mut ao =
            HttpAccessOut::open(&mut factory, "http", "/plain", &cfg).expect("open plain http");

        let mut h1 = VlcFrame::new(b"A".to_vec());
        h1.flags = BLOCK_FLAG_HEADER;
        let d1 = VlcFrame::new(b"123".to_vec());
        ao.write(vec![h1, d1]).expect("first batch");
        assert_eq!(ao.stream().stream_header, b"A");

        let mut h2 = VlcFrame::new(b"BC".to_vec());
        h2.flags = BLOCK_FLAG_HEADER;
        let d2 = VlcFrame::new(b"45".to_vec());
        ao.write(vec![h2, d2]).expect("second batch");
        assert_eq!(ao.stream().stream_header, b"BC");
        assert_eq!(ao.stream().sent_frames.len(), 4);
    }
}
