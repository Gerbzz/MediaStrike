//! Pure-Rust port of `videolan/vlc` `modules/access/http/file.c`
//! (and its public interface from `modules/access/http/file.h`).
//!
//! Copyright (C) 2015 Rémi Denis-Courmont (original C implementation)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU Lesser General Public License for more details.

use std::fmt;

use crate::prelude::*;

/// Sentinel byte size used by C `uintmax_t` when size is unknown (`(uintmax_t)-1`).
pub const VLC_HTTP_FILE_SIZE_UNKNOWN: u64 = u64::MAX;

/// Result of reading a data block from an HTTP payload stream (`vlc_http_msg_read`).
#[derive(Debug, Clone, PartialEq)]
pub enum HttpReadResult {
    /// A payload data block was read.
    Block(VlcFrame),
    /// End of stream reached (`NULL` in C).
    Eof,
    /// Fatal transport/stream error (`vlc_http_error` in C).
    Error,
}

/// Abstract payload stream attached to an HTTP message (`struct vlc_http_stream`).
pub trait HttpStream {
    /// Reads the next payload block (`vlc_http_stream_read`).
    fn read_block(&mut self) -> HttpReadResult;
}

/// Abstract HTTP request/response transport (`struct vlc_http_mgr`).
pub trait HttpTransport {
    /// Executes an HTTP request and returns the final non-1xx response headers.
    fn request(
        &mut self,
        secure: bool,
        host: &str,
        port: u16,
        req: &VlcHttpMsg,
    ) -> VlcResult<VlcHttpMsg>;
}

/// HTTP request or response message (`struct vlc_http_msg`).
pub struct VlcHttpMsg {
    status: i32,
    method: Option<String>,
    scheme: Option<String>,
    authority: Option<String>,
    path: Option<String>,
    headers: Vec<(String, String)>,
    payload: Option<Box<dyn HttpStream>>,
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

impl VlcHttpMsg {
    /// Creates an HTTP request message (`vlc_http_req_create`).
    pub fn new_request(
        method: impl Into<String>,
        scheme: Option<&str>,
        authority: Option<&str>,
        path: Option<&str>,
    ) -> Self {
        Self {
            status: -1,
            method: Some(method.into()),
            scheme: scheme.map(str::to_owned),
            authority: authority.map(str::to_owned),
            path: path.map(str::to_owned),
            headers: Vec::new(),
            payload: None,
        }
    }

    /// Creates an HTTP response message (`vlc_http_resp_create`).
    pub fn new_response(status: u16) -> VlcResult<Self> {
        if status >= 1000 {
            return Err(VlcError::InvalidArg(format!("invalid HTTP status {status}")));
        }
        Ok(Self {
            status: i32::from(status),
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
            payload: None,
        })
    }

    /// Attaches a payload stream to this message (`vlc_http_msg_attach`).
    pub fn attach_stream(&mut self, stream: Box<dyn HttpStream>) {
        self.payload = Some(stream);
    }

    /// Returns the status code, or a negative value for requests (`vlc_http_msg_get_status`).
    pub fn status(&self) -> i32 {
        self.status
    }

    /// Returns the request method, if any (`vlc_http_msg_get_method`).
    pub fn method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// Returns the request scheme, if any (`vlc_http_msg_get_scheme`).
    pub fn scheme(&self) -> Option<&str> {
        self.scheme.as_deref()
    }

    /// Returns the request authority, if any (`vlc_http_msg_get_authority`).
    pub fn authority(&self) -> Option<&str> {
        self.authority.as_deref()
    }

    /// Returns the request path, if any (`vlc_http_msg_get_path`).
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Adds or folds an HTTP header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: &str, value: &str) -> VlcResult<()> {
        if !is_http_token_str(name) {
            return Err(VlcError::InvalidArg(format!("invalid header name: {name:?}")));
        }

        let cleaned: String = value
            .chars()
            .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
            .collect();
        let trimmed = cleaned.trim_matches(|c| c == ' ' || c == '\t');

        if !name.eq_ignore_ascii_case("Set-Cookie") {
            if let Some((_, existing)) = self
                .headers
                .iter_mut()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
            {
                let sep = if name.eq_ignore_ascii_case("Cookie") { ';' } else { ',' };
                existing.push(sep);
                existing.push(' ');
                existing.push_str(trimmed);
                return Ok(());
            }
        }

        self.headers.push((name.to_owned(), trimmed.to_owned()));
        Ok(())
    }

    /// Looks up a header value case-insensitively (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Formats a Unix timestamp as an IMF-fixdate header (`vlc_http_msg_add_time`).
    pub fn add_time(&mut self, name: &str, unix_secs: i64) -> VlcResult<()> {
        let formatted = format_http_date(unix_secs)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid timestamp: {unix_secs}")))?;
        self.add_header(name, &formatted)
    }

    /// Extracts the `Last-Modified` timestamp (`vlc_http_msg_get_mtime`).
    pub fn get_mtime(&self) -> Option<i64> {
        self.get_header("Last-Modified").and_then(parse_http_date)
    }

    /// Finds the first occurrence of `token` in header `field` (`vlc_http_msg_get_token`).
    pub fn get_token(&self, field: &str, token: &str) -> Option<&str> {
        let header = self.get_header(field)?;
        http_get_token(header, token)
    }

    /// Determines the entity payload length in bytes (`vlc_http_msg_get_size`).
    pub fn get_size(&self) -> Option<u64> {
        // IETF RFC7230 §3.3.3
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

        match self.get_header("Content-Length") {
            None => {
                if self.status < 0 {
                    Some(0)
                } else {
                    None
                }
            }
            Some(val) => {
                let trimmed = val.trim_start_matches(|c: char| c.is_ascii_whitespace());
                parse_u64_prefix(trimmed).map(|(len, _)| len)
            }
        }
    }

    /// Dequeues the next block of payload data (`vlc_http_msg_read`).
    pub fn read_block(&mut self) -> HttpReadResult {
        match self.payload.as_mut() {
            Some(stream) => stream.read_block(),
            None => HttpReadResult::Eof,
        }
    }
}

/// Base HTTP resource state (`struct vlc_http_resource`).
#[derive(Debug)]
pub struct VlcHttpResource {
    pub response: Option<VlcHttpMsg>,
    pub secure: bool,
    pub negotiate: bool,
    pub failure: bool,
    pub host: String,
    pub port: u16,
    pub authority: String,
    pub path: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub agent: Option<String>,
    pub referrer: Option<String>,
    pub bearer: Option<String>,
}

impl VlcHttpResource {
    /// Initializes an HTTP resource from a URI, optional user agent, and optional referrer
    /// (`vlc_http_res_init`).
    pub fn init(uri: &str, ua: Option<&str>, referrer: Option<&str>) -> VlcResult<Self> {
        let parsed = parse_http_url(uri)?;
        let authority = format_http_authority(&parsed.host, parsed.port);

        Ok(Self {
            response: None,
            secure: parsed.secure,
            negotiate: true,
            failure: false,
            host: parsed.host,
            port: parsed.port,
            authority,
            path: parsed.path,
            username: parsed.username,
            password: parsed.password,
            agent: ua.map(str::to_owned),
            referrer: referrer.map(str::to_owned),
            bearer: None,
        })
    }

    /// Builds a base GET request populated with resource context (`vlc_http_res_req` base).
    fn build_base_request(&self) -> VlcResult<VlcHttpMsg> {
        let scheme = if self.secure { "https" } else { "http" };
        let mut req = VlcHttpMsg::new_request(
            "GET",
            Some(scheme),
            Some(&self.authority),
            Some(&self.path),
        );
        req.add_header("Accept", "*/*")?;

        if self.negotiate {
            req.add_header("Accept-Language", "en_US")?;
        }

        if let (Some(user), Some(pass)) = (&self.username, &self.password) {
            let encoded = base64_encode(format!("{user}:{pass}").as_bytes());
            req.add_header("Authorization", &format!("Basic {encoded}"))?;
        } else if let Some(token) = &self.bearer {
            req.add_header("Authorization", &format!("Bearer {token}"))?;
        }

        if let Some(agent) = &self.agent {
            req.add_header("User-Agent", agent)?;
        }
        if let Some(referrer) = &self.referrer {
            req.add_header("Referer", referrer)?;
        }

        Ok(req)
    }

    /// Returns the MIME content type if the response is 2xx (`vlc_http_res_get_type`).
    pub fn content_type(&self) -> Option<&str> {
        let resp = self.response.as_ref()?;
        let status = resp.status();
        if !(200..300).contains(&status) {
            return None;
        }
        resp.get_header("Content-Type")
    }

    /// Returns a redirection target URL if applicable (`vlc_http_res_get_redirect`).
    pub fn redirect_location(&self) -> Option<String> {
        let resp = self.response.as_ref()?;
        let status = resp.status();
        if status < 0 {
            return None;
        }

        if (status / 100) == 2 && !self.secure {
            if let Some(pragma) = resp.get_header("Pragma") {
                if pragma.eq_ignore_ascii_case("features") {
                    return Some(format!("mmsh://{}{}", self.authority, self.path));
                }
            }
            if resp.get_header("Icy-Name").is_some() || resp.get_header("Icy-Genre").is_some() {
                return Some(format!("icyx://{}{}", self.authority, self.path));
            }
        }

        if status != 201 && (status / 100) != 3 {
            return None;
        }
        if status == 304 || status == 305 || status == 306 {
            return None;
        }

        let location = resp.get_header("Location")?;
        let trimmed = location.split('#').next().unwrap_or(location);
        if trimmed.contains("://") {
            return Some(trimmed.to_owned());
        }

        let scheme = if self.secure { "https" } else { "http" };
        if trimmed.starts_with('/') {
            Some(format!("{scheme}://{}{trimmed}", self.authority))
        } else {
            let base_dir = match self.path.rfind('/') {
                Some(idx) => &self.path[..=idx],
                None => "/",
            };
            Some(format!("{scheme}://{}{base_dir}{trimmed}", self.authority))
        }
    }
}

/// Read-only HTTP file (`struct vlc_http_file`).
#[derive(Debug)]
pub struct VlcHttpFile<T: HttpTransport> {
    resource: VlcHttpResource,
    transport: T,
    offset: u64,
}

impl<T: HttpTransport> VlcHttpFile<T> {
    /// Creates an HTTP read-only file (`vlc_http_file_create`).
    pub fn create(
        transport: T,
        uri: &str,
        ua: Option<&str>,
        referrer: Option<&str>,
    ) -> VlcResult<Self> {
        let resource = VlcHttpResource::init(uri, ua, referrer)?;
        Ok(Self {
            resource,
            transport,
            offset: 0,
        })
    }

    /// Returns the current byte read offset.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Returns a reference to the active HTTP response, if opened.
    pub fn response(&self) -> Option<&VlcHttpMsg> {
        self.resource.response.as_ref()
    }

    /// Returns a reference to the underlying `VlcHttpResource`.
    pub fn resource(&self) -> &VlcHttpResource {
        &self.resource
    }

    /// Formats conditional & range headers for an outgoing request (`vlc_http_file_req`).
    pub fn format_request(&self, req: &mut VlcHttpMsg, offset: u64) -> VlcResult<()> {
        Self::format_request_with_response(self.resource.response.as_ref(), req, offset)
    }

    fn format_request_with_response(
        prev_resp: Option<&VlcHttpMsg>,
        req: &mut VlcHttpMsg,
        offset: u64,
    ) -> VlcResult<()> {
        if let Some(resp) = prev_resp {
            if let Some(etag) = resp.get_header("ETag") {
                // Skip weak mark ("W/") per RFC 7232 §2.3 / VLC file.c
                let strong_or_raw = etag.strip_prefix("W/").unwrap_or(etag);
                req.add_header("If-Match", strong_or_raw)?;
            } else if let Some(mtime) = resp.get_mtime() {
                req.add_time("If-Unmodified-Since", mtime)?;
            }
        }

        let range_val = format!("bytes={offset}-");
        if let Err(err) = req.add_header("Range", &range_val) {
            if offset != 0 {
                return Err(err);
            }
        }

        Ok(())
    }

    /// Validates an incoming HTTP response against the requested byte offset (`vlc_http_file_resp`).
    pub fn validate_response(resp: &VlcHttpMsg, offset: u64) -> VlcResult<()> {
        if resp.status() == 206 {
            let content_range = resp.get_header("Content-Range").ok_or_else(|| {
                VlcError::Io("206 Partial Content missing Content-Range header".to_owned())
            })?;

            // A single range response must start at the requested offset with start <= end.
            let (start, end) = parse_content_range_span(content_range).ok_or_else(|| {
                VlcError::Io(format!("invalid Content-Range header: {content_range:?}"))
            })?;
            if start != offset || start > end {
                return Err(VlcError::Io(format!(
                    "Content-Range {start}-{end} does not match requested offset {offset}"
                )));
            }
        }
        Ok(())
    }

    fn open_at(&mut self, offset: u64) -> VlcResult<VlcHttpMsg> {
        loop {
            let mut req = self.resource.build_base_request()?;
            Self::format_request_with_response(self.resource.response.as_ref(), &mut req, offset)?;

            let resp = self.transport.request(
                self.resource.secure,
                &self.resource.host,
                self.resource.port,
                &req,
            )?;

            let status = resp.status();
            if !(200..599).contains(&status) {
                return Err(VlcError::Io(format!("unexpected HTTP status {status}")));
            }

            if status == 406 && self.resource.negotiate {
                self.resource.negotiate = false;
                continue;
            }

            Self::validate_response(&resp, offset)?;
            return Ok(resp);
        }
    }

    /// Opens the resource if needed and returns its HTTP status code (`vlc_http_file_get_status`).
    pub fn get_status(&mut self) -> Option<i32> {
        if self.resource.response.is_none() {
            if self.resource.failure {
                return None;
            }
            match self.open_at(self.offset) {
                Ok(resp) => self.resource.response = Some(resp),
                Err(_) => {
                    self.resource.failure = true;
                    return None;
                }
            }
        }
        self.resource.response.as_ref().map(VlcHttpMsg::status)
    }

    /// Returns a redirection URL if the response is a redirect (`vlc_http_file_get_redirect`).
    pub fn get_redirect(&mut self) -> Option<String> {
        self.get_status()?;
        self.resource.redirect_location()
    }

    /// Returns the MIME content type if available (`vlc_http_file_get_type`).
    pub fn get_type(&mut self) -> Option<&str> {
        self.get_status()?;
        self.resource.content_type()
    }

    /// Determines the total file size in bytes (`vlc_http_file_get_size`).
    ///
    /// Returns `None` if the size is unknown or the response is an error/redirect.
    pub fn get_size(&mut self) -> Option<u64> {
        let status = self.get_status()?;
        let resp = self.resource.response.as_ref()?;

        if let Some(size) = http_msg_get_file_size(resp) {
            return Some(size);
        }

        if status >= 300 || status == 201 {
            return None;
        }

        // Content-Range is meaningless here (RFC7233 B), fall back to entity body size.
        resp.get_size()
    }

    /// Returns `true` if the remote file supports byte-range seeking (`vlc_http_file_can_seek`).
    pub fn can_seek(&mut self) -> bool {
        if self.get_status().is_none() {
            return false;
        }
        self.resource
            .response
            .as_ref()
            .is_some_and(http_msg_can_seek)
    }

    /// Seeks to `offset` bytes from the start of the file (`vlc_http_file_seek`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let resp = self.open_at(offset)?;
        let status = resp.status();

        if self.resource.response.is_some() {
            // Accept the new response and replace the old one if:
            // - request succeeded and range was accepted (206),
            // - request failed due to out-of-range (416),
            // - request succeeded and seek offset is zero (2xx).
            if status != 206 && status != 416 && (offset != 0 || status >= 300) {
                return Err(VlcError::Io(format!(
                    "seek to offset {offset} rejected with HTTP status {status}"
                )));
            }
        }

        self.resource.response = Some(resp);
        self.offset = offset;
        Ok(())
    }

    fn res_read(&mut self) -> HttpReadResult {
        let Some(status) = self.get_status() else {
            return HttpReadResult::Eof;
        };
        if !(200..300).contains(&status) {
            return HttpReadResult::Eof;
        }
        match self.resource.response.as_mut() {
            Some(resp) => resp.read_block(),
            None => HttpReadResult::Eof,
        }
    }

    /// Reads the next block of data from the file and advances `offset` (`vlc_http_file_read`).
    ///
    /// Automatically resumes via [`Self::seek`] on short responses or stream errors
    /// when the server supports seeking and `offset` has not reached EOF.
    pub fn read(&mut self) -> Option<VlcFrame> {
        let mut block = match self.res_read() {
            HttpReadResult::Block(b) => Some(b),
            HttpReadResult::Eof | HttpReadResult::Error => None,
        };

        let should_resume = if block.is_none() {
            self.resource.response.as_ref().is_some_and(|resp| {
                http_msg_can_seek(resp)
                    && self.offset < http_msg_get_file_size(resp).unwrap_or(VLC_HTTP_FILE_SIZE_UNKNOWN)
            })
        } else {
            false
        };

        if should_resume && self.seek(self.offset).is_ok() {
            block = match self.res_read() {
                HttpReadResult::Block(b) => Some(b),
                HttpReadResult::Eof | HttpReadResult::Error => None,
            };
        }

        if let Some(ref b) = block {
            self.offset = self.offset.saturating_add(b.data.len() as u64);
        }

        block
    }
}

/// Extracts the total file size from a `206` or `416` `Content-Range` header
/// (`vlc_http_msg_get_file_size`).
pub fn http_msg_get_file_size(resp: &VlcHttpMsg) -> Option<u64> {
    let status = resp.status();
    let range = resp.get_header("Content-Range");

    if status == 206 {
        // IETF RFC7233 §4.1
        let range_str = range?;
        let (end, total) = parse_content_range_end_and_total(range_str)?;
        return match total {
            Some(t) => Some(t),
            None => end.checked_add(1),
        };
    }

    if status == 416 {
        // IETF RFC7233 §4.4
        let range_str = range?;
        return parse_unsatisfiable_range_total(range_str);
    }

    None
}

/// Returns `true` if `resp` indicates byte-range seeking support (`vlc_http_msg_can_seek`).
pub fn http_msg_can_seek(resp: &VlcHttpMsg) -> bool {
    let status = resp.status();
    if status == 206 || status == 416 {
        return true;
    }
    resp.get_token("Accept-Ranges", "bytes").is_some()
}

/// Parses `"bytes <start>-<end>"` from a `Content-Range` header.
pub fn parse_content_range_span(header: &str) -> Option<(u64, u64)> {
    let rest = header.strip_prefix("bytes")?;
    let rest = strip_required_ascii_ws(rest)?;
    let (start, rest) = parse_u64_prefix(rest)?;
    let rest = rest.strip_prefix('-')?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (end, _) = parse_u64_prefix(rest)?;
    Some((start, end))
}

/// Parses `"bytes <start>-<end>[/<total>]"` from a 206 `Content-Range` header.
fn parse_content_range_end_and_total(header: &str) -> Option<(u64, Option<u64>)> {
    let rest = header.strip_prefix("bytes")?;
    let rest = strip_required_ascii_ws(rest)?;
    let (_, rest) = parse_u64_prefix(rest)?;
    let rest = rest.strip_prefix('-')?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (end, rest) = parse_u64_prefix(rest)?;

    let total = if let Some(after_slash) = rest.strip_prefix('/') {
        let after_slash = after_slash.trim_start_matches(|c: char| c.is_ascii_whitespace());
        parse_u64_prefix(after_slash).map(|(t, _)| t)
    } else {
        None
    };

    Some((end, total))
}

/// Parses `"bytes */<total>"` from a 416 `Content-Range` header.
pub fn parse_unsatisfiable_range_total(header: &str) -> Option<u64> {
    let rest = header.strip_prefix("bytes")?;
    let rest = strip_required_ascii_ws(rest)?;
    let rest = rest.strip_prefix("*/")?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
    parse_u64_prefix(rest).map(|(total, _)| total)
}

fn strip_required_ascii_ws(s: &str) -> Option<&str> {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.len() == s.len() {
        None
    } else {
        Some(trimmed)
    }
}

fn parse_u64_prefix(s: &str) -> Option<(u64, &str)> {
    let mut end_idx = 0usize;
    let mut val = 0u64;
    for (idx, b) in s.bytes().enumerate() {
        if !b.is_ascii_digit() {
            break;
        }
        let digit = u64::from(b - b'0');
        val = val.checked_mul(10)?.checked_add(digit)?;
        end_idx = idx + 1;
    }
    if end_idx == 0 {
        None
    } else {
        Some((val, &s[end_idx..]))
    }
}

// ---------------------------------------------------------------------------
// HTTP token & header parsing helpers (from modules/access/http/message.c)
// ---------------------------------------------------------------------------

fn is_http_token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

fn is_http_token_str(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(is_http_token_byte)
}

fn http_token_length(s: &str) -> usize {
    s.bytes().take_while(|&b| is_http_token_byte(b)).count()
}

fn http_quoted_length(s: &str) -> usize {
    let bytes = s.as_bytes();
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

fn http_next_token(value: &str) -> Option<&str> {
    let pos = value.find([',', '"'])?;
    let mut rest = &value[pos..];
    if rest.starts_with('"') {
        let qlen = http_quoted_length(rest);
        if qlen == 0 {
            return None;
        }
        rest = &rest[qlen..];
    }
    let trimmed = rest.trim_start_matches(|c| c == '\t' || c == ' ' || c == ',');
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn http_get_token<'a>(mut value: &'a str, token: &str) -> Option<&'a str> {
    if token.is_empty() {
        return None;
    }
    let tlen = token.len();
    loop {
        let len = http_token_length(value);
        if len == tlen && value[..len].eq_ignore_ascii_case(token) {
            return Some(value);
        }
        value = http_next_token(value)?;
    }
}

// ---------------------------------------------------------------------------
// HTTP-date parsing & formatting (RFC 7231 §7.1.1.1)
// ---------------------------------------------------------------------------

const HTTP_DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const HTTP_MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun",
    "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn month_index(mon: &str) -> Option<u32> {
    HTTP_MONTHS
        .iter()
        .position(|&m| m == mon)
        .map(|i| (i as u32) + 1)
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn days_from_civil(year: i64, month: u32, day: u32) -> Option<i64> {
    let max_day = days_in_month(year, month);
    if max_day == 0 || day == 0 || day > max_day {
        return None;
    }
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn civil_from_days(days: i64) -> (i64, u32, u32, usize) {
    let wday = (days + 4).rem_euclid(7) as usize;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year, m as u32, d as u32, wday)
}

/// Formats a Unix timestamp in seconds as an HTTP IMF-fixdate string.
pub fn format_http_date(unix_secs: i64) -> Option<String> {
    let days = unix_secs.div_euclid(86_400);
    let rem = unix_secs.rem_euclid(86_400);
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;
    let (year, month, day, wday) = civil_from_days(days);
    if !(0..=9999).contains(&year) {
        return None;
    }
    Some(format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} GMT",
        HTTP_DAYS[wday],
        day,
        HTTP_MONTHS[(month - 1) as usize],
        year,
        hour,
        min,
        sec
    ))
}

fn parse_hms(s: &str) -> Option<(u32, u32, u32, &str)> {
    let (hh, rest) = parse_u64_prefix(s)?;
    let rest = rest.strip_prefix(':')?;
    let (mm, rest) = parse_u64_prefix(rest)?;
    let rest = rest.strip_prefix(':')?;
    let (ss, rest) = parse_u64_prefix(rest)?;
    if hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    Some((hh as u32, mm as u32, ss as u32, rest))
}

fn parse_imf_fixdate(s: &str) -> Option<i64> {
    let (wday, rest) = s.split_once(", ")?;
    if wday.len() != 3 {
        return None;
    }
    let rest = rest.trim_start_matches(' ');
    let (day, rest) = parse_u64_prefix(rest)?;
    let rest = rest.strip_prefix(' ')?;
    let mon_str = rest.get(..3)?;
    let month = month_index(mon_str)?;
    let rest = rest.get(3..)?.strip_prefix(' ')?;
    let (year, rest) = parse_u64_prefix(rest)?;
    let rest = rest.strip_prefix(' ')?;
    let (hh, mm, ss, _) = parse_hms(rest)?;
    let days = days_from_civil(year as i64, month, day as u32)?;
    Some(days * 86_400 + i64::from(hh) * 3_600 + i64::from(mm) * 60 + i64::from(ss))
}

fn parse_rfc850_date(s: &str) -> Option<i64> {
    let (_, rest) = s.split_once(", ")?;
    let rest = rest.trim_start_matches(' ');
    let (day, rest) = parse_u64_prefix(rest)?;
    let rest = rest.strip_prefix('-')?;
    let mon_str = rest.get(..3)?;
    let month = month_index(mon_str)?;
    let rest = rest.get(3..)?.strip_prefix('-')?;
    let (yy, rest) = parse_u64_prefix(rest)?;
    let rest = rest.strip_prefix(' ')?;
    let (hh, mm, ss, _) = parse_hms(rest)?;
    let year = if yy <= 75 { 2000 + yy } else { 1900 + yy } as i64;
    let days = days_from_civil(year, month, day as u32)?;
    Some(days * 86_400 + i64::from(hh) * 3_600 + i64::from(mm) * 60 + i64::from(ss))
}

fn parse_asctime_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() != 5 {
        return None;
    }
    let month = month_index(parts[1])?;
    let day = parts[2].parse::<u32>().ok()?;
    let (hh, mm, ss, "") = parse_hms(parts[3])? else {
        return None;
    };
    let year = parts[4].parse::<i64>().ok()?;
    let days = days_from_civil(year, month, day)?;
    Some(days * 86_400 + i64::from(hh) * 3_600 + i64::from(mm) * 60 + i64::from(ss))
}

/// Parses an HTTP-date string (IMF-fixdate, RFC 850, or ANSI C `asctime()`).
pub fn parse_http_date(s: &str) -> Option<i64> {
    parse_imf_fixdate(s)
        .or_else(|| parse_rfc850_date(s))
        .or_else(|| parse_asctime_date(s))
}

// ---------------------------------------------------------------------------
// Minimal HTTP URL & authority helpers
// ---------------------------------------------------------------------------

struct ParsedHttpUrl {
    secure: bool,
    host: String,
    port: u16,
    path: String,
    username: Option<String>,
    password: Option<String>,
}

fn format_http_authority(host: &str, port: u16) -> String {
    let bracketed = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    if port != 0 {
        format!("{bracketed}:{port}")
    } else {
        bracketed
    }
}

fn parse_http_url(uri: &str) -> VlcResult<ParsedHttpUrl> {
    let (scheme, rest) = uri
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg(format!("missing scheme in URI: {uri}")))?;

    let secure = if scheme.eq_ignore_ascii_case("https") {
        true
    } else if scheme.eq_ignore_ascii_case("http") {
        false
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported URI scheme: {scheme}"
        )));
    };

    let without_frag = rest.split('#').next().unwrap_or(rest);
    let (authority_part, path_part) = match without_frag.find(['/', '?']) {
        Some(idx) => {
            let (a, p) = without_frag.split_at(idx);
            let p = if p.starts_with('?') {
                format!("/{p}")
            } else {
                p.to_owned()
            };
            (a, p)
        }
        None => (without_frag, "/".to_owned()),
    };

    let (userinfo, hostport) = match authority_part.rsplit_once('@') {
        Some((u, h)) => (Some(u), h),
        None => (None, authority_part),
    };

    let (username, password) = match userinfo {
        Some(ui) => match ui.split_once(':') {
            Some((u, p)) => (Some(u.to_owned()), Some(p.to_owned())),
            None => (Some(ui.to_owned()), None),
        },
        None => (None, None),
    };

    let (host, port) = if let Some(after_open) = hostport.strip_prefix('[') {
        let close = after_open
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg(format!("unclosed IPv6 host in URI: {uri}")))?;
        let h = &after_open[..close];
        let tail = &after_open[close + 1..];
        let port = if let Some(p_str) = tail.strip_prefix(':') {
            if p_str.is_empty() {
                0
            } else {
                p_str
                    .parse::<u16>()
                    .map_err(|_| VlcError::InvalidArg(format!("invalid port in URI: {uri}")))?
            }
        } else if tail.is_empty() {
            0
        } else {
            return Err(VlcError::InvalidArg(format!("invalid host in URI: {uri}")));
        };
        (h.to_owned(), port)
    } else if let Some((h, p_str)) = hostport.rsplit_once(':') {
        let port = if p_str.is_empty() {
            0
        } else {
            p_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port in URI: {uri}")))?
        };
        (h.to_owned(), port)
    } else {
        (hostport.to_owned(), 0)
    };

    if host.is_empty() {
        return Err(VlcError::InvalidArg(format!("empty host in URI: {uri}")));
    }

    Ok(ParsedHttpUrl {
        secure,
        host,
        port,
        path: path_part,
        username,
        password,
    })
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3F) as usize] as char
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

    struct ScriptedStream {
        items: VecDeque<HttpReadResult>,
    }

    impl ScriptedStream {
        fn new(items: Vec<HttpReadResult>) -> Box<Self> {
            Box::new(Self {
                items: items.into_iter().collect(),
            })
        }
    }

    impl HttpStream for ScriptedStream {
        fn read_block(&mut self) -> HttpReadResult {
            self.items.pop_front().unwrap_or(HttpReadResult::Eof)
        }
    }

    type Responder = Box<dyn FnMut(&VlcHttpMsg) -> VlcResult<VlcHttpMsg>>;

    struct MockTransport {
        responder: Responder,
    }

    impl MockTransport {
        fn new(responder: impl FnMut(&VlcHttpMsg) -> VlcResult<VlcHttpMsg> + 'static) -> Self {
            Self {
                responder: Box::new(responder),
            }
        }
    }

    impl HttpTransport for MockTransport {
        fn request(
            &mut self,
            _secure: bool,
            _host: &str,
            _port: u16,
            req: &VlcHttpMsg,
        ) -> VlcResult<VlcHttpMsg> {
            (self.responder)(req)
        }
    }

    #[test]
    fn parses_content_range_sizes_and_guards_overflow() {
        let mut r206_total = VlcHttpMsg::new_response(206).unwrap();
        r206_total
            .add_header("Content-Range", "bytes 0-99/1000")
            .unwrap();
        assert_eq!(http_msg_get_file_size(&r206_total), Some(1000));
        assert!(http_msg_can_seek(&r206_total));

        let mut r206_unknown = VlcHttpMsg::new_response(206).unwrap();
        r206_unknown
            .add_header("Content-Range", "bytes 10-49/*")
            .unwrap();
        assert_eq!(http_msg_get_file_size(&r206_unknown), Some(50));

        let mut r206_max = VlcHttpMsg::new_response(206).unwrap();
        r206_max
            .add_header("Content-Range", &format!("bytes 0-{}/*", u64::MAX))
            .unwrap();
        assert_eq!(http_msg_get_file_size(&r206_max), None);

        let mut r416 = VlcHttpMsg::new_response(416).unwrap();
        r416.add_header("Content-Range", "bytes */4096").unwrap();
        assert_eq!(http_msg_get_file_size(&r416), Some(4096));
        assert!(http_msg_can_seek(&r416));
    }

    #[test]
    fn validates_206_content_range_and_rejects_mismatch() {
        let mut ok_resp = VlcHttpMsg::new_response(206).unwrap();
        ok_resp
            .add_header("Content-Range", "bytes 100-199/500")
            .unwrap();
        assert!(VlcHttpFile::<MockTransport>::validate_response(&ok_resp, 100).is_ok());
        assert!(VlcHttpFile::<MockTransport>::validate_response(&ok_resp, 0).is_err());

        let no_range = VlcHttpMsg::new_response(206).unwrap();
        assert!(VlcHttpFile::<MockTransport>::validate_response(&no_range, 0).is_err());

        let mut inverted = VlcHttpMsg::new_response(206).unwrap();
        inverted
            .add_header("Content-Range", "bytes 200-100/500")
            .unwrap();
        assert!(VlcHttpFile::<MockTransport>::validate_response(&inverted, 200).is_err());
    }

    #[test]
    fn sends_strong_etag_or_if_unmodified_since_and_resumes_on_error() {
        let mut call_idx = 0usize;
        let transport = MockTransport::new(move |req| {
            call_idx += 1;
            match call_idx {
                1 => {
                    assert_eq!(req.get_header("Range"), Some("bytes=0-"));
                    let mut resp = VlcHttpMsg::new_response(206).unwrap();
                    resp.add_header("Content-Range", "bytes 0-5/6").unwrap();
                    resp.add_header("ETag", "W/\"abc123\"").unwrap();
                    resp.attach_stream(ScriptedStream::new(vec![
                        HttpReadResult::Block(VlcFrame::new(b"hel".to_vec())),
                        HttpReadResult::Error,
                    ]));
                    Ok(resp)
                }
                2 => {
                    assert_eq!(req.get_header("Range"), Some("bytes=3-"));
                    assert_eq!(req.get_header("If-Match"), Some("\"abc123\""));
                    let mut resp = VlcHttpMsg::new_response(206).unwrap();
                    resp.add_header("Content-Range", "bytes 3-5/6").unwrap();
                    resp.attach_stream(ScriptedStream::new(vec![
                        HttpReadResult::Block(VlcFrame::new(b"lo!".to_vec())),
                    ]));
                    Ok(resp)
                }
                _ => unreachable!("unexpected extra request"),
            }
        });

        let mut file = VlcHttpFile::create(
            transport,
            "https://media.example.com:8443/video.mp4?t=1#frag",
            Some("VLC/4.0"),
            None,
        )
        .unwrap();

        assert_eq!(file.get_size(), Some(6));
        assert!(file.can_seek());

        let first = file.read().unwrap();
        assert_eq!(first.data, b"hel");
        assert_eq!(file.offset(), 3);

        // Next read hits HttpReadResult::Error, resumes automatically at offset 3.
        let second = file.read().unwrap();
        assert_eq!(second.data, b"lo!");
        assert_eq!(file.offset(), 6);

        // At EOF (offset == total == 6), read returns None without issuing a 3rd request.
        assert!(file.read().is_none());
    }

    #[test]
    fn falls_back_to_if_unmodified_since_and_rejects_bad_seek() {
        let mut call_idx = 0usize;
        let transport = MockTransport::new(move |req| {
            call_idx += 1;
            match call_idx {
                1 => {
                    let mut resp = VlcHttpMsg::new_response(200).unwrap();
                    resp.add_header("Accept-Ranges", "none, bytes").unwrap();
                    resp.add_header("Content-Length", "10").unwrap();
                    resp.add_header("Last-Modified", "Sun, 06 Nov 1994 08:49:37 GMT")
                        .unwrap();
                    Ok(resp)
                }
                2 => {
                    assert_eq!(req.get_header("Range"), Some("bytes=4-"));
                    assert_eq!(
                        req.get_header("If-Unmodified-Since"),
                        Some("Sun, 06 Nov 1994 08:49:37 GMT")
                    );
                    // Server ignored Range and returned 200 for non-zero offset -> seek must fail.
                    VlcHttpMsg::new_response(200)
                }
                _ => unreachable!(),
            }
        });

        let mut file = VlcHttpFile::create(transport, "http://example.com/clip.bin", None, None)
            .unwrap();
        assert_eq!(file.get_size(), Some(10));
        assert!(file.can_seek());
        assert!(file.seek(4).is_err());
        // Offset and previous 200 response remain intact after rejected seek.
        assert_eq!(file.offset(), 0);
        assert_eq!(file.response().unwrap().status(), 200);
    }

    #[test]
    fn parses_http_dates_and_handles_ipv6_redirects_and_types() {
        let ts = parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT").unwrap();
        assert_eq!(format_http_date(ts).as_deref(), Some("Sun, 06 Nov 1994 08:49:37 GMT"));
        assert_eq!(parse_http_date("Sunday, 06-Nov-94 08:49:37 GMT"), Some(ts));
        assert_eq!(parse_http_date("Sun Nov  6 08:49:37 1994"), Some(ts));

        let transport = MockTransport::new(|_req| {
            let mut resp = VlcHttpMsg::new_response(302).unwrap();
            resp.add_header("Location", "/moved/video.mkv#chapter1")
                .unwrap();
            resp.add_header("Content-Type", "text/html").unwrap();
            Ok(resp)
        });

        let mut file =
            VlcHttpFile::create(transport, "http://[2001:db8::1]:8080/orig.mkv", None, None)
                .unwrap();
        assert_eq!(file.get_size(), None);
        assert_eq!(file.get_type(), None);
        assert_eq!(
            file.get_redirect().as_deref(),
            Some("http://[2001:db8::1]:8080/moved/video.mkv")
        );
    }
}
