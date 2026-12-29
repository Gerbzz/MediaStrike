//! Pure-Rust port of `videolan/vlc` `include/vlc_url.h` (and its implementation
//! contracts in `src/text/url.c`).
//!
//! Provenance: `videolan/vlc` `include/vlc_url.h` (~210 LOC)
//! License: LGPL-2.1-or-later / GPL-2.0-or-later (upstream VideoLAN VLC).
//!
//! Provides RFC 3986 / RFC 3987 URI/IRI parsing, composition, relative reference
//! resolution, percent-encoding/decoding, URI fixup, IDNA/Punycode host
//! normalization, and local filesystem path <-> URI conversion without raw
//! pointers or `unsafe`.

use std::env;
use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";
const URI_PATH_EXTRAS: &str = "/@:[]";
const URI_FIXUP_PATH_EXTRAS: &str = "/@:";
const URI_HOST_EXTRAS: &str = ":";
const URI_QUERY_EXTRAS: &str = ":@/?";
const URI_FRAGMENT_EXTRAS: &str = "/?";

/// Decomposed/parsed URI components (`struct vlc_url_t`).
///
/// Mirrors `vlc_url_t` from `include/vlc_url.h` using owned safe Rust strings
/// instead of raw C buffer pointers (`psz_buffer`, `psz_pathbuffer`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    /// URI scheme (`psz_protocol`), e.g. `"http"`, `"file"`, `"rtsp"`.
    pub protocol: Option<String>,
    /// Decoded user name (`psz_username`, deprecated in RFC 3986).
    pub username: Option<String>,
    /// Decoded password (`psz_password`, deprecated in RFC 3986).
    pub password: Option<String>,
    /// ASCII/IDNA-normalized host name or bracket-stripped IPv6 literal (`psz_host`).
    pub host: Option<String>,
    /// Numeric port (`i_port`), or `0` if unspecified.
    pub port: u32,
    /// Path component (`psz_path`), including leading `'/'` when present.
    pub path: Option<String>,
    /// Query component excluding leading `'?'` (`psz_option`).
    pub option: Option<String>,
    /// Fragment component excluding leading `'#'` (`psz_fragment`).
    pub fragment: Option<String>,
}

/// C-name compatibility alias for `vlc_url_t`.
#[allow(non_camel_case_types)]
pub type vlc_url_t = VlcUrl;

impl VlcUrl {
    /// Parses a URI or UTF-8 IRI into a new [`VlcUrl`], returning an error if
    /// the input is syntactically invalid.
    pub fn parse(input: &str) -> VlcResult<Self> {
        let mut url = Self::default();
        vlc_UrlParse(&mut url, input)?;
        Ok(url)
    }

    /// Parses a URI or UTF-8 IRI and fixes up invalid characters in the path
    /// component (`vlc_UrlParseFixup`).
    pub fn parse_fixup(input: &str) -> VlcResult<Self> {
        let mut url = Self::default();
        vlc_UrlParseFixup(&mut url, input)?;
        Ok(url)
    }

    /// Composes this decomposed URL back into a URI string (`vlc_uri_compose`).
    pub fn compose(&self) -> String {
        vlc_uri_compose(self)
    }

    /// Resets all fields, releasing associated buffers (`vlc_UrlClean`).
    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

#[inline]
const fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

#[inline]
fn is_uri_safe(b: u8) -> bool {
    // RFC 3986 §2.3 unreserved characters
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

#[inline]
fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

#[inline]
const fn is_uri_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

#[inline]
const fn hex_to_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn encode_uri_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for &b in bytes {
        if is_uri_safe(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(b >> 4) as usize] as char);
            out.push(URI_HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

fn decode_uri_bytes(bytes: &[u8]) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(
                    "truncated percent-encoding in URI component".into(),
                ));
            }
            let hi = hex_to_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in URI percent-encoding".into())
            })?;
            let lo = hex_to_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in URI percent-encoding".into())
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Ok(out)
}

/// Decodes a URI component in place (`vlc_uri_decode`).
///
/// Decodes one UTF-8 URI component (e.g., host name, one directory, or file
/// name) rather than an entire URI. Returns `InvalidArg` if percent-encoding
/// is malformed or produces invalid UTF-8.
pub fn vlc_uri_decode(s: &mut String) -> VlcResult<()> {
    let decoded = vlc_uri_decode_duplicate(s)?;
    *s = decoded;
    Ok(())
}

/// Decodes a URI component into a newly allocated `String` (`vlc_uri_decode_duplicate`).
pub fn vlc_uri_decode_duplicate(s: &str) -> VlcResult<String> {
    let decoded = decode_uri_bytes(s.as_bytes())?;
    String::from_utf8(decoded)
        .map_err(|_| VlcError::InvalidArg("decoded URI component is not valid UTF-8".into()))
}

/// Encodes a URI component (`vlc_uri_encode`).
///
/// Substitutes URI-unsafe, delimiter, and non-ASCII bytes with `%XX`
/// uppercase hexadecimal escapes per RFC 3986 §2. Spaces become `%20`.
pub fn vlc_uri_encode(s: &str) -> String {
    encode_uri_bytes(s.as_bytes())
}

/// Converts a local UTF-8 file path to a URL (`vlc_path2uri`).
///
/// When `scheme` is `None`, defaults to `"file"` (or `"fd"` for `"-"` -> `"fd://0"`).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".into()));
    }
    if scheme.is_none() && path == "-" {
        return Ok("fd://0".to_string());
    }

    let scheme_name = scheme.unwrap_or("file");
    let bytes = path.as_bytes();

    if cfg!(windows) {
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            if bytes.get(2).copied() != Some(b'\\') {
                return Err(VlcError::Unsupported(
                    "drive-letter relative paths are not supported".into(),
                ));
            }
            let prefix = format!("{scheme_name}:///{}:", bytes[0] as char);
            return Ok(append_encoded_path_segments(prefix, &path[2..], b'\\'));
        }

        if let Some(after_unc) = path.strip_prefix("\\\\") {
            let host_end = after_unc.find('\\').unwrap_or(after_unc.len());
            let host = &after_unc[..host_end];
            let prefix = format!("file://{host}");
            let remainder = &after_unc[host_end..];
            if remainder.is_empty() {
                return Ok(prefix);
            }
            return Ok(append_encoded_path_segments(prefix, remainder, b'\\'));
        }
    }

    let sep_char = MAIN_SEPARATOR;
    let sep_byte = sep_char as u8;

    if !path.starts_with(sep_char) {
        let cwd = env::current_dir().map_err(|e| VlcError::Io(e.to_string()))?;
        let cwd_str = cwd
            .to_str()
            .ok_or_else(|| VlcError::InvalidArg("current directory is not valid UTF-8".into()))?;
        let combined = format!("{cwd_str}{sep_char}{path}");
        return vlc_path2uri(&combined, scheme);
    }

    let prefix = format!("{scheme_name}://");
    Ok(append_encoded_path_segments(prefix, path, sep_byte))
}

fn append_encoded_path_segments(mut uri: String, mut remainder: &str, sep: u8) -> String {
    let sep_char = sep as char;
    loop {
        // Skip the leading separator character matching `++path` in url.c
        remainder = &remainder[1..];
        let seg_len = remainder.find(sep_char).unwrap_or(remainder.len());
        let segment = &remainder[..seg_len];
        uri.push('/');
        uri.push_str(&encode_uri_bytes(segment.as_bytes()));
        remainder = &remainder[seg_len..];
        if remainder.is_empty() {
            break;
        }
    }
    uri
}

/// Converts a URI (`file://` or `fd://`) to a local UTF-8 path (`vlc_uri2path`).
pub fn vlc_uri2path(url: &str) -> VlcResult<String> {
    let scheme_end = url
        .find("://")
        .ok_or_else(|| VlcError::InvalidArg("missing '://' in URI".into()))?;
    let first_slash = url[..scheme_end].find('/');
    let scheme = match first_slash {
        Some(idx) => &url[..idx],
        None => &url[..scheme_end],
    };

    let after_scheme = &url[scheme_end + 3..];
    let body_end = after_scheme.find(['?', '#']).unwrap_or(after_scheme.len());
    let encoded_body = &after_scheme[..body_end];
    let path = vlc_uri_decode_duplicate(encoded_body)?;

    if scheme.eq_ignore_ascii_case("file") {
        if cfg!(windows) {
            if path.starts_with(' ') {
                return Err(VlcError::InvalidArg(
                    "Windows file URI path cannot start with a space".into(),
                ));
            }
            let win_path = path.replace('/', "\\");
            if let Some(local) = win_path.strip_prefix('\\') {
                return Ok(local.to_string());
            }
            if win_path.len() >= 10 && win_path[..10].eq_ignore_ascii_case("localhost\\") {
                return Ok(win_path[10..].to_string());
            }
            if !win_path.is_empty() {
                return Ok(format!("\\\\{win_path}"));
            }
            return Err(VlcError::Unsupported("empty file URI host/path".into()));
        } else {
            if path.starts_with('/') {
                return Ok(path);
            }
            if path.len() >= 10 && path[..10].eq_ignore_ascii_case("localhost/") {
                return Ok(path[9..].to_string());
            }
            return Err(VlcError::Unsupported(
                "non-local file URI cannot be mapped to a POSIX path".into(),
            ));
        }
    }

    if scheme.eq_ignore_ascii_case("fd") {
        let fd = parse_c_fd(&path)?;
        if cfg!(windows) {
            if fd < 2 {
                return Ok("CON".to_string());
            }
            return Err(VlcError::Unsupported(
                "only fd 0 and 1 map to CON on Windows".into(),
            ));
        } else {
            return Ok(match fd {
                0 => "/dev/stdin".to_string(),
                1 => "/dev/stdout".to_string(),
                2 => "/dev/stderr".to_string(),
                n => format!("/dev/fd/{n}"),
            });
        }
    }

    Err(VlcError::Unsupported(format!(
        "unsupported URI scheme '{scheme}' for vlc_uri2path"
    )))
}

fn parse_c_fd(s: &str) -> VlcResult<i32> {
    if s.is_empty() {
        return Err(VlcError::InvalidArg("empty file descriptor".into()));
    }
    let val = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16)
    } else if s.starts_with('0') && s.len() > 1 {
        i64::from_str_radix(&s[1..], 8)
    } else {
        s.parse::<i64>()
    }
    .map_err(|_| VlcError::InvalidArg("invalid file descriptor number".into()))?;

    if val < 0 || val > i32::MAX as i64 {
        return Err(VlcError::InvalidArg("file descriptor out of range".into()));
    }
    Ok(val as i32)
}

/// RFC 3987 §3.1: converts non-ASCII UTF-8 bytes in an IRI to `%XX` escapes.
fn iri_to_uri(iri: &str) -> String {
    let mut out = String::with_capacity(iri.len());
    for &b in iri.as_bytes() {
        if b < 128 {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(b >> 4) as usize] as char);
            out.push(URI_HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

fn uri_component_validate(s: &str, extras: &str) -> bool {
    let bytes = s.as_bytes();
    let extra_bytes = extras.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if is_uri_safe(b) || is_uri_subdelim(b) || extra_bytes.contains(&b) {
            i += 1;
            continue;
        }
        if b == b'%' && i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2]) {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

fn uri_host_validate(s: &str) -> bool {
    uri_component_validate(s, URI_HOST_EXTRAS)
}

fn uri_path_validate(s: &str) -> bool {
    uri_component_validate(s, URI_PATH_EXTRAS)
}

/// Pure-Rust RFC 3492 Punycode conversion for IDNA domain labels.
fn idna_to_ascii(idn: &str) -> VlcResult<String> {
    if idn.is_empty() {
        return Ok(String::new());
    }
    if idn.is_ascii() {
        return Ok(idn.to_string());
    }

    let mut out = String::with_capacity(idn.len() + 16);
    for (idx, label) in idn.split('.').enumerate() {
        if idx > 0 {
            out.push('.');
        }
        if label.is_ascii() {
            out.push_str(label);
        } else {
            let encoded = punycode_encode_label(label)?;
            out.push_str("xn--");
            out.push_str(&encoded);
        }
    }
    Ok(out)
}

fn punycode_encode_label(label: &str) -> VlcResult<String> {
    const BASE: u32 = 36;
    const TMIN: u32 = 1;
    const TMAX: u32 = 26;
    const SKEW: u32 = 38;
    const DAMP: u32 = 700;
    const INITIAL_BIAS: u32 = 72;
    const INITIAL_N: u32 = 0x80;

    fn adapt(mut delta: u32, numpoints: u32, firsttime: bool) -> u32 {
        delta = if firsttime { delta / DAMP } else { delta >> 1 };
        delta += delta / numpoints;
        let mut k = 0;
        while delta > ((BASE - TMIN) * TMAX) / 2 {
            delta /= BASE - TMIN;
            k += BASE;
        }
        k + (((BASE - TMIN + 1) * delta) / (delta + SKEW))
    }

    fn encode_digit(d: u32) -> char {
        if d < 26 {
            (b'a' + d as u8) as char
        } else {
            (b'0' + (d - 26) as u8) as char
        }
    }

    let chars: Vec<char> = label
        .chars()
        .map(|c| {
            if c.is_ascii() {
                c.to_ascii_lowercase()
            } else {
                c
            }
        })
        .collect();

    let mut out = String::new();
    for &c in &chars {
        if (c as u32) < INITIAL_N {
            out.push(c);
        }
    }

    let basic_len = out.len() as u32;
    let mut handled = basic_len;
    if basic_len > 0 {
        out.push('-');
    }

    let mut n = INITIAL_N;
    let mut delta: u32 = 0;
    let mut bias = INITIAL_BIAS;
    let total = chars.len() as u32;

    while handled < total {
        let m = chars
            .iter()
            .map(|&c| c as u32)
            .filter(|&cp| cp >= n)
            .min()
            .ok_or_else(|| VlcError::InvalidArg("invalid IDN label".into()))?;

        let step = (m - n)
            .checked_mul(handled + 1)
            .ok_or_else(|| VlcError::InvalidArg("IDN label overflow".into()))?;
        delta = delta
            .checked_add(step)
            .ok_or_else(|| VlcError::InvalidArg("IDN label overflow".into()))?;
        n = m;

        for &c in &chars {
            let cp = c as u32;
            if cp < n {
                delta = delta
                    .checked_add(1)
                    .ok_or_else(|| VlcError::InvalidArg("IDN label overflow".into()))?;
            } else if cp == n {
                let mut q = delta;
                let mut k = BASE;
                loop {
                    let t = if k <= bias {
                        TMIN
                    } else if k >= bias + TMAX {
                        TMAX
                    } else {
                        k - bias
                    };
                    if q < t {
                        break;
                    }
                    out.push(encode_digit(t + ((q - t) % (BASE - t))));
                    q = (q - t) / (BASE - t);
                    k += BASE;
                }
                out.push(encode_digit(q));
                bias = adapt(delta, handled + 1, handled == basic_len);
                delta = 0;
                handled += 1;
            }
        }
        delta = delta
            .checked_add(1)
            .ok_or_else(|| VlcError::InvalidArg("IDN label overflow".into()))?;
        n += 1;
    }

    Ok(out)
}

fn url_parse_inner(url: &mut VlcUrl, input: &str) -> VlcResult<()> {
    *url = VlcUrl::default();

    let buf = iri_to_uri(input);
    let mut cur: &str = &buf;
    let mut status: VlcResult<()> = Ok(());

    // URI scheme
    let scheme_end = cur
        .bytes()
        .position(|b| !(is_uri_alnum(b) || matches!(b, b'+' | b'-' | b'.')))
        .unwrap_or(cur.len());
    if cur.as_bytes().get(scheme_end) == Some(&b':') {
        url.protocol = Some(cur[..scheme_end].to_string());
        cur = &cur[scheme_end + 1..];
    }

    // Fragment
    if let Some(hash_idx) = cur.find('#') {
        let frag = &cur[hash_idx + 1..];
        cur = &cur[..hash_idx];
        if uri_component_validate(frag, URI_FRAGMENT_EXTRAS) {
            url.fragment = Some(frag.to_string());
        }
    }

    // Query parameters
    if let Some(q_idx) = cur.find('?') {
        let opt = &cur[q_idx + 1..];
        cur = &cur[..q_idx];
        if !uri_component_validate(opt, URI_QUERY_EXTRAS) {
            return Err(VlcError::InvalidArg("invalid URI query component".into()));
        }
        url.option = Some(opt.to_string());
    }

    // Authority
    if let Some(after_slashes) = cur.strip_prefix("//") {
        let (mut authority, path_part) = match after_slashes.find('/') {
            Some(slash_idx) => (&after_slashes[..slash_idx], Some(&after_slashes[slash_idx..])),
            None => (after_slashes, None),
        };

        if let Some(p) = path_part {
            url.path = Some(p.to_string());
        }

        // User name & obsolete password
        if let Some(at_idx) = authority.rfind('@') {
            let userinfo = &authority[..at_idx];
            authority = &authority[at_idx + 1..];

            let (user_enc, pass_enc) = match userinfo.find(':') {
                Some(colon_idx) => (&userinfo[..colon_idx], Some(&userinfo[colon_idx + 1..])),
                None => (userinfo, None),
            };

            match vlc_uri_decode_duplicate(user_enc) {
                Ok(u) => url.username = Some(u),
                Err(e) => {
                    if status.is_ok() {
                        status = Err(e);
                    }
                }
            }
            if let Some(p_enc) = pass_enc {
                match vlc_uri_decode_duplicate(p_enc) {
                    Ok(p) => url.password = Some(p),
                    Err(e) => {
                        if status.is_ok() {
                            status = Err(e);
                        }
                    }
                }
            }
        }

        // Host name (IPv6 bracketed literal or DNS/IDN host)
        let mut port_str: Option<&str> = None;
        if let Some(after_open) = authority.strip_prefix('[') {
            if let Some(close_idx) = after_open.rfind(']') {
                let host_literal = &after_open[..close_idx];
                let trailing = &after_open[close_idx + 1..];
                if let Some(p) = trailing.strip_prefix(':') {
                    port_str = Some(p);
                }
                if uri_host_validate(host_literal) {
                    url.host = Some(host_literal.to_string());
                } else if status.is_ok() {
                    status = Err(VlcError::InvalidArg("invalid bracketed host literal".into()));
                }
            } else if status.is_ok() {
                status = Err(VlcError::InvalidArg("unclosed '[' in URI host".into()));
            }
        } else {
            let host_enc = match authority.find(':') {
                Some(colon_idx) => {
                    port_str = Some(&authority[colon_idx + 1..]);
                    &authority[..colon_idx]
                }
                None => authority,
            };

            match vlc_uri_decode_duplicate(host_enc).and_then(|h| idna_to_ascii(&h)) {
                Ok(ascii_host) if uri_host_validate(&ascii_host) => {
                    url.host = Some(ascii_host);
                }
                Ok(_) => {
                    if status.is_ok() {
                        status = Err(VlcError::InvalidArg("invalid characters in URI host".into()));
                    }
                }
                Err(e) => {
                    if status.is_ok() {
                        status = Err(e);
                    }
                }
            }
        }

        // Port number
        if let Some(p) = port_str {
            if !p.is_empty() {
                if !p.bytes().all(|b| b.is_ascii_digit()) {
                    if status.is_ok() {
                        status = Err(VlcError::InvalidArg("invalid URI port number".into()));
                    }
                } else if let Ok(port_val) = p.parse::<u32>() {
                    url.port = port_val;
                } else if status.is_ok() {
                    status = Err(VlcError::InvalidArg("URI port number out of range".into()));
                }
            }
        }
    } else {
        url.path = Some(cur.to_string());
    }

    status
}

/// Parses a URI or UTF-8 IRI (`vlc_UrlParse`).
///
/// Always initializes `url`, even if parsing fails.
#[allow(non_snake_case)]
pub fn vlc_UrlParse(url: &mut VlcUrl, input: &str) -> VlcResult<()> {
    let mut res = url_parse_inner(url, input);
    if let Some(ref path) = url.path {
        if !uri_path_validate(path) {
            url.path = None;
            res = Err(VlcError::InvalidArg("invalid characters in URI path".into()));
        }
    }
    res
}

/// Parses a URI or IRI and fixes up invalid characters in the path (`vlc_UrlParseFixup`).
#[allow(non_snake_case)]
pub fn vlc_UrlParseFixup(url: &mut VlcUrl, input: &str) -> VlcResult<()> {
    let res = url_parse_inner(url, input);
    if let Some(ref path) = url.path {
        if !uri_component_validate(path, URI_FIXUP_PATH_EXTRAS) {
            url.path = Some(uri_fixup_inner(path, URI_FIXUP_PATH_EXTRAS));
        }
    }
    res
}

/// Releases resources associated with a parsed [`VlcUrl`] (`vlc_UrlClean`).
#[allow(non_snake_case)]
pub fn vlc_UrlClean(url: &mut VlcUrl) {
    url.clean();
}

/// Composes a URI string from a decomposed [`VlcUrl`] (`vlc_uri_compose`).
pub fn vlc_uri_compose(uri: &VlcUrl) -> String {
    let mut out = String::new();

    if let Some(ref proto) = uri.protocol {
        out.push_str(proto);
        out.push(':');
    }

    if let Some(ref host) = uri.host {
        out.push_str("//");

        if let Some(ref user) = uri.username {
            out.push_str(&vlc_uri_encode(user));
            if let Some(ref pass) = uri.password {
                out.push(':');
                out.push_str(&vlc_uri_encode(pass));
            }
            out.push('@');
        }

        if host.contains(':') {
            out.push('[');
            out.push_str(host);
            out.push(']');
        } else {
            out.push_str(host);
        }

        if uri.port != 0 {
            out.push(':');
            out.push_str(&uri.port.to_string());
        }
    }

    if let Some(ref path) = uri.path {
        out.push_str(path);
    }
    if let Some(ref opt) = uri.option {
        out.push('?');
        out.push_str(opt);
    }
    if let Some(ref frag) = uri.fragment {
        out.push('#');
        out.push_str(frag);
    }

    out
}

/// RFC 3986 §5.2.3 merge paths.
fn uri_merge_paths(base: Option<&str>, reference: &str) -> String {
    match base {
        None => format!("/{reference}"),
        Some(b) => match b.rfind('/') {
            Some(pos) => format!("{}{reference}", &b[..=pos]),
            None => reference.to_string(),
        },
    }
}

/// RFC 3986 §5.2.4 remove dot segments.
fn uri_remove_dot_segments(input_str: &str) -> String {
    let mut buf = input_str.as_bytes().to_vec();
    let mut start = 0usize;
    let mut output: Vec<u8> = Vec::with_capacity(buf.len());

    while start < buf.len() {
        let rem = &buf[start..];
        if rem.starts_with(b"../") {
            start += 3;
            continue;
        }
        if rem.starts_with(b"./") {
            start += 2;
            continue;
        }
        if rem.starts_with(b"/./") {
            start += 2;
            continue;
        }
        if rem == b"/." {
            buf.pop();
            continue;
        }
        if rem.starts_with(b"/../") {
            start += 3;
            pop_last_segment(&mut output);
            continue;
        }
        if rem == b"/.." {
            buf.truncate(start + 1);
            pop_last_segment(&mut output);
            continue;
        }
        if rem == b"." {
            start += 1;
            continue;
        }
        if rem == b".." {
            start += 2;
            continue;
        }

        if rem[0] == b'/' {
            output.push(b'/');
            start += 1;
        }
        let seg_len = buf[start..]
            .iter()
            .position(|&b| b == b'/')
            .unwrap_or(buf.len() - start);
        output.extend_from_slice(&buf[start..start + seg_len]);
        start += seg_len;
    }

    String::from_utf8(output).unwrap_or_else(|_| input_str.to_string())
}

fn pop_last_segment(output: &mut Vec<u8>) {
    if let Some(pos) = output.iter().rposition(|&b| b == b'/') {
        output.truncate(pos);
    } else {
        output.clear();
    }
}

/// Resolves a URI reference relative to a base URI (`vlc_uri_resolve`, RFC 3986 §5.2).
pub fn vlc_uri_resolve(base: &str, reference: &str) -> VlcResult<String> {
    let rel_uri = VlcUrl::parse(reference)?;
    if rel_uri.protocol.is_some() {
        return Ok(reference.to_string());
    }

    let mut base_uri = VlcUrl::default();
    let _ = vlc_UrlParse(&mut base_uri, base);

    let mut tgt = VlcUrl {
        protocol: base_uri.protocol.take(),
        fragment: rel_uri.fragment,
        ..VlcUrl::default()
    };

    if rel_uri.host.is_some() {
        tgt.username = rel_uri.username;
        tgt.password = rel_uri.password;
        tgt.host = rel_uri.host;
        tgt.port = rel_uri.port;
        tgt.path = rel_uri.path;
        tgt.option = rel_uri.option;
    } else {
        tgt.username = base_uri.username;
        tgt.password = base_uri.password;
        tgt.host = base_uri.host;
        tgt.port = base_uri.port;

        match rel_uri.path {
            None => {
                tgt.path = base_uri.path;
                tgt.option = rel_uri.option.or(base_uri.option);
            }
            Some(ref rp) if rp.is_empty() => {
                tgt.path = base_uri.path;
                tgt.option = rel_uri.option.or(base_uri.option);
            }
            Some(rp) if rp.starts_with('/') => {
                tgt.path = Some(rp);
                tgt.option = rel_uri.option;
            }
            Some(rp) => {
                tgt.path = Some(uri_merge_paths(base_uri.path.as_deref(), &rp));
                tgt.option = rel_uri.option;
            }
        }
    }

    if let Some(ref p) = tgt.path {
        tgt.path = Some(uri_remove_dot_segments(p));
    }

    Ok(vlc_uri_compose(&tgt))
}

fn has_unencoded_percent(s: &str) -> bool {
    let bytes = s.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'%'
            && !(i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2]))
        {
            return true;
        }
    }
    false
}

fn uri_putc(out: &mut String, b: u8, extras: &str) {
    if is_uri_safe(b) || is_uri_subdelim(b) || extras.as_bytes().contains(&b) {
        out.push(b as char);
    } else {
        out.push('%');
        out.push(URI_HEX[(b >> 4) as usize] as char);
        out.push(URI_HEX[(b & 0x0f) as usize] as char);
    }
}

fn uri_fixup_inner(s: &str, extras: &str) -> String {
    let encode_percent = has_unencoded_percent(s);
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if is_uri_safe(b)
            || is_uri_subdelim(b)
            || extras.as_bytes().contains(&b)
            || (b == b'%' && !encode_percent)
        {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(b >> 4) as usize] as char);
            out.push(URI_HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

/// Attempts to convert a string into a syntactically valid URI (`vlc_uri_fixup`).
pub fn vlc_uri_fixup(s: &str) -> String {
    let encode_percent = usize::from(has_unencoded_percent(s));
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut pos = 0usize;

    let mut absolute = false;
    let mut encode_brackets = true;

    while pos < bytes.len() && (is_uri_alnum(bytes[pos]) || matches!(bytes[pos], b'+' | b'-' | b'.'))
    {
        out.push(bytes[pos] as char);
        pos += 1;
    }

    if pos > 0 && pos < bytes.len() && bytes[pos] == b':' {
        out.push(':');
        pos += 1;
        absolute = true;
        encode_brackets = false;
    }

    if (absolute || pos == 0) && bytes[pos..].starts_with(b"//") {
        out.push_str("//");
        pos += 2;
        encode_brackets = true;

        let auth_extras = &"%:[]@"[encode_percent..];
        while pos < bytes.len() && !matches!(bytes[pos], b'/' | b'?' | b'#') {
            uri_putc(&mut out, bytes[pos], auth_extras);
            pos += 1;
        }
    }

    let path_extras = if encode_brackets {
        &"%/?#@"[encode_percent..]
    } else {
        &"%:/?#[]@"[encode_percent..]
    };

    while pos < bytes.len() {
        uri_putc(&mut out, bytes[pos], path_extras);
        pos += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_and_decode_roundtrip() {
        let raw = "hello world/éàü?a=1&b=2%";
        let encoded = vlc_uri_encode(raw);
        assert_eq!(encoded, "hello%20world%2F%C3%A9%C3%A0%C3%BC%3Fa%3D1%26b%3D2%25");

        let mut in_place = encoded.clone();
        vlc_uri_decode(&mut in_place).unwrap();
        assert_eq!(in_place, raw);
        assert_eq!(vlc_uri_decode_duplicate(&encoded).unwrap(), raw);

        assert!(vlc_uri_decode_duplicate("bad%2").is_err());
        assert!(vlc_uri_decode_duplicate("bad%ZZ").is_err());
    }

    #[test]
    fn parse_compose_and_clean_ipv6_and_idn() {
        let mut url = VlcUrl::default();
        vlc_UrlParse(&mut url, "https://user:p%40ss@[2001:db8::1]:8443/live/stream.m3u8?token=abc#top").unwrap();
        assert_eq!(url.protocol.as_deref(), Some("https"));
        assert_eq!(url.username.as_deref(), Some("user"));
        assert_eq!(url.password.as_deref(), Some("p@ss"));
        assert_eq!(url.host.as_deref(), Some("2001:db8::1"));
        assert_eq!(url.port, 8443);
        assert_eq!(url.path.as_deref(), Some("/live/stream.m3u8"));
        assert_eq!(url.option.as_deref(), Some("token=abc"));
        assert_eq!(url.fragment.as_deref(), Some("top"));
        assert_eq!(
            vlc_uri_compose(&url),
            "https://user:p%40ss@[2001:db8::1]:8443/live/stream.m3u8?token=abc#top"
        );

        vlc_UrlClean(&mut url);
        assert_eq!(url, VlcUrl::default());

        let idn = VlcUrl::parse("http://bücher.example/path").unwrap();
        assert_eq!(idn.host.as_deref(), Some("xn--bcher-kva.example"));
    }

    #[test]
    fn resolve_rfc3986_references() {
        let base = "http://a/b/c/d;p?q";
        assert_eq!(vlc_uri_resolve(base, "g").unwrap(), "http://a/b/c/g");
        assert_eq!(vlc_uri_resolve(base, "./g").unwrap(), "http://a/b/c/g");
        assert_eq!(vlc_uri_resolve(base, "g/").unwrap(), "http://a/b/c/g/");
        assert_eq!(vlc_uri_resolve(base, "/g").unwrap(), "http://a/g");
        assert_eq!(vlc_uri_resolve(base, "//g").unwrap(), "http://g");
        assert_eq!(vlc_uri_resolve(base, "?y").unwrap(), "http://a/b/c/d;p?y");
        assert_eq!(vlc_uri_resolve(base, "#s").unwrap(), "http://a/b/c/d;p?q#s");
        assert_eq!(vlc_uri_resolve(base, "../../../g").unwrap(), "http://a/g");
        assert_eq!(vlc_uri_resolve(base, "/./g").unwrap(), "http://a/g");
        assert_eq!(vlc_uri_resolve(base, "/../g").unwrap(), "http://a/g");
        assert_eq!(vlc_uri_resolve(base, "https://other.example/x").unwrap(), "https://other.example/x");
    }

    #[test]
    fn fixup_and_parse_fixup_behavior() {
        assert_eq!(
            vlc_uri_fixup("http://example.com/my file 100%.mkv"),
            "http://example.com/my%20file%20100%25.mkv"
        );
        assert_eq!(
            vlc_uri_fixup("http://example.com/my%20file.mkv"),
            "http://example.com/my%20file.mkv"
        );

        let fixed = VlcUrl::parse_fixup("http://example.com/hello world.mp4").unwrap();
        assert_eq!(fixed.path.as_deref(), Some("/hello%20world.mp4"));
    }

    #[test]
    fn path_and_uri_conversions() {
        assert_eq!(vlc_path2uri("-", None).unwrap(), "fd://0");
        if cfg!(windows) {
            let uri = vlc_path2uri(r"C:\Media\my video.mkv", None).unwrap();
            assert_eq!(uri, "file:///C:/Media/my%20video.mkv");
            assert_eq!(vlc_uri2path(&uri).unwrap(), r"C:\Media\my video.mkv");
            assert_eq!(vlc_uri2path("fd://0").unwrap(), "CON");
        } else {
            let uri = vlc_path2uri("/media/my video.mkv", None).unwrap();
            assert_eq!(uri, "file:///media/my%20video.mkv");
            assert_eq!(vlc_uri2path(&uri).unwrap(), "/media/my video.mkv");
            assert_eq!(vlc_uri2path("fd://0").unwrap(), "/dev/stdin");
        }
    }
}
