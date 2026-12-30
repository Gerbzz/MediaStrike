//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/TemplatedUri.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/dash/mpd/TemplatedUri.hpp`
//! - Copyright (C) 2010 - 2014 VideoLAN and VLC Authors, 2018 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// DASH template token kind (`dash::mpd::TemplatedUri::Token::tokentype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TokenType {
    #[default]
    Escape,
    Time,
    Bandwidth,
    Representation,
    Number,
}

impl TokenType {
    /// Upstream enum alias for `TOKEN_ESCAPE`.
    pub const TOKEN_ESCAPE: Self = Self::Escape;
    /// Upstream enum alias for `TOKEN_TIME`.
    pub const TOKEN_TIME: Self = Self::Time;
    /// Upstream enum alias for `TOKEN_BANDWIDTH`.
    pub const TOKEN_BANDWIDTH: Self = Self::Bandwidth;
    /// Upstream enum alias for `TOKEN_REPRESENTATION`.
    pub const TOKEN_REPRESENTATION: Self = Self::Representation;
    /// Upstream enum alias for `TOKEN_NUMBER`.
    pub const TOKEN_NUMBER: Self = Self::Number;
}

/// Parsed DASH URI template token (`dash::mpd::TemplatedUri::Token`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Token {
    pub token_type: TokenType,
    pub full_length: usize,
    pub width: i32,
}

impl Default for Token {
    fn default() -> Self {
        Self {
            token_type: TokenType::Escape,
            full_length: 0,
            width: -1,
        }
    }
}

impl Token {
    /// Creates a new `Token`.
    pub const fn new(token_type: TokenType, full_length: usize, width: i32) -> Self {
        Self {
            token_type,
            full_length,
            width,
        }
    }
}

/// Replacement payload for a DASH URI template token (`dash::mpd::TemplatedUri::TokenReplacement`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TokenReplacement {
    pub value: u64,
    pub str: String,
}

impl TokenReplacement {
    /// Creates a numeric token replacement (`$Time$`, `$Bandwidth$`, `$Number$`).
    pub fn from_value(value: u64) -> Self {
        Self {
            value,
            str: String::new(),
        }
    }

    /// Creates a string token replacement (`$RepresentationID$`).
    pub fn from_str(s: impl Into<String>) -> Self {
        Self {
            value: 0,
            str: s.into(),
        }
    }
}

/// Parser and replacer for ISO/IEC 23009-1 DASH `SegmentTemplate` URI tokens
/// (`dash::mpd::TemplatedUri`).
#[derive(Debug, Copy, Clone, Default)]
pub struct TemplatedUri;

impl TemplatedUri {
    /// Checks whether `uri` has a valid DASH template token starting at byte offset `pos`,
    /// populating `token` on success.
    pub fn is_dash_token(uri: &str, pos: usize, token: &mut Token) -> bool {
        let bytes = uri.as_bytes();
        if pos >= bytes.len() {
            return false;
        }
        let remain = bytes.len() - pos;
        if remain < 2 || bytes[pos] != b'$' {
            return false;
        }

        if bytes[pos + 1] == b'$' {
            token.token_type = TokenType::Escape;
            token.full_length = 2;
            token.width = -1;
            return true;
        }

        const CANDIDATES: [(&str, bool, TokenType); 4] = [
            ("RepresentationID", false, TokenType::Representation),
            ("Time", true, TokenType::Time),
            ("Number", true, TokenType::Number),
            ("Bandwidth", true, TokenType::Bandwidth),
        ];

        for &(name, allow_format, kind) in &CANDIDATES {
            if let Some((full_length, width)) = compare_token(bytes, pos, name.as_bytes(), allow_format) {
                token.token_type = kind;
                token.full_length = full_length;
                token.width = width;
                return true;
            }
        }

        false
    }

    /// Replaces the DASH template token at byte offset `pos` in `uri` using `repl`.
    ///
    /// Returns `Some(inserted_byte_len)` on success (number of bytes to advance past the
    /// replacement), or `None` if `pos` / `token.full_length` is out of bounds.
    pub fn replace_dash_token(
        uri: &mut String,
        pos: usize,
        token: &Token,
        repl: &TokenReplacement,
    ) -> Option<usize> {
        match token.token_type {
            TokenType::Time | TokenType::Bandwidth | TokenType::Number => {
                let end = pos.checked_add(token.full_length)?;
                if end > uri.len() || !uri.is_char_boundary(pos) || !uri.is_char_boundary(end) {
                    return None;
                }
                let formatted = format_value(repl.value, token.width);
                let len = formatted.len();
                uri.replace_range(pos..end, &formatted);
                Some(len)
            }
            TokenType::Representation => {
                let end = pos.checked_add(token.full_length)?;
                if end > uri.len() || !uri.is_char_boundary(pos) || !uri.is_char_boundary(end) {
                    return None;
                }
                uri.replace_range(pos..end, &repl.str);
                Some(repl.str.len())
            }
            TokenType::Escape => {
                let end = pos.checked_add(1)?;
                if end > uri.len() || !uri.is_char_boundary(pos) || !uri.is_char_boundary(end) {
                    return None;
                }
                uri.remove(pos);
                Some(1)
            }
        }
    }
}

/// Checks if `bytes[pos]` is a token terminator (`$` or `%[width]d$`) and returns
/// `(end_dollar_index, format_width)`.
fn token_end(bytes: &[u8], pos: usize, format_string: bool) -> Option<(usize, i32)> {
    if pos >= bytes.len() {
        return None;
    }
    let remain = bytes.len() - pos;
    if bytes[pos] == b'$' {
        return Some((pos, -1));
    }
    if format_string && bytes[pos] == b'%' && remain >= 3 {
        let rel_end = bytes[pos + 1..].iter().position(|&b| b == b'$')?;
        let fmt_end = pos + 1 + rel_end;
        let spec = &bytes[pos + 1..fmt_end];
        if spec.is_empty() || spec[spec.len() - 1] != b'd' {
            return None;
        }
        let digits = &spec[..spec.len() - 1];
        if !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        let width = if digits.is_empty() {
            1
        } else {
            let digits_str = std::str::from_utf8(digits).ok()?;
            digits_str.parse::<i32>().ok()?
        };
        return Some((fmt_end, width));
    }
    None
}

/// Matches `name` at `bytes[pos + 1..]` followed by a valid token terminator.
fn compare_token(
    bytes: &[u8],
    pos: usize,
    name: &[u8],
    format_string: bool,
) -> Option<(usize, i32)> {
    let after_name = pos.checked_add(1)?.checked_add(name.len())?;
    if after_name >= bytes.len() {
        return None;
    }
    if &bytes[pos + 1..after_name] != name {
        return None;
    }
    let (end, width) = token_end(bytes, after_name, format_string)?;
    let full_length = 1 + end - pos;
    Some((full_length, width))
}

fn format_value(value: u64, width: i32) -> String {
    if width > 0 {
        format!("{:0width$}", value, width = width as usize)
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_token_types_and_formats() {
        let mut tok = Token::default();

        assert!(TemplatedUri::is_dash_token("$$foo", 0, &mut tok));
        assert_eq!(tok, Token::new(TokenType::Escape, 2, -1));

        assert!(TemplatedUri::is_dash_token("$RepresentationID$.m4s", 0, &mut tok));
        assert_eq!(tok, Token::new(TokenType::Representation, 18, -1));

        assert!(TemplatedUri::is_dash_token("seg-$Number%05d$.m4s", 4, &mut tok));
        assert_eq!(tok, Token::new(TokenType::Number, 12, 5));

        assert!(TemplatedUri::is_dash_token("$Time%d$", 0, &mut tok));
        assert_eq!(tok, Token::new(TokenType::Time, 8, 1));

        assert!(TemplatedUri::is_dash_token("$Bandwidth$", 0, &mut tok));
        assert_eq!(tok, Token::new(TokenType::Bandwidth, 11, -1));
    }

    #[test]
    fn rejects_invalid_tokens_and_formats() {
        let mut tok = Token::default();

        assert!(!TemplatedUri::is_dash_token("$RepresentationID%05d$", 0, &mut tok));
        assert!(!TemplatedUri::is_dash_token("$Number%05x$", 0, &mut tok));
        assert!(!TemplatedUri::is_dash_token("$Number%-5d$", 0, &mut tok));
        assert!(!TemplatedUri::is_dash_token("$Unknown$", 0, &mut tok));
        assert!(!TemplatedUri::is_dash_token("$", 0, &mut tok));
        assert!(!TemplatedUri::is_dash_token("abc", 10, &mut tok));
    }

    #[test]
    fn replaces_tokens_and_escapes_in_place() {
        let mut uri = String::from("$$/$RepresentationID$/seg-$Number%04d$-$Time$-$Bandwidth$.m4s");
        let mut pos = 0;
        let mut tok = Token::default();

        while pos < uri.len() {
            if TemplatedUri::is_dash_token(&uri, pos, &mut tok) {
                let repl = match tok.token_type {
                    TokenType::Representation => TokenReplacement::from_str("video_1080p"),
                    TokenType::Number => TokenReplacement::from_value(42),
                    TokenType::Time => TokenReplacement::from_value(90000),
                    TokenType::Bandwidth => TokenReplacement::from_value(5000000),
                    TokenType::Escape => TokenReplacement::default(),
                };
                let advance = TemplatedUri::replace_dash_token(&mut uri, pos, &tok, &repl).unwrap();
                pos += advance;
            } else {
                pos += 1;
            }
        }

        assert_eq!(uri, "$/video_1080p/seg-0042-90000-5000000.m4s");
    }

    #[test]
    fn replace_out_of_bounds_returns_none() {
        let mut uri = String::from("$Time$");
        let tok = Token::new(TokenType::Time, 100, -1);
        let repl = TokenReplacement::from_value(1);
        assert_eq!(TemplatedUri::replace_dash_token(&mut uri, 0, &tok, &repl), None);
        assert_eq!(uri, "$Time$");
    }
}
