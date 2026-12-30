//! Pure-Rust port of `videolan/vlc` `modules/access/webdav.c`
//! (WebDAV directory browsing access plug-in).
//!
//! Upstream provenance:
//! - Source: `modules/access/webdav.c` (Copyright (C) 2026 VLC authors and VideoLAN)
//! - Author: Felix Paul Kühne
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::HashMap;

use crate::prelude::*;

/// VLC module descriptor constants matching `vlc_module_begin()` in `modules/access/webdav.c`.
pub const WEBDAV_MODULE_SHORTNAME: &str = "WebDAV";
pub const WEBDAV_MODULE_DESCRIPTION: &str = "WebDAV input";
pub const WEBDAV_MODULE_CAPABILITY: &str = "access";
pub const WEBDAV_MODULE_SCORE: i32 = 0;
pub const WEBDAV_SHORTCUTS: [&str; 4] = ["dav", "davs", "webdav", "webdavs"];

/// Standard WebDAV XML namespace URI (RFC 4918).
pub const DAV_NAMESPACE: &str = "DAV:";

/// Default PTS delay returned by `HttpRespControl` (`DEFAULT_PTS_DELAY`, 300 ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// XML whitespace characters stripped by `DupXmlText`.
const XML_WS: &[char] = &[' ', '\t', '\r', '\n'];

/// Item type emitted by directory reading (`ITEM_TYPE_DIRECTORY` / `ITEM_TYPE_FILE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DavItemType {
    Directory,
    File,
}

/// A parsed `<D:response>` entry from a WebDAV `PROPFIND` multistatus document (`struct dav_entry`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DavEntry {
    pub href: String,
    pub name: Option<String>,
    pub is_collection: bool,
    pub size: Option<u64>,
    pub mtime: Option<i64>,
}

/// Directory item produced by [`WebdavAccess::dir_read`] / [`emit_entry`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DavReaddirItem {
    pub url: String,
    pub name: String,
    pub item_type: DavItemType,
    pub net: bool,
    pub size: Option<u64>,
    pub mtime: Option<i64>,
}

/// Parsed URL components mirroring `vlc_url_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WebdavUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u16,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

impl WebdavUrl {
    /// Parses a URL string (`vlc_UrlParse` / `vlc_UrlParseFixup` semantics).
    pub fn parse(input: &str) -> VlcResult<Self> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg("empty URL".into()));
        }

        let (without_frag, fragment) = match trimmed.find('#') {
            Some(idx) => (&trimmed[..idx], Some(trimmed[idx + 1..].to_string())),
            None => (trimmed, None),
        };

        let (without_opt, option) = match without_frag.find('?') {
            Some(idx) => (&without_frag[..idx], Some(without_frag[idx + 1..].to_string())),
            None => (without_frag, None),
        };

        let (protocol, rest) = if let Some(idx) = without_opt.find("://") {
            let proto = &without_opt[..idx];
            if proto.is_empty()
                || !proto
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            {
                return Err(VlcError::InvalidArg(format!("invalid URL scheme: {proto}")));
            }
            (Some(proto.to_string()), &without_opt[idx + 3..])
        } else {
            return Ok(Self {
                protocol: None,
                username: None,
                password: None,
                host: None,
                port: 0,
                path: Some(without_opt.to_string()),
                option,
                fragment,
            });
        };

        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], Some(rest[idx..].to_string())),
            None => (rest, None),
        };

        let (userinfo, hostport) = match authority.rfind('@') {
            Some(idx) => (Some(&authority[..idx]), &authority[idx + 1..]),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(ui) => match ui.find(':') {
                Some(idx) => (
                    Some(percent_decode(&ui[..idx])),
                    Some(percent_decode(&ui[idx + 1..])),
                ),
                None => (Some(percent_decode(ui)), None),
            },
            None => (None, None),
        };

        let (host, port) = parse_host_port(hostport)?;

        Ok(Self {
            protocol,
            username,
            password,
            host,
            port,
            path,
            option,
            fragment,
        })
    }

    /// Composes the URL back into a string (`vlc_uri_compose`).
    pub fn compose(&self) -> Option<String> {
        let proto = self.protocol.as_deref()?;
        let mut out = String::new();
        out.push_str(proto);
        out.push_str("://");

        if let Some(user) = self.username.as_deref() {
            out.push_str(&percent_encode_userinfo(user));
            if let Some(pass) = self.password.as_deref() {
                out.push(':');
                out.push_str(&percent_encode_userinfo(pass));
            }
            out.push('@');
        }

        if let Some(host) = self.host.as_deref() {
            out.push_str(&format_authority(host, self.port));
        }

        if let Some(path) = self.path.as_deref() {
            if !path.is_empty() && !path.starts_with('/') {
                out.push('/');
            }
            out.push_str(path);
        }

        if let Some(opt) = self.option.as_deref() {
            out.push('?');
            out.push_str(opt);
        }

        if let Some(frag) = self.fragment.as_deref() {
            out.push('#');
            out.push_str(frag);
        }

        Some(out)
    }
}

fn parse_host_port(hostport: &str) -> VlcResult<(Option<String>, u16)> {
    if hostport.is_empty() {
        return Ok((None, 0));
    }
    if let Some(stripped) = hostport.strip_prefix('[') {
        let end = stripped
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unterminated IPv6 host literal".into()))?;
        let host = stripped[..end].to_string();
        let after = &stripped[end + 1..];
        let port = if let Some(p) = after.strip_prefix(':') {
            parse_port_str(p)?
        } else if after.is_empty() {
            0
        } else {
            return Err(VlcError::InvalidArg("invalid IPv6 host:port".into()));
        };
        return Ok((Some(host), port));
    }

    match hostport.rfind(':') {
        Some(idx) if !hostport[..idx].contains(':') => {
            let host = hostport[..idx].to_string();
            let port = parse_port_str(&hostport[idx + 1..])?;
            Ok((if host.is_empty() { None } else { Some(host) }, port))
        }
        _ => Ok((Some(hostport.to_string()), 0)),
    }
}

fn parse_port_str(s: &str) -> VlcResult<u16> {
    if s.is_empty() {
        return Ok(0);
    }
    let port: u16 = s
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port: {s}")))?;
    Ok(port)
}

/// Formats an HTTP/WebDAV `Host` authority (`vlc_http_authority`).
pub fn format_authority(host: &str, port: u16) -> String {
    let mut out = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]")
    } else {
        host.to_string()
    };
    if port != 0 {
        out.push(':');
        out.push_str(&port.to_string());
    }
    out
}

/// Percent-decodes a URI component in place (`vlc_uri_decode`).
pub fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_encode_userinfo(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(char::from(b"0123456789ABCDEF"[(b >> 4) as usize]));
            out.push(char::from(b"0123456789ABCDEF"[(b & 0x0F) as usize]));
        }
    }
    out
}

/// Resolves a relative or absolute URI reference against `base_uri` (RFC 3986 §5.2 / `vlc_uri_resolve`).
pub fn uri_resolve(base_uri: &str, reference: &str) -> Option<String> {
    if reference.is_empty() {
        return Some(base_uri.to_string());
    }

    // Check if reference already has a scheme (scheme ":" ...).
    if let Some(colon) = reference.find(':') {
        let before = &reference[..colon];
        if !before.is_empty()
            && before
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            && before.as_bytes()[0].is_ascii_alphabetic()
        {
            return Some(reference.to_string());
        }
    }

    let base = WebdavUrl::parse(base_uri).ok()?;
    let base_scheme = base.protocol.as_deref()?;
    let base_host = base.host.as_deref()?;

    // Network-path reference (`//authority/path`).
    if let Some(net_ref) = reference.strip_prefix("//") {
        return Some(format!("{base_scheme}://{net_ref}"));
    }

    let (ref_main, ref_frag) = match reference.find('#') {
        Some(idx) => (&reference[..idx], Some(&reference[idx + 1..])),
        None => (reference, None),
    };
    let (ref_path, ref_query) = match ref_main.find('?') {
        Some(idx) => (&ref_main[..idx], Some(&ref_main[idx + 1..])),
        None => (ref_main, None),
    };

    let base_path = base.path.as_deref().unwrap_or("/");
    let (target_path, target_query) = if ref_path.is_empty() {
        let q = ref_query.or(base.option.as_deref());
        (base_path.to_string(), q.map(str::to_string))
    } else if ref_path.starts_with('/') {
        (remove_dot_segments(ref_path), ref_query.map(str::to_string))
    } else {
        let merged = merge_paths(base_path, ref_path);
        (remove_dot_segments(&merged), ref_query.map(str::to_string))
    };

    let resolved = WebdavUrl {
        protocol: Some(base_scheme.to_string()),
        username: base.username.clone(),
        password: base.password.clone(),
        host: Some(base_host.to_string()),
        port: base.port,
        path: Some(target_path),
        option: target_query,
        fragment: ref_frag.map(str::to_string),
    };
    resolved.compose()
}

fn merge_paths(base_path: &str, rel_path: &str) -> String {
    if base_path.is_empty() {
        return format!("/{rel_path}");
    }
    match base_path.rfind('/') {
        Some(idx) => {
            let mut s = base_path[..=idx].to_string();
            s.push_str(rel_path);
            s
        }
        None => format!("/{rel_path}"),
    }
}

fn remove_dot_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    if out.is_empty() {
        "/".to_string()
    } else {
        out
    }
}

/// Stream control queries handled by `HttpRespControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HttpStreamControl {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
}

/// Response returned by `HttpStreamControl`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HttpStreamControlReply {
    Bool(bool),
    PtsDelay(VlcTick),
}

/// Lazy chunk-reading wrapper around an HTTP response body (`HttpRespStream`).
#[derive(Debug, Clone)]
pub struct HttpRespStream {
    chunks: Vec<Vec<u8>>,
    cursor: usize,
    eof: bool,
    failed: bool,
}

impl HttpRespStream {
    /// Creates a new stream from response body chunks.
    pub fn from_chunks(chunks: Vec<Vec<u8>>) -> Self {
        Self {
            chunks,
            cursor: 0,
            eof: false,
            failed: false,
        }
    }

    /// Creates a new stream from a single body buffer.
    pub fn from_bytes(body: Vec<u8>) -> Self {
        if body.is_empty() {
            Self::from_chunks(Vec::new())
        } else {
            Self::from_chunks(vec![body])
        }
    }

    /// Creates a stream representing an HTTP read error (`vlc_http_error`).
    pub fn with_error() -> Self {
        Self {
            chunks: Vec::new(),
            cursor: 0,
            eof: false,
            failed: true,
        }
    }

    /// Reads the next block (`HttpRespBlock`). Returns `Ok(None)` at EOF.
    pub fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
        if self.failed {
            return Err(VlcError::Io("HTTP stream read error".into()));
        }
        if self.cursor >= self.chunks.len() {
            self.eof = true;
            return Ok(None);
        }
        let data = std::mem::take(&mut self.chunks[self.cursor]);
        self.cursor += 1;
        Ok(Some(VlcFrame::new(data)))
    }

    /// Reports whether EOF has been reached.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Handles stream control queries (`HttpRespControl`).
    pub fn control(&self, query: HttpStreamControl) -> VlcResult<HttpStreamControlReply> {
        match query {
            HttpStreamControl::CanSeek
            | HttpStreamControl::CanFastSeek
            | HttpStreamControl::CanPause
            | HttpStreamControl::CanControlPace => Ok(HttpStreamControlReply::Bool(false)),
            HttpStreamControl::GetPtsDelay => {
                Ok(HttpStreamControlReply::PtsDelay(DEFAULT_PTS_DELAY))
            }
        }
    }

    /// Drains all remaining blocks into a contiguous byte buffer for XML parsing.
    pub fn read_all(&mut self) -> VlcResult<Vec<u8>> {
        let mut buf = Vec::new();
        while let Some(frame) = self.read_block()? {
            buf.extend_from_slice(&frame.data);
        }
        Ok(buf)
    }
}

/// Outgoing `PROPFIND` HTTP request produced by `DoPropfind`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PropfindRequest {
    pub method: String,
    pub scheme: String,
    pub authority: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

/// Simulated or live HTTP response returned by a [`WebdavTransport`].
#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: i32,
    pub headers: HashMap<String, String>,
    pub body: HttpRespStream,
}

impl HttpResponse {
    pub fn new(status: i32, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: HashMap::new(),
            body: HttpRespStream::from_bytes(body),
        }
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers
            .insert(name.into().to_ascii_lowercase(), value.into());
        self
    }

    /// Looks up a header case-insensitively (`vlc_http_msg_get_header`).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Extracts the Basic auth realm from `WWW-Authenticate` (`vlc_http_msg_get_basic_realm`).
    pub fn basic_realm(&self) -> Option<String> {
        let hdr = self.header("www-authenticate")?;
        let lower = hdr.to_ascii_lowercase();
        let basic_idx = lower.find("basic")?;
        let after_basic = &hdr[basic_idx + 5..];
        let after_lower = &lower[basic_idx + 5..];
        let realm_idx = after_lower.find("realm=")?;
        let val = after_basic[realm_idx + 6..].trim_start();
        if let Some(quoted) = val.strip_prefix('"') {
            let mut out = String::new();
            let mut escaped = false;
            for ch in quoted.chars() {
                if escaped {
                    out.push(ch);
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    return Some(out);
                } else {
                    out.push(ch);
                }
            }
            None
        } else {
            let end = val
                .find(|c: char| c == ',' || c.is_ascii_whitespace())
                .unwrap_or(val.len());
            Some(val[..end].to_string())
        }
    }
}

/// Credential holder mirroring `vlc_credential`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct WebdavCredential {
    pub username: Option<String>,
    pub password: Option<String>,
    pub realm: Option<String>,
    pub authtype: Option<String>,
}

/// Transport abstraction allowing `Open`/`DoPropfind` to run cleanly without network FFI.
pub trait WebdavTransport {
    fn user_agent(&self) -> Option<&str> {
        None
    }

    fn lookup_credential(&mut self, _realm: Option<&str>) -> Option<(String, String)> {
        None
    }

    fn store_credential(&mut self, _cred: &WebdavCredential) {}

    fn send_propfind(
        &mut self,
        secure: bool,
        host: &str,
        port: u16,
        request: &PropfindRequest,
    ) -> VlcResult<HttpResponse>;
}

/// Result of opening a WebDAV URL (`Open`).
#[derive(Debug, Clone, PartialEq)]
pub enum WebdavOpenOutcome {
    /// Target is a WebDAV collection (`207` + `<D:collection/>`); entries are ready for `dir_read`.
    Directory(WebdavAccess),
    /// Access redirected (`VLC_ACCESS_REDIRECT`) to a concrete HTTP(S) or target URL.
    Redirect(String),
}

/// Stateful WebDAV directory access session (`access_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct WebdavAccess {
    pub access_url: String,
    pub url: WebdavUrl,
    pub secure: bool,
    pub port: u16,
    pub host: String,
    pub authority: String,
    pub path: String,
    pub entries: Vec<DavEntry>,
}

impl WebdavAccess {
    /// Initializes `WebdavAccess` from a `dav://`, `davs://`, `webdav://`, or `webdavs://` URL.
    pub fn from_url(access_url: &str) -> VlcResult<Self> {
        let mut url = WebdavUrl::parse(access_url)?;
        let proto = url
            .protocol
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("missing protocol".into()))?;

        let secure = if proto.eq_ignore_ascii_case("dav") || proto.eq_ignore_ascii_case("webdav") {
            false
        } else if proto.eq_ignore_ascii_case("davs") || proto.eq_ignore_ascii_case("webdavs") {
            true
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported WebDAV scheme: {proto}"
            )));
        };

        let host = url
            .host
            .clone()
            .filter(|h| !h.is_empty())
            .ok_or_else(|| VlcError::InvalidArg("missing host".into()))?;
        let port = url.port;
        let authority = format_authority(&host, port);

        let raw_path = url.path.as_deref().unwrap_or("/");
        let path = match url.option.as_deref() {
            Some(opt) => format!("{raw_path}?{opt}"),
            None => raw_path.to_string(),
        };

        url.protocol = Some(if secure { "https" } else { "http" }.to_string());

        Ok(Self {
            access_url: access_url.to_string(),
            url,
            secure,
            port,
            host,
            authority,
            path,
            entries: Vec::new(),
        })
    }

    /// Resolves an entry `href` against this WebDAV session URL (`BuildChildUrl`).
    pub fn build_child_url(&self, href: &str) -> Option<String> {
        let base = WebdavUrl {
            protocol: Some(if self.secure { "webdavs" } else { "webdav" }.to_string()),
            username: None,
            password: None,
            host: Some(self.host.clone()),
            port: self.port,
            path: Some(self.path.clone()),
            option: None,
            fragment: None,
        };
        let base_uri = base.compose()?;
        uri_resolve(&base_uri, href)
    }

    /// Checks whether `href` refers to the requested collection/resource itself (`IsSelfHref`).
    pub fn is_self_href(&self, href: &str, is_collection: bool) -> bool {
        let Ok(parsed) = WebdavUrl::parse(href) else {
            return false;
        };
        let Some(href_path) = parsed.path else {
            return false;
        };

        let self_path_no_query = self.path.split('?').next().unwrap_or(&self.path);

        if is_collection {
            let norm_href = if href_path.len() > 1 {
                href_path.strip_suffix('/').unwrap_or(&href_path)
            } else {
                href_path.as_str()
            };
            let norm_self = if self_path_no_query.len() > 1 {
                self_path_no_query
                    .strip_suffix('/')
                    .unwrap_or(self_path_no_query)
            } else {
                self_path_no_query
            };
            norm_href == norm_self
        } else {
            href_path == self_path_no_query
        }
    }

    /// Builds a `PROPFIND` request (`DoPropfind`).
    pub fn build_propfind_request(
        &self,
        user_agent: Option<&str>,
        user: Option<&str>,
        pass: Option<&str>,
    ) -> PropfindRequest {
        let mut headers = vec![
            ("Depth".to_string(), "1".to_string()),
            ("Content-Length".to_string(), "0".to_string()),
            (
                "Accept".to_string(),
                "application/xml, text/xml".to_string(),
            ),
        ];
        if let Some(ua) = user_agent {
            headers.push(("User-Agent".to_string(), ua.to_string()));
        }
        if let (Some(u), Some(p)) = (user, pass) {
            let token = base64_encode(format!("{u}:{p}").as_bytes());
            headers.push(("Authorization".to_string(), format!("Basic {token}")));
        }

        PropfindRequest {
            method: "PROPFIND".to_string(),
            scheme: if self.secure { "https" } else { "http" }.to_string(),
            authority: self.authority.clone(),
            path: self.path.clone(),
            headers,
        }
    }

    /// Parses a WebDAV `PROPFIND` multistatus XML response (`ParseMultistatus`).
    ///
    /// Populates `self.entries` and returns whether the target resource itself
    /// is a collection (`self_is_collection_out`).
    pub fn parse_multistatus(&mut self, xml: &[u8]) -> VlcResult<bool> {
        let xml_str = std::str::from_utf8(xml)
            .map_err(|e| VlcError::Generic(format!("invalid UTF-8 in multistatus XML: {e}")))?;

        let tokens = tokenize_xml(xml_str)?;

        #[derive(Copy, Clone, Eq, PartialEq)]
        enum Field {
            None,
            Href,
            Name,
            Size,
            Mtime,
        }

        let mut ns_stack: Vec<Vec<(Option<String>, String)>> = vec![Vec::new()];
        let mut cur = DavEntry::default();
        let mut has_cur_name = false;
        let mut has_cur_href = false;
        let mut in_response = false;
        let mut in_prop = false;
        let mut in_resourcetype = false;
        let mut field = Field::None;
        let mut self_is_collection = false;

        for tok in tokens {
            match tok {
                XmlToken::StartElem {
                    raw_name,
                    xmlns_decls,
                    is_empty,
                } => {
                    field = Field::None;
                    ns_stack.push(xmlns_decls);
                    let (prefix, local) = split_qname(&raw_name);
                    let resolved_ns = resolve_ns(&ns_stack, prefix);

                    if is_dav_namespace(resolved_ns.as_deref()) {
                        if !in_response {
                            if local == "response" {
                                in_response = true;
                                cur = DavEntry::default();
                                has_cur_href = false;
                                has_cur_name = false;
                            }
                        } else if !in_prop {
                            if local == "href" {
                                field = Field::Href;
                            } else if local == "prop" {
                                in_prop = !is_empty;
                            }
                        } else if in_resourcetype {
                            if local == "collection" {
                                cur.is_collection = true;
                            }
                        } else if local == "resourcetype" {
                            in_resourcetype = !is_empty;
                        } else if local == "getcontentlength" {
                            field = Field::Size;
                        } else if local == "getlastmodified" {
                            field = Field::Mtime;
                        } else if local == "displayname" {
                            field = Field::Name;
                        }
                    }

                    if is_empty {
                        if is_dav_namespace(resolved_ns.as_deref())
                            && in_response
                            && local == "response"
                        {
                            in_response = false;
                            in_prop = false;
                            in_resourcetype = false;
                            cur = DavEntry::default();
                            has_cur_href = false;
                            has_cur_name = false;
                        }
                        ns_stack.pop();
                    }
                }
                XmlToken::Text(text) => {
                    if !in_response || field == Field::None {
                        continue;
                    }
                    let value = dup_xml_text(&text);
                    match field {
                        Field::Href => {
                            if !has_cur_href {
                                cur.href = value;
                                has_cur_href = true;
                            }
                        }
                        Field::Name => {
                            if !has_cur_name {
                                cur.name = Some(value);
                                has_cur_name = true;
                            }
                        }
                        Field::Size => {
                            if let Some(v) = parse_leading_u64(&value) {
                                cur.size = Some(v);
                            }
                        }
                        Field::Mtime => {
                            if let Some(t) = parse_http_date(&value) {
                                cur.mtime = Some(t);
                            }
                        }
                        Field::None => {}
                    }
                    field = Field::None;
                }
                XmlToken::EndElem { raw_name } => {
                    field = Field::None;
                    let (prefix, local) = split_qname(&raw_name);
                    let resolved_ns = resolve_ns(&ns_stack, prefix);
                    if is_dav_namespace(resolved_ns.as_deref()) {
                        if local == "resourcetype" {
                            in_resourcetype = false;
                        } else if local == "prop" {
                            in_prop = false;
                            in_resourcetype = false;
                        } else if local == "response" {
                            if has_cur_href && self.is_self_href(&cur.href, cur.is_collection) {
                                self_is_collection = cur.is_collection;
                            } else if has_cur_href {
                                self.entries.push(std::mem::take(&mut cur));
                            }
                            cur = DavEntry::default();
                            has_cur_href = false;
                            has_cur_name = false;
                            in_response = false;
                            in_prop = false;
                            in_resourcetype = false;
                        }
                    }
                    if ns_stack.len() > 1 {
                        ns_stack.pop();
                    }
                }
            }
        }

        Ok(self_is_collection)
    }

    /// Emits directory items from the parsed `entries` (`DirRead` + `EmitEntry`).
    pub fn dir_read(&self) -> Vec<DavReaddirItem> {
        let mut items = Vec::with_capacity(self.entries.len());
        for entry in &self.entries {
            if let Some(item) = emit_entry(self, entry) {
                items.push(item);
            }
        }
        items
    }

    /// Executes the full WebDAV `Open()` flow against a [`WebdavTransport`].
    pub fn open(access_url: &str, transport: &mut impl WebdavTransport) -> VlcResult<WebdavOpenOutcome> {
        let mut sys = Self::from_url(access_url)?;

        let mut crd = WebdavCredential {
            username: sys.url.username.clone(),
            password: sys.url.password.clone(),
            realm: None,
            authtype: None,
        };
        if let Some((u, p)) = transport.lookup_credential(None) {
            crd.username = Some(u);
            crd.password = Some(p);
        }

        let mut resp: Option<HttpResponse> = None;
        let mut status = -1;

        for _attempt in 0..8 {
            let ua = transport.user_agent().map(str::to_string);
            let req = sys.build_propfind_request(
                ua.as_deref(),
                crd.username.as_deref(),
                crd.password.as_deref(),
            );
            let r = transport.send_propfind(sys.secure, &sys.host, sys.port, &req)?;
            status = r.status;
            resp = Some(r);

            if status != 401 {
                break;
            }

            let realm = resp.as_ref().and_then(|r| r.basic_realm());
            let Some(realm) = realm else {
                break;
            };
            crd.realm = Some(realm.clone());
            crd.authtype = Some("Basic".to_string());
            let Some((u, p)) = transport.lookup_credential(Some(&realm)) else {
                break;
            };
            crd.username = Some(u);
            crd.password = Some(p);
        }

        if status == 401 || status < 0 {
            return Err(VlcError::Generic(format!("PROPFIND failed (status {status})")));
        }

        transport.store_credential(&crd);

        let mut resp = resp.ok_or_else(|| VlcError::Generic("missing HTTP response".into()))?;

        // Follow Location on redirects (301, 302, 303, 307, 308).
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some(loc) = resp.header("Location") {
                if let Some(abs) = uri_resolve(&sys.access_url, loc) {
                    return Ok(WebdavOpenOutcome::Redirect(abs));
                }
            }
            return Err(VlcError::Generic("redirect without usable Location".into()));
        }

        if status != 207 {
            let abs = format!(
                "{}://{}{}",
                if sys.secure { "https" } else { "http" },
                sys.authority,
                sys.path
            );
            return Ok(WebdavOpenOutcome::Redirect(abs));
        }

        let body = resp.body.read_all()?;
        let self_is_collection = sys.parse_multistatus(&body)?;

        if !self_is_collection {
            let abs = format!(
                "{}://{}{}",
                if sys.secure { "https" } else { "http" },
                sys.authority,
                sys.path
            );
            return Ok(WebdavOpenOutcome::Redirect(abs));
        }

        Ok(WebdavOpenOutcome::Directory(sys))
    }
}

/// Derives a display name from the final path segment of `href` (`LeafName`).
pub fn leaf_name(href: &str) -> Option<String> {
    let before_query = href.split('?').next().unwrap_or(href);
    let trimmed = before_query.trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    let seg = match trimmed.rfind('/') {
        Some(idx) => &trimmed[idx + 1..],
        None => trimmed,
    };
    Some(percent_decode(seg))
}

/// Checks whether a resolved XML namespace matches `"DAV:"` (`IsDavNamespace`).
pub fn is_dav_namespace(ns: Option<&str>) -> bool {
    ns == Some(DAV_NAMESPACE)
}

/// Trims leading and trailing XML whitespace (`DupXmlText`).
pub fn dup_xml_text(s: &str) -> String {
    s.trim_matches(XML_WS).to_string()
}

/// Converts a [`DavEntry`] into a [`DavReaddirItem`] (`EmitEntry`).
pub fn emit_entry(sys: &WebdavAccess, entry: &DavEntry) -> Option<DavReaddirItem> {
    let url = sys.build_child_url(&entry.href)?;
    let name = match entry.name.as_deref() {
        Some(n) if !n.is_empty() => n.to_string(),
        _ => leaf_name(&entry.href)?,
    };

    let item_type = if entry.is_collection {
        DavItemType::Directory
    } else {
        DavItemType::File
    };

    let (size, mtime) = if !entry.is_collection {
        (entry.size, entry.mtime)
    } else {
        (None, None)
    };

    Some(DavReaddirItem {
        url,
        name,
        item_type,
        net: true,
        size,
        mtime,
    })
}

#[derive(Debug, Clone)]
enum XmlToken {
    StartElem {
        raw_name: String,
        xmlns_decls: Vec<(Option<String>, String)>,
        is_empty: bool,
    },
    EndElem {
        raw_name: String,
    },
    Text(String),
}

fn tokenize_xml(input: &str) -> VlcResult<Vec<XmlToken>> {
    let mut tokens = Vec::new();
    let mut rest = input;

    while !rest.is_empty() {
        if let Some(lt) = rest.find('<') {
            if lt > 0 {
                let text = unescape_xml(&rest[..lt]);
                tokens.push(XmlToken::Text(text));
            }
            rest = &rest[lt + 1..];

            if let Some(after_comment) = rest.strip_prefix("!--") {
                let end = after_comment
                    .find("-->")
                    .ok_or_else(|| VlcError::Generic("unterminated XML comment".into()))?;
                rest = &after_comment[end + 3..];
                continue;
            }
            if let Some(after_cdata) = rest.strip_prefix("![CDATA[") {
                let end = after_cdata
                    .find("]]>")
                    .ok_or_else(|| VlcError::Generic("unterminated XML CDATA".into()))?;
                tokens.push(XmlToken::Text(after_cdata[..end].to_string()));
                rest = &after_cdata[end + 3..];
                continue;
            }
            if rest.starts_with('?') {
                let end = rest
                    .find("?>")
                    .ok_or_else(|| VlcError::Generic("unterminated XML processing instruction".into()))?;
                rest = &rest[end + 2..];
                continue;
            }
            if rest.starts_with('!') {
                let end = rest
                    .find('>')
                    .ok_or_else(|| VlcError::Generic("unterminated XML declaration".into()))?;
                rest = &rest[end + 1..];
                continue;
            }

            let gt = find_tag_end(rest)
                .ok_or_else(|| VlcError::Generic("unterminated XML tag".into()))?;
            let tag_body = rest[..gt].trim();
            rest = &rest[gt + 1..];

            if let Some(end_name) = tag_body.strip_prefix('/') {
                tokens.push(XmlToken::EndElem {
                    raw_name: end_name.trim().to_string(),
                });
            } else {
                let is_empty = tag_body.ends_with('/');
                let inner = if is_empty {
                    tag_body[..tag_body.len() - 1].trim_end()
                } else {
                    tag_body
                };
                let (raw_name, xmlns_decls) = parse_start_tag(inner);
                tokens.push(XmlToken::StartElem {
                    raw_name,
                    xmlns_decls,
                    is_empty,
                });
            }
        } else {
            tokens.push(XmlToken::Text(unescape_xml(rest)));
            break;
        }
    }

    Ok(tokens)
}

fn find_tag_end(s: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, &b) in s.as_bytes().iter().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn parse_start_tag(tag: &str) -> (String, Vec<(Option<String>, String)>) {
    let mut iter = tag.splitn(2, |c: char| c.is_ascii_whitespace());
    let name = iter.next().unwrap_or("").to_string();
    let mut rest = iter.next().unwrap_or("").trim_start();
    let mut decls = Vec::new();

    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else {
            break;
        };
        let attr_name = rest[..eq].trim();
        rest = rest[eq + 1..].trim_start();
        let attr_val = if let Some(q) = rest.chars().next().filter(|&c| c == '"' || c == '\'') {
            let after_q = &rest[1..];
            if let Some(end_q) = after_q.find(q) {
                let v = &after_q[..end_q];
                rest = after_q[end_q + 1..].trim_start();
                v
            } else {
                break;
            }
        } else {
            let end = rest.find(|c: char| c.is_ascii_whitespace()).unwrap_or(rest.len());
            let v = &rest[..end];
            rest = rest[end..].trim_start();
            v
        };

        if attr_name == "xmlns" {
            decls.push((None, unescape_xml(attr_val)));
        } else if let Some(prefix) = attr_name.strip_prefix("xmlns:") {
            decls.push((Some(prefix.to_string()), unescape_xml(attr_val)));
        }
    }

    (name, decls)
}

fn split_qname(qname: &str) -> (Option<&str>, &str) {
    match qname.find(':') {
        Some(idx) => (Some(&qname[..idx]), &qname[idx + 1..]),
        None => (None, qname),
    }
}

fn resolve_ns(stack: &[Vec<(Option<String>, String)>], prefix: Option<&str>) -> Option<String> {
    for scope in stack.iter().rev() {
        for (decl_prefix, uri) in scope.iter().rev() {
            if decl_prefix.as_deref() == prefix {
                return Some(uri.clone());
            }
        }
    }
    None
}

fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let ent = &after[..semi];
            match ent {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    if let Ok(cp) = u32::from_str_radix(&ent[2..], 16) {
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        }
                    }
                }
                _ if ent.starts_with('#') => {
                    if let Ok(cp) = ent[1..].parse::<u32>() {
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        }
                    }
                }
                _ => {
                    out.push('&');
                    out.push_str(ent);
                    out.push(';');
                }
            }
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn parse_leading_u64(s: &str) -> Option<u64> {
    let trimmed = s.trim_start();
    let end = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    if end == 0 {
        return None;
    }
    trimmed[..end].parse::<u64>().ok()
}

/// Parses HTTP-date formats (RFC 1123, RFC 850, ANSI C asctime) into Unix seconds (`vlc_http_mktime`).
pub fn parse_http_date(input: &str) -> Option<i64> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    // RFC 1123 / RFC 850: "<weekday>, <date> <HH:MM:SS> GMT"
    if let Some(comma) = s.find(',') {
        let after = s[comma + 1..].trim();
        let parts: Vec<&str> = after.split_whitespace().collect();
        if parts.len() == 5 && parts[4].eq_ignore_ascii_case("GMT") {
            // RFC 1123: "02 Jan 2006 15:04:05 GMT"
            let day: u32 = parts[0].parse().ok()?;
            let month = parse_month(parts[1])?;
            let year: i64 = parts[2].parse().ok()?;
            let (h, m, sec) = parse_hms(parts[3])?;
            return utc_to_timestamp(year, month, day, h, m, sec);
        }
        if parts.len() == 3 && parts[2].eq_ignore_ascii_case("GMT") {
            // RFC 850: "02-Jan-06 15:04:05 GMT"
            let dparts: Vec<&str> = parts[0].split('-').collect();
            if dparts.len() != 3 {
                return None;
            }
            let day: u32 = dparts[0].parse().ok()?;
            let month = parse_month(dparts[1])?;
            let yy: i64 = dparts[2].parse().ok()?;
            let year = if yy < 70 { 2000 + yy } else { 1900 + yy };
            let (h, m, sec) = parse_hms(parts[1])?;
            return utc_to_timestamp(year, month, day, h, m, sec);
        }
        return None;
    }

    // ANSI C asctime: "Sun Nov  6 08:49:37 1994"
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() == 5 {
        let month = parse_month(parts[1])?;
        let day: u32 = parts[2].parse().ok()?;
        let (h, m, sec) = parse_hms(parts[3])?;
        let year: i64 = parts[4].parse().ok()?;
        return utc_to_timestamp(year, month, day, h, m, sec);
    }

    None
}

fn parse_month(m: &str) -> Option<u32> {
    match m.to_ascii_lowercase().as_str() {
        "jan" => Some(1),
        "feb" => Some(2),
        "mar" => Some(3),
        "apr" => Some(4),
        "may" => Some(5),
        "jun" => Some(6),
        "jul" => Some(7),
        "aug" => Some(8),
        "sep" => Some(9),
        "oct" => Some(10),
        "nov" => Some(11),
        "dec" => Some(12),
        _ => None,
    }
}

fn parse_hms(s: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: u32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let sec: u32 = parts[2].parse().ok()?;
    if h > 23 || m > 59 || sec > 60 {
        return None;
    }
    Some((h, m, sec))
}

fn utc_to_timestamp(year: i64, month: u32, day: u32, h: u32, m: u32, s: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Howard Hinnant's days-from-civil algorithm (Unix epoch 1970-01-01 = 0).
    let y = year - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = i64::from(month) + if month > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + i64::from(h) * 3_600 + i64::from(m) * 60 + i64::from(s))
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
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTransport {
        responses: Vec<HttpResponse>,
        requests: Vec<PropfindRequest>,
        stored_creds: Vec<WebdavCredential>,
        realm_cred: Option<(String, String)>,
    }

    impl MockTransport {
        fn new(responses: Vec<HttpResponse>) -> Self {
            Self {
                responses,
                requests: Vec::new(),
                stored_creds: Vec::new(),
                realm_cred: None,
            }
        }
    }

    impl WebdavTransport for MockTransport {
        fn user_agent(&self) -> Option<&str> {
            Some("VLC-Test/4.0")
        }

        fn lookup_credential(&mut self, realm: Option<&str>) -> Option<(String, String)> {
            if realm.is_some() {
                self.realm_cred.clone()
            } else {
                None
            }
        }

        fn store_credential(&mut self, cred: &WebdavCredential) {
            self.stored_creds.push(cred.clone());
        }

        fn send_propfind(
            &mut self,
            _secure: bool,
            _host: &str,
            _port: u16,
            request: &PropfindRequest,
        ) -> VlcResult<HttpResponse> {
            self.requests.push(request.clone());
            if self.responses.is_empty() {
                return Err(VlcError::Io("no mock response".into()));
            }
            Ok(self.responses.remove(0))
        }
    }

    #[test]
    fn url_helpers_and_leaf_name() {
        let sys = WebdavAccess::from_url("webdavs://[2001:db8::1]:8443/media/movies/?sort=asc")
            .expect("valid webdavs IPv6 URL");
        assert!(sys.secure);
        assert_eq!(sys.authority, "[2001:db8::1]:8443");
        assert_eq!(sys.path, "/media/movies/?sort=asc");
        assert!(sys.is_self_href("/media/movies/", true));
        assert!(sys.is_self_href("/media/movies", true));
        assert!(!sys.is_self_href("/media/movies/clip.mkv", false));
        assert_eq!(
            sys.build_child_url("/media/movies/clip%201.mkv").as_deref(),
            Some("webdavs://[2001:db8::1]:8443/media/movies/clip%201.mkv")
        );
        assert_eq!(
            leaf_name("/media/movies/My%20Video.mp4?download=1").as_deref(),
            Some("My Video.mp4")
        );
        assert_eq!(leaf_name("/").as_deref(), None);
        assert_eq!(WEBDAV_SHORTCUTS, ["dav", "davs", "webdav", "webdavs"]);
    }

    #[test]
    fn parse_multistatus_and_dir_read() {
        let xml = br#"<?xml version="1.0" encoding="utf-8"?>
<D:multistatus xmlns:D="DAV:">
  <D:response>
    <D:href>/library/</D:href>
    <D:propstat>
      <D:prop>
        <D:resourcetype><D:collection/></D:resourcetype>
      </D:prop>
    </D:propstat>
  </D:response>
  <D:response>
    <D:href>/library/trailers/</D:href>
    <D:propstat>
      <D:prop>
        <D:resourcetype><D:collection/></D:resourcetype>
        <D:getcontentlength>999</D:getcontentlength>
        <D:displayname> Trailers </D:displayname>
      </D:prop>
    </D:propstat>
  </D:response>
  <D:response>
    <D:href>/library/Big%20Buck%20Bunny.mkv</D:href>
    <D:propstat>
      <D:prop>
        <D:getcontentlength>12345678</D:getcontentlength>
        <D:getlastmodified>Wed, 21 Oct 2015 07:28:00 GMT</D:getlastmodified>
      </D:prop>
    </D:propstat>
  </D:response>
</D:multistatus>"#;

        let mut sys = WebdavAccess::from_url("dav://files.example.org/library/").unwrap();
        let is_col = sys.parse_multistatus(xml).unwrap();
        assert!(is_col);
        assert_eq!(sys.entries.len(), 2);

        let items = sys.dir_read();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].item_type, DavItemType::Directory);
        assert_eq!(items[0].name, "Trailers");
        assert_eq!(items[0].size, None);

        assert_eq!(items[1].item_type, DavItemType::File);
        assert_eq!(items[1].name, "Big Buck Bunny.mkv");
        assert_eq!(items[1].url, "webdav://files.example.org/library/Big%20Buck%20Bunny.mkv");
        assert_eq!(items[1].size, Some(12_345_678));
        assert_eq!(items[1].mtime, Some(1_445_412_480));
    }

    #[test]
    fn open_handles_401_retry_and_redirects() {
        let multistatus = br#"<multistatus xmlns="DAV:">
          <response>
            <href>/share/movie.mp4</href>
            <propstat><prop><getcontentlength>42</getcontentlength></prop></propstat>
          </response>
        </multistatus>"#;

        let unauthorized =
            HttpResponse::new(401, Vec::new()).with_header("WWW-Authenticate", r#"Basic realm="MediaVault""#);
        let ok_file = HttpResponse::new(207, multistatus.to_vec());

        let mut transport = MockTransport::new(vec![unauthorized, ok_file]);
        transport.realm_cred = Some(("alice".into(), "secret".into()));

        // Non-collection 207 response redirects to https:// for single-file playback.
        let outcome = WebdavAccess::open("davs://nas.local/share/movie.mp4", &mut transport).unwrap();
        assert_eq!(
            outcome,
            WebdavOpenOutcome::Redirect("https://nas.local/share/movie.mp4".into())
        );
        assert_eq!(transport.requests.len(), 2);
        assert!(
            transport.requests[1]
                .headers
                .iter()
                .any(|(k, v)| k == "Authorization" && v == "Basic YWxpY2U6c2VjcmV0")
        );
        assert_eq!(transport.stored_creds.len(), 1);

        // 302 redirect resolves Location against original access URL.
        let redir = HttpResponse::new(302, Vec::new()).with_header("Location", "/v2/media/");
        let mut t2 = MockTransport::new(vec![redir]);
        let outcome2 = WebdavAccess::open("webdav://nas.local/media/", &mut t2).unwrap();
        assert_eq!(
            outcome2,
            WebdavOpenOutcome::Redirect("webdav://nas.local/v2/media/".into())
        );
    }

    #[test]
    fn http_resp_stream_blocks_and_controls() {
        let mut stream = HttpRespStream::from_chunks(vec![b"hello ".to_vec(), b"dav".to_vec()]);
        assert_eq!(
            stream.control(HttpStreamControl::CanSeek).unwrap(),
            HttpStreamControlReply::Bool(false)
        );
        assert_eq!(
            stream.control(HttpStreamControl::GetPtsDelay).unwrap(),
            HttpStreamControlReply::PtsDelay(DEFAULT_PTS_DELAY)
        );
        assert_eq!(stream.read_block().unwrap().unwrap().data, b"hello ");
        assert_eq!(stream.read_block().unwrap().unwrap().data, b"dav");
        assert!(!stream.is_eof());
        assert_eq!(stream.read_block().unwrap(), None);
        assert!(stream.is_eof());
    }
}
