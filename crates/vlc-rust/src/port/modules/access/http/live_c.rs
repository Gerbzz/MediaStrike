//! Pure-Rust port of `videolan/vlc` `modules/access/http/live.c` (and `live.h`).
//!
//! HTTP read-only live stream implementation.
//!
//! Upstream provenance:
//! - Original file: `modules/access/http/live.c`
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

use crate::prelude::*;
use std::fmt;

/// Default HTTP request header name added for live streams.
pub const VLC_HTTP_LIVE_ACCEPT_ENCODING_HEADER: &str = "Accept-Encoding";
/// Default HTTP `Accept-Encoding` header value added by `vlc_http_live_req`.
pub const VLC_HTTP_LIVE_ACCEPT_ENCODING_VALUE: &str = "gzip, deflate";

/// HTTP message representation mirroring `struct vlc_http_msg`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcHttpMsg {
    pub status: i32,
    pub headers: Vec<(String, String)>,
    pub mime_type: Option<String>,
    pub redirect_url: Option<String>,
}

impl VlcHttpMsg {
    /// Creates an empty HTTP message.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an HTTP response message with the given status code.
    pub fn with_status(status: i32) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }

    /// Appends or replaces a header (`vlc_http_msg_add_header`).
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self
            .headers
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(&name))
        {
            *existing = value;
        } else {
            self.headers.push((name, value));
        }
    }

    /// Looks up a header value case-insensitively.
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Returns the HTTP status code (`vlc_http_msg_get_status`).
    pub fn status(&self) -> i32 {
        self.status
    }
}

/// Transport abstraction mirroring `struct vlc_http_mgr` for live HTTP resources.
pub trait VlcHttpTransport: Send {
    /// Opens a request and returns the server's HTTP response message.
    fn open(&mut self, res: &VlcHttpResource, req: &VlcHttpMsg) -> VlcResult<VlcHttpMsg>;

    /// Reads the next data block from the active response stream.
    ///
    /// Returning `Ok(None)` corresponds to `NULL` (clean EOF); returning `Err(_)`
    /// corresponds to `vlc_http_error`.
    fn read(&mut self, res: &VlcHttpResource) -> VlcResult<Option<VlcFrame>>;
}

/// HTTP manager wrapper mirroring `struct vlc_http_mgr`.
pub struct VlcHttpMgr {
    transport: Box<dyn VlcHttpTransport>,
}

impl VlcHttpMgr {
    /// Wraps a transport implementation in a `VlcHttpMgr`.
    pub fn new<T: VlcHttpTransport + 'static>(transport: T) -> Self {
        Self {
            transport: Box::new(transport),
        }
    }

    fn open(&mut self, res: &VlcHttpResource, req: &VlcHttpMsg) -> VlcResult<VlcHttpMsg> {
        self.transport.open(res, req)
    }

    fn read(&mut self, res: &VlcHttpResource) -> VlcResult<Option<VlcFrame>> {
        self.transport.read(res)
    }
}

impl fmt::Debug for VlcHttpMgr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpMgr").finish_non_exhaustive()
    }
}

/// Callback table mirroring `struct vlc_http_resource_cbs`.
#[derive(Copy, Clone)]
pub struct VlcHttpResourceCbs {
    pub request_format: fn(&VlcHttpResource, &mut VlcHttpMsg) -> VlcResult<()>,
    pub response_validate: fn(&VlcHttpResource, &VlcHttpMsg) -> VlcResult<()>,
}

impl fmt::Debug for VlcHttpResourceCbs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcHttpResourceCbs").finish_non_exhaustive()
    }
}

/// Request formatter callback (`vlc_http_live_req`).
///
/// Adds `Accept-Encoding: gzip, deflate` to the outgoing HTTP request.
pub fn vlc_http_live_req(_res: &VlcHttpResource, req: &mut VlcHttpMsg) -> VlcResult<()> {
    req.add_header(
        VLC_HTTP_LIVE_ACCEPT_ENCODING_HEADER,
        VLC_HTTP_LIVE_ACCEPT_ENCODING_VALUE,
    );
    Ok(())
}

/// Response validator callback (`vlc_http_live_resp`).
pub fn vlc_http_live_resp(_res: &VlcHttpResource, _resp: &VlcHttpMsg) -> VlcResult<()> {
    Ok(())
}

/// Callback table used by HTTP live resources (`vlc_http_live_callbacks`).
pub const VLC_HTTP_LIVE_CALLBACKS: VlcHttpResourceCbs = VlcHttpResourceCbs {
    request_format: vlc_http_live_req,
    response_validate: vlc_http_live_resp,
};

/// HTTP resource state mirroring `struct vlc_http_resource`.
#[derive(Debug)]
pub struct VlcHttpResource {
    pub cbs: VlcHttpResourceCbs,
    pub response: Option<VlcHttpMsg>,
    pub manager: Option<VlcHttpMgr>,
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

/// Parses an HTTP/HTTPS URI into `(secure, host, port, authority, path, username, password)`.
fn parse_http_uri(
    uri: &str,
) -> VlcResult<(bool, String, u16, String, String, Option<String>, Option<String>)> {
    let (secure, rest) = if let Some(after) = uri.strip_prefix("https://") {
        (true, after)
    } else if let Some(after) = uri.strip_prefix("http://") {
        (false, after)
    } else {
        return Err(VlcError::InvalidArg(format!(
            "unsupported HTTP URI scheme: {uri}"
        )));
    };

    let (authority_part, path_part) = match rest.find(['/', '?', '#']) {
        Some(idx) => {
            let (auth, tail) = rest.split_at(idx);
            let path = if tail.starts_with('/') {
                tail.to_string()
            } else {
                format!("/{tail}")
            };
            (auth, path)
        }
        None => (rest, "/".to_string()),
    };

    let (userinfo, hostport) = match authority_part.rsplit_once('@') {
        Some((user, hp)) => (Some(user), hp),
        None => (None, authority_part),
    };

    let (username, password) = match userinfo {
        Some(ui) => match ui.split_once(':') {
            Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
            None => (Some(ui.to_string()), None),
        },
        None => (None, None),
    };

    if hostport.is_empty() {
        return Err(VlcError::InvalidArg("missing host in HTTP URI".to_string()));
    }

    let default_port: u16 = if secure { 443 } else { 80 };
    let (host, port) = if hostport.starts_with('[') {
        let end_bracket = hostport
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host bracket".to_string()))?;
        let host = &hostport[1..end_bracket];
        let after = &hostport[end_bracket + 1..];
        let port = if let Some(port_str) = after.strip_prefix(':') {
            port_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?
        } else if after.is_empty() {
            default_port
        } else {
            return Err(VlcError::InvalidArg(format!(
                "invalid authority suffix: {after}"
            )));
        };
        (host.to_string(), port)
    } else if let Some((h, port_str)) = hostport.rsplit_once(':') {
        let port = port_str
            .parse::<u16>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?;
        (h.to_string(), port)
    } else {
        (hostport.to_string(), default_port)
    };

    if host.is_empty() {
        return Err(VlcError::InvalidArg("empty host in HTTP URI".to_string()));
    }

    Ok((
        secure,
        host,
        port,
        hostport.to_string(),
        path_part,
        username,
        password,
    ))
}

/// Initializes an HTTP resource (`vlc_http_res_init`).
pub fn vlc_http_res_init(
    cbs: VlcHttpResourceCbs,
    mgr: Option<VlcHttpMgr>,
    uri: &str,
    ua: Option<&str>,
    referrer: Option<&str>,
) -> VlcResult<VlcHttpResource> {
    let (secure, host, port, authority, path, username, password) = parse_http_uri(uri)?;
    Ok(VlcHttpResource {
        cbs,
        response: None,
        manager: mgr,
        secure,
        negotiate: false,
        failure: false,
        host,
        port,
        authority,
        path,
        username,
        password,
        agent: ua.map(str::to_string),
        referrer: referrer.map(str::to_string),
        bearer: None,
    })
}

/// Opens the underlying HTTP resource if not already open (`vlc_http_res_open`).
pub fn vlc_http_res_open(res: &mut VlcHttpResource) -> VlcResult<&VlcHttpMsg> {
    if res.response.is_none() {
        let mut req = VlcHttpMsg::new();
        if let Some(ua) = &res.agent {
            req.add_header("User-Agent", ua.clone());
        }
        if let Some(ref_url) = &res.referrer {
            req.add_header("Referer", ref_url.clone());
        }
        (res.cbs.request_format)(res, &mut req)?;

        let mut mgr = res
            .manager
            .take()
            .ok_or_else(|| VlcError::NoObj)?;
        let open_res = mgr.open(res, &req);
        res.manager = Some(mgr);

        let resp = match open_res {
            Ok(resp) => resp,
            Err(err) => {
                res.failure = true;
                return Err(err);
            }
        };

        if let Err(err) = (res.cbs.response_validate)(res, &resp) {
            res.failure = true;
            return Err(err);
        }

        res.failure = false;
        res.response = Some(resp);
    }

    res.response
        .as_ref()
        .ok_or_else(|| VlcError::Generic("missing HTTP response".to_string()))
}

/// Reads a frame from an HTTP resource (`vlc_http_res_read`).
pub fn vlc_http_res_read(res: &mut VlcHttpResource) -> VlcResult<Option<VlcFrame>> {
    if res.response.is_none() {
        vlc_http_res_open(res)?;
    }

    let mut mgr = res.manager.take().ok_or(VlcError::NoObj)?;
    let read_res = mgr.read(res);
    res.manager = Some(mgr);

    if read_res.is_err() {
        res.failure = true;
    }
    read_res
}

/// Returns the HTTP response status code (`vlc_http_res_get_status` / `vlc_http_live_get_status`).
pub fn vlc_http_live_get_status(res: &mut VlcHttpResource) -> i32 {
    if res.response.is_none() && vlc_http_res_open(res).is_err() {
        return -1;
    }
    res.response.as_ref().map_or(-1, VlcHttpMsg::status)
}

/// Returns the redirection URL if present (`vlc_http_res_get_redirect` / `vlc_http_live_get_redirect`).
pub fn vlc_http_live_get_redirect(res: &mut VlcHttpResource) -> Option<String> {
    if res.response.is_none() && vlc_http_res_open(res).is_err() {
        return None;
    }
    res.response
        .as_ref()
        .and_then(|resp| resp.redirect_url.clone())
}

/// Returns the response MIME type if known (`vlc_http_res_get_type` / `vlc_http_live_get_type`).
pub fn vlc_http_live_get_type(res: &mut VlcHttpResource) -> Option<String> {
    if res.response.is_none() && vlc_http_res_open(res).is_err() {
        return None;
    }
    res.response
        .as_ref()
        .and_then(|resp| resp.mime_type.clone())
}

/// Destroys an HTTP live resource (`vlc_http_res_destroy` / `vlc_http_live_destroy`).
pub fn vlc_http_live_destroy(res: VlcHttpResource) {
    drop(res);
}

/// Creates a live HTTP stream resource (`vlc_http_live_create`).
pub fn vlc_http_live_create(
    mgr: Option<VlcHttpMgr>,
    uri: &str,
    ua: Option<&str>,
    referrer: Option<&str>,
) -> VlcResult<VlcHttpResource> {
    vlc_http_res_init(VLC_HTTP_LIVE_CALLBACKS, mgr, uri, ua, referrer)
}

/// Reads from a live HTTP stream, automatically attempting one reconnect on EOF or error
/// (`vlc_http_live_read`).
///
/// Mirrors upstream `live.c`:
/// 1. Calls `vlc_http_res_read(res)`. If a data frame is returned, returns it immediately.
/// 2. On EOF (`Ok(None)`) or error (`Err(_)`), clears `res.response` (`vlc_http_msg_destroy`)
///    and calls `vlc_http_res_read(res)` again to reconnect.
pub fn vlc_http_live_read(res: &mut VlcHttpResource) -> VlcResult<Option<VlcFrame>> {
    if let Ok(Some(block)) = vlc_http_res_read(res) {
        return Ok(Some(block));
    }

    // Automatically try to reconnect (single reconnect attempt, matching live.c).
    res.response = None;
    vlc_http_res_read(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    struct MockLiveTransport {
        open_requests: Arc<Mutex<Vec<VlcHttpMsg>>>,
        responses: VecDeque<VlcResult<VlcHttpMsg>>,
        reads: VecDeque<VlcResult<Option<VlcFrame>>>,
    }

    impl VlcHttpTransport for MockLiveTransport {
        fn open(&mut self, _res: &VlcHttpResource, req: &VlcHttpMsg) -> VlcResult<VlcHttpMsg> {
            self.open_requests.lock().unwrap().push(req.clone());
            self.responses
                .pop_front()
                .unwrap_or_else(|| Ok(VlcHttpMsg::with_status(200)))
        }

        fn read(&mut self, _res: &VlcHttpResource) -> VlcResult<Option<VlcFrame>> {
            self.reads.pop_front().unwrap_or(Ok(None))
        }
    }

    #[test]
    fn create_parses_uri_and_rejects_invalid() {
        let mut res = vlc_http_live_create(
            None,
            "https://user:pass@stream.example.com:8443/live/channel1.ts",
            Some("VLC/4.0"),
            Some("https://example.com/"),
        )
        .expect("valid https URI should succeed");

        assert!(res.secure);
        assert_eq!(res.host, "stream.example.com");
        assert_eq!(res.port, 8443);
        assert_eq!(res.path, "/live/channel1.ts");
        assert_eq!(res.username.as_deref(), Some("user"));
        assert_eq!(res.password.as_deref(), Some("pass"));
        assert_eq!(res.agent.as_deref(), Some("VLC/4.0"));
        assert_eq!(res.referrer.as_deref(), Some("https://example.com/"));

        let mut req = VlcHttpMsg::new();
        (res.cbs.request_format)(&res, &mut req).unwrap();
        assert_eq!(
            req.get_header(VLC_HTTP_LIVE_ACCEPT_ENCODING_HEADER),
            Some(VLC_HTTP_LIVE_ACCEPT_ENCODING_VALUE)
        );
        res.response = Some(VlcHttpMsg::with_status(200));
        assert_eq!(vlc_http_live_get_status(&mut res), 200);
        vlc_http_live_destroy(res);

        assert!(vlc_http_live_create(None, "ftp://example.com/live", None, None).is_err());
        assert!(vlc_http_live_create(None, "http:///missing-host", None, None).is_err());
    }

    #[test]
    fn read_returns_frame_without_reconnecting() {
        let mut transport = MockLiveTransport::default();
        let mut first_resp = VlcHttpMsg::with_status(200);
        first_resp.mime_type = Some("video/mp2t".to_string());
        transport.responses.push_back(Ok(first_resp));
        transport
            .reads
            .push_back(Ok(Some(VlcFrame::new(vec![0x47, 0x40, 0x00, 0x10]))));

        let mut res = vlc_http_live_create(
            Some(VlcHttpMgr::new(transport)),
            "http://radio.example.org/stream",
            Some("MediaStrike/1.0"),
            None,
        )
        .unwrap();

        let frame = vlc_http_live_read(&mut res)
            .expect("read should succeed")
            .expect("frame should be returned");
        assert_eq!(frame.data, vec![0x47, 0x40, 0x00, 0x10]);
        assert_eq!(vlc_http_live_get_status(&mut res), 200);
        assert_eq!(
            vlc_http_live_get_type(&mut res).as_deref(),
            Some("video/mp2t")
        );
    }

    #[test]
    fn read_reconnects_once_on_eof_or_error_and_preserves_headers() {
        let mut transport = MockLiveTransport::default();
        transport.responses.push_back(Ok(VlcHttpMsg::with_status(200)));
        transport.responses.push_back(Ok(VlcHttpMsg::with_status(200)));
        // First read hits EOF (None), triggering reconnect and second read.
        transport.reads.push_back(Ok(None));
        transport
            .reads
            .push_back(Ok(Some(VlcFrame::new(b"reconnected-after-eof".to_vec()))));
        // Next call hits an I/O error, triggering reconnect and third read.
        transport
            .reads
            .push_back(Err(VlcError::Io("connection reset".to_string())));
        transport
            .reads
            .push_back(Ok(Some(VlcFrame::new(b"reconnected-after-err".to_vec()))));

        let mut res = vlc_http_live_create(
            Some(VlcHttpMgr::new(transport)),
            "http://live.example.org/audio.aac",
            Some("VLC-Test"),
            Some("https://ref.example.org"),
        )
        .unwrap();

        let after_eof = vlc_http_live_read(&mut res)
            .expect("reconnect after EOF should succeed")
            .expect("reconnect frame expected");
        assert_eq!(after_eof.data, b"reconnected-after-eof");

        // Ensure response was replaced by reconnect and headers were formatted.
        let status = vlc_http_live_get_status(&mut res);
        assert_eq!(status, 200);

        let after_err = vlc_http_live_read(&mut res)
            .expect("reconnect after error should succeed")
            .expect("reconnect frame expected");
        assert_eq!(after_err.data, b"reconnected-after-err");
    }

    #[test]
    fn read_sets_accept_encoding_on_open_and_reconnect() {
        let mut transport = MockLiveTransport::default();
        let recorded = Arc::clone(&transport.open_requests);
        let mut resp1 = VlcHttpMsg::with_status(302);
        resp1.redirect_url = Some("https://cdn.example.org/live".to_string());
        transport.responses.push_back(Ok(resp1));
        transport.responses.push_back(Ok(VlcHttpMsg::with_status(200)));
        transport.reads.push_back(Ok(None));
        transport
            .reads
            .push_back(Ok(Some(VlcFrame::new(vec![1, 2, 3]))));

        let mut res = vlc_http_live_create(
            Some(VlcHttpMgr::new(transport)),
            "http://origin.example.org/live",
            None,
            None,
        )
        .unwrap();

        assert_eq!(
            vlc_http_live_get_redirect(&mut res).as_deref(),
            Some("https://cdn.example.org/live")
        );

        let frame = vlc_http_live_read(&mut res).unwrap().unwrap();
        assert_eq!(frame.data, vec![1, 2, 3]);
        assert_eq!(vlc_http_live_get_status(&mut res), 200);
        assert_eq!(vlc_http_live_get_redirect(&mut res), None);

        let reqs = recorded.lock().unwrap();
        assert_eq!(reqs.len(), 2);
        for req in reqs.iter() {
            assert_eq!(
                req.get_header("accept-encoding"),
                Some(VLC_HTTP_LIVE_ACCEPT_ENCODING_VALUE)
            );
        }
    }
}
