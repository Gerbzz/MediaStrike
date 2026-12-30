//! Pure-Rust port of `videolan/vlc` `modules/access/http/message_test.c`.
//!
//! Upstream file: `modules/access/http/message_test.c`
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! Self-contained port of the HTTP request/response test suite along with the
//! `VlcHttpMsg` / `VlcH2Frame` message model and parser/formatter primitives
//! exercised by `message_test.c`.

use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Upstream module name (`vlc_module_name`).
pub const VLC_MODULE_NAME: &str = "test_http_msg";

/// Default HTTP/2 maximum frame payload size (`VLC_H2_DEFAULT_MAX_FRAME`).
pub const VLC_H2_DEFAULT_MAX_FRAME: u32 = 16_384;

/// Maximum number of headers in an HTTP/2 frame (`VLC_H2_MAX_HEADERS`).
pub const VLC_H2_MAX_HEADERS: usize = 255;

const DAYS_OF_WEEK: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const B64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// HTTP/2 frame representation produced by the `vlc_h2_frame_headers` test hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcH2Frame {
    /// Decoded HTTP message produced by the `message_test.c` mock callback.
    pub message: Option<VlcHttpMsg>,
}

/// Pure-Rust representation of `struct vlc_http_msg`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpMsg {
    status: i16,
    method: Option<String>,
    scheme: Option<String>,
    authority: Option<String>,
    path: Option<String>,
    headers: Vec<(String, String)>,
}

impl VlcHttpMsg {
    /// Creates an HTTP request (`vlc_http_req_create`).
    pub fn req_create(
        method: &str,
        scheme: Option<&str>,
        authority: Option<&str>,
        path: Option<&str>,
    ) -> Self {
        Self {
            status: -1,
            method: Some(method.to_string()),
            scheme: scheme.map(str::to_string),
            authority: authority.map(str::to_string),
            path: path.map(str::to_string),
            headers: Vec::new(),
        }
    }

    /// Creates an HTTP response (`vlc_http_resp_create`).
    pub fn resp_create(status: u16) -> VlcResult<Self> {
        if status >= 1000 {
            return Err(VlcError::InvalidArg(format!(
                "invalid HTTP status code {status}"
            )));
        }
        Ok(Self {
            status: status as i16,
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
        })
    }

    fn find_header_index(&self, name: &str) -> Option<usize> {
        self.headers
            .iter()
            .position(|(k, _)| k.eq_ignore_ascii_case(name))
    }

    /// Adds or folds an HTTP header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: &str, raw_value: &str) -> VlcResult<()> {
        if !vlc_http_is_token(name) {
            return Err(VlcError::InvalidArg(format!(
                "invalid HTTP header name: {name:?}"
            )));
        }

        // IETF RFC7230 §3.2.4: replace CR/LF with SP and strip leading/trailing OWS.
        let normalized: String = raw_value
            .chars()
            .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
            .collect();
        let trimmed = normalized.trim_matches(|c| c == ' ' || c == '\t');

        if let Some(idx) = self.find_header_index(name) {
            if !name.eq_ignore_ascii_case("Set-Cookie") {
                let sep = if name.eq_ignore_ascii_case("Cookie") {
                    ';'
                } else {
                    ','
                };
                let existing = &mut self.headers[idx].1;
                existing.push(sep);
                existing.push(' ');
                existing.push_str(trimmed);
                return Ok(());
            }
        }

        self.headers.push((name.to_string(), trimmed.to_string()));
        Ok(())
    }

    /// Looks up a header field value case-insensitively (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.find_header_index(name)
            .map(|idx| self.headers[idx].1.as_str())
    }

    /// Returns the status code, or a negative value for requests (`vlc_http_msg_get_status`).
    pub fn get_status(&self) -> i32 {
        i32::from(self.status)
    }

    /// Returns the request method, or `None` for responses (`vlc_http_msg_get_method`).
    pub fn get_method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// Returns the request scheme (`vlc_http_msg_get_scheme`).
    pub fn get_scheme(&self) -> Option<&str> {
        self.scheme.as_deref()
    }

    /// Returns the request authority (`vlc_http_msg_get_authority`).
    pub fn get_authority(&self) -> Option<&str> {
        self.authority.as_deref()
    }

    /// Returns the request path (`vlc_http_msg_get_path`).
    pub fn get_path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Returns the payload size in bytes, or `None` if unknown (`vlc_http_msg_get_size`).
    pub fn get_size(&self) -> Option<u64> {
        if self.status >= 0
            && ((self.status / 100) == 1
                || self.status == 204
                || self.status == 205
                || self.status == 304)
        {
            return Some(0);
        }

        if self.get_header("Transfer-Encoding").is_some() {
            return None;
        }

        match self.get_header("Content-Length") {
            None => {
                if self.status < 0 {
                    Some(0)
                } else {
                    None
                }
            }
            Some(val) => {
                let digits: String = val
                    .trim_start_matches([' ', '\t'])
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                if digits.is_empty() {
                    None
                } else {
                    digits.parse::<u64>().ok()
                }
            }
        }
    }

    /// Sets the `User-Agent` (request) or `Server` (response) header (`vlc_http_msg_add_agent`).
    pub fn add_agent(&mut self, agent: &str) -> VlcResult<()> {
        if !vlc_http_is_agent(agent) {
            return Err(VlcError::InvalidArg(format!("invalid HTTP agent: {agent:?}")));
        }
        let hname = if self.status < 0 {
            "User-Agent"
        } else {
            "Server"
        };
        self.add_header(hname, agent)
    }

    /// Gets the validated `User-Agent` or `Server` header (`vlc_http_msg_get_agent`).
    pub fn get_agent(&self) -> Option<&str> {
        let hname = if self.status < 0 {
            "User-Agent"
        } else {
            "Server"
        };
        self.get_header(hname).filter(|s| vlc_http_is_agent(s))
    }

    /// Adds a formatted UTC timestamp header (`vlc_http_msg_add_time`).
    pub fn add_time(&mut self, hname: &str, timestamp: i64) -> VlcResult<()> {
        let formatted = format_http_time(timestamp)?;
        self.add_header(hname, &formatted)
    }

    /// Adds a `Date` header with the current UTC time (`vlc_http_msg_add_atime`).
    pub fn add_atime(&mut self) -> VlcResult<()> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| VlcError::Generic(e.to_string()))?
            .as_secs() as i64;
        self.add_time("Date", now)
    }

    /// Parses a timestamp header field (`vlc_http_msg_get_time`).
    pub fn get_time(&self, name: &str) -> Option<i64> {
        self.get_header(name).and_then(vlc_http_mktime)
    }

    /// Gets message `Date` timestamp (`vlc_http_msg_get_atime`).
    pub fn get_atime(&self) -> Option<i64> {
        self.get_time("Date")
    }

    /// Gets resource `Last-Modified` timestamp (`vlc_http_msg_get_mtime`).
    pub fn get_mtime(&self) -> Option<i64> {
        self.get_time("Last-Modified")
    }

    /// Gets `Retry-After` timeout in seconds (`vlc_http_msg_get_retry_after`).
    pub fn get_retry_after(&self) -> u64 {
        let Some(s) = self.get_header("Retry-After") else {
            return 0;
        };
        if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(delay) = s.parse::<u64>() {
                return delay;
            }
        }
        if let Some(target) = vlc_http_mktime(s) {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            if target >= now {
                return (target - now) as u64;
            }
        }
        0
    }

    /// Extracts Basic authentication realm from `WWW-Authenticate` (`vlc_http_msg_get_basic_realm`).
    pub fn get_basic_realm(&self) -> Option<String> {
        let auth = self.get_token("WWW-Authenticate", "Basic")?;
        let rest = auth[5..].trim_start_matches(' ');
        vlc_http_get_token_value(rest, "realm")
    }

    /// Extracts a parameter from the `index`-th Bearer challenge (`vlc_http_msg_get_bearer_param`).
    pub fn get_bearer_param(&self, mut index: u32, param: &str) -> Option<String> {
        let mut auth = self.get_token("WWW-Authenticate", "Bearer")?;
        while index > 0 {
            index -= 1;
            let next = vlc_http_next_token(auth)?;
            auth = vlc_http_get_token(next, "Bearer")?;
        }
        let rest = auth["Bearer".len()..].trim_start_matches(' ');
        vlc_http_get_param_value(rest, param)
    }

    /// Adds RFC 7617 Basic authentication credentials (`vlc_http_msg_add_creds_basic`).
    pub fn add_creds_basic(
        &mut self,
        proxy: bool,
        username: &str,
        password: &str,
    ) -> VlcResult<()> {
        for b in username.bytes() {
            if b < 32 || b == 127 || b == b':' {
                return Err(VlcError::InvalidArg(
                    "invalid character in Basic auth username".to_string(),
                ));
            }
        }
        for b in password.bytes() {
            if b < 32 || b == 127 {
                return Err(VlcError::InvalidArg(
                    "invalid character in Basic auth password".to_string(),
                ));
            }
        }

        let combined = format!("{username}:{password}");
        let encoded = b64_encode_binary(combined.as_bytes());
        let hname = if proxy {
            "Proxy-Authorization"
        } else {
            "Authorization"
        };
        self.add_header(hname, &format!("Basic {encoded}"))
    }

    /// Looks up a token inside a header field (`vlc_http_msg_get_token`).
    pub fn get_token(&self, field: &str, token: &str) -> Option<&str> {
        self.get_header(field)
            .and_then(|val| vlc_http_get_token(val, token))
    }

    /// Serializes the message as HTTP/1.1 headers (`vlc_http_msg_format`).
    pub fn format(&self, proxied: bool, chunked: bool) -> String {
        let mut out = String::new();
        if self.status < 0 {
            let method = self.method.as_deref().unwrap_or("");
            let _ = write!(out, "{method} ");
            if proxied {
                let scheme = self.scheme.as_deref().unwrap_or("");
                let auth = self.authority.as_deref().unwrap_or("");
                let _ = write!(out, "{scheme}://{auth}");
            }
            let target = self
                .path
                .as_deref()
                .or(self.authority.as_deref())
                .unwrap_or("");
            let auth = self.authority.as_deref().unwrap_or("");
            let _ = write!(out, "{target} HTTP/1.1\r\nHost: {auth}\r\n");
        } else {
            let _ = write!(out, "HTTP/1.1 {:03} .\r\n", self.status);
        }

        for (k, v) in &self.headers {
            let _ = write!(out, "{k}: {v}\r\n");
        }

        if chunked {
            out.push_str("Transfer-Encoding: chunked\r\n");
        }
        out.push_str("\r\n");
        out
    }

    /// Parses an HTTP/1.x response header block (`vlc_http_msg_headers`).
    pub fn from_http1_headers(raw: &str) -> Option<Self> {
        let first_crlf = raw.find("\r\n")?;
        let status_line = &raw[..first_crlf];
        let code = parse_http1_status_line(status_line)?;
        let mut msg = Self::resp_create(code).ok()?;

        let mut rest = &raw[first_crlf + 2..];
        while rest != "\r\n" {
            let mut search_from = 0usize;
            let eol_offset = loop {
                let rel = rest[search_from..].find("\r\n")?;
                let pos = search_from + rel;
                let next_bytes = &rest.as_bytes()[pos + 2..];
                if matches!(next_bytes.first(), Some(b' ' | b'\t')) {
                    search_from = pos + 2;
                } else {
                    break pos;
                }
            };

            let line = &rest[..eol_offset];
            let colon = line.find(':')?;
            if colon == 0 {
                return None;
            }
            let name = &line[..colon];
            let val = line[colon + 1..].trim_start_matches([' ', '\t']);
            msg.add_header(name, val).ok()?;
            rest = &rest[eol_offset + 2..];
        }

        Some(msg)
    }

    /// Formats an HTTP/2 HEADERS frame via the test hook (`vlc_http_msg_h2_frame`).
    pub fn to_h2_frame(&self, stream_id: u32, eos: bool) -> VlcH2Frame {
        for (k, _) in &self.headers {
            assert!(!k.eq_ignore_ascii_case("Connection"));
            assert!(!k.eq_ignore_ascii_case("Upgrade"));
            assert!(!k.eq_ignore_ascii_case("HTTP2-Settings"));
        }

        let mut pairs: Vec<(&str, String)> = Vec::with_capacity(self.headers.len() + 5);
        if self.status >= 0 {
            assert!(self.status < 1000);
            pairs.push((":status", self.status.to_string()));
        }
        if let Some(m) = &self.method {
            pairs.push((":method", m.clone()));
        }
        if let Some(s) = &self.scheme {
            pairs.push((":scheme", s.clone()));
        }
        if let Some(a) = &self.authority {
            pairs.push((":authority", a.clone()));
        }
        if let Some(p) = &self.path {
            pairs.push((":path", p.clone()));
        }
        for (k, v) in &self.headers {
            pairs.push((k.as_str(), v.clone()));
        }

        let refs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        vlc_h2_frame_headers(stream_id, VLC_H2_DEFAULT_MAX_FRAME, eos, &refs)
    }

    /// Parses an HTTP/2 header table (`vlc_http_msg_h2_headers`).
    pub fn from_h2_headers(headers: &[(&str, &str)]) -> Option<Self> {
        let mut msg = Self::resp_create(0).ok()?;
        let mut has_status = false;

        for &(name, value) in headers {
            if name == ":status" {
                if has_status || msg.status != 0 {
                    return None;
                }
                if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let code: u16 = value.parse().ok()?;
                if code > 999 {
                    return None;
                }
                msg.status = code as i16;
                has_status = true;
                continue;
            }
            if name == ":method" {
                if msg.method.is_some() {
                    return None;
                }
                msg.method = Some(value.to_string());
                msg.status = -1;
                continue;
            }
            if name == ":scheme" {
                if msg.scheme.is_some() {
                    return None;
                }
                msg.scheme = Some(value.to_string());
                continue;
            }
            if name == ":authority" {
                if msg.authority.is_some() {
                    return None;
                }
                msg.authority = Some(value.to_string());
                continue;
            }
            if name == ":path" {
                if msg.path.is_some() {
                    return None;
                }
                msg.path = Some(value.to_string());
                continue;
            }

            msg.add_header(name, value).ok()?;
        }

        // Must be either a request or a response, never both or neither.
        if (msg.status < 0) == msg.method.is_none() {
            return None;
        }
        Some(msg)
    }

    /// Reads payload data (`vlc_http_msg_read`); unattached messages return `None` (EOS).
    pub fn read(&self) -> Option<&[u8]> {
        None
    }
}

fn parse_http1_status_line(line: &str) -> Option<u16> {
    let bytes = line.strip_prefix("HTTP/1.")?.as_bytes();
    if bytes.len() < 7 {
        return None;
    }
    if !bytes[0].is_ascii_digit() || bytes[1] != b' ' {
        return None;
    }
    if !bytes[2..5].iter().all(u8::is_ascii_digit) || bytes[5] != b' ' {
        return None;
    }
    let reason = std::str::from_utf8(&bytes[6..]).ok()?.trim_start_matches(' ');
    if reason.is_empty() {
        return None;
    }
    std::str::from_utf8(&bytes[2..5]).ok()?.parse::<u16>().ok()
}

fn vlc_http_istoken_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

fn vlc_http_isctext_byte(b: u8) -> bool {
    b == b'\t'
        || b == b' '
        || (0x21..=0x27).contains(&b)
        || (0x2A..=0x5B).contains(&b)
        || (0x5D..=0x7E).contains(&b)
        || b >= 0x80
}

fn vlc_http_token_length(s: &str) -> usize {
    s.bytes().take_while(|&b| vlc_http_istoken_byte(b)).count()
}

fn vlc_http_is_token(s: &str) -> bool {
    let len = vlc_http_token_length(s);
    len > 0 && len == s.len()
}

fn vlc_http_quoted_length(s: &str) -> usize {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'"') {
        return 0;
    }
    let mut i = 1usize;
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

/// Finds the following token in an HTTP header field value (`vlc_http_next_token`).
pub fn vlc_http_next_token(value: &str) -> Option<&str> {
    let sep_pos = value.find([',', '"'])?;
    let mut rest = &value[sep_pos..];
    if rest.starts_with('"') {
        let qlen = vlc_http_quoted_length(rest);
        let skip = if qlen == 0 { rest.len() } else { qlen };
        rest = &rest[skip..];
    }
    Some(rest.trim_start_matches(['\t', ' ', ',']))
}

fn vlc_http_get_token<'a>(mut value: &'a str, token: &str) -> Option<&'a str> {
    loop {
        if vlc_http_token_length(value) == token.len()
            && value[..token.len()].eq_ignore_ascii_case(token)
        {
            return Some(value);
        }
        value = vlc_http_next_token(value)?;
    }
}

fn vlc_http_get_token_value(value: &str, token: &str) -> Option<String> {
    let mut v = vlc_http_get_token(value, token)?;
    v = &v[vlc_http_token_length(v)..];
    v = v.trim_start_matches([' ', '\t']);
    v = v.strip_prefix('=')?;
    v = v.trim_start_matches([' ', '\t']);

    let qlen = vlc_http_quoted_length(v);
    if qlen < 2 {
        return None;
    }

    let inner = &v.as_bytes()[1..qlen - 1];
    let mut out = Vec::with_capacity(inner.len());
    let mut i = 0usize;
    while i < inner.len() {
        let mut c = inner[i];
        i += 1;
        if c == b'\\' && i < inner.len() {
            c = inner[i];
            i += 1;
        }
        out.push(c);
    }
    String::from_utf8(out).ok()
}

fn vlc_http_get_param_value(mut value: &str, name: &str) -> Option<String> {
    loop {
        let len = vlc_http_token_length(value);
        let p = value[len..].trim_start_matches([' ', '\t']);
        if len == 0 || !p.starts_with('=') {
            return None;
        }
        let p = p[1..].trim_start_matches([' ', '\t']);
        if len == name.len() && value[..len].eq_ignore_ascii_case(name) {
            if p.starts_with('"') {
                return vlc_http_get_token_value(value, name);
            }
            let plen = vlc_http_token_length(p);
            return if plen > 0 {
                Some(p[..plen].to_string())
            } else {
                None
            };
        }
        value = vlc_http_next_token(value)?;
    }
}

fn vlc_http_comment_length(s: &str) -> usize {
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'(') {
        return 0;
    }
    let mut i = 1usize;
    let mut nested = 1usize;
    while nested > 0 {
        if i >= bytes.len() {
            return 0;
        }
        let c = bytes[i];
        if c == b')' {
            nested -= 1;
            i += 1;
        } else if c == b'(' {
            nested += 1;
            i += 1;
        } else if c == b'\\' {
            i += 1;
            if i >= bytes.len() || bytes[i] < 32 {
                return 0;
            }
            i += 1;
        } else if vlc_http_isctext_byte(c) {
            i += 1;
        } else {
            return 0;
        }
    }
    i
}

fn vlc_http_is_agent(mut s: &str) -> bool {
    let Some(&first) = s.as_bytes().first() else {
        return false;
    };
    if !vlc_http_istoken_byte(first) {
        return false;
    }

    loop {
        let mut l = vlc_http_token_length(s);
        if l != 0 {
            if s.as_bytes().get(l) == Some(&b'/') {
                s = &s[l + 1..];
                l = vlc_http_token_length(s);
            }
        } else {
            l = vlc_http_comment_length(s);
        }

        if l == 0 {
            return false;
        }
        s = &s[l..];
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

fn b64_encode_binary(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(B64_ALPHABET[(triple >> 18) & 0x3F] as char);
        out.push(B64_ALPHABET[(triple >> 12) & 0x3F] as char);
        if chunk.len() > 1 {
            out.push(B64_ALPHABET[(triple >> 6) & 0x3F] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_ALPHABET[triple & 0x3F] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Converts civil Gregorian date (year, 1-based month, 1-based day) to days since Unix epoch.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = m as i64;
    let d = d as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Converts days since Unix epoch to civil Gregorian date `(year, month 1..=12, day 1..=31)`.
fn civil_from_days(z: i64) -> (i64, usize, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (mp + if mp < 10 { 3 } else { -9 }) as usize;
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m, d)
}

fn format_http_time(timestamp: i64) -> VlcResult<String> {
    let days = timestamp.div_euclid(86_400);
    let secs = timestamp.rem_euclid(86_400);
    let wday = (days + 4).rem_euclid(7) as usize;
    let (year, month, day) = civil_from_days(days);
    if !(0..=9999).contains(&year) {
        return Err(VlcError::InvalidArg("year out of HTTP range".to_string()));
    }
    let hour = secs / 3_600;
    let min = (secs % 3_600) / 60;
    let sec = secs % 60;
    Ok(format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        DAYS_OF_WEEK[wday],
        day,
        MONTHS[month - 1],
        year,
        hour,
        min,
        sec
    ))
}

fn parse_hms(s: &str) -> Option<(i64, i64, i64)> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.len() != 2) {
        return None;
    }
    let h: i64 = parts[0].parse().ok()?;
    let m: i64 = parts[1].parse().ok()?;
    let sec: i64 = parts[2].parse().ok()?;
    if !(0..=23).contains(&h) || !(0..=59).contains(&m) || !(0..=60).contains(&sec) {
        return None;
    }
    Some((h, m, sec))
}

/// Parses an HTTP-date string (`vlc_http_mktime`) in IMF-fixdate, RFC 850, or asctime format.
pub fn vlc_http_mktime(s: &str) -> Option<i64> {
    // 1) IMF-fixdate: "Sun, 06 Nov 1994 08:49:37 GMT"
    // 2) RFC 850:     "Sunday, 06-Nov-94 08:49:37 GMT"
    if let Some((wk, rest)) = s.split_once(", ") {
        let tokens: Vec<&str> = rest.split_ascii_whitespace().collect();
        if tokens.len() >= 4 && wk.len() == 3 {
            let day: u32 = tokens[0].parse().ok()?;
            let mon_idx = MONTHS.iter().position(|&m| m == tokens[1])? + 1;
            let year: i64 = tokens[2].parse().ok()?;
            let (h, m, sec) = parse_hms(tokens[3])?;
            if !(1..=31).contains(&day) {
                return None;
            }
            let days = days_from_civil(year, mon_idx as u32, day);
            return Some(days * 86_400 + h * 3_600 + m * 60 + sec);
        } else if tokens.len() >= 2 && tokens[0].contains('-') {
            let date_parts: Vec<&str> = tokens[0].split('-').collect();
            if date_parts.len() == 3 {
                let day: u32 = date_parts[0].parse().ok()?;
                let mon_idx = MONTHS.iter().position(|&m| m == date_parts[1])? + 1;
                let yy: i64 = date_parts[2].parse().ok()?;
                let year = if yy <= 75 { 2000 + yy } else { 1900 + yy };
                let (h, m, sec) = parse_hms(tokens[1])?;
                if !(1..=31).contains(&day) {
                    return None;
                }
                let days = days_from_civil(year, mon_idx as u32, day);
                return Some(days * 86_400 + h * 3_600 + m * 60 + sec);
            }
        }
        return None;
    }

    // 3) ANSI C asctime: "Sun Nov  6 08:49:37 1994"
    let tokens: Vec<&str> = s.split_ascii_whitespace().collect();
    if tokens.len() == 5 && tokens[0].len() == 3 {
        let mon_idx = MONTHS.iter().position(|&m| m == tokens[1])? + 1;
        let day: u32 = tokens[2].parse().ok()?;
        let (h, m, sec) = parse_hms(tokens[3])?;
        let year: i64 = tokens[4].parse().ok()?;
        if !(1..=31).contains(&day) {
            return None;
        }
        let days = days_from_civil(year, mon_idx as u32, day);
        return Some(days * 86_400 + h * 3_600 + m * 60 + sec);
    }

    None
}

/* -------------------------------------------------------------------------- */
/* Ported test assertions and entrypoints from modules/access/http/message_test.c */
/* -------------------------------------------------------------------------- */

/// Verifies a sample GET request message (`check_req`).
pub fn check_req(m: &VlcHttpMsg) {
    assert!(m.get_status() < 0);
    assert_eq!(m.get_method(), Some("GET"));
    assert_eq!(m.get_scheme(), Some("http"));
    assert_eq!(m.get_authority(), Some("www.example.com"));
    assert_eq!(m.get_path(), Some("/"));
    assert_eq!(m.get_size(), Some(0));

    assert_eq!(m.get_header("Cache-Control"), Some("no-cache"));
    assert_eq!(m.get_header("Custom-Key"), Some("custom-value"));
    assert_eq!(m.get_header("Date"), None);
}

/// Verifies a sample 200 OK response message (`check_resp`).
pub fn check_resp(m: &VlcHttpMsg) {
    assert_eq!(m.get_status(), 200);
    assert_eq!(m.get_method(), None);
    assert_eq!(m.get_scheme(), None);
    assert_eq!(m.get_authority(), None);
    assert_eq!(m.get_path(), None);

    assert_eq!(m.get_header("Cache-Control"), Some("private"));
    assert_eq!(m.get_header("Date"), Some("Mon, 21 Oct 2013 20:13:22 GMT"));
    assert_eq!(m.get_header("Location"), Some("https://www.example.com"));
    assert_eq!(m.get_header("Content-Encoding"), Some("gzip"));
    assert_eq!(
        m.get_header("Set-Cookie"),
        Some("foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1")
    );
    assert_eq!(m.get_header("Custom-Key"), None);
}

/// Verifies a sample CONNECT request message (`check_connect`).
pub fn check_connect(m: &VlcHttpMsg) {
    assert!(m.get_status() < 0);
    assert_eq!(m.get_method(), Some("CONNECT"));
    assert_eq!(m.get_scheme(), None);
    assert_eq!(m.get_authority(), Some("www.example.com"));
    assert_eq!(m.get_path(), None);

    assert_eq!(m.get_header("Custom-Key"), None);
}

/// Exercises HTTP/1.1 formatting/parsing and HTTP/2 frame conversion (`check_msg`).
pub fn check_msg(msg: VlcHttpMsg, cb: fn(&VlcHttpMsg)) {
    cb(&msg);

    let m1 = msg.format(false, true);
    let out = VlcHttpMsg::from_http1_headers(&m1);
    if msg.get_status() >= 0 {
        let parsed = out.expect("HTTP/1.1 response must parse");
        cb(&parsed);
    }

    let h2 = msg.to_h2_frame(1, true);
    let out_h2 = h2.message.expect("HTTP/2 headers frame must parse");
    cb(&out_h2);
    assert!(out_h2.read().is_none());

    cb(&msg);
}

/// Parses a date string via `Date`, `Last-Modified`, and `Retry-After` headers (`parse_date`).
pub fn parse_date(s: &str) -> i64 {
    let mut m = VlcHttpMsg::req_create("GET", Some("http"), Some("www.example.com"), Some("/"));
    assert!(m.add_header("Date", s).is_ok());
    let t1 = m.get_atime();
    assert!(m.add_header("Last-Modified", s).is_ok());
    let t2 = m.get_mtime();
    assert_eq!(m.get_retry_after(), 0);
    assert!(m.add_header("Retry-After", s).is_ok());
    let _ = m.get_retry_after();

    assert_eq!(t1, t2);
    t1.unwrap_or(-1)
}

/// Checks `WWW-Authenticate` Basic realm extraction (`check_realm`).
pub fn check_realm<'a>(line: &str, realm: Option<&'a str>) -> Option<&'a str> {
    let mut m = VlcHttpMsg::resp_create(401).expect("valid 401 status");
    assert!(m.add_header("WWW-Authenticate", line).is_ok());
    let value = m.get_basic_realm();
    assert_eq!(value.as_deref(), realm);
    realm
}

/// Checks `WWW-Authenticate` Bearer challenge parameter extraction (`check_bearer`).
pub fn check_bearer<'a>(
    line: &str,
    index: u32,
    param: &str,
    expected: Option<&'a str>,
) -> Option<&'a str> {
    let mut m = VlcHttpMsg::resp_create(401).expect("valid 401 status");
    assert!(m.add_header("WWW-Authenticate", line).is_ok());
    let value = m.get_bearer_param(index, param);
    assert_eq!(value.as_deref(), expected);
    expected
}

/// Mock callback for `to_h2_frame` (`vlc_h2_frame_headers` in `message_test.c`).
pub fn vlc_h2_frame_headers(
    id: u32,
    mtu: u32,
    eos: bool,
    headers: &[(&str, &str)],
) -> VlcH2Frame {
    assert_eq!(id, 1);
    assert_eq!(mtu, VLC_H2_DEFAULT_MAX_FRAME);
    assert!(eos);
    assert!(headers.len() <= VLC_H2_MAX_HEADERS);

    VlcH2Frame {
        message: VlcHttpMsg::from_h2_headers(headers),
    }
}

/// Runs the complete `message_test.c` `main()` test sequence.
pub fn run_message_tests() {
    // Formatting and parsing
    let mut m = VlcHttpMsg::req_create("GET", Some("http"), Some("www.example.com"), Some("/"));
    assert!(m.add_header("Cache-Control", "no-cache").is_ok());
    assert!(m.add_header("Custom-Key", "custom-value").is_ok());
    check_msg(m, check_req);

    let mut m = VlcHttpMsg::resp_create(200).expect("valid 200 status");
    assert!(m.add_header("cache-control", "private").is_ok());
    assert!(m.add_header("date", "Mon, 21 Oct 2013 20:13:22 GMT").is_ok());
    assert!(m.add_header("location", "https://www.example.com").is_ok());
    assert!(m.add_header("content-encoding", "gzip").is_ok());
    let cookie = format!(
        "foo={}; max-age={}; version={}",
        "ASDJKHQKBZXOQWEOPIUAXQWEOIU", 3600u32, 1u32
    );
    assert!(m.add_header("set-cookie", &cookie).is_ok());
    check_msg(m, check_resp);

    let m = VlcHttpMsg::req_create("CONNECT", None, Some("www.example.com"), None);
    check_msg(m, check_connect);

    // Date helpers
    assert_eq!(parse_date("Sun, 06 Nov 1994 08:49:37 GMT"), 784_111_777);
    assert_eq!(parse_date("Sunday, 06-Nov-94 08:49:37 GMT"), 784_111_777);
    assert_eq!(parse_date("Sun Nov  6 08:49:37 1994"), 784_111_777);
    assert_eq!(parse_date("Sunday, 06-Nov-14 08:49:37 GMT"), 1_415_263_777);
    assert_eq!(parse_date("Sun, 06 Bug 1994 08:49:37 GMT"), -1);
    assert_eq!(parse_date("bogus"), -1);

    // Auth helpers
    assert_eq!(check_realm("Basic realm=\"kingdom\"", Some("kingdom")), Some("kingdom"));
    assert_eq!(check_realm("BaSiC REALM= \"kingdom\"", Some("kingdom")), Some("kingdom"));
    assert_eq!(check_realm("basic Realm\t=\"kingdom\"", Some("kingdom")), Some("kingdom"));
    assert_eq!(check_realm("Digest realm=\"kingdom", None), None);
    assert_eq!(
        check_realm("Basic charset=\"utf-8\", realm=\"kingdom\"", Some("kingdom")),
        Some("kingdom")
    );
    assert_eq!(
        check_realm(
            "Basic realm=\"Realm is \\\"Hello world!\\\"\"",
            Some("Realm is \"Hello world!\"")
        ),
        Some("Realm is \"Hello world!\"")
    );
    assert_eq!(check_realm("Basic", None), None);

    assert_eq!(
        check_bearer(
            "Bearer realm=\"media\", scope=\"read write\"",
            0,
            "scope",
            Some("read write")
        ),
        Some("read write")
    );
    assert_eq!(
        check_bearer("Bearer scope=video", 0, "scope", Some("video")),
        Some("video")
    );
    assert_eq!(
        check_bearer("Bearer scope=\"video\", Basic realm=\"kingdom\"", 0, "realm", None),
        None
    );
    assert_eq!(
        check_bearer(
            "Bearer realm=\"a\", Bearer realm=\"b\", scope=\"s\"",
            0,
            "scope",
            None
        ),
        None
    );
    assert_eq!(
        check_bearer(
            "Bearer realm=\"a\", Bearer realm=\"b\", scope=\"s\"",
            1,
            "realm",
            Some("b")
        ),
        Some("b")
    );
    assert_eq!(
        check_bearer(
            "Bearer realm=\"a\", Bearer realm=\"b\", scope=\"s\"",
            1,
            "scope",
            Some("s")
        ),
        Some("s")
    );
    assert_eq!(check_bearer("Bearer realm=\"a\"", 1, "realm", None), None);
    assert_eq!(check_bearer("Basic realm=\"kingdom\"", 0, "realm", None), None);

    // Agents, timestamps, Basic creds, folding, tokens, cookies
    let mut m = VlcHttpMsg::req_create("PRI", Some("https"), Some("*"), None);

    assert!(m.add_agent("Foo").is_ok());
    assert!(m.add_agent("Foo/1.0").is_ok());
    assert!(m.add_agent("Foo/1.0 (Hello world) Bar/2.3").is_ok());
    assert!(m.add_agent("Foo/1.0 (compatible (\\(!))").is_ok());

    assert!(m.add_atime().is_ok());
    let t = m.get_atime().expect("Date header must parse");
    assert!(m.add_time("Last-Modified", t).is_ok());
    assert_eq!(Some(t), m.get_mtime());

    assert!(m.add_creds_basic(false, "Aladdin", "open sesame").is_ok());
    assert!(m.add_creds_basic(true, "test", "123£").is_ok());
    assert_eq!(
        m.get_header("Authorization"),
        Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==")
    );
    assert_eq!(
        m.get_header("Proxy-Authorization"),
        Some("Basic dGVzdDoxMjPCow==")
    );

    assert!(m.add_header("Content-Length", "1234").is_ok());
    assert_eq!(m.get_size(), Some(1234));

    // Folding
    assert!(m.add_header("X-Folded", "Hello\n\tworld!").is_ok());
    assert_eq!(m.get_header("x-folded"), Some("Hello \tworld!"));

    assert!(m.add_header("TE", "gzip").is_ok());
    assert!(m.add_header("TE", "deflate").is_ok());
    assert!(m.add_header("Pragma", " features=\"broadcast,playlist\"").is_ok());
    assert!(m.add_header("Pragma", " client-id=123456789 ").is_ok());
    assert!(m.add_header("Pragma", "evulz=\"foo \\\"\\ bar\"").is_ok());
    assert!(m.add_header("Pragma", "no-cache ").is_ok());

    assert_eq!(m.get_header("TE"), Some("gzip, deflate"));
    assert!(m.get_token("TE", "gzip").is_some_and(|s| s.starts_with("gzip")));
    assert!(m
        .get_token("TE", "deflate")
        .is_some_and(|s| s.starts_with("deflate")));
    assert!(m.get_token("TE", "compress").is_none());
    assert!(m.get_token("TE", "zip").is_none());
    assert!(m.get_token("TE", "late").is_none());
    assert!(m.get_token("Accept-Encoding", "gzip").is_none());
    assert!(m
        .get_token("Pragma", "features")
        .is_some_and(|s| s.starts_with("features=\"")));
    assert!(m.get_token("Pragma", "broadcast").is_none());
    assert!(m.get_token("Pragma", "playlist").is_none());
    assert!(m
        .get_token("Pragma", "client-id")
        .is_some_and(|s| s.starts_with("client-id=")));
    assert!(m.get_token("Pragma", "123456789").is_none());
    assert_eq!(m.get_token("Pragma", "no-cache"), Some("no-cache"));

    assert!(m.add_header("Cookie", "a=1").is_ok());
    assert!(m.add_header("Cookie", "b=2").is_ok());
    assert_eq!(m.get_header("Cookie"), Some("a=1; b=2"));

    // Error cases
    assert!(m.add_header("/naughty", "header").is_err());
    assert!(m.add_header("", "void").is_err());

    assert!(m.add_agent("").is_err());
    assert!(m.add_agent("/1.0").is_err());
    assert!(m.add_agent("Bad/1.0\"").is_err());
    assert!(m.add_agent("Bad/1.0 (\\)").is_err());
    assert!(m.add_agent("Bad/1.0 (\\\x08)").is_err());
    assert!(m.add_agent("Bad/1.0 \"Evil\"").is_err());
    assert!(m.add_agent("(Hello world)").is_err());

    assert!(m.add_creds_basic(false, "User:name", "12345").is_err());
    assert!(m.add_creds_basic(false, "Alice\nand\nbob", "").is_err());
    assert!(m.add_creds_basic(false, "john", "asdfg\x7f").is_err());

    let bad1 = [
        (":status", "200"),
        (":status", "200"),
        ("Server", "BigBad/1.0"),
    ];
    assert!(VlcHttpMsg::from_h2_headers(&bad1).is_none());

    // HTTP 1.x parser error cases
    assert!(VlcHttpMsg::from_http1_headers("").is_none());
    assert!(VlcHttpMsg::from_http1_headers("\r\n").is_none());
    assert!(VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK").is_none());
    assert!(VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK\r\nH: V\r\n").is_none());
    assert!(VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK\r\n:status: 200\r\n\r\n").is_none());
    assert!(
        VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK\r\n/naughty: invalid\r\n\r\n").is_none()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_message_test_suite() {
        run_message_tests();
    }

    #[test]
    fn test_date_parsing_formats_and_errors() {
        assert_eq!(parse_date("Sun, 06 Nov 1994 08:49:37 GMT"), 784_111_777);
        assert_eq!(parse_date("Sunday, 06-Nov-94 08:49:37 GMT"), 784_111_777);
        assert_eq!(parse_date("Sun Nov  6 08:49:37 1994"), 784_111_777);
        assert_eq!(parse_date("Sunday, 06-Nov-14 08:49:37 GMT"), 1_415_263_777);
        assert_eq!(parse_date("Sun, 06 Bug 1994 08:49:37 GMT"), -1);
        assert_eq!(parse_date("bogus"), -1);
    }

    #[test]
    fn test_auth_realm_bearer_and_basic_creds() {
        assert_eq!(
            check_realm(
                "Basic realm=\"Realm is \\\"Hello world!\\\"\"",
                Some("Realm is \"Hello world!\"")
            ),
            Some("Realm is \"Hello world!\"")
        );
        assert_eq!(
            check_bearer(
                "Bearer realm=\"a\", Bearer realm=\"b\", scope=\"s\"",
                1,
                "scope",
                Some("s")
            ),
            Some("s")
        );

        let mut m = VlcHttpMsg::req_create("GET", Some("https"), Some("example.com"), Some("/"));
        assert!(m.add_creds_basic(false, "Aladdin", "open sesame").is_ok());
        assert!(m.add_creds_basic(true, "test", "123£").is_ok());
        assert_eq!(
            m.get_header("Authorization"),
            Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==")
        );
        assert_eq!(
            m.get_header("Proxy-Authorization"),
            Some("Basic dGVzdDoxMjPCow==")
        );
    }

    #[test]
    fn test_obs_fold_and_http1_parse_rejections() {
        let folded = "HTTP/1.1 200 OK\r\nX-Test: one\r\n\ttwo\r\n\r\n";
        let parsed = VlcHttpMsg::from_http1_headers(folded).expect("obs-fold should parse");
        assert_eq!(parsed.get_status(), 200);
        assert_eq!(parsed.get_header("x-test"), Some("one  \ttwo"));

        assert!(VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK\r\n").is_none());
        assert!(VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK\r\nH: V\r\n").is_none());
        assert!(VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK\r\n:status: 200\r\n\r\n").is_none());
        assert!(VlcHttpMsg::from_http1_headers("HTTP/1.1 200 OK\r\n/naughty: x\r\n\r\n").is_none());
    }
}
