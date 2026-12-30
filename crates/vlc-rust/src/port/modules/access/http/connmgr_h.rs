//! Pure-Rust port of `videolan/vlc` `modules/access/http/connmgr.h`
//! (HTTP/TLS VLC connection manager declaration).
//!
//! Upstream provenance: `videolan/vlc` — `modules/access/http/connmgr.h`
//! Copyright © 2015 Rémi Denis-Courmont
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default TCP port for unencrypted HTTP (`80`).
pub const VLC_HTTP_DEFAULT_PORT: u16 = 80;

/// Default TCP port for HTTPS (`443`).
pub const VLC_HTTPS_DEFAULT_PORT: u16 = 443;

/// Negotiated or requested HTTP wire protocol version.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcHttpProtocol {
    Http1_0,
    #[default]
    Http1_1,
    Http2,
}

impl VlcHttpProtocol {
    /// Returns the ALPN protocol token when applicable.
    pub const fn alpn_token(self) -> &'static str {
        match self {
            Self::Http1_0 => "http/1.0",
            Self::Http1_1 => "http/1.1",
            Self::Http2 => "h2",
        }
    }
}

impl fmt::Display for VlcHttpProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http1_0 => f.write_str("HTTP/1.0"),
            Self::Http1_1 => f.write_str("HTTP/1.1"),
            Self::Http2 => f.write_str("HTTP/2"),
        }
    }
}

/// Kind of HTTP message (`struct vlc_http_msg`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcHttpMsgKind {
    Request {
        method: String,
        scheme: Option<String>,
        authority: Option<String>,
        path: String,
    },
    Response {
        status: u16,
        reason: String,
    },
}

/// HTTP header message (`struct vlc_http_msg`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHttpMsg {
    pub kind: VlcHttpMsgKind,
    pub protocol: VlcHttpProtocol,
    pub headers: Vec<(String, String)>,
}

/// C-style type alias matching `struct vlc_http_msg`.
pub type vlc_http_msg = VlcHttpMsg;

impl VlcHttpMsg {
    /// Constructs an HTTP request header message.
    pub fn new_request(method: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            kind: VlcHttpMsgKind::Request {
                method: method.into(),
                scheme: None,
                authority: None,
                path: path.into(),
            },
            protocol: VlcHttpProtocol::Http1_1,
            headers: Vec::new(),
        }
    }

    /// Constructs an HTTP response header message.
    pub fn new_response(status: u16, reason: impl Into<String>) -> Self {
        Self {
            kind: VlcHttpMsgKind::Response {
                status,
                reason: reason.into(),
            },
            protocol: VlcHttpProtocol::Http1_1,
            headers: Vec::new(),
        }
    }

    /// Sets the `:scheme` / request scheme on a request message.
    pub fn with_scheme(mut self, scheme: impl Into<String>) -> Self {
        if let VlcHttpMsgKind::Request { scheme: ref mut s, .. } = self.kind {
            *s = Some(scheme.into());
        }
        self
    }

    /// Sets the `:authority` / `Host` authority on a request message.
    pub fn with_authority(mut self, authority: impl Into<String>) -> Self {
        if let VlcHttpMsgKind::Request {
            authority: ref mut a,
            ..
        } = self.kind
        {
            *a = Some(authority.into());
        }
        self
    }

    /// Sets the HTTP protocol version on this message.
    pub fn with_protocol(mut self, protocol: VlcHttpProtocol) -> Self {
        self.protocol = protocol;
        self
    }

    /// Appends a header `(name, value)` pair.
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.headers.push((name.into(), value.into()));
    }

    /// Replaces any existing headers matching `name` (case-insensitive) or inserts a new one.
    pub fn set_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        self.headers
            .retain(|(k, _)| !k.eq_ignore_ascii_case(&name));
        self.headers.push((name, value));
    }

    /// Looks up the first header value matching `name` (ASCII case-insensitive).
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Returns the HTTP status code if this is a response.
    pub const fn status(&self) -> Option<u16> {
        match &self.kind {
            VlcHttpMsgKind::Response { status, .. } => Some(*status),
            VlcHttpMsgKind::Request { .. } => None,
        }
    }

    /// Returns the HTTP method if this is a request.
    pub fn method(&self) -> Option<&str> {
        match &self.kind {
            VlcHttpMsgKind::Request { method, .. } => Some(method.as_str()),
            VlcHttpMsgKind::Response { .. } => None,
        }
    }

    /// Returns the request path if this is a request.
    pub fn path(&self) -> Option<&str> {
        match &self.kind {
            VlcHttpMsgKind::Request { path, .. } => Some(path.as_str()),
            VlcHttpMsgKind::Response { .. } => None,
        }
    }

    /// Returns the request authority if this is a request.
    pub fn authority(&self) -> Option<&str> {
        match &self.kind {
            VlcHttpMsgKind::Request { authority, .. } => authority.as_deref(),
            VlcHttpMsgKind::Response { .. } => None,
        }
    }

    /// Returns the request scheme if this is a request.
    pub fn scheme(&self) -> Option<&str> {
        match &self.kind {
            VlcHttpMsgKind::Request { scheme, .. } => scheme.as_deref(),
            VlcHttpMsgKind::Response { .. } => None,
        }
    }
}

/// Single HTTP cookie entry stored in [`VlcHttpCookieJar`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHttpCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
}

/// HTTP cookie jar (`struct vlc_http_cookie_jar_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHttpCookieJar {
    cookies: Vec<VlcHttpCookie>,
}

/// C-style type alias matching `struct vlc_http_cookie_jar_t`.
pub type vlc_http_cookie_jar_t = VlcHttpCookieJar;

impl VlcHttpCookieJar {
    /// Creates an empty HTTP cookie jar.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a cookie keyed by `(domain, path, name)`.
    pub fn store(&mut self, cookie: VlcHttpCookie) {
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

    /// Returns all cookies matching `host`, `path`, and transport security (`https`).
    pub fn matching_cookies(&self, host: &str, path: &str, https: bool) -> Vec<&VlcHttpCookie> {
        self.cookies
            .iter()
            .filter(|c| {
                (!c.secure || https)
                    && domain_matches(host, &c.domain)
                    && path_matches(path, &c.path)
            })
            .collect()
    }

    /// Formats a `Cookie` header value for the given target request, if any cookies match.
    pub fn format_cookie_header(&self, host: &str, path: &str, https: bool) -> Option<String> {
        let matched = self.matching_cookies(host, path, https);
        if matched.is_empty() {
            return None;
        }
        let pairs: Vec<String> = matched
            .into_iter()
            .map(|c| format!("{}={}", c.name, c.value))
            .collect();
        Some(pairs.join("; "))
    }

    /// Number of stored cookies.
    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    /// Returns `true` if the jar contains no cookies.
    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }

    /// Clears all cookies from the jar.
    pub fn clear(&mut self) {
        self.cookies.clear();
    }
}

fn domain_matches(host: &str, cookie_domain: &str) -> bool {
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

fn path_matches(req_path: &str, cookie_path: &str) -> bool {
    if cookie_path.is_empty() || cookie_path == "/" {
        return req_path.starts_with('/');
    }
    if !req_path.starts_with(cookie_path) {
        return false;
    }
    req_path.len() == cookie_path.len()
        || cookie_path.ends_with('/')
        || req_path.as_bytes()[cookie_path.len()] == b'/'
}

/// Parent VLC object context passed to [`vlc_http_mgr_create`] (`vlc_object_t *obj`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcObjectContext {
    pub name: String,
    pub meta: VlcMeta,
    pub tls_available: bool,
}

impl Default for VlcObjectContext {
    fn default() -> Self {
        Self {
            name: "http".to_string(),
            meta: VlcMeta::new(),
            tls_available: true,
        }
    }
}

impl VlcObjectContext {
    /// Creates a parent VLC object context with TLS enabled.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            meta: VlcMeta::new(),
            tls_available: true,
        }
    }
}

/// Target endpoint parameters produced by connection manager resolution.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcHttpEndpoint {
    pub https: bool,
    pub host: String,
    pub port: u16,
    pub proxy: Option<String>,
    pub alpn_protocols: Vec<VlcHttpProtocol>,
}

/// Active HTTP/1.x or HTTP/2 connection managed by [`VlcHttpMgr`].
pub trait VlcHttpConnection: Send {
    /// Negotiated protocol for this connection.
    fn protocol(&self) -> VlcHttpProtocol;

    /// Returns `true` if the connection is still open and reusable for another stream.
    fn is_reusable(&self) -> bool;

    /// Sends an HTTP request header (with optional payload indicator) and returns the initial response header.
    fn send_request(&mut self, req: &VlcHttpMsg, payload: bool) -> VlcResult<VlcHttpMsg>;
}

/// Pluggable transport layer used by [`VlcHttpMgr`] to establish HTTP/HTTPS connections.
pub trait VlcHttpTransport: Send {
    /// Establishes a new connection to `endpoint`.
    fn connect(&mut self, endpoint: &VlcHttpEndpoint) -> VlcResult<Box<dyn VlcHttpConnection>>;
}

/// Optional HTTP proxy resolver callback (`vlc_getProxyUrl` analogue).
pub trait VlcProxyResolver: Send {
    /// Resolves a proxy URL for the origin URL (e.g. `https://example.com:443`), or `None` for direct.
    fn resolve(&self, origin_url: &str) -> Option<String>;
}

struct ActiveConnection {
    https: bool,
    host: String,
    port: u16,
    conn: Box<dyn VlcHttpConnection>,
}

/// HTTP/TLS VLC connection manager (`struct vlc_http_mgr`).
pub struct VlcHttpMgr {
    obj: VlcObjectContext,
    jar: Option<Arc<Mutex<VlcHttpCookieJar>>>,
    tls_initialized: bool,
    active_conn: Option<ActiveConnection>,
    transport: Option<Box<dyn VlcHttpTransport>>,
    proxy_resolver: Option<Box<dyn VlcProxyResolver>>,
    destroyed: bool,
}

/// C-style type alias matching `struct vlc_http_mgr`.
pub type vlc_http_mgr = VlcHttpMgr;

impl fmt::Debug for VlcHttpMgr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpMgr")
            .field("obj", &self.obj)
            .field("has_jar", &self.jar.is_some())
            .field("tls_initialized", &self.tls_initialized)
            .field("has_active_conn", &self.active_conn.is_some())
            .field("has_transport", &self.transport.is_some())
            .field("destroyed", &self.destroyed)
            .finish()
    }
}

impl Drop for VlcHttpMgr {
    fn drop(&mut self) {
        self.cleanup();
    }
}

impl VlcHttpMgr {
    /// Allocates an HTTP client connections manager (`vlc_http_mgr_create`).
    pub fn create(
        obj: VlcObjectContext,
        jar: Option<Arc<Mutex<VlcHttpCookieJar>>>,
    ) -> VlcResult<Self> {
        Ok(Self {
            obj,
            jar,
            tls_initialized: false,
            active_conn: None,
            transport: None,
            proxy_resolver: None,
            destroyed: false,
        })
    }

    /// Attaches a connection transport implementation.
    pub fn with_transport(mut self, transport: Box<dyn VlcHttpTransport>) -> Self {
        self.transport = Some(transport);
        self
    }

    /// Replaces the connection transport implementation.
    pub fn set_transport(&mut self, transport: Box<dyn VlcHttpTransport>) {
        self.transport = Some(transport);
    }

    /// Attaches a proxy resolver implementation.
    pub fn with_proxy_resolver(mut self, resolver: Box<dyn VlcProxyResolver>) -> Self {
        self.proxy_resolver = Some(resolver);
        self
    }

    /// Replaces the proxy resolver implementation.
    pub fn set_proxy_resolver(&mut self, resolver: Box<dyn VlcProxyResolver>) {
        self.proxy_resolver = Some(resolver);
    }

    /// Returns a reference to the parent VLC object context.
    pub fn object_context(&self) -> &VlcObjectContext {
        &self.obj
    }

    /// Returns the optional HTTP cookie jar (`vlc_http_mgr_get_jar`).
    pub fn get_jar(&self) -> Option<Arc<Mutex<VlcHttpCookieJar>>> {
        self.jar.clone()
    }

    /// Returns `true` if TLS credentials have been initialized.
    pub const fn has_tls_credentials(&self) -> bool {
        self.tls_initialized
    }

    /// Returns `true` if an active connection is currently held.
    pub const fn has_active_connection(&self) -> bool {
        self.active_conn.is_some()
    }

    /// Sends an HTTP request by reusing an existing connection or opening a new one.
    pub fn request(
        &mut self,
        https: bool,
        host: &str,
        port: u32,
        req: &VlcHttpMsg,
        idempotent: bool,
        payload: bool,
    ) -> VlcResult<VlcHttpMsg> {
        if self.destroyed {
            return Err(VlcError::InvalidArg(
                "HTTP connection manager has been destroyed".to_string(),
            ));
        }
        validate_host(host)?;
        let effective_port = resolve_port(https, port)?;

        // Match upstream `connmgr.c`: switching between HTTP and HTTPS on a live
        // manager that already holds an active connection is unsupported.
        if https {
            if !self.tls_initialized && self.active_conn.is_some() {
                return Err(VlcError::Unsupported(
                    "switch from HTTP to HTTPS is not implemented".to_string(),
                ));
            }
            if !self.tls_initialized {
                if !self.obj.tls_available {
                    return Err(VlcError::Unsupported(
                        "TLS client credentials unavailable".to_string(),
                    ));
                }
                self.tls_initialized = true;
            }
        } else if self.tls_initialized && self.active_conn.is_some() {
            return Err(VlcError::Unsupported(
                "switch from HTTPS to HTTP is not implemented".to_string(),
            ));
        }

        // Only reuse an existing connection when the request is idempotent
        // and targets the same scheme, host, and effective port.
        if idempotent {
            if let Some(resp) = self.try_reuse(https, host, effective_port, req, payload) {
                return Ok(resp);
            }
        } else {
            self.release_connection();
        }

        let origin_url = format_origin_url(https, host, port_for_origin(port));
        let proxy = self
            .proxy_resolver
            .as_ref()
            .and_then(|resolver| resolver.resolve(&origin_url));

        let alpn_protocols = if https {
            vec![VlcHttpProtocol::Http2, VlcHttpProtocol::Http1_1]
        } else {
            vec![VlcHttpProtocol::Http1_1]
        };

        let endpoint = VlcHttpEndpoint {
            https,
            host: host.to_string(),
            port: effective_port,
            proxy,
            alpn_protocols,
        };

        let transport = self.transport.as_mut().ok_or_else(|| {
            VlcError::Unsupported("no HTTP transport configured on connection manager".to_string())
        })?;

        let mut new_conn = transport.connect(&endpoint)?;
        let resp = new_conn.send_request(req, payload)?;

        // Replace any previous connection once the new stream header succeeds.
        self.release_connection();
        if new_conn.is_reusable() {
            self.active_conn = Some(ActiveConnection {
                https,
                host: host.to_string(),
                port: effective_port,
                conn: new_conn,
            });
        }
        Ok(resp)
    }

    fn try_reuse(
        &mut self,
        https: bool,
        host: &str,
        effective_port: u16,
        req: &VlcHttpMsg,
        payload: bool,
    ) -> Option<VlcHttpMsg> {
        let matches = self.active_conn.as_ref().is_some_and(|active| {
            active.https == https
                && active.port == effective_port
                && active.host.eq_ignore_ascii_case(host)
                && active.conn.is_reusable()
        });

        if !matches {
            return None;
        }

        let reused_resp = if let Some(active) = self.active_conn.as_mut() {
            match active.conn.send_request(req, payload) {
                Ok(resp) => {
                    let still_reusable = active.conn.is_reusable();
                    Some((resp, still_reusable))
                }
                Err(_) => None,
            }
        } else {
            None
        };

        match reused_resp {
            Some((resp, true)) => Some(resp),
            Some((resp, false)) => {
                self.release_connection();
                Some(resp)
            }
            None => {
                // Get rid of closing or reset connection before establishing a new one.
                self.release_connection();
                None
            }
        }
    }

    fn release_connection(&mut self) {
        self.active_conn = None;
    }

    fn cleanup(&mut self) {
        if !self.destroyed {
            self.release_connection();
            self.tls_initialized = false;
            self.destroyed = true;
        }
    }
}

fn validate_host(host: &str) -> VlcResult<()> {
    if host.is_empty()
        || host
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return Err(VlcError::InvalidArg(format!(
            "invalid HTTP authority host: {host:?}"
        )));
    }
    Ok(())
}

fn port_for_origin(port: u32) -> u16 {
    if port <= u16::MAX as u32 {
        port as u16
    } else {
        0
    }
}

/// Resolves an explicit or default TCP port (`0` -> `443` for HTTPS, `80` for HTTP).
pub fn resolve_port(https: bool, port: u32) -> VlcResult<u16> {
    if port > u16::MAX as u32 {
        return Err(VlcError::InvalidArg(format!(
            "TCP port out of range: {port}"
        )));
    }
    Ok(if port == 0 {
        if https {
            VLC_HTTPS_DEFAULT_PORT
        } else {
            VLC_HTTP_DEFAULT_PORT
        }
    } else {
        port as u16
    })
}

/// Formats an origin URL for proxy lookup, bracketing IPv6 literal hostnames.
pub fn format_origin_url(https: bool, host: &str, port: u16) -> String {
    let scheme = if https { "https" } else { "http" };
    let is_ipv6 = host.contains(':') && !host.starts_with('[');
    match (is_ipv6, port) {
        (true, 0) => format!("{scheme}://[{host}]"),
        (true, p) => format!("{scheme}://[{host}]:{p}"),
        (false, 0) => format!("{scheme}://{host}"),
        (false, p) => format!("{scheme}://{host}:{p}"),
    }
}

/// Sends an HTTP request (`vlc_http_mgr_request`).
///
/// Sends an HTTP request by either reusing an existing HTTP connection or
/// establishing a new one. If successful, the initial HTTP response header is
/// returned.
pub fn vlc_http_mgr_request(
    mgr: &mut VlcHttpMgr,
    https: bool,
    host: &str,
    port: u32,
    req: &VlcHttpMsg,
    idempotent: bool,
    payload: bool,
) -> VlcResult<VlcHttpMsg> {
    mgr.request(https, host, port, req, idempotent, payload)
}

/// Returns the HTTP cookie jar attached to `mgr`, if any (`vlc_http_mgr_get_jar`).
pub fn vlc_http_mgr_get_jar(mgr: &VlcHttpMgr) -> Option<Arc<Mutex<VlcHttpCookieJar>>> {
    mgr.get_jar()
}

/// Creates an HTTP connection manager (`vlc_http_mgr_create`).
///
/// Allocates an HTTP client connections manager bound to `obj` and optional `jar`.
pub fn vlc_http_mgr_create(
    obj: VlcObjectContext,
    jar: Option<Arc<Mutex<VlcHttpCookieJar>>>,
) -> VlcResult<VlcHttpMgr> {
    VlcHttpMgr::create(obj, jar)
}

/// Destroys an HTTP connection manager (`vlc_http_mgr_destroy`).
///
/// Releases any remaining active connection and TLS state, and drops `mgr`.
pub fn vlc_http_mgr_destroy(mut mgr: VlcHttpMgr) {
    mgr.cleanup();
    drop(mgr);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct MockConnection {
        protocol: VlcHttpProtocol,
        reusable: Arc<AtomicBool>,
        fail_on_call: Option<usize>,
        requests_seen: Arc<AtomicUsize>,
    }

    impl VlcHttpConnection for MockConnection {
        fn protocol(&self) -> VlcHttpProtocol {
            self.protocol
        }

        fn is_reusable(&self) -> bool {
            self.reusable.load(Ordering::Relaxed)
        }

        fn send_request(&mut self, req: &VlcHttpMsg, _payload: bool) -> VlcResult<VlcHttpMsg> {
            let call_idx = self.requests_seen.fetch_add(1, Ordering::Relaxed);
            if self.fail_on_call == Some(call_idx) {
                self.reusable.store(false, Ordering::Relaxed);
                return Err(VlcError::Io("connection reset by peer".to_string()));
            }
            let mut resp = VlcHttpMsg::new_response(200, "OK").with_protocol(self.protocol);
            if let Some(path) = req.path() {
                resp.add_header("X-Echo-Path", path);
            }
            Ok(resp)
        }
    }

    struct MockTransport {
        connect_calls: Arc<AtomicUsize>,
        last_endpoint: Arc<Mutex<Option<VlcHttpEndpoint>>>,
        fail_first_conn_second_request: bool,
    }

    impl MockTransport {
        fn new() -> (Self, Arc<AtomicUsize>, Arc<Mutex<Option<VlcHttpEndpoint>>>) {
            let calls = Arc::new(AtomicUsize::new(0));
            let ep = Arc::new(Mutex::new(None));
            (
                Self {
                    connect_calls: Arc::clone(&calls),
                    last_endpoint: Arc::clone(&ep),
                    fail_first_conn_second_request: false,
                },
                calls,
                ep,
            )
        }
    }

    impl VlcHttpTransport for MockTransport {
        fn connect(&mut self, endpoint: &VlcHttpEndpoint) -> VlcResult<Box<dyn VlcHttpConnection>> {
            let conn_idx = self.connect_calls.fetch_add(1, Ordering::Relaxed);
            *self.last_endpoint.lock().expect("endpoint lock") = Some(endpoint.clone());
            let fail_on_call = if self.fail_first_conn_second_request && conn_idx == 0 {
                Some(1)
            } else {
                None
            };
            let protocol = endpoint
                .alpn_protocols
                .first()
                .copied()
                .unwrap_or(VlcHttpProtocol::Http1_1);
            Ok(Box::new(MockConnection {
                protocol,
                reusable: Arc::new(AtomicBool::new(true)),
                fail_on_call,
                requests_seen: Arc::new(AtomicUsize::new(0)),
            }))
        }
    }

    struct StaticProxyResolver(String);

    impl VlcProxyResolver for StaticProxyResolver {
        fn resolve(&self, origin_url: &str) -> Option<String> {
            Some(format!("{}?origin={}", self.0, origin_url))
        }
    }

    #[test]
    fn create_get_jar_and_destroy() {
        let mgr_no_jar = vlc_http_mgr_create(VlcObjectContext::new("test"), None).unwrap();
        assert!(vlc_http_mgr_get_jar(&mgr_no_jar).is_none());
        vlc_http_mgr_destroy(mgr_no_jar);

        let jar = Arc::new(Mutex::new(VlcHttpCookieJar::new()));
        jar.lock().unwrap().store(VlcHttpCookie {
            name: "sid".to_string(),
            value: "abc123".to_string(),
            domain: ".example.org".to_string(),
            path: "/media".to_string(),
            secure: true,
            http_only: true,
        });

        let mgr = vlc_http_mgr_create(VlcObjectContext::default(), Some(jar)).unwrap();
        let got_jar = vlc_http_mgr_get_jar(&mgr).expect("jar should be present");
        let guard = got_jar.lock().unwrap();
        assert_eq!(
            guard.format_cookie_header("cdn.example.org", "/media/stream.m3u8", true),
            Some("sid=abc123".to_string())
        );
        assert_eq!(
            guard.format_cookie_header("cdn.example.org", "/media/stream.m3u8", false),
            None
        );
        drop(guard);
        vlc_http_mgr_destroy(mgr);
    }

    #[test]
    fn idempotent_reuses_connection_and_non_idempotent_opens_fresh() {
        let (transport, connect_calls, _) = MockTransport::new();
        let mut mgr = vlc_http_mgr_create(VlcObjectContext::default(), None)
            .unwrap()
            .with_transport(Box::new(transport));

        let req1 = VlcHttpMsg::new_request("GET", "/a.ts");
        let resp1 = vlc_http_mgr_request(&mut mgr, false, "media.example.com", 0, &req1, true, false)
            .expect("first GET succeeds");
        assert_eq!(resp1.status(), Some(200));
        assert_eq!(resp1.get_header("x-echo-path"), Some("/a.ts"));
        assert_eq!(connect_calls.load(Ordering::Relaxed), 1);

        // Idempotent request to the same origin reuses the open connection.
        let req2 = VlcHttpMsg::new_request("GET", "/b.ts");
        let resp2 = vlc_http_mgr_request(&mut mgr, false, "media.example.com", 80, &req2, true, false)
            .expect("reused GET succeeds");
        assert_eq!(resp2.get_header("x-echo-path"), Some("/b.ts"));
        assert_eq!(connect_calls.load(Ordering::Relaxed), 1);

        // Non-idempotent request never reuses an existing connection.
        let req3 = VlcHttpMsg::new_request("POST", "/submit");
        let _resp3 = vlc_http_mgr_request(&mut mgr, false, "media.example.com", 80, &req3, false, true)
            .expect("POST succeeds on fresh connection");
        assert_eq!(connect_calls.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn protocol_switch_and_invalid_inputs_rejected() {
        let (transport, _, _) = MockTransport::new();
        let mut mgr = vlc_http_mgr_create(VlcObjectContext::default(), None)
            .unwrap()
            .with_transport(Box::new(transport));

        let req = VlcHttpMsg::new_request("GET", "/");
        assert!(matches!(
            vlc_http_mgr_request(&mut mgr, false, "", 80, &req, true, false),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_http_mgr_request(&mut mgr, false, "example.com", 70_000, &req, true, false),
            Err(VlcError::InvalidArg(_))
        ));

        // Open HTTP connection first, then reject HTTP -> HTTPS upgrade on same manager.
        vlc_http_mgr_request(&mut mgr, false, "example.com", 0, &req, true, false).unwrap();
        assert!(mgr.has_active_connection());
        assert!(!mgr.has_tls_credentials());

        let switch_err = vlc_http_mgr_request(&mut mgr, true, "example.com", 0, &req, true, false);
        assert!(matches!(switch_err, Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn https_alpn_proxy_and_ipv6_origin_formatting() {
        let (transport, connect_calls, last_endpoint) = MockTransport::new();
        let mut mgr = vlc_http_mgr_create(VlcObjectContext::default(), None)
            .unwrap()
            .with_transport(Box::new(transport))
            .with_proxy_resolver(Box::new(StaticProxyResolver(
                "http://proxy.local:3128".to_string(),
            )));

        let req = VlcHttpMsg::new_request("GET", "/manifest.mpd")
            .with_scheme("https")
            .with_authority("[::1]:8443");
        let resp = vlc_http_mgr_request(&mut mgr, true, "::1", 8443, &req, true, false)
            .expect("HTTPS IPv6 request succeeds");

        assert_eq!(resp.protocol, VlcHttpProtocol::Http2);
        assert_eq!(connect_calls.load(Ordering::Relaxed), 1);
        assert!(mgr.has_tls_credentials());

        let ep = last_endpoint.lock().unwrap().clone().unwrap();
        assert!(ep.https);
        assert_eq!(ep.port, 8443);
        assert_eq!(
            ep.proxy.as_deref(),
            Some("http://proxy.local:3128?origin=https://[::1]:8443")
        );
        assert_eq!(
            ep.alpn_protocols,
            vec![VlcHttpProtocol::Http2, VlcHttpProtocol::Http1_1]
        );
        assert_eq!(format_origin_url(true, "::1", 0), "https://[::1]");
        assert_eq!(resolve_port(true, 0).unwrap(), VLC_HTTPS_DEFAULT_PORT);
        assert_eq!(resolve_port(false, 0).unwrap(), VLC_HTTP_DEFAULT_PORT);
    }

    #[test]
    fn stale_reused_connection_reconnects_cleanly() {
        let (mut transport, connect_calls, _) = MockTransport::new();
        transport.fail_first_conn_second_request = true;

        let mut mgr = vlc_http_mgr_create(VlcObjectContext::default(), None)
            .unwrap()
            .with_transport(Box::new(transport));

        let req1 = VlcHttpMsg::new_request("GET", "/seg1.ts");
        let resp1 = vlc_http_mgr_request(&mut mgr, false, "cdn.example.net", 80, &req1, true, false)
            .expect("initial GET succeeds");
        assert_eq!(resp1.status(), Some(200));
        assert_eq!(connect_calls.load(Ordering::Relaxed), 1);

        // Second idempotent GET fails during reuse on conn #0, releases it, and reconnects on conn #1.
        let req2 = VlcHttpMsg::new_request("GET", "/seg2.ts");
        let resp2 = vlc_http_mgr_request(&mut mgr, false, "cdn.example.net", 80, &req2, true, false)
            .expect("retry on fresh connection succeeds");
        assert_eq!(resp2.get_header("x-echo-path"), Some("/seg2.ts"));
        assert_eq!(connect_calls.load(Ordering::Relaxed), 2);
    }
}
