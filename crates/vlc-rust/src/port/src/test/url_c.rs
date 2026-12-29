//! Pure-Rust port of `videolan/vlc` `src/test/url.c` (URL encoding/decoding, Base64,
//! path/URI conversion, URL parsing/fixup, and RFC 3986 reference resolution test suite).
//!
//! Upstream provenance:
//! - Source file: `src/test/url.c` (with behavioral alignment to `src/text/url.c`,
//!   `include/vlc_url.h`, and `src/text/strings.c` Base64 helpers so this module is
//!   100% self-contained).
//! - Copyright (C) 2006 Rémi Denis-Courmont, VLC authors and VideoLAN.
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::fmt;

/// Upstream VLC test module identifier (`const char vlc_module_name[] = "test_url"`).
pub const VLC_MODULE_NAME: &str = "test_url";

/// POSIX/Windows errno constants mirrored for `vlc_UrlParse` error reporting.
pub const ERRNO_EINVAL: i32 = 22;
pub const ERRNO_ENOSYS: i32 = 38;
pub const ERRNO_ENOTSUP: i32 = 95;

/// Automake-compatible skip exit code used by `src/test/url.c` when IDN returns `ENOSYS`.
pub const TEST_EXIT_SKIP: i32 = 77;
/// Failure exit code used by `test_compare` / `test_url_parse_internal` in `src/test/url.c`.
pub const TEST_EXIT_FAIL: i32 = 2;

/// Target platform semantics for `vlc_path2uri` and `vlc_uri2path` test vectors.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum UrlTargetOs {
    Posix,
    Windows,
}

impl UrlTargetOs {
    pub const fn host() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else {
            Self::Posix
        }
    }
}

/// Error produced by test assertion helpers in `src/test/url.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlTestFailure {
    pub input: String,
    pub message: String,
}

impl fmt::Display for UrlTestFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" {}", self.input, self.message)
    }
}

impl std::error::Error for UrlTestFailure {}

impl From<UrlTestFailure> for VlcError {
    fn from(err: UrlTestFailure) -> Self {
        VlcError::Generic(err.to_string())
    }
}

/// Outcome returned by [`run_all_url_tests`], mirroring `main()` in `src/test/url.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UrlTestSummary {
    pub exitcode: i32,
    pub passed: usize,
    pub skipped: usize,
}

/// Parsed URL components mirroring `struct vlc_url_t` (`include/vlc_url.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u32,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

/// Result of `vlc_UrlParse` / `vlc_UrlParseFixup`, preserving partially populated
/// `VlcUrl` fields on failure exactly as upstream `vlc_UrlParseInner` does.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlParseOutcome {
    pub url: VlcUrl,
    pub status: i32,
    pub errno_code: i32,
}

// ---------------------------------------------------------------------------
// Character classification & URI percent-encoding / decoding helpers
// ---------------------------------------------------------------------------

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

const fn hex_to_nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

const fn is_uri_alnum(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

const fn is_uri_safe(c: u8) -> bool {
    is_uri_alnum(c) || matches!(c, b'-' | b'.' | b'_' | b'~')
}

const fn is_uri_subdelim(c: u8) -> bool {
    matches!(
        c,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

const fn is_uri_hex(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// Decodes a percent-encoded byte slice without NUL truncation.
/// Returns `None` if any `%` is not followed by two valid hexadecimal digits.
pub fn vlc_uri_decode_bytes(input: &[u8]) -> Option<Vec<u8>> {
    decode_percent_raw(input)
}

fn decode_percent_raw(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' {
            let a = hex_to_nibble(*input.get(i + 1)?)?;
            let b = hex_to_nibble(*input.get(i + 2)?)?;
            out.push((a << 4) | b);
            i += 3;
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    Some(out)
}

/// Pure-Rust equivalent of `vlc_uri_decode_duplicate(const char *)` when compared as a
/// C string: validates all `%XX` sequences across the whole input and truncates at the
/// first decoded `0x00` NUL byte (matching `test_decode("%0000", "")` in `src/test/url.c`).
pub fn vlc_uri_decode_duplicate(input: &str) -> Option<Vec<u8>> {
    let decoded = decode_percent_raw(input.as_bytes())?;
    let nul_pos = decoded
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(decoded.len());
    Some(decoded[..nul_pos].to_vec())
}

/// Decodes a UTF-8 URI component in place semantics, returning `None` on malformed `%`
/// or non-UTF-8 decoded bytes.
pub fn vlc_uri_decode_str(input: &str) -> Option<String> {
    let bytes = vlc_uri_decode_duplicate(input)?;
    String::from_utf8(bytes).ok()
}

/// Encodes arbitrary bytes into a URI-safe ASCII string per RFC 3986 §2.3
/// (`vlc_uri_encode`).
pub fn vlc_uri_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for &c in input {
        if is_uri_safe(c) {
            out.push(c as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(c >> 4) as usize] as char);
            out.push(URI_HEX[(c & 0x0f) as usize] as char);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Base64 encoding / decoding (`vlc_b64_encode`, `vlc_b64_decode`)
// ---------------------------------------------------------------------------

const B64_ENCODE_TABLE: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

const fn b64_decode_byte(c: u8) -> i8 {
    match c {
        b'A'..=b'Z' => (c - b'A') as i8,
        b'a'..=b'z' => (c - b'a' + 26) as i8,
        b'0'..=b'9' => (c - b'0' + 52) as i8,
        b'+' => 62,
        b'/' => 63,
        _ => -1,
    }
}

/// Encodes bytes as standard RFC 4648 Base64 with `=` padding (`vlc_b64_encode_binary`).
pub fn vlc_b64_encode_binary(src: &[u8]) -> String {
    let mut out = String::with_capacity(((src.len() + 2) / 3) * 4);
    let mut chunks = src.chunks_exact(3);
    for chunk in &mut chunks {
        let v = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(B64_ENCODE_TABLE[((v >> 18) & 0x3f) as usize] as char);
        out.push(B64_ENCODE_TABLE[((v >> 12) & 0x3f) as usize] as char);
        out.push(B64_ENCODE_TABLE[((v >> 6) & 0x3f) as usize] as char);
        out.push(B64_ENCODE_TABLE[(v & 0x3f) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        2 => {
            let v = ((rem[0] as u16) << 8) | (rem[1] as u16);
            out.push(B64_ENCODE_TABLE[(v >> 10) as usize] as char);
            out.push(B64_ENCODE_TABLE[((v >> 4) & 0x3f) as usize] as char);
            out.push(B64_ENCODE_TABLE[((v << 2) & 0x3f) as usize] as char);
            out.push('=');
        }
        1 => {
            let v = rem[0];
            out.push(B64_ENCODE_TABLE[(v >> 2) as usize] as char);
            out.push(B64_ENCODE_TABLE[((v << 4) & 0x3f) as usize] as char);
            out.push('=');
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Encodes a UTF-8 string as Base64 (`vlc_b64_encode`).
pub fn vlc_b64_encode(src: &str) -> String {
    vlc_b64_encode_binary(src.as_bytes())
}

/// Decodes a Base64 string stopping at `=` or the first non-Base64 byte,
/// matching `vlc_b64_decode_binary_to_buffer` / `vlc_b64_decode` in `src/text/strings.c`.
pub fn vlc_b64_decode_binary(src: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len());
    let mut prev: u8 = 0;
    let mut shift: u8 = 0;

    for &b in src.as_bytes() {
        let cur = b64_decode_byte(b);
        if cur < 0 {
            break;
        }
        let cur_u8 = cur as u8;
        if shift != 0 {
            out.push((prev << shift) | (cur_u8 >> (6 - shift)));
        }
        prev = cur_u8;
        shift = (shift + 2) & 7;
    }
    out
}

/// Decodes a Base64 string to a UTF-8 string (`vlc_b64_decode`).
pub fn vlc_b64_decode(src: &str) -> Option<String> {
    String::from_utf8(vlc_b64_decode_binary(src)).ok()
}

// ---------------------------------------------------------------------------
// Path <-> URI conversion (`vlc_path2uri`, `vlc_uri2path`)
// ---------------------------------------------------------------------------

/// Converts a local path to a `file://` (or custom scheme) URI using explicit OS rules
/// and optional `cwd` override for relative paths.
pub fn vlc_path2uri_with_os(
    path: &str,
    scheme: Option<&str>,
    cwd_override: Option<&str>,
    os: UrlTargetOs,
) -> Option<String> {
    if scheme.is_none() && path == "-" {
        return Some("fd://0".to_string());
    }
    if path.is_empty() {
        return None;
    }

    let scheme_str = scheme.unwrap_or("file");
    let dir_sep = match os {
        UrlTargetOs::Posix => '/',
        UrlTargetOs::Windows => '\\',
    };

    let bytes = path.as_bytes();
    let (mut buf, mut rest) = match os {
        UrlTargetOs::Windows if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' => {
            let after_drive = &path[2..];
            if !after_drive.starts_with(dir_sep) {
                return None;
            }
            (format!("{scheme_str}:///{}:", bytes[0] as char), after_drive)
        }
        UrlTargetOs::Windows if path.starts_with("\\\\") => {
            let after_prefix = &path[2..];
            let host_end = after_prefix.find(dir_sep).unwrap_or(after_prefix.len());
            let host = &after_prefix[..host_end];
            let tail = &after_prefix[host_end..];
            let uri = format!("file://{host}");
            if tail.is_empty() {
                return Some(uri);
            }
            (uri, tail)
        }
        _ => {
            if !path.starts_with(dir_sep) {
                let cwd = match cwd_override {
                    Some(c) => c.to_string(),
                    None => std::env::current_dir().ok()?.to_string_lossy().into_owned(),
                };
                let joined = format!("{cwd}{dir_sep}{path}");
                return vlc_path2uri_with_os(&joined, scheme, None, os);
            }
            (format!("{scheme_str}://"), path)
        }
    };

    // `rest` begins with `dir_sep`
    loop {
        rest = &rest[1..];
        let seg_len = rest.find(dir_sep).unwrap_or(rest.len());
        let component = vlc_uri_encode(rest[..seg_len].as_bytes());
        buf.push('/');
        buf.push_str(&component);
        rest = &rest[seg_len..];
        if rest.is_empty() {
            break;
        }
    }

    Some(buf)
}

/// Host-OS `vlc_path2uri(path, scheme)`.
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> Option<String> {
    vlc_path2uri_with_os(path, scheme, None, UrlTargetOs::host())
}

/// Converts a `file://` or `fd://` URI to a local path using explicit OS rules.
pub fn vlc_uri2path_with_os(url: &str, os: UrlTargetOs) -> Option<String> {
    let start_idx = url.find("://")?;
    let scheme_part = &url[..start_idx];
    let schemelen = scheme_part.find('/').unwrap_or(scheme_part.len());
    let after_sep = &url[start_idx + 3..];
    let end_idx = after_sep.find(['?', '#']).unwrap_or(after_sep.len());
    let raw_path = &after_sep[..end_idx];

    let decoded_bytes = vlc_uri_decode_duplicate(raw_path).unwrap_or_else(|| raw_path.as_bytes().to_vec());
    let mut path = String::from_utf8(decoded_bytes).ok()?;

    if schemelen == 4 && url[..4].eq_ignore_ascii_case("file") {
        match os {
            UrlTargetOs::Posix => {
                if path.starts_with('/') {
                    return Some(path);
                }
                if path.len() >= 10 && path[..10].eq_ignore_ascii_case("localhost/") {
                    return Some(path[9..].to_string());
                }
                None
            }
            UrlTargetOs::Windows => {
                if path.starts_with(' ') {
                    return None;
                }
                path = path.replace('/', "\\");
                if let Some(stripped) = path.strip_prefix('\\') {
                    return Some(stripped.to_string());
                }
                if path.len() >= 10 && path[..10].eq_ignore_ascii_case("localhost\\") {
                    return Some(path[10..].to_string());
                }
                if !path.is_empty() {
                    return Some(format!("\\\\{path}"));
                }
                None
            }
        }
    } else if schemelen == 2 && url[..2].eq_ignore_ascii_case("fd") {
        if path.is_empty() {
            return None;
        }
        let fd: u32 = path.parse().ok()?;
        match os {
            UrlTargetOs::Posix => match fd {
                0 => Some("/dev/stdin".to_string()),
                1 => Some("/dev/stdout".to_string()),
                2 => Some("/dev/stderr".to_string()),
                other => Some(format!("/dev/fd/{other}")),
            },
            UrlTargetOs::Windows => {
                if fd < 2 {
                    Some("CON".to_string())
                } else {
                    None
                }
            }
        }
    } else {
        None
    }
}

/// Host-OS `vlc_uri2path(url)`.
pub fn vlc_uri2path(url: &str) -> Option<String> {
    vlc_uri2path_with_os(url, UrlTargetOs::host())
}

// ---------------------------------------------------------------------------
// IDNA / Punycode (RFC 3492) + URL Parsing / Fixup / RFC 3986 Resolution
// ---------------------------------------------------------------------------

fn punycode_adapt(mut delta: u32, numpoints: u32, first_time: bool) -> u32 {
    delta = if first_time { delta / 700 } else { delta / 2 };
    delta += delta / numpoints;
    let mut k = 0u32;
    while delta > ((36 - 1) * 26) / 2 {
        delta /= 36 - 1;
        k += 36;
    }
    k + ((36 - 1 + 1) * delta) / (delta + 38)
}

fn punycode_digit(d: u32) -> Option<char> {
    match d {
        0..=25 => Some((b'a' + d as u8) as char),
        26..=35 => Some((b'0' + (d - 26) as u8) as char),
        _ => None,
    }
}

fn punycode_encode_label(label: &str) -> Result<String, i32> {
    if label.is_ascii() {
        return Ok(label.to_string());
    }
    let chars: Vec<char> = label.chars().collect();
    let mut output = String::from("xn--");
    let mut basic_count = 0u32;
    for &c in &chars {
        if (c as u32) < 0x80 {
            output.push(c.to_ascii_lowercase());
            basic_count += 1;
        }
    }
    let mut h = basic_count;
    if basic_count > 0 {
        output.push('-');
    }

    let mut n: u32 = 128;
    let mut delta: u32 = 0;
    let mut bias: u32 = 72;
    let total = chars.len() as u32;

    while h < total {
        let m = chars
            .iter()
            .map(|&c| c as u32)
            .filter(|&cp| cp >= n)
            .min()
            .ok_or(ERRNO_EINVAL)?;

        let step = (m - n).checked_mul(h + 1).ok_or(ERRNO_EINVAL)?;
        delta = delta.checked_add(step).ok_or(ERRNO_EINVAL)?;
        n = m;

        for &c in &chars {
            let cp = c as u32;
            if cp < n {
                delta = delta.checked_add(1).ok_or(ERRNO_EINVAL)?;
            } else if cp == n {
                let mut q = delta;
                let mut k = 36u32;
                loop {
                    let t = if k <= bias {
                        1
                    } else if k >= bias + 26 {
                        26
                    } else {
                        k - bias
                    };
                    if q < t {
                        break;
                    }
                    let digit = t + (q - t) % (36 - t);
                    output.push(punycode_digit(digit).ok_or(ERRNO_EINVAL)?);
                    q = (q - t) / (36 - t);
                    k += 36;
                }
                output.push(punycode_digit(q).ok_or(ERRNO_EINVAL)?);
                bias = punycode_adapt(delta, h + 1, h == basic_count);
                delta = 0;
                h += 1;
            }
        }
        delta = delta.checked_add(1).ok_or(ERRNO_EINVAL)?;
        n = n.checked_add(1).ok_or(ERRNO_EINVAL)?;
    }

    Ok(output)
}

/// Converts a UTF-8 internationalized domain name into ASCII Punycode (`vlc_idna_to_ascii`).
pub fn vlc_idna_to_ascii(idn: &str) -> Result<String, i32> {
    if idn.is_empty() {
        return Ok(String::new());
    }
    if idn.is_ascii() {
        return Ok(idn.to_string());
    }
    let mut encoded_labels = Vec::new();
    for label in idn.split('.') {
        encoded_labels.push(punycode_encode_label(label)?);
    }
    Ok(encoded_labels.join("."))
}

fn vlc_iri2uri(iri: &str) -> String {
    let mut uri = String::with_capacity(iri.len());
    for &b in iri.as_bytes() {
        if b < 128 {
            uri.push(b as char);
        } else {
            uri.push('%');
            uri.push(URI_HEX[(b >> 4) as usize] as char);
            uri.push(URI_HEX[(b & 0x0f) as usize] as char);
        }
    }
    uri
}

fn vlc_uri_component_validate(s: &str, extras: &[u8]) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if is_uri_safe(c) || is_uri_subdelim(c) || extras.contains(&c) {
            i += 1;
            continue;
        }
        if c == b'%'
            && i + 2 < bytes.len()
            && is_uri_hex(bytes[i + 1])
            && is_uri_hex(bytes[i + 2])
        {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

fn vlc_uri_host_validate(s: &str) -> bool {
    vlc_uri_component_validate(s, b":")
}

fn vlc_uri_path_validate(s: &str) -> bool {
    vlc_uri_component_validate(s, b"/@:[]")
}

fn vlc_uri_fixup_inner(s: &str, extras: &[u8]) -> String {
    let bytes = s.as_bytes();
    let mut encode_percent = false;
    for i in 0..bytes.len() {
        if bytes[i] == b'%'
            && !(i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2]))
        {
            encode_percent = true;
            break;
        }
    }

    let mut out = String::with_capacity(bytes.len());
    for &c in bytes {
        if is_uri_safe(c)
            || is_uri_subdelim(c)
            || extras.contains(&c)
            || (c == b'%' && !encode_percent)
        {
            out.push(c as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(c >> 4) as usize] as char);
            out.push(URI_HEX[(c & 0x0f) as usize] as char);
        }
    }
    out
}

fn vlc_url_parse_inner(input: &str) -> UrlParseOutcome {
    let mut url = VlcUrl::default();
    let buf = vlc_iri2uri(input);
    let mut cur: &str = &buf;
    let mut status = 0i32;
    let mut errno_code = 0i32;

    // URI scheme
    let scheme_end = cur
        .as_bytes()
        .iter()
        .position(|&b| !(is_uri_alnum(b) || matches!(b, b'+' | b'-' | b'.')))
        .unwrap_or(cur.len());
    if cur.as_bytes().get(scheme_end) == Some(&b':') {
        url.protocol = Some(cur[..scheme_end].to_string());
        cur = &cur[scheme_end + 1..];
    }

    // Fragment
    if let Some(hash_idx) = cur.find('#') {
        let frag = &cur[hash_idx + 1..];
        if vlc_uri_component_validate(frag, b"/?") {
            url.fragment = Some(frag.to_string());
        }
        cur = &cur[..hash_idx];
    }

    // Query parameters
    if let Some(q_idx) = cur.find('?') {
        let query = &cur[q_idx + 1..];
        if !vlc_uri_component_validate(query, b":@/?") {
            return UrlParseOutcome {
                url,
                status: -1,
                errno_code: ERRNO_EINVAL,
            };
        }
        url.option = Some(query.to_string());
        cur = &cur[..q_idx];
    }

    // Authority
    if let Some(after_slashes) = cur.strip_prefix("//") {
        let (mut auth, path_part) = match after_slashes.find('/') {
            Some(slash_idx) => {
                url.path = Some(after_slashes[slash_idx..].to_string());
                (&after_slashes[..slash_idx], Some(&after_slashes[slash_idx..]))
            }
            None => (after_slashes, None),
        };
        let _ = path_part;

        // User name / password
        if let Some(at_idx) = auth.rfind('@') {
            let userinfo = &auth[..at_idx];
            auth = &auth[at_idx + 1..];
            if let Some(colon_idx) = userinfo.find(':') {
                let raw_user = &userinfo[..colon_idx];
                let raw_pass = &userinfo[colon_idx + 1..];
                url.username = vlc_uri_decode_str(raw_user);
                url.password = vlc_uri_decode_str(raw_pass);
            } else {
                url.username = vlc_uri_decode_str(userinfo);
            }
        }

        // Host name
        let port_str: Option<&str>;
        if auth.starts_with('[') {
            if let Some(end_bracket) = auth.rfind(']') {
                url.host = Some(auth[1..end_bracket].to_string());
                let after_bracket = &auth[end_bracket + 1..];
                port_str = after_bracket.strip_prefix(':');
            } else {
                url.host = None;
                status = -1;
                port_str = None;
            }
        } else {
            let (host_raw, port_opt) = match auth.find(':') {
                Some(colon_idx) => (&auth[..colon_idx], Some(&auth[colon_idx + 1..])),
                None => (auth, None),
            };
            port_str = port_opt;
            match vlc_uri_decode_str(host_raw) {
                Some(decoded_host) => match vlc_idna_to_ascii(&decoded_host) {
                    Ok(ascii_host) => {
                        if vlc_uri_host_validate(&ascii_host) {
                            url.host = Some(ascii_host);
                        } else {
                            url.host = None;
                            errno_code = ERRNO_EINVAL;
                            status = -1;
                        }
                    }
                    Err(err) => {
                        url.host = None;
                        errno_code = err;
                        status = -1;
                    }
                },
                None => {
                    url.host = None;
                    status = -1;
                }
            }
        }

        // Port number
        if let Some(p) = port_str {
            if !p.is_empty() {
                let valid_digits = p.as_bytes().first().is_some_and(|b| b.is_ascii_digit())
                    && p.bytes().all(|b| b.is_ascii_digit());
                if valid_digits {
                    if let Ok(port_val) = p.parse::<u32>() {
                        url.port = port_val;
                    } else {
                        errno_code = ERRNO_EINVAL;
                        status = -1;
                    }
                } else {
                    errno_code = ERRNO_EINVAL;
                    status = -1;
                }
            }
        }
    } else {
        url.path = Some(cur.to_string());
    }

    UrlParseOutcome {
        url,
        status,
        errno_code,
    }
}

/// Parses a URI or IRI (`vlc_UrlParse`).
pub fn vlc_url_parse(input: &str) -> UrlParseOutcome {
    let mut out = vlc_url_parse_inner(input);
    if let Some(ref p) = out.url.path {
        if !vlc_uri_path_validate(p) {
            out.url.path = None;
            out.errno_code = ERRNO_EINVAL;
            out.status = -1;
        }
    }
    out
}

/// Parses a URI or IRI and fixes up invalid path characters (`vlc_UrlParseFixup`).
pub fn vlc_url_parse_fixup(input: &str) -> UrlParseOutcome {
    let mut out = vlc_url_parse_inner(input);
    if let Some(ref p) = out.url.path {
        if !vlc_uri_component_validate(p, b"/@:") {
            out.url.path = Some(vlc_uri_fixup_inner(p, b"/@:"));
        }
    }
    out
}

/// Composes a URI string from parsed `VlcUrl` components (`vlc_uri_compose`).
pub fn vlc_uri_compose(uri: &VlcUrl) -> String {
    let mut out = String::new();
    if let Some(ref proto) = uri.protocol {
        out.push_str(proto);
        out.push(':');
    }
    if let Some(ref host) = uri.host {
        out.push_str("//");
        if let Some(ref user) = uri.username {
            out.push_str(&vlc_uri_encode(user.as_bytes()));
            if let Some(ref pass) = uri.password {
                out.push(':');
                out.push_str(&vlc_uri_encode(pass.as_bytes()));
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

fn vlc_uri_merge_paths(base: Option<&str>, reference: &str) -> String {
    match base {
        None => format!("/{reference}"),
        Some(b) => match b.rfind('/') {
            Some(pos) => format!("{}{reference}", &b[..=pos]),
            None => reference.to_string(),
        },
    }
}

/// Removes dot segments from a URI path per RFC 3986 §5.2.4.
pub fn vlc_uri_remove_dot_segments(path: &str) -> String {
    let mut input: Vec<u8> = path.as_bytes().to_vec();
    let mut idx = 0usize;
    let mut output: Vec<u8> = Vec::with_capacity(input.len());

    while idx < input.len() {
        let rem = &input[idx..];
        if rem.starts_with(b"../") {
            idx += 3;
            continue;
        }
        if rem.starts_with(b"./") {
            idx += 2;
            continue;
        }
        if rem.starts_with(b"/./") {
            idx += 2;
            continue;
        }
        if rem == b"/." {
            input.truncate(idx + 1);
            continue;
        }
        if rem.starts_with(b"/../") {
            idx += 3;
            if let Some(pos) = output.iter().rposition(|&b| b == b'/') {
                output.truncate(pos);
            } else {
                output.clear();
            }
            continue;
        }
        if rem == b"/.." {
            input.truncate(idx + 1);
            if let Some(pos) = output.iter().rposition(|&b| b == b'/') {
                output.truncate(pos);
            } else {
                output.clear();
            }
            continue;
        }
        if rem == b"." {
            idx += 1;
            continue;
        }
        if rem == b".." {
            idx += 2;
            continue;
        }

        if input[idx] == b'/' {
            output.push(b'/');
            idx += 1;
        }
        let seg_len = input[idx..]
            .iter()
            .position(|&b| b == b'/')
            .unwrap_or(input.len() - idx);
        output.extend_from_slice(&input[idx..idx + seg_len]);
        idx += seg_len;
    }

    String::from_utf8(output).unwrap_or_default()
}

/// Resolves a URI reference relative to a base URI per RFC 3986 §5.2 (`vlc_uri_resolve`).
pub fn vlc_uri_resolve(base: &str, reference: &str) -> Option<String> {
    let rel = vlc_url_parse(reference);
    if rel.status != 0 {
        return None;
    }
    if rel.url.protocol.is_some() {
        return Some(reference.to_string());
    }

    let base_parsed = vlc_url_parse(base);
    let base_uri = base_parsed.url;
    let rel_uri = rel.url;

    let mut tgt = VlcUrl {
        protocol: base_uri.protocol,
        username: rel_uri.username,
        password: rel_uri.password,
        host: rel_uri.host,
        port: rel_uri.port,
        path: rel_uri.path.clone(),
        option: rel_uri.option.clone(),
        fragment: rel_uri.fragment,
    };

    if tgt.host.is_none() {
        tgt.username = base_uri.username;
        tgt.password = base_uri.password;
        tgt.host = base_uri.host;
        tgt.port = base_uri.port;

        match rel_uri.path {
            None => {
                tgt.path = base_uri.path;
                if rel_uri.option.is_none() {
                    tgt.option = base_uri.option;
                }
            }
            Some(ref p) if p.is_empty() => {
                tgt.path = base_uri.path;
                if rel_uri.option.is_none() {
                    tgt.option = base_uri.option;
                }
            }
            Some(ref p) if p.starts_with('/') => {
                tgt.path = Some(p.clone());
            }
            Some(ref p) => {
                tgt.path = Some(vlc_uri_merge_paths(base_uri.path.as_deref(), p));
            }
        }
    }

    if let Some(ref p) = tgt.path {
        tgt.path = Some(vlc_uri_remove_dot_segments(p));
    }

    Some(vlc_uri_compose(&tgt))
}

fn uri_putc(out: &mut String, c: u8, extras: &[u8]) {
    if is_uri_safe(c) || is_uri_subdelim(c) || extras.contains(&c) {
        out.push(c as char);
    } else {
        out.push('%');
        out.push(URI_HEX[(c >> 4) as usize] as char);
        out.push(URI_HEX[(c & 0x0f) as usize] as char);
    }
}

/// Fixes up a potentially malformed URI string into a syntactically valid URI
/// without altering already-valid URIs (`vlc_uri_fixup`).
pub fn vlc_uri_fixup(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut encode_percent = false;
    for i in 0..bytes.len() {
        if bytes[i] == b'%'
            && !(i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2]))
        {
            encode_percent = true;
            break;
        }
    }

    let mut out = String::with_capacity(bytes.len());
    let mut i = 0usize;
    let mut absolute = false;
    let mut encode_brackets = true;

    while i < bytes.len() && (is_uri_alnum(bytes[i]) || matches!(bytes[i], b'+' | b'-' | b'.')) {
        out.push(bytes[i] as char);
        i += 1;
    }

    if i > 0 && bytes.get(i) == Some(&b':') {
        out.push(':');
        i += 1;
        absolute = true;
        encode_brackets = false;
    }

    if (absolute || i == 0) && bytes.get(i..i + 2) == Some(b"//") {
        out.push_str("//");
        i += 2;
        encode_brackets = true;

        let auth_extras: &[u8] = if encode_percent { b":[]@" } else { b"%:[]@" };
        while i < bytes.len() && !matches!(bytes[i], b'/' | b'?' | b'#') {
            uri_putc(&mut out, bytes[i], auth_extras);
            i += 1;
        }
    }

    let path_extras: &[u8] = match (encode_brackets, encode_percent) {
        (true, false) => b"%/?#@",
        (true, true) => b"/?#@",
        (false, false) => b"%:/?#[]@",
        (false, true) => b":/?#[]@",
    };

    while i < bytes.len() {
        uri_putc(&mut out, bytes[i], path_extras);
        i += 1;
    }

    out
}

// ---------------------------------------------------------------------------
// Ported `src/test/url.c` test assertion helpers and static test tables
// ---------------------------------------------------------------------------

/// Port of `test_compare` for UTF-8 strings (`src/test/url.c` lines 38–61).
pub fn test_compare(input: &str, exp: Option<&str>, res: Option<&str>) -> Result<(), UrlTestFailure> {
    match (res, exp) {
        (None, Some(e)) => Err(UrlTestFailure {
            input: input.to_string(),
            message: format!("returned NULL, expected \"{e}\""),
        }),
        (None, None) => Ok(()),
        (Some(r), None) => Err(UrlTestFailure {
            input: input.to_string(),
            message: format!("returned \"{r}\", expected NULL"),
        }),
        (Some(r), Some(e)) => {
            if r != e {
                Err(UrlTestFailure {
                    input: input.to_string(),
                    message: format!("returned \"{r}\", expected \"{e}\""),
                })
            } else {
                Ok(())
            }
        }
    }
}

/// Byte-slice variant of `test_compare` to handle non-UTF-8 byte assertions
/// such as `test_decode("T%E9l%E9vision", b"T\xe9l\xe9vision")`.
pub fn test_compare_bytes(
    input: &str,
    exp: Option<&[u8]>,
    res: Option<&[u8]>,
) -> Result<(), UrlTestFailure> {
    match (res, exp) {
        (None, Some(e)) => Err(UrlTestFailure {
            input: input.to_string(),
            message: format!("returned NULL, expected {:?}", String::from_utf8_lossy(e)),
        }),
        (None, None) => Ok(()),
        (Some(r), None) => Err(UrlTestFailure {
            input: input.to_string(),
            message: format!("returned {:?}, expected NULL", String::from_utf8_lossy(r)),
        }),
        (Some(r), Some(e)) => {
            if r != e {
                Err(UrlTestFailure {
                    input: input.to_string(),
                    message: format!(
                        "returned {:?}, expected {:?}",
                        String::from_utf8_lossy(r),
                        String::from_utf8_lossy(e)
                    ),
                })
            } else {
                Ok(())
            }
        }
    }
}

/// Port of `test_decode` (`src/test/url.c` lines 72–75).
pub fn test_decode(input: &str, out: Option<&[u8]>) -> Result<(), UrlTestFailure> {
    let res = vlc_uri_decode_duplicate(input);
    test_compare_bytes(input, out, res.as_deref())
}

/// Port of `test_b64` (`src/test/url.c` lines 77–81).
pub fn test_b64(input: &str, out: &str) -> Result<(), UrlTestFailure> {
    let enc = vlc_b64_encode(input);
    test_compare(input, Some(out), Some(&enc))?;
    let dec = vlc_b64_decode(out);
    test_compare(out, Some(input), dec.as_deref())
}

/// Port of `test_path` (`src/test/url.c` lines 88–91) parameterized by target OS.
pub fn test_path(input: &str, out: Option<&str>, os: UrlTargetOs) -> Result<(), UrlTestFailure> {
    let res = vlc_path2uri_with_os(input, None, None, os);
    test_compare(input, out, res.as_deref())
}

/// Port of `test_current_directory_path` (`src/test/url.c` lines 93–102).
pub fn test_current_directory_path(
    input: &str,
    cwd: &str,
    out: &str,
) -> Result<(), UrlTestFailure> {
    let expected = format!("file://{cwd}/{out}");
    let res = vlc_path2uri_with_os(input, None, Some(cwd), UrlTargetOs::Posix);
    test_compare(input, Some(&expected), res.as_deref())
}

/// Port of `test_url_parse_internal` (`src/test/url.c` lines 110–156).
#[allow(clippy::too_many_arguments)]
pub fn test_url_parse_internal(
    input: &str,
    fixup: bool,
    protocol: Option<&str>,
    user: Option<&str>,
    pass: Option<&str>,
    host: Option<&str>,
    port: u32,
    path: Option<&str>,
    option: Option<&str>,
) -> Result<bool, UrlTestFailure> {
    let parsed = if fixup {
        vlc_url_parse_fixup(input)
    } else {
        vlc_url_parse(input)
    };

    if protocol.is_none()
        && user.is_none()
        && pass.is_none()
        && host.is_none()
        && port == 0
        && path.is_none()
        && option.is_none()
    {
        if parsed.status != -1 {
            return Err(UrlTestFailure {
                input: input.to_string(),
                message: "accepted, expected rejection".to_string(),
            });
        }
        return Ok(false);
    }

    let url = &parsed.url;
    test_compare(input, protocol, url.protocol.as_deref())?;
    test_compare(input, user, url.username.as_deref())?;
    test_compare(input, pass, url.password.as_deref())?;

    let mut skipped = false;
    if parsed.status != 0 && parsed.errno_code == ERRNO_ENOSYS {
        test_compare(input, None, url.host.as_deref())?;
        skipped = true;
    } else {
        test_compare(input, host, url.host.as_deref())?;
    }

    if url.port != port {
        return Err(UrlTestFailure {
            input: input.to_string(),
            message: format!("returned {}, expected {port}", url.port),
        });
    }

    test_compare(input, path, url.path.as_deref())?;
    test_compare(input, option, url.option.as_deref())?;
    Ok(skipped)
}

/// Port of `test_rfc3986` (`src/test/url.c` lines 163–166).
pub fn test_rfc3986(reference: &str, expected: &str) -> Result<(), UrlTestFailure> {
    let res = vlc_uri_resolve("http://a/b/c/d;p?q", reference);
    test_compare(reference, Some(expected), res.as_deref())
}

/// Base64 test vectors from `src/test/url.c` (lines 189–195).
pub const B64_CASES: &[(&str, &str)] = &[
    ("", ""),
    ("f", "Zg=="),
    ("fo", "Zm8="),
    ("foo", "Zm9v"),
    ("foob", "Zm9vYg=="),
    ("fooba", "Zm9vYmE="),
    ("foobar", "Zm9vYmFy"),
];

/// POSIX path-to-URI test vectors from `src/test/url.c` (lines 198–204).
pub const PATH_CASES_POSIX: &[(&str, Option<&str>)] = &[
    ("", None),
    ("/", Some("file:///")),
    ("/home/john/", Some("file:///home/john/")),
    (
        "/home/john//too///many//slashes",
        Some("file:///home/john//too///many//slashes"),
    ),
    ("/home/john/music.ogg", Some("file:///home/john/music.ogg")),
];

/// Windows path-to-URI test vectors from `src/test/url.c` (lines 198, 206–211).
pub const PATH_CASES_WIN32: &[(&str, Option<&str>)] = &[
    ("", None),
    ("C:\\", Some("file:///C:/")),
    ("C:\\Users\\john\\", Some("file:///C:/Users/john/")),
    (
        "C:\\Users\\john\\music.ogg",
        Some("file:///C:/Users/john/music.ogg"),
    ),
    (
        "\\\\server\\share\\dir\\file.ext",
        Some("file://server/share/dir/file.ext"),
    ),
];

/// POSIX URI-to-path test vectors from `src/test/url.c` (lines 241–255).
pub const URI2PATH_CASES_POSIX: &[(&str, Option<&str>)] = &[
    ("mailto:john@example.com", None),
    ("http://www.example.com/file.html#ref", None),
    ("file://", None),
    ("file:///", Some("/")),
    (
        "file://localhost/home/john/music%2Eogg",
        Some("/home/john/music.ogg"),
    ),
    (
        "file://localhost/home/john/text#ref",
        Some("/home/john/text"),
    ),
    (
        "file://localhost/home/john/text?name=value",
        Some("/home/john/text"),
    ),
    (
        "file://localhost/home/john/text?name=value#ref",
        Some("/home/john/text"),
    ),
    ("file://?name=value", None),
    ("file:///?name=value", Some("/")),
    ("fd://0foobar", None),
    ("fd://0#ref", Some("/dev/stdin")),
    ("fd://1", Some("/dev/stdout")),
    ("fd://12345", Some("/dev/fd/12345")),
];

/// Windows URI-to-path test vectors from `src/test/url.c` (lines 241–243, 257–270).
pub const URI2PATH_CASES_WIN32: &[(&str, Option<&str>)] = &[
    ("mailto:john@example.com", None),
    ("http://www.example.com/file.html#ref", None),
    ("file://", None),
    ("file:///C:", Some("C:")),
    (
        "file:///C:/Users/john/music%2Eogg",
        Some("C:\\Users\\john\\music.ogg"),
    ),
    (
        "file://server/share/dir/file%2Eext",
        Some("\\\\server\\share\\dir\\file.ext"),
    ),
    (
        "file:///C:/Users/john/text#ref",
        Some("C:\\Users\\john\\text"),
    ),
    (
        "file:///C:/Users/john/text?name=value",
        Some("C:\\Users\\john\\text"),
    ),
    (
        "file:///C:/Users/john/text?name=value#ref",
        Some("C:\\Users\\john\\text"),
    ),
    ("file://?name=value", None),
    ("file:///C:?name=value", Some("C:")),
    ("fd://0foobar", None),
    ("fd://0#ref", Some("CON")),
    ("fd://1", Some("CON")),
    ("fd://12345", None),
];

/// Test case row for `test_url_parse` / `test_url_parse_fixup`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UrlParseCase {
    pub input: &'static str,
    pub fixup: bool,
    pub protocol: Option<&'static str>,
    pub user: Option<&'static str>,
    pub pass: Option<&'static str>,
    pub host: Option<&'static str>,
    pub port: u32,
    pub path: Option<&'static str>,
    pub option: Option<&'static str>,
}

/// URL parsing and fixup vectors from `src/test/url.c` (lines 274–331).
pub const URL_PARSE_CASES: &[UrlParseCase] = &[
    UrlParseCase {
        input: "http://example.com",
        fixup: false,
        protocol: Some("http"),
        user: None,
        pass: None,
        host: Some("example.com"),
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com/",
        fixup: false,
        protocol: Some("http"),
        user: None,
        pass: None,
        host: Some("example.com"),
        port: 0,
        path: Some("/"),
        option: None,
    },
    UrlParseCase {
        input: "http://[2001:db8::1]",
        fixup: false,
        protocol: Some("http"),
        user: None,
        pass: None,
        host: Some("2001:db8::1"),
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com:",
        fixup: false,
        protocol: Some("http"),
        user: None,
        pass: None,
        host: Some("example.com"),
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "protocol://john:doe@1.2.3.4:567",
        fixup: false,
        protocol: Some("protocol"),
        user: Some("john"),
        pass: Some("doe"),
        host: Some("1.2.3.4"),
        port: 567,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://a.b/?opt=val",
        fixup: false,
        protocol: Some("http"),
        user: None,
        pass: None,
        host: Some("a.b"),
        port: 0,
        path: Some("/"),
        option: Some("opt=val"),
    },
    UrlParseCase {
        input: "p://u:p@host:123/a/b/c?o=v",
        fixup: false,
        protocol: Some("p"),
        user: Some("u"),
        pass: Some("p"),
        host: Some("host"),
        port: 123,
        path: Some("/a/b/c"),
        option: Some("o=v"),
    },
    UrlParseCase {
        input: "p://?o=v",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some(""),
        port: 0,
        path: None,
        option: Some("o=v"),
    },
    UrlParseCase {
        input: "p://h?o=v",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("h"),
        port: 0,
        path: None,
        option: Some("o=v"),
    },
    UrlParseCase {
        input: "p://h:123?o=v",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("h"),
        port: 123,
        path: None,
        option: Some("o=v"),
    },
    UrlParseCase {
        input: "p://u:p@h:123?o=v",
        fixup: false,
        protocol: Some("p"),
        user: Some("u"),
        pass: Some("p"),
        host: Some("h"),
        port: 123,
        path: None,
        option: Some("o=v"),
    },
    UrlParseCase {
        input: "p://caf\u{e9}.example.com",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("xn--caf-dma.example.com"),
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "p://caf%C3%A9.example.com",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("xn--caf-dma.example.com"),
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "p://www.example.com/caf\u{e9}/",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("www.example.com"),
        port: 0,
        path: Some("/caf%C3%A9/"),
        option: None,
    },
    UrlParseCase {
        input: "p://h/white%20spaced",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("h"),
        port: 0,
        path: Some("/white%20spaced"),
        option: None,
    },
    UrlParseCase {
        input: "p://h/[hello:world]",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("h"),
        port: 0,
        path: Some("/[hello:world]"),
        option: None,
    },
    UrlParseCase {
        input: "p://h/[hello:world]?a=b&c=d",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: Some("h"),
        port: 0,
        path: Some("/[hello:world]"),
        option: Some("a=b&c=d"),
    },
    UrlParseCase {
        input: "p://h/[hello:world]?a\nb",
        fixup: false,
        protocol: Some("p"),
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    // Relative URIs
    UrlParseCase {
        input: "//example.com",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: Some("example.com"),
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "/file",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: Some("/file"),
        option: None,
    },
    UrlParseCase {
        input: "?opt=val",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: Some(""),
        option: Some("opt=val"),
    },
    UrlParseCase {
        input: "?o1=v1&o2=v2",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: Some(""),
        option: Some("o1=v1&o2=v2"),
    },
    UrlParseCase {
        input: "/f?o=v",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: Some("/f"),
        option: Some("o=v"),
    },
    UrlParseCase {
        input: "//example.com/file",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: Some("example.com"),
        port: 0,
        path: Some("/file"),
        option: None,
    },
    UrlParseCase {
        input: "//example.com?opt=val",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: Some("example.com"),
        port: 0,
        path: None,
        option: Some("opt=val"),
    },
    UrlParseCase {
        input: "//example.com/f?o=v",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: Some("example.com"),
        port: 0,
        path: Some("/f"),
        option: Some("o=v"),
    },
    // Invalid URIs
    UrlParseCase {
        input: "p://G a r b a g e",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "p://h/G a r b a g e",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com:123xyz",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com: 123",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com:+123",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com:-123",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com:-4294967298",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://example.com:-18446744073709551615",
        fixup: false,
        protocol: None,
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "http://user%/Oath",
        fixup: false,
        protocol: Some("http"),
        user: None,
        pass: None,
        host: None,
        port: 0,
        path: Some("/Oath"),
        option: None,
    },
    // URIs to fixup
    UrlParseCase {
        input: "smb://SERVER:445/SHARE/My file.mp3",
        fixup: false,
        protocol: Some("smb"),
        user: None,
        pass: None,
        host: Some("SERVER"),
        port: 445,
        path: None,
        option: None,
    },
    UrlParseCase {
        input: "smb://SERVER:445/SHARE/My file.mp3",
        fixup: true,
        protocol: Some("smb"),
        user: None,
        pass: None,
        host: Some("SERVER"),
        port: 445,
        path: Some("/SHARE/My%20file.mp3"),
        option: None,
    },
];

/// Reference URI resolution test cases from `src/test/url.c` (lines 334–381).
pub const RFC3986_CASES: &[(&str, &str)] = &[
    ("g:h", "g:h"),
    ("g", "http://a/b/c/g"),
    ("./g", "http://a/b/c/g"),
    ("g/", "http://a/b/c/g/"),
    ("/g", "http://a/g"),
    ("//g", "http://g"),
    ("?y", "http://a/b/c/d;p?y"),
    ("g?y", "http://a/b/c/g?y"),
    (";x", "http://a/b/c/;x"),
    ("g;x", "http://a/b/c/g;x"),
    ("", "http://a/b/c/d;p?q"),
    (".", "http://a/b/c/"),
    ("./", "http://a/b/c/"),
    ("..", "http://a/b/"),
    ("../", "http://a/b/"),
    ("../g", "http://a/b/g"),
    ("../..", "http://a/"),
    ("../../", "http://a/"),
    ("../../g", "http://a/g"),
    ("../../../g", "http://a/g"),
    ("../../../../g", "http://a/g"),
    ("/./g", "http://a/g"),
    ("/../g", "http://a/g"),
    ("g.", "http://a/b/c/g."),
    (".g", "http://a/b/c/.g"),
    ("g..", "http://a/b/c/g.."),
    ("..g", "http://a/b/c/..g"),
    ("./../g", "http://a/b/g"),
    ("./g/.", "http://a/b/c/g/"),
    ("g/./h", "http://a/b/c/g/h"),
    ("g/../h", "http://a/b/c/h"),
    ("g;x=1/./y", "http://a/b/c/g;x=1/y"),
    ("g;x=1/../y", "http://a/b/c/y"),
    ("g?y/./x", "http://a/b/c/g?y/./x"),
    ("g?y/../x", "http://a/b/c/g?y/../x"),
];

/// Valid URIs that `vlc_uri_fixup` must not mangle (`src/test/url.c` lines 387–402).
pub const VALID_URIS: &[&str] = &[
    "#href",
    "?opt=val",
    ".",
    "..",
    "/",
    "../../dir/subdir/subsubdir/file.ext",
    "//example.com?q=info",
    "//192.0.2.1/index.html",
    "//[2001:db8::1]/index.html",
    "https://www.example.com:8443/?opt1=val1&opt2=val2",
    "https://192.0.2.1:8443/#foobar",
    "https://[2001:db8::1]:8443/file?opt=val#foobar",
    "https://[v9.abcd:efgh]:8443/welcome?to=the#future",
    "mailto:john@example.com",
    "mailto:mailman@example.com?subject=help",
    "mailto:mailman@example.com?body=subscribe%20news-flash",
    "mailto:literal@[192.0.2.1],literal@[IPv6:2001:db8::1]",
];

/// Invalid URIs and their fixed-up forms (`src/test/url.c` lines 408–416).
pub const INVALID_URI_FIXUPS: &[(&str, &str)] = &[
    ("Hello world.txt", "Hello%20world.txt"),
    ("Café", "Caf%C3%A9"),
    ("100%", "100%25"),
    ("//[1.2.3.4]/[Foo]", "//[1.2.3.4]/%5BFoo%5D"),
    ("/[Bar]", "/%5BBar%5D"),
    ("http://localhost/[Baz]", "http://localhost/%5BBaz%5D"),
];

/// Executes the full `src/test/url.c` `main()` test matrix and returns a summary.
pub fn run_all_url_tests() -> Result<UrlTestSummary, UrlTestFailure> {
    let mut passed = 0usize;
    let mut skipped = 0usize;

    // URI decode tests
    test_decode(
        "this_should_not_be_modified_1234",
        Some(b"this_should_not_be_modified_1234"),
    )?;
    passed += 1;
    test_decode(
        "This%20should%20be%20modified%201234!",
        Some(b"This should be modified 1234!"),
    )?;
    passed += 1;
    test_decode("%7E", Some(b"~"))?;
    passed += 1;
    test_decode("%", None)?;
    passed += 1;
    test_decode("%2", None)?;
    passed += 1;
    test_decode("%0000", Some(b""))?;
    passed += 1;
    test_decode("T%C3%a9l%c3%A9vision %e2%82%Ac", Some("Télévision €".as_bytes()))?;
    passed += 1;
    test_decode("T%E9l%E9vision", Some(b"T\xe9l\xe9vision"))?;
    passed += 1;

    // Base64 tests
    for &(plain, encoded) in B64_CASES {
        test_b64(plain, encoded)?;
        passed += 1;
    }

    // Path tests (run host OS + explicit POSIX current-directory check)
    let host_os = UrlTargetOs::host();
    let path_cases = match host_os {
        UrlTargetOs::Posix => PATH_CASES_POSIX,
        UrlTargetOs::Windows => PATH_CASES_WIN32,
    };
    for &(path, expected) in path_cases {
        test_path(path, expected, host_os)?;
        passed += 1;
    }
    test_current_directory_path("movie.ogg", "/tmp", "movie.ogg")?;
    passed += 1;
    test_current_directory_path(".", "/tmp", ".")?;
    passed += 1;

    // URI to path tests
    let uri2path_cases = match host_os {
        UrlTargetOs::Posix => URI2PATH_CASES_POSIX,
        UrlTargetOs::Windows => URI2PATH_CASES_WIN32,
    };
    for &(uri, expected) in uri2path_cases {
        let res = vlc_uri2path_with_os(uri, host_os);
        test_compare(uri, expected, res.as_deref())?;
        passed += 1;
    }

    // URL parse & fixup tests
    for case in URL_PARSE_CASES {
        let was_skipped = test_url_parse_internal(
            case.input,
            case.fixup,
            case.protocol,
            case.user,
            case.pass,
            case.host,
            case.port,
            case.path,
            case.option,
        )?;
        if was_skipped {
            skipped += 1;
        } else {
            passed += 1;
        }
    }

    // RFC 3986 resolution cases
    for &(reference, expected) in RFC3986_CASES {
        test_rfc3986(reference, expected)?;
        passed += 1;
    }

    // Valid URI fixup preservation
    for &uri in VALID_URIS {
        let res = vlc_uri_fixup(uri);
        test_compare(uri, Some(uri), Some(&res))?;
        passed += 1;
    }

    // Invalid URI fixup cases
    for &(raw, fixed) in INVALID_URI_FIXUPS {
        let res = vlc_uri_fixup(raw);
        test_compare(raw, Some(fixed), Some(&res))?;
        passed += 1;
    }

    let exitcode = if skipped > 0 { TEST_EXIT_SKIP } else { 0 };
    Ok(UrlTestSummary {
        exitcode,
        passed,
        skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_uri_decode_and_b64_vectors() {
        assert_eq!(VLC_MODULE_NAME, "test_url");
        test_decode(
            "this_should_not_be_modified_1234",
            Some(b"this_should_not_be_modified_1234"),
        )
        .unwrap();
        test_decode(
            "This%20should%20be%20modified%201234!",
            Some(b"This should be modified 1234!"),
        )
        .unwrap();
        test_decode("%7E", Some(b"~")).unwrap();
        test_decode("%", None).unwrap();
        test_decode("%2", None).unwrap();
        test_decode("%0000", Some(b"")).unwrap();
        test_decode("T%C3%a9l%c3%A9vision %e2%82%Ac", Some("Télévision €".as_bytes())).unwrap();
        test_decode("T%E9l%E9vision", Some(b"T\xe9l\xe9vision")).unwrap();

        for &(plain, encoded) in B64_CASES {
            test_b64(plain, encoded).unwrap();
        }
    }

    #[test]
    fn test_path_and_uri2path_posix_and_win32() {
        for &(path, expected) in PATH_CASES_POSIX {
            test_path(path, expected, UrlTargetOs::Posix).unwrap();
        }
        for &(path, expected) in PATH_CASES_WIN32 {
            test_path(path, expected, UrlTargetOs::Windows).unwrap();
        }
        test_current_directory_path("movie.ogg", "/tmp", "movie.ogg").unwrap();
        test_current_directory_path(".", "/tmp", ".").unwrap();

        for &(uri, expected) in URI2PATH_CASES_POSIX {
            let res = vlc_uri2path_with_os(uri, UrlTargetOs::Posix);
            test_compare(uri, expected, res.as_deref()).unwrap();
        }
        for &(uri, expected) in URI2PATH_CASES_WIN32 {
            let res = vlc_uri2path_with_os(uri, UrlTargetOs::Windows);
            test_compare(uri, expected, res.as_deref()).unwrap();
        }
    }

    #[test]
    fn test_url_parse_and_fixup_vectors() {
        for case in URL_PARSE_CASES {
            let skipped = test_url_parse_internal(
                case.input,
                case.fixup,
                case.protocol,
                case.user,
                case.pass,
                case.host,
                case.port,
                case.path,
                case.option,
            )
            .unwrap();
            assert!(!skipped, "pure-Rust Punycode should never skip {}", case.input);
        }
    }

    #[test]
    fn test_rfc3986_resolution_vectors() {
        for &(reference, expected) in RFC3986_CASES {
            test_rfc3986(reference, expected).unwrap();
        }
    }

    #[test]
    fn test_uri_fixup_and_full_suite() {
        for &uri in VALID_URIS {
            let res = vlc_uri_fixup(uri);
            test_compare(uri, Some(uri), Some(&res)).unwrap();
        }
        for &(raw, fixed) in INVALID_URI_FIXUPS {
            let res = vlc_uri_fixup(raw);
            test_compare(raw, Some(fixed), Some(&res)).unwrap();
        }
        let summary = run_all_url_tests().unwrap();
        assert_eq!(summary.exitcode, 0);
        assert_eq!(summary.skipped, 0);
        assert!(summary.passed >= 120);
    }
}
