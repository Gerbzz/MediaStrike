//! Pure-Rust port of `videolan/vlc` `modules/access/http/connmgr.c`
//! (and matching declarations from `modules/access/http/connmgr.h`).
//!
//! Upstream provenance:
//! - File: `modules/access/http/connmgr.c` — HTTP/TLS VLC connection manager
//! - Copyright © 2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::fmt;

use crate::prelude::*;

/// Default unencrypted HTTP TCP port (`80`).
pub const VLC_HTTP_DEFAULT_PORT: u16 = 80;
/// Default HTTPS over TLS TCP port (`443`).
pub const VLC_HTTPS_DEFAULT_PORT: u16 = 443;

/// ALPN protocol token for HTTP/2 over TLS.
pub const VLC_HTTP_ALPN_H2: &str = "h2";
/// ALPN protocol token for HTTP/1.1 over TLS.
pub const VLC_HTTP_ALPN_H1: &str = "http/1.1";
/// Service name passed to `vlc_tls_SocketOpenTLS` for HTTPS.
pub const VLC_HTTP_TLS_SERVICE: &str = "https";

/// Log module identifier used by `vlc_http_err` / `vlc_http_dbg`.
pub const VLC_HTTP_LOG_MODULE: &str = "http";
/// Log component identifier used by `vlc_http_err` / `vlc_http_dbg`.
pub const VLC_HTTP_LOG_COMPONENT: &str = "generic";

/// Log severity levels mirrored from `VLC_MSG_ERR` and `VLC_MSG_DBG`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcHttpLogLevel {
    Err,
    Dbg,
}

/// Sink for VLC HTTP diagnostic log messages (`struct vlc_logger`).
pub trait VlcHttpLogger {
    /// Records a formatted log message from the HTTP connection manager.
    fn log(&self, level: VlcHttpLogLevel, component: &str, module: &str, message: &str);
}

/// No-op logger used when logging is disabled.
#[derive(Debug, Default, Copy, Clone)]
pub struct NullHttpLogger;

impl VlcHttpLogger for NullHttpLogger {
    fn log(&self, _level: VlcHttpLogLevel, _component: &str, _module: &str, _message: &str) {}
}

fn vlc_http_log(logger: &dyn VlcHttpLogger, level: VlcHttpLogLevel, args: fmt::Arguments<'_>) {
    let msg = args.to_string();
    logger.log(level, VLC_HTTP_LOG_COMPONENT, VLC_HTTP_LOG_MODULE, &msg);
}

/// Logs an HTTP error message (`vlc_http_err` in `connmgr.c`).
pub fn vlc_http_err(logger: &dyn VlcHttpLogger, args: fmt::Arguments<'_>) {
    vlc_http_log(logger, VlcHttpLogLevel::Err, args);
}

/// Logs an HTTP debug message (`vlc_http_dbg` in `connmgr.c`).
pub fn vlc_http_dbg(logger: &dyn VlcHttpLogger, args: fmt::Arguments<'_>) {
    vlc_http_log(logger, VlcHttpLogLevel::Dbg, args);
}

/// Parent VLC object context passed to `vlc_http_mgr_create` (`vlc_object_t`).
pub struct VlcHttpObject {
    pub logger: Box<dyn VlcHttpLogger>,
}

impl VlcHttpObject {
    /// Creates an object context with the given logger.
    pub fn new(logger: Box<dyn VlcHttpLogger>) -> Self {
        Self { logger }
    }
}

impl Default for VlcHttpObject {
    fn default() -> Self {
        Self {
            logger: Box::new(NullHttpLogger),
        }
    }
}

/// Parsed URL components matching the subset of `vlc_url_t` used by `connmgr.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
}

/// Parses a URL string (`vlc_UrlParse` subset needed for HTTP proxy URLs).
pub fn vlc_url_parse(input: &str) -> VlcUrl {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return VlcUrl::default();
    }

    let (protocol, rest) = if let Some(idx) = trimmed.find("://") {
        let proto = &trimmed[..idx];
        let after = &trimmed[idx + 3..];
        let protocol = if proto.is_empty() {
            None
        } else {
            Some(proto.to_string())
        };
        (protocol, after)
    } else {
        (None, trimmed)
    };

    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], Some(rest[idx..].to_string())),
        None => (rest, None),
    };

    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((user, hp)) => (Some(user), hp),
        None => (None, authority),
    };

    let (username, password) = match userinfo {
        Some(ui) => match ui.split_once(':') {
            Some((u, p)) => (
                if u.is_empty() { None } else { Some(u.to_string()) },
                Some(p.to_string()),
            ),
            None => (
                if ui.is_empty() { None } else { Some(ui.to_string()) },
                None,
            ),
        },
        None => (None, None),
    };

    let (host, port) = parse_host_port(hostport);

    VlcUrl {
        protocol,
        username,
        password,
        host,
        port,
        path,
    }
}

fn parse_host_port(hostport: &str) -> (Option<String>, u16) {
    if hostport.is_empty() {
        return (None, 0);
    }

    if let Some(after_open) = hostport.strip_prefix('[') {
        if let Some(close_idx) = after_open.find(']') {
            let host = &after_open[..close_idx];
            let rem = &after_open[close_idx + 1..];
            let port = rem
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok())
                .unwrap_or(0);
            let host = if host.is_empty() {
                None
            } else {
                Some(host.to_string())
            };
            return (host, port);
        }
        return (None, 0);
    }

    if let Some((h, p)) = hostport.rsplit_once(':') {
        if !h.contains(':') {
            let port = p.parse::<u16>().unwrap_or(0);
            let host = if h.is_empty() {
                None
            } else {
                Some(h.to_string())
            };
            return (host, port);
        }
    }

    (Some(hostport.to_string()), 0)
}

/// HTTP request/response header representation (`struct vlc_http_msg`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHttpMsg {
    pub status: Option<u16>,
    pub method: Option<String>,
    pub scheme: Option<String>,
    pub authority: Option<String>,
    pub path: Option<String>,
    pub headers: Vec<(String, String)>,
}

impl VlcHttpMsg {
    /// Creates an HTTP request header (`vlc_http_req_create`).
    pub fn request(
        method: impl Into<String>,
        scheme: impl Into<String>,
        authority: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        Self {
            status: None,
            method: Some(method.into()),
            scheme: Some(scheme.into()),
            authority: Some(authority.into()),
            path: Some(path.into()),
            headers: Vec::new(),
        }
    }

    /// Creates an HTTP response header (`vlc_http_resp_create`).
    pub fn response(status: u16) -> Self {
        Self {
            status: Some(status),
            method: None,
            scheme: None,
            authority: None,
            path: None,
            headers: Vec::new(),
        }
    }
}

/// Cookie jar placeholder stored by the connection manager (`struct vlc_http_cookie_jar_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcHttpCookieJar {
    pub cookies: Vec<(String, String)>,
}

impl VlcHttpCookieJar {
    /// Creates an empty cookie jar.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Active HTTP request/response stream (`struct vlc_http_stream`).
pub trait VlcHttpStream {
    /// Reads the initial response header from the stream (`vlc_http_msg_get_initial`).
    fn get_initial_msg(&mut self) -> VlcResult<VlcHttpMsg>;
}

/// Active HTTP/1.x or HTTP/2 connection (`struct vlc_http_conn`).
pub trait VlcHttpConn {
    /// Opens a request stream on the connection (`vlc_http_stream_open`).
    fn stream_open(&mut self, req: &VlcHttpMsg, has_data: bool) -> VlcResult<Box<dyn VlcHttpStream>>;
    /// Releases and tears down the connection (`vlc_http_conn_release`).
    fn release(&mut self);
}

/// Established TLS transport session (`vlc_tls_t`).
pub trait VlcTlsSession {
    /// Returns the ALPN protocol negotiated during the handshake, if any.
    fn alpn(&self) -> Option<&str>;
    /// Closes the TLS session (`vlc_tls_Close`).
    fn close(&mut self);
}

/// TLS client credentials handle (`vlc_tls_client_t`).
pub trait VlcTlsClient {
    /// Opens a TLS socket with ALPN offer list (`vlc_tls_SocketOpenTLS`).
    fn socket_open_tls(
        &self,
        name: &str,
        port: u16,
        service: &str,
        alpn: &[&str],
    ) -> VlcResult<(Box<dyn VlcTlsSession>, Option<String>)>;

    /// Deletes TLS client credentials (`vlc_tls_ClientDelete`).
    fn delete(&mut self);
}

/// Transport, proxy, TLS, and protocol-factory hooks required by `connmgr.c`.
pub trait VlcHttpBackend {
    /// Looks up proxy URL for a target HTTP/HTTPS URL (`vlc_getProxyUrl`).
    fn get_proxy_url(&self, url: &str) -> Option<String>;

    /// Returns `true` if the explicit non-zero port is blocked (`vlc_http_port_blocked`).
    fn is_port_blocked(&self, port: u16) -> bool;

    /// Allocates TLS client credentials (`vlc_tls_ClientCreate`).
    fn tls_client_create(&self) -> VlcResult<Box<dyn VlcTlsClient>>;

    /// Establishes a proxied HTTPS TLS session (`vlc_https_connect_proxy`).
    fn https_connect_proxy(
        &self,
        creds: &dyn VlcTlsClient,
        name: &str,
        port: u16,
        two: &mut bool,
        proxy: &str,
    ) -> VlcResult<Box<dyn VlcTlsSession>>;

    /// Creates an HTTP/2 connection over a TLS session (`vlc_h2_conn_create`).
    /// On failure, returns the TLS session so the caller can close it.
    fn h2_conn_create(
        &self,
        logger: &dyn VlcHttpLogger,
        tls: Box<dyn VlcTlsSession>,
    ) -> Result<Box<dyn VlcHttpConn>, (VlcError, Box<dyn VlcTlsSession>)>;

    /// Creates an HTTP/1.x connection over a TLS session (`vlc_h1_conn_create`).
    /// On failure, returns the TLS session so the caller can close it.
    fn h1_conn_create(
        &self,
        logger: &dyn VlcHttpLogger,
        tls: Box<dyn VlcTlsSession>,
        proxy: bool,
    ) -> Result<Box<dyn VlcHttpConn>, (VlcError, Box<dyn VlcTlsSession>)>;

    /// Sends an unencrypted HTTP/1.x request on a new TCP connection (`vlc_h1_request`).
    fn h1_request(
        &self,
        logger: &dyn VlcHttpLogger,
        hostname: &str,
        port: u16,
        proxy: bool,
        req: &VlcHttpMsg,
        idempotent: bool,
        has_data: bool,
    ) -> VlcResult<(Box<dyn VlcHttpStream>, Box<dyn VlcHttpConn>)>;
}

/// Opens a direct HTTPS TLS connection with ALPN negotiation (`vlc_https_connect`).
///
/// If `port == 0`, defaults to `443`. When `*two` is `true`, offers `["h2", "http/1.1"]`;
/// when `*two` is `false`, offers only `["http/1.1"]`. On success, updates `*two` to
/// reflect whether `"h2"` was negotiated via ALPN.
pub fn vlc_https_connect(
    creds: &dyn VlcTlsClient,
    name: &str,
    port: u16,
    two: &mut bool,
) -> VlcResult<Box<dyn VlcTlsSession>> {
    let effective_port = if port == 0 {
        VLC_HTTPS_DEFAULT_PORT
    } else {
        port
    };
    let alpn: &[&str] = if *two {
        &[VLC_HTTP_ALPN_H2, VLC_HTTP_ALPN_H1]
    } else {
        &[VLC_HTTP_ALPN_H1]
    };

    let (tls, negotiated) =
        creds.socket_open_tls(name, effective_port, VLC_HTTP_TLS_SERVICE, alpn)?;
    *two = negotiated.as_deref() == Some(VLC_HTTP_ALPN_H2);
    Ok(tls)
}

/// Formats the origin URL passed to `vlc_getProxyUrl` in `vlc_http_proxy_find`.
pub fn format_http_origin_url(hostname: &str, port: u16, secure: bool) -> String {
    let scheme = if secure { "https" } else { "http" };
    let is_ipv6 = hostname.contains(':');
    match (is_ipv6, port != 0) {
        (true, true) => format!("{scheme}://[{hostname}]:{port}"),
        (true, false) => format!("{scheme}://[{hostname}]"),
        (false, true) => format!("{scheme}://{hostname}:{port}"),
        (false, false) => format!("{scheme}://{hostname}"),
    }
}

fn vlc_http_proxy_find(
    backend: &dyn VlcHttpBackend,
    hostname: &str,
    port: u16,
    secure: bool,
) -> Option<String> {
    let url = format_http_origin_url(hostname, port, secure);
    backend.get_proxy_url(&url)
}

/// HTTP/TLS connection manager (`struct vlc_http_mgr`).
pub struct VlcHttpMgr {
    logger: Box<dyn VlcHttpLogger>,
    creds: Option<Box<dyn VlcTlsClient>>,
    jar: Option<VlcHttpCookieJar>,
    conn: Option<Box<dyn VlcHttpConn>>,
    backend: Box<dyn VlcHttpBackend>,
}

impl VlcHttpMgr {
    /// Creates an HTTP connection manager (`vlc_http_mgr_create`).
    pub fn new(
        obj: VlcHttpObject,
        jar: Option<VlcHttpCookieJar>,
        backend: Box<dyn VlcHttpBackend>,
    ) -> Self {
        Self {
            logger: obj.logger,
            creds: None,
            jar,
            conn: None,
            backend,
        }
    }

    /// Returns the associated cookie jar (`vlc_http_mgr_get_jar`).
    pub fn cookie_jar(&self) -> Option<&VlcHttpCookieJar> {
        self.jar.as_ref()
    }

    /// Returns a mutable reference to the associated cookie jar.
    pub fn cookie_jar_mut(&mut self) -> Option<&mut VlcHttpCookieJar> {
        self.jar.as_mut()
    }

    /// Returns whether a connection is currently cached.
    pub fn has_connection(&self) -> bool {
        self.conn.is_some()
    }

    /// Returns whether TLS client credentials have been initialized.
    pub fn has_tls_credentials(&self) -> bool {
        self.creds.is_some()
    }

    fn find(&mut self, _host: &str, _port: u16) -> Option<&mut Box<dyn VlcHttpConn>> {
        self.conn.as_mut()
    }

    fn release_conn(&mut self) {
        if let Some(mut conn) = self.conn.take() {
            conn.release();
        }
    }

    fn reuse(
        &mut self,
        host: &str,
        port: u16,
        req: &VlcHttpMsg,
        payload: bool,
    ) -> Option<VlcHttpMsg> {
        let stream_res = {
            let conn = self.find(host, port)?;
            conn.stream_open(req, payload)
        };
        if let Ok(mut stream) = stream_res {
            if let Ok(msg) = stream.get_initial_msg() {
                return Some(msg);
            }
        }
        // Get rid of closing or reset connection.
        self.release_conn();
        None
    }

    fn https_request(
        &mut self,
        host: &str,
        port: u16,
        req: &VlcHttpMsg,
        idempotent: bool,
        payload: bool,
    ) -> VlcResult<VlcHttpMsg> {
        if self.creds.is_none() && self.conn.is_some() {
            return Err(VlcError::Unsupported(
                "switch from HTTP to HTTPS not implemented".to_string(),
            ));
        }

        if self.creds.is_none() {
            // First TLS connection: load x509 credentials.
            self.creds = Some(self.backend.tls_client_create()?);
        }

        if idempotent {
            // If the request is idempotent, try to reuse an existing connection.
            // Otherwise, it is unadvisable because a connection failure before
            // receiving the response leaves unknown whether the request was processed.
            if let Some(resp) = self.reuse(host, port, req, payload) {
                return Ok(resp);
            }
        }

        let proxy = vlc_http_proxy_find(&*self.backend, host, port, true);
        let mut http2 = true;
        let tls = {
            let creds = self.creds.as_deref().ok_or(VlcError::NoObj)?;
            match proxy.as_deref() {
                Some(proxy_url) => self
                    .backend
                    .https_connect_proxy(creds, host, port, &mut http2, proxy_url)?,
                None => vlc_https_connect(creds, host, port, &mut http2)?,
            }
        };

        // For HTTPS, TLS-ALPN determines whether HTTP/2.0 ("h2") or HTTP/1.1
        // ("http/1.1") is used. HTTP/1.0 is only used if ALPN is unsupported.
        let conn_res = if http2 {
            self.backend.h2_conn_create(&*self.logger, tls)
        } else {
            self.backend.h1_conn_create(&*self.logger, tls, false)
        };

        let conn = match conn_res {
            Ok(conn) => conn,
            Err((err, mut failed_tls)) => {
                failed_tls.close();
                return Err(err);
            }
        };

        if self.conn.is_some() {
            self.release_conn();
        }
        self.conn = Some(conn);

        self.reuse(host, port, req, payload)
            .ok_or_else(|| VlcError::Generic("failed to open initial HTTPS stream".to_string()))
    }

    fn http_request(
        &mut self,
        host: &str,
        port: u16,
        req: &VlcHttpMsg,
        idempotent: bool,
        payload: bool,
    ) -> VlcResult<VlcHttpMsg> {
        if self.creds.is_some() && self.conn.is_some() {
            return Err(VlcError::Unsupported(
                "switch from HTTPS to HTTP not implemented".to_string(),
            ));
        }

        if idempotent {
            if let Some(resp) = self.reuse(host, port, req, payload) {
                return Ok(resp);
            }
        }

        let proxy = vlc_http_proxy_find(&*self.backend, host, port, false);
        let (mut stream, mut conn) = if let Some(proxy_url) = proxy {
            let parsed = vlc_url_parse(&proxy_url);
            let proxy_host = parsed.host.as_deref().ok_or_else(|| {
                VlcError::InvalidArg("HTTP proxy URL has no host".to_string())
            })?;
            let proxy_port = if parsed.port != 0 {
                parsed.port
            } else {
                VLC_HTTP_DEFAULT_PORT
            };
            self.backend.h1_request(
                &*self.logger,
                proxy_host,
                proxy_port,
                true,
                req,
                idempotent,
                payload,
            )?
        } else {
            let target_port = if port != 0 {
                port
            } else {
                VLC_HTTP_DEFAULT_PORT
            };
            self.backend.h1_request(
                &*self.logger,
                host,
                target_port,
                false,
                req,
                idempotent,
                payload,
            )?
        };

        let resp = match stream.get_initial_msg() {
            Ok(resp) => resp,
            Err(err) => {
                conn.release();
                return Err(err);
            }
        };

        if self.conn.is_some() {
            self.release_conn();
        }
        self.conn = Some(conn);
        Ok(resp)
    }

    /// Sends an HTTP or HTTPS request (`vlc_http_mgr_request`).
    pub fn request(
        &mut self,
        https: bool,
        host: &str,
        port: u16,
        req: &VlcHttpMsg,
        idempotent: bool,
        payload: bool,
    ) -> VlcResult<VlcHttpMsg> {
        if port != 0 && self.backend.is_port_blocked(port) {
            return Err(VlcError::Unsupported(format!(
                "HTTP access to port {port} is blocked"
            )));
        }

        if https {
            self.https_request(host, port, req, idempotent, payload)
        } else {
            self.http_request(host, port, req, idempotent, payload)
        }
    }

    fn cleanup(&mut self) {
        self.release_conn();
        if let Some(mut creds) = self.creds.take() {
            creds.delete();
        }
    }

    /// Destroys the HTTP connection manager (`vlc_http_mgr_destroy`).
    pub fn destroy(mut self) {
        self.cleanup();
    }
}

impl Drop for VlcHttpMgr {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// Allocates an HTTP client connection manager (`vlc_http_mgr_create`).
pub fn vlc_http_mgr_create(
    obj: VlcHttpObject,
    jar: Option<VlcHttpCookieJar>,
    backend: Box<dyn VlcHttpBackend>,
) -> VlcHttpMgr {
    VlcHttpMgr::new(obj, jar, backend)
}

/// Destroys an HTTP client connection manager (`vlc_http_mgr_destroy`).
pub fn vlc_http_mgr_destroy(mgr: VlcHttpMgr) {
    mgr.destroy();
}

/// Sends an HTTP or HTTPS request using `mgr` (`vlc_http_mgr_request`).
pub fn vlc_http_mgr_request(
    mgr: &mut VlcHttpMgr,
    https: bool,
    host: &str,
    port: u16,
    req: &VlcHttpMsg,
    idempotent: bool,
    payload: bool,
) -> VlcResult<VlcHttpMsg> {
    mgr.request(https, host, port, req, idempotent, payload)
}

/// Returns the manager's cookie jar (`vlc_http_mgr_get_jar`).
pub fn vlc_http_mgr_get_jar(mgr: &VlcHttpMgr) -> Option<&VlcHttpCookieJar> {
    mgr.cookie_jar()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockState {
        events: Vec<String>,
        proxy_url: Option<String>,
        blocked_ports: Vec<u16>,
        next_alpn: Option<String>,
        fail_tls_open: bool,
        fail_h2_create: bool,
        fail_stream_open_once: bool,
        fail_initial_msg_once: bool,
        next_statuses: VecDeque<u16>,
    }

    struct MockTlsSession {
        alpn: Option<String>,
        state: Rc<RefCell<MockState>>,
    }

    impl VlcTlsSession for MockTlsSession {
        fn alpn(&self) -> Option<&str> {
            self.alpn.as_deref()
        }

        fn close(&mut self) {
            self.state.borrow_mut().events.push("tls_close".to_string());
        }
    }

    struct MockTlsClient {
        state: Rc<RefCell<MockState>>,
    }

    impl VlcTlsClient for MockTlsClient {
        fn socket_open_tls(
            &self,
            name: &str,
            port: u16,
            service: &str,
            alpn: &[&str],
        ) -> VlcResult<(Box<dyn VlcTlsSession>, Option<String>)> {
            let mut st = self.state.borrow_mut();
            st.events.push(format!(
                "socket_open_tls:{name}:{port}:{service}:{}",
                alpn.join(",")
            ));
            if st.fail_tls_open {
                return Err(VlcError::Io("tls handshake failed".to_string()));
            }
            let negotiated = st.next_alpn.clone();
            Ok((
                Box::new(MockTlsSession {
                    alpn: negotiated.clone(),
                    state: Rc::clone(&self.state),
                }),
                negotiated,
            ))
        }

        fn delete(&mut self) {
            self.state.borrow_mut().events.push("tls_client_delete".to_string());
        }
    }

    struct MockStream {
        status: u16,
        fail_initial: bool,
    }

    impl VlcHttpStream for MockStream {
        fn get_initial_msg(&mut self) -> VlcResult<VlcHttpMsg> {
            if self.fail_initial {
                Err(VlcError::Io("initial msg failed".to_string()))
            } else {
                Ok(VlcHttpMsg::response(self.status))
            }
        }
    }

    struct MockConn {
        id: usize,
        state: Rc<RefCell<MockState>>,
    }

    impl VlcHttpConn for MockConn {
        fn stream_open(
            &mut self,
            req: &VlcHttpMsg,
            has_data: bool,
        ) -> VlcResult<Box<dyn VlcHttpStream>> {
            let mut st = self.state.borrow_mut();
            st.events.push(format!(
                "stream_open:{}:{}:{}",
                self.id,
                req.method.as_deref().unwrap_or(""),
                has_data
            ));
            if st.fail_stream_open_once {
                st.fail_stream_open_once = false;
                return Err(VlcError::Eof);
            }
            let fail_initial = if st.fail_initial_msg_once {
                st.fail_initial_msg_once = false;
                true
            } else {
                false
            };
            let status = st.next_statuses.pop_front().unwrap_or(200);
            Ok(Box::new(MockStream {
                status,
                fail_initial,
            }))
        }

        fn release(&mut self) {
            self.state
                .borrow_mut()
                .events
                .push(format!("conn_release:{}", self.id));
        }
    }

    struct MockBackend {
        state: Rc<RefCell<MockState>>,
        next_conn_id: RefCell<usize>,
    }

    impl MockBackend {
        fn new(state: Rc<RefCell<MockState>>) -> Self {
            Self {
                state,
                next_conn_id: RefCell::new(1),
            }
        }

        fn alloc_id(&self) -> usize {
            let mut id = self.next_conn_id.borrow_mut();
            let cur = *id;
            *id += 1;
            cur
        }
    }

    impl VlcHttpBackend for MockBackend {
        fn get_proxy_url(&self, url: &str) -> Option<String> {
            let mut st = self.state.borrow_mut();
            st.events.push(format!("get_proxy_url:{url}"));
            st.proxy_url.clone()
        }

        fn is_port_blocked(&self, port: u16) -> bool {
            let st = self.state.borrow();
            st.blocked_ports.contains(&port)
        }

        fn tls_client_create(&self) -> VlcResult<Box<dyn VlcTlsClient>> {
            self.state
                .borrow_mut()
                .events
                .push("tls_client_create".to_string());
            Ok(Box::new(MockTlsClient {
                state: Rc::clone(&self.state),
            }))
        }

        fn https_connect_proxy(
            &self,
            _creds: &dyn VlcTlsClient,
            name: &str,
            port: u16,
            two: &mut bool,
            proxy: &str,
        ) -> VlcResult<Box<dyn VlcTlsSession>> {
            let mut st = self.state.borrow_mut();
            st.events
                .push(format!("https_connect_proxy:{name}:{port}:{proxy}"));
            let negotiated = st.next_alpn.clone();
            *two = negotiated.as_deref() == Some(VLC_HTTP_ALPN_H2);
            Ok(Box::new(MockTlsSession {
                alpn: negotiated,
                state: Rc::clone(&self.state),
            }))
        }

        fn h2_conn_create(
            &self,
            _logger: &dyn VlcHttpLogger,
            tls: Box<dyn VlcTlsSession>,
        ) -> Result<Box<dyn VlcHttpConn>, (VlcError, Box<dyn VlcTlsSession>)> {
            let fail = self.state.borrow().fail_h2_create;
            self.state
                .borrow_mut()
                .events
                .push("h2_conn_create".to_string());
            if fail {
                return Err((VlcError::Generic("h2 failed".to_string()), tls));
            }
            let id = self.alloc_id();
            Ok(Box::new(MockConn {
                id,
                state: Rc::clone(&self.state),
            }))
        }

        fn h1_conn_create(
            &self,
            _logger: &dyn VlcHttpLogger,
            _tls: Box<dyn VlcTlsSession>,
            proxy: bool,
        ) -> Result<Box<dyn VlcHttpConn>, (VlcError, Box<dyn VlcTlsSession>)> {
            self.state
                .borrow_mut()
                .events
                .push(format!("h1_conn_create:{proxy}"));
            let id = self.alloc_id();
            Ok(Box::new(MockConn {
                id,
                state: Rc::clone(&self.state),
            }))
        }

        fn h1_request(
            &self,
            _logger: &dyn VlcHttpLogger,
            hostname: &str,
            port: u16,
            proxy: bool,
            _req: &VlcHttpMsg,
            _idempotent: bool,
            _has_data: bool,
        ) -> VlcResult<(Box<dyn VlcHttpStream>, Box<dyn VlcHttpConn>)> {
            let id = self.alloc_id();
            let mut st = self.state.borrow_mut();
            st.events
                .push(format!("h1_request:{hostname}:{port}:{proxy}:{id}"));
            let fail_initial = if st.fail_initial_msg_once {
                st.fail_initial_msg_once = false;
                true
            } else {
                false
            };
            let status = st.next_statuses.pop_front().unwrap_or(200);
            Ok((
                Box::new(MockStream {
                    status,
                    fail_initial,
                }),
                Box::new(MockConn {
                    id,
                    state: Rc::clone(&self.state),
                }),
            ))
        }
    }

    #[test]
    fn test_format_http_origin_url_and_url_parse() {
        assert_eq!(
            format_http_origin_url("example.com", 0, false),
            "http://example.com"
        );
        assert_eq!(
            format_http_origin_url("example.com", 8080, true),
            "https://example.com:8080"
        );
        assert_eq!(
            format_http_origin_url("2001:db8::1", 0, false),
            "http://[2001:db8::1]"
        );
        assert_eq!(
            format_http_origin_url("::1", 8443, true),
            "https://[::1]:8443"
        );

        let parsed = vlc_url_parse("http://user:pw@[::1]:3128/proxy");
        assert_eq!(parsed.protocol.as_deref(), Some("http"));
        assert_eq!(parsed.username.as_deref(), Some("user"));
        assert_eq!(parsed.password.as_deref(), Some("pw"));
        assert_eq!(parsed.host.as_deref(), Some("::1"));
        assert_eq!(parsed.port, 3128);
        assert_eq!(parsed.path.as_deref(), Some("/proxy"));

        let empty = vlc_url_parse("http:///onlypath");
        assert_eq!(empty.host, None);
    }

    #[test]
    fn test_https_connect_alpn_and_default_port() {
        let state = Rc::new(RefCell::new(MockState::default()));
        state.borrow_mut().next_alpn = Some("h2".to_string());
        let creds = MockTlsClient {
            state: Rc::clone(&state),
        };

        let mut two = true;
        let tls = vlc_https_connect(&creds, "cdn.example", 0, &mut two).unwrap();
        assert!(two);
        assert_eq!(tls.alpn(), Some("h2"));
        assert_eq!(
            state.borrow().events,
            vec!["socket_open_tls:cdn.example:443:https:h2,http/1.1"]
        );

        state.borrow_mut().next_alpn = Some("http/1.1".to_string());
        let mut h1_only = false;
        let tls2 = vlc_https_connect(&creds, "cdn.example", 8443, &mut h1_only).unwrap();
        assert!(!h1_only);
        assert_eq!(tls2.alpn(), Some("http/1.1"));
        assert_eq!(
            state.borrow().events[1],
            "socket_open_tls:cdn.example:8443:https:http/1.1"
        );

        state.borrow_mut().fail_tls_open = true;
        let mut preserved = true;
        assert!(vlc_https_connect(&creds, "cdn.example", 0, &mut preserved).is_err());
        assert!(preserved);
    }

    #[test]
    fn test_blocked_ports_and_scheme_switch_rejection() {
        let state = Rc::new(RefCell::new(MockState::default()));
        state.borrow_mut().blocked_ports.push(25);
        let backend = Box::new(MockBackend::new(Rc::clone(&state)));
        let mut mgr = vlc_http_mgr_create(VlcHttpObject::default(), None, backend);
        let req = VlcHttpMsg::request("GET", "http", "example.com", "/");

        let blocked = vlc_http_mgr_request(&mut mgr, false, "example.com", 25, &req, true, false);
        assert!(matches!(blocked, Err(VlcError::Unsupported(_))));

        let ok = vlc_http_mgr_request(&mut mgr, false, "example.com", 0, &req, true, false);
        assert_eq!(ok.unwrap().status, Some(200));

        // Switching from HTTP (no creds, active conn) to HTTPS is rejected.
        let switch = vlc_http_mgr_request(&mut mgr, true, "example.com", 443, &req, true, false);
        assert!(matches!(switch, Err(VlcError::Unsupported(_))));
        vlc_http_mgr_destroy(mgr);
    }

    #[test]
    fn test_reuse_non_idempotent_and_proxy_http_request() {
        let state = Rc::new(RefCell::new(MockState::default()));
        state.borrow_mut().next_alpn = Some("h2".to_string());
        state
            .borrow_mut()
            .next_statuses
            .extend([200, 204, 201, 202]);

        let jar = VlcHttpCookieJar {
            cookies: vec![("sid".to_string(), "abc".to_string())],
        };
        let backend = Box::new(MockBackend::new(Rc::clone(&state)));
        let mut mgr = vlc_http_mgr_create(VlcHttpObject::default(), Some(jar), backend);
        assert_eq!(vlc_http_mgr_get_jar(&mgr).unwrap().cookies.len(), 1);

        let get_req = VlcHttpMsg::request("GET", "https", "example.com", "/a");
        let r1 = vlc_http_mgr_request(&mut mgr, true, "example.com", 0, &get_req, true, false)
            .unwrap();
        assert_eq!(r1.status, Some(200));

        // Idempotent GET reuses conn 1 without opening a new TLS socket.
        let r2 = vlc_http_mgr_request(&mut mgr, true, "example.com", 0, &get_req, true, false)
            .unwrap();
        assert_eq!(r2.status, Some(204));

        // Non-idempotent POST opens a new connection and releases conn 1.
        let post_req = VlcHttpMsg::request("POST", "https", "example.com", "/submit");
        let r3 = vlc_http_mgr_request(&mut mgr, true, "example.com", 0, &post_req, false, true)
            .unwrap();
        assert_eq!(r3.status, Some(201));

        // Broken cached connection is released during idempotent reuse and replaced.
        state.borrow_mut().fail_stream_open_once = true;
        let r4 = vlc_http_mgr_request(&mut mgr, true, "example.com", 0, &get_req, true, false)
            .unwrap();
        assert_eq!(r4.status, Some(202));

        vlc_http_mgr_destroy(mgr);
        let events = &state.borrow().events;
        assert!(events.contains(&"conn_release:1".to_string()));
        assert!(events.contains(&"conn_release:2".to_string()));
        assert!(events.contains(&"conn_release:3".to_string()));
        assert!(events.contains(&"tls_client_delete".to_string()));
    }

    #[test]
    fn test_error_cleanup_on_failed_h2_create_and_http_initial_msg() {
        let state = Rc::new(RefCell::new(MockState::default()));
        state.borrow_mut().next_alpn = Some("h2".to_string());
        state.borrow_mut().fail_h2_create = true;
        let backend = Box::new(MockBackend::new(Rc::clone(&state)));
        let mut mgr = vlc_http_mgr_create(VlcHttpObject::default(), None, backend);
        let req = VlcHttpMsg::request("GET", "https", "example.com", "/");

        assert!(vlc_http_mgr_request(&mut mgr, true, "example.com", 0, &req, true, false).is_err());
        assert!(!mgr.has_connection());
        assert!(mgr.has_tls_credentials());
        assert!(state.borrow().events.contains(&"tls_close".to_string()));
        vlc_http_mgr_destroy(mgr);

        let state2 = Rc::new(RefCell::new(MockState::default()));
        state2.borrow_mut().proxy_url = Some("http://proxy.local:8080".to_string());
        state2.borrow_mut().fail_initial_msg_once = true;
        let backend2 = Box::new(MockBackend::new(Rc::clone(&state2)));
        let mut mgr2 = vlc_http_mgr_create(VlcHttpObject::default(), None, backend2);
        let http_req = VlcHttpMsg::request("GET", "http", "origin.local", "/");

        assert!(
            vlc_http_mgr_request(&mut mgr2, false, "origin.local", 0, &http_req, true, false)
                .is_err()
        );
        assert!(!mgr2.has_connection());
        let events2 = &state2.borrow().events;
        assert!(events2.contains(&"h1_request:proxy.local:8080:true:1".to_string()));
        assert!(events2.contains(&"conn_release:1".to_string()));
    }
}
