//! Pure-Rust port of `videolan/vlc` `modules/access/http/outfile.h`
//! (HTTP write-only file interface and PUT upload session state).
//!
//! Upstream provenance:
//! - Original file: `modules/access/http/outfile.h`
//! - Copyright (C) 2015, 2020 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`) / GPL-2.0-or-later, matching upstream VLC.

use std::fmt;

use crate::prelude::*;

/// Default TCP port for unencrypted HTTP (`80`).
pub const VLC_HTTP_DEFAULT_PORT: u16 = 80;

/// Default TCP port for HTTPS (`443`).
pub const VLC_HTTPS_DEFAULT_PORT: u16 = 443;

/// Expected `100-continue` header value sent on HTTP PUT output requests.
pub const VLC_HTTP_EXPECT_CONTINUE: &str = "100-continue";

/// HTTP cookie entry stored by [`VlcHttpMgr`] for outgoing `Cookie` headers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHttpOutfileCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub secure: bool,
}

/// Outgoing HTTP `PUT` request metadata built by [`vlc_http_outfile_create`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHttpOutfileRequest {
    pub method: String,
    pub scheme: String,
    pub authority: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl VlcHttpOutfileRequest {
    /// Returns the first header value matching `name` (ASCII case-insensitive).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Active outgoing HTTP payload stream used by [`VlcHttpOutfile`].
pub trait VlcHttpOutfileStream: Send {
    /// Writes a chunk of payload bytes to the HTTP request body.
    fn write_chunk(&mut self, data: &[u8]) -> VlcResult<usize>;

    /// Finalizes the request body and returns the final HTTP response status code.
    fn finish(&mut self) -> VlcResult<u16>;
}

/// Pluggable transport backend used by [`VlcHttpMgr`] to open HTTP `PUT` streams.
pub trait VlcHttpOutfileTransport: Send {
    /// Sends the initial `PUT` request headers and returns the interim HTTP status
    /// code (expected `1xx`, e.g. `100 Continue`) together with the body stream.
    fn open_put(
        &mut self,
        req: &VlcHttpOutfileRequest,
        secure: bool,
        host: &str,
        port: u16,
    ) -> VlcResult<(u16, Box<dyn VlcHttpOutfileStream>)>;
}

/// HTTP connection manager (`struct vlc_http_mgr`) for creating HTTP output files.
pub struct VlcHttpMgr {
    default_user_agent: Option<String>,
    cookies: Vec<VlcHttpOutfileCookie>,
    transport: Option<Box<dyn VlcHttpOutfileTransport>>,
    created_count: u64,
}

/// C-style type alias matching `struct vlc_http_mgr`.
#[allow(non_camel_case_types)]
pub type vlc_http_mgr = VlcHttpMgr;

impl fmt::Debug for VlcHttpMgr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpMgr")
            .field("default_user_agent", &self.default_user_agent)
            .field("cookie_count", &self.cookies.len())
            .field("has_transport", &self.transport.is_some())
            .field("created_count", &self.created_count)
            .finish()
    }
}

impl Default for VlcHttpMgr {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHttpMgr {
    /// Creates an empty HTTP connection manager without a transport attached.
    pub fn new() -> Self {
        Self {
            default_user_agent: None,
            cookies: Vec::new(),
            transport: None,
            created_count: 0,
        }
    }

    /// Creates an HTTP connection manager with the given transport backend.
    pub fn with_transport(transport: Box<dyn VlcHttpOutfileTransport>) -> Self {
        Self {
            default_user_agent: None,
            cookies: Vec::new(),
            transport: Some(transport),
            created_count: 0,
        }
    }

    /// Sets or replaces the transport backend.
    pub fn set_transport(&mut self, transport: Box<dyn VlcHttpOutfileTransport>) {
        self.transport = Some(transport);
    }

    /// Sets a fallback `User-Agent` used when `ua` is `None`.
    pub fn set_default_user_agent(&mut self, ua: impl Into<String>) {
        self.default_user_agent = Some(ua.into());
    }

    /// Returns the configured default `User-Agent`, if any.
    pub fn default_user_agent(&self) -> Option<&str> {
        self.default_user_agent.as_deref()
    }

    /// Registers a cookie in the manager's jar for matching outgoing requests.
    pub fn add_cookie(&mut self, cookie: VlcHttpOutfileCookie) {
        if let Some(existing) = self.cookies.iter_mut().find(|c| {
            c.domain.eq_ignore_ascii_case(&cookie.domain)
                && c.path == cookie.path
                && c.name == cookie.name
        }) {
            *existing = cookie;
        } else {
            self.cookies.push(cookie);
        }
    }

    /// Returns the number of HTTP output files successfully opened via this manager.
    pub fn created_count(&self) -> u64 {
        self.created_count
    }

    fn format_cookie_header(&self, host: &str, path: &str, secure: bool) -> Option<String> {
        let matched: Vec<String> = self
            .cookies
            .iter()
            .filter(|c| {
                (!c.secure || secure)
                    && cookie_domain_matches(host, &c.domain)
                    && cookie_path_matches(path, &c.path)
            })
            .map(|c| format!("{}={}", c.name, c.value))
            .collect();
        if matched.is_empty() {
            None
        } else {
            Some(matched.join("; "))
        }
    }
}

/// HTTP write-only output file (`struct vlc_http_outfile`).
pub struct VlcHttpOutfile {
    url: String,
    secure: bool,
    host: String,
    port: u16,
    request: VlcHttpOutfileRequest,
    initial_status: u16,
    bytes_written: u64,
    closed: bool,
    stream: Box<dyn VlcHttpOutfileStream>,
}

/// C-style type alias matching `struct vlc_http_outfile`.
#[allow(non_camel_case_types)]
pub type vlc_http_outfile = VlcHttpOutfile;

impl fmt::Debug for VlcHttpOutfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpOutfile")
            .field("url", &self.url)
            .field("secure", &self.secure)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("initial_status", &self.initial_status)
            .field("bytes_written", &self.bytes_written)
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcHttpOutfile {
    /// Returns the original target URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns `true` if the target uses `https://`.
    pub fn is_secure(&self) -> bool {
        self.secure
    }

    /// Returns the target hostname.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Returns the resolved TCP port (`80` for HTTP, `443` for HTTPS when omitted).
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the `PUT` request metadata sent to open this output file.
    pub fn request(&self) -> &VlcHttpOutfileRequest {
        &self.request
    }

    /// Returns the interim `1xx` HTTP status code received upon opening.
    pub const fn initial_status(&self) -> u16 {
        self.initial_status
    }

    /// Returns the total number of payload bytes written so far.
    pub const fn bytes_written(&self) -> u64 {
        self.bytes_written
    }

    /// Writes a frame/block of payload bytes to the HTTP output file.
    pub fn write(&mut self, block: &VlcFrame) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg(
                "cannot write to closed HTTP output file".to_string(),
            ));
        }
        if block.data.is_empty() {
            return Ok(0);
        }
        let written = self.stream.write_chunk(&block.data)?;
        self.bytes_written = self.bytes_written.saturating_add(written as u64);
        Ok(written)
    }

    /// Finalizes the upload and checks that the server returned a `2xx` status.
    pub fn close(mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        let status = self.stream.finish()?;
        if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(VlcError::Io(format!(
                "HTTP PUT upload failed with status {status}"
            )))
        }
    }
}

struct ParsedOutfileUrl {
    secure: bool,
    scheme: String,
    host: String,
    port: u16,
    explicit_port: Option<u16>,
    path: String,
}

fn parse_outfile_url(url: &str) -> VlcResult<ParsedOutfileUrl> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(
            "HTTP output file URL must not be empty".to_string(),
        ));
    }

    let scheme_pos = trimmed.find("://").ok_or_else(|| {
        VlcError::InvalidArg(format!("missing URI scheme in URL: {url}"))
    })?;
    let raw_scheme = &trimmed[..scheme_pos];
    let (secure, scheme, default_port) = if raw_scheme.eq_ignore_ascii_case("https") {
        (true, "https".to_string(), VLC_HTTPS_DEFAULT_PORT)
    } else if raw_scheme.eq_ignore_ascii_case("http") {
        (false, "http".to_string(), VLC_HTTP_DEFAULT_PORT)
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported URI scheme for HTTP output file: {raw_scheme}"
        )));
    };

    let after_scheme = &trimmed[scheme_pos + 3..];
    // Strip any fragment (#...) as HTTP request targets exclude fragments.
    let without_fragment = match after_scheme.find('#') {
        Some(idx) => &after_scheme[..idx],
        None => after_scheme,
    };

    let (authority, path) = match without_fragment.find(['/', '?']) {
        Some(idx) => {
            let auth = &without_fragment[..idx];
            let tail = &without_fragment[idx..];
            let req_path = if tail.starts_with('/') {
                tail.to_string()
            } else {
                format!("/{tail}")
            };
            (auth, req_path)
        }
        None => (without_fragment, "/".to_string()),
    };

    if authority.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "missing host authority in URL: {url}"
        )));
    }

    let hostport = match authority.rsplit_once('@') {
        Some((_, hp)) => hp,
        None => authority,
    };

    let (host, explicit_port) = if let Some(after_bracket) = hostport.strip_prefix('[') {
        let close_idx = after_bracket.find(']').ok_or_else(|| {
            VlcError::InvalidArg(format!("unclosed IPv6 host bracket in URL: {url}"))
        })?;
        let ipv6_host = &after_bracket[..close_idx];
        if ipv6_host.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "empty IPv6 host in URL: {url}"
            )));
        }
        let remainder = &after_bracket[close_idx + 1..];
        let port = if remainder.is_empty() {
            None
        } else if let Some(port_str) = remainder.strip_prefix(':') {
            Some(parse_port(port_str)?)
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected authority suffix in URL: {remainder}"
            )));
        };
        (ipv6_host.to_string(), port)
    } else if let Some((h, port_str)) = hostport.rsplit_once(':') {
        if h.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty host in URL: {url}")));
        }
        (h.to_string(), Some(parse_port(port_str)?))
    } else {
        if hostport.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty host in URL: {url}")));
        }
        (hostport.to_string(), None)
    };

    if host
        .bytes()
        .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return Err(VlcError::InvalidArg(format!(
            "invalid whitespace or control character in host: {host:?}"
        )));
    }

    let port = explicit_port.unwrap_or(default_port);

    Ok(ParsedOutfileUrl {
        secure,
        scheme,
        host,
        port,
        explicit_port,
        path,
    })
}

fn parse_port(port_str: &str) -> VlcResult<u16> {
    let port: u16 = port_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port in URL: {port_str}")))?;
    if port == 0 {
        return Err(VlcError::InvalidArg("TCP port 0 is invalid".to_string()));
    }
    Ok(port)
}

/// Formats an HTTP `Host` / `:authority` header value (`vlc_http_authority`).
pub fn format_http_authority(host: &str, port: Option<u16>) -> String {
    let is_ipv6 = host.contains(':') && !host.starts_with('[');
    match (is_ipv6, port) {
        (true, Some(p)) => format!("[{host}]:{p}"),
        (true, None) => format!("[{host}]"),
        (false, Some(p)) => format!("{host}:{p}"),
        (false, None) => host.to_string(),
    }
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn cookie_domain_matches(host: &str, cookie_domain: &str) -> bool {
    let trimmed = cookie_domain.trim_start_matches('.');
    if trimmed.is_empty() {
        return false;
    }
    if host.eq_ignore_ascii_case(trimmed) {
        return true;
    }
    if host.len() > trimmed.len() {
        let offset = host.len() - trimmed.len();
        return host.as_bytes()[offset - 1] == b'.'
            && host[offset..].eq_ignore_ascii_case(trimmed);
    }
    false
}

fn cookie_path_matches(req_path: &str, cookie_path: &str) -> bool {
    let path_only = req_path.split('?').next().unwrap_or(req_path);
    if cookie_path.is_empty() || cookie_path == "/" {
        return path_only.starts_with('/');
    }
    if !path_only.starts_with(cookie_path) {
        return false;
    }
    path_only.len() == cookie_path.len()
        || cookie_path.ends_with('/')
        || path_only.as_bytes()[cookie_path.len()] == b'/'
}

/// Creates an HTTP output file (`vlc_http_outfile_create`).
///
/// Initiates an HTTP `PUT` request with `Expect: 100-continue`, optional
/// HTTP Basic authentication (`user` and `pwd`), optional `User-Agent` (`ua`),
/// and matching cookies from `mgr`. Succeeds only when the server replies with
/// an interim `1xx` status code (e.g. `100 Continue`).
pub fn vlc_http_outfile_create(
    mgr: &mut VlcHttpMgr,
    url: &str,
    ua: Option<&str>,
    user: Option<&str>,
    pwd: Option<&str>,
) -> VlcResult<VlcHttpOutfile> {
    let parsed = parse_outfile_url(url)?;
    let authority = format_http_authority(&parsed.host, parsed.explicit_port);

    let mut headers = vec![("Expect".to_string(), VLC_HTTP_EXPECT_CONTINUE.to_string())];

    if let (Some(u), Some(p)) = (user, pwd) {
        let token = encode_base64(format!("{u}:{p}").as_bytes());
        headers.push(("Authorization".to_string(), format!("Basic {token}")));
    }

    if let Some(agent) = ua.or(mgr.default_user_agent.as_deref()) {
        headers.push(("User-Agent".to_string(), agent.to_string()));
    }

    if let Some(cookie_hdr) = mgr.format_cookie_header(&parsed.host, &parsed.path, parsed.secure) {
        headers.push(("Cookie".to_string(), cookie_hdr));
    }

    let request = VlcHttpOutfileRequest {
        method: "PUT".to_string(),
        scheme: parsed.scheme,
        authority,
        path: parsed.path,
        headers,
    };

    let transport = mgr.transport.as_mut().ok_or_else(|| {
        VlcError::Unsupported("no HTTP outfile transport configured on manager".to_string())
    })?;

    let (initial_status, stream) =
        transport.open_put(&request, parsed.secure, &parsed.host, parsed.port)?;

    if !(100..200).contains(&initial_status) {
        return Err(VlcError::Io(format!(
            "HTTP PUT rejected before upload with status {initial_status}"
        )));
    }

    mgr.created_count = mgr.created_count.saturating_add(1);

    Ok(VlcHttpOutfile {
        url: url.trim().to_string(),
        secure: parsed.secure,
        host: parsed.host,
        port: parsed.port,
        request,
        initial_status,
        bytes_written: 0,
        closed: false,
        stream,
    })
}

/// Writes data to an HTTP output file (`vlc_http_outfile_write`).
///
/// Writes the payload bytes of `block` and returns the number of bytes written.
pub fn vlc_http_outfile_write(file: &mut VlcHttpOutfile, block: &VlcFrame) -> VlcResult<usize> {
    file.write(block)
}

/// Closes an HTTP output file (`vlc_http_outfile_close`).
///
/// Flushes the upload stream and verifies that the server responded with a
/// `2xx` success status code.
pub fn vlc_http_outfile_close(file: VlcHttpOutfile) -> VlcResult<()> {
    file.close()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct RecordedPut {
        secure: bool,
        host: String,
        port: u16,
        req: VlcHttpOutfileRequest,
        body: Vec<u8>,
        finished: bool,
    }

    struct MockOutfileStream {
        recorded: Arc<Mutex<RecordedPut>>,
        final_status: u16,
    }

    impl VlcHttpOutfileStream for MockOutfileStream {
        fn write_chunk(&mut self, data: &[u8]) -> VlcResult<usize> {
            let mut guard = self.recorded.lock().expect("lock recorded");
            guard.body.extend_from_slice(data);
            Ok(data.len())
        }

        fn finish(&mut self) -> VlcResult<u16> {
            let mut guard = self.recorded.lock().expect("lock recorded");
            guard.finished = true;
            Ok(self.final_status)
        }
    }

    struct MockOutfileTransport {
        initial_status: u16,
        final_status: u16,
        last_put: Arc<Mutex<Option<Arc<Mutex<RecordedPut>>>>>,
    }

    impl MockOutfileTransport {
        fn new(initial_status: u16, final_status: u16) -> Self {
            Self {
                initial_status,
                final_status,
                last_put: Arc::new(Mutex::new(None)),
            }
        }
    }

    impl VlcHttpOutfileTransport for MockOutfileTransport {
        fn open_put(
            &mut self,
            req: &VlcHttpOutfileRequest,
            secure: bool,
            host: &str,
            port: u16,
        ) -> VlcResult<(u16, Box<dyn VlcHttpOutfileStream>)> {
            let rec = Arc::new(Mutex::new(RecordedPut {
                secure,
                host: host.to_string(),
                port,
                req: req.clone(),
                body: Vec::new(),
                finished: false,
            }));
            *self.last_put.lock().expect("lock last_put") = Some(Arc::clone(&rec));
            Ok((
                self.initial_status,
                Box::new(MockOutfileStream {
                    recorded: rec,
                    final_status: self.final_status,
                }),
            ))
        }
    }

    #[test]
    fn create_write_and_close_put_upload() {
        let transport = MockOutfileTransport::new(100, 201);
        let last_put = Arc::clone(&transport.last_put);

        let mut mgr = VlcHttpMgr::with_transport(Box::new(transport));
        mgr.add_cookie(VlcHttpOutfileCookie {
            name: "session".to_string(),
            value: "xyz".to_string(),
            domain: ".example.org".to_string(),
            path: "/upload".to_string(),
            secure: true,
        });

        let mut out = vlc_http_outfile_create(
            &mut mgr,
            "https://upload.example.org:8443/upload/video.ts?part=1",
            Some("MediaStrike/1.0"),
            Some("Aladdin"),
            Some("open sesame"),
        )
        .expect("PUT 100-continue should succeed");

        assert!(out.is_secure());
        assert_eq!(out.host(), "upload.example.org");
        assert_eq!(out.port(), 8443);
        assert_eq!(out.initial_status(), 100);
        assert_eq!(mgr.created_count(), 1);

        assert_eq!(out.request().method, "PUT");
        assert_eq!(out.request().authority, "upload.example.org:8443");
        assert_eq!(out.request().path, "/upload/video.ts?part=1");
        assert_eq!(out.request().header("Expect"), Some("100-continue"));
        assert_eq!(
            out.request().header("Authorization"),
            Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==")
        );
        assert_eq!(out.request().header("User-Agent"), Some("MediaStrike/1.0"));
        assert_eq!(out.request().header("Cookie"), Some("session=xyz"));

        let f1 = VlcFrame::new(b"hello ".to_vec());
        let f2 = VlcFrame::new(b"world!".to_vec());
        assert_eq!(vlc_http_outfile_write(&mut out, &f1).unwrap(), 6);
        assert_eq!(vlc_http_outfile_write(&mut out, &f2).unwrap(), 6);
        assert_eq!(out.bytes_written(), 12);

        vlc_http_outfile_close(out).expect("201 Created should succeed");

        let rec = last_put.lock().unwrap().clone().unwrap();
        let guard = rec.lock().unwrap();
        assert!(guard.secure);
        assert_eq!(guard.host, "upload.example.org");
        assert_eq!(guard.port, 8443);
        assert_eq!(guard.body, b"hello world!");
        assert!(guard.finished);
    }

    #[test]
    fn rejects_non_1xx_initial_status_and_invalid_urls() {
        let transport = MockOutfileTransport::new(403, 403);
        let mut mgr = VlcHttpMgr::with_transport(Box::new(transport));

        let err = vlc_http_outfile_create(&mut mgr, "http://example.com/file.bin", None, None, None)
            .unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(mgr.created_count(), 0);

        assert!(vlc_http_outfile_create(&mut mgr, "ftp://example.com/file", None, None, None).is_err());
        assert!(vlc_http_outfile_create(&mut mgr, "", None, None, None).is_err());
        assert!(vlc_http_outfile_create(&mut mgr, "http:///nohost", None, None, None).is_err());
    }

    #[test]
    fn close_fails_on_non_2xx_final_status_and_ipv6_authority_formats() {
        let transport = MockOutfileTransport::new(100, 500);
        let mut mgr = VlcHttpMgr::with_transport(Box::new(transport));

        let mut out = vlc_http_outfile_create(
            &mut mgr,
            "http://[::1]/stream.bin",
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(out.port(), VLC_HTTP_DEFAULT_PORT);
        assert_eq!(out.request().authority, "[::1]");
        assert_eq!(vlc_http_outfile_write(&mut out, &VlcFrame::new(vec![1, 2, 3])).unwrap(), 3);

        let err = vlc_http_outfile_close(out).unwrap_err();
        assert!(matches!(err, VlcError::Io(_)));
    }
}
