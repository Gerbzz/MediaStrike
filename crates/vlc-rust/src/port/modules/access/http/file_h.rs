//! Pure-Rust port of `videolan/vlc` `modules/access/http/file.h`
//! (HTTP read-only file interface and RFC 7233 range/status semantics).
//!
//! Upstream provenance:
//! - Original file: `modules/access/http/file.h`
//! - Copyright (C) 2015 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`).

use crate::prelude::*;

/// Sentinel value indicating an unknown HTTP file size (`(uintmax_t)-1` in C).
pub const VLC_HTTP_FILE_SIZE_UNKNOWN: u64 = u64::MAX;

/// Default maximum payload chunk size returned per `vlc_http_file_read` call.
pub const VLC_HTTP_FILE_DEFAULT_CHUNK_SIZE: usize = 65_536;

/// HTTP connection manager (`struct vlc_http_mgr`) configuration and tracking state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpMgr {
    default_user_agent: Option<String>,
    max_redirects: u32,
    chunk_size: usize,
    created_count: u64,
}

impl Default for VlcHttpMgr {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcHttpMgr {
    /// Creates a new HTTP connection manager with default settings.
    pub fn new() -> Self {
        Self {
            default_user_agent: None,
            max_redirects: 5,
            chunk_size: VLC_HTTP_FILE_DEFAULT_CHUNK_SIZE,
            created_count: 0,
        }
    }

    /// Creates a new HTTP connection manager with a default `User-Agent` string.
    pub fn with_user_agent(user_agent: impl Into<String>) -> Self {
        Self {
            default_user_agent: Some(user_agent.into()),
            ..Self::new()
        }
    }

    /// Sets the maximum chunk size (clamped to at least 1 byte) for file reads.
    pub fn set_chunk_size(&mut self, chunk_size: usize) {
        self.chunk_size = chunk_size.max(1);
    }

    /// Returns the configured read chunk size in bytes.
    pub fn chunk_size(&self) -> usize {
        self.chunk_size
    }

    /// Sets the maximum number of HTTP redirects to follow.
    pub fn set_max_redirects(&mut self, max_redirects: u32) {
        self.max_redirects = max_redirects;
    }

    /// Returns the maximum number of HTTP redirects to follow.
    pub fn max_redirects(&self) -> u32 {
        self.max_redirects
    }

    /// Returns the default `User-Agent`, if configured.
    pub fn default_user_agent(&self) -> Option<&str> {
        self.default_user_agent.as_deref()
    }

    /// Returns the number of HTTP file resources created via this manager.
    pub fn created_count(&self) -> u64 {
        self.created_count
    }
}

/// Parsed RFC 7233 `Content-Range` header value (`bytes <start>-<end>/<total|*>` or `bytes */<total>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcHttpContentRange {
    /// Inclusive first byte offset for a `206 Partial Content` byte range.
    pub start: Option<u64>,
    /// Inclusive last byte offset for a `206 Partial Content` byte range.
    pub end: Option<u64>,
    /// Complete entity length in bytes, if known (`None` when `*`).
    pub total: Option<u64>,
}

impl VlcHttpContentRange {
    /// Parses an RFC 7233 `bytes` `Content-Range` header value.
    pub fn parse(header: &str) -> VlcResult<Self> {
        let trimmed = header.trim();
        let rest = if let Some(after) = trimmed.strip_prefix("bytes ") {
            after.trim()
        } else if let Some(after) = trimmed.get(..6).filter(|p| p.eq_ignore_ascii_case("bytes ")) {
            let _ = after;
            trimmed[6..].trim()
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unsupported Content-Range unit: {header}"
            )));
        };

        if let Some(total_str) = rest.strip_prefix("*/") {
            let total = parse_total(total_str)?;
            return Ok(Self {
                start: None,
                end: None,
                total,
            });
        }

        let (range_str, total_str) = rest.split_once('/').ok_or_else(|| {
            VlcError::InvalidArg(format!("missing '/' in Content-Range: {header}"))
        })?;
        let (start_str, end_str) = range_str.split_once('-').ok_or_else(|| {
            VlcError::InvalidArg(format!("missing '-' in Content-Range: {header}"))
        })?;

        let start: u64 = start_str.trim().parse().map_err(|_| {
            VlcError::InvalidArg(format!("invalid Content-Range start: {start_str}"))
        })?;
        let end: u64 = end_str.trim().parse().map_err(|_| {
            VlcError::InvalidArg(format!("invalid Content-Range end: {end_str}"))
        })?;
        if start > end {
            return Err(VlcError::InvalidArg(format!(
                "invalid Content-Range bounds {start}-{end}"
            )));
        }

        let total = parse_total(total_str)?;
        if let Some(t) = total
            && end >= t
        {
            return Err(VlcError::InvalidArg(format!(
                "Content-Range end {end} exceeds total {t}"
            )));
        }

        Ok(Self {
            start: Some(start),
            end: Some(end),
            total,
        })
    }
}

fn parse_total(s: &str) -> VlcResult<Option<u64>> {
    let t = s.trim();
    if t == "*" {
        return Ok(None);
    }
    let val: u64 = t
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid Content-Range total: {t}")))?;
    Ok(Some(val))
}

/// Metadata and optional payload buffer of an HTTP response (`struct vlc_http_msg`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpResponse {
    /// HTTP status code (e.g. 200, 206, 302, 416) or negative on transport failure.
    pub status: i32,
    /// Optional `Content-Length` header value.
    pub content_length: Option<u64>,
    /// Optional parsed `Content-Range` header value.
    pub content_range: Option<VlcHttpContentRange>,
    /// Optional `Accept-Ranges` header value (e.g. `"bytes"` or `"none"`).
    pub accept_ranges: Option<String>,
    /// Optional `Content-Type` MIME type string.
    pub content_type: Option<String>,
    /// Optional `Location` redirect target URL.
    pub redirect: Option<String>,
    /// Response entity body bytes.
    pub body: Vec<u8>,
}

impl VlcHttpResponse {
    /// Constructs a `200 OK` response carrying a full payload buffer.
    pub fn ok_with_body(
        body: Vec<u8>,
        content_type: Option<&str>,
        accept_ranges_bytes: bool,
    ) -> Self {
        let len = body.len() as u64;
        Self {
            status: 200,
            content_length: Some(len),
            content_range: None,
            accept_ranges: Some(if accept_ranges_bytes {
                "bytes".to_owned()
            } else {
                "none".to_owned()
            }),
            content_type: content_type.map(ToOwned::to_owned),
            redirect: None,
            body,
        }
    }

    /// Constructs a `206 Partial Content` response for a byte range.
    pub fn partial_content(
        start: u64,
        end: u64,
        total: Option<u64>,
        content_type: Option<&str>,
        body: Vec<u8>,
    ) -> VlcResult<Self> {
        if start > end {
            return Err(VlcError::InvalidArg(format!(
                "partial content start {start} exceeds end {end}"
            )));
        }
        let len = body.len() as u64;
        Ok(Self {
            status: 206,
            content_length: Some(len),
            content_range: Some(VlcHttpContentRange {
                start: Some(start),
                end: Some(end),
                total,
            }),
            accept_ranges: Some("bytes".to_owned()),
            content_type: content_type.map(ToOwned::to_owned),
            redirect: None,
            body,
        })
    }

    /// Constructs an HTTP 3xx redirect response.
    pub fn redirect(status: i32, location: impl Into<String>) -> Self {
        Self {
            status,
            content_length: None,
            content_range: None,
            accept_ranges: None,
            content_type: None,
            redirect: Some(location.into()),
            body: Vec::new(),
        }
    }

    /// Constructs a `416 Range Not Satisfiable` response with optional total size.
    pub fn range_not_satisfiable(total: Option<u64>) -> Self {
        Self {
            status: 416,
            content_length: None,
            content_range: total.map(|t| VlcHttpContentRange {
                start: None,
                end: None,
                total: Some(t),
            }),
            accept_ranges: Some("bytes".to_owned()),
            content_type: None,
            redirect: None,
            body: Vec::new(),
        }
    }

    /// Returns whether `Accept-Ranges` advertises the `"bytes"` token per RFC 7233.
    fn accepts_byte_ranges(&self) -> bool {
        if self.status == 206 || self.status == 416 {
            return true;
        }
        self.accept_ranges
            .as_deref()
            .is_some_and(|val| {
                val.split(',')
                    .any(|token| token.trim().eq_ignore_ascii_case("bytes"))
            })
    }

    /// Computes the remote file size from response status and headers, or `None` if unknown.
    fn file_size(&self) -> Option<u64> {
        if self.status < 0 {
            return None;
        }
        if self.status == 206 {
            if let Some(range) = self.content_range {
                if let Some(total) = range.total {
                    return Some(total);
                }
                if let Some(end) = range.end {
                    return end.checked_add(1);
                }
            }
            return None;
        }
        if self.status == 416 {
            return self.content_range.and_then(|r| r.total);
        }
        if self.status >= 300 || self.status == 201 {
            return None;
        }
        self.content_length
    }
}

/// Remote HTTP read-only file resource (`struct vlc_http_resource` / `struct vlc_http_file`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcHttpResource {
    url: String,
    secure: bool,
    host: String,
    port: u16,
    path: String,
    username: Option<String>,
    password: Option<String>,
    agent: Option<String>,
    referrer: Option<String>,
    offset: u64,
    chunk_size: usize,
    response: Option<VlcHttpResponse>,
}

impl VlcHttpResource {
    /// Returns the original resource URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns `true` if the resource uses `https://`.
    pub fn is_secure(&self) -> bool {
        self.secure
    }

    /// Returns the parsed target hostname.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// Returns the resolved TCP port (defaulting to 80 for HTTP or 443 for HTTPS).
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the request path (including any query string).
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the configured `User-Agent` header value, if any.
    pub fn user_agent(&self) -> Option<&str> {
        self.agent.as_deref()
    }

    /// Returns the configured `Referer` URL, if any.
    pub fn referrer(&self) -> Option<&str> {
        self.referrer.as_deref()
    }

    /// Returns the optional basic-auth credentials parsed from the URL authority.
    pub fn credentials(&self) -> (Option<&str>, Option<&str>) {
        (self.username.as_deref(), self.password.as_deref())
    }

    /// Returns the current read byte offset.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// Attaches or replaces the active HTTP response metadata/body on this resource.
    pub fn set_response(&mut self, response: VlcHttpResponse) {
        self.response = Some(response);
    }

    /// Returns a reference to the current HTTP response, if opened.
    pub fn response(&self) -> Option<&VlcHttpResponse> {
        self.response.as_ref()
    }
}

struct ParsedHttpUrl {
    secure: bool,
    host: String,
    port: u16,
    path: String,
    username: Option<String>,
    password: Option<String>,
}

fn parse_http_url(url: &str) -> VlcResult<ParsedHttpUrl> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg("HTTP file URL must not be empty".into()));
    }

    let (secure, default_port, rest) = if let Some(r) = trimmed.strip_prefix("http://") {
        (false, 80u16, r)
    } else if let Some(r) = trimmed.strip_prefix("https://") {
        (true, 443u16, r)
    } else if let Some(scheme_pos) = trimmed.find("://") {
        let scheme = &trimmed[..scheme_pos];
        if scheme.eq_ignore_ascii_case("http") {
            (false, 80u16, &trimmed[scheme_pos + 3..])
        } else if scheme.eq_ignore_ascii_case("https") {
            (true, 443u16, &trimmed[scheme_pos + 3..])
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported URI scheme for HTTP file: {scheme}"
            )));
        }
    } else {
        return Err(VlcError::InvalidArg(format!(
            "missing http:// or https:// scheme in URL: {url}"
        )));
    };

    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(idx) => {
            let auth = &rest[..idx];
            let tail = &rest[idx..];
            let normalized_path = if tail.starts_with('/') {
                tail.to_owned()
            } else {
                format!("/{tail}")
            };
            (auth, normalized_path)
        }
        None => (rest, "/".to_owned()),
    };

    if authority.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "missing host authority in URL: {url}"
        )));
    }

    let (username, password, hostport) = match authority.rsplit_once('@') {
        Some((userinfo, hp)) => {
            let (u, p) = match userinfo.split_once(':') {
                Some((user, pass)) => (Some(user.to_owned()), Some(pass.to_owned())),
                None => (Some(userinfo.to_owned()), None),
            };
            (u, p, hp)
        }
        None => (None, None, authority),
    };

    let (host, port) = if let Some(after_open) = hostport.strip_prefix('[') {
        let close_idx = after_open.find(']').ok_or_else(|| {
            VlcError::InvalidArg(format!("unclosed IPv6 host bracket in URL: {url}"))
        })?;
        let ipv6_host = &after_open[..close_idx];
        if ipv6_host.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty IPv6 host in URL: {url}")));
        }
        let remainder = &after_open[close_idx + 1..];
        let port = if remainder.is_empty() {
            default_port
        } else if let Some(port_str) = remainder.strip_prefix(':') {
            port_str.parse::<u16>().map_err(|_| {
                VlcError::InvalidArg(format!("invalid port in URL: {port_str}"))
            })?
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected authority suffix in URL: {remainder}"
            )));
        };
        (ipv6_host.to_owned(), port)
    } else if let Some((h, port_str)) = hostport.rsplit_once(':') {
        if h.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty host in URL: {url}")));
        }
        let port = port_str.parse::<u16>().map_err(|_| {
            VlcError::InvalidArg(format!("invalid port in URL: {port_str}"))
        })?;
        (h.to_owned(), port)
    } else {
        if hostport.is_empty() {
            return Err(VlcError::InvalidArg(format!("empty host in URL: {url}")));
        }
        (hostport.to_owned(), default_port)
    };

    Ok(ParsedHttpUrl {
        secure,
        host,
        port,
        path,
        username,
        password,
    })
}

/// Creates an HTTP read-only file resource (`vlc_http_file_create`).
///
/// Allocates and initializes a [`VlcHttpResource`] for a remote HTTP-served
/// read-only file using `mgr`, `url`, optional user agent `ua`, and optional
/// referral URL `ref_url`.
pub fn vlc_http_file_create(
    mgr: &mut VlcHttpMgr,
    url: &str,
    ua: Option<&str>,
    ref_url: Option<&str>,
) -> VlcResult<VlcHttpResource> {
    let parsed = parse_http_url(url)?;
    mgr.created_count = mgr.created_count.saturating_add(1);

    let agent = ua
        .map(ToOwned::to_owned)
        .or_else(|| mgr.default_user_agent.clone());

    Ok(VlcHttpResource {
        url: url.trim().to_owned(),
        secure: parsed.secure,
        host: parsed.host,
        port: parsed.port,
        path: parsed.path,
        username: parsed.username,
        password: parsed.password,
        agent,
        referrer: ref_url.map(ToOwned::to_owned),
        offset: 0,
        chunk_size: mgr.chunk_size,
        response: None,
    })
}

/// Gets the HTTP file size in bytes (`vlc_http_file_get_size`).
///
/// Returns [`VLC_HTTP_FILE_SIZE_UNKNOWN`] (`u64::MAX`, matching `(uintmax_t)-1`)
/// if the size is unknown or the resource has no valid response yet.
pub fn vlc_http_file_get_size(file: &VlcHttpResource) -> u64 {
    file.response
        .as_ref()
        .and_then(VlcHttpResponse::file_size)
        .unwrap_or(VLC_HTTP_FILE_SIZE_UNKNOWN)
}

/// Checks whether the HTTP file supports byte-range seeking (`vlc_http_file_can_seek`).
pub fn vlc_http_file_can_seek(file: &VlcHttpResource) -> bool {
    let Some(resp) = file.response.as_ref() else {
        return false;
    };
    if resp.status < 0 {
        return false;
    }
    resp.accepts_byte_ranges()
}

/// Sets the read byte offset (`vlc_http_file_seek`).
///
/// Updates the byte offset for subsequent reads when the resource supports
/// seeking or when rewinding to `0` on a non-error response.
pub fn vlc_http_file_seek(file: &mut VlcHttpResource, offset: u64) -> VlcResult<()> {
    if let Some(resp) = file.response.as_ref() {
        if resp.status < 0 {
            return Err(VlcError::Io("cannot seek on failed HTTP response".into()));
        }
        let allowed = resp.accepts_byte_ranges()
            || (offset == 0 && (200..300).contains(&resp.status));
        if !allowed {
            return Err(VlcError::Unsupported(
                "HTTP resource does not support byte-range seeking".into(),
            ));
        }
    }
    file.offset = offset;
    Ok(())
}

/// Reads the next data chunk from an HTTP file and advances the read offset (`vlc_http_file_read`).
///
/// Returns `Ok(Some(frame))` with the read bytes, `Ok(None)` on end-of-file, or
/// an error if no response stream is available or the HTTP status is an error.
pub fn vlc_http_file_read(file: &mut VlcHttpResource) -> VlcResult<Option<VlcFrame>> {
    let Some(resp) = file.response.as_ref() else {
        return Err(VlcError::Io("HTTP file has no response stream".into()));
    };
    if resp.status < 200 || resp.status >= 300 {
        return Err(VlcError::Io(format!(
            "cannot read HTTP file with status {}",
            resp.status
        )));
    }

    let base_offset = if resp.status == 206 {
        resp.content_range.and_then(|r| r.start).unwrap_or(0)
    } else {
        0
    };

    if file.offset < base_offset {
        return Err(VlcError::Io(format!(
            "read offset {} precedes partial response start {}",
            file.offset, base_offset
        )));
    }

    let rel_offset = file.offset - base_offset;
    let body_len = resp.body.len() as u64;
    if rel_offset >= body_len {
        return Ok(None);
    }

    let start_idx = rel_offset as usize;
    let chunk_limit = file.chunk_size.max(1);
    let end_idx = start_idx.saturating_add(chunk_limit).min(resp.body.len());
    let chunk = resp.body[start_idx..end_idx].to_vec();
    file.offset = file.offset.saturating_add(chunk.len() as u64);

    Ok(Some(VlcFrame::new(chunk)))
}

/// Gets the HTTP status code of a resource (`vlc_http_res_get_status`), or `-1` if unavailable.
pub fn vlc_http_res_get_status(res: &VlcHttpResource) -> i32 {
    res.response.as_ref().map_or(-1, |resp| resp.status)
}

/// Gets the redirection URL of a resource if its status is 3xx (`vlc_http_res_get_redirect`).
pub fn vlc_http_res_get_redirect(res: &VlcHttpResource) -> Option<&str> {
    let resp = res.response.as_ref()?;
    if (300..400).contains(&resp.status) {
        resp.redirect.as_deref()
    } else {
        None
    }
}

/// Gets the MIME `Content-Type` string of a resource (`vlc_http_res_get_type`).
pub fn vlc_http_res_get_type(res: &VlcHttpResource) -> Option<&str> {
    let resp = res.response.as_ref()?;
    if resp.status < 0 {
        return None;
    }
    resp.content_type.as_deref()
}

/// Destroys an HTTP resource (`vlc_http_res_destroy`).
pub fn vlc_http_res_destroy(res: VlcHttpResource) {
    drop(res);
}

/// Macro-equivalent alias for [`vlc_http_res_get_status`] (`vlc_http_file_get_status`).
pub fn vlc_http_file_get_status(file: &VlcHttpResource) -> i32 {
    vlc_http_res_get_status(file)
}

/// Macro-equivalent alias for [`vlc_http_res_get_redirect`] (`vlc_http_file_get_redirect`).
pub fn vlc_http_file_get_redirect(file: &VlcHttpResource) -> Option<&str> {
    vlc_http_res_get_redirect(file)
}

/// Macro-equivalent alias for [`vlc_http_res_get_type`] (`vlc_http_file_get_type`).
pub fn vlc_http_file_get_type(file: &VlcHttpResource) -> Option<&str> {
    vlc_http_res_get_type(file)
}

/// Macro-equivalent alias for [`vlc_http_res_destroy`] (`vlc_http_file_destroy`).
pub fn vlc_http_file_destroy(file: VlcHttpResource) {
    vlc_http_res_destroy(file);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_parses_urls_and_rejects_invalid() {
        let mut mgr = VlcHttpMgr::with_user_agent("MediaStrike/1.0");
        let file = vlc_http_file_create(
            &mut mgr,
            "https://alice:secret@[::1]:8443/media/clip.mp4?t=1",
            None,
            Some("https://example.org/index.html"),
        )
        .expect("valid HTTPS IPv6 URL should succeed");

        assert!(file.is_secure());
        assert_eq!(file.host(), "::1");
        assert_eq!(file.port(), 8443);
        assert_eq!(file.path(), "/media/clip.mp4?t=1");
        assert_eq!(file.credentials(), (Some("alice"), Some("secret")));
        assert_eq!(file.user_agent(), Some("MediaStrike/1.0"));
        assert_eq!(file.referrer(), Some("https://example.org/index.html"));
        assert_eq!(mgr.created_count(), 1);
        assert_eq!(vlc_http_file_get_size(&file), VLC_HTTP_FILE_SIZE_UNKNOWN);
        assert_eq!(vlc_http_file_get_status(&file), -1);
        assert!(!vlc_http_file_can_seek(&file));

        assert!(vlc_http_file_create(&mut mgr, "ftp://host/file", None, None).is_err());
        assert!(vlc_http_file_create(&mut mgr, "", None, None).is_err());
    }

    #[test]
    fn size_seek_and_read_chunking_work() {
        let mut mgr = VlcHttpMgr::new();
        mgr.set_chunk_size(4);
        let mut file =
            vlc_http_file_create(&mut mgr, "http://cdn.example.com/test.bin", Some("TestUA"), None)
                .unwrap();

        file.set_response(VlcHttpResponse::ok_with_body(
            b"0123456789".to_vec(),
            Some("application/octet-stream"),
            true,
        ));

        assert_eq!(vlc_http_file_get_status(&file), 200);
        assert_eq!(vlc_http_file_get_size(&file), 10);
        assert_eq!(vlc_http_file_get_type(&file), Some("application/octet-stream"));
        assert_eq!(vlc_http_file_get_redirect(&file), None);
        assert!(vlc_http_file_can_seek(&file));

        let f1 = vlc_http_file_read(&mut file).unwrap().unwrap();
        assert_eq!(f1.data, b"0123");
        assert_eq!(file.offset(), 4);

        vlc_http_file_seek(&mut file, 8).unwrap();
        let f2 = vlc_http_file_read(&mut file).unwrap().unwrap();
        assert_eq!(f2.data, b"89");
        assert_eq!(file.offset(), 10);

        assert_eq!(vlc_http_file_read(&mut file).unwrap(), None);
        vlc_http_file_destroy(file);
    }

    #[test]
    fn content_range_and_partial_content_semantics() {
        let parsed = VlcHttpContentRange::parse("bytes 100-199/1024").unwrap();
        assert_eq!(parsed.start, Some(100));
        assert_eq!(parsed.end, Some(199));
        assert_eq!(parsed.total, Some(1024));

        let open_end = VlcHttpContentRange::parse("bytes 0-9/*").unwrap();
        assert_eq!(open_end.total, None);

        let unsat = VlcHttpContentRange::parse("bytes */512").unwrap();
        assert_eq!(unsat.start, None);
        assert_eq!(unsat.total, Some(512));

        assert!(VlcHttpContentRange::parse("items 0-1/2").is_err());
        assert!(VlcHttpContentRange::parse("bytes 10-5/20").is_err());

        let mut mgr = VlcHttpMgr::new();
        let mut file =
            vlc_http_file_create(&mut mgr, "http://example.com/stream", None, None).unwrap();
        let resp =
            VlcHttpResponse::partial_content(5, 8, Some(100), Some("video/mp4"), b"abcd".to_vec())
                .unwrap();
        file.set_response(resp);
        vlc_http_file_seek(&mut file, 5).unwrap();

        assert_eq!(vlc_http_file_get_size(&file), 100);
        assert!(vlc_http_file_can_seek(&file));
        let frame = vlc_http_file_read(&mut file).unwrap().unwrap();
        assert_eq!(frame.data, b"abcd");
        assert_eq!(file.offset(), 9);
    }

    #[test]
    fn redirect_and_non_seekable_guards() {
        let mut mgr = VlcHttpMgr::new();
        let mut file =
            vlc_http_file_create(&mut mgr, "http://example.com/old", None, None).unwrap();

        file.set_response(VlcHttpResponse::redirect(302, "https://example.com/new"));
        assert_eq!(vlc_http_file_get_status(&file), 302);
        assert_eq!(
            vlc_http_file_get_redirect(&file),
            Some("https://example.com/new")
        );
        assert_eq!(vlc_http_file_get_size(&file), VLC_HTTP_FILE_SIZE_UNKNOWN);
        assert!(vlc_http_file_read(&mut file).is_err());

        file.set_response(VlcHttpResponse::ok_with_body(b"live".to_vec(), None, false));
        assert!(!vlc_http_file_can_seek(&file));
        assert!(vlc_http_file_seek(&mut file, 2).is_err());
        assert!(vlc_http_file_seek(&mut file, 0).is_ok());

        file.set_response(VlcHttpResponse::range_not_satisfiable(Some(42)));
        assert_eq!(vlc_http_file_get_size(&file), 42);
        assert!(vlc_http_file_can_seek(&file));
    }
}
