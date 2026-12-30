//! Pure-Rust port of `videolan/vlc` `modules/access/http/message.c` (HTTP request/response).
//!
//! Upstream source: `modules/access/http/message.c`
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Default HTTP/2 maximum frame payload size (`VLC_H2_DEFAULT_MAX_FRAME`).
pub const VLC_H2_DEFAULT_MAX_FRAME: usize = 16384;

static VLC_HTTP_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
static VLC_HTTP_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// HTTP stream callbacks (`struct vlc_http_stream` / `struct vlc_http_stream_cbs`).
///
/// Represents the underlying transport stream attached to an HTTP message.
pub trait VlcHttpStream {
    /// Reads the next message header from the stream (`vlc_http_stream_read_headers`).
    fn read_headers(&mut self) -> VlcResult<Option<VlcHttpMsg>>;

    /// Writes payload bytes to the stream (`vlc_http_stream_write`).
    fn write(&mut self, data: &[u8], eos: bool) -> VlcResult<usize>;

    /// Reads the next payload frame (`vlc_http_stream_read`).
    ///
    /// Returns `Ok(None)` on end-of-stream and `Err(_)` on fatal stream error
    /// (corresponding to `vlc_http_error` in C).
    fn read(&mut self) -> VlcResult<Option<VlcFrame>>;

    /// Closes the stream (`vlc_http_stream_close`).
    fn close(&mut self, abort: bool);
}

/// Cookie jar interface (`struct vlc_http_cookie_jar_t`).
pub trait VlcHttpCookieJar {
    /// Stores a `Set-Cookie` header value for `(host, path)`.
    fn store(&mut self, set_cookie: &str, host: &str, path: &str);

    /// Fetches the formatted `Cookie` header value for `(secure, host, path)`.
    fn fetch(&self, secure: bool, host: &str, path: &str) -> Option<String>;
}

/// Serialized HTTP/2 HEADERS frame representation (`struct vlc_h2_frame`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcH2Frame {
    pub stream_id: u32,
    pub max_frame_size: usize,
    pub eos: bool,
    pub headers: Vec<(String, String)>,
}

/// HTTP request or response message (`struct vlc_http_msg`).
pub struct VlcHttpMsg {
    status: i16,
    method: Option<String>,
    scheme: Option<String>,
    authority: Option<String>,
    path: Option<String>,
    headers: Vec<(String, String)>,
    payload: Option<Box<dyn VlcHttpStream>>,
}

impl fmt::Debug for VlcHttpMsg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpMsg")
            .field("status", &self.status)
            .field("method", &self.method)
            .field("scheme", &self.scheme)
            .field("authority", &self.authority)
            .field("path", &self.path)
            .field("headers", &self.headers)
            .field("has_payload", &self.payload.is_some())
            .finish()
    }
}

impl Drop for VlcHttpMsg {
    fn drop(&mut self) {
        if let Some(mut payload) = self.payload.take() {
            payload.close(false);
        }
    }
}

impl VlcHttpMsg {
    /// Creates an HTTP request (`vlc_http_req_create`).
    pub fn new_request(
        method: &str,
        scheme: Option<&str>,
        authority: Option<&str>,
        path: Option<&str>,
    ) -> VlcResult<Self> {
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
            return Err(VlcError::InvalidArg(format!(
                "HTTP status code out of range: {status}"
            )));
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

    fn find_header(&self, name: &str) -> Option<usize> {
        self.headers
            .iter()
            .position(|(k, _)| k.eq_ignore_ascii_case(name))
    }

    /// Adds or folds an HTTP header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: &str, value: &str) -> VlcResult<()> {
        if !vlc_http_is_token(name) {
            return Err(VlcError::InvalidArg(format!(
                "invalid HTTP header field name: {name:?}"
            )));
        }

        // IETF RFC 7230 §3.2.4: replace CR/LF with space and trim leading/trailing OWS.
        let mut sanitized = String::with_capacity(value.len());
        for ch in value.chars() {
            if ch == '\r' || ch == '\n' {
                sanitized.push(' ');
            } else {
                sanitized.push(ch);
            }
        }
        let clean = sanitized.trim_matches(|c| c == ' ' || c == '\t');

        // Fold identically named header field values, except Set-Cookie;
        // Cookie uses ';' instead of ','.
        if !name.eq_ignore_ascii_case("Set-Cookie") {
            if let Some(idx) = self.find_header(name) {
                let sep = if name.eq_ignore_ascii_case("Cookie") {
                    ';'
                } else {
                    ','
                };
                self.headers[idx].1.push(sep);
                self.headers[idx].1.push(' ');
                self.headers[idx].1.push_str(clean);
                return Ok(());
            }
        }

        self.headers.push((name.to_owned(), clean.to_owned()));
        Ok(())
    }

    /// Looks up a header field case-insensitively (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.find_header(name).map(|i| self.headers[i].1.as_str())
    }

    /// Returns all header `(name, value)` pairs.
    pub fn headers(&self) -> &[(String, String)] {
        &self.headers
    }

    /// Gets the response status code, or `< 0` for requests (`vlc_http_msg_get_status`).
    pub fn get_status(&self) -> i16 {
        self.status
    }

    /// Gets the request method, or `None` if response (`vlc_http_msg_get_method`).
    pub fn get_method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// Gets the request scheme (`vlc_http_msg_get_scheme`).
    pub fn get_scheme(&self) -> Option<&str> {
        self.scheme.as_deref()
    }

    /// Gets the request authority (`vlc_http_msg_get_authority`).
    pub fn get_authority(&self) -> Option<&str> {
        self.authority.as_deref()
    }

    /// Gets the request path (`vlc_http_msg_get_path`).
    pub fn get_path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Attaches an HTTP payload stream (`vlc_http_msg_attach`).
    pub fn attach(&mut self, stream: Box<dyn VlcHttpStream>) -> VlcResult<()> {
        if self.payload.is_some() {
            return Err(VlcError::InvalidArg(
                "HTTP message already has an attached stream".to_owned(),
            ));
        }
        self.payload = Some(stream);
        Ok(())
    }

    /// Discards current headers and reads the next header set on the stream (`vlc_http_msg_iterate`).
    pub fn iterate(mut self) -> VlcResult<Option<Self>> {
        let Some(mut stream) = self.payload.take() else {
            return Ok(None);
        };
        match stream.read_headers() {
            Ok(Some(next)) => {
                // Ownership of the underlying protocol stream transfers with `next`;
                // do not close `stream` when `self` is dropped.
                Ok(Some(next))
            }
            Ok(None) => {
                stream.close(false);
                Ok(None)
            }
            Err(e) => {
                stream.close(false);
                Err(e)
            }
        }
    }

    /// Reads a payload data frame (`vlc_http_msg_read`).
    pub fn read(&mut self) -> VlcResult<Option<VlcFrame>> {
        match self.payload.as_mut() {
            Some(stream) => stream.read(),
            None => Ok(None),
        }
    }

    /// Writes payload frames to the message stream (`vlc_http_msg_write`).
    pub fn write(&mut self, blocks: &[VlcFrame], eos: bool) -> VlcResult<()> {
        let Some(stream) = self.payload.as_mut() else {
            return Err(VlcError::InvalidArg(
                "cannot write to HTTP message without payload stream".to_owned(),
            ));
        };

        if blocks.is_empty() && eos {
            stream.write(&[], true)?;
            return Ok(());
        }

        let last_idx = blocks.len().saturating_sub(1);
        for (idx, block) in blocks.iter().enumerate() {
            let end = eos && idx == last_idx;
            let written = stream.write(&block.data, end)?;
            if written < block.data.len() {
                return Err(VlcError::Io(format!(
                    "short HTTP stream write: {written} < {}",
                    block.data.len()
                )));
            }
        }
        Ok(())
    }

    /// Formats the message header in HTTP/1.1 wire format (`vlc_http_msg_format`).
    pub fn format_http1(&self, proxied: bool, chunked: bool) -> VlcResult<String> {
        use std::fmt::Write as _;

        let mut out = String::new();
        if self.status < 0 {
            let method = self.method.as_deref().ok_or_else(|| {
                VlcError::InvalidArg("HTTP request missing method".to_owned())
            })?;
            let authority = self.authority.as_deref().unwrap_or("");
            let _ = write!(out, "{method} ");
            if proxied {
                let scheme = self.scheme.as_deref().unwrap_or("");
                let _ = write!(out, "{scheme}://{authority}");
            }
            let target = self.path.as_deref().unwrap_or(authority);
            let _ = write!(out, "{target} HTTP/1.1\r\nHost: {authority}\r\n");
        } else {
            let _ = write!(out, "HTTP/1.1 {:03} .\r\n", self.status);
        }

        for (name, val) in &self.headers {
            let _ = write!(out, "{name}: {val}\r\n");
        }

        if chunked {
            out.push_str("Transfer-Encoding: chunked\r\n");
        }

        out.push_str("\r\n");
        Ok(out)
    }

    /// Converts the message into an HTTP/2 HEADERS frame (`vlc_http_msg_h2_frame`).
    pub fn to_h2_frame(&self, stream_id: u32, eos: bool) -> VlcResult<VlcH2Frame> {
        for (name, _) in &self.headers {
            if name.eq_ignore_ascii_case("Connection")
                || name.eq_ignore_ascii_case("Upgrade")
                || name.eq_ignore_ascii_case("HTTP2-Settings")
            {
                return Err(VlcError::InvalidArg(format!(
                    "HTTP/1.x-specific header not allowed in HTTP/2: {name}"
                )));
            }
        }

        let mut headers = Vec::with_capacity(self.headers.len() + 5);
        if self.status >= 0 {
            if self.status >= 1000 {
                return Err(VlcError::InvalidArg(format!(
                    "invalid HTTP status: {}",
                    self.status
                )));
            }
            headers.push((":status".to_owned(), format!("{}", self.status)));
        }
        if let Some(ref method) = self.method {
            headers.push((":method".to_owned(), method.clone()));
        }
        if let Some(ref scheme) = self.scheme {
            headers.push((":scheme".to_owned(), scheme.clone()));
        }
        if let Some(ref authority) = self.authority {
            headers.push((":authority".to_owned(), authority.clone()));
        }
        if let Some(ref path) = self.path {
            headers.push((":path".to_owned(), path.clone()));
        }
        for (k, v) in &self.headers {
            headers.push((k.clone(), v.clone()));
        }

        Ok(VlcH2Frame {
            stream_id,
            max_frame_size: VLC_H2_DEFAULT_MAX_FRAME,
            eos,
            headers,
        })
    }

    /// Finds the first occurrence of `token` in header `field` (`vlc_http_msg_get_token`).
    pub fn get_token(&self, field: &str, token: &str) -> Option<&str> {
        self.get_header(field)
            .and_then(|val| vlc_http_get_token(Some(val), token))
    }

    /// Sets `User-Agent` (request) or `Server` (response) after RFC 7231 validation
    /// (`vlc_http_msg_add_agent`).
    pub fn add_agent(&mut self, agent: &str) -> VlcResult<()> {
        let hname = if self.status < 0 {
            "User-Agent"
        } else {
            "Server"
        };
        if !vlc_http_is_agent(agent) {
            return Err(VlcError::InvalidArg(format!(
                "invalid HTTP user-agent/server value: {agent:?}"
            )));
        }
        self.add_header(hname, agent)
    }

    /// Gets `User-Agent` (request) or `Server` (response) if valid (`vlc_http_msg_get_agent`).
    pub fn get_agent(&self) -> Option<&str> {
        let hname = if self.status < 0 {
            "User-Agent"
        } else {
            "Server"
        };
        self.get_header(hname).filter(|s| vlc_http_is_agent(s))
    }

    /// Formats a UTC Unix timestamp as an IMF-fixdate header (`vlc_http_msg_add_time`).
    pub fn add_time(&mut self, hname: &str, timestamp: i64) -> VlcResult<()> {
        let dt = utc_from_timestamp(timestamp).ok_or_else(|| {
            VlcError::InvalidArg(format!("timestamp out of UTC calendar range: {timestamp}"))
        })?;
        let formatted = format!(
            "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
            VLC_HTTP_DAYS[dt.wday],
            dt.mday,
            VLC_HTTP_MONTHS[dt.mon],
            dt.year,
            dt.hour,
            dt.min,
            dt.sec
        );
        self.add_header(hname, &formatted)
    }

    /// Adds a `Date` header set to the current UTC time (`vlc_http_msg_add_atime`).
    pub fn add_atime(&mut self) -> VlcResult<()> {
        let now = current_unix_timestamp();
        self.add_time("Date", now)
    }

    /// Parses an HTTP-date header field (`vlc_http_msg_get_time`).
    pub fn get_time(&self, name: &str) -> VlcResult<i64> {
        let s = self
            .get_header(name)
            .ok_or_else(|| VlcError::NotFound(format!("missing header: {name}")))?;
        vlc_http_mktime(s)
    }

    /// Gets the `Date` header timestamp (`vlc_http_msg_get_atime`).
    pub fn get_atime(&self) -> VlcResult<i64> {
        self.get_time("Date")
    }

    /// Gets the `Last-Modified` header timestamp (`vlc_http_msg_get_mtime`).
    pub fn get_mtime(&self) -> VlcResult<i64> {
        self.get_time("Last-Modified")
    }

    /// Gets `Retry-After` delay in seconds relative to `now` (`vlc_http_msg_get_retry_after`).
    pub fn get_retry_after_at(&self, now: i64) -> u64 {
        let Some(s) = self.get_header("Retry-After") else {
            return 0;
        };
        if let Ok(delay) = s.parse::<u64>() {
            return delay;
        }
        if let Ok(target) = vlc_http_mktime(s) {
            if target >= now {
                return (target - now) as u64;
            }
        }
        0
    }

    /// Gets `Retry-After` delay in seconds relative to current time (`vlc_http_msg_get_retry_after`).
    pub fn get_retry_after(&self) -> u64 {
        self.get_retry_after_at(current_unix_timestamp())
    }

    /// Determines payload length per RFC 7230 §3.3.3 (`vlc_http_msg_get_size`).
    ///
    /// Returns `None` when the length is unknown or invalid (C `(uintmax_t)-1`).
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

        cl.trim().parse::<u64>().ok()
    }

    /// Stores all `Set-Cookie` headers into `jar` (`vlc_http_msg_get_cookies`).
    pub fn get_cookies(&self, jar: &mut dyn VlcHttpCookieJar, host: &str, path: &str) {
        for (name, val) in &self.headers {
            if name.eq_ignore_ascii_case("Set-Cookie") {
                jar.store(val, host, path);
            }
        }
    }

    /// Fetches matching cookies from `jar` and attaches a `Cookie` header (`vlc_http_msg_add_cookies`).
    pub fn add_cookies(&mut self, jar: Option<&dyn VlcHttpCookieJar>) -> VlcResult<()> {
        let (Some(scheme), Some(authority), Some(path)) = (
            self.scheme.as_deref(),
            self.authority.as_deref(),
            self.path.as_deref(),
        ) else {
            return Err(VlcError::InvalidArg(
                "HTTP message missing scheme, authority, or path".to_owned(),
            ));
        };

        let secure = if scheme.eq_ignore_ascii_case("https") {
            true
        } else if scheme.eq_ignore_ascii_case("http") {
            false
        } else {
            return Ok(());
        };

        let Some(jar) = jar else {
            return Ok(());
        };

        let host = if let Some(inner) = authority.strip_prefix('[') {
            inner.split(']').next().unwrap_or(inner)
        } else {
            authority.split(':').next().unwrap_or(authority)
        };

        if let Some(cookies) = jar.fetch(secure, host, path) {
            self.add_header("Cookie", &cookies)?;
        }
        Ok(())
    }

    /// Extracts the `realm` parameter from a `Basic` `WWW-Authenticate` challenge (`vlc_http_msg_get_basic_realm`).
    pub fn get_basic_realm(&self) -> Option<String> {
        let auth = self.get_token("WWW-Authenticate", "Basic")?;
        let rest = auth.get(5..)?.trim_start_matches(' ');
        vlc_http_get_token_value(rest, "realm")
    }

    fn get_bearer(&self, mut index: u32) -> Option<&str> {
        let mut auth = self.get_token("WWW-Authenticate", "Bearer");
        while let Some(a) = auth {
            if index == 0 {
                return Some(a);
            }
            index -= 1;
            auth = vlc_http_next_token(a).and_then(|next| vlc_http_get_token(Some(next), "Bearer"));
        }
        None
    }

    /// Returns whether the `index`-th `Bearer` challenge exists (`vlc_http_msg_has_bearer_challenge`).
    pub fn has_bearer_challenge(&self, index: u32) -> bool {
        self.get_bearer(index).is_some()
    }

    /// Extracts `param` from the `index`-th `Bearer` challenge (`vlc_http_msg_get_bearer_param`).
    pub fn get_bearer_param(&self, index: u32, param: &str) -> Option<String> {
        let auth = self.get_bearer(index)?;
        let rest = auth.get("Bearer".len()..)?.trim_start_matches(' ');
        vlc_http_get_param_value(rest, param)
    }

    /// Adds RFC 7617 HTTP Basic credentials (`vlc_http_msg_add_creds_basic`).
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

        let raw = format!("{username}:{password}");
        let token = b64_encode(raw.as_bytes());
        let hname = if proxy {
            "Proxy-Authorization"
        } else {
            "Authorization"
        };
        self.add_header(hname, &format!("Basic {token}"))
    }
}

// ---------------------------------------------------------------------------
// C-style public API wrappers matching modules/access/http/message.h
// ---------------------------------------------------------------------------

pub fn vlc_http_req_create(
    method: &str,
    scheme: Option<&str>,
    authority: Option<&str>,
    path: Option<&str>,
) -> VlcResult<VlcHttpMsg> {
    VlcHttpMsg::new_request(method, scheme, authority, path)
}

pub fn vlc_http_resp_create(status: u16) -> VlcResult<VlcHttpMsg> {
    VlcHttpMsg::new_response(status)
}

pub fn vlc_http_msg_destroy(msg: VlcHttpMsg) {
    drop(msg);
}

pub fn vlc_http_msg_add_header(msg: &mut VlcHttpMsg, name: &str, value: &str) -> VlcResult<()> {
    msg.add_header(name, value)
}

pub fn vlc_http_msg_get_header<'a>(msg: &'a VlcHttpMsg, name: &str) -> Option<&'a str> {
    msg.get_header(name)
}

pub fn vlc_http_msg_get_status(msg: &VlcHttpMsg) -> i16 {
    msg.get_status()
}

pub fn vlc_http_msg_get_method(msg: &VlcHttpMsg) -> Option<&str> {
    msg.get_method()
}

pub fn vlc_http_msg_get_scheme(msg: &VlcHttpMsg) -> Option<&str> {
    msg.get_scheme()
}

pub fn vlc_http_msg_get_authority(msg: &VlcHttpMsg) -> Option<&str> {
    msg.get_authority()
}

pub fn vlc_http_msg_get_path(msg: &VlcHttpMsg) -> Option<&str> {
    msg.get_path()
}

pub fn vlc_http_msg_attach(msg: &mut VlcHttpMsg, stream: Box<dyn VlcHttpStream>) -> VlcResult<()> {
    msg.attach(stream)
}

pub fn vlc_http_msg_iterate(msg: VlcHttpMsg) -> VlcResult<Option<VlcHttpMsg>> {
    msg.iterate()
}

pub fn vlc_http_msg_get_initial(mut stream: Box<dyn VlcHttpStream>) -> VlcResult<Option<VlcHttpMsg>> {
    match stream.read_headers() {
        Ok(Some(msg)) => Ok(Some(msg)),
        Ok(None) => {
            stream.close(false);
            Ok(None)
        }
        Err(e) => {
            stream.close(false);
            Err(e)
        }
    }
}

pub fn vlc_http_msg_get_final(mut msg: Option<VlcHttpMsg>) -> VlcResult<Option<VlcHttpMsg>> {
    while let Some(current) = msg {
        if (current.get_status() / 100) == 1 {
            msg = current.iterate()?;
        } else {
            return Ok(Some(current));
        }
    }
    Ok(None)
}

pub fn vlc_http_msg_read(msg: &mut VlcHttpMsg) -> VlcResult<Option<VlcFrame>> {
    msg.read()
}

pub fn vlc_http_msg_write(msg: &mut VlcHttpMsg, blocks: &[VlcFrame], eos: bool) -> VlcResult<()> {
    msg.write(blocks, eos)
}

pub fn vlc_http_msg_format(msg: &VlcHttpMsg, proxied: bool, chunked: bool) -> VlcResult<String> {
    msg.format_http1(proxied, chunked)
}

/// Parses an HTTP/1.x response header block (`vlc_http_msg_headers`).
pub fn vlc_http_msg_headers(msg: &str) -> VlcResult<VlcHttpMsg> {
    let first_crlf = msg
        .find("\r\n")
        .ok_or_else(|| VlcError::InvalidArg("missing CRLF in HTTP header block".to_owned()))?;
    let status_line = &msg[..first_crlf];
    let code = parse_http1_status_line(status_line)?;
    let mut m = VlcHttpMsg::new_response(code)?;

    let mut rest = &msg[first_crlf..];
    while rest.get(2..) != Some("\r\n") {
        let after_crlf = rest.get(2..).ok_or_else(|| {
            VlcError::InvalidArg("unterminated HTTP header block".to_owned())
        })?;

        let mut search_from = 0;
        let eol = loop {
            let rel = after_crlf[search_from..].find("\r\n").ok_or_else(|| {
                VlcError::InvalidArg("unterminated HTTP header line".to_owned())
            })?;
            let pos = search_from + rel;
            // Deal with legacy obs-fold (multi-line header)
            if matches!(after_crlf.as_bytes().get(pos + 2), Some(b' ' | b'\t')) {
                search_from = pos + 2;
            } else {
                break pos;
            }
        };

        let line = &after_crlf[..eol];
        let colon = line.find(':').ok_or_else(|| {
            VlcError::InvalidArg(format!("HTTP header missing colon: {line:?}"))
        })?;
        if colon == 0 {
            return Err(VlcError::InvalidArg(format!(
                "empty HTTP header name in line: {line:?}"
            )));
        }

        let name = &line[..colon];
        let val = line[colon + 1..].trim_start_matches([' ', '\t']);
        m.add_header(name, val)?;

        rest = &after_crlf[eol..];
    }

    Ok(m)
}

pub fn vlc_http_msg_h2_frame(msg: &VlcHttpMsg, stream_id: u32, eos: bool) -> VlcResult<VlcH2Frame> {
    msg.to_h2_frame(stream_id, eos)
}

/// Parses an HTTP/2 header table (`vlc_http_msg_h2_headers`).
pub fn vlc_http_msg_h2_headers(hdrs: &[(&str, &str)]) -> VlcResult<VlcHttpMsg> {
    let mut m = VlcHttpMsg::new_response(0)?;

    for &(name, value) in hdrs {
        // HPACK always returns lower-case names.
        match name {
            ":status" => {
                if m.status != 0 || value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(VlcError::InvalidArg(format!("invalid :status {value:?}")));
                }
                let status: u16 = value
                    .parse()
                    .map_err(|_| VlcError::InvalidArg(format!("invalid :status {value:?}")))?;
                if status > 999 {
                    return Err(VlcError::InvalidArg(format!(":status out of range: {status}")));
                }
                m.status = status as i16;
            }
            ":method" => {
                if m.method.is_some() {
                    return Err(VlcError::InvalidArg("duplicate :method pseudo-header".to_owned()));
                }
                m.method = Some(value.to_owned());
                m.status = -1;
            }
            ":scheme" => {
                if m.scheme.is_some() {
                    return Err(VlcError::InvalidArg("duplicate :scheme pseudo-header".to_owned()));
                }
                m.scheme = Some(value.to_owned());
            }
            ":authority" => {
                if m.authority.is_some() {
                    return Err(VlcError::InvalidArg(
                        "duplicate :authority pseudo-header".to_owned(),
                    ));
                }
                m.authority = Some(value.to_owned());
            }
            ":path" => {
                if m.path.is_some() {
                    return Err(VlcError::InvalidArg("duplicate :path pseudo-header".to_owned()));
                }
                m.path = Some(value.to_owned());
            }
            _ => {
                m.add_header(name, value)?;
            }
        }
    }

    if (m.status < 0) == m.method.is_none() {
        return Err(VlcError::InvalidArg(
            "HTTP/2 headers must describe either a request or a response".to_owned(),
        ));
    }

    Ok(m)
}

/// Formats an authority string, bracketing IPv6 literals and appending `:port` if non-zero
/// (`vlc_http_authority`).
pub fn vlc_http_authority(host: &str, port: u32) -> String {
    let brackets = host.contains(':');
    match (brackets, port != 0) {
        (false, false) => host.to_owned(),
        (true, false) => format!("[{host}]"),
        (false, true) => format!("{host}:{port}"),
        (true, true) => format!("[{host}]:{port}"),
    }
}

/// Advances to the next token in a comma-separated HTTP header value (`vlc_http_next_token`).
pub fn vlc_http_next_token(value: &str) -> Option<&str> {
    let pos = value.find([',', '"'])?;
    let mut rest = &value[pos..];
    if rest.starts_with('"') {
        let len = vlc_http_quoted_length(rest.as_bytes());
        let advance = if len == 0 { rest.len() } else { len };
        rest = &rest[advance..];
    }
    Some(rest.trim_start_matches(['\t', ' ', ',']))
}

pub fn vlc_http_msg_get_token<'a>(
    msg: &'a VlcHttpMsg,
    field: &str,
    token: &str,
) -> Option<&'a str> {
    msg.get_token(field, token)
}

pub fn vlc_http_msg_add_agent(msg: &mut VlcHttpMsg, agent: &str) -> VlcResult<()> {
    msg.add_agent(agent)
}

pub fn vlc_http_msg_get_agent(msg: &VlcHttpMsg) -> Option<&str> {
    msg.get_agent()
}

pub fn vlc_http_msg_add_time(msg: &mut VlcHttpMsg, hname: &str, timestamp: i64) -> VlcResult<()> {
    msg.add_time(hname, timestamp)
}

pub fn vlc_http_msg_add_atime(msg: &mut VlcHttpMsg) -> VlcResult<()> {
    msg.add_atime()
}

pub fn vlc_http_msg_get_time(msg: &VlcHttpMsg, name: &str) -> VlcResult<i64> {
    msg.get_time(name)
}

pub fn vlc_http_msg_get_atime(msg: &VlcHttpMsg) -> VlcResult<i64> {
    msg.get_atime()
}

pub fn vlc_http_msg_get_mtime(msg: &VlcHttpMsg) -> VlcResult<i64> {
    msg.get_mtime()
}

pub fn vlc_http_msg_get_retry_after(msg: &VlcHttpMsg) -> u64 {
    msg.get_retry_after()
}

pub fn vlc_http_msg_get_size(msg: &VlcHttpMsg) -> Option<u64> {
    msg.get_size()
}

pub fn vlc_http_msg_get_cookies(
    msg: &VlcHttpMsg,
    jar: &mut dyn VlcHttpCookieJar,
    host: &str,
    path: &str,
) {
    msg.get_cookies(jar, host, path);
}

pub fn vlc_http_msg_add_cookies(
    msg: &mut VlcHttpMsg,
    jar: Option<&dyn VlcHttpCookieJar>,
) -> VlcResult<()> {
    msg.add_cookies(jar)
}

pub fn vlc_http_msg_get_basic_realm(msg: &VlcHttpMsg) -> Option<String> {
    msg.get_basic_realm()
}

pub fn vlc_http_msg_has_bearer_challenge(msg: &VlcHttpMsg, index: u32) -> bool {
    msg.has_bearer_challenge(index)
}

pub fn vlc_http_msg_get_bearer_param(
    msg: &VlcHttpMsg,
    index: u32,
    param: &str,
) -> Option<String> {
    msg.get_bearer_param(index, param)
}

pub fn vlc_http_msg_add_creds_basic(
    msg: &mut VlcHttpMsg,
    proxy: bool,
    username: &str,
    password: &str,
) -> VlcResult<()> {
    msg.add_creds_basic(proxy, username, password)
}

/// Parses an RFC 7231 §7.1.1.1 HTTP-date string into a UTC Unix timestamp (`vlc_http_mktime`).
pub fn vlc_http_mktime(s: &str) -> VlcResult<i64> {
    if let Some((mday, mon_str, year, hour, min, sec)) = parse_imf_fixdate(s)
        .or_else(|| parse_asctime_date(s))
        .or_else(|| parse_rfc850_date(s))
    {
        if let Some(mon_idx) = VLC_HTTP_MONTHS.iter().position(|&m| m == mon_str) {
            if let Some(ts) = timestamp_from_utc(year, mon_idx, mday, hour, min, sec) {
                return Ok(ts);
            }
        }
    }

    Err(VlcError::InvalidArg(format!("invalid HTTP-date: {s:?}")))
}

// ---------------------------------------------------------------------------
// Internal token / quoted-string / comment / date / base64 helpers
// ---------------------------------------------------------------------------

fn vlc_http_istoken(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c)
}

fn vlc_http_isctext(c: u8) -> bool {
    c == b'\t'
        || c == b' '
        || (0x21..=0x27).contains(&c)
        || (0x2A..=0x5B).contains(&c)
        || (0x5D..=0x7E).contains(&c)
        || c >= 0x80
}

fn vlc_http_token_length(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|&&b| vlc_http_istoken(b)).count()
}

fn vlc_http_quoted_length(bytes: &[u8]) -> usize {
    if bytes.first() != Some(&b'"') {
        return 0;
    }

    let mut i = 1;
    while i < bytes.len() {
        let c = bytes[i];
        i += 1;
        if c == b'\\' {
            if i >= bytes.len() {
                return 0;
            }
            let q = bytes[i];
            i += 1;
            if q < 32 && q != b'\t' {
                return 0;
            }
        } else if c == b'"' {
            return i;
        }
    }
    0
}

fn vlc_http_is_token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(vlc_http_istoken)
}

fn vlc_http_get_token<'a>(mut value: Option<&'a str>, token: &str) -> Option<&'a str> {
    while let Some(v) = value {
        let len = vlc_http_token_length(v.as_bytes());
        if len == token.len()
            && v.as_bytes()[..len].eq_ignore_ascii_case(token.as_bytes())
        {
            return Some(v);
        }
        value = vlc_http_next_token(v);
    }
    None
}

fn vlc_http_get_token_value(value: &str, token: &str) -> Option<String> {
    let v = vlc_http_get_token(Some(value), token)?;
    let tlen = vlc_http_token_length(v.as_bytes());
    let rest = v[tlen..].trim_start_matches([' ', '\t']);
    let rest = rest.strip_prefix('=')?;
    let rest = rest.trim_start_matches([' ', '\t']);

    let qlen = vlc_http_quoted_length(rest.as_bytes());
    if qlen < 2 {
        return None;
    }

    let inner = &rest.as_bytes()[1..qlen - 1];
    let mut out = Vec::with_capacity(inner.len());
    let mut i = 0;
    while i < inner.len() {
        let mut c = inner[i];
        i += 1;
        if c == b'\\' && i < inner.len() {
            c = inner[i];
            i += 1;
        }
        out.push(c);
    }
    Some(
        String::from_utf8(out)
            .unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()),
    )
}

fn vlc_http_get_param_value(mut value: &str, name: &str) -> Option<String> {
    loop {
        let len = vlc_http_token_length(value.as_bytes());
        let p = value[len..].trim_start_matches([' ', '\t']);
        if len == 0 || !p.starts_with('=') {
            return None;
        }
        let p = p[1..].trim_start_matches([' ', '\t']);

        if len == name.len()
            && value.as_bytes()[..len].eq_ignore_ascii_case(name.as_bytes())
        {
            if p.starts_with('"') {
                return vlc_http_get_token_value(value, name);
            }
            let vlen = vlc_http_token_length(p.as_bytes());
            return (vlen > 0).then(|| p[..vlen].to_owned());
        }

        match vlc_http_next_token(value) {
            Some(next) => value = next,
            None => return None,
        }
    }
}

fn vlc_http_comment_length(bytes: &[u8]) -> usize {
    if bytes.first() != Some(&b'(') {
        return 0;
    }

    let mut i = 1;
    let mut nested = 1usize;
    while nested > 0 {
        if i >= bytes.len() {
            return 0;
        }
        let c = bytes[i];
        if c == b')' {
            nested -= 1;
        } else if c == b'(' {
            nested += 1;
        } else if c == b'\\' {
            i += 1;
            if i >= bytes.len() || bytes[i] < 32 {
                return 0;
            }
        } else if !vlc_http_isctext(c) {
            return 0;
        }
        i += 1;
    }
    i
}

fn vlc_http_is_agent(s: &str) -> bool {
    let mut b = s.as_bytes();
    if b.is_empty() || !vlc_http_istoken(b[0]) {
        return false;
    }

    loop {
        let mut l = vlc_http_token_length(b);
        if l != 0 {
            if b.get(l) == Some(&b'/') {
                b = &b[l + 1..];
                l = vlc_http_token_length(b);
            }
        } else {
            l = vlc_http_comment_length(b);
        }

        if l == 0 {
            break;
        }
        b = &b[l..];
        if b.is_empty() {
            return true;
        }

        let rws = b.iter().take_while(|&&c| c == b'\t' || c == b' ').count();
        if rws == 0 {
            break;
        }
        b = &b[rws..];
    }

    false
}

fn parse_http1_status_line(line: &str) -> VlcResult<u16> {
    let rest = line.strip_prefix("HTTP/1.").ok_or_else(|| {
        VlcError::InvalidArg(format!("unsupported HTTP status line: {line:?}"))
    })?;
    let mut bytes = rest.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_digit() {
        return Err(VlcError::InvalidArg(format!(
            "invalid HTTP/1.x minor version: {line:?}"
        )));
    }
    bytes = &bytes[1..];

    let sp = bytes.iter().take_while(|&&b| b == b' ' || b == b'\t').count();
    if sp == 0 {
        return Err(VlcError::InvalidArg(format!(
            "missing space before status code: {line:?}"
        )));
    }
    bytes = &bytes[sp..];

    let digits_len = bytes
        .iter()
        .take(3)
        .take_while(|&&b| b.is_ascii_digit())
        .count();
    if digits_len == 0 {
        return Err(VlcError::InvalidArg(format!(
            "missing HTTP status code: {line:?}"
        )));
    }
    if bytes.get(digits_len).is_some_and(|b| b.is_ascii_digit()) {
        return Err(VlcError::InvalidArg(format!(
            "HTTP status code exceeds 3 digits: {line:?}"
        )));
    }

    let code_str = std::str::from_utf8(&bytes[..digits_len])
        .map_err(|_| VlcError::InvalidArg("non-UTF8 status code".to_owned()))?;
    code_str
        .parse::<u16>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid status code: {code_str:?}")))
}

fn take_uint(s: &str, max_digits: usize) -> Option<(i32, &str)> {
    let bytes = s.as_bytes();
    let n = bytes
        .iter()
        .take(max_digits)
        .take_while(|&&b| b.is_ascii_digit())
        .count();
    if n == 0 {
        return None;
    }
    let val = s[..n].parse::<i32>().ok()?;
    Some((val, &s[n..]))
}

fn skip_ws(s: &str) -> &str {
    s.trim_start_matches([' ', '\t'])
}

fn parse_hms(s: &str) -> Option<(i32, i32, i32, &str)> {
    let (hour, s) = take_uint(skip_ws(s), 2)?;
    let s = s.strip_prefix(':')?;
    let (min, s) = take_uint(skip_ws(s), 2)?;
    let s = s.strip_prefix(':')?;
    let (sec, s) = take_uint(skip_ws(s), 2)?;
    Some((hour, min, sec, s))
}

/// IMF-fixdate: `"Sun, 06 Nov 1994 08:49:37 GMT"`
fn parse_imf_fixdate(s: &str) -> Option<(i32, &str, i32, i32, i32, i32)> {
    if s.len() < 5 || !s.is_char_boundary(3) {
        return None;
    }
    let rest = s[3..].strip_prefix(',')?;
    let (mday, rest) = take_uint(skip_ws(rest), 2)?;
    let rest = skip_ws(rest);
    if rest.len() < 3 || !rest.is_char_boundary(3) {
        return None;
    }
    let (mon, rest) = rest.split_at(3);
    let (year, rest) = take_uint(skip_ws(rest), 4)?;
    let (hour, min, sec, _) = parse_hms(rest)?;
    Some((mday, mon, year, hour, min, sec))
}

/// ANSI C `asctime()`: `"Sun Nov  6 08:49:37 1994"`
fn parse_asctime_date(s: &str) -> Option<(i32, &str, i32, i32, i32, i32)> {
    let rest = s.split_whitespace().next()?;
    if rest.len() > 3 {
        return None;
    }
    let after_wday = skip_ws(s.get(rest.len()..)?);
    if after_wday.len() < 3 || !after_wday.is_char_boundary(3) {
        return None;
    }
    let (mon, after_mon) = after_wday.split_at(3);
    let (mday, after_day) = take_uint(skip_ws(after_mon), 2)?;
    let (hour, min, sec, after_hms) = parse_hms(after_day)?;
    let (year, _) = take_uint(skip_ws(after_hms), 4)?;
    Some((mday, mon, year, hour, min, sec))
}

/// RFC 850 obsolete format: `"Sunday, 06-Nov-94 08:49:37 GMT"`
fn parse_rfc850_date(s: &str) -> Option<(i32, &str, i32, i32, i32, i32)> {
    let comma = s.find(',')?;
    if comma == 0 {
        return None;
    }
    let rest = &s[comma + 1..];
    let (mday, rest) = take_uint(skip_ws(rest), 2)?;
    let rest = rest.strip_prefix('-')?;
    if rest.len() < 3 || !rest.is_char_boundary(3) {
        return None;
    }
    let (mon, rest) = rest.split_at(3);
    let rest = rest.strip_prefix('-')?;
    let (yy, rest) = take_uint(skip_ws(rest), 2)?;
    let year = if yy <= 75 { 2000 + yy } else { 1900 + yy };
    let (hour, min, sec, _) = parse_hms(rest)?;
    Some((mday, mon, year, hour, min, sec))
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct UtcDateTime {
    year: i64,
    mon: usize,
    mday: u32,
    wday: usize,
    hour: u32,
    min: u32,
    sec: u32,
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i64, mon_0_11: usize) -> u32 {
    match mon_0_11 {
        0 | 2 | 4 | 6 | 7 | 9 | 11 => 31,
        3 | 5 | 8 | 10 => 30,
        1 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = if m > 2 { m as i64 - 3 } else { m as i64 + 9 };
    let doy = (153 * m_adj + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

fn timestamp_from_utc(
    year: i32,
    mon_0_11: usize,
    mday: i32,
    hour: i32,
    min: i32,
    sec: i32,
) -> Option<i64> {
    if mon_0_11 >= 12 || !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=60).contains(&sec)
    {
        return None;
    }
    let max_day = days_in_month(year as i64, mon_0_11) as i32;
    if !(1..=max_day).contains(&mday) {
        return None;
    }
    let days = days_from_civil(year as i64, mon_0_11 as u32 + 1, mday as u32);
    days.checked_mul(86400)?
        .checked_add(hour as i64 * 3600 + min as i64 * 60 + sec as i64)
}

fn utc_from_timestamp(ts: i64) -> Option<UtcDateTime> {
    let days = ts.div_euclid(86400);
    let rem = ts.rem_euclid(86400);
    let (year, m, d) = civil_from_days(days);
    let wday = (days + 4).rem_euclid(7) as usize;
    Some(UtcDateTime {
        year,
        mon: (m - 1) as usize,
        mday: d,
        wday,
        hour: (rem / 3600) as u32,
        min: ((rem % 3600) / 60) as u32,
        sec: (rem % 60) as u32,
    })
}

fn current_unix_timestamp() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;

        out.push(TABLE[b0 >> 2] as char);
        out.push(TABLE[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((b1 & 0x0F) << 2) | (b2 >> 6)] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[b2 & 0x3F] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_headers_folding_and_formatting() {
        let mut req = vlc_http_req_create("GET", Some("https"), Some("example.com"), Some("/index.html"))
            .unwrap();
        req.add_header("Accept", " text/html \r\n").unwrap();
        req.add_header("accept", "application/xhtml+xml").unwrap();
        req.add_header("Cookie", "a=1").unwrap();
        req.add_header("cookie", "b=2").unwrap();
        req.add_header("Set-Cookie", "s1=1").unwrap();
        req.add_header("Set-Cookie", "s2=2").unwrap();

        assert_eq!(req.get_header("Accept"), Some("text/html, application/xhtml+xml"));
        assert_eq!(req.get_header("Cookie"), Some("a=1; b=2"));
        assert_eq!(req.get_header("Set-Cookie"), Some("s1=1"));
        assert_eq!(req.get_size(), Some(0));

        let wire = req.format_http1(false, false).unwrap();
        assert!(wire.starts_with("GET /index.html HTTP/1.1\r\nHost: example.com\r\n"));
        assert!(wire.ends_with("\r\n\r\n"));
        assert!(req.add_header("Bad Name", "val").is_err());
    }

    #[test]
    fn test_http1_parse_and_obs_fold_and_size() {
        let raw = "HTTP/1.1 200 OK\r\nContent-Length: 42\r\nX-Multi: foo\r\n\tbar\r\n\r\n";
        let resp = vlc_http_msg_headers(raw).unwrap();
        assert_eq!(resp.get_status(), 200);
        assert_eq!(resp.get_size(), Some(42));
        assert_eq!(resp.get_header("x-multi"), Some("foo  \tbar"));

        let no_content = vlc_http_resp_create(204).unwrap();
        assert_eq!(no_content.get_size(), Some(0));
    }

    #[test]
    fn test_h2_roundtrip_and_authority() {
        assert_eq!(vlc_http_authority("example.com", 0), "example.com");
        assert_eq!(vlc_http_authority("example.com", 8080), "example.com:8080");
        assert_eq!(vlc_http_authority("::1", 0), "[::1]");
        assert_eq!(vlc_http_authority("::1", 443), "[::1]:443");

        let mut req =
            vlc_http_req_create("POST", Some("https"), Some("[::1]:443"), Some("/api")).unwrap();
        req.add_header("content-type", "application/json").unwrap();
        let frame = vlc_http_msg_h2_frame(&req, 3, true).unwrap();
        assert_eq!(frame.stream_id, 3);
        assert!(frame.eos);
        assert_eq!(frame.headers[0], (":method".to_owned(), "POST".to_owned()));

        let parsed = vlc_http_msg_h2_headers(&[
            (":status", "206"),
            ("content-length", "1024"),
        ])
        .unwrap();
        assert_eq!(parsed.get_status(), 206);
        assert_eq!(parsed.get_size(), Some(1024));
    }

    #[test]
    fn test_dates_and_retry_after() {
        // RFC 7231 §7.1.1.1 examples representing Sun, 06 Nov 1994 08:49:37 GMT (784111777)
        let expected = 784_111_777;
        assert_eq!(vlc_http_mktime("Sun, 06 Nov 1994 08:49:37 GMT").unwrap(), expected);
        assert_eq!(vlc_http_mktime("Sunday, 06-Nov-94 08:49:37 GMT").unwrap(), expected);
        assert_eq!(vlc_http_mktime("Sun Nov  6 08:49:37 1994").unwrap(), expected);

        let mut resp = vlc_http_resp_create(503).unwrap();
        resp.add_time("Date", expected).unwrap();
        assert_eq!(resp.get_header("Date"), Some("Sun, 06 Nov 1994 08:49:37 GMT"));
        assert_eq!(resp.get_atime().unwrap(), expected);

        resp.add_header("Retry-After", "Sun, 06 Nov 1994 08:50:37 GMT").unwrap();
        assert_eq!(resp.get_retry_after_at(expected), 60);
    }

    #[test]
    fn test_auth_agents_and_tokens() {
        let mut resp = vlc_http_resp_create(401).unwrap();
        resp.add_header(
            "WWW-Authenticate",
            "Basic realm=\"Media\\\"Strike\", Bearer realm=\"api\", error=invalid_token",
        )
        .unwrap();
        assert_eq!(resp.get_basic_realm().as_deref(), Some("Media\"Strike"));
        assert!(resp.has_bearer_challenge(0));
        assert!(!resp.has_bearer_challenge(1));
        assert_eq!(resp.get_bearer_param(0, "realm").as_deref(), Some("api"));
        assert_eq!(resp.get_bearer_param(0, "error").as_deref(), Some("invalid_token"));

        resp.add_agent("VLC/4.0 (Test (Nested))").unwrap();
        assert_eq!(resp.get_agent(), Some("VLC/4.0 (Test (Nested))"));

        let mut req = vlc_http_req_create("GET", Some("https"), Some("h"), Some("/")).unwrap();
        req.add_creds_basic(false, "Aladdin", "open sesame").unwrap();
        assert_eq!(
            req.get_header("Authorization"),
            Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==")
        );
    }
}
