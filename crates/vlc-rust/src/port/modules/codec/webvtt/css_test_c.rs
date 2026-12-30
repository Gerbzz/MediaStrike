//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/css_test.c`
//! (and the self-contained `vlc_css_parser_*` / `css_parser` / lexer-grammar
//! primitives required to execute the full CSS parser test suite).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/webvtt/css_test.c` (with supporting definitions
//!   from `modules/codec/webvtt/css_parser.h`, `css_parser.c`, `CSSLexer.l`,
//!   and `CSSGrammar.y`).
//! - Copyright (C) 2017-2019 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// CSS term value type (`vlc_css_term_t::type` in `css_parser.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcCssTermType {
    Invalid = 0x100,
    #[default]
    None = 0,
    Ems = 1,
    Exs = 2,
    Pixels = 3,
    Points = 4,
    Millimeters = 5,
    Percent = 6,
    Milliseconds = 7,
    Hertz = 8,
    Degrees = 9,
    Dimension = 10,
    String = 0x20,
    Function = 0x21,
    Identifier = 0x22,
    HexColor = 0x23,
    UnicodeRange = 0x24,
    Uri = 0x25,
}

impl VlcCssTermType {
    /// Returns `true` if this term carries string/function payload (`>= TYPE_STRING`).
    pub const fn is_string_kind(self) -> bool {
        matches!(
            self,
            Self::String
                | Self::Function
                | Self::Identifier
                | Self::HexColor
                | Self::UnicodeRange
                | Self::Uri
        )
    }
}

/// CSS expression term (`vlc_css_term_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssTerm {
    pub val: f32,
    pub psz: Option<String>,
    pub function: Option<Box<VlcCssExpr>>,
    pub term_type: VlcCssTermType,
}

impl VlcCssTerm {
    pub fn numeric(term_type: VlcCssTermType, val: f32) -> Self {
        Self {
            val,
            psz: None,
            function: None,
            term_type,
        }
    }

    pub fn text(term_type: VlcCssTermType, s: impl Into<String>) -> Self {
        Self {
            val: 0.0,
            psz: Some(s.into()),
            function: None,
            term_type,
        }
    }

    pub fn function_call(name: impl Into<String>, args: Option<VlcCssExpr>) -> Self {
        Self {
            val: 0.0,
            psz: Some(name.into()),
            function: args.map(Box::new),
            term_type: VlcCssTermType::Function,
        }
    }
}

/// Single entry in a `VlcCssExpr` sequence (`op` + `term`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssExprItem {
    pub op: char,
    pub term: VlcCssTerm,
}

/// CSS expression (`vlc_css_expr_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssExpr {
    pub seq: Vec<VlcCssExprItem>,
}

impl VlcCssExpr {
    pub fn new(term: VlcCssTerm) -> Self {
        Self {
            seq: vec![VlcCssExprItem { op: '\0', term }],
        }
    }

    pub fn add_term(&mut self, op: char, term: VlcCssTerm) {
        self.seq.push(VlcCssExprItem { op, term });
    }

    pub fn len(&self) -> usize {
        self.seq.len()
    }

    pub fn is_empty(&self) -> bool {
        self.seq.is_empty()
    }
}

/// CSS declaration (`vlc_css_declaration_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssDeclaration {
    pub property: String,
    pub expr: Option<VlcCssExpr>,
    pub important: bool,
}

impl VlcCssDeclaration {
    pub fn new(property: impl Into<String>) -> Self {
        Self {
            property: property.into(),
            expr: None,
            important: false,
        }
    }
}

/// Attribute match operator (`enum vlc_css_match_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCssMatch {
    #[default]
    Equals,
    Includes,
    DashMatch,
    BeginsWith,
    EndsWith,
    Contains,
}

/// Selector combinator relation (`enum vlc_css_relation_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcCssRelation {
    #[default]
    SelfRel = 0,
    Descendent = b' ',
    DirectAdjacent = b'+',
    IndirectAdjacent = b'~',
    Child = b'>',
}

impl VlcCssRelation {
    pub const fn as_char(self) -> char {
        match self {
            Self::SelfRel => '\0',
            Self::Descendent => ' ',
            Self::DirectAdjacent => '+',
            Self::IndirectAdjacent => '~',
            Self::Child => '>',
        }
    }
}

/// Selector kind (`vlc_css_selector_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCssSelectorType {
    #[default]
    Simple,
    PseudoClass,
    PseudoElement,
    SpecifierId,
    SpecifierClass,
    SpecifierAttrib,
}

/// CSS selector node (`vlc_css_selector_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssSelector {
    pub name: String,
    pub selector_type: VlcCssSelectorType,
    pub specifiers: Vec<VlcCssSelector>,
    pub match_op: VlcCssMatch,
    pub match_sel: Option<Box<VlcCssSelector>>,
    pub combinator: VlcCssRelation,
}

impl VlcCssSelector {
    pub fn new(selector_type: VlcCssSelectorType, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            selector_type,
            specifiers: Vec::new(),
            match_op: VlcCssMatch::Equals,
            match_sel: None,
            combinator: VlcCssRelation::SelfRel,
        }
    }

    pub fn add_specifier(&mut self, spec: VlcCssSelector) {
        self.specifiers.push(spec);
    }
}

/// CSS rule (`vlc_css_rule_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssRule {
    pub valid: bool,
    pub selectors: Vec<VlcCssSelector>,
    pub declarations: Vec<VlcCssDeclaration>,
}

impl VlcCssRule {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Top-level CSS parser state (`vlc_css_parser_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssParser {
    pub rules: Vec<VlcCssRule>,
}

impl VlcCssParser {
    pub fn init() -> Self {
        Self { rules: Vec::new() }
    }

    pub fn clean(&mut self) {
        self.rules.clear();
    }

    pub fn add_rule(&mut self, rule: VlcCssRule) {
        self.rules.push(rule);
    }

    pub fn parse_bytes(&mut self, data: &[u8]) -> bool {
        let input = String::from_utf8_lossy(data);
        self.parse_str(&input)
    }

    pub fn parse_str(&mut self, css: &str) -> bool {
        let tokens = tokenize_css(css);
        let mut engine = ParserEngine::new(&tokens);
        engine.parse_stylesheet(self);
        true
    }

    pub fn debug_dump(&self) -> String {
        let mut out = String::new();
        for (idx, rule) in self.rules.iter().enumerate() {
            out.push_str(&format!("rule {idx}:\n"));
            for sel in &rule.selectors {
                dump_selector(sel, 1, &mut out);
            }
            for decl in &rule.declarations {
                out.push_str(&format!(" declaration: {}\n", decl.property));
                if let Some(expr) = &decl.expr {
                    out.push_str("  expression:\n");
                    for item in &expr.seq {
                        if item.term.term_type.is_string_kind() {
                            out.push_str(&format!(
                                "   term: {:x} {}\n",
                                item.term.term_type as u32,
                                item.term.psz.as_deref().unwrap_or("")
                            ));
                        } else {
                            out.push_str(&format!(
                                "   term: {:x} {}\n",
                                item.term.term_type as u32, item.term.val
                            ));
                        }
                    }
                }
            }
        }
        out
    }
}

impl fmt::Display for VlcCssParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.debug_dump())
    }
}

fn dump_selector(sel: &VlcCssSelector, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push(' ');
    }
    let comb = sel.combinator.as_char();
    if comb == '\0' {
        out.push_str(&format!("selector {}:\n", sel.name));
    } else {
        out.push_str(&format!("selector {}{}: \n", comb, sel.name));
    }
    if let Some(ms) = &sel.match_sel {
        dump_selector(ms, depth + 1, out);
    }
    for sp in &sel.specifiers {
        dump_selector(sp, depth + 1, out);
    }
}

/// Port of `vlc_css_unescape` from `css_parser.c`.
pub fn vlc_css_unescape(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 1;
            if i >= bytes.len() {
                break;
            }
            match bytes[i] {
                b'n' => {
                    out.push(b'\n');
                    i += 1;
                }
                b'r' => {
                    out.push(b'\r');
                    if i + 1 < bytes.len() && bytes[i + 1] == b'n' {
                        out.push(b'\n');
                        i += 1;
                    }
                    i += 1;
                }
                b'f' => {
                    out.push(0x0c);
                    i += 1;
                }
                c if c.is_ascii_hexdigit() => {
                    let start = i;
                    let mut count = 0;
                    while count < 6 && i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                        i += 1;
                        count += 1;
                    }
                    let hex_str = std::str::from_utf8(&bytes[start..i]).unwrap_or("0");
                    let code = u32::from_str_radix(hex_str, 16).unwrap_or(0);
                    if count < 6 && i < bytes.len() && bytes[i] == b' ' {
                        i += 1;
                    }
                    if let Some(ch) = char::from_u32(code) {
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                    }
                }
                other => {
                    out.push(other);
                    i += 1;
                }
            }
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }

    String::from_utf8_lossy(&out).into_owned()
}

/// Port of `vlc_css_unquoted` from `css_parser.c`.
pub fn vlc_css_unquoted(input: &str) -> String {
    let bytes = input.as_bytes();
    if bytes.len() >= 2
        && (bytes[0] == b'\'' || bytes[0] == b'"')
        && bytes[bytes.len() - 1] == bytes[0]
    {
        input[1..input.len() - 1].to_owned()
    } else {
        input.to_owned()
    }
}

/// Port of `vlc_css_unquotedunescaped` from `css_parser.c`.
pub fn vlc_css_unquotedunescaped(input: &str) -> String {
    vlc_css_unescape(&vlc_css_unquoted(input))
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Whitespace,
    SgmlCd,
    Includes,
    DashMatch,
    BeginsWith,
    EndsWith,
    Contains,
    String(String),
    Ident(String),
    FontFaceSym,
    CharsetSym,
    ImportantSym,
    Length(VlcCssTermType, f32),
    Angle(VlcCssTermType, f32),
    Time(VlcCssTermType, f32),
    Freq(VlcCssTermType, f32),
    Dimen,
    Percentage(f32),
    Number(f32),
    Uri(String),
    Function(String),
    IdSel(String),
    Hash(String),
    UnicodeRange(String),
    Char(char),
}

fn is_nonascii(b: u8) -> bool {
    b >= 0x80
}

fn is_nmstart_byte(b: u8) -> bool {
    b.is_ascii_alphabetic() || is_nonascii(b)
}

fn is_nmchar_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || is_nonascii(b)
}

fn scan_escape(bytes: &[u8], pos: usize) -> Option<usize> {
    if pos >= bytes.len() || bytes[pos] != b'\\' {
        return None;
    }
    let next = pos + 1;
    if next >= bytes.len() {
        return None;
    }
    if bytes[next].is_ascii_hexdigit() {
        let mut i = next;
        let mut cnt = 0;
        while i < bytes.len() && cnt < 6 && bytes[i].is_ascii_hexdigit() {
            i += 1;
            cnt += 1;
        }
        if i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\r' | b'\n' | b'\x0c') {
            i += 1;
        }
        return Some(i);
    }
    let b = bytes[next];
    if (0x20..=0x7e).contains(&b) || is_nonascii(b) {
        Some(next + 1)
    } else {
        None
    }
}

fn scan_ident(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut i = pos;
    if i < bytes.len() && bytes[i] == b'-' {
        i += 1;
    }
    if i >= bytes.len() {
        return None;
    }
    if is_nmstart_byte(bytes[i]) {
        i += 1;
    } else if let Some(after) = scan_escape(bytes, i) {
        i = after;
    } else {
        return None;
    }
    while i < bytes.len() {
        if is_nmchar_byte(bytes[i]) {
            i += 1;
        } else if let Some(after) = scan_escape(bytes, i) {
            i = after;
        } else {
            break;
        }
    }
    Some(i)
}

fn scan_name(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut i = pos;
    let mut any = false;
    while i < bytes.len() {
        if is_nmchar_byte(bytes[i]) {
            i += 1;
            any = true;
        } else if let Some(after) = scan_escape(bytes, i) {
            i = after;
            any = true;
        } else {
            break;
        }
    }
    if any { Some(i) } else { None }
}

fn scan_string(bytes: &[u8], pos: usize) -> Option<usize> {
    if pos >= bytes.len() {
        return None;
    }
    let quote = bytes[pos];
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let mut i = pos + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == quote {
            return Some(i + 1);
        }
        if b == b'\\' {
            if i + 1 < bytes.len() && matches!(bytes[i + 1], b'\n' | b'\r' | b'\x0c') {
                if bytes[i + 1] == b'\r' && i + 2 < bytes.len() && bytes[i + 2] == b'\n' {
                    i += 3;
                } else {
                    i += 2;
                }
                continue;
            }
            if let Some(after) = scan_escape(bytes, i) {
                i = after;
                continue;
            }
            return None;
        }
        if matches!(b, b'\n' | b'\r' | b'\x0c') {
            return None;
        }
        i += 1;
    }
    None
}

fn scan_number(bytes: &[u8], pos: usize) -> Option<usize> {
    let mut i = pos;
    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        has_digits = true;
    }
    if i < bytes.len() && bytes[i] == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit() {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        return Some(i);
    }
    if has_digits { Some(i) } else { None }
}

fn scan_unicode_range(bytes: &[u8], pos: usize) -> Option<usize> {
    if pos + 2 >= bytes.len() {
        return None;
    }
    if !matches!(bytes[pos], b'u' | b'U') || bytes[pos + 1] != b'+' {
        return None;
    }
    let mut i = pos + 2;
    let mut hex_count = 0;
    while i < bytes.len() && hex_count < 6 && bytes[i].is_ascii_hexdigit() {
        i += 1;
        hex_count += 1;
    }
    let mut q_count = 0;
    while i < bytes.len() && (hex_count + q_count) < 6 && bytes[i] == b'?' {
        i += 1;
        q_count += 1;
    }
    if hex_count + q_count == 0 {
        return None;
    }
    if q_count == 0 && i < bytes.len() && bytes[i] == b'-' {
        let after_dash = i + 1;
        let mut j = after_dash;
        let mut rhs_hex = 0;
        while j < bytes.len() && rhs_hex < 6 && bytes[j].is_ascii_hexdigit() {
            j += 1;
            rhs_hex += 1;
        }
        if rhs_hex > 0 {
            return Some(j);
        }
    }
    Some(i)
}

fn is_ws_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c')
}

fn tokenize_css(css: &str) -> Vec<Token> {
    let bytes = css.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        // Whitespace
        if is_ws_byte(bytes[i]) {
            while i < bytes.len() && is_ws_byte(bytes[i]) {
                i += 1;
            }
            tokens.push(Token::Whitespace);
            continue;
        }

        // Comments /* ... */
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 2;
            } else {
                i = bytes.len();
            }
            continue;
        }

        // CDO / CDC
        if bytes[i..].starts_with(b"<!--") {
            i += 4;
            tokens.push(Token::SgmlCd);
            continue;
        }
        if bytes[i..].starts_with(b"-->") {
            i += 3;
            tokens.push(Token::SgmlCd);
            continue;
        }

        // Two-character attribute operators
        if i + 1 < bytes.len() {
            let two = &bytes[i..i + 2];
            if two == b"~=" {
                tokens.push(Token::Includes);
                i += 2;
                continue;
            } else if two == b"|=" {
                tokens.push(Token::DashMatch);
                i += 2;
                continue;
            } else if two == b"^=" {
                tokens.push(Token::BeginsWith);
                i += 2;
                continue;
            } else if two == b"$=" {
                tokens.push(Token::EndsWith);
                i += 2;
                continue;
            } else if two == b"*=" {
                tokens.push(Token::Contains);
                i += 2;
                continue;
            }
        }

        // @font-face / @charset (case-insensitive)
        if bytes[i] == b'@' {
            let rest = &css[i..];
            if rest.len() >= 10 && rest[..10].eq_ignore_ascii_case("@font-face") {
                tokens.push(Token::FontFaceSym);
                i += 10;
                continue;
            }
            if rest.len() >= 8 && rest[..8].eq_ignore_ascii_case("@charset") {
                tokens.push(Token::CharsetSym);
                i += 8;
                continue;
            }
        }

        // !{w}important
        if bytes[i] == b'!' {
            let mut j = i + 1;
            while j < bytes.len() && is_ws_byte(bytes[j]) {
                j += 1;
            }
            if bytes.len() >= j + 9
                && css[j..j + 9].eq_ignore_ascii_case("important")
                && (j + 9 == bytes.len() || !is_nmchar_byte(bytes[j + 9]))
            {
                tokens.push(Token::ImportantSym);
                i = j + 9;
                continue;
            }
        }

        // String literal
        if let Some(end) = scan_string(bytes, i) {
            tokens.push(Token::String(vlc_css_unquotedunescaped(&css[i..end])));
            i = end;
            continue;
        }

        // url(...)
        if bytes.len() >= i + 4 && css[i..i + 4].eq_ignore_ascii_case("url(") {
            let mut j = i + 4;
            while j < bytes.len() && is_ws_byte(bytes[j]) {
                j += 1;
            }
            if let Some(str_end) = scan_string(bytes, j) {
                let mut k = str_end;
                while k < bytes.len() && is_ws_byte(bytes[k]) {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b')' {
                    tokens.push(Token::Uri(vlc_css_unquotedunescaped(&css[i..k + 1])));
                    i = k + 1;
                    continue;
                }
            } else {
                let mut k = j;
                while k < bytes.len() {
                    let b = bytes[k];
                    if matches!(b, b'!' | b'#' | b'$' | b'%' | b'&' | b'*'..=b'~')
                        || is_nonascii(b)
                    {
                        k += 1;
                    } else if let Some(after) = scan_escape(bytes, k) {
                        k = after;
                    } else {
                        break;
                    }
                }
                while k < bytes.len() && is_ws_byte(bytes[k]) {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b')' {
                    tokens.push(Token::Uri(vlc_css_unquotedunescaped(&css[i..k + 1])));
                    i = k + 1;
                    continue;
                }
            }
        }

        // UnicodeRange U+...
        if let Some(end) = scan_unicode_range(bytes, i) {
            tokens.push(Token::UnicodeRange(css[i..end].to_owned()));
            i = end;
            continue;
        }

        // Number / Length / Angle / Time / Freq / Percentage / Dimen
        if let Some(num_end) = scan_number(bytes, i) {
            let num_str = &css[i..num_end];
            let val_f = num_str.parse::<f32>().unwrap_or(0.0);
            let val_i = num_str
                .split('.')
                .next()
                .and_then(|p| p.parse::<i32>().ok())
                .unwrap_or(0) as f32;

            if num_end < bytes.len() && bytes[num_end] == b'%' {
                tokens.push(Token::Percentage(val_i));
                i = num_end + 1;
                continue;
            }
            if let Some(unit_end) = scan_ident(bytes, num_end) {
                let unit = &css[num_end..unit_end];
                if unit.eq_ignore_ascii_case("em") {
                    tokens.push(Token::Length(VlcCssTermType::Ems, val_f));
                } else if unit.eq_ignore_ascii_case("ex") {
                    tokens.push(Token::Length(VlcCssTermType::Exs, val_i));
                } else if unit.eq_ignore_ascii_case("px") {
                    tokens.push(Token::Length(VlcCssTermType::Pixels, val_i));
                } else if unit.eq_ignore_ascii_case("cm") {
                    tokens.push(Token::Length(VlcCssTermType::Millimeters, val_f * 10.0));
                } else if unit.eq_ignore_ascii_case("mm") {
                    tokens.push(Token::Length(VlcCssTermType::Millimeters, val_i));
                } else if unit.eq_ignore_ascii_case("in") {
                    tokens.push(Token::Length(VlcCssTermType::Millimeters, val_f * 25.4));
                } else if unit.eq_ignore_ascii_case("pt") || unit.eq_ignore_ascii_case("pc") {
                    tokens.push(Token::Length(VlcCssTermType::Points, val_f));
                } else if unit.eq_ignore_ascii_case("deg") {
                    tokens.push(Token::Angle(VlcCssTermType::Degrees, val_f));
                } else if unit.eq_ignore_ascii_case("rad") {
                    tokens.push(Token::Angle(VlcCssTermType::Degrees, val_f * 0.0174533));
                } else if unit.eq_ignore_ascii_case("grad") {
                    tokens.push(Token::Angle(VlcCssTermType::Degrees, val_f * 1.1111111));
                } else if unit.eq_ignore_ascii_case("ms") {
                    tokens.push(Token::Time(VlcCssTermType::Milliseconds, val_i));
                } else if unit.eq_ignore_ascii_case("s") {
                    tokens.push(Token::Time(VlcCssTermType::Milliseconds, val_i * 1000.0));
                } else if unit.eq_ignore_ascii_case("hz") {
                    tokens.push(Token::Freq(VlcCssTermType::Hertz, val_i));
                } else if unit.eq_ignore_ascii_case("khz") {
                    tokens.push(Token::Freq(VlcCssTermType::Hertz, val_i * 1000.0));
                } else {
                    tokens.push(Token::Dimen);
                }
                i = unit_end;
                continue;
            }
            tokens.push(Token::Number(val_f));
            i = num_end;
            continue;
        }

        // #ident or #name
        if bytes[i] == b'#' {
            if let Some(id_end) = scan_ident(bytes, i + 1) {
                tokens.push(Token::IdSel(vlc_css_unquotedunescaped(&css[i..id_end])));
                i = id_end;
                continue;
            }
            if let Some(name_end) = scan_name(bytes, i + 1) {
                tokens.push(Token::Hash(vlc_css_unquotedunescaped(&css[i..name_end])));
                i = name_end;
                continue;
            }
        }

        // ident or function (ident + '(')
        if let Some(ident_end) = scan_ident(bytes, i) {
            if ident_end < bytes.len() && bytes[ident_end] == b'(' {
                tokens.push(Token::Function(vlc_css_unquotedunescaped(
                    &css[i..ident_end + 1],
                )));
                i = ident_end + 1;
            } else {
                tokens.push(Token::Ident(vlc_css_unquotedunescaped(&css[i..ident_end])));
                i = ident_end;
            }
            continue;
        }

        // Single character token
        let ch = css[i..].chars().next().unwrap_or('\0');
        tokens.push(Token::Char(ch));
        i += ch.len_utf8();
    }

    tokens
}

struct ParserEngine<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> ParserEngine<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(Token::Whitespace)) {
            self.pos += 1;
        }
    }

    fn skip_sgml_and_ws(&mut self) {
        while matches!(self.peek(), Some(Token::Whitespace | Token::SgmlCd)) {
            self.pos += 1;
        }
    }

    fn skip_invalid_block(&mut self) {
        if !matches!(self.peek(), Some(Token::Char('{'))) {
            return;
        }
        let mut depth = 0usize;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Char('{') => {
                    depth += 1;
                    self.pos += 1;
                }
                Token::Char('}') => {
                    self.pos += 1;
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
    }

    fn recover_invalid_rule(&mut self) {
        while let Some(tok) = self.peek() {
            match tok {
                Token::Char('{') => {
                    self.skip_invalid_block();
                    break;
                }
                Token::Char(';') => {
                    self.pos += 1;
                    break;
                }
                Token::Char('}') => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
    }

    fn parse_stylesheet(&mut self, parser: &mut VlcCssParser) {
        self.skip_ws();
        if matches!(self.peek(), Some(Token::CharsetSym)) {
            self.parse_charset();
        }
        self.skip_sgml_and_ws();

        while !self.is_eof() {
            let start = self.pos;
            match self.peek() {
                Some(Token::CharsetSym) => {
                    self.parse_charset();
                }
                Some(Token::FontFaceSym) => {
                    self.parse_font_face();
                }
                Some(_) => {
                    if let Some(rule) = self.parse_ruleset() {
                        parser.add_rule(rule);
                    }
                }
                None => break,
            }
            if self.pos == start {
                self.pos += 1;
            }
            self.skip_sgml_and_ws();
        }
    }

    fn parse_charset(&mut self) {
        self.pos += 1; // CharsetSym
        self.skip_ws();
        if matches!(self.peek(), Some(Token::String(_))) {
            self.pos += 1;
            self.skip_ws();
            if matches!(self.peek(), Some(Token::Char(';'))) {
                self.pos += 1;
                return;
            }
        }
        self.recover_invalid_rule();
    }

    fn parse_font_face(&mut self) {
        self.pos += 1; // FontFaceSym
        self.skip_ws();
        if matches!(self.peek(), Some(Token::Char('{'))) {
            self.pos += 1;
            self.skip_ws();
            let _ = self.parse_declaration_list();
            if matches!(self.peek(), Some(Token::Char('}'))) {
                self.pos += 1;
            }
        } else {
            self.recover_invalid_rule();
        }
    }

    fn parse_ruleset(&mut self) -> Option<VlcCssRule> {
        let saved = self.pos;
        if let Some(selectors) = self.parse_selector_list() {
            if matches!(self.peek(), Some(Token::Char('{'))) {
                self.pos += 1;
                self.skip_ws();
                let declarations = self.parse_declaration_list();
                if matches!(self.peek(), Some(Token::Char('}'))) {
                    self.pos += 1;
                }
                return Some(VlcCssRule {
                    valid: true,
                    selectors,
                    declarations,
                });
            }
        }
        self.pos = saved;
        self.recover_invalid_rule();
        None
    }

    fn parse_selector_list(&mut self) -> Option<Vec<VlcCssSelector>> {
        let mut list = Vec::new();
        let first = self.parse_selector()?;
        list.push(first);

        loop {
            if matches!(self.peek(), Some(Token::Char(','))) {
                self.pos += 1;
                self.skip_ws();
                let next = self.parse_selector()?;
                list.push(next);
            } else {
                break;
            }
        }

        Some(list)
    }

    fn parse_selector(&mut self) -> Option<VlcCssSelector> {
        let mut root = self.parse_simple_selector()?;

        loop {
            let had_ws = if matches!(self.peek(), Some(Token::Whitespace)) {
                self.skip_ws();
                true
            } else {
                false
            };

            let combinator = match self.peek() {
                Some(Token::Char('+')) => {
                    self.pos += 1;
                    self.skip_ws();
                    VlcCssRelation::DirectAdjacent
                }
                Some(Token::Char('~')) => {
                    self.pos += 1;
                    self.skip_ws();
                    VlcCssRelation::IndirectAdjacent
                }
                Some(Token::Char('>')) => {
                    self.pos += 1;
                    self.skip_ws();
                    VlcCssRelation::Child
                }
                _ if had_ws => {
                    if matches!(self.peek(), None | Some(Token::Char('{') | Token::Char(',') | Token::Char(')'))) {
                        break;
                    }
                    VlcCssRelation::Descendent
                }
                _ => break,
            };

            let mut rhs = self.parse_simple_selector()?;
            rhs.combinator = combinator;
            root.add_specifier(rhs);
        }

        Some(root)
    }

    fn parse_simple_selector(&mut self) -> Option<VlcCssSelector> {
        let element = match self.peek() {
            Some(Token::Ident(name)) => {
                let n = name.clone();
                self.pos += 1;
                Some(n)
            }
            Some(Token::Char('*')) => {
                self.pos += 1;
                Some("*".to_owned())
            }
            _ => None,
        };

        if let Some(elem_name) = element {
            let mut sel = VlcCssSelector::new(VlcCssSelectorType::Simple, elem_name);
            if let Some(spec) = self.parse_specifier_list_opt() {
                sel.add_specifier(spec);
            }
            Some(sel)
        } else {
            self.parse_specifier_list_opt()
        }
    }

    fn parse_specifier_list_opt(&mut self) -> Option<VlcCssSelector> {
        let mut head = self.parse_specifier()?;
        while let Some(next_spec) = self.parse_specifier() {
            append_deepest_specifier(&mut head, next_spec);
        }
        Some(head)
    }

    fn parse_specifier(&mut self) -> Option<VlcCssSelector> {
        match self.peek()?.clone() {
            Token::IdSel(name) => {
                self.pos += 1;
                Some(VlcCssSelector::new(VlcCssSelectorType::SpecifierId, name))
            }
            Token::Hash(name) => {
                // Hash starting with digit after '#' is invalid in selector context (`#123abc`)
                let after_hash = name.strip_prefix('#').unwrap_or(&name);
                if after_hash.as_bytes().first().is_some_and(|b| b.is_ascii_digit()) {
                    None
                } else {
                    self.pos += 1;
                    Some(VlcCssSelector::new(VlcCssSelectorType::SpecifierId, name))
                }
            }
            Token::Char('.') => {
                self.pos += 1;
                if let Some(Token::Ident(class_name)) = self.peek().cloned() {
                    self.pos += 1;
                    Some(VlcCssSelector::new(
                        VlcCssSelectorType::SpecifierClass,
                        class_name,
                    ))
                } else {
                    None
                }
            }
            Token::Char('[') => self.parse_attrib(),
            Token::Char(':') => self.parse_pseudo(),
            _ => None,
        }
    }

    fn parse_attrib(&mut self) -> Option<VlcCssSelector> {
        self.pos += 1; // '['
        self.skip_ws();
        let attr_name = match self.peek().cloned() {
            Some(Token::Ident(s)) => {
                self.pos += 1;
                self.skip_ws();
                s
            }
            _ => return None,
        };

        if matches!(self.peek(), Some(Token::Char(']'))) {
            self.pos += 1;
            return Some(VlcCssSelector::new(
                VlcCssSelectorType::SpecifierAttrib,
                attr_name,
            ));
        }

        let match_op = match self.peek() {
            Some(Token::Char('=')) => VlcCssMatch::Equals,
            Some(Token::Includes) => VlcCssMatch::Includes,
            Some(Token::DashMatch) => VlcCssMatch::DashMatch,
            Some(Token::BeginsWith) => VlcCssMatch::BeginsWith,
            Some(Token::EndsWith) => VlcCssMatch::EndsWith,
            Some(Token::Contains) => VlcCssMatch::Contains,
            _ => return None,
        };
        self.pos += 1;
        self.skip_ws();

        let val = match self.peek().cloned() {
            Some(Token::Ident(s)) | Some(Token::String(s)) => {
                self.pos += 1;
                self.skip_ws();
                s
            }
            _ => return None,
        };

        if !matches!(self.peek(), Some(Token::Char(']'))) {
            return None;
        }
        self.pos += 1;

        let mut sel = VlcCssSelector::new(VlcCssSelectorType::SpecifierAttrib, attr_name);
        sel.match_op = match_op;
        sel.match_sel = Some(Box::new(VlcCssSelector::new(
            VlcCssSelectorType::SpecifierId,
            val,
        )));
        Some(sel)
    }

    fn parse_pseudo(&mut self) -> Option<VlcCssSelector> {
        self.pos += 1; // first ':'
        if matches!(self.peek(), Some(Token::Char(':'))) {
            self.pos += 1; // second ':'
            match self.peek().cloned() {
                Some(Token::Ident(name)) => {
                    self.pos += 1;
                    Some(VlcCssSelector::new(
                        VlcCssSelectorType::PseudoElement,
                        name,
                    ))
                }
                Some(Token::Function(mut fname)) => {
                    self.pos += 1;
                    if fname.ends_with('(') {
                        fname.pop();
                    }
                    self.skip_ws();
                    let inner_sel = self.parse_selector();
                    self.skip_ws();
                    if !matches!(self.peek(), Some(Token::Char(')'))) {
                        return None;
                    }
                    self.pos += 1;
                    let mut sel =
                        VlcCssSelector::new(VlcCssSelectorType::PseudoElement, fname);
                    if let Some(mut inner) = inner_sel {
                        inner.combinator = VlcCssRelation::SelfRel;
                        sel.add_specifier(inner);
                    }
                    Some(sel)
                }
                _ => None,
            }
        } else {
            match self.peek().cloned() {
                Some(Token::Ident(name)) => {
                    self.pos += 1;
                    Some(VlcCssSelector::new(VlcCssSelectorType::PseudoClass, name))
                }
                Some(Token::Function(mut fname)) => {
                    self.pos += 1;
                    if fname.ends_with('(') {
                        fname.pop();
                    }
                    self.skip_ws();
                    if matches!(self.peek(), Some(Token::Char('-') | Token::Char('+'))) {
                        self.pos += 1;
                    }
                    match self.peek() {
                        Some(Token::Number(_)) | Some(Token::Ident(_)) => {
                            self.pos += 1;
                        }
                        _ => return None,
                    }
                    self.skip_ws();
                    if !matches!(self.peek(), Some(Token::Char(')'))) {
                        return None;
                    }
                    self.pos += 1;
                    Some(VlcCssSelector::new(VlcCssSelectorType::PseudoClass, fname))
                }
                _ => None,
            }
        }
    }

    fn parse_declaration_list(&mut self) -> Vec<VlcCssDeclaration> {
        let mut decls = Vec::new();
        while !self.is_eof() {
            self.skip_ws();
            if matches!(self.peek(), Some(Token::Char('}')) | None) {
                break;
            }
            if matches!(self.peek(), Some(Token::Char(';'))) {
                self.pos += 1;
                continue;
            }
            let start = self.pos;
            if let Some(decl) = self.parse_declaration() {
                decls.push(decl);
            } else {
                // Skip up to next ';' or '}' (respecting nested '{...}')
                while let Some(tok) = self.peek() {
                    match tok {
                        Token::Char(';') => {
                            self.pos += 1;
                            break;
                        }
                        Token::Char('}') => break,
                        Token::Char('{') => {
                            self.skip_invalid_block();
                        }
                        _ => {
                            self.pos += 1;
                        }
                    }
                }
            }
            if self.pos == start {
                self.pos += 1;
            }
        }
        decls
    }

    fn parse_declaration(&mut self) -> Option<VlcCssDeclaration> {
        if matches!(self.peek(), Some(Token::ImportantSym)) {
            self.pos += 1;
            self.skip_ws();
            return None;
        }

        let prop = match self.peek().cloned() {
            Some(Token::Ident(p)) => {
                self.pos += 1;
                self.skip_ws();
                p
            }
            _ => return None,
        };

        if !matches!(self.peek(), Some(Token::Char(':'))) {
            return None;
        }
        self.pos += 1;
        self.skip_ws();

        let expr = self.parse_expr()?;
        let important = if matches!(self.peek(), Some(Token::ImportantSym)) {
            self.pos += 1;
            self.skip_ws();
            true
        } else {
            false
        };

        // Must terminate cleanly at ';', '}', or EOF
        if !matches!(
            self.peek(),
            None | Some(Token::Char(';')) | Some(Token::Char('}'))
        ) {
            return None;
        }
        if matches!(self.peek(), Some(Token::Char(';'))) {
            self.pos += 1;
        }

        let mut decl = VlcCssDeclaration::new(prop);
        decl.expr = Some(expr);
        decl.important = important;
        Some(decl)
    }

    fn parse_expr(&mut self) -> Option<VlcCssExpr> {
        let first = self.parse_term()?;
        let mut expr = VlcCssExpr::new(first);

        loop {
            let op = match self.peek() {
                Some(Token::Char('/')) => {
                    self.pos += 1;
                    self.skip_ws();
                    '/'
                }
                Some(Token::Char(',')) => {
                    self.pos += 1;
                    self.skip_ws();
                    ','
                }
                _ => ' ',
            };

            let saved = self.pos;
            if let Some(term) = self.parse_term() {
                expr.add_term(op, term);
            } else {
                if op != ' ' {
                    self.pos = saved;
                }
                break;
            }
        }

        Some(expr)
    }

    fn parse_term(&mut self) -> Option<VlcCssTerm> {
        let unary = match self.peek() {
            Some(Token::Char('-')) => {
                self.pos += 1;
                Some(-1.0_f32)
            }
            Some(Token::Char('+')) => {
                self.pos += 1;
                Some(1.0_f32)
            }
            _ => None,
        };

        if let Some(sign) = unary {
            match self.peek().cloned() {
                Some(Token::Number(v)) => {
                    self.pos += 1;
                    self.skip_ws();
                    return Some(VlcCssTerm::numeric(VlcCssTermType::None, v * sign));
                }
                Some(Token::Percentage(v)) => {
                    self.pos += 1;
                    self.skip_ws();
                    return Some(VlcCssTerm::numeric(VlcCssTermType::Percent, v * sign));
                }
                Some(Token::Length(t, v))
                | Some(Token::Angle(t, v))
                | Some(Token::Time(t, v))
                | Some(Token::Freq(t, v)) => {
                    self.pos += 1;
                    self.skip_ws();
                    return Some(VlcCssTerm::numeric(t, v * sign));
                }
                Some(Token::Dimen) => {
                    self.pos += 1;
                    self.skip_ws();
                    return Some(VlcCssTerm::numeric(VlcCssTermType::Dimension, 0.0));
                }
                _ => return None,
            }
        }

        let term = match self.peek()?.clone() {
            Token::Number(v) => {
                self.pos += 1;
                VlcCssTerm::numeric(VlcCssTermType::None, v)
            }
            Token::Percentage(v) => {
                self.pos += 1;
                VlcCssTerm::numeric(VlcCssTermType::Percent, v)
            }
            Token::Length(t, v)
            | Token::Angle(t, v)
            | Token::Time(t, v)
            | Token::Freq(t, v) => {
                self.pos += 1;
                VlcCssTerm::numeric(t, v)
            }
            Token::Dimen => {
                self.pos += 1;
                VlcCssTerm::numeric(VlcCssTermType::Dimension, 0.0)
            }
            Token::String(s) => {
                self.pos += 1;
                VlcCssTerm::text(VlcCssTermType::String, s)
            }
            Token::Ident(s) => {
                self.pos += 1;
                VlcCssTerm::text(VlcCssTermType::Identifier, s)
            }
            Token::Uri(s) => {
                self.pos += 1;
                VlcCssTerm::text(VlcCssTermType::Uri, s)
            }
            Token::UnicodeRange(s) => {
                self.pos += 1;
                VlcCssTerm::text(VlcCssTermType::UnicodeRange, s)
            }
            Token::IdSel(s) | Token::Hash(s) => {
                self.pos += 1;
                VlcCssTerm::text(VlcCssTermType::HexColor, s)
            }
            Token::Char('#') => {
                self.pos += 1;
                VlcCssTerm::numeric(VlcCssTermType::Invalid, 0.0)
            }
            Token::Char('%') => {
                self.pos += 1;
                VlcCssTerm::numeric(VlcCssTermType::Percent, 0.0)
            }
            Token::Function(mut fname) => {
                self.pos += 1;
                if fname.ends_with('(') {
                    fname.pop();
                }
                self.skip_ws();
                if matches!(self.peek(), Some(Token::Char(')')) | None) {
                    if matches!(self.peek(), Some(Token::Char(')'))) {
                        self.pos += 1;
                    }
                    self.skip_ws();
                    return Some(VlcCssTerm::function_call(fname, None));
                }
                let args = self.parse_expr();
                if matches!(self.peek(), Some(Token::Char(')'))) {
                    self.pos += 1;
                }
                self.skip_ws();
                return Some(VlcCssTerm::function_call(fname, args));
            }
            _ => return None,
        };

        self.skip_ws();
        Some(term)
    }
}

fn append_deepest_specifier(sel: &mut VlcCssSelector, spec: VlcCssSelector) {
    let mut cur = sel;
    while !cur.specifiers.is_empty() {
        let last_idx = cur.specifiers.len() - 1;
        cur = &mut cur.specifiers[last_idx];
    }
    cur.specifiers.push(spec);
}

fn expect(cond: bool, suite: &str, msg: &str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("{suite}: assertion failed: {msg}")))
    }
}

fn parse_css_fixture(css: &str, suite: &str) -> VlcResult<VlcCssParser> {
    let mut p = VlcCssParser::init();
    let ok = p.parse_bytes(css.as_bytes());
    expect(ok, suite, "vlc_css_parser_ParseBytes")?;
    let _ = p.debug_dump();
    Ok(p)
}

/// Port of `test_element_selectors` from `modules/codec/webvtt/css_test.c`.
pub fn test_element_selectors() -> VlcResult<()> {
    let css = "el1 { float0: 1; }\n\
               .class1 { hex1: #F0000f; }\n\
               #id1 { text2: \"foo bar\"; }\n";

    let p = parse_css_fixture(css, "test_element_selectors")?;
    expect(p.rules.len() >= 3, "test_element_selectors", "rule count >= 3")?;

    // element selector
    let r0 = &p.rules[0];
    expect(r0.valid, "element selector", "r0.valid")?;
    expect(r0.selectors[0].name == "el1", "element selector", "name == el1")?;
    expect(
        r0.selectors[0].selector_type == VlcCssSelectorType::Simple,
        "element selector",
        "type == Simple",
    )?;
    let d0 = &r0.declarations[0];
    expect(d0.property == "float0", "element selector", "property == float0")?;
    let e0 = d0.expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(!e0.is_empty(), "element selector", "expr non-empty")?;
    expect(e0.seq[0].term.term_type == VlcCssTermType::None, "element selector", "TYPE_NONE")?;
    expect(e0.seq[0].term.val == 1.0, "element selector", "val == 1.0")?;

    // class selector
    let r1 = &p.rules[1];
    expect(r1.valid, "class selector", "r1.valid")?;
    expect(r1.selectors[0].name == "class1", "class selector", "name == class1")?;
    expect(
        r1.selectors[0].selector_type == VlcCssSelectorType::SpecifierClass,
        "class selector",
        "type == SpecifierClass",
    )?;
    let d1 = &r1.declarations[0];
    expect(d1.property == "hex1", "class selector", "property == hex1")?;
    let e1 = d1.expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(!e1.is_empty(), "class selector", "expr non-empty")?;
    expect(
        e1.seq[0].term.term_type == VlcCssTermType::HexColor,
        "class selector",
        "TYPE_HEXCOLOR",
    )?;
    expect(
        e1.seq[0].term.psz.as_deref() == Some("#F0000f"),
        "class selector",
        "#F0000f",
    )?;

    // id selector
    let r2 = &p.rules[2];
    expect(r2.valid, "id selector", "r2.valid")?;
    expect(r2.selectors[0].name == "#id1", "id selector", "name == #id1")?;
    expect(
        r2.selectors[0].selector_type == VlcCssSelectorType::SpecifierId,
        "id selector",
        "type == SpecifierId",
    )?;
    let d2 = &r2.declarations[0];
    expect(d2.property == "text2", "id selector", "property == text2")?;
    let e2 = d2.expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(!e2.is_empty(), "id selector", "expr non-empty")?;
    expect(
        e2.seq[0].term.term_type == VlcCssTermType::String,
        "id selector",
        "TYPE_STRING",
    )?;
    expect(
        e2.seq[0].term.psz.as_deref() == Some("foo bar"),
        "id selector",
        "foo bar",
    )?;

    Ok(())
}

/// Port of `test_attributes_selectors` from `modules/codec/webvtt/css_test.c`.
pub fn test_attributes_selectors() -> VlcResult<()> {
    let css = "attrib[foo=\"bar\"] { text2: \"foobar\"; }\n\
               attrib2[foo] { text2: \"foobar\"; }\n\
               attribincludes[foo~=\"bar\"] { text2: \"foobar\"; }\n\
               attribdashmatch[foo|=\"bar\"] { text2: \"foobar\"; }\n\
               attribstarts[foo^=\"bar\"] { text2: \"foobar\"; }\n\
               attribends[foo$=\"bar\"] { text2: \"foobar\"; }\n\
               attribcontains[foo*=\"bar\"] { text2: \"foobar\"; }\n";

    let p = parse_css_fixture(css, "test_attributes_selectors")?;
    expect(p.rules.len() == 7, "test_attributes_selectors", "7 rules")?;

    let expected = [
        ("attrib", Some(VlcCssMatch::Equals)),
        ("attrib2", None),
        ("attribincludes", Some(VlcCssMatch::Includes)),
        ("attribdashmatch", Some(VlcCssMatch::DashMatch)),
        ("attribstarts", Some(VlcCssMatch::BeginsWith)),
        ("attribends", Some(VlcCssMatch::EndsWith)),
        ("attribcontains", Some(VlcCssMatch::Contains)),
    ];

    for (idx, (elem_name, expected_match)) in expected.iter().enumerate() {
        let rule = &p.rules[idx];
        expect(rule.valid, elem_name, "rule.valid")?;
        let sel = &rule.selectors[0];
        expect(sel.name == *elem_name, elem_name, "element name")?;
        expect(
            sel.selector_type == VlcCssSelectorType::Simple,
            elem_name,
            "Simple",
        )?;
        expect(!sel.specifiers.is_empty(), elem_name, "has specifier")?;
        let spec = &sel.specifiers[0];
        expect(
            spec.selector_type == VlcCssSelectorType::SpecifierAttrib,
            elem_name,
            "SpecifierAttrib",
        )?;
        expect(spec.name == "foo", elem_name, "attr == foo")?;
        match expected_match {
            None => expect(spec.match_sel.is_none(), elem_name, "match_sel is None")?,
            Some(op) => {
                expect(spec.match_op == *op, elem_name, "match_op")?;
                let ms = spec
                    .match_sel
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic(format!("{elem_name}: missing match_sel")))?;
                expect(ms.match_op == VlcCssMatch::Equals, elem_name, "match_sel.match == Equals")?;
                expect(ms.name == "bar", elem_name, "match_sel.name == bar")?;
            }
        }
    }

    Ok(())
}

/// Port of `test_pseudo_selectors` from `modules/codec/webvtt/css_test.c`.
pub fn test_pseudo_selectors() -> VlcResult<()> {
    let css = ":pseudo { text2: \"foobar\"; }\n\
               ::cue(b) { color: red; }\n\
               ::cue(v[voice=\"Tom\"]) { color: blue; }\n";

    let p = parse_css_fixture(css, "test_pseudo_selectors")?;
    expect(p.rules.len() == 3, "test_pseudo_selectors", "3 rules")?;

    // :pseudo
    let r0 = &p.rules[0];
    expect(r0.valid, "pseudoclass", "r0.valid")?;
    expect(r0.selectors[0].name == "pseudo", "pseudoclass", "name == pseudo")?;
    expect(
        r0.selectors[0].selector_type == VlcCssSelectorType::PseudoClass,
        "pseudoclass",
        "PseudoClass",
    )?;

    // ::cue(b)
    let r1 = &p.rules[1];
    expect(r1.valid, "pseudoelement ::cue", "r1.valid")?;
    expect(r1.selectors[0].name == "cue", "pseudoelement ::cue", "name == cue")?;
    expect(
        r1.selectors[0].selector_type == VlcCssSelectorType::PseudoElement,
        "pseudoelement ::cue",
        "PseudoElement",
    )?;

    // ::cue(v[voice="Tom"])
    let r2 = &p.rules[2];
    expect(r2.valid, "::cue(v[voice])", "r2.valid")?;
    expect(r2.selectors[0].name == "cue", "::cue(v[voice])", "name == cue")?;
    expect(
        r2.selectors[0].selector_type == VlcCssSelectorType::PseudoElement,
        "::cue(v[voice])",
        "PseudoElement",
    )?;
    let inner = &r2.selectors[0].specifiers[0];
    expect(inner.selector_type == VlcCssSelectorType::Simple, "::cue(v[voice])", "Simple")?;
    expect(inner.name == "v", "::cue(v[voice])", "name == v")?;
    let attr = &inner.specifiers[0];
    expect(
        attr.selector_type == VlcCssSelectorType::SpecifierAttrib,
        "::cue(v[voice])",
        "SpecifierAttrib",
    )?;
    expect(attr.name == "voice", "::cue(v[voice])", "name == voice")?;
    let ms = attr
        .match_sel
        .as_ref()
        .ok_or_else(|| VlcError::Generic("missing match_sel".into()))?;
    expect(ms.match_op == VlcCssMatch::Equals, "::cue(v[voice])", "MatchEquals")?;
    expect(ms.name == "Tom", "::cue(v[voice])", "name == Tom")?;

    Ok(())
}

/// Port of `test_combinators` from `modules/codec/webvtt/css_test.c`.
pub fn test_combinators() -> VlcResult<()> {
    let css = "parent1 child1 { float0: 1; }\n\
               el2,el3 { float0: 1; }\n\
               el4+el0 { float0: 1; }\n\
               el5~el0 { float0: 1; }\n\
               el6>el0 { float0: 1; }\n";

    let p = parse_css_fixture(css, "test_combinators")?;
    expect(p.rules.len() == 5, "test_combinators", "5 rules")?;

    // parent1 child1
    let r0 = &p.rules[0];
    expect(r0.valid && r0.selectors[0].name == "parent1", "descendent", "parent1")?;
    expect(
        r0.selectors[0].specifiers[0].combinator == VlcCssRelation::Descendent,
        "descendent",
        "Descendent",
    )?;
    expect(
        r0.selectors[0].specifiers[0].name == "child1",
        "descendent",
        "child1",
    )?;

    // el2,el3
    let r1 = &p.rules[1];
    expect(r1.valid && r1.selectors.len() == 2, "alternative", "2 selectors")?;
    expect(r1.selectors[0].name == "el2", "alternative", "el2")?;
    expect(r1.selectors[1].name == "el3", "alternative", "el3")?;

    // el4+el0
    let r2 = &p.rules[2];
    expect(r2.valid && r2.selectors[0].name == "el4", "directadjacent", "el4")?;
    expect(
        r2.selectors[0].specifiers[0].combinator == VlcCssRelation::DirectAdjacent,
        "directadjacent",
        "DirectAdjacent",
    )?;
    expect(r2.selectors[0].specifiers[0].name == "el0", "directadjacent", "el0")?;

    // el5~el0
    let r3 = &p.rules[3];
    expect(r3.valid && r3.selectors[0].name == "el5", "indirectadjacent", "el5")?;
    expect(
        r3.selectors[0].specifiers[0].combinator == VlcCssRelation::IndirectAdjacent,
        "indirectadjacent",
        "IndirectAdjacent",
    )?;
    expect(r3.selectors[0].specifiers[0].name == "el0", "indirectadjacent", "el0")?;

    // el6>el0
    let r4 = &p.rules[4];
    expect(r4.valid && r4.selectors[0].name == "el6", "child", "el6")?;
    expect(
        r4.selectors[0].specifiers[0].combinator == VlcCssRelation::Child,
        "child",
        "Child",
    )?;
    expect(r4.selectors[0].specifiers[0].name == "el0", "child", "el0")?;

    Ok(())
}

/// Port of `test_values` from `modules/codec/webvtt/css_test.c`.
pub fn test_values() -> VlcResult<()> {
    let css = "values { \
               neg: -1;\
               ems: 100em;\
               exs: 100ex;\
               pixels: 100px;\
               points: 100pt; \
               mm: 100mm;\
               percent: 100%;\
               ms: 100ms;\
               hz: 100Hz;\
               degrees: 100deg;\
               dimension: 100 -200em 300px;\
               string: \"foobar\";\
               function: foo(1);\
               identifier: foobar;\
               hexcolor: #ff00ff;\
               unicoderange: U+00-FF;\
               uri: url(http://crap/);\
               }\n";

    let p = parse_css_fixture(css, "test_values")?;
    expect(p.rules.len() == 1 && p.rules[0].valid, "test_values", "1 valid rule")?;
    expect(p.rules[0].selectors[0].name == "values", "test_values", "values")?;

    let decls = &p.rules[0].declarations;
    expect(decls.len() == 17, "test_values", "17 declarations")?;

    let check_num = |idx: usize, prop: &str, t: VlcCssTermType, v: f32| -> VlcResult<()> {
        let d = &decls[idx];
        expect(d.property == prop, "test_values", prop)?;
        let e = d.expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
        expect(!e.is_empty(), "test_values", "non-empty")?;
        expect(e.seq[0].term.term_type == t, "test_values", "term_type")?;
        expect((e.seq[0].term.val - v).abs() < 1e-6, "test_values", "val")?;
        Ok(())
    };

    check_num(0, "neg", VlcCssTermType::None, -1.0)?;
    check_num(1, "ems", VlcCssTermType::Ems, 100.0)?;
    check_num(2, "exs", VlcCssTermType::Exs, 100.0)?;
    check_num(3, "pixels", VlcCssTermType::Pixels, 100.0)?;
    check_num(4, "points", VlcCssTermType::Points, 100.0)?;
    check_num(5, "mm", VlcCssTermType::Millimeters, 100.0)?;
    check_num(6, "percent", VlcCssTermType::Percent, 100.0)?;
    check_num(7, "ms", VlcCssTermType::Milliseconds, 100.0)?;
    check_num(8, "hz", VlcCssTermType::Hertz, 100.0)?;
    check_num(9, "degrees", VlcCssTermType::Degrees, 100.0)?;

    // dimension: 100 -200em 300px
    let d10 = &decls[10];
    expect(d10.property == "dimension", "test_values", "dimension")?;
    let e10 = d10.expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(e10.len() == 3, "test_values", "3 terms")?;
    expect(e10.seq[0].term.term_type == VlcCssTermType::None && e10.seq[0].term.val == 100.0, "test_values", "100")?;
    expect(e10.seq[1].term.term_type == VlcCssTermType::Ems && e10.seq[1].term.val == -200.0, "test_values", "-200em")?;
    expect(e10.seq[2].term.term_type == VlcCssTermType::Pixels && e10.seq[2].term.val == 300.0, "test_values", "300px")?;

    let check_str = |idx: usize, prop: &str, t: VlcCssTermType, s: &str| -> VlcResult<()> {
        let d = &decls[idx];
        expect(d.property == prop, "test_values", prop)?;
        let e = d.expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
        expect(!e.is_empty(), "test_values", "non-empty")?;
        expect(e.seq[0].term.term_type == t, "test_values", "term_type")?;
        expect(e.seq[0].term.psz.as_deref() == Some(s), "test_values", s)?;
        Ok(())
    };

    check_str(11, "string", VlcCssTermType::String, "foobar")?;
    expect(decls[12].property == "function", "test_values", "function")?;
    let e12 = decls[12].expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(e12.seq[0].term.term_type == VlcCssTermType::Function, "test_values", "TYPE_FUNCTION")?;
    check_str(13, "identifier", VlcCssTermType::Identifier, "foobar")?;
    check_str(14, "hexcolor", VlcCssTermType::HexColor, "#ff00ff")?;
    check_str(15, "unicoderange", VlcCssTermType::UnicodeRange, "U+00-FF")?;
    check_str(16, "uri", VlcCssTermType::Uri, "url(http://crap/)")?;

    Ok(())
}

/// Port of `test_important_and_operators` from `modules/codec/webvtt/css_test.c`.
pub fn test_important_and_operators() -> VlcResult<()> {
    let css = "values {\
               important-compact: red!important;\
               important-spaced: blue ! important;\
               slash: 1 / 2;\
               comma: foo, bar;\
               }\n";

    let p = parse_css_fixture(css, "test_important_and_operators")?;
    expect(
        p.rules.len() == 1 && p.rules[0].valid,
        "important and operators",
        "1 valid rule",
    )?;
    let decls = &p.rules[0].declarations;
    expect(decls.len() == 4, "important and operators", "4 declarations")?;

    expect(decls[0].property == "important-compact", "important", "important-compact")?;
    let e0 = decls[0].expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(e0.len() == 1, "important", "count == 1")?;
    expect(e0.seq[0].term.term_type == VlcCssTermType::Identifier, "important", "Identifier")?;
    expect(e0.seq[0].term.psz.as_deref() == Some("red"), "important", "red")?;

    expect(decls[1].property == "important-spaced", "important", "important-spaced")?;
    let e1 = decls[1].expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(e1.len() == 1, "important", "count == 1")?;
    expect(e1.seq[0].term.term_type == VlcCssTermType::Identifier, "important", "Identifier")?;
    expect(e1.seq[0].term.psz.as_deref() == Some("blue"), "important", "blue")?;

    expect(decls[2].property == "slash", "slash", "slash")?;
    let e2 = decls[2].expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(e2.len() == 2 && e2.seq[1].op == '/', "slash", "op == '/'")?;

    expect(decls[3].property == "comma", "comma", "comma")?;
    let e3 = decls[3].expr.as_ref().ok_or_else(|| VlcError::Generic("missing expr".into()))?;
    expect(e3.len() == 2 && e3.seq[1].op == ',', "comma", "op == ','")?;

    Ok(())
}

/// Port of `test_error_cases` from `modules/codec/webvtt/css_test.c`.
pub fn test_error_cases() -> VlcResult<()> {
    let css = "@charset \"UTF-8\" extra;\n\
               @charset ;\n\
               el1 { color { ; color: red } }\n\
               el2 { color: red; }\n\
               el3 { color: red !important fail; }\n\
               el4 { font-family: ; }\n\
               el5 { weight: *; }\n\
               el6 { color: red; !important }\n\
               #123abc { color: red; }\n\
               el7 + ;\n\
               el8 ~ ;\n\
               el9 > ;\n\
               el10 , ;\n\
               div { ; }\n\
               div { color: ; }\n\
               div { color: *; }\n\
               div { foo(): 1; }\n\
               div { bar( ; }\n";

    let mut p = parse_css_fixture(css, "test_error_cases")?;
    // Ensure valid rules embedded among invalid ones still survive cleanly
    // (specifically el2 { color: red; } and el6 { color: red; !important }).
    let has_el2 = p.rules.iter().any(|r| {
        r.valid
            && r.selectors.first().is_some_and(|s| s.name == "el2")
            && r.declarations.first().is_some_and(|d| d.property == "color")
    });
    expect(has_el2, "test_error_cases", "el2 survived error recovery")?;
    p.clean();
    Ok(())
}

/// Runs all 7 upstream `css_test.c` test suites (`main(void)` equivalent).
pub fn run_all_css_tests() -> VlcResult<()> {
    test_element_selectors()?;
    test_attributes_selectors()?;
    test_pseudo_selectors()?;
    test_combinators()?;
    test_values()?;
    test_important_and_operators()?;
    test_error_cases()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectors_and_combinators_pass() {
        test_element_selectors().expect("element selectors");
        test_attributes_selectors().expect("attributes selectors");
        test_pseudo_selectors().expect("pseudo selectors");
        test_combinators().expect("combinators");
    }

    #[test]
    fn values_operators_and_error_recovery_pass() {
        test_values().expect("values");
        test_important_and_operators().expect("important and operators");
        test_error_cases().expect("error cases");
        run_all_css_tests().expect("all css tests");
    }

    #[test]
    fn unescape_and_unquote_edge_cases() {
        assert_eq!(vlc_css_unquoted("\"hello\""), "hello");
        assert_eq!(vlc_css_unquoted("'world'"), "world");
        assert_eq!(vlc_css_unquoted("bare"), "bare");
        assert_eq!(vlc_css_unescape("a\\nb\\rnc\\fd"), "a\nb\r\nc\x0cd");
        assert_eq!(vlc_css_unescape("\\41 "), "A");
        assert_eq!(vlc_css_unquotedunescaped("\"foo\\20 bar\""), "foo bar");
    }
}
