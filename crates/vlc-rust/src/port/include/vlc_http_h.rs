//! Pure-Rust port of `videolan/vlc` `include/vlc_http.h` (HTTP client authentication & cookies).
//!
//! Upstream file: `include/vlc_http.h` (with RFC 2617 HTTP Basic/Digest authentication and
//! RFC 6265 HTTP cookie jar semantics matching `src/network/http_auth.c` and
//! `src/misc/httpcookies.c`).
//!
//! Copyright (C) 2001-2014 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Global monotonic counter mixed into client nonce (`cnonce`) generation.
static CNONCE_COUNTER: AtomicU64 = AtomicU64::new(1);

// ============================================================================
// RFC 2617: Basic and Digest Access Authentication (`vlc_http_auth_t`)
// ============================================================================

/// HTTP client authentication state (`vlc_http_auth_t` in `include/vlc_http.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct vlc_http_auth_t {
    pub psz_realm: Option<String>,
    pub psz_domain: Option<String>,
    pub psz_nonce: Option<String>,
    pub psz_opaque: Option<String>,
    pub psz_stale: Option<String>,
    pub psz_algorithm: Option<String>,
    pub psz_qop: Option<String>,
    pub i_nonce: i32,
    pub psz_cnonce: Option<String>,
    /// Stored `H(A1)` hex digest when `algorithm = "MD5-sess"`.
    pub psz_HA1: Option<String>,
}

/// Idiomatic Rust type alias for [`vlc_http_auth_t`].
pub type VlcHttpAuth = vlc_http_auth_t;

impl vlc_http_auth_t {
    /// Creates a newly initialized authentication state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all authentication state fields (`vlc_http_auth_Init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Releases and clears all authentication state fields (`vlc_http_auth_Deinit`).
    pub fn deinit(&mut self) {
        self.init();
    }

    /// Parses a `WWW-Authenticate` response header (`Basic` or `Digest`).
    pub fn parse_www_authenticate_header(&mut self, header: &str) {
        vlc_http_auth_ParseWwwAuthenticateHeader(self, header);
    }

    /// Parses and validates an `Authentication-Info` response header.
    pub fn parse_authentication_info_header(
        &mut self,
        header: &str,
        method: &str,
        path: Option<&str>,
        username: &str,
        password: &str,
    ) -> VlcResult<()> {
        vlc_http_auth_ParseAuthenticationInfoHeader(self, header, method, path, username, password)
    }

    /// Formats an `Authorization` header value for the given request and credentials.
    pub fn format_authorization_header(
        &mut self,
        method: &str,
        path: Option<&str>,
        username: &str,
        password: &str,
    ) -> VlcResult<String> {
        vlc_http_auth_FormatAuthorizationHeader(self, method, path, username, password)
    }
}

/// Initializes a [`vlc_http_auth_t`] structure (`vlc_http_auth_Init`).
pub fn vlc_http_auth_Init(p_auth: &mut vlc_http_auth_t) {
    p_auth.init();
}

/// Deinitializes and clears a [`vlc_http_auth_t`] structure (`vlc_http_auth_Deinit`).
pub fn vlc_http_auth_Deinit(p_auth: &mut vlc_http_auth_t) {
    p_auth.deinit();
}

/// Parses an HTTP `WWW-Authenticate` header into `p_auth`
/// (`vlc_http_auth_ParseWwwAuthenticateHeader`).
pub fn vlc_http_auth_ParseWwwAuthenticateHeader(
    p_auth: &mut vlc_http_auth_t,
    psz_header: &str,
) {
    const BASIC_PREFIX: &str = "Basic ";
    const DIGEST_PREFIX: &str = "Digest ";

    if starts_with_ascii_ignore_case(psz_header, BASIC_PREFIX) {
        let rest = &psz_header[BASIC_PREFIX.len()..];
        p_auth.psz_realm = auth_get_param(rest, "realm");
    } else if starts_with_ascii_ignore_case(psz_header, DIGEST_PREFIX) {
        if p_auth.psz_nonce.is_some() {
            return;
        }

        let rest = &psz_header[DIGEST_PREFIX.len()..];
        p_auth.psz_realm = auth_get_param(rest, "realm");
        p_auth.psz_domain = auth_get_param(rest, "domain");
        p_auth.psz_nonce = auth_get_param(rest, "nonce");
        p_auth.psz_opaque = auth_get_param(rest, "opaque");
        p_auth.psz_stale = auth_get_param_no_quotes(rest, "stale");
        p_auth.psz_algorithm = auth_get_param_no_quotes(rest, "algorithm");
        p_auth.psz_qop = auth_get_param(rest, "qop").map(|qop| {
            if let Some(comma) = qop.find(',') {
                qop[..comma].to_owned()
            } else {
                qop
            }
        });
        p_auth.i_nonce = 0;
    }
}

/// Parses and verifies an HTTP `Authentication-Info` header
/// (`vlc_http_auth_ParseAuthenticationInfoHeader`).
pub fn vlc_http_auth_ParseAuthenticationInfoHeader(
    p_auth: &mut vlc_http_auth_t,
    psz_header: &str,
    psz_method: &str,
    psz_path: Option<&str>,
    psz_username: &str,
    psz_password: &str,
) -> VlcResult<()> {
    let nextnonce = auth_get_param(psz_header, "nextnonce");
    let _qop = auth_get_param_no_quotes(psz_header, "qop");
    let rspauth = auth_get_param(psz_header, "rspauth");
    let cnonce = auth_get_param(psz_header, "cnonce");
    let nc = auth_get_param_no_quotes(psz_header, "nc");

    if let Some(ref server_cnonce) = cnonce {
        let Some(ref local_cnonce) = p_auth.psz_cnonce else {
            return Err(VlcError::Generic(
                "HTTP Digest Access Authentication: missing local cnonce".to_owned(),
            ));
        };
        if server_cnonce != local_cnonce {
            return Err(VlcError::Generic(
                "HTTP Digest Access Authentication: server replied with a different client nonce value".to_owned(),
            ));
        }

        if let Some(ref nc_str) = nc {
            let parsed_nc = i32::from_str_radix(nc_str.trim(), 16).map_err(|_| {
                VlcError::InvalidArg("HTTP Digest Access Authentication: invalid nc value".to_owned())
            })?;
            if parsed_nc != p_auth.i_nonce {
                return Err(VlcError::Generic(
                    "HTTP Digest Access Authentication: server replied with a different nonce count value".to_owned(),
                ));
            }
        }

        let expected_digest = auth_digest(p_auth, psz_method, psz_path, psz_username, psz_password)?;
        match rspauth {
            Some(ref r) if r == &expected_digest => {}
            _ => {
                return Err(VlcError::Generic(format!(
                    "HTTP Digest Access Authentication: invalid response digest (expected {expected_digest})"
                )));
            }
        }
    }

    if let Some(nn) = nextnonce {
        p_auth.psz_nonce = Some(nn);
    }

    Ok(())
}

/// Formats an HTTP `Authorization` header value for Basic or Digest authentication
/// (`vlc_http_auth_FormatAuthorizationHeader`).
pub fn vlc_http_auth_FormatAuthorizationHeader(
    p_auth: &mut vlc_http_auth_t,
    psz_method: &str,
    psz_path: Option<&str>,
    psz_username: &str,
    psz_password: &str,
) -> VlcResult<String> {
    if p_auth.psz_nonce.is_some() {
        if let Some(ref alg) = p_auth.psz_algorithm
            && alg != "MD5"
            && alg != "MD5-sess"
        {
            return Err(VlcError::Unsupported(format!(
                "Digest Access Authentication: unknown algorithm '{alg}'"
            )));
        }

        if p_auth.psz_qop.is_some() || p_auth.psz_cnonce.is_none() {
            p_auth.psz_cnonce = Some(generate_cnonce());
        }

        p_auth.i_nonce = p_auth.i_nonce.wrapping_add(1);

        let response = auth_digest(p_auth, psz_method, psz_path, psz_username, psz_password)?;
        let realm = p_auth.psz_realm.as_deref().unwrap_or("");
        let nonce = p_auth.psz_nonce.as_deref().unwrap_or("");
        let uri = psz_path.unwrap_or("/");

        let mut out = format!(
            "Digest username=\"{psz_username}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", response=\"{response}\", "
        );
        if let Some(ref alg) = p_auth.psz_algorithm {
            out.push_str(&format!("algorithm=\"{alg}\", "));
        }
        if let Some(ref cnonce) = p_auth.psz_cnonce {
            out.push_str(&format!("cnonce=\"{cnonce}\", "));
        }
        if let Some(ref opaque) = p_auth.psz_opaque {
            out.push_str(&format!("opaque=\"{opaque}\", "));
        }
        if let Some(ref qop) = p_auth.psz_qop {
            out.push_str(&format!("qop=\"{qop}\", "));
        }
        let nc_key = if p_auth.i_nonce != 0 { "nc" } else { "uglyhack" };
        out.push_str(&format!("{nc_key}=\"{:08x}\"", p_auth.i_nonce as u32));
        Ok(out)
    } else {
        let raw = format!("{psz_username}:{psz_password}");
        let encoded = base64_encode(raw.as_bytes());
        Ok(format!("Basic {encoded}"))
    }
}

fn starts_with_ascii_ignore_case(haystack: &str, prefix: &str) -> bool {
    haystack.len() >= prefix.len()
        && haystack.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn auth_get_param(header: &str, param: &str) -> Option<String> {
    let needle = format!("{param}=\"");
    let idx = header.find(&needle)?;
    let rest = &header[idx + needle.len()..];
    match rest.find('"') {
        Some(end) => Some(rest[..end].to_owned()),
        None => Some(rest.to_owned()),
    }
}

fn auth_get_param_no_quotes(header: &str, param: &str) -> Option<String> {
    let needle = format!("{param}=");
    let idx = header.find(&needle)?;
    let rest = &header[idx + needle.len()..];
    match rest.find(',') {
        Some(end) => Some(rest[..end].to_owned()),
        None => Some(rest.to_owned()),
    }
}

fn generate_cnonce() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = CNONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();

    let mut entropy = [0u8; 28];
    entropy[0..16].copy_from_slice(&nanos.to_le_bytes());
    entropy[16..24].copy_from_slice(&seq.to_le_bytes());
    entropy[24..28].copy_from_slice(&pid.to_le_bytes());
    md5_hex(&entropy)
}

fn auth_digest(
    p_auth: &mut vlc_http_auth_t,
    psz_method: &str,
    psz_path: Option<&str>,
    psz_username: &str,
    psz_password: &str,
) -> VlcResult<String> {
    let Some(ref realm) = p_auth.psz_realm else {
        return Err(VlcError::InvalidArg(
            "Digest Authentication: mandatory 'realm' value not available".to_owned(),
        ));
    };

    let ha1 = if let Some(ref stored_ha1) = p_auth.psz_HA1 {
        stored_ha1.clone()
    } else {
        let mut md5 = Md5::new();
        md5.update(psz_username.as_bytes());
        md5.update(b":");
        md5.update(realm.as_bytes());
        md5.update(b":");
        md5.update(psz_password.as_bytes());
        let mut h_a1 = md5.finish_hex();

        if p_auth.psz_algorithm.as_deref() == Some("MD5-sess") {
            let nonce = p_auth.psz_nonce.as_deref().unwrap_or("");
            let cnonce = p_auth.psz_cnonce.as_deref().unwrap_or("");
            let mut sess = Md5::new();
            sess.update(h_a1.as_bytes());
            sess.update(b":");
            sess.update(nonce.as_bytes());
            sess.update(b":");
            sess.update(cnonce.as_bytes());
            h_a1 = sess.finish_hex();
            p_auth.psz_HA1 = Some(h_a1.clone());
        }
        h_a1
    };

    let mut md5_a2 = Md5::new();
    if !psz_method.is_empty() {
        md5_a2.update(psz_method.as_bytes());
    }
    md5_a2.update(b":");
    md5_a2.update(psz_path.unwrap_or("/").as_bytes());
    if p_auth.psz_qop.as_deref() == Some("auth-int") {
        let empty_entity_hash = md5_hex(b"");
        md5_a2.update(b":");
        md5_a2.update(empty_entity_hash.as_bytes());
    }
    let ha2 = md5_a2.finish_hex();

    let nonce = p_auth.psz_nonce.as_deref().unwrap_or("");
    let mut req = Md5::new();
    req.update(ha1.as_bytes());
    req.update(b":");
    req.update(nonce.as_bytes());
    req.update(b":");
    if let Some(ref qop) = p_auth.psz_qop
        && (qop == "auth" || qop == "auth-int")
    {
        let nc_hex = format!("{:08x}", p_auth.i_nonce as u32);
        let cnonce = p_auth.psz_cnonce.as_deref().unwrap_or("");
        req.update(nc_hex.as_bytes());
        req.update(b":");
        req.update(cnonce.as_bytes());
        req.update(b":");
        req.update(qop.as_bytes());
        req.update(b":");
    }
    req.update(ha2.as_bytes());

    Ok(req.finish_hex())
}

// ============================================================================
// RFC 6265: HTTP Cookies (`vlc_http_cookie_jar_t`)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
struct HttpCookie {
    name: String,
    value: Option<String>,
    domain: String,
    path: String,
    host_only: bool,
    secure: bool,
}

impl HttpCookie {
    fn parse(raw: &str, host: &str, path: &str) -> Option<Self> {
        let name_val_end = raw.find(';').unwrap_or(raw.len());
        let name_val = &raw[..name_val_end];

        let (name, value) = match name_val.find('=') {
            Some(eq) => (name_val[..eq].to_owned(), Some(name_val[eq + 1..].to_owned())),
            None => (name_val.to_owned(), None),
        };

        if name.is_empty() {
            return None;
        }

        let (domain, host_only) = match cookie_get_domain(raw) {
            Some(d) => (d, false),
            None => (host.to_owned(), true),
        };

        let cookie_path = cookie_get_attribute_value(raw, "path")
            .unwrap_or_else(|| cookie_default_path(path));
        let secure = cookie_has_attribute(raw, "secure");

        Some(Self {
            name,
            value,
            domain,
            path: cookie_path,
            host_only,
            secure,
        })
    }

    fn domain_matches(&self, host: &str) -> bool {
        if self.domain.eq_ignore_ascii_case(host) {
            return true;
        }
        if self.host_only {
            return false;
        }

        let host_bytes = host.as_bytes();
        let dom_bytes = self.domain.as_bytes();
        if host_bytes.len() <= dom_bytes.len() {
            return false;
        }

        let i = host_bytes.len() - dom_bytes.len();
        let is_suffix = host_bytes[i..].eq_ignore_ascii_case(dom_bytes);
        let has_dot_before_suffix = host_bytes[i - 1] == b'.';
        let host_is_ipv4 = host_bytes.iter().all(|b| b.is_ascii_digit() || *b == b'.');
        let host_is_ipv6 = host.contains(':');

        is_suffix && has_dot_before_suffix && !(host_is_ipv4 || host_is_ipv6)
    }

    fn path_matches(&self, uri_path: &str) -> bool {
        if self.path == uri_path {
            return true;
        }
        if self.path.is_empty() || uri_path.len() <= self.path.len() {
            return false;
        }
        uri_path.starts_with(&self.path)
            && (self.path.ends_with('/') || uri_path.as_bytes()[self.path.len()] == b'/')
    }

    fn should_be_sent(&self, secure: bool, host: &str, path: &str) -> bool {
        (secure || !self.secure) && self.domain_matches(host) && self.path_matches(path)
    }
}

fn cookie_get_attribute_value(cookie: &str, attr: &str) -> Option<String> {
    let mut rest = cookie;
    while let Some(semi) = rest.find(';') {
        rest = rest[semi + 1..].trim_start_matches(' ');
        if rest.len() > attr.len()
            && rest.as_bytes()[..attr.len()].eq_ignore_ascii_case(attr.as_bytes())
            && rest.as_bytes()[attr.len()] == b'='
        {
            let val_part = &rest[attr.len() + 1..];
            let val_len = val_part.find(';').unwrap_or(val_part.len());
            return Some(val_part[..val_len].to_owned());
        }
    }
    None
}

fn cookie_has_attribute(cookie: &str, attr: &str) -> bool {
    let mut rest = cookie;
    while let Some(semi) = rest.find(';') {
        rest = rest[semi + 1..].trim_start_matches(' ');
        if rest.len() >= attr.len()
            && rest.as_bytes()[..attr.len()].eq_ignore_ascii_case(attr.as_bytes())
        {
            let after = rest.as_bytes().get(attr.len()).copied();
            if matches!(after, None | Some(b'=') | Some(b';')) {
                return true;
            }
        }
    }
    false
}

fn cookie_get_domain(cookie: &str) -> Option<String> {
    let domain = cookie_get_attribute_value(cookie, "domain")?;
    Some(domain.trim_start_matches('.').to_owned())
}

fn cookie_default_path(request_path: &str) -> String {
    if !request_path.starts_with('/') {
        return "/".to_owned();
    }
    let without_query = match request_path.find('?') {
        Some(q) => &request_path[..q],
        None => request_path,
    };
    match without_query.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(last_slash) => without_query[..last_slash].to_owned(),
    }
}

/// Thread-safe RFC 6265 HTTP cookie jar (`vlc_http_cookie_jar_t` in `include/vlc_http.h`).
#[derive(Debug, Default)]
pub struct vlc_http_cookie_jar_t {
    cookies: Mutex<Vec<HttpCookie>>,
}

/// Idiomatic Rust type alias for [`vlc_http_cookie_jar_t`].
pub type VlcHttpCookieJar = vlc_http_cookie_jar_t;

impl vlc_http_cookie_jar_t {
    /// Creates an empty cookie jar (`vlc_http_cookies_new`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses a `Set-Cookie` header value and stores the cookie if valid for `(host, path)`.
    pub fn store(&self, cookie: &str, host: &str, path: &str) -> bool {
        vlc_http_cookies_store(self, cookie, host, path)
    }

    /// Returns a `NAME=VALUE; ...` string for all cookies matching `(secure, host, path)`.
    pub fn fetch(&self, secure: bool, host: &str, path: &str) -> Option<String> {
        vlc_http_cookies_fetch(self, secure, host, path)
    }

    /// Returns the number of cookies currently stored in the jar.
    pub fn len(&self) -> usize {
        self.cookies.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Returns `true` if no cookies are currently stored in the jar.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Removes all stored cookies from the jar.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.cookies.lock() {
            guard.clear();
        }
    }
}

/// Creates a new HTTP cookie jar (`vlc_http_cookies_new`).
pub fn vlc_http_cookies_new() -> vlc_http_cookie_jar_t {
    vlc_http_cookie_jar_t::new()
}

/// Destroys an HTTP cookie jar (`vlc_http_cookies_destroy`).
pub fn vlc_http_cookies_destroy(_p_jar: vlc_http_cookie_jar_t) {}

/// Parses an incoming `Set-Cookie` header value and appends it to `jar` if valid
/// (`vlc_http_cookies_store`).
pub fn vlc_http_cookies_store(
    jar: &vlc_http_cookie_jar_t,
    cookie: &str,
    host: &str,
    path: &str,
) -> bool {
    let Some(parsed) = HttpCookie::parse(cookie, host, path) else {
        return false;
    };

    if !parsed.domain.contains('.') || !parsed.domain_matches(host) {
        return false;
    }

    let Ok(mut guard) = jar.cookies.lock() else {
        return false;
    };

    if let Some(pos) = guard.iter().position(|existing| {
        existing.domain.eq_ignore_ascii_case(&parsed.domain)
            && existing.path == parsed.path
            && existing.name == parsed.name
    }) {
        guard.remove(pos);
    }

    guard.push(parsed);
    true
}

/// Returns semicolon-separated `NAME=VALUE` cookie pairs matching the target URL
/// (`vlc_http_cookies_fetch`), or `None` if no stored cookie matches.
pub fn vlc_http_cookies_fetch(
    jar: &vlc_http_cookie_jar_t,
    secure: bool,
    host: &str,
    path: &str,
) -> Option<String> {
    let guard = jar.cookies.lock().ok()?;
    let mut out = String::new();
    for cookie in guard.iter() {
        if cookie.should_be_sent(secure, host, path) {
            if !out.is_empty() {
                out.push_str("; ");
            }
            out.push_str(&cookie.name);
            out.push('=');
            if let Some(ref val) = cookie.value {
                out.push_str(val);
            }
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

// ============================================================================
// Self-contained pure-Rust Base64 & MD5 helpers (zero external dependencies)
// ============================================================================

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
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

fn md5_hex(data: &[u8]) -> String {
    let mut h = Md5::new();
    h.update(data);
    h.finish_hex()
}

struct Md5 {
    state: [u32; 4],
    count_bits: u64,
    buffer: [u8; 64],
    buf_len: usize,
}

impl Md5 {
    fn new() -> Self {
        Self {
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
            count_bits: 0,
            buffer: [0u8; 64],
            buf_len: 0,
        }
    }

    fn update(&mut self, input: &[u8]) {
        self.count_bits = self.count_bits.wrapping_add((input.len() as u64).wrapping_mul(8));
        let mut offset = 0;

        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if input.len() >= need {
                self.buffer[self.buf_len..].copy_from_slice(&input[..need]);
                let block = self.buffer;
                self.compress(&block);
                self.buf_len = 0;
                offset = need;
            } else {
                self.buffer[self.buf_len..self.buf_len + input.len()].copy_from_slice(input);
                self.buf_len += input.len();
                return;
            }
        }

        while offset + 64 <= input.len() {
            let mut block = [0u8; 64];
            block.copy_from_slice(&input[offset..offset + 64]);
            self.compress(&block);
            offset += 64;
        }

        let rem = input.len() - offset;
        if rem > 0 {
            self.buffer[..rem].copy_from_slice(&input[offset..]);
            self.buf_len = rem;
        }
    }

    fn finish(mut self) -> [u8; 16] {
        let bit_len = self.count_bits;
        self.update(&[0x80]);
        let pad_len = if self.buf_len <= 56 {
            56 - self.buf_len
        } else {
            120 - self.buf_len
        };
        let zeros = [0u8; 64];
        let mut left = pad_len;
        while left > 0 {
            let take = left.min(64);
            self.update(&zeros[..take]);
            left -= take;
        }
        self.update(&bit_len.to_le_bytes());

        let mut digest = [0u8; 16];
        for (i, word) in self.state.iter().enumerate() {
            digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        digest
    }

    fn finish_hex(self) -> String {
        let digest = self.finish();
        let mut out = String::with_capacity(32);
        for b in digest {
            out.push_str(&format!("{b:02x}"));
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        const S: [u32; 64] = [
            7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
            5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
            4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
            6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
        ];
        const K: [u32; 64] = [
            0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee,
            0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
            0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be,
            0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
            0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
            0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
            0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
            0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
            0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c,
            0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
            0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05,
            0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
            0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039,
            0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
            0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
            0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
        ];

        let mut m = [0u32; 16];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            m[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }

        let [mut a, mut b, mut c, mut d] = self.state;
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_auth_parse_and_format() {
        let mut auth = vlc_http_auth_t::new();
        vlc_http_auth_Init(&mut auth);
        vlc_http_auth_ParseWwwAuthenticateHeader(&mut auth, "Basic realm=\"MediaStrike\"");
        assert_eq!(auth.psz_realm.as_deref(), Some("MediaStrike"));

        let hdr = vlc_http_auth_FormatAuthorizationHeader(
            &mut auth,
            "GET",
            Some("/stream.mp4"),
            "Aladdin",
            "open sesame",
        )
        .expect("basic auth formatting should succeed");
        assert_eq!(hdr, "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");

        vlc_http_auth_Deinit(&mut auth);
        assert_eq!(auth.psz_realm, None);
    }

    #[test]
    fn digest_auth_rfc2617_and_auth_info() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");

        let mut auth = vlc_http_auth_t::new();
        vlc_http_auth_ParseWwwAuthenticateHeader(
            &mut auth,
            "Digest realm=\"testrealm@host.com\", qop=\"auth,auth-int\", nonce=\"dcd98b7102dd2f0e8b11d0f600bfb0c093\", opaque=\"5ccc069c403ebaf9f0171e9517f40e41\"",
        );
        assert_eq!(auth.psz_realm.as_deref(), Some("testrealm@host.com"));
        assert_eq!(auth.psz_qop.as_deref(), Some("auth"));
        assert_eq!(auth.i_nonce, 0);

        let hdr = vlc_http_auth_FormatAuthorizationHeader(
            &mut auth,
            "GET",
            Some("/dir/index.html"),
            "Mufasa",
            "Circle Of Life",
        )
        .expect("digest auth formatting should succeed");
        assert!(hdr.starts_with("Digest username=\"Mufasa\", realm=\"testrealm@host.com\""));
        assert!(hdr.contains("nc=\"00000001\""));
        assert_eq!(auth.i_nonce, 1);

        let cnonce = auth.psz_cnonce.clone().expect("cnonce generated");
        let expected_rspauth =
            auth_digest(&mut auth, "GET", Some("/dir/index.html"), "Mufasa", "Circle Of Life")
                .unwrap();
        let info_hdr = format!(
            "nextnonce=\"next123\", qop=auth, rspauth=\"{expected_rspauth}\", cnonce=\"{cnonce}\", nc=00000001"
        );
        vlc_http_auth_ParseAuthenticationInfoHeader(
            &mut auth,
            &info_hdr,
            "GET",
            Some("/dir/index.html"),
            "Mufasa",
            "Circle Of Life",
        )
        .expect("valid Authentication-Info should succeed");
        assert_eq!(auth.psz_nonce.as_deref(), Some("next123"));
    }

    #[test]
    fn cookie_jar_store_match_and_replace() {
        let jar = vlc_http_cookies_new();
        assert!(vlc_http_cookies_store(
            &jar,
            "session=abc; Domain=.example.com; Path=/media; Secure",
            "cdn.example.com",
            "/media/play"
        ));
        assert!(!vlc_http_cookies_store(&jar, "bad=1; Domain=com", "cdn.example.com", "/"));

        // Over HTTPS on matching subdomain & path -> sent
        assert_eq!(
            vlc_http_cookies_fetch(&jar, true, "api.example.com", "/media/video.m3u8").as_deref(),
            Some("session=abc")
        );
        // Over plain HTTP with Secure flag -> omitted
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "api.example.com", "/media/video.m3u8"),
            None
        );
        // Replace existing cookie value
        assert!(vlc_http_cookies_store(
            &jar,
            "session=xyz; Domain=example.com; Path=/media",
            "api.example.com",
            "/media/index"
        ));
        assert_eq!(jar.len(), 1);
        assert_eq!(
            vlc_http_cookies_fetch(&jar, false, "api.example.com", "/media").as_deref(),
            Some("session=xyz")
        );

        vlc_http_cookies_destroy(jar);
    }
}
