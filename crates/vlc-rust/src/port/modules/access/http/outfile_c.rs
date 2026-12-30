//! Pure-Rust port of `videolan/vlc` `modules/access/http/outfile.c`
//! (and its public interface from `modules/access/http/outfile.h`:
//! HTTP write-only output file via `PUT` + `Expect: 100-continue`).
//!
//! Upstream provenance: `videolan/vlc` — `modules/access/http/outfile.c`
//! Copyright (C) 2015, 2020 Rémi Denis-Courmont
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
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// Parsed HTTP/HTTPS target URL components used by `vlc_http_outfile_create`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHttpOutfileUrl {
    /// Protocol scheme (e.g., `"http"` or `"https"`).
    pub protocol: String,
    /// Target host name or IPv6 literal (without brackets).
    pub host: String,
    /// Target TCP port (`0` when unspecified).
    pub port: u16,
    /// Request path (defaults to `"/"` when absent).
    pub path: String,
    /// Optional query string without leading `'?'`.
    pub option: Option<String>,
}

impl VlcHttpOutfileUrl {
    /// Returns the request target (`path` or `path?option`), matching `outfile.c`.
    pub fn path_with_options(&self) -> String {
        match &self.option {
            Some(opt) => format!("{}?{}", self.path, opt),
            None => self.path.clone(),
        }
    }
}

/// Cookie stored in an HTTP cookie jar (`struct vlc_http_cookie_jar_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub secure: bool,
}

/// Minimal HTTP cookie jar (`struct vlc_http_cookie_jar_t`) for outgoing `Cookie` headers.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HttpCookieJar {
    cookies: Vec<HttpCookie>,
}

impl HttpCookieJar {
    /// Creates an empty cookie jar.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a cookie into the jar.
    pub fn add(&mut self, cookie: HttpCookie) {
        self.cookies.push(cookie);
    }

    /// Formats the `Cookie` header value matching `(secure, host, path)`, if any.
    pub fn format_cookie_header(&self, secure: bool, host: &str, path: &str) -> Option<String> {
        let host_lower = host.to_ascii_lowercase();
        let mut pairs = Vec::new();
        for c in &self.cookies {
            if c.secure && !secure {
                continue;
            }
            let domain_lower = c.domain.trim_start_matches('.').to_ascii_lowercase();
            let domain_matches = host_lower == domain_lower
                || (host_lower.len() > domain_lower.len()
                    && host_lower.ends_with(&domain_lower)
                    && host_lower.as_bytes()[host_lower.len() - domain_lower.len() - 1] == b'.');
            if !domain_matches {
                continue;
            }
            if !path.starts_with(&c.path) {
                continue;
            }
            pairs.push(format!("{}={}", c.name, c.value));
        }
        if pairs.is_empty() {
            None
        } else {
            Some(pairs.join("; "))
        }
    }
}

/// Outgoing HTTP request descriptor built by `vlc_http_outfile_create`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpOutfileRequest {
    pub method: String,
    pub scheme: String,
    pub authority: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl HttpOutfileRequest {
    /// Creates an HTTP request (`vlc_http_req_create`).
    pub fn new(
        method: impl Into<String>,
        scheme: impl Into<String>,
        authority: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            method: method.into(),
            scheme: scheme.into(),
            authority: authority.into(),
            path: path.into(),
            headers: Vec::new(),
        }
    }

    /// Appends a header field (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push((name.into(), value.into()));
    }

    /// Sets the `User-Agent` header (`vlc_http_msg_add_agent`).
    pub fn add_agent(&mut self, ua: &str) -> VlcResult<()> {
        if has_crlf_or_nul(ua) {
            return Err(VlcError::InvalidArg(
                "user-agent contains control characters".to_owned(),
            ));
        }
        self.add_header("User-Agent", ua);
        Ok(())
    }

    /// Adds HTTP Basic credentials (`vlc_http_msg_add_creds_basic`).
    pub fn add_creds_basic(&mut self, proxy: bool, user: &str, pwd: &str) -> VlcResult<()> {
        let token = encode_basic_credentials(user, pwd)?;
        let header_name = if proxy {
            "Proxy-Authorization"
        } else {
            "Authorization"
        };
        self.add_header(header_name, format!("Basic {token}"));
        Ok(())
    }

    /// Adds `Cookie` header from the cookie jar (`vlc_http_msg_add_cookies`).
    pub fn add_cookies(&mut self, jar: Option<&HttpCookieJar>, secure: bool, host: &str) {
        if let Some(jar) = jar {
            if let Some(cookie_val) = jar.format_cookie_header(secure, host, &self.path) {
                self.add_header("Cookie", cookie_val);
            }
        }
    }

    /// Case-insensitive header lookup (`vlc_http_msg_get_header`).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Active HTTP response stream backing an open `VlcHttpOutfile`.
///
/// Mirrors the `struct vlc_http_msg *` / `struct vlc_http_stream *` operations
/// exercised in `outfile.c`: `vlc_http_msg_get_status`, `vlc_http_msg_write`,
/// `vlc_http_msg_iterate`, and `vlc_http_msg_destroy`.
pub trait HttpOutfileStream {
    /// Returns the HTTP status code of the current response message (`vlc_http_msg_get_status`).
    fn status(&self) -> i32;

    /// Queues a payload data block (`b`) or end-of-stream (`eos = true`) (`vlc_http_msg_write`).
    ///
    /// Returns the number of payload bytes written on success.
    fn write(&mut self, data: Option<&[u8]>, eos: bool) -> VlcResult<usize>;

    /// Discards the current 1xx continuation headers and retrieves the next
    /// response header's status code (`vlc_http_msg_iterate` + `vlc_http_msg_get_status`).
    fn iterate_status(&mut self) -> VlcResult<i32>;

    /// Releases the underlying HTTP message/stream (`vlc_http_msg_destroy`).
    fn destroy(&mut self) {}
}

/// HTTP connection manager interface required by `vlc_http_outfile_create` (`struct vlc_http_mgr`).
pub trait HttpOutfileMgr {
    /// Returns the manager's cookie jar, if configured (`vlc_http_mgr_get_jar`).
    fn jar(&self) -> Option<&HttpCookieJar> {
        None
    }

    /// Sends an HTTP request and returns the initial response message (`vlc_http_mgr_request`).
    fn request(
        &mut self,
        https: bool,
        host: &str,
        port: u16,
        req: &HttpOutfileRequest,
        idempotent: bool,
        payload: bool,
    ) -> VlcResult<Box<dyn HttpOutfileStream>>;
}

/// HTTP write-only output file (`struct vlc_http_outfile`).
///
/// Wraps the `1xx` interim HTTP response stream returned for a `PUT` request
/// with `Expect: 100-continue`.
pub struct VlcHttpOutfile {
    stream: Option<Box<dyn HttpOutfileStream>>,
}

/// C-style alias matching `struct vlc_http_outfile`.
#[allow(non_camel_case_types)]
pub type vlc_http_outfile = VlcHttpOutfile;

impl fmt::Debug for VlcHttpOutfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpOutfile")
            .field("open", &self.stream.is_some())
            .finish()
    }
}

impl Drop for VlcHttpOutfile {
    fn drop(&mut self) {
        if let Some(mut stream) = self.stream.take() {
            stream.destroy();
        }
    }
}

impl VlcHttpOutfile {
    /// Creates an HTTP write-only output file (`vlc_http_outfile_create`).
    ///
    /// Parses `uri` (requiring `http` or `https` and a non-empty host), constructs
    /// an HTTP `PUT` request with `Expect: 100-continue`, optional Basic auth
    /// credentials, optional `User-Agent`, and cookies, dispatches the request
    /// (`idempotent = false`, `payload = true`), and verifies that the initial
    /// response status is in the `1xx` (`100..200`) range.
    pub fn create<M: HttpOutfileMgr + ?Sized>(
        mgr: &mut M,
        uri: &str,
        ua: Option<&str>,
        user: Option<&str>,
        pwd: Option<&str>,
    ) -> VlcResult<Self> {
        let url = parse_http_url(uri)?;

        let secure = if url.protocol.eq_ignore_ascii_case("https") {
            true
        } else if url.protocol.eq_ignore_ascii_case("http") {
            false
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported URI scheme: {}",
                url.protocol
            )));
        };

        let authority = format_http_authority(&url.host, url.port);
        let path_with_options = url.path_with_options();

        let mut req = HttpOutfileRequest::new("PUT", &url.protocol, authority, path_with_options);
        req.add_header("Expect", "100-continue");

        if let (Some(u), Some(p)) = (user, pwd) {
            req.add_creds_basic(false, u, p)?;
        }
        if let Some(agent) = ua {
            req.add_agent(agent)?;
        }

        req.add_cookies(mgr.jar(), secure, &url.host);

        let mut resp = mgr.request(secure, &url.host, url.port, &req, false, true)?;
        let status = resp.status();

        // Upstream FIXME: check that HTTP version >= 1.1
        if !(100..200).contains(&status) {
            resp.destroy();
            return Err(VlcError::Io(format!(
                "expected 1xx continuation status for PUT, got {status}"
            )));
        }

        Ok(Self { stream: Some(resp) })
    }

    /// Writes a `VlcFrame` payload block (`vlc_http_outfile_write`).
    pub fn write_frame(&mut self, block: &VlcFrame) -> VlcResult<usize> {
        self.write(&block.data)
    }

    /// Writes raw payload bytes with `eos = false` (`vlc_http_outfile_write`).
    pub fn write(&mut self, data: &[u8]) -> VlcResult<usize> {
        let stream = self
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("HTTP output file is already closed".to_owned()))?;
        stream.write(Some(data), false)
    }

    /// Signals end-of-stream, awaits the final HTTP response headers, and validates
    /// a `2xx` status code (`vlc_http_outfile_close`).
    pub fn close(mut self) -> VlcResult<()> {
        let mut stream = self
            .stream
            .take()
            .ok_or_else(|| VlcError::InvalidArg("HTTP output file is already closed".to_owned()))?;

        if let Err(err) = stream.write(None, true) {
            stream.destroy();
            return Err(err);
        }

        let status = match stream.iterate_status() {
            Ok(s) => s,
            Err(err) => {
                stream.destroy();
                return Err(err);
            }
        };

        // Upstream TODO: store cookies?
        stream.destroy();

        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(VlcError::Io(format!(
                "HTTP PUT failed with final status {status}"
            )))
        }
    }
}

/// C-style constructor wrapper (`vlc_http_outfile_create`).
pub fn vlc_http_outfile_create<M: HttpOutfileMgr + ?Sized>(
    mgr: &mut M,
    uri: &str,
    ua: Option<&str>,
    user: Option<&str>,
    pwd: Option<&str>,
) -> VlcResult<VlcHttpOutfile> {
    VlcHttpOutfile::create(mgr, uri, ua, user, pwd)
}

/// C-style write wrapper (`vlc_http_outfile_write`).
pub fn vlc_http_outfile_write(file: &mut VlcHttpOutfile, block: &VlcFrame) -> VlcResult<usize> {
    file.write_frame(block)
}

/// C-style close wrapper (`vlc_http_outfile_close`).
///
/// Returns `Ok(())` on `2xx` final response status (matching C return `0`), or
/// `Err(...)` on error or non-`2xx` status (matching C return `-1`).
pub fn vlc_http_outfile_close(file: VlcHttpOutfile) -> VlcResult<()> {
    file.close()
}

/// Formats an HTTP authority string from `host` and `port` (`vlc_http_authority`).
///
/// IPv6 literals containing `':'` are wrapped in `[...]` if not already bracketed;
/// a non-zero `port` is appended as `:<port>`.
pub fn format_http_authority(host: &str, port: u16) -> String {
    let bracketed_host = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_owned()
    };
    if port != 0 {
        format!("{bracketed_host}:{port}")
    } else {
        bracketed_host
    }
}

/// Parses an absolute URI into `VlcHttpOutfileUrl` (`vlc_UrlParse` subset for HTTP).
pub fn parse_http_url(uri: &str) -> VlcResult<VlcHttpOutfileUrl> {
    let (protocol, rest) = uri
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg("missing URI scheme".to_owned()))?;
    if protocol.is_empty() {
        return Err(VlcError::InvalidArg("empty URI scheme".to_owned()));
    }

    // Strip optional fragment (#...).
    let before_fragment = rest.split('#').next().unwrap_or(rest);

    // Split authority from path/query.
    let (authority_raw, path_and_query) = match before_fragment.find(['/', '?']) {
        Some(idx) => (&before_fragment[..idx], &before_fragment[idx..]),
        None => (before_fragment, ""),
    };

    // Strip optional userinfo (`user:pass@`).
    let host_port = match authority_raw.rsplit_once('@') {
        Some((_, hp)) => hp,
        None => authority_raw,
    };

    if host_port.is_empty() {
        return Err(VlcError::InvalidArg("missing URI host".to_owned()));
    }

    let (host, port) = parse_host_port(host_port)?;
    if host.is_empty() {
        return Err(VlcError::InvalidArg("empty URI host".to_owned()));
    }

    let (raw_path, option) = match path_and_query.split_once('?') {
        Some((p, q)) => (p, Some(q.to_owned())),
        None => (path_and_query, None),
    };

    let path = if raw_path.is_empty() {
        "/".to_owned()
    } else {
        raw_path.to_owned()
    };

    Ok(VlcHttpOutfileUrl {
        protocol: protocol.to_owned(),
        host,
        port,
        path,
        option,
    })
}

fn parse_host_port(host_port: &str) -> VlcResult<(String, u16)> {
    if let Some(after_bracket) = host_port.strip_prefix('[') {
        let end = after_bracket
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host bracket".to_owned()))?;
        let host = &after_bracket[..end];
        let remainder = &after_bracket[end + 1..];
        if remainder.is_empty() {
            return Ok((host.to_owned(), 0));
        }
        let port_str = remainder
            .strip_prefix(':')
            .ok_or_else(|| VlcError::InvalidArg("invalid port separator after IPv6 host".to_owned()))?;
        let port = parse_port_str(port_str)?;
        return Ok((host.to_owned(), port));
    }

    if let Some((host, port_str)) = host_port.rsplit_once(':') {
        if port_str.is_empty() {
            return Ok((host.to_owned(), 0));
        }
        let port = parse_port_str(port_str)?;
        return Ok((host.to_owned(), port));
    }

    Ok((host_port.to_owned(), 0))
}

fn parse_port_str(port_str: &str) -> VlcResult<u16> {
    port_str
        .parse::<u16>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid TCP port: {port_str}")))
}

fn has_crlf_or_nul(s: &str) -> bool {
    s.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
}

/// Encodes `user:pwd` as Base64 for HTTP Basic authentication (RFC 7617).
pub fn encode_basic_credentials(user: &str, pwd: &str) -> VlcResult<String> {
    if user.contains(':') || has_crlf_or_nul(user) || has_crlf_or_nul(pwd) {
        return Err(VlcError::InvalidArg(
            "invalid characters in HTTP Basic credentials".to_owned(),
        ));
    }
    let raw = format!("{user}:{pwd}");
    Ok(base64_encode(raw.as_bytes()))
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };

        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct RecordedState {
        requests: Vec<(bool, String, u16, HttpOutfileRequest, bool, bool)>,
        written: Vec<u8>,
        eos_sent: bool,
        destroyed: bool,
    }

    struct MockStream {
        initial_status: i32,
        final_status: Result<i32, VlcError>,
        write_error_on_eos: bool,
        state: Rc<RefCell<RecordedState>>,
    }

    impl HttpOutfileStream for MockStream {
        fn status(&self) -> i32 {
            self.initial_status
        }

        fn write(&mut self, data: Option<&[u8]>, eos: bool) -> VlcResult<usize> {
            let mut st = self.state.borrow_mut();
            if eos {
                st.eos_sent = true;
                if self.write_error_on_eos {
                    return Err(VlcError::Io("eos write failed".to_owned()));
                }
                return Ok(0);
            }
            if let Some(bytes) = data {
                st.written.extend_from_slice(bytes);
                Ok(bytes.len())
            } else {
                Ok(0)
            }
        }

        fn iterate_status(&mut self) -> VlcResult<i32> {
            self.final_status.clone()
        }

        fn destroy(&mut self) {
            self.state.borrow_mut().destroyed = true;
        }
    }

    struct MockMgr {
        jar: Option<HttpCookieJar>,
        initial_status: i32,
        final_status: Result<i32, VlcError>,
        write_error_on_eos: bool,
        state: Rc<RefCell<RecordedState>>,
    }

    impl MockMgr {
        fn new(initial_status: i32, final_status: Result<i32, VlcError>) -> Self {
            Self {
                jar: None,
                initial_status,
                final_status,
                write_error_on_eos: false,
                state: Rc::new(RefCell::new(RecordedState::default())),
            }
        }
    }

    impl HttpOutfileMgr for MockMgr {
        fn jar(&self) -> Option<&HttpCookieJar> {
            self.jar.as_ref()
        }

        fn request(
            &mut self,
            https: bool,
            host: &str,
            port: u16,
            req: &HttpOutfileRequest,
            idempotent: bool,
            payload: bool,
        ) -> VlcResult<Box<dyn HttpOutfileStream>> {
            self.state.borrow_mut().requests.push((
                https,
                host.to_owned(),
                port,
                req.clone(),
                idempotent,
                payload,
            ));
            Ok(Box::new(MockStream {
                initial_status: self.initial_status,
                final_status: self.final_status.clone(),
                write_error_on_eos: self.write_error_on_eos,
                state: Rc::clone(&self.state),
            }))
        }
    }

    #[test]
    fn creates_writes_and_closes_put_outfile() {
        let mut jar = HttpCookieJar::new();
        jar.add(HttpCookie {
            name: "sid".to_owned(),
            value: "xyz".to_owned(),
            domain: "upload.example.com".to_owned(),
            path: "/files".to_owned(),
            secure: true,
        });

        let mut mgr = MockMgr::new(100, Ok(201));
        mgr.jar = Some(jar);

        let mut out = vlc_http_outfile_create(
            &mut mgr,
            "https://upload.example.com:8443/files/clip.ts?token=abc",
            Some("VLC/4.0"),
            Some("alice"),
            Some("secret"),
        )
        .expect("100 Continue should allow outfile creation");

        let frame = VlcFrame::new(b"hello ".to_vec());
        assert_eq!(vlc_http_outfile_write(&mut out, &frame).unwrap(), 6);
        assert_eq!(out.write(b"world").unwrap(), 5);

        vlc_http_outfile_close(out).expect("201 Created should close cleanly");

        let st = mgr.state.borrow();
        assert_eq!(st.requests.len(), 1);
        let (https, host, port, req, idempotent, payload) = &st.requests[0];
        assert!(*https);
        assert_eq!(host, "upload.example.com");
        assert_eq!(*port, 8443);
        assert!(!*idempotent);
        assert!(*payload);
        assert_eq!(req.method, "PUT");
        assert_eq!(req.authority, "upload.example.com:8443");
        assert_eq!(req.path, "/files/clip.ts?token=abc");
        assert_eq!(req.get_header("Expect"), Some("100-continue"));
        assert_eq!(req.get_header("User-Agent"), Some("VLC/4.0"));
        assert_eq!(req.get_header("Authorization"), Some("Basic YWxpY2U6c2VjcmV0"));
        assert_eq!(req.get_header("Cookie"), Some("sid=xyz"));
        assert_eq!(st.written, b"hello world");
        assert!(st.eos_sent);
        assert!(st.destroyed);
    }

    #[test]
    fn rejects_non_1xx_initial_status_and_destroys_stream() {
        let mut mgr = MockMgr::new(403, Ok(403));
        let err = vlc_http_outfile_create(&mut mgr, "http://example.com/out.bin", None, None, None)
            .unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
        assert!(mgr.state.borrow().destroyed);
    }

    #[test]
    fn rejects_unsupported_scheme_and_non_2xx_close() {
        let mut mgr = MockMgr::new(100, Ok(500));
        let err = vlc_http_outfile_create(&mut mgr, "ftp://example.com/out.bin", None, None, None)
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let out = vlc_http_outfile_create(&mut mgr, "http://[::1]:8080/up", None, None, None)
            .expect("100 Continue should succeed");
        let close_err = vlc_http_outfile_close(out).unwrap_err();
        assert!(matches!(close_err, VlcError::Io(_)));
        let st = mgr.state.borrow();
        assert_eq!(st.requests[0].3.authority, "[::1]:8080");
        assert!(st.eos_sent);
        assert!(st.destroyed);
    }

    #[test]
    fn handles_eos_write_error_on_close() {
        let mut mgr = MockMgr::new(100, Ok(200));
        mgr.write_error_on_eos = true;
        let out = vlc_http_outfile_create(&mut mgr, "http://example.com", None, None, None)
            .expect("100 Continue should succeed");
        let err = vlc_http_outfile_close(out).unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
        let st = mgr.state.borrow();
        assert_eq!(st.requests[0].3.path, "/");
        assert!(st.destroyed);
    }
}
