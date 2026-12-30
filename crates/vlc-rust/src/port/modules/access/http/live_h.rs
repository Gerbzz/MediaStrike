//! Pure-Rust port of `videolan/vlc` `modules/access/http/live.h`
//! (and its inline live-stream resource contract backed by `http_res`).
//!
//! Upstream source: `modules/access/http/live.h`
//! Copyright (C) 2015 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.

use std::collections::VecDeque;

use crate::prelude::*;

/// HTTP header entry (`name`, `value`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpHeader {
    pub name: String,
    pub value: String,
}

impl VlcHttpHeader {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// Self-contained HTTP request/response message (`struct vlc_http_msg`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcHttpMsg {
    pub status: u16,
    pub headers: Vec<VlcHttpHeader>,
    pub chunks: VecDeque<VlcFrame>,
    pub stream_broken: bool,
}

impl Default for VlcHttpMsg {
    fn default() -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            chunks: VecDeque::new(),
            stream_broken: false,
        }
    }
}

impl VlcHttpMsg {
    pub fn new(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            chunks: VecDeque::new(),
            stream_broken: false,
        }
    }

    /// Adds or replaces an HTTP header (case-insensitive header name matching).
    pub fn add_header(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some(existing) = self
            .headers
            .iter_mut()
            .find(|h| h.name.eq_ignore_ascii_case(&name))
        {
            existing.value = value;
        } else {
            self.headers.push(VlcHttpHeader::new(name, value));
        }
    }

    /// Looks up a header value case-insensitively.
    pub fn get_header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .rev()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }

    /// Pushes a media payload frame (`block_t`) into the response stream.
    pub fn push_frame(&mut self, frame: VlcFrame) {
        self.chunks.push_back(frame);
    }

    /// Pops the next frame, returning `Err(VlcError::Io)` if the stream broke mid-transfer.
    pub fn read_frame(&mut self) -> VlcResult<Option<VlcFrame>> {
        if let Some(frame) = self.chunks.pop_front() {
            return Ok(Some(frame));
        }
        if self.stream_broken {
            return Err(VlcError::Io("HTTP live stream connection reset".to_string()));
        }
        Ok(None)
    }

    /// Returns the `Location` header when `status` is an HTTP redirect (3xx).
    pub fn redirect_location(&self) -> Option<String> {
        if matches!(self.status, 301 | 302 | 303 | 307 | 308) {
            self.get_header("Location").map(str::to_owned)
        } else {
            None
        }
    }

    /// Returns the `Content-Type` header if present and non-empty.
    pub fn content_type(&self) -> Option<String> {
        self.get_header("Content-Type")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }
}

/// HTTP connection manager context (`struct vlc_http_mgr`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcHttpMgr {
    pub default_user_agent: Option<String>,
    pub allow_cookies: bool,
    pub active_resources: usize,
}

impl VlcHttpMgr {
    pub fn new(allow_cookies: bool) -> Self {
        Self {
            default_user_agent: None,
            allow_cookies,
            active_resources: 0,
        }
    }

    pub fn with_user_agent(mut self, ua: impl Into<String>) -> Self {
        self.default_user_agent = Some(ua.into());
        self
    }
}

/// Resource request/response lifecycle callbacks (`struct vlc_http_resource_cbs`).
#[derive(Copy, Clone)]
pub struct VlcHttpResourceCallbacks {
    pub request_format: fn(&VlcHttpResource, &mut VlcHttpMsg) -> VlcResult<()>,
    pub response_validate: fn(&VlcHttpResource, &VlcHttpMsg) -> VlcResult<()>,
}

impl std::fmt::Debug for VlcHttpResourceCallbacks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcHttpResourceCallbacks").finish_non_exhaustive()
    }
}

/// Default request formatter matching `vlc_http_live_req` in `modules/access/http/live.c`.
pub fn vlc_http_live_req(_res: &VlcHttpResource, req: &mut VlcHttpMsg) -> VlcResult<()> {
    req.add_header("Accept-Encoding", "gzip, deflate");
    Ok(())
}

/// Default response validator matching `vlc_http_live_resp` in `modules/access/http/live.c`.
pub fn vlc_http_live_resp(_res: &VlcHttpResource, _resp: &VlcHttpMsg) -> VlcResult<()> {
    Ok(())
}

pub const VLC_HTTP_LIVE_CALLBACKS: VlcHttpResourceCallbacks = VlcHttpResourceCallbacks {
    request_format: vlc_http_live_req,
    response_validate: vlc_http_live_resp,
};

/// HTTP live stream resource (`struct vlc_http_resource`).
#[derive(Debug, Clone)]
pub struct VlcHttpResource {
    pub cbs: VlcHttpResourceCallbacks,
    pub response: Option<VlcHttpMsg>,
    pub pending_responses: VecDeque<VlcHttpMsg>,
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
    pub request_headers: Vec<VlcHttpHeader>,
    pub reconnect_count: u32,
    pub last_retry_after: VlcTick,
}

impl VlcHttpResource {
    /// Enqueues a synthetic or transport-decoded HTTP response for subsequent `open` / `read`.
    pub fn enqueue_response(&mut self, resp: VlcHttpMsg) {
        self.pending_responses.push_back(resp);
    }

    /// Formats the outgoing HTTP request using the resource callbacks.
    pub fn format_request(&self) -> VlcResult<VlcHttpMsg> {
        let mut req = VlcHttpMsg::new(0);
        if let Some(ref ua) = self.agent {
            req.add_header("User-Agent", ua.clone());
        }
        if let Some(ref referrer) = self.referrer {
            req.add_header("Referer", referrer.clone());
        }
        if let Some(ref token) = self.bearer {
            req.add_header("Authorization", format!("Bearer {token}"));
        }
        for hdr in &self.request_headers {
            req.add_header(hdr.name.clone(), hdr.value.clone());
        }
        (self.cbs.request_format)(self, &mut req)?;
        Ok(req)
    }

    /// Opens the resource response if not already open.
    pub fn open(&mut self) -> VlcResult<&mut VlcHttpMsg> {
        if self.response.is_none() {
            let _req = self.format_request()?;
            let next = self
                .pending_responses
                .pop_front()
                .ok_or(VlcError::Eof)?;
            if let Err(err) = (self.cbs.response_validate)(self, &next) {
                self.failure = true;
                return Err(err);
            }
            if let Some(retry_val) = next.get_header("Retry-After") {
                if let Ok(secs) = retry_val.trim().parse::<i64>() {
                    if secs >= 0 {
                        self.last_retry_after = vlc_tick_from_sec(secs);
                    }
                }
            }
            self.failure = next.status >= 400;
            self.response = Some(next);
        }
        self.response.as_mut().ok_or(VlcError::Eof)
    }

    /// Reads the next block from the active response without reconnecting.
    fn read_once(&mut self) -> VlcResult<Option<VlcFrame>> {
        let resp = self.open()?;
        resp.read_frame()
    }
}

/// Parses an HTTP/HTTPS URI into `(secure, host, port, authority, path, username, password)`.
fn parse_http_uri(
    uri: &str,
) -> VlcResult<(
    bool,
    String,
    u16,
    String,
    String,
    Option<String>,
    Option<String>,
)> {
    let trimmed = uri.trim();
    let (secure, rest) = if let Some(r) = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("HTTPS://"))
    {
        (true, r)
    } else if let Some(r) = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("HTTP://"))
    {
        (false, r)
    } else {
        return Err(VlcError::InvalidArg(format!(
            "unsupported HTTP live stream URI scheme: {trimmed}"
        )));
    };

    let (raw_authority, raw_path) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };

    let path = if raw_path.is_empty() {
        "/".to_string()
    } else if raw_path.starts_with('/') {
        raw_path.to_string()
    } else {
        format!("/{raw_path}")
    };

    let (userinfo, host_port) = match raw_authority.rsplit_once('@') {
        Some((u, hp)) => (Some(u), hp),
        None => (None, raw_authority),
    };

    let (username, password) = match userinfo {
        Some(info) => match info.split_once(':') {
            Some((u, p)) => (Some(u.to_string()), Some(p.to_string())),
            None => (Some(info.to_string()), None),
        },
        None => (None, None),
    };

    let default_port = if secure { 443 } else { 80 };
    let (host, port) = if host_port.starts_with('[') {
        let end_bracket = host_port
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unterminated IPv6 host".to_string()))?;
        let host = host_port[1..end_bracket].to_string();
        let after = &host_port[end_bracket + 1..];
        let port = if after.is_empty() {
            default_port
        } else if let Some(port_str) = after.strip_prefix(':') {
            port_str
                .parse::<u16>()
                .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?
        } else {
            return Err(VlcError::InvalidArg(format!(
                "invalid IPv6 authority: {host_port}"
            )));
        };
        (host, port)
    } else if let Some((h, port_str)) = host_port.rsplit_once(':') {
        let port = port_str
            .parse::<u16>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid port: {port_str}")))?;
        (h.to_string(), port)
    } else {
        (host_port.to_string(), default_port)
    };

    if host.is_empty() {
        return Err(VlcError::InvalidArg("missing HTTP host".to_string()));
    }

    Ok((
        secure,
        host,
        port,
        host_port.to_string(),
        path,
        username,
        password,
    ))
}

/// Creates a read-only HTTP live stream resource (`vlc_http_live_create`).
pub fn vlc_http_live_create(
    mgr: &mut VlcHttpMgr,
    uri: &str,
    ua: Option<&str>,
    referrer: Option<&str>,
) -> VlcResult<VlcHttpResource> {
    let (secure, host, port, authority, path, username, password) = parse_http_uri(uri)?;
    let effective_ua = ua
        .map(str::to_owned)
        .or_else(|| mgr.default_user_agent.clone());

    mgr.active_resources = mgr.active_resources.saturating_add(1);

    let mut res = VlcHttpResource {
        cbs: VLC_HTTP_LIVE_CALLBACKS,
        response: None,
        pending_responses: VecDeque::new(),
        secure,
        negotiate: false,
        failure: false,
        host,
        port,
        authority,
        path,
        username,
        password,
        agent: effective_ua,
        referrer: referrer.map(str::to_owned),
        bearer: None,
        request_headers: Vec::new(),
        reconnect_count: 0,
        last_retry_after: VLC_TICK_INVALID,
    };

    let req = res.format_request()?;
    res.request_headers = req.headers;

    Ok(res)
}

/// Reads the next media block from an HTTP live stream, automatically
/// reconnecting once if the current stream ends or errors (`vlc_http_live_read`).
pub fn vlc_http_live_read(res: &mut VlcHttpResource) -> VlcResult<Option<VlcFrame>> {
    match res.read_once() {
        Ok(Some(frame)) => return Ok(Some(frame)),
        Ok(None) | Err(_) => {}
    }

    // Automatically try to reconnect by discarding the previous response and reopening.
    res.response = None;
    res.reconnect_count = res.reconnect_count.saturating_add(1);
    res.read_once()
}

/// Gets the HTTP status code for the resource (`vlc_http_res_get_status`).
pub fn vlc_http_res_get_status(res: &mut VlcHttpResource) -> VlcResult<u16> {
    let resp = res.open()?;
    Ok(resp.status)
}

/// Gets the redirection URL if the HTTP response is a redirect (`vlc_http_res_get_redirect`).
pub fn vlc_http_res_get_redirect(res: &mut VlcHttpResource) -> Option<String> {
    res.response.as_ref().and_then(VlcHttpMsg::redirect_location)
}

/// Gets the MIME `Content-Type` of the HTTP resource (`vlc_http_res_get_type`).
pub fn vlc_http_res_get_type(res: &mut VlcHttpResource) -> Option<String> {
    res.response.as_ref().and_then(VlcHttpMsg::content_type)
}

/// Destroys an HTTP resource, clearing credentials and releasing buffers (`vlc_http_res_destroy`).
pub fn vlc_http_res_destroy(mut res: VlcHttpResource) {
    res.response = None;
    res.pending_responses.clear();
    res.password = None;
    res.bearer = None;
}

/// Macro alias from `live.h`: `#define vlc_http_live_get_status vlc_http_res_get_status`.
#[inline]
pub fn vlc_http_live_get_status(res: &mut VlcHttpResource) -> VlcResult<u16> {
    vlc_http_res_get_status(res)
}

/// Macro alias from `live.h`: `#define vlc_http_live_get_redirect vlc_http_res_get_redirect`.
#[inline]
pub fn vlc_http_live_get_redirect(res: &mut VlcHttpResource) -> Option<String> {
    vlc_http_res_get_redirect(res)
}

/// Macro alias from `live.h`: `#define vlc_http_live_get_type vlc_http_res_get_type`.
#[inline]
pub fn vlc_http_live_get_type(res: &mut VlcHttpResource) -> Option<String> {
    vlc_http_res_get_type(res)
}

/// Macro alias from `live.h`: `#define vlc_http_live_destroy vlc_http_res_destroy`.
#[inline]
pub fn vlc_http_live_destroy(res: VlcHttpResource) {
    vlc_http_res_destroy(res);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_parses_https_uri_and_formats_live_headers() {
        let mut mgr = VlcHttpMgr::new(true);
        let res = vlc_http_live_create(
            &mut mgr,
            "https://user:pass@[::1]:8443/live/stream.ts?token=1",
            Some("VLC/4.0"),
            Some("https://example.org/"),
        )
        .expect("valid HTTPS live URI");

        assert!(res.secure);
        assert_eq!(res.host, "::1");
        assert_eq!(res.port, 8443);
        assert_eq!(res.path, "/live/stream.ts?token=1");
        assert_eq!(res.username.as_deref(), Some("user"));
        assert_eq!(res.password.as_deref(), Some("pass"));
        assert_eq!(mgr.active_resources, 1);

        let req = res.format_request().expect("request formatting succeeds");
        assert_eq!(req.get_header("Accept-Encoding"), Some("gzip, deflate"));
        assert_eq!(req.get_header("User-Agent"), Some("VLC/4.0"));
        assert_eq!(req.get_header("Referer"), Some("https://example.org/"));
    }

    #[test]
    fn create_rejects_invalid_scheme_or_empty_host() {
        let mut mgr = VlcHttpMgr::new(false);
        assert!(matches!(
            vlc_http_live_create(&mut mgr, "rtsp://example.com/live", None, None),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_http_live_create(&mut mgr, "http:///missing-host", None, None),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn status_redirect_and_type_aliases_match_resource_state() {
        let mut mgr = VlcHttpMgr::new(false);
        let mut res =
            vlc_http_live_create(&mut mgr, "http://radio.example.com/stream", None, None)
                .expect("valid HTTP URI");

        let mut redirect_resp = VlcHttpMsg::new(302);
        redirect_resp.add_header("Location", "https://cdn.example.com/stream.aac");
        redirect_resp.add_header("Content-Type", "audio/aac");
        res.enqueue_response(redirect_resp);

        assert_eq!(vlc_http_live_get_status(&mut res), Ok(302));
        assert_eq!(
            vlc_http_live_get_redirect(&mut res).as_deref(),
            Some("https://cdn.example.com/stream.aac")
        );
        assert_eq!(vlc_http_live_get_type(&mut res).as_deref(), Some("audio/aac"));

        vlc_http_live_destroy(res);
    }

    #[test]
    fn live_read_reconnects_automatically_on_broken_stream() {
        let mut mgr = VlcHttpMgr::new(false);
        let mut res = vlc_http_live_create(&mut mgr, "http://live.example.com/feed", None, None)
            .expect("valid HTTP URI");

        let mut first = VlcHttpMsg::new(200);
        first.push_frame(VlcFrame::new(vec![0x47, 0x40, 0x00, 0x10]));
        first.stream_broken = true;
        first.add_header("Retry-After", "2");

        let mut second = VlcHttpMsg::new(200);
        second.push_frame(VlcFrame::new(vec![0x47, 0x00, 0x11, 0x20]));

        res.enqueue_response(first);
        res.enqueue_response(second);

        let f1 = vlc_http_live_read(&mut res)
            .expect("first read ok")
            .expect("first frame present");
        assert_eq!(f1.data, vec![0x47, 0x40, 0x00, 0x10]);
        assert_eq!(res.reconnect_count, 0);
        assert_eq!(res.last_retry_after, vlc_tick_from_sec(2));

        let f2 = vlc_http_live_read(&mut res)
            .expect("reconnect read ok")
            .expect("second frame present");
        assert_eq!(f2.data, vec![0x47, 0x00, 0x11, 0x20]);
        assert_eq!(res.reconnect_count, 1);

        assert!(matches!(vlc_http_live_read(&mut res), Err(VlcError::Eof)));
    }
}
