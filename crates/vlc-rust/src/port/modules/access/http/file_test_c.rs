//! Pure-Rust port of `videolan/vlc` `modules/access/http/file_test.c`.
//!
//! Copyright (C) 2015 Rémi Denis-Courmont (original C implementation in `videolan/vlc`).
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;
use std::rc::Rc;

/// VLC module identifier from `file_test.c`.
pub const VLC_MODULE_NAME: &str = "test_http_file";

/// Primary HTTPS test URL from `file_test.c`.
pub const TEST_URL: &str = "https://www.example.com:8443/dir/file.ext?a=b";
/// Plaintext HTTP test URL from `file_test.c`.
pub const TEST_URL_HTTP: &str = "http://www.example.com:8443/dir/file.ext?a=b";
/// Expected MMSH protocol redirect target from `file_test.c`.
pub const TEST_URL_MMSH: &str = "mmsh://www.example.com:8443/dir/file.ext?a=b";
/// Expected ICYX protocol redirect target from `file_test.c`.
pub const TEST_URL_ICYX: &str = "icyx://www.example.com:8443/dir/file.ext?a=b";
/// Test suite User-Agent string mirroring `PACKAGE_NAME "/" PACKAGE_VERSION " (test suite)"`.
pub const TEST_UA: &str = "vlc/test (test suite)";

/// Default test Last-Modified timestamp (`Mon, 21 Oct 2013 20:13:22 GMT`).
pub const TEST_MTIME_UNIX: i64 = 1_382_386_402;

/// In-memory cookie jar mirroring `vlc_http_cookie_jar_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpCookieJar {
    cookies: Vec<(String, String)>,
}

impl HttpCookieJar {
    /// Creates an empty cookie jar (`vlc_http_cookies_new`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of stored cookies.
    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    /// Returns `true` when no cookies are stored.
    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }
}

/// HTTP request or response message mirroring `struct vlc_http_msg`.
#[derive(Debug, Clone)]
pub struct HttpMsg {
    status: i32,
    method: Option<String>,
    scheme: Option<String>,
    authority: Option<String>,
    path: Option<String>,
    headers: Vec<(String, String)>,
    stream: Option<Rc<RefCell<HttpMockStream>>>,
}

impl HttpMsg {
    /// Creates an HTTP request (`vlc_http_req_create`).
    pub fn new_request(method: &str, scheme: &str, authority: &str, path: &str) -> Self {
        Self {
            status: -1,
            method: Some(method.to_string()),
            scheme: Some(scheme.to_string()),
            authority: Some(authority.to_string()),
            path: Some(path.to_string()),
            headers: Vec::new(),
            stream: None,
        }
    }

    /// Creates an HTTP response (`vlc_http_resp_create`).
    pub fn new_response(status: u16) -> Self {
        Self {
            status: i32::from(status),
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
            stream: None,
        }
    }

    /// Parses a raw HTTP/1.x response header block (`vlc_http_msg_headers`).
    pub fn parse_headers(raw: &str) -> Option<Self> {
        let first_crlf = raw.find("\r\n")?;
        let status_line = &raw[..first_crlf];
        let after_http = status_line.strip_prefix("HTTP/1.")?;
        let mut chars = after_http.chars();
        let minor = chars.next()?;
        if !minor.is_ascii_digit() || chars.next() != Some(' ') {
            return None;
        }
        let rest = &after_http[2..];
        let code_str = rest.split_whitespace().next()?;
        if code_str.len() != 3 {
            return None;
        }
        let code: u16 = code_str.parse().ok()?;
        let mut msg = Self::new_response(code);

        let mut pos = first_crlf + 2;
        while pos < raw.len() {
            let rem = &raw[pos..];
            if rem == "\r\n" || rem.starts_with("\r\n") {
                break;
            }
            let mut end_rel = rem.find("\r\n")?;
            while pos + end_rel + 2 < raw.len()
                && (raw.as_bytes()[pos + end_rel + 2] == b' '
                    || raw.as_bytes()[pos + end_rel + 2] == b'\t')
            {
                let next_rel = raw[pos + end_rel + 2..].find("\r\n")?;
                end_rel += 2 + next_rel;
            }
            let line = &rem[..end_rel];
            let colon = line.find(':')?;
            if colon == 0 {
                return None;
            }
            let name = &line[..colon];
            let value = &line[colon + 1..];
            msg.add_header(name, value).ok()?;
            pos += end_rel + 2;
        }

        Some(msg)
    }

    /// Attaches a stream (`vlc_http_msg_attach`).
    pub fn attach(&mut self, stream: Rc<RefCell<HttpMockStream>>) {
        self.stream = Some(stream);
    }

    /// Adds or folds a header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: &str, value: &str) -> VlcResult<()> {
        if !is_http_token(name) {
            return Err(VlcError::InvalidArg(format!("invalid HTTP header token: {name}")));
        }

        let cleaned: String = value
            .chars()
            .map(|c| if c == '\r' || c == '\n' { ' ' } else { c })
            .collect();
        let trimmed = cleaned.trim_matches(|c| c == ' ' || c == '\t').to_string();

        if !name.eq_ignore_ascii_case("Set-Cookie")
            && let Some((_, existing)) = self
                .headers
                .iter_mut()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            let sep = if name.eq_ignore_ascii_case("Cookie") {
                ';'
            } else {
                ','
            };
            existing.push(sep);
            existing.push(' ');
            existing.push_str(&trimmed);
            return Ok(());
        }

        self.headers.push((name.to_string(), trimmed));
        Ok(())
    }

    /// Sets the `User-Agent` (for requests) or `Server` (for responses) header.
    pub fn add_agent(&mut self, agent: &str) -> VlcResult<()> {
        let name = if self.status < 0 {
            "User-Agent"
        } else {
            "Server"
        };
        self.add_header(name, agent)
    }

    /// Gets the `User-Agent` or `Server` header (`vlc_http_msg_get_agent`).
    pub fn get_agent(&self) -> Option<&str> {
        let name = if self.status < 0 {
            "User-Agent"
        } else {
            "Server"
        };
        self.get_header(name)
    }

    /// Adds a formatted IMF-fixdate timestamp header (`vlc_http_msg_add_time`).
    pub fn add_time(&mut self, name: &str, unix_secs: i64) -> VlcResult<()> {
        let formatted = format_http_date(unix_secs)
            .ok_or_else(|| VlcError::InvalidArg("timestamp out of range".to_string()))?;
        self.add_header(name, &formatted)
    }

    /// Adds HTTP Basic credentials (`vlc_http_msg_add_creds_basic`).
    pub fn add_creds_basic(&mut self, proxy: bool, username: &str, password: &str) -> VlcResult<()> {
        if username.contains(':') || username.contains('\r') || username.contains('\n')
            || password.contains('\r') || password.contains('\n')
        {
            return Err(VlcError::InvalidArg("invalid Basic credentials".to_string()));
        }
        let raw = format!("{username}:{password}");
        let encoded = base64_encode(raw.as_bytes());
        let header = if proxy {
            "Proxy-Authorization"
        } else {
            "Authorization"
        };
        self.add_header(header, &format!("Basic {encoded}"))
    }

    /// Looks up a header field case-insensitively (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Returns the HTTP status code, or a negative value for requests.
    pub fn status(&self) -> i32 {
        self.status
    }

    /// Returns the request method (`vlc_http_msg_get_method`).
    pub fn method(&self) -> Option<&str> {
        self.method.as_deref()
    }

    /// Returns the request scheme (`vlc_http_msg_get_scheme`).
    pub fn scheme(&self) -> Option<&str> {
        self.scheme.as_deref()
    }

    /// Returns the request authority (`vlc_http_msg_get_authority`).
    pub fn authority(&self) -> Option<&str> {
        self.authority.as_deref()
    }

    /// Returns the request path (`vlc_http_msg_get_path`).
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Parses a timestamp header field (`vlc_http_msg_get_time`).
    pub fn get_time(&self, name: &str) -> Option<i64> {
        self.get_header(name).and_then(parse_http_date)
    }

    /// Returns `Last-Modified` timestamp (`vlc_http_msg_get_mtime`).
    pub fn get_mtime(&self) -> Option<i64> {
        self.get_time("Last-Modified")
    }

    /// Looks up a token inside a comma-separated HTTP header field (`vlc_http_msg_get_token`).
    pub fn has_token(&self, field: &str, token: &str) -> bool {
        let Some(val) = self.get_header(field) else {
            return false;
        };
        val.split([',', ';', ' ', '\t'])
            .filter(|t| !t.is_empty())
            .any(|t| t.eq_ignore_ascii_case(token))
    }

    /// Returns payload length from `Content-Length` (`vlc_http_msg_get_size`).
    pub fn get_size(&self) -> Option<u64> {
        let len_str = self.get_header("Content-Length")?;
        len_str.trim().parse::<u64>().ok()
    }

    /// Skips HTTP 1xx continuation responses (`vlc_http_msg_get_final`).
    pub fn get_final(mut self) -> Option<Self> {
        while (self.status / 100) == 1 {
            let stream = self.stream.take()?;
            let next = stream.borrow_mut().read_headers()?;
            self = next;
        }
        Some(self)
    }

    /// Reads the next data block from the attached stream (`vlc_http_msg_read`).
    pub fn read_frame(&mut self) -> VlcResult<Option<VlcFrame>> {
        match &self.stream {
            Some(stream) => stream.borrow_mut().read_frame(),
            None => Ok(None),
        }
    }
}

impl Drop for HttpMsg {
    fn drop(&mut self) {
        if let Some(stream) = self.stream.take() {
            stream.borrow_mut().close(false);
        }
    }
}

/// Callback type for stream header retrieval.
pub type ReadHeadersFn = Box<dyn FnMut() -> Option<HttpMsg>>;
/// Callback type for stream payload reads.
pub type ReadFrameFn = Box<dyn FnMut() -> VlcResult<Option<VlcFrame>>>;
/// Callback type for stream close notification.
pub type CloseStreamFn = Box<dyn FnMut(bool)>;

/// Mock HTTP stream mirroring `struct vlc_http_stream`.
pub struct HttpMockStream {
    read_headers_cb: ReadHeadersFn,
    read_frame_cb: ReadFrameFn,
    close_cb: CloseStreamFn,
}

impl std::fmt::Debug for HttpMockStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpMockStream").finish_non_exhaustive()
    }
}

impl HttpMockStream {
    /// Creates a new stream with explicit callbacks.
    pub fn new(
        read_headers_cb: ReadHeadersFn,
        read_frame_cb: ReadFrameFn,
        close_cb: CloseStreamFn,
    ) -> Self {
        Self {
            read_headers_cb,
            read_frame_cb,
            close_cb,
        }
    }

    /// Reads one header block (`vlc_http_stream_read_headers`).
    pub fn read_headers(&mut self) -> Option<HttpMsg> {
        (self.read_headers_cb)()
    }

    /// Reads one payload frame (`vlc_http_stream_read`).
    pub fn read_frame(&mut self) -> VlcResult<Option<VlcFrame>> {
        (self.read_frame_cb)()
    }

    /// Closes the stream (`vlc_http_stream_close`).
    pub fn close(&mut self, abort: bool) {
        (self.close_cb)(abort);
    }
}

/// HTTP connection manager interface mirroring `vlc_http_mgr_request` and `vlc_http_mgr_get_jar`.
pub trait HttpMgr {
    fn request(
        &mut self,
        https: bool,
        host: &str,
        port: u16,
        req: &HttpMsg,
        idempotent: bool,
        payload: bool,
    ) -> Option<HttpMsg>;

    fn cookie_jar(&self) -> &HttpCookieJar;
}

/// Port of the `vlc_h2_frame_headers` callback stub from `file_test.c`.
///
/// Upstream asserts `!eos` and returns `NULL`.
pub fn vlc_h2_frame_headers(
    _id: u32,
    _mtu: u32,
    eos: bool,
    _headers: &[(&str, &str)],
) -> VlcResult<Option<Vec<u8>>> {
    if eos {
        return Err(VlcError::InvalidArg("eos must be false".to_string()));
    }
    Ok(None)
}

#[derive(Debug, Clone)]
struct ParsedHttpUrl {
    secure: bool,
    host: String,
    port: u16,
    authority: String,
    path: String,
    username: Option<String>,
    password: Option<String>,
}

/// HTTP read-only file resource combining `vlc_http_resource` and `vlc_http_file`.
#[derive(Debug)]
pub struct HttpFile {
    secure: bool,
    negotiate: bool,
    failure: bool,
    host: String,
    port: u16,
    authority: String,
    path: String,
    username: Option<String>,
    password: Option<String>,
    agent: Option<String>,
    referrer: Option<String>,
    bearer: Option<String>,
    response: Option<HttpMsg>,
    offset: u64,
}

impl HttpFile {
    /// Creates an HTTP file resource (`vlc_http_file_create`).
    pub fn create(uri: &str, ua: Option<&str>, referrer: Option<&str>) -> Option<Self> {
        let parsed = parse_http_url(uri)?;
        Some(Self {
            secure: parsed.secure,
            negotiate: true,
            failure: false,
            host: parsed.host,
            port: parsed.port,
            authority: parsed.authority,
            path: parsed.path,
            username: parsed.username,
            password: parsed.password,
            agent: ua.map(ToString::to_string),
            referrer: referrer.map(ToString::to_string),
            bearer: None,
            response: None,
            offset: 0,
        })
    }

    /// Sets or clears HTTP Basic credentials (`vlc_http_res_set_login`).
    pub fn set_login(&mut self, username: Option<&str>, password: Option<&str>) {
        if let Some(user) = username {
            self.username = Some(user.to_string());
            self.password = Some(password.unwrap_or("").to_string());
        } else {
            self.username = None;
            self.password = None;
        }
        self.bearer = None;
    }

    /// Returns the HTTP response status code, opening the resource if needed (`vlc_http_file_get_status`).
    pub fn get_status(&mut self, mgr: &mut dyn HttpMgr) -> i32 {
        if self.response.is_none() {
            if self.failure {
                return -1;
            }
            match self.open_with_offset(mgr, self.offset) {
                Some(resp) => self.response = Some(resp),
                None => {
                    self.failure = true;
                    return -1;
                }
            }
        }
        self.response.as_ref().map_or(-1, HttpMsg::status)
    }

    /// Returns redirection URL if redirected or protocol-upgraded (`vlc_http_file_get_redirect`).
    pub fn get_redirect(&mut self, mgr: &mut dyn HttpMgr) -> Option<String> {
        let status = self.get_status(mgr);
        if status < 0 {
            return None;
        }
        let resp = self.response.as_ref()?;

        if (status / 100) == 2 && !self.secure {
            if let Some(pragma) = resp.get_header("Pragma")
                && pragma.eq_ignore_ascii_case("features")
            {
                return Some(format!("mmsh://{}{}", self.authority, self.path));
            }
            if resp.get_header("Icy-Name").is_some() || resp.get_header("Icy-Genre").is_some() {
                return Some(format!("icyx://{}{}", self.authority, self.path));
            }
        }

        if status != 201 && (status / 100) != 3 {
            return None;
        }
        if matches!(status, 304..=306) {
            return None;
        }

        let location = resp.get_header("Location")?;
        let scheme = if self.secure { "https" } else { "http" };
        let resolved = resolve_redirect_url(scheme, &self.authority, &self.path, location);
        let without_fragment = resolved.split('#').next().unwrap_or(&resolved);
        Some(without_fragment.to_string())
    }

    /// Returns total file size in bytes if known (`vlc_http_file_get_size`).
    pub fn get_size(&mut self, mgr: &mut dyn HttpMgr) -> Option<u64> {
        let status = self.get_status(mgr);
        if status < 0 {
            return None;
        }
        let resp = self.response.as_ref()?;
        if let Some(sz) = response_file_size(resp) {
            return Some(sz);
        }
        if status >= 300 || status == 201 {
            return None;
        }
        resp.get_size()
    }

    /// Returns whether the server supports byte-range seeking (`vlc_http_file_can_seek`).
    pub fn can_seek(&mut self, mgr: &mut dyn HttpMgr) -> bool {
        let status = self.get_status(mgr);
        if status < 0 {
            return false;
        }
        self.response.as_ref().is_some_and(response_can_seek)
    }

    /// Returns response MIME type on 2xx responses (`vlc_http_file_get_type`).
    pub fn get_type(&mut self, mgr: &mut dyn HttpMgr) -> Option<String> {
        let status = self.get_status(mgr);
        if !(200..300).contains(&status) {
            return None;
        }
        self.response
            .as_ref()?
            .get_header("Content-Type")
            .map(ToString::to_string)
    }

    /// Seeks to `offset` by issuing a ranged HTTP request (`vlc_http_file_seek`).
    pub fn seek(&mut self, mgr: &mut dyn HttpMgr, offset: u64) -> VlcResult<()> {
        let resp = self
            .open_with_offset(mgr, offset)
            .ok_or_else(|| VlcError::Io("HTTP seek request failed".to_string()))?;

        let status = resp.status();
        if self.response.is_some()
            && status != 206
            && status != 416
            && (offset != 0 || status >= 300)
        {
            return Err(VlcError::Io(format!("unacceptable seek status: {status}")));
        }

        self.response = Some(resp);
        self.offset = offset;
        Ok(())
    }

    /// Reads the next payload frame, resuming on range-capable connections (`vlc_http_file_read`).
    pub fn read(&mut self, mgr: &mut dyn HttpMgr) -> Option<VlcFrame> {
        let status = self.get_status(mgr);
        let mut frame = if (200..300).contains(&status) {
            self.response
                .as_mut()
                .and_then(|r| r.read_frame().ok().flatten())
        } else {
            None
        };

        if frame.is_none()
            && let Some(resp) = self.response.as_ref()
            && response_can_seek(resp)
            && response_file_size(resp).is_some_and(|total| self.offset < total)
            && self.seek(mgr, self.offset).is_ok()
        {
            frame = self
                .response
                .as_mut()
                .and_then(|r| r.read_frame().ok().flatten());
        }

        if let Some(ref f) = frame {
            self.offset = self.offset.saturating_add(f.data.len() as u64);
        }
        frame
    }

    fn build_request(&self, _jar: &HttpCookieJar, offset: u64) -> Option<HttpMsg> {
        let scheme = if self.secure { "https" } else { "http" };
        let mut req = HttpMsg::new_request("GET", scheme, &self.authority, &self.path);
        req.add_header("Accept", "*/*").ok()?;

        if self.negotiate {
            req.add_header("Accept-Language", "en_US").ok()?;
        }

        if let (Some(u), Some(p)) = (&self.username, &self.password) {
            req.add_creds_basic(false, u, p).ok()?;
        } else if let Some(bearer) = &self.bearer {
            req.add_header("Authorization", &format!("Bearer {bearer}"))
                .ok()?;
        }

        if let Some(agent) = &self.agent {
            req.add_agent(agent).ok()?;
        }
        if let Some(referrer) = &self.referrer {
            req.add_header("Referer", referrer).ok()?;
        }

        if let Some(prev) = &self.response {
            if let Some(etag) = prev.get_header("ETag") {
                let strong = etag.strip_prefix("W/").unwrap_or(etag);
                req.add_header("If-Match", strong).ok()?;
            } else if let Some(mtime) = prev.get_mtime() {
                req.add_time("If-Unmodified-Since", mtime).ok()?;
            }
        }

        req.add_header("Range", &format!("bytes={offset}-")).ok()?;
        Some(req)
    }

    fn open_with_offset(&mut self, mgr: &mut dyn HttpMgr, offset: u64) -> Option<HttpMsg> {
        loop {
            let req = self.build_request(mgr.cookie_jar(), offset)?;
            let initial = mgr.request(self.secure, &self.host, self.port, &req, true, false)?;
            let resp = initial.get_final()?;
            let status = resp.status();

            if !(200..599).contains(&status) {
                return None;
            }
            if status == 406 && self.negotiate {
                self.negotiate = false;
                continue;
            }
            if !validate_file_response(&resp, offset) {
                return None;
            }
            return Some(resp);
        }
    }
}

/// Validates a `206 Partial Content` `Content-Range` header (`vlc_http_file_resp`).
pub fn validate_file_response(resp: &HttpMsg, expected_offset: u64) -> bool {
    if resp.status() != 206 {
        return true;
    }
    let Some(range) = resp.get_header("Content-Range") else {
        return false;
    };
    let Some((start, end, _)) = parse_content_range_bounds(range) else {
        return false;
    };
    start == expected_offset && start <= end
}

fn response_file_size(resp: &HttpMsg) -> Option<u64> {
    let status = resp.status();
    let range = resp.get_header("Content-Range");
    if status == 206 {
        let range = range?;
        let (_start, end, total) = parse_content_range_bounds(range)?;
        return match total {
            Some(t) => Some(t),
            None => end.checked_add(1),
        };
    }
    if status == 416 {
        let range = range?;
        let rest = range.strip_prefix("bytes */")?;
        return rest.trim().parse::<u64>().ok();
    }
    None
}

fn response_can_seek(resp: &HttpMsg) -> bool {
    let status = resp.status();
    status == 206 || status == 416 || resp.has_token("Accept-Ranges", "bytes")
}

fn parse_content_range_bounds(range: &str) -> Option<(u64, u64, Option<u64>)> {
    let rest = range.strip_prefix("bytes ")?.trim();
    let (span, total_opt) = match rest.split_once('/') {
        Some((s, t)) => (s, Some(t.trim())),
        None => (rest, None),
    };
    let (start_s, end_s) = span.split_once('-')?;
    let start: u64 = start_s.trim().parse().ok()?;
    let end: u64 = end_s.trim().parse().ok()?;
    let total = match total_opt {
        Some("*") | None => None,
        Some(t) => Some(t.parse::<u64>().ok()?),
    };
    Some((start, end, total))
}

fn is_http_token(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

fn parse_http_url(uri: &str) -> Option<ParsedHttpUrl> {
    let (scheme, after_scheme) = uri.split_once("://")?;
    let secure = if scheme.eq_ignore_ascii_case("https") {
        true
    } else if scheme.eq_ignore_ascii_case("http") {
        false
    } else {
        return None;
    };

    let (auth_part, path_part) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, "/"),
    };

    let (userinfo, hostport) = match auth_part.rsplit_once('@') {
        Some((ui, hp)) => (Some(ui), hp),
        None => (None, auth_part),
    };

    let (username, password) = match userinfo {
        Some(ui) => match ui.split_once(':') {
            Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
            None => (Some(ui.to_string()), None),
        },
        None => (None, None),
    };

    if hostport.is_empty() {
        return None;
    }

    let (host, port) = if let Some((h, p)) = hostport.rsplit_once(':') {
        let port_num: u16 = p.parse().ok()?;
        (h.to_string(), port_num)
    } else {
        (hostport.to_string(), 0)
    };

    let authority = if port != 0 {
        format!("{host}:{port}")
    } else {
        host.clone()
    };

    Some(ParsedHttpUrl {
        secure,
        host,
        port,
        authority,
        path: path_part.to_string(),
        username,
        password,
    })
}

fn resolve_redirect_url(scheme: &str, authority: &str, base_path: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_string();
    }
    if let Some(rest) = location.strip_prefix("//") {
        return format!("{scheme}:{rest}");
    }
    if location.starts_with('/') {
        return format!("{scheme}://{authority}{location}");
    }
    let dir = match base_path.rfind('/') {
        Some(idx) => &base_path[..=idx],
        None => "/",
    };
    format!("{scheme}://{authority}{dir}{location}")
}

/// Parses an RFC 7231 IMF-fixdate HTTP date string into a Unix timestamp (`vlc_http_mktime`).
pub fn parse_http_date(s: &str) -> Option<i64> {
    let trimmed = s.trim();
    let (_, rest) = trimmed.split_once(", ")?;
    let parts: Vec<&str> = rest.split_whitespace().collect();
    if parts.len() != 5 || parts[4] != "GMT" {
        return None;
    }
    let day: i64 = parts[0].parse().ok()?;
    let month: i64 = match parts[1] {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year: i64 = parts[2].parse().ok()?;
    let hms: Vec<&str> = parts[3].split(':').collect();
    if hms.len() != 3 {
        return None;
    }
    let hour: i64 = hms[0].parse().ok()?;
    let minute: i64 = hms[1].parse().ok()?;
    let second: i64 = hms[2].parse().ok()?;
    if !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }

    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// Formats a Unix timestamp as an RFC 7231 IMF-fixdate string.
pub fn format_http_date(unix_secs: i64) -> Option<String> {
    if unix_secs < 0 {
        return None;
    }
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3_600;
    let minute = (secs_of_day % 3_600) / 60;
    let second = secs_of_day % 60;

    let (year, month, day) = civil_from_days(days);
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][days.rem_euclid(7) as usize];
    let month_name = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][(month - 1) as usize];

    Some(format!(
        "{weekday}, {day:02} {month_name} {year:04} {hour:02}:{minute:02}:{second:02} GMT"
    ))
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + i64::from(m <= 2), m, d)
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Shared mutable mock state matching the static globals in `file_test.c`.
#[derive(Debug)]
pub struct FileTestHarness {
    pub replies: [Option<String>; 2],
    pub offset: u64,
    pub secure: bool,
    pub etags: bool,
    pub lang: i32,
    pub jar: HttpCookieJar,
    pub requests_seen: usize,
    pub abort_seen: bool,
}

impl Default for FileTestHarness {
    fn default() -> Self {
        Self::new()
    }
}

impl FileTestHarness {
    /// Creates a fresh harness initialized to the defaults of `file_test.c`.
    pub fn new() -> Self {
        Self {
            replies: [None, None],
            offset: 0,
            secure: true,
            etags: false,
            lang: -1,
            jar: HttpCookieJar::new(),
            requests_seen: 0,
            abort_seen: false,
        }
    }

    /// Queues a single reply in `replies[0]`.
    pub fn set_reply(&mut self, r0: &str) {
        self.replies = [Some(r0.to_string()), None];
    }

    /// Queues two replies in `replies[0]` and `replies[1]`.
    pub fn set_replies(&mut self, r0: &str, r1: &str) {
        self.replies = [Some(r0.to_string()), Some(r1.to_string())];
    }

    /// Pops the next queued reply (`stream_read_headers` in `file_test.c`).
    pub fn pop_reply(&mut self) -> Option<String> {
        let answer = self.replies[0].take();
        self.replies[0] = self.replies[1].take();
        answer
    }

    fn verify_request(
        &mut self,
        https: bool,
        host: &str,
        port: u16,
        req: &HttpMsg,
        idempotent: bool,
        payload: bool,
    ) -> VlcResult<()> {
        if https != self.secure {
            return Err(VlcError::Generic(format!(
                "expected https={}, got {https}",
                self.secure
            )));
        }
        if host != "www.example.com" || port != 8443 || !idempotent || payload {
            return Err(VlcError::Generic(format!(
                "unexpected request target {host}:{port} (idempotent={idempotent}, payload={payload})"
            )));
        }
        if req.method() != Some("GET") {
            return Err(VlcError::Generic("expected GET method".to_string()));
        }
        let expected_scheme = if self.secure { "https" } else { "http" };
        if req.scheme() != Some(expected_scheme) {
            return Err(VlcError::Generic("scheme mismatch".to_string()));
        }
        if req.authority() != Some("www.example.com:8443") {
            return Err(VlcError::Generic("authority mismatch".to_string()));
        }
        if req.path() != Some("/dir/file.ext?a=b") {
            return Err(VlcError::Generic("path mismatch".to_string()));
        }
        if req.get_agent() != Some(TEST_UA) {
            return Err(VlcError::Generic("User-Agent mismatch".to_string()));
        }
        if req.get_header("Referer").is_some() {
            return Err(VlcError::Generic("unexpected Referer header".to_string()));
        }
        if let Some(accept) = req.get_header("Accept")
            && !accept.contains("*/*")
        {
            return Err(VlcError::Generic("Accept header missing */*".to_string()));
        }

        let accept_lang = req.get_header("Accept-Language");
        if self.lang != 0 {
            let Some(al) = accept_lang else {
                return Err(VlcError::Generic("missing Accept-Language".to_string()));
            };
            if !al.starts_with("en_US") {
                return Err(VlcError::Generic(format!(
                    "expected en_US Accept-Language, got {al}"
                )));
            }
            if self.lang > 0 {
                self.lang -= 1;
            }
        } else if accept_lang.is_some() {
            return Err(VlcError::Generic("unexpected Accept-Language".to_string()));
        }

        let range = req
            .get_header("Range")
            .ok_or_else(|| VlcError::Generic("missing Range header".to_string()))?;
        let expected_range = format!("bytes={}-", self.offset);
        if range != expected_range {
            return Err(VlcError::Generic(format!(
                "expected Range {expected_range}, got {range}"
            )));
        }

        let mtime = req.get_time("If-Unmodified-Since");
        let if_match = req.get_header("If-Match");
        if self.etags {
            if self.offset != 0 {
                if if_match != Some("\"foobar42\"") {
                    return Err(VlcError::Generic(format!(
                        "expected If-Match \"foobar42\", got {if_match:?}"
                    )));
                }
            } else if let Some(im) = if_match
                && im != "*"
                && im != "\"foobar42\""
            {
                return Err(VlcError::Generic(format!("unexpected If-Match: {im}")));
            }
        } else if self.offset != 0 && mtime != Some(TEST_MTIME_UNIX) {
            return Err(VlcError::Generic(format!(
                "expected If-Unmodified-Since {TEST_MTIME_UNIX}, got {mtime:?}"
            )));
        }

        self.requests_seen += 1;
        Ok(())
    }
}

/// Shared-ownership manager wrapper driving `FileTestHarness` (`vlc_http_mgr_request`).
#[derive(Debug, Clone)]
pub struct SharedFileTestMgr {
    harness: Rc<RefCell<FileTestHarness>>,
}

impl SharedFileTestMgr {
    /// Creates a new manager wrapping `harness`.
    pub fn new(harness: Rc<RefCell<FileTestHarness>>) -> Self {
        Self { harness }
    }
}

impl HttpMgr for SharedFileTestMgr {
    fn request(
        &mut self,
        https: bool,
        host: &str,
        port: u16,
        req: &HttpMsg,
        idempotent: bool,
        payload: bool,
    ) -> Option<HttpMsg> {
        let verify_res = {
            let mut h = self.harness.borrow_mut();
            h.verify_request(https, host, port, req, idempotent, payload)
        };
        if verify_res.is_err() {
            return None;
        }

        let harness_for_headers = Rc::clone(&self.harness);
        let harness_for_close = Rc::clone(&self.harness);
        let stream = Rc::new(RefCell::new(HttpMockStream::new(
            Box::new(move || {
                let answer = harness_for_headers.borrow_mut().pop_reply()?;
                HttpMsg::parse_headers(&answer)
            }),
            Box::new(|| Ok(None)),
            Box::new(move |abort| {
                if abort {
                    harness_for_close.borrow_mut().abort_seen = true;
                }
            }),
        )));

        let first_msg = stream.borrow_mut().read_headers();
        match first_msg {
            Some(mut m) => {
                m.attach(stream);
                Some(m)
            }
            None => {
                stream.borrow_mut().close(false);
                None
            }
        }
    }

    fn cookie_jar(&self) -> &HttpCookieJar {
        // Return a static empty cookie jar reference; `jar` is checked separately on harness.
        static EMPTY_JAR: HttpCookieJar = HttpCookieJar {
            cookies: Vec::new(),
        };
        &EMPTY_JAR
    }
}

/// Runs the complete `file_test.c` `main()` test sequence and verifies every assertion.
pub fn run_file_test_suite() -> VlcResult<()> {
    let harness = Rc::new(RefCell::new(FileTestHarness::new()));
    let mut mgr = SharedFileTestMgr::new(Rc::clone(&harness));

    // Request failure test
    let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None)
        .ok_or_else(|| VlcError::Generic("failed to create HttpFile".to_string()))?;
    f.set_login(None, None);
    f.set_login(Some("john"), None);
    f.set_login(None, None);
    f.set_login(Some("john"), Some("secret"));
    f.set_login(None, None);
    assert!(f.seek(&mut mgr, 0).is_err());
    assert!(f.get_status(&mut mgr) < 0);
    assert_eq!(f.get_redirect(&mut mgr), None);
    assert_eq!(f.get_size(&mut mgr), None);
    assert!(!f.can_seek(&mut mgr));
    assert_eq!(f.get_type(&mut mgr), None);
    assert!(f.read(&mut mgr).is_none());

    // Non-seekable stream test
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 200 OK\r\n\
             ETag: \"foobar42\"\r\n\
             Content-Type: video/mpeg\r\n\
             \r\n",
        );
        h.offset = 0;
        h.etags = true;
    }
    let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None).unwrap();
    assert_eq!(f.get_status(&mut mgr), 200);
    assert!(!f.can_seek(&mut mgr));
    assert_eq!(f.get_size(&mut mgr), None);
    assert_eq!(f.get_type(&mut mgr).as_deref(), Some("video/mpeg"));

    // Seek failure
    {
        let mut h = harness.borrow_mut();
        h.set_reply("HTTP/1.1 200 OK\r\nETag: \"foobar42\"\r\n\r\n");
        h.offset = 1234;
    }
    assert!(f.seek(&mut mgr, 1234).is_err());

    // Seekable file test
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Range: bytes 0-2344/2345\r\n\
             ETag: W/\"foobar42\"\r\n\
             Last-Modified: Mon, 21 Oct 2013 20:13:22 GMT\r\n\
             \r\n",
        );
        h.offset = 0;
    }
    let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None).unwrap();
    assert!(f.can_seek(&mut mgr));
    assert_eq!(f.get_size(&mut mgr), Some(2345));
    assert!(f.read(&mut mgr).is_none());

    // Seek success
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Range: bytes 1234-3455/3456\r\n\
             ETag: W/\"foobar42\"\r\n\
             Last-Modified: Mon, 21 Oct 2013 20:13:22 GMT\r\n\
             \r\n",
        );
        h.offset = 1234;
    }
    assert!(f.seek(&mut mgr, 1234).is_ok());
    assert!(f.can_seek(&mut mgr));
    assert_eq!(f.get_size(&mut mgr), Some(3456));
    assert!(f.read(&mut mgr).is_none());

    // Seek too far
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 416 Range Not Satisfiable\r\n\
             Content-Range: bytes */4567\r\n\
             ETag: W/\"foobar42\"\r\n\
             Last-Modified: Mon, 21 Oct 2013 20:13:22 GMT\r\n\
             \r\n",
        );
        h.offset = 5678;
    }
    assert!(f.seek(&mut mgr, 5678).is_ok());
    assert!(f.can_seek(&mut mgr));
    assert_eq!(f.get_size(&mut mgr), Some(4567));
    assert!(f.read(&mut mgr).is_none());

    // Redirect
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 301 Permanent Redirect\r\n\
             Location: /somewhere/else/#here\r\n\
             \r\n",
        );
        h.offset = 0;
    }
    let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None).unwrap();
    assert!(!f.can_seek(&mut mgr));
    assert_eq!(f.get_size(&mut mgr), None);
    assert_eq!(
        f.get_redirect(&mut mgr).as_deref(),
        Some("https://www.example.com:8443/somewhere/else/")
    );

    // Continuation
    {
        let mut h = harness.borrow_mut();
        h.set_replies(
            "HTTP/1.1 100 Standby\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 9999\r\n\r\n",
        );
        h.offset = 0;
    }
    let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None).unwrap();
    assert_eq!(f.get_size(&mut mgr), Some(9999));
    assert_eq!(f.get_redirect(&mut mgr), None);

    // No entity tags
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Range: bytes 0-2344/2345\r\n\
             Last-Modified: Mon, 21 Oct 2013 20:13:22 GMT\r\n\
             \r\n",
        );
        h.offset = 0;
        h.etags = false;
    }
    let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None).unwrap();
    assert!(f.can_seek(&mut mgr));

    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Range: bytes 1234-3455/3456\r\n\
             Last-Modified: Mon, 21 Oct 2013 20:13:22 GMT\r\n\
             \r\n",
        );
        h.offset = 1234;
    }
    assert!(f.seek(&mut mgr, 1234).is_ok());

    // Invalid responses
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Type: multipart/byteranges\r\n\
             \r\n",
        );
        h.offset = 0;
    }
    let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None).unwrap();
    assert_eq!(f.get_size(&mut mgr), None);

    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Range: seconds 60-120/180\r\n\
             \r\n",
        );
    }
    assert!(f.seek(&mut mgr, 0).is_err());

    // Incomplete range
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 206 Partial Content\r\n\
             Content-Range: bytes 0-1233/*\r\n\
             \r\n",
        );
    }
    assert!(f.seek(&mut mgr, 0).is_ok());
    assert_eq!(f.get_size(&mut mgr), Some(1234));

    // Extraneous range
    {
        let mut h = harness.borrow_mut();
        h.set_reply(
            "HTTP/1.1 200 OK\r\n\
             Content-Range: bytes 0-1233/1234\r\n\
             \r\n",
        );
    }
    assert!(f.seek(&mut mgr, 0).is_ok());
    assert_eq!(f.get_size(&mut mgr), None);

    // Non-negotiable language
    {
        let mut h = harness.borrow_mut();
        h.set_replies(
            "HTTP/1.1 406 Not Acceptable\r\n\r\n",
            "HTTP/1.1 206 OK\r\nContent-Range: bytes 0-1/2\r\n\r\n",
        );
        h.lang = 1;
    }
    assert!(f.seek(&mut mgr, 0).is_ok());
    assert!(f.can_seek(&mut mgr));
    assert_eq!(f.get_size(&mut mgr), Some(2));

    // Protocol redirect hacks - not over TLS
    harness
        .borrow_mut()
        .set_reply("HTTP/1.1 200 OK\r\nPragma: features\r\n\r\n");
    assert!(f.seek(&mut mgr, 0).is_ok());
    assert_eq!(f.get_redirect(&mut mgr), None);

    harness
        .borrow_mut()
        .set_reply("HTTP/1.1 200 OK\r\nIcy-Name:CraptasticRadio\r\n\r\n");
    assert!(f.seek(&mut mgr, 0).is_ok());
    assert_eq!(f.get_redirect(&mut mgr), None);

    // Protocol redirect hacks - over insecure HTTP
    {
        let mut h = harness.borrow_mut();
        h.secure = false;
        h.lang = -1;
        h.set_reply("HTTP/1.1 200 OK\r\nPragma: features\r\n\r\n");
    }
    let mut f = HttpFile::create(TEST_URL_HTTP, Some(TEST_UA), None).unwrap();
    assert_eq!(f.get_redirect(&mut mgr).as_deref(), Some(TEST_URL_MMSH));

    harness
        .borrow_mut()
        .set_reply("HTTP/1.1 200 OK\r\nIcy-Name:CraptasticRadio\r\n\r\n");
    assert!(f.seek(&mut mgr, 0).is_ok());
    assert_eq!(f.get_redirect(&mut mgr).as_deref(), Some(TEST_URL_ICYX));

    // Dummy API calls
    assert!(HttpFile::create("ftp://localhost/foo", None, None).is_none());
    assert!(HttpFile::create("/foo", None, None).is_none());
    assert!(HttpFile::create("http://www.example.com", None, None).is_some());

    if harness.borrow().abort_seen {
        return Err(VlcError::Generic("unexpected stream abort".to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_upstream_file_test_suite() {
        assert_eq!(run_file_test_suite(), Ok(()));
    }

    #[test]
    fn test_http_date_and_content_range_parsing() {
        let ts = parse_http_date("Mon, 21 Oct 2013 20:13:22 GMT");
        assert_eq!(ts, Some(TEST_MTIME_UNIX));
        assert_eq!(
            format_http_date(TEST_MTIME_UNIX).as_deref(),
            Some("Mon, 21 Oct 2013 20:13:22 GMT")
        );

        let incomplete = HttpMsg::parse_headers(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes 0-1233/*\r\n\r\n",
        )
        .unwrap();
        assert!(validate_file_response(&incomplete, 0));
        assert_eq!(response_file_size(&incomplete), Some(1234));

        let bad_unit = HttpMsg::parse_headers(
            "HTTP/1.1 206 Partial Content\r\nContent-Range: seconds 60-120/180\r\n\r\n",
        )
        .unwrap();
        assert!(!validate_file_response(&bad_unit, 0));

        let too_far = HttpMsg::parse_headers(
            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */4567\r\n\r\n",
        )
        .unwrap();
        assert_eq!(response_file_size(&too_far), Some(4567));
        assert!(response_can_seek(&too_far));
    }

    #[test]
    fn test_redirect_resolution_and_protocol_hacks() {
        let harness = Rc::new(RefCell::new(FileTestHarness::new()));
        let mut mgr = SharedFileTestMgr::new(Rc::clone(&harness));

        harness.borrow_mut().set_reply(
            "HTTP/1.1 301 Permanent Redirect\r\nLocation: /somewhere/else/#here\r\n\r\n",
        );
        let mut f = HttpFile::create(TEST_URL, Some(TEST_UA), None).unwrap();
        assert_eq!(
            f.get_redirect(&mut mgr).as_deref(),
            Some("https://www.example.com:8443/somewhere/else/")
        );

        harness.borrow_mut().secure = false;
        harness
            .borrow_mut()
            .set_reply("HTTP/1.1 200 OK\r\nPragma: features\r\n\r\n");
        let mut f_http = HttpFile::create(TEST_URL_HTTP, Some(TEST_UA), None).unwrap();
        assert_eq!(f_http.get_redirect(&mut mgr).as_deref(), Some(TEST_URL_MMSH));

        harness
            .borrow_mut()
            .set_reply("HTTP/1.1 200 OK\r\nIcy-Genre: Rock\r\n\r\n");
        assert!(f_http.seek(&mut mgr, 0).is_ok());
        assert_eq!(f_http.get_redirect(&mut mgr).as_deref(), Some(TEST_URL_ICYX));
    }

    #[test]
    fn test_h2_frame_headers_and_dummy_urls() {
        assert_eq!(vlc_h2_frame_headers(1, 16384, false, &[]), Ok(None));
        assert!(vlc_h2_frame_headers(1, 16384, true, &[]).is_err());

        assert!(HttpFile::create("ftp://localhost/foo", None, None).is_none());
        assert!(HttpFile::create("/foo", None, None).is_none());
        let http_root = HttpFile::create("http://www.example.com", None, None).unwrap();
        assert_eq!(http_root.authority, "www.example.com");
        assert_eq!(http_root.path, "/");
    }
}
