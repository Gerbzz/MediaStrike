//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/TemplatedUri.cpp`
//! (with declarations from `modules/demux/dash/mpd/TemplatedUri.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2010 - 2014 VideoLAN and VLC Authors
//! -               2018        VideoLabs
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Kind of DASH `SegmentTemplate` URI substitution token.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TokenType {
    /// Escaped literal dollar sign (`$$`).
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

/// Parsed DASH URI template token.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Token {
    /// Token category.
    pub token_type: TokenType,
    /// Total byte length of the token in the source template (including both `$` delimiters).
    pub fulllength: usize,
    /// Zero-pad field width (`-1` when no `%[n]d` format suffix is present, `1` for `%d`).
    pub width: i32,
}

impl Default for Token {
    fn default() -> Self {
        Self {
            token_type: TokenType::Escape,
            fulllength: 0,
            width: -1,
        }
    }
}

/// Replacement payload passed to [`TemplatedUri::replace_dash_token`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TokenReplacement {
    /// Numeric value used for `Time`, `Bandwidth`, and `Number` tokens.
    pub value: u64,
    /// String value used for `Representation` tokens.
    pub str: String,
}

/// DASH URI template token parser and replacer (`dash::mpd::TemplatedUri`).
pub struct TemplatedUri;

/// Checks if the current position is a token end, including `%[n]d` format string tokens.
/// Returns `Some((end_dollar_pos, format_width))` on match.
fn token_end(s: &str, pos: usize, formatstring: bool) -> Option<(usize, i32)> {
    let remain = s.len().checked_sub(pos)?;
    if remain < 1 {
        return None;
    }

    let bytes = s.as_bytes();
    if bytes[pos] == b'$' {
        return Some((pos, -1));
    }

    if formatstring && bytes[pos] == b'%' && remain >= 3 {
        // Parse `%[n]d` format string up to the closing `$`.
        let rel_end = bytes[pos + 1..].iter().position(|&b| b == b'$')?;
        let fmtend = pos + 1 + rel_end;
        let sub = &s[pos + 1..fmtend];
        let sub_bytes = sub.as_bytes();

        let mut digit_end = 0;
        while digit_end < sub_bytes.len() && sub_bytes[digit_end].is_ascii_digit() {
            digit_end += 1;
        }

        // `%d` defaults to width = 1; `%[n]d` parses `n` in C locale decimal.
        let formatwidth = if digit_end > 0 {
            sub[..digit_end].parse::<i32>().ok()?
        } else {
            1
        };

        if sub_bytes.get(digit_end) != Some(&b'd') {
            return None;
        }

        return Some((fmtend, formatwidth));
    }

    None
}

/// Compares a candidate token name starting at `pos + 1` and validates its closing delimiter.
/// Returns `Some((fulllength, width))` on match.
fn compare_token(
    s: &str,
    pos: usize,
    token: &str,
    formatstring: bool,
) -> Option<(usize, i32)> {
    let start = pos.checked_add(1)?;
    let after_token = start.checked_add(token.len())?;
    if after_token >= s.len() {
        return None;
    }

    if s.as_bytes().get(start..after_token) != Some(token.as_bytes()) {
        return None;
    }

    let (end, width) = token_end(s, after_token, formatstring)?;
    let fulllength = 1 + end - pos;
    Some((fulllength, width))
}

/// Formats a `u64` value with optional zero-padded minimum width in C locale.
fn format_value(value: u64, width: i32) -> String {
    if width > 0 {
        let w = width as usize;
        format!("{value:0>w$}")
    } else {
        value.to_string()
    }
}

impl TemplatedUri {
    /// Checks whether `s` at byte index `pos` starts a valid DASH template token.
    pub fn is_dash_token(s: &str, pos: usize) -> Option<Token> {
        let remain = s.len().checked_sub(pos)?;
        let bytes = s.as_bytes();
        if remain < 2 || bytes[pos] != b'$' {
            return None;
        }

        if bytes[pos + 1] == b'$' {
            return Some(Token {
                token_type: TokenType::Escape,
                fulllength: 2,
                width: -1,
            });
        }

        if let Some((fulllength, width)) = compare_token(s, pos, "RepresentationID", false) {
            return Some(Token {
                token_type: TokenType::Representation,
                fulllength,
                width,
            });
        }

        if let Some((fulllength, width)) = compare_token(s, pos, "Time", true) {
            return Some(Token {
                token_type: TokenType::Time,
                fulllength,
                width,
            });
        }

        if let Some((fulllength, width)) = compare_token(s, pos, "Number", true) {
            return Some(Token {
                token_type: TokenType::Number,
                fulllength,
                width,
            });
        }

        if let Some((fulllength, width)) = compare_token(s, pos, "Bandwidth", true) {
            return Some(Token {
                token_type: TokenType::Bandwidth,
                fulllength,
                width,
            });
        }

        None
    }

    /// Out-parameter variant matching `TemplatedUri::IsDASHToken(str, pos, token)`.
    pub fn is_dash_token_into(s: &str, pos: usize, token: &mut Token) -> bool {
        if let Some(parsed) = Self::is_dash_token(s, pos) {
            *token = parsed;
            true
        } else {
            false
        }
    }

    /// Replaces the DASH token at byte index `pos` in `s` using `repl`.
    /// Returns the byte length of the inserted replacement (`1` for `Escape`),
    /// or `None` if the token range is invalid.
    pub fn replace_dash_token(
        s: &mut String,
        pos: usize,
        token: &Token,
        repl: &TokenReplacement,
    ) -> Option<usize> {
        match token.token_type {
            TokenType::Time | TokenType::Bandwidth | TokenType::Number => {
                let end = pos.checked_add(token.fulllength)?;
                if end > s.len() || !s.is_char_boundary(pos) || !s.is_char_boundary(end) {
                    return None;
                }
                let newstr = format_value(repl.value, token.width);
                let len = newstr.len();
                s.replace_range(pos..end, &newstr);
                Some(len)
            }
            TokenType::Representation => {
                let end = pos.checked_add(token.fulllength)?;
                if end > s.len() || !s.is_char_boundary(pos) || !s.is_char_boundary(end) {
                    return None;
                }
                let len = repl.str.len();
                s.replace_range(pos..end, &repl.str);
                Some(len)
            }
            TokenType::Escape => {
                let end = pos.checked_add(1)?;
                if end > s.len() || !s.is_char_boundary(pos) || !s.is_char_boundary(end) {
                    return None;
                }
                s.replace_range(pos..end, "");
                Some(1)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_and_representation_tokens() {
        let mut s = String::from("$$/$RepresentationID$/seg");
        let esc = TemplatedUri::is_dash_token(&s, 0).expect("expected escape token");
        assert_eq!(esc.token_type, TokenType::Escape);
        assert_eq!(esc.fulllength, 2);
        assert_eq!(esc.width, -1);

        let adv = TemplatedUri::replace_dash_token(&mut s, 0, &esc, &TokenReplacement::default());
        assert_eq!(adv, Some(1));
        assert_eq!(s, "$/$RepresentationID$/seg");

        let rep = TemplatedUri::is_dash_token(&s, 2).expect("expected RepresentationID token");
        assert_eq!(rep.token_type, TokenType::Representation);
        assert_eq!(rep.fulllength, 18);
        assert_eq!(rep.width, -1);

        let repl = TokenReplacement {
            value: 0,
            str: String::from("video_1080p"),
        };
        let adv_rep = TemplatedUri::replace_dash_token(&mut s, 2, &rep, &repl);
        assert_eq!(adv_rep, Some(11));
        assert_eq!(s, "$/video_1080p/seg");

        // RepresentationID does not accept format strings.
        assert!(TemplatedUri::is_dash_token("$RepresentationID%05d$", 0).is_none());
    }

    #[test]
    fn test_numeric_tokens_and_width_formatting() {
        let mut uri = String::from("$Number%05d$-$Time%d$-$Bandwidth%03d$-$Number%0d$-$Time$");

        let tok_num = TemplatedUri::is_dash_token(&uri, 0).unwrap();
        assert_eq!(tok_num.token_type, TokenType::Number);
        assert_eq!(tok_num.width, 5);
        let len1 = TemplatedUri::replace_dash_token(
            &mut uri,
            0,
            &tok_num,
            &TokenReplacement {
                value: 42,
                str: String::new(),
            },
        )
        .unwrap();
        assert_eq!(len1, 5);

        let pos2 = len1 + 1;
        let tok_time = TemplatedUri::is_dash_token(&uri, pos2).unwrap();
        assert_eq!(tok_time.token_type, TokenType::Time);
        assert_eq!(tok_time.width, 1);
        let len2 = TemplatedUri::replace_dash_token(
            &mut uri,
            pos2,
            &tok_time,
            &TokenReplacement {
                value: 0,
                str: String::new(),
            },
        )
        .unwrap();
        assert_eq!(len2, 1);

        let pos3 = pos2 + len2 + 1;
        let tok_bw = TemplatedUri::is_dash_token(&uri, pos3).unwrap();
        assert_eq!(tok_bw.token_type, TokenType::Bandwidth);
        assert_eq!(tok_bw.width, 3);
        let len3 = TemplatedUri::replace_dash_token(
            &mut uri,
            pos3,
            &tok_bw,
            &TokenReplacement {
                value: 123_456,
                str: String::new(),
            },
        )
        .unwrap();
        assert_eq!(len3, 6);

        let pos4 = pos3 + len3 + 1;
        let tok_zero = TemplatedUri::is_dash_token(&uri, pos4).unwrap();
        assert_eq!(tok_zero.width, 0);
        let len4 = TemplatedUri::replace_dash_token(
            &mut uri,
            pos4,
            &tok_zero,
            &TokenReplacement {
                value: 7,
                str: String::new(),
            },
        )
        .unwrap();
        assert_eq!(len4, 1);

        let pos5 = pos4 + len4 + 1;
        let tok_plain = TemplatedUri::is_dash_token(&uri, pos5).unwrap();
        assert_eq!(tok_plain.width, -1);
        TemplatedUri::replace_dash_token(
            &mut uri,
            pos5,
            &tok_plain,
            &TokenReplacement {
                value: 90_000,
                str: String::new(),
            },
        )
        .unwrap();

        assert_eq!(uri, "00042-0-123456-7-90000");
    }

    #[test]
    fn test_invalid_and_boundary_tokens() {
        assert!(TemplatedUri::is_dash_token("", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Number", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Unknown$", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Number%$", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Number%5$", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Number%5s$", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Number%-5d$", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Number%d", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Number%99999999999999999999d$", 0).is_none());
        assert!(TemplatedUri::is_dash_token("$Time$", 10).is_none());
    }

    #[test]
    fn test_full_template_expansion_loop() {
        let mut uri = String::from(
            "https://cdn.example.com/$$/seg-$RepresentationID$-$Number%05d$-$Time%d$-$Bandwidth$.m4s",
        );
        let mut pos = 0;
        while pos < uri.len() {
            if let Some(tok) = TemplatedUri::is_dash_token(&uri, pos) {
                let repl = match tok.token_type {
                    TokenType::Escape => TokenReplacement::default(),
                    TokenType::Representation => TokenReplacement {
                        value: 0,
                        str: String::from("v1"),
                    },
                    TokenType::Number => TokenReplacement {
                        value: 12,
                        str: String::new(),
                    },
                    TokenType::Time => TokenReplacement {
                        value: 48_000,
                        str: String::new(),
                    },
                    TokenType::Bandwidth => TokenReplacement {
                        value: 2_500_000,
                        str: String::new(),
                    },
                };
                pos += TemplatedUri::replace_dash_token(&mut uri, pos, &tok, &repl).unwrap();
            } else {
                pos += 1;
            }
        }
        assert_eq!(
            uri,
            "https://cdn.example.com/$/seg-v1-00012-48000-2500000.m4s"
        );
    }

    #[test]
    fn test_is_dash_token_into_and_utf8_safety() {
        let mut uri = String::from("café-$Number%03d$-end");
        let dollar_pos = uri.find('$').unwrap();
        let mut tok = Token::default();
        assert!(TemplatedUri::is_dash_token_into(&uri, dollar_pos, &mut tok));
        assert_eq!(tok.token_type, TokenType::Number);
        assert_eq!(tok.width, 3);

        // Passing a non-boundary index inside 'é' must safely return None without panicking.
        assert!(TemplatedUri::is_dash_token(&uri, 4).is_none());
        assert!(
            TemplatedUri::replace_dash_token(
                &mut uri,
                4,
                &tok,
                &TokenReplacement {
                    value: 9,
                    str: String::new(),
                },
            )
            .is_none()
        );

        let adv = TemplatedUri::replace_dash_token(
            &mut uri,
            dollar_pos,
            &tok,
            &TokenReplacement {
                value: 9,
                str: String::new(),
            },
        );
        assert_eq!(adv, Some(3));
        assert_eq!(uri, "café-009-end");
    }
}
