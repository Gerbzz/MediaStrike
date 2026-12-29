//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/playlist/TemplatedUri.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/test/playlist/TemplatedUri.cpp` (originally `dashuri.cpp`)
//! - Copyright (C) 2018 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   matching upstream VLC `modules/demux/adaptive/test/playlist/TemplatedUri.cpp` and
//!   `modules/demux/dash/mpd/TemplatedUri.{hpp,cpp}`.

use crate::prelude::*;

/// DASH URI template token kind (`dash::mpd::TemplatedUri::Token::tokentype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TokenType {
    /// Escaped literal `$$` -> `$`.
    #[default]
    Escape,
    /// `$Time$` or `$Time%[n]d$`.
    Time,
    /// `$Bandwidth$` or `$Bandwidth%[n]d$`.
    Bandwidth,
    /// `$RepresentationID$`.
    Representation,
    /// `$Number$` or `$Number%[n]d$`.
    Number,
}

/// Parsed DASH template token (`dash::mpd::TemplatedUri::Token`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Token {
    pub token_type: TokenType,
    pub full_length: usize,
    pub width: i32,
}

/// Replacement payload for a parsed DASH token (`dash::mpd::TemplatedUri::TokenReplacement`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TokenReplacement {
    pub value: u64,
    pub str_val: String,
}

/// Self-contained DASH templated URI parser and token replacer (`dash::mpd::TemplatedUri`).
#[derive(Debug, Copy, Clone, Default)]
pub struct TemplatedUri;

impl TemplatedUri {
    /// Checks whether `s` at byte offset `pos` starts a valid DASH template token,
    /// populating `token` on success.
    pub fn is_dash_token(s: &str, pos: usize, token: &mut Token) -> bool {
        if pos >= s.len() || !s.is_char_boundary(pos) {
            return false;
        }
        let remain = s.len() - pos;
        let bytes = s.as_bytes();
        if remain < 2 || bytes[pos] != b'$' {
            return false;
        }

        if bytes[pos + 1] == b'$' {
            token.token_type = TokenType::Escape;
            token.full_length = 2;
            token.width = -1;
            return true;
        }

        if let Some((full_length, width)) = compare_token(s, pos, "RepresentationID", false) {
            token.token_type = TokenType::Representation;
            token.full_length = full_length;
            token.width = width;
            return true;
        }
        if let Some((full_length, width)) = compare_token(s, pos, "Time", true) {
            token.token_type = TokenType::Time;
            token.full_length = full_length;
            token.width = width;
            return true;
        }
        if let Some((full_length, width)) = compare_token(s, pos, "Number", true) {
            token.token_type = TokenType::Number;
            token.full_length = full_length;
            token.width = width;
            return true;
        }
        if let Some((full_length, width)) = compare_token(s, pos, "Bandwidth", true) {
            token.token_type = TokenType::Bandwidth;
            token.full_length = full_length;
            token.width = width;
            return true;
        }

        false
    }

    /// Replaces `token` at byte offset `pos` in `s` using `repl`, returning the
    /// byte length of the substituted text (or `None` if bounds are invalid).
    pub fn replace_dash_token(
        s: &mut String,
        pos: usize,
        token: &Token,
        repl: &TokenReplacement,
    ) -> Option<usize> {
        let end = pos.checked_add(token.full_length)?;
        if end > s.len() || !s.is_char_boundary(pos) || !s.is_char_boundary(end) {
            return None;
        }

        match token.token_type {
            TokenType::Time | TokenType::Bandwidth | TokenType::Number => {
                let formatted = format_value(repl.value, token.width);
                let len = formatted.len();
                s.replace_range(pos..end, &formatted);
                Some(len)
            }
            TokenType::Representation => {
                let len = repl.str_val.len();
                s.replace_range(pos..end, &repl.str_val);
                Some(len)
            }
            TokenType::Escape => {
                if token.full_length < 1 {
                    return None;
                }
                s.replace_range(pos..pos + 1, "");
                Some(1)
            }
        }
    }
}

/// Checks if `s[pos..]` is a token terminator (`$` or optional `%[n]d$`).
fn token_end(s: &str, pos: usize, format_string: bool) -> Option<(usize, i32)> {
    if pos >= s.len() || !s.is_char_boundary(pos) {
        return None;
    }
    let remain = s.len() - pos;
    let bytes = s.as_bytes();

    if bytes[pos] == b'$' {
        return Some((pos, -1));
    }

    if format_string && bytes[pos] == b'%' && remain >= 3 {
        let rel_end = s[pos + 1..].find('$')?;
        let fmt_end = pos + 1 + rel_end;
        let spec = &s[pos + 1..fmt_end];
        let digit_count = spec.bytes().take_while(|b| b.is_ascii_digit()).count();
        let width = if digit_count > 0 {
            spec[..digit_count].parse::<i32>().ok()?
        } else {
            1
        };
        if !spec[digit_count..].starts_with('d') {
            return None;
        }
        return Some((fmt_end, width));
    }

    None
}

/// Matches `$<token>` at `pos` followed by a valid token terminator.
fn compare_token(s: &str, pos: usize, token: &str, format_string: bool) -> Option<(usize, i32)> {
    let after_name = pos.checked_add(1)?.checked_add(token.len())?;
    if after_name >= s.len() {
        return None;
    }
    if !s.is_char_boundary(pos + 1) || !s[pos + 1..].starts_with(token) {
        return None;
    }
    let (end, width) = token_end(s, after_name, format_string)?;
    let full_length = 1 + end - pos;
    Some((full_length, width))
}

/// Formats a numeric replacement value with zero-padding to `width` (without truncating).
fn format_value(value: u64, width: i32) -> String {
    if width > 0 {
        format!("{:0width$}", value, width = width as usize)
    } else {
        value.to_string()
    }
}

/// Single test vector entry from upstream `dataset[]` in `TemplatedUri.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TemplatedUriTestCase {
    pub src: &'static str,
    pub dst: &'static str,
    pub str_val: Option<&'static str>,
    pub val: u32,
}

/// Upstream `dataset[]` test vectors from `modules/demux/adaptive/test/playlist/TemplatedUri.cpp`.
pub const TEMPLATED_URI_DATASET: &[TemplatedUriTestCase] = &[
    TemplatedUriTestCase {
        src: "",
        dst: "",
        str_val: None,
        val: 0,
    },
    TemplatedUriTestCase {
        src: "$",
        dst: "$",
        str_val: None,
        val: 0,
    },
    TemplatedUriTestCase {
        src: "/Num$$ber.m4v",
        dst: "/Num$ber.m4v",
        str_val: None,
        val: 0,
    },
    TemplatedUriTestCase {
        src: "/$Number$.m4v",
        dst: "/123.m4v",
        str_val: None,
        val: 123,
    },
    TemplatedUriTestCase {
        src: "/$$$Number$.m4v",
        dst: "/$456789123.m4v",
        str_val: None,
        val: 456_789_123,
    },
    TemplatedUriTestCase {
        src: "$Number%d$",
        dst: "123",
        str_val: None,
        val: 123,
    },
    TemplatedUriTestCase {
        src: "/$Number%5d$.m4v",
        dst: "/00001.m4v",
        str_val: None,
        val: 1,
    },
    TemplatedUriTestCase {
        src: "/$Number%2d$.m4v",
        dst: "/123456.m4v",
        str_val: None,
        val: 123_456, // Must not truncate
    },
    TemplatedUriTestCase {
        src: "/$RepresentationID$.m4v",
        dst: "/foobar.m4v",
        str_val: Some("foobar"),
        val: 0,
    },
    TemplatedUriTestCase {
        src: "/$RepresentationID$.m4v",
        dst: "/$Time$.m4v",
        str_val: Some("$Time$"),
        val: 0,
    },
    TemplatedUriTestCase {
        src: "$RepresentationID$/$Number$$Time$$$",
        dst: "id/123123$",
        str_val: Some("id"),
        val: 123, // Must not truncate
    },
];

/// Runs the upstream `TemplatedUri_test()` suite across all `TEMPLATED_URI_DATASET` vectors.
pub fn templated_uri_test() -> VlcResult<()> {
    for (idx, case) in TEMPLATED_URI_DATASET.iter().enumerate() {
        let mut s = case.src.to_string();
        let mut pos: usize = 0;

        while pos < s.len() {
            let mut token = Token::default();
            if s.as_bytes()[pos] == b'$' && TemplatedUri::is_dash_token(&s, pos, &mut token) {
                let mut repl = TokenReplacement::default();
                match token.token_type {
                    TokenType::Time | TokenType::Bandwidth | TokenType::Number => {
                        repl.value = u64::from(case.val);
                    }
                    TokenType::Representation => {
                        let rep_str = case.str_val.ok_or_else(|| {
                            VlcError::Generic(format!(
                                "TemplatedUri_test case {idx}: missing RepresentationID string"
                            ))
                        })?;
                        repl.str_val = rep_str.to_string();
                    }
                    TokenType::Escape => {}
                }

                let new_len = TemplatedUri::replace_dash_token(&mut s, pos, &token, &repl)
                    .ok_or_else(|| {
                        VlcError::Generic(format!(
                            "TemplatedUri_test case {idx}: ReplaceDASHToken failed at {pos}"
                        ))
                    })?;
                pos += new_len;
            } else {
                let step = s[pos..].chars().next().map_or(1, char::len_utf8);
                pos += step;
            }
        }

        if s != case.dst {
            return Err(VlcError::Generic(format!(
                "TemplatedUri_test case {idx} mismatch: expected {:?}, got {:?}",
                case.dst, s
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_dataset() {
        templated_uri_test().expect("all 11 upstream TemplatedUri dataset vectors must pass");
    }

    #[test]
    fn test_bandwidth_and_time_formatting() {
        let cases = [
            ("bw=$Bandwidth%04d$&t=$Time$", 42u64, 9000u64, "bw=0042&t=9000"),
            ("$Bandwidth%3d$", 12345u64, 0u64, "12345"),
            ("$Time%d$", 0u64, 7u64, "7"),
        ];

        for (tmpl, bw, time, expected) in cases {
            let mut s = tmpl.to_string();
            let mut pos = 0;
            while pos < s.len() {
                let mut token = Token::default();
                if s.as_bytes()[pos] == b'$' && TemplatedUri::is_dash_token(&s, pos, &mut token) {
                    let repl = TokenReplacement {
                        value: match token.token_type {
                            TokenType::Bandwidth => bw,
                            TokenType::Time => time,
                            _ => 0,
                        },
                        str_val: String::new(),
                    };
                    let adv = TemplatedUri::replace_dash_token(&mut s, pos, &token, &repl)
                        .expect("valid token replacement");
                    pos += adv;
                } else {
                    pos += s[pos..].chars().next().map_or(1, char::len_utf8);
                }
            }
            assert_eq!(s, expected);
        }
    }

    #[test]
    fn test_invalid_and_unclosed_tokens() {
        let mut token = Token::default();
        assert!(!TemplatedUri::is_dash_token("$", 0, &mut token));
        assert!(!TemplatedUri::is_dash_token("$Unknown$", 0, &mut token));
        assert!(!TemplatedUri::is_dash_token("$Number", 0, &mut token));
        assert!(!TemplatedUri::is_dash_token("$Number%5d", 0, &mut token));
        assert!(!TemplatedUri::is_dash_token("$Number%x$", 0, &mut token));
        assert!(!TemplatedUri::is_dash_token(
            "$RepresentationID%5d$",
            0,
            &mut token
        ));

        assert!(TemplatedUri::is_dash_token("$Number%d$", 0, &mut token));
        assert_eq!(token.token_type, TokenType::Number);
        assert_eq!(token.width, 1);
        assert_eq!(token.full_length, 10);
    }

    #[test]
    fn test_utf8_and_bounds_safety() {
        let mut s = "/café/$$$$/$Number%3d$.m4s".to_string();
        let mut pos = 0;
        while pos < s.len() {
            let mut token = Token::default();
            if s.as_bytes()[pos] == b'$' && TemplatedUri::is_dash_token(&s, pos, &mut token) {
                let repl = TokenReplacement {
                    value: 7,
                    str_val: String::new(),
                };
                pos += TemplatedUri::replace_dash_token(&mut s, pos, &token, &repl).unwrap();
            } else {
                pos += s[pos..].chars().next().map_or(1, char::len_utf8);
            }
        }
        assert_eq!(s, "/café/$$/007.m4s");

        let bad_token = Token {
            token_type: TokenType::Number,
            full_length: 99,
            width: 1,
        };
        assert_eq!(
            TemplatedUri::replace_dash_token(&mut s, 0, &bad_token, &TokenReplacement::default()),
            None
        );
    }
}
