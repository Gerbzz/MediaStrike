//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/validators.hpp`.
//!
//! Copyright (C) 2006-2013 the VideoLAN team
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#![allow(unused_imports)]

use std::fmt::Write as _;

use crate::prelude::*;

/// Validation state corresponding to `QValidator::State`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ValidatorState {
    /// The input is clearly invalid and cannot be made valid by further editing.
    Invalid,
    /// The input is incomplete or could become valid with additional editing.
    Intermediate,
    /// The input is valid and accepted as-is.
    Acceptable,
}

/// Abstract input validator interface corresponding to `QValidator`.
pub trait Validator {
    /// Validates `input` (and cursor position `pos`) and returns its `ValidatorState`.
    fn validate(&self, input: &mut String, pos: &mut usize) -> ValidatorState;

    /// Attempts to normalize or repair `input` into a valid form.
    fn fixup(&self, input: &mut String) {
        let _ = input;
    }
}

/// Custom URL input validator corresponding to `UrlValidator` in
/// `modules/gui/qt/util/validators.hpp`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UrlValidator;

impl UrlValidator {
    /// Creates a new `UrlValidator`.
    pub const fn new() -> Self {
        Self
    }

    /// Validates a URL string, matching `UrlValidator::validate(QString&, int&)`.
    pub fn validate(&self, input: &mut String, _pos: &mut usize) -> ValidatorState {
        if input.starts_with(' ') || input.ends_with(' ') {
            return ValidatorState::Invalid;
        }

        if input.is_empty() {
            return ValidatorState::Intermediate;
        }

        let Some((scheme, rest)) = split_valid_scheme(input) else {
            return ValidatorState::Intermediate;
        };

        if is_valid_url_remainder(scheme, rest) {
            ValidatorState::Acceptable
        } else {
            ValidatorState::Intermediate
        }
    }

    /// Repairs/normalizes a URL string in tolerant mode, matching `UrlValidator::fixup(QString&)`.
    pub fn fixup(&self, input: &mut String) {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            input.clear();
            return;
        }

        let mut out = String::with_capacity(trimmed.len());
        if let Some((scheme, rest)) = split_valid_scheme(trimmed) {
            out.push_str(&scheme.to_ascii_lowercase());
            out.push(':');
            tolerant_encode_into(rest, &mut out);
        } else {
            tolerant_encode_into(trimmed, &mut out);
        }

        *input = out;
    }
}

impl Validator for UrlValidator {
    fn validate(&self, input: &mut String, pos: &mut usize) -> ValidatorState {
        UrlValidator::validate(self, input, pos)
    }

    fn fixup(&self, input: &mut String) {
        UrlValidator::fixup(self, input);
    }
}

fn is_valid_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn split_valid_scheme(input: &str) -> Option<(&str, &str)> {
    let colon = input.find(':')?;
    let (scheme, after_colon) = input.split_at(colon);
    if !is_valid_scheme(scheme) {
        return None;
    }
    Some((scheme, &after_colon[1..]))
}

fn has_valid_percent_encoding(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len()
                || !bytes[i + 1].is_ascii_hexdigit()
                || !bytes[i + 2].is_ascii_hexdigit()
            {
                return false;
            }
            i += 3;
        } else {
            i += 1;
        }
    }
    true
}

fn is_valid_authority(authority: &str) -> bool {
    let hostport = match authority.rsplit_once('@') {
        Some((_userinfo, hp)) => hp,
        None => authority,
    };

    if hostport.is_empty() {
        return true;
    }

    if let Some(after_open) = hostport.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            return false;
        };
        let ipv6 = &after_open[..close_idx];
        if ipv6.is_empty()
            || !ipv6
                .chars()
                .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.' | '%' | '-' | '_'))
        {
            return false;
        }
        let suffix = &after_open[close_idx + 1..];
        if suffix.is_empty() {
            return true;
        }
        let Some(port_str) = suffix.strip_prefix(':') else {
            return false;
        };
        return is_valid_port(port_str);
    }

    if hostport.contains('[') || hostport.contains(']') {
        return false;
    }

    match hostport.split_once(':') {
        Some((host, port_str)) => {
            if port_str.contains(':') || host.is_empty() {
                return false;
            }
            is_valid_port(port_str)
        }
        None => true,
    }
}

fn is_valid_port(port_str: &str) -> bool {
    if port_str.is_empty() {
        return true;
    }
    port_str.chars().all(|c| c.is_ascii_digit()) && port_str.parse::<u16>().is_ok()
}

fn is_valid_url_remainder(_scheme: &str, rest: &str) -> bool {
    if rest
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"'))
    {
        return false;
    }

    if !has_valid_percent_encoding(rest) {
        return false;
    }

    if let Some(after_slashes) = rest.strip_prefix("//") {
        let auth_end = after_slashes
            .find(['/', '?', '#'])
            .unwrap_or(after_slashes.len());
        let authority = &after_slashes[..auth_end];
        if !is_valid_authority(authority) {
            return false;
        }
    }

    true
}

fn needs_tolerant_percent_encode(c: char) -> bool {
    if !c.is_ascii() || c.is_ascii_whitespace() || c.is_ascii_control() {
        return true;
    }
    matches!(c, '<' | '>' | '"' | '\\' | '^' | '`' | '{' | '|' | '}')
}

fn tolerant_encode_into(src: &str, out: &mut String) {
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            out.push('%');
            out.push((bytes[i + 1] as char).to_ascii_uppercase());
            out.push((bytes[i + 2] as char).to_ascii_uppercase());
            i += 3;
            continue;
        }

        let ch = src[i..].chars().next().expect("valid UTF-8 boundary");
        let ch_len = ch.len_utf8();
        if needs_tolerant_percent_encode(ch) {
            for &b in &bytes[i..i + ch_len] {
                let _ = write!(out, "%{b:02X}");
            }
        } else {
            out.push(ch);
        }
        i += ch_len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_whitespace_empty_and_missing_scheme() {
        let validator = UrlValidator::new();
        let mut pos = 0;

        let mut leading = String::from(" https://videolan.org");
        assert_eq!(validator.validate(&mut leading, &mut pos), ValidatorState::Invalid);

        let mut trailing = String::from("https://videolan.org ");
        assert_eq!(validator.validate(&mut trailing, &mut pos), ValidatorState::Invalid);

        let mut empty = String::new();
        assert_eq!(validator.validate(&mut empty, &mut pos), ValidatorState::Intermediate);

        let mut no_scheme = String::from("videolan.org/vlc");
        assert_eq!(validator.validate(&mut no_scheme, &mut pos), ValidatorState::Intermediate);
    }

    #[test]
    fn validates_well_formed_and_malformed_urls() {
        let validator = UrlValidator::new();
        let mut pos = 0;

        let mut http = String::from("https://www.videolan.org:443/vlc/index.html?q=1#top");
        assert_eq!(validator.validate(&mut http, &mut pos), ValidatorState::Acceptable);

        let mut ipv6 = String::from("rtsp://[::1]:8554/stream");
        assert_eq!(validator.validate(&mut ipv6, &mut pos), ValidatorState::Acceptable);

        let mut file_url = String::from("file:///home/user/movie%20name.mkv");
        assert_eq!(validator.validate(&mut file_url, &mut pos), ValidatorState::Acceptable);

        let mut bad_port = String::from("http://example.com:70000/test");
        assert_eq!(validator.validate(&mut bad_port, &mut pos), ValidatorState::Intermediate);

        let mut bad_pct = String::from("http://example.com/%ZZ");
        assert_eq!(validator.validate(&mut bad_pct, &mut pos), ValidatorState::Intermediate);

        let mut unclosed_v6 = String::from("http://[::1/stream");
        assert_eq!(validator.validate(&mut unclosed_v6, &mut pos), ValidatorState::Intermediate);
    }

    #[test]
    fn fixup_trims_lowercases_scheme_and_encodes_spaces() {
        let validator = UrlValidator::new();
        let mut pos = 0;

        let mut raw = String::from("  HTTP://example.com/my video.mp4  ");
        assert_eq!(validator.validate(&mut raw, &mut pos), ValidatorState::Invalid);

        validator.fixup(&mut raw);
        assert_eq!(raw, "http://example.com/my%20video.mp4");
        assert_eq!(validator.validate(&mut raw, &mut pos), ValidatorState::Acceptable);
    }
}
