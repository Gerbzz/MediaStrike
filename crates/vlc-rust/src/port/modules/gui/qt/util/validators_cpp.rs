//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/validators.cpp`
//! (with class declaration from `modules/gui/qt/util/validators.hpp`).
//!
//! Original C++ copyright:
//! Copyright (C) 2006-2013 the VideoLAN team
//! Licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).
//!
//! Provides `UrlValidator`, an input validator for media URLs modeled after
//! Qt's `QValidator` / `QUrl` semantics as used in the VLC Qt interface.

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Validation result mirroring `QValidator::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum ValidatorState {
    /// The string is clearly invalid and should be rejected.
    Invalid = 0,
    /// The string is a plausible prefix / partial input that may become valid.
    Intermediate = 1,
    /// The string is valid as-is.
    Acceptable = 2,
}

/// Parsing strictness mirroring `QUrl::ParsingMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UrlParsingMode {
    /// Accepts unencoded spaces/characters and lone `%`, percent-encoding them on serialization.
    #[default]
    TolerantMode,
    /// Rejects unencoded reserved/unsafe characters and malformed percent-escapes.
    StrictMode,
}

/// Lightweight pure-Rust `QUrl` representation supporting `UrlValidator` and `fixup`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedUrl {
    scheme: String,
    has_authority: bool,
    userinfo: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
    valid: bool,
    error: Option<String>,
}

impl ParsedUrl {
    /// Parses a URL string using `UrlParsingMode::TolerantMode` (Qt `QUrl(str)` default).
    pub fn new(input: &str) -> Self {
        Self::parse(input, UrlParsingMode::TolerantMode)
    }

    /// Parses a URL string according to the specified `UrlParsingMode`.
    pub fn parse(input: &str, mode: UrlParsingMode) -> Self {
        if input.is_empty() {
            return Self::invalid("empty URL");
        }
        if input.contains('\0') {
            return Self::invalid("NUL byte in URL");
        }

        // Split off scheme if `:` precedes `/`, `?`, and `#`.
        let mut scheme = String::new();
        let mut rest = input;

        let delim_pos = input.find([':', '/', '?', '#']);
        if let Some(pos) = delim_pos {
            if input.as_bytes()[pos] == b':' {
                let cand = &input[..pos];
                if !is_valid_scheme(cand) {
                    return Self::invalid("invalid URL scheme");
                }
                scheme = cand.to_ascii_lowercase();
                rest = &input[pos + 1..];
            }
        }

        // Split fragment (`#...`).
        let (before_frag, fragment) = match rest.find('#') {
            Some(idx) => {
                let raw_frag = &rest[idx + 1..];
                match normalize_component(raw_frag, ComponentKind::QueryOrFragment, mode) {
                    Ok(norm) => (&rest[..idx], Some(norm)),
                    Err(msg) => return Self::invalid(msg),
                }
            }
            None => (rest, None),
        };

        // Split query (`?...`).
        let (before_query, query) = match before_frag.find('?') {
            Some(idx) => {
                let raw_query = &before_frag[idx + 1..];
                match normalize_component(raw_query, ComponentKind::QueryOrFragment, mode) {
                    Ok(norm) => (&before_frag[..idx], Some(norm)),
                    Err(msg) => return Self::invalid(msg),
                }
            }
            None => (before_frag, None),
        };

        // Parse optional authority (`//...`) and path.
        let (has_authority, userinfo, host, port, raw_path) = if let Some(after_slashes) = before_query.strip_prefix("//") {
            let (raw_auth, raw_path) = match after_slashes.find('/') {
                Some(idx) => (&after_slashes[..idx], &after_slashes[idx..]),
                None => (after_slashes, ""),
            };

            let (userinfo, hostport) = match raw_auth.rfind('@') {
                Some(at_idx) => {
                    let raw_user = &raw_auth[..at_idx];
                    let norm_user = match normalize_component(raw_user, ComponentKind::UserInfo, mode) {
                        Ok(u) => u,
                        Err(msg) => return Self::invalid(msg),
                    };
                    (Some(norm_user), &raw_auth[at_idx + 1..])
                }
                None => (None, raw_auth),
            };

            let (parsed_host, parsed_port) = match parse_host_and_port(hostport, mode) {
                Ok(hp) => hp,
                Err(msg) => return Self::invalid(msg),
            };

            if parsed_host.is_empty() && (userinfo.is_some() || parsed_port.is_some()) {
                return Self::invalid("authority has userinfo or port with empty host");
            }

            (true, userinfo, Some(parsed_host), parsed_port, raw_path)
        } else {
            (false, None, None, None, before_query)
        };

        let path = match normalize_component(raw_path, ComponentKind::Path, mode) {
            Ok(p) => p,
            Err(msg) => return Self::invalid(msg),
        };

        Self {
            scheme,
            has_authority,
            userinfo,
            host,
            port,
            path,
            query,
            fragment,
            valid: true,
            error: None,
        }
    }

    fn invalid(reason: &str) -> Self {
        Self {
            scheme: String::new(),
            has_authority: false,
            userinfo: None,
            host: None,
            port: None,
            path: String::new(),
            query: None,
            fragment: None,
            valid: false,
            error: Some(reason.to_string()),
        }
    }

    /// Returns the lowercased scheme (empty if none was present).
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Returns the parsed host if an authority (`//...`) was present.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// Returns the parsed port, if any.
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// Returns the normalized path component.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns the normalized query component (without leading `?`).
    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    /// Returns the normalized fragment component (without leading `#`).
    pub fn fragment(&self) -> Option<&str> {
        self.fragment.as_deref()
    }

    /// Returns `true` if the URL parsed without structural errors.
    pub fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns `true` if the URL has no content.
    pub fn is_empty(&self) -> bool {
        !self.valid
            && self.scheme.is_empty()
            && !self.has_authority
            && self.path.is_empty()
            && self.query.is_none()
            && self.fragment.is_none()
    }

    /// Returns the parse error message if invalid.
    pub fn error_string(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Serializes the URL back into string form, mirroring `QUrl::toString()`.
    ///
    /// Invalid URLs serialize to an empty `String`, matching Qt's `QUrl::toString()`.
    pub fn to_url_string(&self) -> String {
        if !self.valid {
            return String::new();
        }
        let mut out = String::new();
        if !self.scheme.is_empty() {
            out.push_str(&self.scheme);
            out.push(':');
        }
        if self.has_authority {
            out.push_str("//");
            if let Some(ref ui) = self.userinfo {
                out.push_str(ui);
                out.push('@');
            }
            if let Some(ref h) = self.host {
                out.push_str(h);
            }
            if let Some(p) = self.port {
                out.push(':');
                out.push_str(&p.to_string());
            }
        }
        out.push_str(&self.path);
        if let Some(ref q) = self.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(ref f) = self.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }
}

impl fmt::Display for ParsedUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_url_string())
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
enum ComponentKind {
    UserInfo,
    Path,
    QueryOrFragment,
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut bytes = scheme.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn is_sub_delim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

fn is_pchar(b: u8) -> bool {
    is_unreserved(b) || is_sub_delim(b) || matches!(b, b':' | b'@')
}

fn is_allowed_in_component(b: u8, kind: ComponentKind) -> bool {
    match kind {
        ComponentKind::UserInfo => is_unreserved(b) || is_sub_delim(b) || b == b':',
        ComponentKind::Path => is_pchar(b) || b == b'/',
        ComponentKind::QueryOrFragment => is_pchar(b) || matches!(b, b'/' | b'?'),
    }
}

fn normalize_component(
    raw: &str,
    kind: ComponentKind,
    mode: UrlParsingMode,
) -> Result<String, &'static str> {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x20 || b == 0x7f {
            return Err("control character in URL component");
        }
        if b == b'%' {
            if i + 2 < bytes.len()
                && bytes[i + 1].is_ascii_hexdigit()
                && bytes[i + 2].is_ascii_hexdigit()
            {
                out.push('%');
                out.push((bytes[i + 1] as char).to_ascii_uppercase());
                out.push((bytes[i + 2] as char).to_ascii_uppercase());
                i += 3;
                continue;
            }
            match mode {
                UrlParsingMode::StrictMode => return Err("malformed percent-encoding"),
                UrlParsingMode::TolerantMode => {
                    out.push_str("%25");
                    i += 1;
                    continue;
                }
            }
        }
        if is_allowed_in_component(b, kind) {
            out.push(b as char);
        } else {
            match mode {
                UrlParsingMode::StrictMode => return Err("unencoded character in URL component"),
                UrlParsingMode::TolerantMode => {
                    const HEX: &[u8; 16] = b"0123456789ABCDEF";
                    out.push('%');
                    out.push(HEX[(b >> 4) as usize] as char);
                    out.push(HEX[(b & 0x0f) as usize] as char);
                }
            }
        }
        i += 1;
    }

    Ok(out)
}

fn parse_host_and_port(hostport: &str, mode: UrlParsingMode) -> Result<(String, Option<u16>), &'static str> {
    if hostport.is_empty() {
        return Ok((String::new(), None));
    }

    if let Some(after_open) = hostport.strip_prefix('[') {
        let close_idx = after_open.find(']').ok_or("unterminated IPv6 host literal")?;
        let literal = &after_open[..close_idx];
        if !is_valid_ipv6_literal(literal) {
            return Err("invalid IPv6 host literal");
        }
        let remainder = &after_open[close_idx + 1..];
        let port = if remainder.is_empty() {
            None
        } else if let Some(port_str) = remainder.strip_prefix(':') {
            parse_port_str(port_str)?
        } else {
            return Err("unexpected characters after IPv6 host literal");
        };
        return Ok((format!("[{}]", literal.to_ascii_lowercase()), port));
    }

    let (host_str, port) = match hostport.find(':') {
        Some(idx) => {
            let h = &hostport[..idx];
            let p_str = &hostport[idx + 1..];
            if p_str.contains(':') {
                return Err("multiple colons in non-bracketed host");
            }
            (h, parse_port_str(p_str)?)
        }
        None => (hostport, None),
    };

    let norm_host = normalize_reg_name(host_str, mode)?;
    Ok((norm_host, port))
}

fn is_valid_ipv6_literal(literal: &str) -> bool {
    if literal.is_empty() {
        return false;
    }
    // Accept standard IPv6 characters and optional `%zone` suffix; require at least one `:`.
    let core = match literal.split_once('%') {
        Some((addr, zone)) => {
            if zone.is_empty() || !zone.bytes().all(|b| is_unreserved(b)) {
                return false;
            }
            addr
        }
        None => literal,
    };
    core.contains(':')
        && core
            .bytes()
            .all(|b| b.is_ascii_hexdigit() || b == b':' || b == b'.')
}

fn parse_port_str(port_str: &str) -> Result<Option<u16>, &'static str> {
    if port_str.is_empty() {
        return Ok(None);
    }
    if !port_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err("non-digit in port");
    }
    let port: u16 = port_str.parse().map_err(|_| "port out of 0..=65535 range")?;
    Ok(Some(port))
}

fn normalize_reg_name(host: &str, mode: UrlParsingMode) -> Result<String, &'static str> {
    let bytes = host.as_bytes();
    let mut out = String::with_capacity(host.len());
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b < 0x20 || b == 0x7f || b == b' ' {
            return Err("invalid character in host");
        }
        if b == b'%' {
            if i + 2 < bytes.len()
                && bytes[i + 1].is_ascii_hexdigit()
                && bytes[i + 2].is_ascii_hexdigit()
            {
                out.push('%');
                out.push((bytes[i + 1] as char).to_ascii_uppercase());
                out.push((bytes[i + 2] as char).to_ascii_uppercase());
                i += 3;
                continue;
            }
            return Err("malformed percent-encoding in host");
        }
        if is_unreserved(b) || is_sub_delim(b) {
            out.push((b as char).to_ascii_lowercase());
        } else {
            match mode {
                UrlParsingMode::StrictMode => return Err("disallowed character in host"),
                UrlParsingMode::TolerantMode => {
                    if b.is_ascii() {
                        return Err("disallowed ASCII character in host");
                    }
                    const HEX: &[u8; 16] = b"0123456789ABCDEF";
                    out.push('%');
                    out.push(HEX[(b >> 4) as usize] as char);
                    out.push(HEX[(b & 0x0f) as usize] as char);
                }
            }
        }
        i += 1;
    }

    Ok(out)
}

/// Custom URL input validator ported from `UrlValidator` (`validators.hpp` / `validators.cpp`).
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct UrlValidator;

impl UrlValidator {
    /// Creates a new `UrlValidator`.
    pub const fn new() -> Self {
        Self
    }

    /// Validates `input` (and accepts cursor `pos`, matching `QValidator::validate(QString&, int&)`).
    ///
    /// Rules ported directly from `UrlValidator::validate`:
    /// - Leading or trailing `' '` returns `ValidatorState::Invalid`.
    /// - Empty string returns `ValidatorState::Intermediate`.
    /// - Missing URL scheme returns `ValidatorState::Intermediate`.
    /// - Valid URL with scheme returns `ValidatorState::Acceptable`, otherwise `ValidatorState::Intermediate`.
    pub fn validate(&self, input: &str, _pos: &mut usize) -> ValidatorState {
        if input.starts_with(' ') || input.ends_with(' ') {
            return ValidatorState::Invalid;
        }

        if input.is_empty() {
            return ValidatorState::Intermediate;
        }

        let url = ParsedUrl::new(input);
        if url.scheme().is_empty() {
            return ValidatorState::Intermediate;
        }

        if url.is_valid() {
            ValidatorState::Acceptable
        } else {
            ValidatorState::Intermediate
        }
    }

    /// Convenience wrapper around [`Self::validate`] when cursor position is not needed.
    pub fn validate_str(&self, input: &str) -> ValidatorState {
        let mut pos = 0;
        self.validate(input, &mut pos)
    }

    /// Trims surrounding whitespace and normalizes the URL in `TolerantMode`,
    /// mirroring `UrlValidator::fixup(QString& input) const`.
    pub fn fixup(&self, input: &mut String) {
        let trimmed = input.trim();
        let fixed = ParsedUrl::parse(trimmed, UrlParsingMode::TolerantMode);
        *input = fixed.to_url_string();
    }

    /// Validates and returns the parsed URL or a [`VlcError::InvalidArg`] on failure.
    pub fn parse_acceptable(&self, input: &str) -> VlcResult<ParsedUrl> {
        if input.starts_with(' ') || input.ends_with(' ') {
            return Err(VlcError::InvalidArg(
                "URL must not start or end with spaces".to_string(),
            ));
        }
        if input.is_empty() {
            return Err(VlcError::InvalidArg("URL is empty".to_string()));
        }
        let url = ParsedUrl::new(input);
        if url.scheme().is_empty() {
            return Err(VlcError::InvalidArg("URL is missing a scheme".to_string()));
        }
        if !url.is_valid() {
            return Err(VlcError::InvalidArg(
                url.error_string().unwrap_or("invalid URL").to_string(),
            ));
        }
        Ok(url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_whitespace_and_empty_states() {
        let v = UrlValidator::new();
        let mut pos = 0;

        assert_eq!(v.validate(" http://example.com", &mut pos), ValidatorState::Invalid);
        assert_eq!(v.validate("http://example.com ", &mut pos), ValidatorState::Invalid);
        assert_eq!(v.validate(" ", &mut pos), ValidatorState::Invalid);
        assert_eq!(v.validate("", &mut pos), ValidatorState::Intermediate);
    }

    #[test]
    fn validate_scheme_and_url_validity() {
        let v = UrlValidator::new();

        assert_eq!(v.validate_str("example.com/video.mkv"), ValidatorState::Intermediate);
        assert_eq!(v.validate_str("rtsp://192.168.1.10:554/stream"), ValidatorState::Acceptable);
        assert_eq!(v.validate_str("udp://@239.255.1.1:1234"), ValidatorState::Acceptable);
        assert_eq!(v.validate_str("http://[::1]:8080/live"), ValidatorState::Acceptable);
        assert_eq!(v.validate_str("http://[::1"), ValidatorState::Intermediate);
        assert_eq!(v.validate_str("http://example.com:99999"), ValidatorState::Intermediate);
    }

    #[test]
    fn fixup_trims_and_normalizes_tolerant_mode() {
        let v = UrlValidator::new();

        let mut s = "  HTTP://Example.COM/my media/file%2.mkv?q=a b#frag  ".to_string();
        v.fixup(&mut s);
        assert_eq!(
            s,
            "http://example.com/my%20media/file%252.mkv?q=a%20b#frag"
        );
        assert_eq!(v.validate_str(&s), ValidatorState::Acceptable);

        let mut empty = "   ".to_string();
        v.fixup(&mut empty);
        assert_eq!(empty, "");
    }

    #[test]
    fn parse_acceptable_returns_vlc_result() {
        let v = UrlValidator::new();
        let ok = v.parse_acceptable("file:///tmp/sample.mp4").unwrap();
        assert_eq!(ok.scheme(), "file");
        assert_eq!(ok.host(), Some(""));
        assert_eq!(ok.path(), "/tmp/sample.mp4");

        assert!(matches!(v.parse_acceptable("no-scheme"), Err(VlcError::InvalidArg(_))));
    }
}
