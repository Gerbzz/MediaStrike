//! Pure-Rust port of `videolan/vlc` `modules/access/http/message.h` (HTTP request/response messages and streams).
//!
//! Upstream provenance:
//! - File: `modules/access/http/message.h`
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Sentinel error value mirroring C `vlc_http_error` for distinguishing fatal stream errors
/// from normal end-of-stream (`Ok(None)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcHttpStreamError;

impl fmt::Display for VlcHttpStreamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HTTP stream fatal error")
    }
}

impl std::error::Error for VlcHttpStreamError {}

/// Default HTTP/2 maximum frame payload size (RFC 7540 §6.5.2).
pub const VLC_H2_DEFAULT_MAX_FRAME: usize = 16_384;

const HTTP_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const HTTP_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Cookie jar interface mirroring `struct vlc_http_cookie_jar_t`.
pub trait VlcHttpCookieJar {
    /// Stores a `Set-Cookie` header value received from `(host, path)`.
    fn store(&mut self, set_cookie: &str, host: &str, path: &str);

    /// Fetches the `Cookie` header value (e.g. `"a=1; b=2"`) for a request.
    fn fetch(&self, secure: bool, host: &str, path: &str) -> Option<String>;
}

/// Callback interface mirroring `struct vlc_http_stream_cbs`.
pub trait VlcHttpStreamOps: Send {
    /// Reads the next message header of an HTTP stream.
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>>;

    /// Writes message payload data to the stream.
    fn write(&mut self, data: &[u8], eos: bool) -> VlcResult<usize>;

    /// Reads the next block of payload data.
    ///
    /// Returns `Ok(Some(frame))` for data, `Ok(None)` at end-of-stream, or
    /// `Err(...)` on fatal stream error (analogous to `vlc_http_error`).
    fn read(&mut self) -> VlcResult<Option<VlcFrame>>;

    /// Closes the stream, releasing resources. `abort` indicates an abnormal shutdown.
    fn close(&mut self, abort: bool);
}

/// HTTP request/response stream mirroring `struct vlc_http_stream`.
pub struct VlcHttpStream {
    ops: Box<dyn VlcHttpStreamOps>,
    closed: bool,
}

impl fmt::Debug for VlcHttpStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpStream")
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcHttpStream {
    /// Wraps a concrete stream implementation.
    pub fn new(ops: Box<dyn VlcHttpStreamOps>) -> Self {
        Self { ops, closed: false }
    }

    /// Reads one message header from the stream (`vlc_http_stream_read_headers`).
    pub fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
        self.ops.read_headers()
    }

    /// Writes message payload data (`vlc_http_stream_write`).
    pub fn write(&mut self, data: &[u8], eos: bool) -> VlcResult<usize> {
        self.ops.write(data, eos)
    }

    /// Reads message payload data (`vlc_http_stream_read`).
    pub fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
        self.ops.read()
    }

    /// Closes the HTTP stream (`vlc_http_stream_close`).
    pub fn close(mut self, abort: bool) {
        if !self.closed {
            self.closed = true;
            self.ops.close(abort);
        }
    }
}

impl Drop for VlcHttpStream {
    fn drop(&mut self) {
        if !self.closed {
            self.closed = true;
            self.ops.close(false);
        }
    }
}

/// Formatted HTTP/2 HEADERS frame representation (`struct vlc_h2_frame`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcH2HeaderFrame {
    pub stream_id: u32,
    pub end_stream: bool,
    pub max_frame_size: usize,
    pub headers: Vec<(String, String)>,
}

/// HTTP request or response message (`struct vlc_http_msg`).
#[derive(Debug)]
pub struct VlcHttpMsg {
    status: i16,
    method: Option<String>,
    scheme: Option<String>,
    authority: Option<String>,
    path: Option<String>,
    headers: Vec<(String, String)>,
    payload: Option<VlcHttpStream>,
}

impl VlcHttpMsg {
    /// Creates an HTTP request (`vlc_http_req_create`).
    pub fn new_request(
        method: &str,
        scheme: Option<&str>,
        authority: Option<&str>,
        path: Option<&str>,
    ) -> VlcResult<Self> {
        if method.is_empty() || !vlc_http_is_token(method) {
            return Err(VlcError::InvalidArg(format!("invalid HTTP method: {method:?}")));
        }
        Ok(Self {
            status: -1,
            method: Some(method.to_owned()),
            scheme: scheme.map(str::to_owned),
            authority: authority.map(str::to_owned),
            path: path.map(str::to_owned),
            headers: Vec::new(),
            payload: None,
        })
    }

    /// Creates an HTTP response (`vlc_http_resp_create`).
    pub fn new_response(status: u16) -> VlcResult<Self> {
        if status >= 1000 {
            return Err(VlcError::InvalidArg(format!("invalid HTTP status: {status}")));
        }
        Ok(Self {
            status: status as i16,
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
            payload: None,
        })
    }

    /// Adds or folds an HTTP header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: &str, value: &str) -> VlcResult<()> {
        if !vlc_http_is_token(name) {
            return Err(VlcError::InvalidArg(format!("invalid header name: {name:?}")));
        }

        // RFC 7230 §3.2.4: replace CR/LF with space and strip leading/trailing OWS.
        let mut clean = String::with_capacity(value.len());
        for ch in value.chars() {
            if ch == '\r' || ch == '\n' {
                clean.push(' ');
            } else {
                clean.push(ch);
            }
        }
        let trimmed = clean.trim_matches(|c| c == ' ' || c == '\t');

        // Fold identically named headers, except Set-Cookie. Cookie uses '; '.
        if !name.eq_ignore_ascii_case("Set-Cookie") {
            if let Some(idx) = self.find_header_index(name) {
                let sep = if name.eq_ignore_ascii_case("Cookie") { ';' } else { ',' };
                self.headers[idx].1.push(sep);
                self.headers[idx].1.push(' ');
                self.headers[idx].1.push_str(trimmed);
                return Ok(());
            }
        }

        self.headers.push((name.to_owned(), trimmed.to_owned()));
        Ok(())
    }

    /// Looks up a header field case-insensitively (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.find_header_index(name)
            .map(|idx| self.headers[idx].1.as_str())
    }

    /// Returns all `(name, value)` header pairs.
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// Returns response status code, or negative (`-1`) for requests (`vlc_http_msg_get_status`).
    pub fn status(&self) -> i16 {
        self.status
    }

    /// Returns request method, or `None` if response (`vlc_http_msg_get_method`).
    pub fn method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// Returns request scheme (`vlc_http_msg_get_scheme`).
    pub fn scheme(&self) -> Option<&str> {
        self.scheme.as_deref()
    }

    /// Returns request authority (`vlc_http_msg_get_authority`).
    pub fn authority(&self) -> Option<&str> {
        self.authority.as_deref()
    }

    /// Returns request absolute path (`vlc_http_msg_get_path`).
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Attaches an HTTP stream as the payload of this message (`vlc_http_msg_attach`).
    pub fn attach(&mut self, stream: VlcHttpStream) {
        self.payload = Some(stream);
    }

    /// Sets the `User-Agent` (for requests) or `Server` (for responses) header (`vlc_http_msg_add_agent`).
    pub fn add_agent(&mut self, agent: &str) -> VlcResult<()> {
        if !vlc_http_is_agent(agent) {
            return Err(VlcError::InvalidArg(format!("invalid HTTP agent string: {agent:?}")));
        }
        let hname = if self.status < 0 { "User-Agent" } else { "Server" };
        self.add_header(hname, agent)
    }

    /// Gets the validated `User-Agent` or `Server` header (`vlc_http_msg_get_agent`).
    pub fn get_agent(&self) -> Option<&str> {
        let hname = if self.status < 0 { "User-Agent" } else { "Server" };
        let val = self.get_header(hname)?;
        if vlc_http_is_agent(val) {
            Some(val)
        } else {
            None
        }
    }

    /// Adds a formatted RFC 7231 IMF-fixdate timestamp header (`vlc_http_msg_add_time`).
    pub fn add_time(&mut self, name: &str, unix_secs: i64) -> VlcResult<()> {
        let formatted = vlc_http_format_time(unix_secs)?;
        self.add_header(name, &formatted)
    }

    /// Adds a `Date` header using the current wall clock (`vlc_http_msg_add_atime`).
    pub fn add_atime(&mut self) -> VlcResult<()> {
        let now = current_unix_secs()?;
        self.add_time("Date", now)
    }

    /// Parses a timestamp header field into Unix seconds (`vlc_http_msg_get_time`).
    pub fn get_time(&self, name: &str) -> VlcResult<i64> {
        let val = self
            .get_header(name)
            .ok_or_else(|| VlcError::NotFound(format!("missing header {name}")))?;
        vlc_http_mktime(val)
    }

    /// Gets message `Date` timestamp (`vlc_http_msg_get_atime`).
    pub fn get_atime(&self) -> VlcResult<i64> {
        self.get_time("Date")
    }

    /// Gets resource `Last-Modified` timestamp (`vlc_http_msg_get_mtime`).
    pub fn get_mtime(&self) -> VlcResult<i64> {
        self.get_time("Last-Modified")
    }

    /// Gets `Retry-After` timeout in seconds (`vlc_http_msg_get_retry_after`).
    pub fn get_retry_after(&self) -> u64 {
        let Some(val) = self.get_header("Retry-After") else {
            return 0;
        };
        if let Ok(secs) = val.parse::<u64>() {
            return secs;
        }
        if let Ok(target) = vlc_http_mktime(val) {
            if let Ok(now) = current_unix_secs() {
                if target >= now {
                    return (target - now) as u64;
                }
            }
        }
        0
    }

    /// Stores `Set-Cookie` headers into a cookie jar (`vlc_http_msg_get_cookies`).
    pub fn get_cookies(&self, jar: &mut dyn VlcHttpCookieJar, host: &str, path: &str) {
        for (name, value) in &self.headers {
            if name.eq_ignore_ascii_case("Set-Cookie") {
                jar.store(value, host, path);
            }
        }
    }

    /// Adds a `Cookie` header from a cookie jar for this request (`vlc_http_msg_add_cookies`).
    pub fn add_cookies(&mut self, jar: &dyn VlcHttpCookieJar) -> VlcResult<()> {
        let (Some(scheme), Some(authority), Some(path)) =
            (self.scheme.as_deref(), self.authority.as_deref(), self.path.as_deref())
        else {
            return Err(VlcError::InvalidArg(
                "request missing scheme, authority, or path".to_owned(),
            ));
        };

        let secure = if scheme.eq_ignore_ascii_case("https") {
            true
        } else if scheme.eq_ignore_ascii_case("http") {
            false
        } else {
            return Ok(());
        };

        let host = if let Some(rest) = authority.strip_prefix('[') {
            rest.split(']').next().unwrap_or(rest)
        } else {
            authority.split(':').next().unwrap_or(authority)
        };

        if let Some(cookies) = jar.fetch(secure, host, path) {
            self.add_header("Cookie", &cookies)?;
        }
        Ok(())
    }

    /// Extracts the `Basic` authentication realm from `WWW-Authenticate` (`vlc_http_msg_get_basic_realm`).
    pub fn get_basic_realm(&self) -> Option<String> {
        let auth = self.get_token("WWW-Authenticate", "Basic")?;
        let rest = auth[5..].trim_start_matches(' ');
        vlc_http_get_token_value(rest, "realm")
    }

    /// Checks whether the `index`-th `Bearer` challenge is present in `WWW-Authenticate`.
    pub fn has_bearer_challenge(&self, index: usize) -> bool {
        self.get_bearer_slice(index).is_some()
    }

    /// Extracts parameter `param` from the `index`-th `Bearer` challenge in `WWW-Authenticate`.
    pub fn get_bearer_param(&self, index: usize, param: &str) -> Option<String> {
        let auth = self.get_bearer_slice(index)?;
        let rest = auth["Bearer".len()..].trim_start_matches(' ');
        vlc_http_get_param_value(rest, param)
    }

    /// Adds HTTP Basic credentials (`vlc_http_msg_add_creds_basic`).
    pub fn add_creds_basic(
        &mut self,
        proxy: bool,
        username: &str,
        password: &str,
    ) -> VlcResult<()> {
        for b in username.bytes() {
            if b < 32 || b == 127 || b == b':' {
                return Err(VlcError::InvalidArg(
                    "invalid character in HTTP Basic username".to_owned(),
                ));
            }
        }
        for b in password.bytes() {
            if b < 32 || b == 127 {
                return Err(VlcError::InvalidArg(
                    "invalid character in HTTP Basic password".to_owned(),
                ));
            }
        }

        let creds = format!("{username}:{password}");
        let encoded = base64_encode(creds.as_bytes());
        let header_name = if proxy {
            "Proxy-Authorization"
        } else {
            "Authorization"
        };
        self.add_header(header_name, &format!("Basic {encoded}"))
    }

    /// Finds the first occurrence of `token` in header `field` (`vlc_http_msg_get_token`).
    pub fn get_token(&self, field: &str, token: &str) -> Option<&str> {
        let val = self.get_header(field)?;
        vlc_http_get_token(val, token)
    }

    /// Computes payload byte length according to RFC 7230 §3.3.3 (`vlc_http_msg_get_size`).
    ///
    /// Returns `Some(len)` when known, or `None` when unknown (equivalent to `(uintmax_t)-1`).
    pub fn get_size(&self) -> Option<u64> {
        if (self.status / 100) == 1
            || self.status == 204
            || self.status == 205
            || self.status == 304
        {
            return Some(0);
        }

        if self.get_header("Transfer-Encoding").is_some() {
            return None;
        }

        let Some(cl) = self.get_header("Content-Length") else {
            if self.status < 0 {
                return Some(0);
            }
            return None;
        };

        // Parse leading unsigned decimal integer (matches sscanf SCNuMAX behavior).
        let trimmed = cl.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        digits.parse::<u64>().ok()
    }

    /// Reads the next block of payload data (`vlc_http_msg_read`).
    pub fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
        match self.payload.as_mut() {
            Some(stream) => stream.read(),
            None => Ok(None),
        }
    }

    /// Writes payload frames to the message stream (`vlc_http_msg_write`).
    pub fn write(&mut self, blocks: Vec<VlcFrame>, eos: bool) -> VlcResult<()> {
        let stream = self
            .payload
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("message has no attached stream".to_owned()))?;

        if blocks.is_empty() && eos {
            stream.write(&[], true)?;
            return Ok(());
        }

        let len = blocks.len();
        for (idx, block) in blocks.into_iter().enumerate() {
            let end = eos && idx + 1 == len;
            let written = stream.write(&block.data, end)?;
            if written < block.data.len() {
                return Err(VlcError::Io("short write on HTTP stream".to_owned()));
            }
        }
        Ok(())
    }

    /// Discards the current headers and reads the next header block on the stream (`vlc_http_msg_iterate`).
    pub fn iterate(mut self) -> VlcResult<Option<Self>> {
        let Some(mut stream) = self.payload.take() else {
            return Err(VlcError::InvalidArg("message has no attached stream".to_owned()));
        };

        match stream.read_headers() {
            Ok(Some(mut next)) => {
                if next.payload.is_none() {
                    next.payload = Some(stream);
                }
                Ok(Some(next))
            }
            Ok(None) => {
                stream.close(false);
                Ok(None)
            }
            Err(err) => {
                stream.close(false);
                Err(err)
            }
        }
    }

    /// Skips 1xx informational responses and returns the final response headers (`vlc_http_msg_get_final`).
    pub fn get_final(mut self) -> VlcResult<Self> {
        while (self.status / 100) == 1 {
            match self.iterate()? {
                Some(next) => self = next,
                None => return Err(VlcError::Eof),
            }
        }
        Ok(self)
    }

    /// Formats the message as an HTTP/1.1 header string (`vlc_http_msg_format`).
    pub fn format_http1(&self, proxied: bool, chunked: bool) -> VlcResult<String> {
        let mut out = String::new();
        if self.status < 0 {
            let method = self
                .method
                .as_deref()
                .ok_or_else(|| VlcError::InvalidArg("request missing method".to_owned()))?;
            let authority = self
                .authority
                .as_deref()
                .ok_or_else(|| VlcError::InvalidArg("request missing authority".to_owned()))?;

            out.push_str(method);
            out.push(' ');
            if proxied {
                let scheme = self
                    .scheme
                    .as_deref()
                    .ok_or_else(|| VlcError::InvalidArg("proxied request missing scheme".to_owned()))?;
                out.push_str(scheme);
                out.push_str("://");
                out.push_str(authority);
            }
            let target = self.path.as_deref().unwrap_or(authority);
            out.push_str(target);
            out.push_str(" HTTP/1.1\r\nHost: ");
            out.push_str(authority);
            out.push_str("\r\n");
        } else {
            out.push_str(&format!("HTTP/1.1 {:03} .\r\n", self.status));
        }

        for (name, val) in &self.headers {
            out.push_str(name);
            out.push_str(": ");
            out.push_str(val);
            out.push_str("\r\n");
        }

        if chunked {
            out.push_str("Transfer-Encoding: chunked\r\n");
        }
        out.push_str("\r\n");
        Ok(out)
    }

    /// Parses an HTTP/1.x response header block (`vlc_http_msg_headers`).
    pub fn parse_http1_headers(raw: &str) -> VlcResult<Self> {
        let mut rest = raw;
        if !rest.starts_with("HTTP/1.") {
            return Err(VlcError::InvalidArg("not an HTTP/1.x message".to_owned()));
        }
        let after_ver = &rest["HTTP/1.".len()..];
        let mut chars = after_ver.chars();
        let Some(minor) = chars.next() else {
            return Err(VlcError::InvalidArg("truncated HTTP version".to_owned()));
        };
        if !minor.is_ascii_digit() {
            return Err(VlcError::InvalidArg("invalid HTTP/1.x minor version".to_owned()));
        }
        let after_minor = chars.as_str().trim_start_matches(' ');
        if after_minor.len() < 3 || !after_minor.as_bytes()[..3].iter().all(u8::is_ascii_digit) {
            return Err(VlcError::InvalidArg("invalid HTTP status code".to_owned()));
        }
        let code: u16 = after_minor[..3]
            .parse()
            .map_err(|_| VlcError::InvalidArg("invalid HTTP status code".to_owned()))?;
        let mut msg = Self::new_response(code)?;

        let Some(line_end) = rest.find("\r\n") else {
            return Err(VlcError::InvalidArg("missing status line CRLF".to_owned()));
        };
        rest = &rest[line_end..];

        while let Some(after_crlf) = rest.strip_prefix("\r\n") {
            if let Some(after_empty) = after_crlf.strip_prefix("\r\n") {
                let _ = after_empty;
                return Ok(msg);
            }
            if after_crlf.is_empty() {
                return Err(VlcError::InvalidArg("missing final empty line".to_owned()));
            }

            // Find end of header field, handling legacy obs-fold lines.
            let mut search_pos = 2;
            let eol_offset = loop {
                let Some(rel) = rest[search_pos..].find("\r\n") else {
                    return Err(VlcError::InvalidArg("unterminated header line".to_owned()));
                };
                let candidate = search_pos + rel;
                let after = &rest[candidate + 2..];
                if after.starts_with(' ') || after.starts_with('\t') {
                    search_pos = candidate + 2;
                } else {
                    break candidate;
                }
            };

            let line = &rest[2..eol_offset];
            let Some(colon_idx) = line.find(':') else {
                return Err(VlcError::InvalidArg("header line missing colon".to_owned()));
            };
            if colon_idx == 0 {
                return Err(VlcError::InvalidArg("empty header name".to_owned()));
            }
            let name = &line[..colon_idx];
            let value = line[colon_idx + 1..].trim_start_matches([' ', '\t']);
            msg.add_header(name, value)?;

            rest = &rest[eol_offset..];
        }

        Err(VlcError::InvalidArg("malformed HTTP header block".to_owned()))
    }

    /// Formats this message as an HTTP/2 HEADERS frame (`vlc_http_msg_h2_frame`).
    pub fn to_h2_frame(&self, stream_id: u32, eos: bool) -> VlcResult<VlcH2HeaderFrame> {
        for (name, _) in &self.headers {
            if name.eq_ignore_ascii_case("Connection")
                || name.eq_ignore_ascii_case("Upgrade")
                || name.eq_ignore_ascii_case("HTTP2-Settings")
            {
                return Err(VlcError::InvalidArg(format!(
                    "HTTP/1-specific header forbidden in HTTP/2: {name}"
                )));
            }
        }

        let mut h2_headers = Vec::with_capacity(self.headers.len() + 5);
        if self.status >= 0 {
            if self.status >= 1000 {
                return Err(VlcError::InvalidArg("invalid HTTP status".to_owned()));
            }
            h2_headers.push((":status".to_owned(), self.status.to_string()));
        }
        if let Some(ref method) = self.method {
            h2_headers.push((":method".to_owned(), method.clone()));
        }
        if let Some(ref scheme) = self.scheme {
            h2_headers.push((":scheme".to_owned(), scheme.clone()));
        }
        if let Some(ref authority) = self.authority {
            h2_headers.push((":authority".to_owned(), authority.clone()));
        }
        if let Some(ref path) = self.path {
            h2_headers.push((":path".to_owned(), path.clone()));
        }
        for (k, v) in &self.headers {
            h2_headers.push((k.clone(), v.clone()));
        }

        Ok(VlcH2HeaderFrame {
            stream_id,
            end_stream: eos,
            max_frame_size: VLC_H2_DEFAULT_MAX_FRAME,
            headers: h2_headers,
        })
    }

    /// Parses an HTTP/2 header table into a `VlcHttpMsg` (`vlc_http_msg_h2_headers`).
    pub fn from_h2_headers(headers: &[(&str, &str)]) -> VlcResult<Self> {
        let mut msg = Self::new_response(0)?;

        for &(name, value) in headers {
            match name {
                ":status" => {
                    if msg.status != 0 {
                        return Err(VlcError::InvalidArg("duplicate or invalid :status".to_owned()));
                    }
                    let status: u16 = value.parse().map_err(|_| {
                        VlcError::InvalidArg(format!("invalid :status value: {value:?}"))
                    })?;
                    if status > 999 {
                        return Err(VlcError::InvalidArg(format!(
                            "out-of-range :status value: {status}"
                        )));
                    }
                    msg.status = status as i16;
                }
                ":method" => {
                    if msg.method.is_some() {
                        return Err(VlcError::InvalidArg("duplicate :method".to_owned()));
                    }
                    msg.method = Some(value.to_owned());
                    msg.status = -1;
                }
                ":scheme" => {
                    if msg.scheme.is_some() {
                        return Err(VlcError::InvalidArg("duplicate :scheme".to_owned()));
                    }
                    msg.scheme = Some(value.to_owned());
                }
                ":authority" => {
                    if msg.authority.is_some() {
                        return Err(VlcError::InvalidArg("duplicate :authority".to_owned()));
                    }
                    msg.authority = Some(value.to_owned());
                }
                ":path" => {
                    if msg.path.is_some() {
                        return Err(VlcError::InvalidArg("duplicate :path".to_owned()));
                    }
                    msg.path = Some(value.to_owned());
                }
                _ => {
                    msg.add_header(name, value)?;
                }
            }
        }

        if (msg.status < 0) == msg.method.is_none() {
            return Err(VlcError::InvalidArg(
                "HTTP/2 message must be either a request or a response".to_owned(),
            ));
        }
        Ok(msg)
    }

    fn find_header_index(&self, name: &str) -> Option<usize> {
        self.headers
            .iter()
            .position(|(k, _)| k.eq_ignore_ascii_case(name))
    }

    fn get_bearer_slice(&self, mut index: usize) -> Option<&str> {
        let mut auth = self.get_token("WWW-Authenticate", "Bearer")?;
        while index > 0 {
            index -= 1;
            let next = vlc_http_next_token(auth)?;
            auth = vlc_http_get_token(next, "Bearer")?;
        }
        Some(auth)
    }
}

// ---------------------------------------------------------------------------
// Free-function wrappers mirroring C `message.h` API names
// ---------------------------------------------------------------------------

/// Creates an HTTP request (`vlc_http_req_create`).
pub fn vlc_http_req_create(
    method: &str,
    scheme: Option<&str>,
    authority: Option<&str>,
    path: Option<&str>,
) -> VlcResult<VlcHttpMsg> {
    VlcHttpMsg::new_request(method, scheme, authority, path)
}

/// Creates an HTTP response (`vlc_http_resp_create`).
pub fn vlc_http_resp_create(status: u16) -> VlcResult<VlcHttpMsg> {
    VlcHttpMsg::new_response(status)
}

/// Destroys an HTTP message (`vlc_http_msg_destroy`).
pub fn vlc_http_msg_destroy(msg: VlcHttpMsg) {
    drop(msg);
}

/// Formats and adds a header field (`vlc_http_msg_add_header`).
pub fn vlc_http_msg_add_header(msg: &mut VlcHttpMsg, name: &str, value: &str) -> VlcResult<()> {
    msg.add_header(name, value)
}

/// Formats a host and optional port into an HTTP authority (`vlc_http_authority`).
pub fn vlc_http_authority(host: &str, port: u16) -> String {
    let brackets = host.contains(':');
    match (brackets, port != 0) {
        (false, false) => host.to_owned(),
        (true, false) => format!("[{host}]"),
        (false, true) => format!("{host}:{port}"),
        (true, true) => format!("[{host}]:{port}"),
    }
}

/// Sets the `User-Agent` or `Server` header (`vlc_http_msg_add_agent`).
pub fn vlc_http_msg_add_agent(msg: &mut VlcHttpMsg, agent: &str) -> VlcResult<()> {
    msg.add_agent(agent)
}

/// Gets the `User-Agent` or `Server` header (`vlc_http_msg_get_agent`).
pub fn vlc_http_msg_get_agent(msg: &VlcHttpMsg) -> Option<&str> {
    msg.get_agent()
}

/// Parses a timestamp header field (`vlc_http_msg_get_time`).
pub fn vlc_http_msg_get_time(msg: &VlcHttpMsg, name: &str) -> VlcResult<i64> {
    msg.get_time(name)
}

/// Adds a timestamp header field (`vlc_http_msg_add_time`).
pub fn vlc_http_msg_add_time(msg: &mut VlcHttpMsg, name: &str, unix_secs: i64) -> VlcResult<()> {
    msg.add_time(name, unix_secs)
}

/// Adds a `Date` header field (`vlc_http_msg_add_atime`).
pub fn vlc_http_msg_add_atime(msg: &mut VlcHttpMsg) -> VlcResult<()> {
    msg.add_atime()
}

/// Gets the message `Date` timestamp (`vlc_http_msg_get_atime`).
pub fn vlc_http_msg_get_atime(msg: &VlcHttpMsg) -> VlcResult<i64> {
    msg.get_atime()
}

/// Gets the resource `Last-Modified` timestamp (`vlc_http_msg_get_mtime`).
pub fn vlc_http_msg_get_mtime(msg: &VlcHttpMsg) -> VlcResult<i64> {
    msg.get_mtime()
}

/// Gets the `Retry-After` timeout in seconds (`vlc_http_msg_get_retry_after`).
pub fn vlc_http_msg_get_retry_after(msg: &VlcHttpMsg) -> u64 {
    msg.get_retry_after()
}

/// Stores `Set-Cookie` headers into a cookie jar (`vlc_http_msg_get_cookies`).
pub fn vlc_http_msg_get_cookies(
    msg: &VlcHttpMsg,
    jar: &mut dyn VlcHttpCookieJar,
    host: &str,
    path: &str,
) {
    msg.get_cookies(jar, host, path);
}

/// Adds `Cookie` header from a cookie jar (`vlc_http_msg_add_cookies`).
pub fn vlc_http_msg_add_cookies(msg: &mut VlcHttpMsg, jar: &dyn VlcHttpCookieJar) -> VlcResult<()> {
    msg.add_cookies(jar)
}

/// Gets Basic authentication realm (`vlc_http_msg_get_basic_realm`).
pub fn vlc_http_msg_get_basic_realm(msg: &VlcHttpMsg) -> Option<String> {
    msg.get_basic_realm()
}

/// Checks if a Bearer challenge exists at `index` (`vlc_http_msg_has_bearer_challenge`).
pub fn vlc_http_msg_has_bearer_challenge(msg: &VlcHttpMsg, index: usize) -> bool {
    msg.has_bearer_challenge(index)
}

/// Gets a Bearer challenge parameter (`vlc_http_msg_get_bearer_param`).
pub fn vlc_http_msg_get_bearer_param(
    msg: &VlcHttpMsg,
    index: usize,
    param: &str,
) -> Option<String> {
    msg.get_bearer_param(index, param)
}

/// Adds HTTP Basic credentials (`vlc_http_msg_add_creds_basic`).
pub fn vlc_http_msg_add_creds_basic(
    msg: &mut VlcHttpMsg,
    proxy: bool,
    username: &str,
    password: &str,
) -> VlcResult<()> {
    msg.add_creds_basic(proxy, username, password)
}

/// Looks up a header field (`vlc_http_msg_get_header`).
pub fn vlc_http_msg_get_header<'a>(msg: &'a VlcHttpMsg, name: &str) -> Option<&'a str> {
    msg.get_header(name)
}

/// Gets response status code (`vlc_http_msg_get_status`).
pub fn vlc_http_msg_get_status(msg: &VlcHttpMsg) -> i16 {
    msg.status()
}

/// Gets request method (`vlc_http_msg_get_method`).
pub fn vlc_http_msg_get_method(msg: &VlcHttpMsg) -> Option<&str> {
    msg.method()
}

/// Gets request scheme (`vlc_http_msg_get_scheme`).
pub fn vlc_http_msg_get_scheme(msg: &VlcHttpMsg) -> Option<&str> {
    msg.scheme()
}

/// Gets request authority (`vlc_http_msg_get_authority`).
pub fn vlc_http_msg_get_authority(msg: &VlcHttpMsg) -> Option<&str> {
    msg.authority()
}

/// Gets request path (`vlc_http_msg_get_path`).
pub fn vlc_http_msg_get_path(msg: &VlcHttpMsg) -> Option<&str> {
    msg.path()
}

/// Looks up a token in a header field (`vlc_http_msg_get_token`).
pub fn vlc_http_msg_get_token<'a>(
    msg: &'a VlcHttpMsg,
    field: &str,
    token: &str,
) -> Option<&'a str> {
    msg.get_token(field, token)
}

/// Gets HTTP payload length (`vlc_http_msg_get_size`).
pub fn vlc_http_msg_get_size(msg: &VlcHttpMsg) -> Option<u64> {
    msg.get_size()
}

/// Discards current response headers and reads the next ones (`vlc_http_msg_iterate`).
pub fn vlc_http_msg_iterate(msg: VlcHttpMsg) -> VlcResult<Option<VlcHttpMsg>> {
    msg.iterate()
}

/// Skips HTTP 1xx continuation headers (`vlc_http_msg_get_final`).
pub fn vlc_http_msg_get_final(msg: VlcHttpMsg) -> VlcResult<VlcHttpMsg> {
    msg.get_final()
}

/// Receives HTTP payload data (`vlc_http_msg_read`).
pub fn vlc_http_msg_read(msg: &mut VlcHttpMsg) -> VlcResult<Option<VlcFrame>> {
    msg.read()
}

/// Sends HTTP payload data (`vlc_http_msg_write`).
pub fn vlc_http_msg_write(
    msg: &mut VlcHttpMsg,
    blocks: Vec<VlcFrame>,
    eos: bool,
) -> VlcResult<()> {
    msg.write(blocks, eos)
}

/// Attaches a stream to a message (`vlc_http_msg_attach`).
pub fn vlc_http_msg_attach(msg: &mut VlcHttpMsg, stream: VlcHttpStream) {
    msg.attach(stream);
}

/// Reads the initial header from an HTTP stream (`vlc_http_msg_get_initial`).
pub fn vlc_http_msg_get_initial(mut stream: VlcHttpStream) -> VlcResult<Option<VlcHttpMsg>> {
    match stream.read_headers() {
        Ok(Some(mut msg)) => {
            if msg.payload.is_none() {
                msg.payload = Some(stream);
            }
            Ok(Some(msg))
        }
        Ok(None) => {
            stream.close(false);
            Ok(None)
        }
        Err(err) => {
            stream.close(false);
            Err(err)
        }
    }
}

/// Formats an HTTP 1.1 message header (`vlc_http_msg_format`).
pub fn vlc_http_msg_format(
    msg: &VlcHttpMsg,
    proxied: bool,
    chunked: bool,
) -> VlcResult<String> {
    msg.format_http1(proxied, chunked)
}

/// Parses an HTTP 1.1 message header (`vlc_http_msg_headers`).
pub fn vlc_http_msg_headers(raw: &str) -> VlcResult<VlcHttpMsg> {
    VlcHttpMsg::parse_http1_headers(raw)
}

/// Formats an HTTP 2.0 HEADERS frame (`vlc_http_msg_h2_frame`).
pub fn vlc_http_msg_h2_frame(
    msg: &VlcHttpMsg,
    stream_id: u32,
    eos: bool,
) -> VlcResult<VlcH2HeaderFrame> {
    msg.to_h2_frame(stream_id, eos)
}

/// Parses an HTTP 2.0 header table (`vlc_http_msg_h2_headers`).
pub fn vlc_http_msg_h2_headers(headers: &[(&str, &str)]) -> VlcResult<VlcHttpMsg> {
    VlcHttpMsg::from_h2_headers(headers)
}

// ---------------------------------------------------------------------------
// Token, quoted-string, comment, agent, and date helpers
// ---------------------------------------------------------------------------

fn vlc_http_istoken(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

fn vlc_http_isctext(b: u8) -> bool {
    b == b'\t'
        || b == b' '
        || (0x21..=0x27).contains(&b)
        || (0x2A..=0x5B).contains(&b)
        || (0x5D..=0x7E).contains(&b)
        || b >= 0x80
}

fn vlc_http_token_length(s: &str) -> usize {
    s.as_bytes()
        .iter()
        .take_while(|&&b| vlc_http_istoken(b))
        .count()
}

fn vlc_http_is_token(s: &str) -> bool {
    let len = vlc_http_token_length(s);
    len > 0 && len == s.len()
}

fn vlc_http_quoted_length(s: &str) -> usize {
    let bytes = s.as_bytes();
    if bytes.first().copied() != Some(b'"') {
        return 0;
    }
    let mut i = 1;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        if c == b'"' {
            return i;
        }
        if c == b'\\' {
            let Some(&q) = bytes.get(i) else {
                return 0;
            };
            i += 1;
            if q < 32 && q != b'\t' {
                return 0;
            }
        }
    }
    0
}

/// Finds the following token in an HTTP header field value (`vlc_http_next_token`).
pub fn vlc_http_next_token(value: &str) -> Option<&str> {
    let pos = value.find([',', '"'])?;
    let mut rest = &value[pos..];
    let mut len = vlc_http_quoted_length(rest);
    if len == 0 && rest.starts_with('"') {
        len = rest.len();
    }
    rest = &rest[len..];
    Some(rest.trim_start_matches(['\t', ' ', ',']))
}

fn vlc_http_get_token<'a>(mut value: &'a str, token: &str) -> Option<&'a str> {
    let length = token.len();
    loop {
        let tok_len = vlc_http_token_length(value);
        if tok_len == length && value[..length].eq_ignore_ascii_case(token) {
            return Some(value);
        }
        value = vlc_http_next_token(value)?;
    }
}

fn vlc_http_get_token_value(value: &str, token: &str) -> Option<String> {
    let found = vlc_http_get_token(value, token)?;
    let tok_len = vlc_http_token_length(found);
    let mut rest = found[tok_len..].trim_start_matches([' ', '\t']);
    rest = rest.strip_prefix('=')?;
    rest = rest.trim_start_matches([' ', '\t']);

    let qlen = vlc_http_quoted_length(rest);
    if qlen < 2 {
        return None;
    }
    let inner = &rest[1..qlen - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(escaped) = chars.next() {
                out.push(escaped);
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn vlc_http_get_param_value(mut value: &str, name: &str) -> Option<String> {
    loop {
        let len = vlc_http_token_length(value);
        if len == 0 {
            return None;
        }
        let after_tok = value[len..].trim_start_matches([' ', '\t']);
        let Some(after_eq) = after_tok.strip_prefix('=') else {
            return None;
        };
        let rhs = after_eq.trim_start_matches([' ', '\t']);

        if len == name.len() && value[..len].eq_ignore_ascii_case(name) {
            if rhs.starts_with('"') {
                return vlc_http_get_token_value(value, name);
            }
            let val_len = vlc_http_token_length(rhs);
            return if val_len > 0 {
                Some(rhs[..val_len].to_owned())
            } else {
                None
            };
        }

        value = vlc_http_next_token(value)?;
    }
}

fn vlc_http_comment_length(s: &str) -> usize {
    let bytes = s.as_bytes();
    if bytes.first().copied() != Some(b'(') {
        return 0;
    }
    let mut i = 1;
    let mut nested = 1usize;
    while nested > 0 {
        let Some(&c) = bytes.get(i) else {
            return 0;
        };
        if c == b')' {
            nested -= 1;
        } else if c == b'(' {
            nested += 1;
        } else if c == b'\\' {
            i += 1;
            let Some(&q) = bytes.get(i) else {
                return 0;
            };
            if q < 32 {
                return 0;
            }
        } else if !vlc_http_isctext(c) {
            return 0;
        }
        i += 1;
    }
    i
}

fn vlc_http_is_agent(mut s: &str) -> bool {
    let Some(&first) = s.as_bytes().first() else {
        return false;
    };
    if !vlc_http_istoken(first) {
        return false;
    }

    loop {
        let mut len = vlc_http_token_length(s);
        if len != 0 {
            if s.as_bytes().get(len) == Some(&b'/') {
                s = &s[len + 1..];
                len = vlc_http_token_length(s);
            }
        } else {
            len = vlc_http_comment_length(s);
        }

        if len == 0 {
            return false;
        }
        s = &s[len..];
        if s.is_empty() {
            return true;
        }
        let trimmed = s.trim_start_matches(['\t', ' ']);
        if trimmed.len() == s.len() {
            return false;
        }
        s = trimmed;
    }
}

/// Parses an RFC 7231 §7.1.1.1 HTTP-date string into a Unix timestamp (`vlc_http_mktime`).
///
/// Accepts IMF-fixdate, obsolete RFC 850, and ANSI C `asctime()` formats.
pub fn vlc_http_mktime(s: &str) -> VlcResult<i64> {
    if let Some((day, mon, year, hour, min, sec)) = parse_imf_fixdate(s)
        .or_else(|| parse_asctime_date(s))
        .or_else(|| parse_rfc850_date(s))
    {
        let month_idx = HTTP_MONTHS
            .iter()
            .position(|&m| m == mon)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid month in HTTP date: {mon:?}")))?
            as u32
            + 1;
        return civil_to_unix_secs(year, month_idx, day, hour, min, sec);
    }
    Err(VlcError::InvalidArg(format!("invalid HTTP date: {s:?}")))
}

/// Formats a Unix timestamp as an RFC 7231 IMF-fixdate string.
pub fn vlc_http_format_time(unix_secs: i64) -> VlcResult<String> {
    let days = unix_secs.div_euclid(86_400);
    let rem = unix_secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;

    let (year, month, day) = civil_from_days(days);
    // 1970-01-01 (day 0) was Thursday (index 4).
    let wday = (days + 4).rem_euclid(7) as usize;
    let mon_name = HTTP_MONTHS[(month - 1) as usize];

    Ok(format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        HTTP_DAYS[wday], day, mon_name, year, hour, min, sec
    ))
}

fn parse_imf_fixdate(s: &str) -> Option<(u32, &str, i64, u32, u32, u32)> {
    // Format: "Sun, 06 Nov 1994 08:49:37 GMT"
    let (wday, rest) = s.split_once(", ")?;
    if wday.len() != 3 {
        return None;
    }
    let mut parts = rest.split_ascii_whitespace();
    let day: u32 = parts.next()?.parse().ok()?;
    let mon = parts.next()?;
    if mon.len() != 3 {
        return None;
    }
    let year: i64 = parts.next()?.parse().ok()?;
    let (hour, min, sec) = parse_hms(parts.next()?)?;
    Some((day, mon, year, hour, min, sec))
}

fn parse_asctime_date(s: &str) -> Option<(u32, &str, i64, u32, u32, u32)> {
    // Format: "Sun Nov  6 08:49:37 1994"
    let mut parts = s.split_ascii_whitespace();
    let wday = parts.next()?;
    if wday.len() != 3 {
        return None;
    }
    let mon = parts.next()?;
    if mon.len() != 3 {
        return None;
    }
    let day: u32 = parts.next()?.parse().ok()?;
    let (hour, min, sec) = parse_hms(parts.next()?)?;
    let year: i64 = parts.next()?.parse().ok()?;
    Some((day, mon, year, hour, min, sec))
}

fn parse_rfc850_date(s: &str) -> Option<(u32, &str, i64, u32, u32, u32)> {
    // Format: "Sunday, 06-Nov-94 08:49:37 GMT"
    let (wday, rest) = s.split_once(", ")?;
    if wday.is_empty() {
        return None;
    }
    let mut parts = rest.split_ascii_whitespace();
    let date_part = parts.next()?;
    let mut dmy = date_part.split('-');
    let day: u32 = dmy.next()?.parse().ok()?;
    let mon = dmy.next()?;
    if mon.len() != 3 {
        return None;
    }
    let yy: i64 = dmy.next()?.parse().ok()?;
    if dmy.next().is_some() || !(0..=99).contains(&yy) {
        return None;
    }
    let year = if yy <= 75 { 2000 + yy } else { 1900 + yy };
    let (hour, min, sec) = parse_hms(parts.next()?)?;
    Some((day, mon, year, hour, min, sec))
}

fn parse_hms(s: &str) -> Option<(u32, u32, u32)> {
    let mut it = s.split(':');
    let hour: u32 = it.next()?.parse().ok()?;
    let min: u32 = it.next()?.parse().ok()?;
    let sec: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() || hour > 23 || min > 59 || sec > 60 {
        return None;
    }
    Some((hour, min, sec))
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Converts a UTC civil date/time to Unix timestamp using Howard Hinnant's algorithm.
fn civil_to_unix_secs(
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    min: u32,
    sec: u32,
) -> VlcResult<i64> {
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return Err(VlcError::InvalidArg("calendar date out of range".to_owned()));
    }
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Ok(days * 86_400 + hour as i64 * 3_600 + min as i64 * 60 + sec as i64)
}

/// Converts days since `1970-01-01` to `(year, month, day)` using Howard Hinnant's algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn current_unix_secs() -> VlcResult<i64> {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| VlcError::Generic("system clock before Unix epoch".to_owned()))?;
    Ok(dur.as_secs() as i64)
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[(triple >> 18) & 0x3F] as char);
        out.push(TABLE[(triple >> 12) & 0x3F] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(triple >> 6) & 0x3F] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[triple & 0x3F] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockStream {
        headers: VecDeque<VlcHttpMsg>,
        frames: VecDeque<VlcFrame>,
        written: Vec<u8>,
        closed_abort: Option<bool>,
    }

    impl VlcHttpStreamOps for MockStream {
        fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>> {
            Ok(self.headers.pop_front())
        }

        fn write(&mut self, data: &[u8], _eos: bool) -> VlcResult<usize> {
            self.written.extend_from_slice(data);
            Ok(data.len())
        }

        fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
            Ok(self.frames.pop_front())
        }

        fn close(&mut self, abort: bool) {
            self.closed_abort = Some(abort);
        }
    }

    #[test]
    fn request_formatting_and_header_folding() {
        let mut req =
            vlc_http_req_create("GET", Some("https"), Some(&vlc_http_authority("::1", 8443)), Some("/index.html"))
                .unwrap();
        assert_eq!(vlc_http_msg_get_authority(&req), Some("[::1]:8443"));
        vlc_http_msg_add_agent(&mut req, "VLC/4.0 (MediaStrike (Rust))").unwrap();
        vlc_http_msg_add_header(&mut req, "Accept", "text/html").unwrap();
        vlc_http_msg_add_header(&mut req, "accept", " application/xhtml+xml\r\n").unwrap();
        vlc_http_msg_add_header(&mut req, "Cookie", "a=1").unwrap();
        vlc_http_msg_add_header(&mut req, "Cookie", "b=2").unwrap();

        assert_eq!(
            vlc_http_msg_get_header(&req, "Accept"),
            Some("text/html, application/xhtml+xml")
        );
        assert_eq!(vlc_http_msg_get_header(&req, "Cookie"), Some("a=1; b=2"));
        assert_eq!(
            vlc_http_msg_get_agent(&req),
            Some("VLC/4.0 (MediaStrike (Rust))")
        );
        assert_eq!(vlc_http_msg_get_size(&req), Some(0));

        let wire = vlc_http_msg_format(&req, true, false).unwrap();
        assert!(wire.starts_with("GET https://[::1]:8443/index.html HTTP/1.1\r\nHost: [::1]:8443\r\n"));
        assert!(wire.ends_with("\r\n\r\n"));
    }

    #[test]
    fn http1_parsing_size_and_auth_challenges() {
        let raw = "HTTP/1.1 401 Unauthorized\r\n\
                   WWW-Authenticate: Basic realm=\"Example \\\"Realm\\\"\", Bearer realm=\"api\", error=\"invalid_token\"\r\n\
                   Content-Length: 42\r\n\
                   X-Multi: hello\r\n\t world\r\n\
                   \r\n";
        let resp = vlc_http_msg_headers(raw).unwrap();
        assert_eq!(vlc_http_msg_get_status(&resp), 401);
        assert_eq!(vlc_http_msg_get_size(&resp), Some(42));
        assert_eq!(
            vlc_http_msg_get_basic_realm(&resp).as_deref(),
            Some("Example \"Realm\"")
        );
        assert!(vlc_http_msg_has_bearer_challenge(&resp, 0));
        assert_eq!(
            vlc_http_msg_get_bearer_param(&resp, 0, "error").as_deref(),
            Some("invalid_token")
        );
        assert_eq!(
            vlc_http_msg_get_header(&resp, "X-Multi"),
            Some("hello  \t world")
        );
    }

    #[test]
    fn http_date_parsing_and_formatting_roundtrip() {
        let imf = "Sun, 06 Nov 1994 08:49:37 GMT";
        let rfc850 = "Sunday, 06-Nov-94 08:49:37 GMT";
        let asctime = "Sun Nov  6 08:49:37 1994";

        let ts = vlc_http_mktime(imf).unwrap();
        assert_eq!(ts, 784_111_777);
        assert_eq!(vlc_http_mktime(rfc850).unwrap(), ts);
        assert_eq!(vlc_http_mktime(asctime).unwrap(), ts);
        assert_eq!(vlc_http_format_time(ts).unwrap(), imf);
    }

    #[test]
    fn h2_conversion_and_continuation_stream_iteration() {
        let info = vlc_http_resp_create(100).unwrap();
        let mut final_resp = vlc_http_resp_create(200).unwrap();
        vlc_http_msg_add_header(&mut final_resp, "Content-Length", "5").unwrap();

        let mut headers = VecDeque::new();
        headers.push_back(info);
        headers.push_back(final_resp);

        let mut frames = VecDeque::new();
        frames.push_back(VlcFrame::new(b"hello".to_vec()));

        let stream = VlcHttpStream::new(Box::new(MockStream {
            headers,
            frames,
            written: Vec::new(),
            closed_abort: None,
        }));

        let initial = vlc_http_msg_get_initial(stream).unwrap().unwrap();
        assert_eq!(vlc_http_msg_get_status(&initial), 100);
        let mut fin = vlc_http_msg_get_final(initial).unwrap();
        assert_eq!(vlc_http_msg_get_status(&fin), 200);
        assert_eq!(vlc_http_msg_read(&mut fin).unwrap().unwrap().data, b"hello");
        assert_eq!(vlc_http_msg_read(&mut fin).unwrap(), None);

        let h2 = vlc_http_msg_h2_frame(&fin, 1, true).unwrap();
        let h2_pairs: Vec<(&str, &str)> = h2
            .headers
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let parsed = vlc_http_msg_h2_headers(&h2_pairs).unwrap();
        assert_eq!(vlc_http_msg_get_status(&parsed), 200);
        assert_eq!(vlc_http_msg_get_size(&parsed), Some(5));
    }
}
