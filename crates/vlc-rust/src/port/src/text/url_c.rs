//! Pure-Rust port of `videolan/vlc` `src/text/url.c` (and `include/vlc_url.h` types).
//!
//! Upstream source: `src/text/url.c`
//! Copyright (C) 2006 VLC authors and VideoLAN
//! Copyright (C) 2008-2012 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (`LGPL-2.1-or-later`).

use std::env;
use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Decomposed/parsed URI or IRI structure (`struct vlc_url_t`).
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

/// C-compatible type alias for `VlcUrl` (`vlc_url_t`).
pub type vlc_url_t = VlcUrl;

#[inline]
fn hex_to_nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

#[inline]
fn is_uri_alnum(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

#[inline]
fn is_uri_safe(c: u8) -> bool {
    // RFC 3986 §2.3 unreserved characters
    is_uri_alnum(c) || matches!(c, b'-' | b'.' | b'_' | b'~')
}

#[inline]
fn is_uri_subdelim(c: u8) -> bool {
    matches!(
        c,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

#[inline]
fn is_uri_hex(c: u8) -> bool {
    // Locale-independent hex digit check
    c.is_ascii_hexdigit()
}

fn push_pct_encoded(out: &mut String, byte: u8) {
    out.push('%');
    out.push(URI_HEX[(byte >> 4) as usize] as char);
    out.push(URI_HEX[(byte & 0x0f) as usize] as char);
}

fn encode_uri_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &c in bytes {
        if is_uri_safe(c) {
            out.push(c as char);
        } else {
            // URI encoding, not HTTP forms: space is %20, not '+'
            push_pct_encoded(&mut out, c);
        }
    }
    out
}

/// Decodes a percent-encoded byte sequence (`vlc_uri_decode` raw byte semantics).
pub fn vlc_uri_decode_bytes(bytes: &[u8]) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'%' {
            let a = bytes
                .get(i + 1)
                .copied()
                .and_then(hex_to_nibble)
                .ok_or_else(|| VlcError::InvalidArg("invalid percent-encoding".to_string()))?;
            let b = bytes
                .get(i + 2)
                .copied()
                .and_then(hex_to_nibble)
                .ok_or_else(|| VlcError::InvalidArg("invalid percent-encoding".to_string()))?;
            out.push((a << 4) | b);
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    Ok(out)
}

/// Decodes a URI component into a newly allocated UTF-8 `String` (`vlc_uri_decode_duplicate`).
pub fn vlc_uri_decode_duplicate(s: &str) -> VlcResult<String> {
    let decoded = vlc_uri_decode_bytes(s.as_bytes())?;
    String::from_utf8(decoded)
        .map_err(|_| VlcError::InvalidArg("decoded URI component is not valid UTF-8".to_string()))
}

/// Decodes a URI component in place (`vlc_uri_decode`).
pub fn vlc_uri_decode(s: &mut String) -> VlcResult<()> {
    let decoded = vlc_uri_decode_duplicate(s.as_str())?;
    *s = decoded;
    Ok(())
}

/// Encodes a URI component (`vlc_uri_encode`).
pub fn vlc_uri_encode(s: &str) -> String {
    encode_uri_bytes(s.as_bytes())
}

/// Converts a local path to a URL (`vlc_path2uri`).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if scheme.is_none() && path == "-" {
        return Ok("fd://0".to_string());
    }
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".to_string()));
    }

    let eff_scheme = scheme.unwrap_or("file");
    let mut uri;
    let mut rest = path;

    #[cfg(windows)]
    {
        let bytes = path.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            uri = format!("{eff_scheme}:///{}:", bytes[0] as char);
            rest = &path[2..];
            if !rest.starts_with(MAIN_SEPARATOR) {
                return Err(VlcError::Unsupported(
                    "drive-letter-relative path not supported".to_string(),
                ));
            }
        } else if let Some(unc_rest) = path.strip_prefix("\\\\") {
            let host_len = unc_rest.find(MAIN_SEPARATOR).unwrap_or(unc_rest.len());
            uri = format!("file://{}", &unc_rest[..host_len]);
            rest = &unc_rest[host_len..];
            if rest.is_empty() {
                return Ok(uri);
            }
        } else if !path.starts_with(MAIN_SEPARATOR) {
            let cwd = env::current_dir().map_err(|e| VlcError::Io(e.to_string()))?;
            let joined = format!("{}{}{}", cwd.to_string_lossy(), MAIN_SEPARATOR, path);
            return vlc_path2uri(&joined, scheme);
        } else {
            uri = format!("{eff_scheme}://");
        }
    }

    #[cfg(not(windows))]
    {
        if !path.starts_with(MAIN_SEPARATOR) {
            let cwd = env::current_dir().map_err(|e| VlcError::Io(e.to_string()))?;
            let joined = format!("{}{}{}", cwd.to_string_lossy(), MAIN_SEPARATOR, path);
            return vlc_path2uri(&joined, scheme);
        }
        uri = format!("{eff_scheme}://");
    }

    // `rest` now starts with `MAIN_SEPARATOR`.
    debug_assert!(rest.starts_with(MAIN_SEPARATOR));
    for component in rest[MAIN_SEPARATOR.len_utf8()..].split(MAIN_SEPARATOR) {
        let encoded = encode_uri_bytes(component.as_bytes());
        uri.push('/');
        uri.push_str(&encoded);
    }

    Ok(uri)
}

/// Parses an integer with C `strtol(..., 0)` base-autodetection rules for `fd://` URIs.
fn parse_c_fd(s: &str) -> Option<i32> {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return None;
    }

    let (neg, digits) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    if digits.is_empty() {
        return None;
    }

    let (radix, body) = if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        (16, hex)
    } else if digits.starts_with('0') {
        if !digits.bytes().all(|b| matches!(b, b'0'..=b'7')) {
            return None;
        }
        (8, digits)
    } else {
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        (10, digits)
    };

    let val = i64::from_str_radix(body, radix).ok()?;
    let signed = if neg { -val } else { val };
    if signed < 0 || signed > i32::MAX as i64 {
        return None;
    }
    Some(signed as i32)
}

/// Converts a URI to a local path (`vlc_uri2path`).
pub fn vlc_uri2path(url: &str) -> VlcResult<String> {
    let start = url
        .find("://")
        .ok_or_else(|| VlcError::InvalidArg("missing '://' scheme separator".to_string()))?;

    let schemelen = url[..start].find('/').unwrap_or(start);
    let scheme = &url[..schemelen];

    let after_scheme = &url[start + 3..];
    let end = after_scheme.find(['?', '#']).unwrap_or(after_scheme.len());
    let raw_path = &after_scheme[..end];
    let path = vlc_uri_decode_duplicate(raw_path)?;

    if scheme.eq_ignore_ascii_case("file") {
        #[cfg(not(windows))]
        {
            if path.starts_with('/') {
                return Ok(path);
            }
            if path
                .get(..10)
                .is_some_and(|p| p.eq_ignore_ascii_case("localhost/"))
            {
                return Ok(path[9..].to_string());
            }
        }

        #[cfg(windows)]
        {
            if path.starts_with(' ') {
                return Err(VlcError::InvalidArg("file URI path cannot start with space".to_string()));
            }
            let win_path = path.replace('/', "\\");
            if let Some(local) = win_path.strip_prefix('\\') {
                return Ok(local.to_string());
            }
            if win_path
                .get(..10)
                .is_some_and(|p| p.eq_ignore_ascii_case("localhost\\"))
            {
                return Ok(win_path[10..].to_string());
            }
            if !win_path.is_empty() {
                return Ok(format!("\\\\{win_path}"));
            }
        }

        return Err(VlcError::InvalidArg("non-local file URI".to_string()));
    }

    if scheme.eq_ignore_ascii_case("fd") {
        let fd = parse_c_fd(&path)
            .ok_or_else(|| VlcError::InvalidArg("invalid file descriptor URI".to_string()))?;

        #[cfg(not(windows))]
        {
            return Ok(match fd {
                0 => "/dev/stdin".to_string(),
                1 => "/dev/stdout".to_string(),
                2 => "/dev/stderr".to_string(),
                n => format!("/dev/fd/{n}"),
            });
        }

        #[cfg(windows)]
        {
            if fd < 2 {
                return Ok("CON".to_string());
            }
            return Err(VlcError::Unsupported(
                "file descriptor URIs >= 2 are not supported on Windows".to_string(),
            ));
        }
    }

    Err(VlcError::Unsupported(format!("unsupported URI scheme '{scheme}'")))
}

/// Converts an IRI (RFC 3987 §3.1) into an ASCII URI by percent-encoding non-ASCII UTF-8 bytes.
fn vlc_iri2uri(iri: &str) -> VlcResult<String> {
    let bytes = iri.as_bytes();
    let mut non_ascii = 0usize;
    for &b in bytes {
        if b >= 128 {
            non_ascii += 1;
        }
    }
    let cap = bytes
        .len()
        .checked_add(non_ascii.checked_mul(2).ok_or(VlcError::NoMem)?)
        .ok_or(VlcError::NoMem)?;

    let mut uri = String::with_capacity(cap);
    for &b in bytes {
        if b < 128 {
            uri.push(b as char);
        } else {
            push_pct_encoded(&mut uri, b);
        }
    }
    Ok(uri)
}

fn vlc_uri_component_validate(s: &str, extras: &str) -> bool {
    let bytes = s.as_bytes();
    let extra_bytes = extras.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if is_uri_safe(c) || is_uri_subdelim(c) || extra_bytes.contains(&c) {
            i += 1;
            continue;
        }
        if c == b'%'
            && bytes.get(i + 1).copied().is_some_and(is_uri_hex)
            && bytes.get(i + 2).copied().is_some_and(is_uri_hex)
        {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

fn vlc_uri_host_validate(s: &str) -> bool {
    vlc_uri_component_validate(s, ":")
}

fn vlc_uri_path_validate(s: &str) -> bool {
    vlc_uri_component_validate(s, "/@:[]")
}

/// Converts a UTF-8 IDN to an ASCII domain name (`vlc_idna_to_ascii`).
///
/// Without external `libidn` or Win32 `IdnToAscii` FFI bindings, this matches the
/// `#else` branch in `src/text/url.c`: ASCII hostnames (including Punycode `xn--...`)
/// are accepted as-is, while non-ASCII hostnames return `VlcError::Unsupported`.
fn vlc_idna_to_ascii(idn: &str) -> VlcResult<String> {
    if idn.bytes().any(|b| b >= 0x80) {
        return Err(VlcError::Unsupported(
            "non-ASCII IDN conversion requires system IDN support".to_string(),
        ));
    }
    Ok(idn.to_string())
}

fn vlc_url_parse_inner(url: &mut VlcUrl, s: &str) -> VlcResult<()> {
    *url = VlcUrl::default();

    let buf = vlc_iri2uri(s)?;
    let mut cur = buf.as_str();
    let mut first_err: Option<VlcError> = None;

    // URI scheme
    let scheme_len = cur
        .bytes()
        .take_while(|&b| is_uri_alnum(b) || matches!(b, b'+' | b'-' | b'.'))
        .count();
    if cur.as_bytes().get(scheme_len) == Some(&b':') {
        url.protocol = Some(cur[..scheme_len].to_string());
        cur = &cur[scheme_len + 1..];
    }

    // Fragment
    if let Some(hash_pos) = cur.find('#') {
        let frag = &cur[hash_pos + 1..];
        cur = &cur[..hash_pos];
        if vlc_uri_component_validate(frag, "/?") {
            url.fragment = Some(frag.to_string());
        }
    }

    // Query parameters
    if let Some(q_pos) = cur.find('?') {
        let query = &cur[q_pos + 1..];
        cur = &cur[..q_pos];
        if !vlc_uri_component_validate(query, ":@/?") {
            return Err(VlcError::InvalidArg("invalid URI query component".to_string()));
        }
        url.option = Some(query.to_string());
    }

    // Authority
    if let Some(after_slashes) = cur.strip_prefix("//") {
        let (auth, path_part) = match after_slashes.find('/') {
            Some(slash_pos) => (&after_slashes[..slash_pos], Some(&after_slashes[slash_pos..])),
            None => (after_slashes, None),
        };
        url.path = path_part.map(str::to_string);

        // User name & optional password (last '@' splits userinfo from host[:port])
        let host_port = match auth.rfind('@') {
            Some(at_pos) => {
                let userinfo = &auth[..at_pos];
                match userinfo.find(':') {
                    Some(colon_pos) => {
                        let raw_user = &userinfo[..colon_pos];
                        let raw_pass = &userinfo[colon_pos + 1..];
                        match vlc_uri_decode_duplicate(raw_pass) {
                            Ok(p) => url.password = Some(p),
                            Err(e) => {
                                if first_err.is_none() {
                                    first_err = Some(e);
                                }
                            }
                        }
                        match vlc_uri_decode_duplicate(raw_user) {
                            Ok(u) => url.username = Some(u),
                            Err(e) => {
                                if first_err.is_none() {
                                    first_err = Some(e);
                                }
                            }
                        }
                    }
                    None => match vlc_uri_decode_duplicate(userinfo) {
                        Ok(u) => url.username = Some(u),
                        Err(e) => {
                            if first_err.is_none() {
                                first_err = Some(e);
                            }
                        }
                    },
                }
                &auth[at_pos + 1..]
            }
            None => auth,
        };

        // Host name
        let (decoded_host, port_str) = if let Some(after_lbracket) = host_port.strip_prefix('[') {
            if let Some(rbracket_rel) = after_lbracket.rfind(']') {
                let host_literal = &after_lbracket[..rbracket_rel];
                let after_host = &after_lbracket[rbracket_rel + 1..];
                let port_opt = after_host.strip_prefix(':');
                (Ok(host_literal.to_string()), port_opt)
            } else {
                // No closing ']', fall through to non-bracketed parsing
                match host_port.find(':') {
                    Some(colon_pos) => {
                        let raw_host = &host_port[..colon_pos];
                        let p = &host_port[colon_pos + 1..];
                        let h = vlc_uri_decode_duplicate(raw_host)
                            .and_then(|d| vlc_idna_to_ascii(&d));
                        (h, Some(p))
                    }
                    None => {
                        let h = vlc_uri_decode_duplicate(host_port)
                            .and_then(|d| vlc_idna_to_ascii(&d));
                        (h, None)
                    }
                }
            }
        } else {
            match host_port.find(':') {
                Some(colon_pos) => {
                    let raw_host = &host_port[..colon_pos];
                    let p = &host_port[colon_pos + 1..];
                    let h = vlc_uri_decode_duplicate(raw_host)
                        .and_then(|d| vlc_idna_to_ascii(&d));
                    (h, Some(p))
                }
                None => {
                    let h = vlc_uri_decode_duplicate(host_port)
                        .and_then(|d| vlc_idna_to_ascii(&d));
                    (h, None)
                }
            }
        };

        match decoded_host {
            Ok(h) if vlc_uri_host_validate(&h) => {
                url.host = Some(h);
            }
            Ok(_) => {
                url.host = None;
                if first_err.is_none() {
                    first_err = Some(VlcError::InvalidArg("invalid URI host".to_string()));
                }
            }
            Err(e) => {
                url.host = None;
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }

        // Port number
        if let Some(pstr) = port_str {
            if !pstr.is_empty() {
                if let Ok(port) = pstr.parse::<u32>() {
                    url.port = port;
                } else if first_err.is_none() {
                    first_err = Some(VlcError::InvalidArg("invalid URI port".to_string()));
                }
            }
        }
    } else {
        url.path = Some(cur.to_string());
    }

    match first_err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Parses a URI or IRI into `url` (`vlc_UrlParse`).
pub fn vlc_url_parse(url: &mut VlcUrl, s: &str) -> VlcResult<()> {
    let mut res = vlc_url_parse_inner(url, s);
    if let Some(path) = &url.path {
        if !vlc_uri_path_validate(path) {
            url.path = None;
            res = Err(VlcError::InvalidArg("invalid URI path".to_string()));
        }
    }
    res
}

/// C-named alias for `vlc_url_parse`.
pub fn vlc_UrlParse(url: &mut VlcUrl, s: &str) -> VlcResult<()> {
    vlc_url_parse(url, s)
}

fn vlc_uri_fixup_inner(s: &str, extras: &str) -> String {
    let bytes = s.as_bytes();
    let extra_bytes = extras.as_bytes();
    let mut encode_percent = false;
    for i in 0..bytes.len() {
        if bytes[i] == b'%'
            && !(bytes.get(i + 1).copied().is_some_and(is_uri_hex)
                && bytes.get(i + 2).copied().is_some_and(is_uri_hex))
        {
            encode_percent = true;
            break;
        }
    }

    let mut out = String::with_capacity(bytes.len());
    for &c in bytes {
        if is_uri_safe(c)
            || is_uri_subdelim(c)
            || extra_bytes.contains(&c)
            || (c == b'%' && !encode_percent)
        {
            out.push(c as char);
        } else {
            push_pct_encoded(&mut out, c);
        }
    }
    out
}

/// Parses a URI or IRI and fixes up invalid characters in its path part (`vlc_UrlParseFixup`).
pub fn vlc_url_parse_fixup(url: &mut VlcUrl, s: &str) -> VlcResult<()> {
    let res = vlc_url_parse_inner(url, s);
    const PATH_EXTRAS: &str = "/@:";

    if let Some(path) = url.path.as_deref() {
        if !vlc_uri_component_validate(path, PATH_EXTRAS) {
            let fixed = vlc_uri_fixup_inner(path, PATH_EXTRAS);
            debug_assert!(vlc_uri_path_validate(&fixed));
            url.path = Some(fixed);
        }
    }

    res
}

/// C-named alias for `vlc_url_parse_fixup`.
pub fn vlc_UrlParseFixup(url: &mut VlcUrl, s: &str) -> VlcResult<()> {
    vlc_url_parse_fixup(url, s)
}

/// Resets `url` (`vlc_UrlClean`).
pub fn vlc_url_clean(url: &mut VlcUrl) {
    *url = VlcUrl::default();
}

/// C-named alias for `vlc_url_clean`.
pub fn vlc_UrlClean(url: &mut VlcUrl) {
    vlc_url_clean(url);
}

/// Merges a relative path against a base path (RFC 3986 §5.2.3).
fn vlc_uri_merge_paths(base: Option<&str>, reference: &str) -> String {
    match base {
        None => format!("/{reference}"),
        Some(b) => match b.rfind('/') {
            Some(pos) => format!("{}{}", &b[..=pos], reference),
            None => reference.to_string(),
        },
    }
}

/// Removes dot segments from a URI path (RFC 3986 §5.2.4).
fn vlc_uri_remove_dot_segments(path: &str) -> String {
    let mut output = String::with_capacity(path.len());
    let mut rest = path;
    // Handles "/." and "/.." which become "/" in C's in-place buffer.
    let mut synthetic_root_slash = false;

    while !rest.is_empty() || synthetic_root_slash {
        if synthetic_root_slash {
            output.push('/');
            synthetic_root_slash = false;
            continue;
        }

        if let Some(after) = rest.strip_prefix("../") {
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("./") {
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("/./") {
            rest = &rest[2..]; // keeps leading '/'
            let _ = after;
            continue;
        }
        if rest == "/." {
            rest = "";
            synthetic_root_slash = true;
            continue;
        }
        if rest.starts_with("/../") {
            rest = &rest[3..]; // keeps leading '/'
            if let Some(pos) = output.rfind('/') {
                output.truncate(pos);
            } else {
                output.clear();
            }
            continue;
        }
        if rest == "/.." {
            rest = "";
            synthetic_root_slash = true;
            if let Some(pos) = output.rfind('/') {
                output.truncate(pos);
            } else {
                output.clear();
            }
            continue;
        }
        if rest == "." {
            rest = "";
            continue;
        }
        if rest == ".." {
            rest = "";
            continue;
        }

        if let Some(after) = rest.strip_prefix('/') {
            output.push('/');
            rest = after;
        }

        let seg_len = rest.find('/').unwrap_or(rest.len());
        output.push_str(&rest[..seg_len]);
        rest = &rest[seg_len..];
    }

    output
}

/// Composes a URI string from a parsed `VlcUrl` (`vlc_uri_compose`, RFC 3986 §5.3).
pub fn vlc_uri_compose(uri: &VlcUrl) -> String {
    let mut out = String::new();

    if let Some(proto) = &uri.protocol {
        out.push_str(proto);
        out.push(':');
    }

    if let Some(host) = &uri.host {
        out.push_str("//");

        if let Some(user) = &uri.username {
            out.push_str(&vlc_uri_encode(user));
            if let Some(pass) = &uri.password {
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

    if let Some(path) = &uri.path {
        out.push_str(path);
    }
    if let Some(option) = &uri.option {
        out.push('?');
        out.push_str(option);
    }
    if let Some(fragment) = &uri.fragment {
        out.push('#');
        out.push_str(fragment);
    }

    out
}

/// Resolves a URI reference relative to a base URI (`vlc_uri_resolve`, RFC 3986 §5.2.2).
pub fn vlc_uri_resolve(base: &str, reference: &str) -> VlcResult<String> {
    let mut rel_uri = VlcUrl::default();
    vlc_url_parse(&mut rel_uri, reference)?;

    if rel_uri.protocol.is_some() {
        return Ok(reference.to_string());
    }

    let mut base_uri = VlcUrl::default();
    let _ = vlc_url_parse(&mut base_uri, base);

    let mut tgt_uri = rel_uri.clone();
    tgt_uri.protocol = base_uri.protocol.clone();

    if rel_uri.host.is_none() {
        tgt_uri.username = base_uri.username;
        tgt_uri.password = base_uri.password;
        tgt_uri.host = base_uri.host;
        tgt_uri.port = base_uri.port;

        match rel_uri.path.as_deref() {
            None | Some("") => {
                tgt_uri.path = base_uri.path;
                if rel_uri.option.is_none() {
                    tgt_uri.option = base_uri.option;
                }
            }
            Some(p) if p.starts_with('/') => {}
            Some(p) => {
                tgt_uri.path = Some(vlc_uri_merge_paths(base_uri.path.as_deref(), p));
            }
        }
    }

    if let Some(path) = &mut tgt_uri.path {
        *path = vlc_uri_remove_dot_segments(path);
    }

    Ok(vlc_uri_compose(&tgt_uri))
}

fn vlc_uri_putc(out: &mut String, c: u8, extras: &[u8]) {
    if is_uri_safe(c) || is_uri_subdelim(c) || extras.contains(&c) {
        out.push(c as char);
    } else {
        push_pct_encoded(out, c);
    }
}

/// Attempts to convert a string into a syntactically valid URI (`vlc_uri_fixup`).
pub fn vlc_uri_fixup(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut encode_percent = false;

    for i in 0..bytes.len() {
        if bytes[i] == b'%'
            && !(bytes.get(i + 1).copied().is_some_and(is_uri_hex)
                && bytes.get(i + 2).copied().is_some_and(is_uri_hex))
        {
            encode_percent = true;
            break;
        }
    }

    let mut out = String::with_capacity(bytes.len());
    let mut i = 0;
    let mut absolute = false;
    let mut encode_brackets = true;

    // Handle URI scheme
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

    // Handle URI authority
    if (absolute || i == 0) && bytes.get(i..i + 2) == Some(b"//") {
        out.push_str("//");
        i += 2;
        encode_brackets = true;

        let auth_extras: &[u8] = if encode_percent { b":[]@" } else { b"%:[]@" };
        while i < bytes.len() && !matches!(bytes[i], b'/' | b'?' | b'#') {
            vlc_uri_putc(&mut out, bytes[i], auth_extras);
            i += 1;
        }
    }

    // Handle URI path and what follows
    let base_extras: &[u8] = if encode_brackets {
        b"%/?#@"
    } else {
        b"%:/?#[]@"
    };
    let extras = if encode_percent {
        &base_extras[1..]
    } else {
        base_extras
    };

    while i < bytes.len() {
        vlc_uri_putc(&mut out, bytes[i], extras);
        i += 1;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_round_trip_and_errors() {
        let raw = "hello world/a+b=100%!";
        let encoded = vlc_uri_encode(raw);
        assert_eq!(encoded, "hello%20world%2Fa%2Bb%3D100%25%21");
        let decoded = vlc_uri_decode_duplicate(&encoded).expect("valid encoding");
        assert_eq!(decoded, raw);

        let mut in_place = encoded;
        vlc_uri_decode(&mut in_place).expect("in-place decode");
        assert_eq!(in_place, raw);

        assert!(vlc_uri_decode_duplicate("%2").is_err());
        assert!(vlc_uri_decode_duplicate("%ZZ").is_err());
    }

    #[test]
    fn url_parse_compose_and_ipv6() {
        let mut u = VlcUrl::default();
        vlc_url_parse(
            &mut u,
            "https://user%20name:s%40cret@[2001:db8::1]:8443/live/stream?token=1#frag",
        )
        .expect("parse valid URL");
        assert_eq!(u.protocol.as_deref(), Some("https"));
        assert_eq!(u.username.as_deref(), Some("user name"));
        assert_eq!(u.password.as_deref(), Some("s@cret"));
        assert_eq!(u.host.as_deref(), Some("2001:db8::1"));
        assert_eq!(u.port, 8443);
        assert_eq!(u.path.as_deref(), Some("/live/stream"));
        assert_eq!(u.option.as_deref(), Some("token=1"));
        assert_eq!(u.fragment.as_deref(), Some("frag"));

        let composed = vlc_uri_compose(&u);
        assert_eq!(
            composed,
            "https://user%20name:s%40cret@[2001:db8::1]:8443/live/stream?token=1#frag"
        );
    }

    #[test]
    fn rfc3986_resolve_and_dot_segments() {
        let base = "http://a/b/c/d;p?q";
        assert_eq!(
            vlc_uri_resolve(base, "g").unwrap(),
            "http://a/b/c/g"
        );
        assert_eq!(
            vlc_uri_resolve(base, "../../../g").unwrap(),
            "http://a/g"
        );
        assert_eq!(
            vlc_uri_resolve(base, "mid/content=5/../6").unwrap(),
            "http://a/b/c/mid/6"
        );
        assert_eq!(
            vlc_uri_resolve(base, "/./g").unwrap(),
            "http://a/g"
        );
        assert_eq!(
            vlc_uri_resolve(base, "?y").unwrap(),
            "http://a/b/c/d;p?y"
        );
        assert_eq!(
            vlc_uri_resolve(base, "#s").unwrap(),
            "http://a/b/c/d;p?q#s"
        );
    }

    #[test]
    fn fixup_and_path_uri_conversions() {
        assert_eq!(
            vlc_uri_fixup("http://example.com/a b/100%"),
            "http://example.com/a%20b/100%25"
        );
        assert_eq!(
            vlc_uri_fixup("http://example.com/a%20b"),
            "http://example.com/a%20b"
        );
        assert_eq!(vlc_path2uri("-", None).unwrap(), "fd://0");

        #[cfg(windows)]
        {
            let uri = vlc_path2uri("C:\\Media\\my clip.mp4", None).unwrap();
            assert_eq!(uri, "file:///C:/Media/my%20clip.mp4");
            assert_eq!(vlc_uri2path(&uri).unwrap(), "C:\\Media\\my clip.mp4");
            assert_eq!(vlc_uri2path("fd://0").unwrap(), "CON");
        }

        #[cfg(not(windows))]
        {
            let uri = vlc_path2uri("/media/my clip.mp4", None).unwrap();
            assert_eq!(uri, "file:///media/my%20clip.mp4");
            assert_eq!(vlc_uri2path(&uri).unwrap(), "/media/my clip.mp4");
            assert_eq!(vlc_uri2path("fd://0").unwrap(), "/dev/stdin");
        }
    }
}
