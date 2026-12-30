//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/css_parser.c`
//! (including the simplified CSS AST structures from `css_parser.h` and the
//! self-contained CSS lexer/grammar engine from `CSSLexer.l` / `CSSGrammar.y`).
//!
//! Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

#![allow(dead_code)]

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt::Write as _;

/// CSS term type (`vlc_css_term_t::type` in `css_parser.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcCssTermType {
    /// Invalid term (e.g. stray `#` in `color: #;`).
    Invalid = 0,
    /// Unitless numeric value (`TYPE_NONE`).
    #[default]
    None = 0x100, // Note: C defines TYPE_INVALID and TYPE_NONE both as 0; use `is_none_or_invalid()` / `is_string_type()`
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
    /// Returns the numeric code matching the C enum layout (mapping both `Invalid` and `None` to 0).
    pub const fn c_code(self) -> u32 {
        match self {
            Self::Invalid | Self::None => 0,
            _ => self as u32,
        }
    }

    /// Returns `true` if the term carries a string payload (`type >= TYPE_STRING` in C).
    pub const fn is_string_type(self) -> bool {
        self.c_code() >= Self::String.c_code()
    }
}

/// CSS term (`vlc_css_term_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssTerm {
    pub val: f32,
    pub psz: Option<String>,
    pub function: Option<Box<VlcCssExpr>>,
    pub term_type: VlcCssTermType,
}

impl VlcCssTerm {
    /// Creates a numeric term.
    pub fn numeric(term_type: VlcCssTermType, val: f32) -> Self {
        Self {
            val,
            psz: None,
            function: None,
            term_type,
        }
    }

    /// Creates a string-valued term.
    pub fn with_string(term_type: VlcCssTermType, s: impl Into<String>) -> Self {
        Self {
            val: 0.0,
            psz: Some(s.into()),
            function: None,
            term_type,
        }
    }

    /// Creates a function term.
    pub fn with_function(name: impl Into<String>, args: Option<Box<VlcCssExpr>>) -> Self {
        Self {
            val: 0.0,
            psz: Some(name.into()),
            function: args,
            term_type: VlcCssTermType::Function,
        }
    }

    /// Releases owned inner fields and resets the term (`vlc_css_term_Clean`).
    pub fn clean(&mut self) {
        if self.term_type.is_string_type() {
            self.psz = None;
        }
        if self.term_type == VlcCssTermType::Function {
            self.function = None;
        }
        self.val = 0.0;
        self.term_type = VlcCssTermType::None;
    }

    fn debug_fmt(&self, out: &mut String, depth: usize) {
        for _ in 0..depth {
            out.push(' ');
        }
        out.push_str("term: ");
        if self.term_type.is_string_type() {
            let s = self.psz.as_deref().unwrap_or("");
            let _ = writeln!(out, "{:x} {}", self.term_type.c_code(), s);
            if self.term_type == VlcCssTermType::Function
                && let Some(func) = &self.function
            {
                func.debug_fmt(out, depth + 1);
            }
        } else {
            let _ = writeln!(out, "{:x} {}", self.term_type.c_code(), self.val);
        }
    }
}

/// Cleans a `VlcCssTerm` (`vlc_css_term_Clean`).
pub fn vlc_css_term_clean(term: &mut VlcCssTerm) {
    term.clean();
}

/// Element of a CSS expression sequence.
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
    /// Creates a new expression initialized with a single term (`vlc_css_expression_New`).
    pub fn new(term: VlcCssTerm) -> Self {
        let mut expr = Self::default();
        expr.add_term('\0', term);
        expr
    }

    /// Appends a term with the preceding operator (`vlc_css_expression_AddTerm`).
    pub fn add_term(&mut self, op: char, term: VlcCssTerm) -> bool {
        self.seq.push(VlcCssExprItem { op, term });
        true
    }

    /// Clears all terms (`vlc_css_expression_Delete` helper).
    pub fn clear(&mut self) {
        for item in &mut self.seq {
            item.term.clean();
        }
        self.seq.clear();
    }

    fn debug_fmt(&self, out: &mut String, depth: usize) {
        for _ in 0..depth {
            out.push(' ');
        }
        out.push_str("expression: \n");
        for item in &self.seq {
            item.term.debug_fmt(out, depth + 1);
        }
    }
}

pub fn vlc_css_expression_new(term: VlcCssTerm) -> VlcCssExpr {
    VlcCssExpr::new(term)
}

pub fn vlc_css_expression_add_term(expr: &mut VlcCssExpr, op: char, term: VlcCssTerm) -> bool {
    expr.add_term(op, term)
}

pub fn vlc_css_expression_delete(expr: Option<Box<VlcCssExpr>>) {
    drop(expr);
}

/// CSS declaration (`vlc_css_declaration_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssDeclaration {
    pub psz_property: String,
    pub expr: Option<Box<VlcCssExpr>>,
    pub p_next: Option<Box<VlcCssDeclaration>>,
}

impl Drop for VlcCssDeclaration {
    fn drop(&mut self) {
        // Iterative drop prevents stack overflow on long declaration chains.
        let mut cur = self.p_next.take();
        while let Some(mut node) = cur {
            cur = node.p_next.take();
        }
    }
}

impl VlcCssDeclaration {
    /// Creates a new declaration for `property` (`vlc_css_declaration_New`).
    pub fn new(property: &str) -> Self {
        Self {
            psz_property: property.to_owned(),
            expr: None,
            p_next: None,
        }
    }

    /// Appends another declaration chain to the end of `self` (`vlc_css_declarations_Append`).
    pub fn append(&mut self, other: VlcCssDeclaration) {
        let mut insert = &mut self.p_next;
        while let Some(node) = insert {
            insert = &mut node.p_next;
        }
        *insert = Some(Box::new(other));
    }

    fn debug_fmt(&self, out: &mut String, depth: usize) {
        let mut cur = Some(self);
        while let Some(decl) = cur {
            for _ in 0..depth {
                out.push(' ');
            }
            let _ = writeln!(out, "declaration: {}", decl.psz_property);
            if let Some(expr) = &decl.expr {
                expr.debug_fmt(out, depth + 1);
            }
            cur = decl.p_next.as_deref();
        }
    }
}

pub fn vlc_css_declaration_new(psz: &str) -> VlcCssDeclaration {
    VlcCssDeclaration::new(psz)
}

pub fn vlc_css_declarations_append(a: &mut VlcCssDeclaration, b: VlcCssDeclaration) {
    a.append(b);
}

pub fn vlc_css_declarations_delete(decl: Option<Box<VlcCssDeclaration>>) {
    drop(decl);
}

/// Attribute matching operator (`enum vlc_css_match_e`).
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
    /// Returns the character representation used in debug output.
    pub const fn as_char(self) -> char {
        self as u8 as char
    }
}

/// Selector / specifier kind (`vlc_css_selector_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcCssSelectorType {
    #[default]
    Simple = 0,
    PseudoClass,
    PseudoElement,
    SpecifierId,
    SpecifierClass,
    SpecifierAttrib,
}

/// CSS selector node (`vlc_css_selector_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcCssSelector {
    pub psz_name: String,
    pub selector_type: VlcCssSelectorType,
    pub specifiers: Option<Box<VlcCssSelector>>,
    pub match_op: VlcCssMatch,
    pub p_matchsel: Option<Box<VlcCssSelector>>,
    pub combinator: VlcCssRelation,
    pub p_next: Option<Box<VlcCssSelector>>,
}

impl Drop for VlcCssSelector {
    fn drop(&mut self) {
        // Iterative teardown of linked selector lists to avoid deep recursion.
        let mut stack = Vec::new();
        if let Some(n) = self.p_next.take() {
            stack.push(n);
        }
        if let Some(s) = self.specifiers.take() {
            stack.push(s);
        }
        if let Some(m) = self.p_matchsel.take() {
            stack.push(m);
        }
        while let Some(mut node) = stack.pop() {
            if let Some(n) = node.p_next.take() {
                stack.push(n);
            }
            if let Some(s) = node.specifiers.take() {
                stack.push(s);
            }
            if let Some(m) = node.p_matchsel.take() {
                stack.push(m);
            }
        }
    }
}

impl VlcCssSelector {
    /// Creates a new selector (`vlc_css_selector_New`).
    pub fn new(selector_type: VlcCssSelectorType, name: &str) -> Self {
        Self {
            psz_name: name.to_owned(),
            selector_type,
            specifiers: None,
            match_op: VlcCssMatch::Equals,
            p_matchsel: None,
            combinator: VlcCssRelation::SelfRel,
            p_next: None,
        }
    }

    /// Appends `other` onto the `p_next` chain (`vlc_css_selector_Append`).
    pub fn append(&mut self, other: VlcCssSelector) {
        let mut insert = &mut self.p_next;
        while let Some(node) = insert {
            insert = &mut node.p_next;
        }
        *insert = Some(Box::new(other));
    }

    /// Appends `spec` onto the `specifiers` chain (`vlc_css_selector_AddSpecifier`).
    pub fn add_specifier(&mut self, spec: VlcCssSelector) {
        let mut insert = &mut self.specifiers;
        while let Some(node) = insert {
            insert = &mut node.p_next;
        }
        *insert = Some(Box::new(spec));
    }

    fn debug_fmt(&self, out: &mut String, depth: usize) {
        let mut cur = Some(self);
        while let Some(sel) = cur {
            for _ in 0..depth {
                out.push(' ');
            }
            let _ = writeln!(out, "selector {}{}:", sel.combinator.as_char(), sel.psz_name);
            if let Some(matchsel) = &sel.p_matchsel {
                matchsel.debug_fmt(out, depth + 1);
            }
            if let Some(spec) = &sel.specifiers {
                spec.debug_fmt(out, depth + 1);
            }
            cur = sel.p_next.as_deref();
        }
    }
}

pub fn vlc_css_selector_new(selector_type: VlcCssSelectorType, psz: &str) -> VlcCssSelector {
    VlcCssSelector::new(selector_type, psz)
}

pub fn vlc_css_selector_append(a: &mut VlcCssSelector, b: VlcCssSelector) {
    a.append(b);
}

pub fn vlc_css_selector_add_specifier(sel: &mut VlcCssSelector, spec: VlcCssSelector) {
    sel.add_specifier(spec);
}

pub fn vlc_css_selectors_delete(sel: Option<Box<VlcCssSelector>>) {
    drop(sel);
}

/// CSS rule (`vlc_css_rule_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssRule {
    pub b_valid: bool,
    pub p_selectors: Option<Box<VlcCssSelector>>,
    pub p_declarations: Option<Box<VlcCssDeclaration>>,
    pub p_next: Option<Box<VlcCssRule>>,
}

impl Drop for VlcCssRule {
    fn drop(&mut self) {
        let mut cur = self.p_next.take();
        while let Some(mut node) = cur {
            cur = node.p_next.take();
        }
    }
}

impl VlcCssRule {
    /// Creates an empty rule (`vlc_css_rule_New`).
    pub fn new() -> Self {
        Self::default()
    }

    fn debug_fmt(&self, out: &mut String, depth: usize) {
        let mut j = 0usize;
        let mut cur = Some(self);
        while let Some(rule) = cur {
            for _ in 0..depth {
                out.push(' ');
            }
            let _ = writeln!(out, "rule {}:", j);
            j += 1;
            if let Some(sel) = &rule.p_selectors {
                sel.debug_fmt(out, depth + 1);
            }
            if let Some(decl) = &rule.p_declarations {
                decl.debug_fmt(out, depth + 1);
            }
            cur = rule.p_next.as_deref();
        }
    }
}

pub fn vlc_css_rule_new() -> VlcCssRule {
    VlcCssRule::new()
}

pub fn vlc_css_rules_delete(rule: Option<Box<VlcCssRule>>) {
    drop(rule);
}

/// CSS parser state holding parsed rules (`vlc_css_parser_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssParser {
    pub rules: Option<Box<VlcCssRule>>,
}

impl VlcCssParser {
    /// Creates and initializes a new CSS parser (`vlc_css_parser_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the parser to an empty state (`vlc_css_parser_Init`).
    pub fn init(&mut self) {
        self.rules = None;
    }

    /// Releases all parsed rules (`vlc_css_parser_Clean`).
    pub fn clean(&mut self) {
        self.rules = None;
    }

    /// Appends a rule to the parser's rule list (`vlc_css_parser_AddRule`).
    pub fn add_rule(&mut self, rule: VlcCssRule) {
        let mut insert = &mut self.rules;
        while let Some(node) = insert {
            insert = &mut node.p_next;
        }
        *insert = Some(Box::new(rule));
    }

    /// Formats the parsed rules into a debug string (`vlc_css_parser_Debug`).
    pub fn debug_string(&self) -> String {
        let mut out = String::new();
        if let Some(rule) = &self.rules {
            rule.debug_fmt(&mut out, 0);
        }
        out
    }

    /// Iterates over all parsed rules in order.
    pub fn iter_rules(&self) -> impl Iterator<Item = &VlcCssRule> {
        RuleIter {
            next: self.rules.as_deref(),
        }
    }

    /// Parses raw CSS bytes (`vlc_css_parser_ParseBytes`).
    pub fn parse_bytes(&mut self, data: &[u8]) -> bool {
        let tokens = CssLexer::new(data).tokenize_all();
        let mut parser = CssGrammarParser::new(&tokens, self);
        parser.parse_stylesheet()
    }

    /// Parses a CSS string (`vlc_css_parser_ParseString`).
    pub fn parse_string(&mut self, css: &str) -> bool {
        self.parse_bytes(css.as_bytes())
    }
}

struct RuleIter<'a> {
    next: Option<&'a VlcCssRule>,
}

impl<'a> Iterator for RuleIter<'a> {
    type Item = &'a VlcCssRule;

    fn next(&mut self) -> Option<Self::Item> {
        let cur = self.next?;
        self.next = cur.p_next.as_deref();
        Some(cur)
    }
}

pub fn vlc_css_parser_init(parser: &mut VlcCssParser) {
    parser.init();
}

pub fn vlc_css_parser_clean(parser: &mut VlcCssParser) {
    parser.clean();
}

pub fn vlc_css_parser_add_rule(parser: &mut VlcCssParser, rule: VlcCssRule) {
    parser.add_rule(rule);
}

pub fn vlc_css_parser_debug(parser: &VlcCssParser) -> String {
    parser.debug_string()
}

pub fn vlc_css_parser_parse_bytes(parser: &mut VlcCssParser, data: &[u8]) -> bool {
    parser.parse_bytes(data)
}

pub fn vlc_css_parser_parse_string(parser: &mut VlcCssParser, css: &str) -> bool {
    parser.parse_string(css)
}

/// Encodes a UCS-4 code point using VLC's `CodePointToUTF8` (1..=6 bytes) into `out`.
///
/// Returns the number of bytes written.
pub fn code_point_to_utf8(ucs4: u32, out: &mut [u8; 6]) -> usize {
    if ucs4 <= 0x7F {
        out[0] = ucs4 as u8;
        1
    } else if ucs4 <= 0x7FF {
        out[0] = 0xC0 | ((ucs4 >> 6) as u8);
        out[1] = 0x80 | ((ucs4 & 0x3F) as u8);
        2
    } else if ucs4 <= 0xFFFF {
        out[0] = 0xE0 | ((ucs4 >> 12) as u8);
        out[1] = 0x80 | (((ucs4 >> 6) & 0x3F) as u8);
        out[2] = 0x80 | ((ucs4 & 0x3F) as u8);
        3
    } else if ucs4 <= 0x1F_FFFF {
        out[0] = 0xF0 | ((ucs4 >> 18) as u8);
        out[1] = 0x80 | (((ucs4 >> 12) & 0x3F) as u8);
        out[2] = 0x80 | (((ucs4 >> 6) & 0x3F) as u8);
        out[3] = 0x80 | ((ucs4 & 0x3F) as u8);
        4
    } else if ucs4 <= 0x3FF_FFFF {
        out[0] = 0xF8 | ((ucs4 >> 24) as u8);
        out[1] = 0x80 | (((ucs4 >> 18) & 0x3F) as u8);
        out[2] = 0x80 | (((ucs4 >> 12) & 0x3F) as u8);
        out[3] = 0x80 | (((ucs4 >> 6) & 0x3F) as u8);
        out[4] = 0x80 | ((ucs4 & 0x3F) as u8);
        5
    } else {
        out[0] = 0xFC | ((ucs4 >> 30) as u8);
        out[1] = 0x80 | (((ucs4 >> 24) & 0x3F) as u8);
        out[2] = 0x80 | (((ucs4 >> 18) & 0x3F) as u8);
        out[3] = 0x80 | (((ucs4 >> 12) & 0x3F) as u8);
        out[4] = 0x80 | (((ucs4 >> 6) & 0x3F) as u8);
        out[5] = 0x80 | ((ucs4 & 0x3F) as u8);
        6
    }
}

/// Unescapes a CSS byte slice following `vlc_css_unescape` semantics.
pub fn vlc_css_unescape_bytes(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut r = 0usize;
    let len = input.len();

    while r < len {
        if input[r] == b'\\' {
            r += 1;
            if r >= len {
                break;
            }
            match input[r] {
                b'n' => {
                    out.push(b'\n');
                    r += 1;
                }
                b'r' => {
                    out.push(b'\r');
                    if r + 1 < len && input[r + 1] == b'n' {
                        out.push(b'\n');
                        r += 1;
                    }
                    r += 1;
                }
                b'f' => {
                    out.push(0x0C);
                    r += 1;
                }
                b if b.is_ascii_hexdigit() => {
                    let start = r;
                    let mut count = 0usize;
                    while count < 6 && r < len && input[r].is_ascii_hexdigit() {
                        r += 1;
                        count += 1;
                    }
                    let hex_str = std::str::from_utf8(&input[start..r]).unwrap_or("0");
                    let val = u32::from_str_radix(hex_str, 16).unwrap_or(0);
                    if count < 6 && r < len && input[r] == b' ' {
                        r += 1;
                    }
                    let mut buf = [0u8; 6];
                    let n = code_point_to_utf8(val, &mut buf);
                    out.extend_from_slice(&buf[..n]);
                }
                _ => {
                    // Matches C `vlc_css_unescape`: the backslash is consumed and the
                    // following byte is processed on the next iteration.
                }
            }
        } else {
            out.push(input[r]);
            r += 1;
        }
    }

    out
}

/// Unescapes a CSS string (`vlc_css_unescape` / `vlc_css_unescaped`).
pub fn vlc_css_unescaped(s: &str) -> String {
    let bytes = vlc_css_unescape_bytes(s.as_bytes());
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Unescapes a `String` in place (`vlc_css_unescape`).
pub fn vlc_css_unescape(s: &mut String) {
    *s = vlc_css_unescaped(s);
}

/// Strips matching surrounding single or double quotes (`vlc_css_unquoted`).
pub fn vlc_css_unquoted(s: &str) -> String {
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && (bytes[0] == b'\'' || bytes[0] == b'"') && bytes[bytes.len() - 1] == bytes[0] {
        s[1..s.len() - 1].to_owned()
    } else {
        s.to_owned()
    }
}

/// Strips matching quotes and then unescapes (`vlc_css_unquotedunescaped`).
pub fn vlc_css_unquotedunescaped(s: &str) -> String {
    let unquoted = vlc_css_unquoted(s);
    vlc_css_unescaped(&unquoted)
}

/// Formats debug output for CSS declarations (`css_properties_Debug`).
pub fn css_properties_debug(decl: &VlcCssDeclaration) -> String {
    let mut out = format!("set {} to ", decl.psz_property);
    if let Some(expr) = &decl.expr {
        for item in &expr.seq {
            let s = item.term.psz.as_deref().unwrap_or("(null)");
            let _ = write!(out, "term {} ", s);
        }
    }
    out.push('\n');
    out
}

/// Formats debug output for a CSS selector (`css_selector_Debug`).
pub fn css_selector_debug(sel: &VlcCssSelector) -> String {
    let mut out = String::from("select its ");
    match sel.combinator {
        VlcCssRelation::Descendent => out.push_str("descendent"),
        VlcCssRelation::DirectAdjacent => out.push_str("adjacent"),
        VlcCssRelation::IndirectAdjacent => out.push_str("indirect adjacent"),
        VlcCssRelation::Child => out.push_str("child"),
        VlcCssRelation::SelfRel => {}
    }
    out.push_str(" nodes matching filter: ");
    match sel.selector_type {
        VlcCssSelectorType::Simple => {
            let _ = writeln!(out, "<{}>", sel.psz_name);
        }
        VlcCssSelectorType::PseudoClass => {
            let _ = writeln!(out, ":{}", sel.psz_name);
        }
        VlcCssSelectorType::PseudoElement => {
            let _ = writeln!(out, "::{}", sel.psz_name);
        }
        VlcCssSelectorType::SpecifierId => {
            let _ = writeln!(out, "{}", sel.psz_name);
        }
        VlcCssSelectorType::SpecifierClass => {
            let _ = writeln!(out, ".{}", sel.psz_name);
        }
        VlcCssSelectorType::SpecifierAttrib => {
            let _ = writeln!(out, "[{}]", sel.psz_name);
        }
    }
    out
}

/// Formats debug output for a CSS rule (`css_rule_Debug`).
pub fn css_rule_debug(rule: Option<&VlcCssRule>) -> String {
    let Some(rule) = rule else {
        return String::new();
    };
    let mut out = String::from("add for rule nodes:\n");
    let mut sel_opt = rule.p_selectors.as_deref();
    while let Some(sel) = sel_opt {
        out.push_str(&css_selector_debug(sel));
        let mut spec_opt = sel.specifiers.as_deref();
        while let Some(spec) = spec_opt {
            out.push_str(&css_selector_debug(spec));
            spec_opt = spec.p_next.as_deref();
        }
        if sel.p_next.is_some() {
            out.push_str("add nodes\n");
        }
        sel_opt = sel.p_next.as_deref();
    }

    let mut decl_opt = rule.p_declarations.as_deref();
    while let Some(decl) = decl_opt {
        out.push_str(&css_properties_debug(decl));
        decl_opt = decl.p_next.as_deref();
    }
    out
}

// ============================================================================
// Self-contained CSS Lexer & Parser (from CSSLexer.l + CSSGrammar.y)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
enum CssToken {
    Whitespace,
    Cdo,
    Cdc,
    Includes,
    DashMatch,
    BeginsWith,
    EndsWith,
    Contains,
    String(String),
    Ident(String),
    IdSel(String),
    Hash(String),
    FontFaceSym,
    CharsetSym,
    ImportantSym,
    Length(VlcCssTerm),
    Angle(VlcCssTerm),
    Time(VlcCssTerm),
    Freq(VlcCssTerm),
    Dimen(VlcCssTerm),
    Percentage(VlcCssTerm),
    Number(VlcCssTerm),
    Uri(String),
    Function(String),
    UnicodeRange(String),
    Char(char),
    Eof,
}

struct CssLexer<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> CssLexer<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn tokenize_all(&mut self) -> Vec<CssToken> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token();
            let is_eof = matches!(tok, CssToken::Eof);
            tokens.push(tok);
            if is_eof {
                break;
            }
        }
        tokens
    }

    fn is_ws(b: u8) -> bool {
        matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0C')
    }

    fn nl_len(bytes: &[u8], i: usize) -> usize {
        if i >= bytes.len() {
            return 0;
        }
        match bytes[i] {
            b'\r' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    2
                } else {
                    1
                }
            }
            b'\n' | b'\x0C' => 1,
            _ => 0,
        }
    }

    fn match_escape(bytes: &[u8], i: usize) -> Option<usize> {
        if i + 1 >= bytes.len() || bytes[i] != b'\\' {
            return None;
        }
        let b1 = bytes[i + 1];
        if b1.is_ascii_hexdigit() {
            let mut cur = i + 1;
            let mut count = 0usize;
            while count < 6 && cur < bytes.len() && bytes[cur].is_ascii_hexdigit() {
                cur += 1;
                count += 1;
            }
            if cur < bytes.len() && Self::is_ws(bytes[cur]) {
                cur += 1;
            }
            Some(cur)
        } else if (0x20..=0x7E).contains(&b1) || b1 >= 0x80 {
            Some(i + 2)
        } else {
            None
        }
    }

    fn match_nmstart(bytes: &[u8], i: usize) -> Option<usize> {
        if i >= bytes.len() {
            return None;
        }
        let b = bytes[i];
        if b.is_ascii_alphabetic() || b >= 0x80 {
            Some(i + 1)
        } else if b == b'\\' {
            Self::match_escape(bytes, i)
        } else {
            None
        }
    }

    fn match_nmchar(bytes: &[u8], i: usize) -> Option<usize> {
        if i >= bytes.len() {
            return None;
        }
        let b = bytes[i];
        if b.is_ascii_alphanumeric() || b == b'-' || b >= 0x80 {
            Some(i + 1)
        } else if b == b'\\' {
            Self::match_escape(bytes, i)
        } else {
            None
        }
    }

    fn match_ident(bytes: &[u8], i: usize) -> Option<usize> {
        let mut cur = i;
        if cur < bytes.len() && bytes[cur] == b'-' {
            cur += 1;
        }
        cur = Self::match_nmstart(bytes, cur)?;
        while let Some(next) = Self::match_nmchar(bytes, cur) {
            cur = next;
        }
        Some(cur)
    }

    fn match_name(bytes: &[u8], i: usize) -> Option<usize> {
        let mut cur = Self::match_nmchar(bytes, i)?;
        while let Some(next) = Self::match_nmchar(bytes, cur) {
            cur = next;
        }
        Some(cur)
    }

    fn match_num(bytes: &[u8], i: usize) -> Option<usize> {
        if i >= bytes.len() {
            return None;
        }
        let mut cur = i;
        let has_leading_digits = bytes[cur].is_ascii_digit();
        while cur < bytes.len() && bytes[cur].is_ascii_digit() {
            cur += 1;
        }
        if cur + 1 < bytes.len() && bytes[cur] == b'.' && bytes[cur + 1].is_ascii_digit() {
            cur += 1;
            while cur < bytes.len() && bytes[cur].is_ascii_digit() {
                cur += 1;
            }
            return Some(cur);
        }
        if has_leading_digits {
            Some(cur)
        } else {
            None
        }
    }

    fn match_string(bytes: &[u8], i: usize) -> Option<usize> {
        if i >= bytes.len() {
            return None;
        }
        let quote = bytes[i];
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let mut cur = i + 1;
        while cur < bytes.len() {
            let b = bytes[cur];
            if b == quote {
                return Some(cur + 1);
            }
            if b == b'\\' {
                let nl = Self::nl_len(bytes, cur + 1);
                if nl > 0 {
                    cur += 1 + nl;
                    continue;
                }
                if let Some(next) = Self::match_escape(bytes, cur) {
                    cur = next;
                    continue;
                }
                return None;
            }
            let allowed = b == b'\t'
                || b == b' '
                || b == b'!'
                || (b >= b'#' && b <= b'&')
                || (quote == b'"' && b == b'\'')
                || (quote == b'\'' && b == b'"')
                || (b >= b'(' && b <= b'~')
                || b >= 0x80;
            if allowed {
                cur += 1;
            } else {
                return None;
            }
        }
        None
    }

    fn match_url(bytes: &[u8], i: usize) -> Option<usize> {
        if i + 4 > bytes.len() || !bytes[i..i + 4].eq_ignore_ascii_case(b"url(") {
            return None;
        }
        let mut cur = i + 4;
        while cur < bytes.len() && Self::is_ws(bytes[cur]) {
            cur += 1;
        }
        if let Some(end_str) = Self::match_string(bytes, cur) {
            cur = end_str;
        } else {
            while cur < bytes.len() {
                let b = bytes[cur];
                if b == b'\\' {
                    if let Some(next) = Self::match_escape(bytes, cur) {
                        cur = next;
                        continue;
                    }
                    break;
                }
                let is_url_ch = b == b'!'
                    || (b >= b'#' && b <= b'&')
                    || (b >= b'*' && b <= b'~')
                    || b >= 0x80;
                if is_url_ch {
                    cur += 1;
                } else {
                    break;
                }
            }
        }
        while cur < bytes.len() && Self::is_ws(bytes[cur]) {
            cur += 1;
        }
        if cur < bytes.len() && bytes[cur] == b')' {
            Some(cur + 1)
        } else {
            None
        }
    }

    fn match_unicode_range(bytes: &[u8], i: usize) -> Option<usize> {
        if i + 2 >= bytes.len() {
            return None;
        }
        if !(bytes[i] == b'u' || bytes[i] == b'U') || bytes[i + 1] != b'+' {
            return None;
        }
        let mut cur = i + 2;
        let mut hex_count = 0usize;
        let mut q_count = 0usize;
        while cur < bytes.len() && hex_count + q_count < 6 {
            let b = bytes[cur];
            if q_count == 0 && b.is_ascii_hexdigit() {
                hex_count += 1;
                cur += 1;
            } else if b == b'?' {
                q_count += 1;
                cur += 1;
            } else {
                break;
            }
        }
        if hex_count + q_count == 0 {
            return None;
        }
        if q_count == 0 && cur + 1 < bytes.len() && bytes[cur] == b'-' && bytes[cur + 1].is_ascii_hexdigit() {
            cur += 1;
            let mut end_hex = 0usize;
            while end_hex < 6 && cur < bytes.len() && bytes[cur].is_ascii_hexdigit() {
                end_hex += 1;
                cur += 1;
            }
        }
        Some(cur)
    }

    fn slice_lossy(&self, start: usize, end: usize) -> String {
        String::from_utf8_lossy(&self.bytes[start..end]).into_owned()
    }

    fn parse_f32(&self, start: usize, end: usize) -> f32 {
        let s = std::str::from_utf8(&self.bytes[start..end]).unwrap_or("0");
        s.parse::<f32>().unwrap_or(0.0)
    }

    fn parse_atoi_f32(&self, start: usize, end: usize) -> f32 {
        let s = std::str::from_utf8(&self.bytes[start..end]).unwrap_or("0");
        let int_part = s.split('.').next().unwrap_or("0");
        int_part.parse::<i32>().unwrap_or(0) as f32
    }

    fn next_token(&mut self) -> CssToken {
        loop {
            if self.pos >= self.bytes.len() {
                return CssToken::Eof;
            }
            let b = self.bytes[self.pos];

            // Skip CSS /* ... */ comments.
            if b == b'/' && self.pos + 1 < self.bytes.len() && self.bytes[self.pos + 1] == b'*' {
                let mut cur = self.pos + 2;
                let mut closed = false;
                while cur + 1 < self.bytes.len() {
                    if self.bytes[cur] == b'*' && self.bytes[cur + 1] == b'/' {
                        self.pos = cur + 2;
                        closed = true;
                        break;
                    }
                    cur += 1;
                }
                if closed {
                    continue;
                }
            }

            // Whitespace
            if Self::is_ws(b) {
                while self.pos < self.bytes.len() && Self::is_ws(self.bytes[self.pos]) {
                    self.pos += 1;
                }
                return CssToken::Whitespace;
            }

            // Multi-char operators & SGML markers
            if self.bytes[self.pos..].starts_with(b"<!--") {
                self.pos += 4;
                return CssToken::Cdo;
            }
            if self.bytes[self.pos..].starts_with(b"-->") {
                self.pos += 3;
                return CssToken::Cdc;
            }
            if self.bytes[self.pos..].starts_with(b"~=") {
                self.pos += 2;
                return CssToken::Includes;
            }
            if self.bytes[self.pos..].starts_with(b"|=") {
                self.pos += 2;
                return CssToken::DashMatch;
            }
            if self.bytes[self.pos..].starts_with(b"^=") {
                self.pos += 2;
                return CssToken::BeginsWith;
            }
            if self.bytes[self.pos..].starts_with(b"$=") {
                self.pos += 2;
                return CssToken::EndsWith;
            }
            if self.bytes[self.pos..].starts_with(b"*=") {
                self.pos += 2;
                return CssToken::Contains;
            }

            // Strings
            if let Some(end) = Self::match_string(self.bytes, self.pos) {
                let s = self.slice_lossy(self.pos, end);
                self.pos = end;
                return CssToken::String(vlc_css_unquotedunescaped(&s));
            }

            // @font-face / @charset
            if b == b'@' {
                if self.pos + 10 <= self.bytes.len()
                    && self.bytes[self.pos..self.pos + 10].eq_ignore_ascii_case(b"@font-face")
                {
                    self.pos += 10;
                    return CssToken::FontFaceSym;
                }
                if self.pos + 8 <= self.bytes.len()
                    && self.bytes[self.pos..self.pos + 8].eq_ignore_ascii_case(b"@charset")
                {
                    self.pos += 8;
                    return CssToken::CharsetSym;
                }
            }

            // !important
            if b == b'!' {
                let mut cur = self.pos + 1;
                while cur < self.bytes.len() && Self::is_ws(self.bytes[cur]) {
                    cur += 1;
                }
                if cur + 9 <= self.bytes.len()
                    && self.bytes[cur..cur + 9].eq_ignore_ascii_case(b"important")
                {
                    // Ensure we don't consume prefix of a longer identifier unless Flex would;
                    // in Flex "!"{w}important matches exactly "!important" (no trailing ident check).
                    self.pos = cur + 9;
                    return CssToken::ImportantSym;
                }
            }

            // Numbers and dimensioned numbers
            if let Some(num_end) = Self::match_num(self.bytes, self.pos) {
                let num_start = self.pos;
                let rest = &self.bytes[num_end..];

                if rest.first() == Some(&b'%') {
                    let val = self.parse_atoi_f32(num_start, num_end);
                    self.pos = num_end + 1;
                    return CssToken::Percentage(VlcCssTerm::numeric(VlcCssTermType::Percent, val));
                }

                if let Some(ident_end) = Self::match_ident(self.bytes, num_end) {
                    let unit = &self.bytes[num_end..ident_end];
                    self.pos = ident_end;
                    if unit.eq_ignore_ascii_case(b"em") {
                        return CssToken::Length(VlcCssTerm::numeric(
                            VlcCssTermType::Ems,
                            self.parse_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"ex") {
                        return CssToken::Length(VlcCssTerm::numeric(
                            VlcCssTermType::Exs,
                            self.parse_atoi_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"px") {
                        return CssToken::Length(VlcCssTerm::numeric(
                            VlcCssTermType::Pixels,
                            self.parse_atoi_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"cm") {
                        return CssToken::Length(VlcCssTerm::numeric(
                            VlcCssTermType::Millimeters,
                            self.parse_f32(num_start, num_end) * 10.0,
                        ));
                    } else if unit.eq_ignore_ascii_case(b"mm") {
                        return CssToken::Length(VlcCssTerm::numeric(
                            VlcCssTermType::Millimeters,
                            self.parse_atoi_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"in") {
                        return CssToken::Length(VlcCssTerm::numeric(
                            VlcCssTermType::Millimeters,
                            self.parse_f32(num_start, num_end) * 25.4,
                        ));
                    } else if unit.eq_ignore_ascii_case(b"pt") || unit.eq_ignore_ascii_case(b"pc") {
                        return CssToken::Length(VlcCssTerm::numeric(
                            VlcCssTermType::Points,
                            self.parse_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"deg") {
                        return CssToken::Angle(VlcCssTerm::numeric(
                            VlcCssTermType::Degrees,
                            self.parse_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"rad") {
                        return CssToken::Angle(VlcCssTerm::numeric(
                            VlcCssTermType::Degrees,
                            self.parse_f32(num_start, num_end) * 0.0174533,
                        ));
                    } else if unit.eq_ignore_ascii_case(b"grad") {
                        return CssToken::Angle(VlcCssTerm::numeric(
                            VlcCssTermType::Degrees,
                            self.parse_f32(num_start, num_end) * 1.1111111,
                        ));
                    } else if unit.eq_ignore_ascii_case(b"ms") {
                        return CssToken::Time(VlcCssTerm::numeric(
                            VlcCssTermType::Milliseconds,
                            self.parse_atoi_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"s") {
                        return CssToken::Time(VlcCssTerm::numeric(
                            VlcCssTermType::Milliseconds,
                            self.parse_atoi_f32(num_start, num_end) * 1000.0,
                        ));
                    } else if unit.eq_ignore_ascii_case(b"Hz") {
                        return CssToken::Freq(VlcCssTerm::numeric(
                            VlcCssTermType::Hertz,
                            self.parse_atoi_f32(num_start, num_end),
                        ));
                    } else if unit.eq_ignore_ascii_case(b"kHz") {
                        return CssToken::Freq(VlcCssTerm::numeric(
                            VlcCssTermType::Hertz,
                            self.parse_atoi_f32(num_start, num_end) * 1000.0,
                        ));
                    } else {
                        return CssToken::Dimen(VlcCssTerm::numeric(
                            VlcCssTermType::Dimension,
                            0.0,
                        ));
                    }
                }

                let val = self.parse_f32(num_start, num_end);
                self.pos = num_end;
                return CssToken::Number(VlcCssTerm::numeric(VlcCssTermType::None, val));
            }

            // url(...)
            if let Some(url_end) = Self::match_url(self.bytes, self.pos) {
                let s = self.slice_lossy(self.pos, url_end);
                self.pos = url_end;
                return CssToken::Uri(vlc_css_unquotedunescaped(&s));
            }

            // U+... unicode range (must check before ident because 'U' starts an ident)
            if let Some(ur_end) = Self::match_unicode_range(self.bytes, self.pos) {
                let s = self.slice_lossy(self.pos, ur_end);
                self.pos = ur_end;
                return CssToken::UnicodeRange(s);
            }

            // {ident}"(" or {ident}
            if let Some(ident_end) = Self::match_ident(self.bytes, self.pos) {
                if ident_end < self.bytes.len() && self.bytes[ident_end] == b'(' {
                    let s = self.slice_lossy(self.pos, ident_end + 1);
                    self.pos = ident_end + 1;
                    return CssToken::Function(vlc_css_unquotedunescaped(&s));
                }
                let s = self.slice_lossy(self.pos, ident_end);
                self.pos = ident_end;
                return CssToken::Ident(vlc_css_unquotedunescaped(&s));
            }

            // #id or #hash
            if b == b'#' {
                if let Some(id_end) = Self::match_ident(self.bytes, self.pos + 1) {
                    let s = self.slice_lossy(self.pos, id_end);
                    self.pos = id_end;
                    return CssToken::IdSel(vlc_css_unquotedunescaped(&s));
                }
                if let Some(hash_end) = Self::match_name(self.bytes, self.pos + 1) {
                    let s = self.slice_lossy(self.pos, hash_end);
                    self.pos = hash_end;
                    return CssToken::Hash(vlc_css_unquotedunescaped(&s));
                }
            }

            // Single character fallback
            self.pos += 1;
            return CssToken::Char(b as char);
        }
    }
}

struct CssGrammarParser<'a> {
    tokens: &'a [CssToken],
    pos: usize,
    output: &'a mut VlcCssParser,
}

impl<'a> CssGrammarParser<'a> {
    fn new(tokens: &'a [CssToken], output: &'a mut VlcCssParser) -> Self {
        Self {
            tokens,
            pos: 0,
            output,
        }
    }

    fn peek(&self) -> &CssToken {
        self.tokens.get(self.pos).unwrap_or(&CssToken::Eof)
    }

    fn bump(&mut self) -> &CssToken {
        let idx = self.pos;
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        self.tokens.get(idx).unwrap_or(&CssToken::Eof)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), CssToken::Whitespace) {
            self.bump();
        }
    }

    fn skip_sgml(&mut self) {
        while matches!(self.peek(), CssToken::Whitespace | CssToken::Cdo | CssToken::Cdc) {
            self.bump();
        }
    }

    fn strip_trailing_paren(s: &str) -> &str {
        s.strip_suffix('(').unwrap_or(s)
    }

    fn parse_stylesheet(&mut self) -> bool {
        self.skip_ws();
        if matches!(self.peek(), CssToken::CharsetSym) {
            self.skip_charset();
        }
        self.skip_sgml();

        while !matches!(self.peek(), CssToken::Eof) {
            let start = self.pos;
            match self.peek() {
                CssToken::CharsetSym => self.skip_charset(),
                CssToken::FontFaceSym => self.skip_font_face(),
                _ => {
                    if let Some(rule) = self.parse_ruleset() {
                        self.output.add_rule(rule);
                    } else {
                        self.recover_invalid_rule();
                    }
                }
            }
            self.skip_sgml();
            if self.pos == start && !matches!(self.peek(), CssToken::Eof) {
                self.bump();
            }
        }
        true
    }

    fn skip_charset(&mut self) {
        self.bump(); // CharsetSym
        self.skip_ws();
        if matches!(self.peek(), CssToken::String(_)) {
            self.bump();
            self.skip_ws();
            if matches!(self.peek(), CssToken::Char(';')) {
                self.bump();
            }
            return;
        }
        while !matches!(self.peek(), CssToken::Eof | CssToken::Char(';') | CssToken::Char('{')) {
            self.bump();
        }
        if matches!(self.peek(), CssToken::Char(';')) {
            self.bump();
        } else if matches!(self.peek(), CssToken::Char('{')) {
            self.skip_invalid_block();
        }
    }

    fn skip_font_face(&mut self) {
        self.bump(); // FontFaceSym
        self.skip_ws();
        if matches!(self.peek(), CssToken::Char('{')) {
            self.bump();
            self.skip_ws();
            let _ = self.parse_declaration_list();
            if matches!(self.peek(), CssToken::Char('}')) {
                self.bump();
            }
        } else {
            while !matches!(self.peek(), CssToken::Eof | CssToken::Char(';') | CssToken::Char('{')) {
                self.bump();
            }
            if matches!(self.peek(), CssToken::Char(';')) {
                self.bump();
            } else if matches!(self.peek(), CssToken::Char('{')) {
                self.skip_invalid_block();
            }
        }
    }

    fn skip_invalid_block(&mut self) {
        if !matches!(self.peek(), CssToken::Char('{')) {
            return;
        }
        let mut depth = 0usize;
        while !matches!(self.peek(), CssToken::Eof) {
            match self.bump() {
                CssToken::Char('{') => depth += 1,
                CssToken::Char('}') => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
    }

    fn recover_invalid_rule(&mut self) {
        while !matches!(self.peek(), CssToken::Eof | CssToken::Char('{') | CssToken::Char('}')) {
            self.bump();
        }
        if matches!(self.peek(), CssToken::Char('{')) {
            self.skip_invalid_block();
        } else if matches!(self.peek(), CssToken::Char('}')) {
            self.bump();
        }
    }

    fn parse_ruleset(&mut self) -> Option<VlcCssRule> {
        let selectors = self.parse_selector_list()?;
        if !matches!(self.peek(), CssToken::Char('{')) {
            return None;
        }
        self.bump(); // '{'
        self.skip_ws();
        let declarations = self.parse_declaration_list();
        if matches!(self.peek(), CssToken::Char('}')) {
            self.bump();
        }
        Some(VlcCssRule {
            b_valid: true,
            p_selectors: Some(Box::new(selectors)),
            p_declarations: declarations.map(Box::new),
            p_next: None,
        })
    }

    fn parse_selector_list(&mut self) -> Option<VlcCssSelector> {
        let mut first = self.parse_selector()?;
        while matches!(self.peek(), CssToken::Char(',')) {
            self.bump();
            self.skip_ws();
            let next_sel = self.parse_selector()?;
            first.append(next_sel);
        }
        Some(first)
    }

    fn can_start_simple_selector(&self) -> bool {
        matches!(
            self.peek(),
            CssToken::Ident(_)
                | CssToken::Char('*')
                | CssToken::IdSel(_)
                | CssToken::Hash(_)
                | CssToken::Char('.')
                | CssToken::Char('[')
                | CssToken::Char(':')
        )
    }

    fn parse_selector(&mut self) -> Option<VlcCssSelector> {
        let mut head = self.parse_simple_selector()?;
        loop {
            let had_ws = matches!(self.peek(), CssToken::Whitespace);
            self.skip_ws();

            let combinator = match self.peek() {
                CssToken::Char('+') => {
                    self.bump();
                    self.skip_ws();
                    Some(VlcCssRelation::DirectAdjacent)
                }
                CssToken::Char('~') => {
                    self.bump();
                    self.skip_ws();
                    Some(VlcCssRelation::IndirectAdjacent)
                }
                CssToken::Char('>') => {
                    self.bump();
                    self.skip_ws();
                    Some(VlcCssRelation::Child)
                }
                _ if had_ws && self.can_start_simple_selector() => {
                    Some(VlcCssRelation::Descendent)
                }
                _ => None,
            };

            let Some(comb) = combinator else {
                break;
            };
            let mut next_sel = self.parse_simple_selector()?;
            next_sel.combinator = comb;
            head.add_specifier(next_sel);
        }
        Some(head)
    }

    fn parse_simple_selector(&mut self) -> Option<VlcCssSelector> {
        let elem = match self.peek().clone() {
            CssToken::Ident(name) => {
                self.bump();
                Some(name)
            }
            CssToken::Char('*') => {
                self.bump();
                Some("*".to_owned())
            }
            _ => None,
        };

        if let Some(name) = elem {
            let mut sel = VlcCssSelector::new(VlcCssSelectorType::Simple, &name);
            if let Some(specs) = self.parse_specifier_list_opt() {
                sel.add_specifier(specs);
            }
            Some(sel)
        } else {
            self.parse_specifier_list()
        }
    }

    fn can_start_specifier(&self) -> bool {
        matches!(
            self.peek(),
            CssToken::IdSel(_)
                | CssToken::Hash(_)
                | CssToken::Char('.')
                | CssToken::Char('[')
                | CssToken::Char(':')
        )
    }

    fn parse_specifier_list_opt(&mut self) -> Option<VlcCssSelector> {
        if self.can_start_specifier() {
            self.parse_specifier_list()
        } else {
            None
        }
    }

    fn parse_specifier_list(&mut self) -> Option<VlcCssSelector> {
        let mut root = self.parse_specifier()?;
        while self.can_start_specifier() {
            let next_spec = self.parse_specifier()?;
            // Mirror CSSGrammar.y: walk down `specifiers` chain to the deepest leaf.
            let mut tail = &mut root;
            while tail.specifiers.is_some() {
                tail = tail.specifiers.as_deref_mut()?;
            }
            tail.add_specifier(next_spec);
        }
        Some(root)
    }

    fn parse_specifier(&mut self) -> Option<VlcCssSelector> {
        match self.peek().clone() {
            CssToken::IdSel(id) | CssToken::Hash(id) => {
                self.bump();
                Some(VlcCssSelector::new(VlcCssSelectorType::SpecifierId, &id))
            }
            CssToken::Char('.') => {
                self.bump();
                if let CssToken::Ident(cls) = self.peek().clone() {
                    self.bump();
                    Some(VlcCssSelector::new(VlcCssSelectorType::SpecifierClass, &cls))
                } else {
                    None
                }
            }
            CssToken::Char('[') => self.parse_attrib(),
            CssToken::Char(':') => self.parse_pseudo(),
            _ => None,
        }
    }

    fn parse_attrib(&mut self) -> Option<VlcCssSelector> {
        self.bump(); // '['
        self.skip_ws();
        let attr_name = match self.peek().clone() {
            CssToken::Ident(name) => {
                self.bump();
                name
            }
            _ => return None,
        };
        self.skip_ws();

        if matches!(self.peek(), CssToken::Char(']')) {
            self.bump();
            return Some(VlcCssSelector::new(
                VlcCssSelectorType::SpecifierAttrib,
                &attr_name,
            ));
        }

        let match_op = match self.peek() {
            CssToken::Char('=') => VlcCssMatch::Equals,
            CssToken::Includes => VlcCssMatch::Includes,
            CssToken::DashMatch => VlcCssMatch::DashMatch,
            CssToken::BeginsWith => VlcCssMatch::BeginsWith,
            CssToken::EndsWith => VlcCssMatch::EndsWith,
            CssToken::Contains => VlcCssMatch::Contains,
            _ => return None,
        };
        self.bump();
        self.skip_ws();

        let val = match self.peek().clone() {
            CssToken::Ident(s) | CssToken::String(s) => {
                self.bump();
                s
            }
            _ => return None,
        };
        self.skip_ws();
        if !matches!(self.peek(), CssToken::Char(']')) {
            return None;
        }
        self.bump();

        let mut sel = VlcCssSelector::new(VlcCssSelectorType::SpecifierAttrib, &attr_name);
        sel.match_op = match_op;
        sel.p_matchsel = Some(Box::new(VlcCssSelector::new(
            VlcCssSelectorType::SpecifierId,
            &val,
        )));
        Some(sel)
    }

    fn parse_pseudo(&mut self) -> Option<VlcCssSelector> {
        self.bump(); // first ':'
        if matches!(self.peek(), CssToken::Char(':')) {
            self.bump(); // second ':'
            match self.peek().clone() {
                CssToken::Ident(name) => {
                    self.bump();
                    Some(VlcCssSelector::new(
                        VlcCssSelectorType::PseudoElement,
                        &name,
                    ))
                }
                CssToken::Function(func_raw) => {
                    self.bump();
                    let name = Self::strip_trailing_paren(&func_raw);
                    let mut sel =
                        VlcCssSelector::new(VlcCssSelectorType::PseudoElement, name);
                    self.skip_ws();
                    if let Some(mut inner) = self.parse_selector() {
                        inner.combinator = VlcCssRelation::SelfRel;
                        sel.add_specifier(inner);
                    } else {
                        return None;
                    }
                    self.skip_ws();
                    if !matches!(self.peek(), CssToken::Char(')')) {
                        return None;
                    }
                    self.bump();
                    Some(sel)
                }
                _ => None,
            }
        } else {
            match self.peek().clone() {
                CssToken::Ident(name) => {
                    self.bump();
                    Some(VlcCssSelector::new(
                        VlcCssSelectorType::PseudoClass,
                        &name,
                    ))
                }
                CssToken::Function(func_raw) => {
                    self.bump();
                    let name = Self::strip_trailing_paren(&func_raw);
                    self.skip_ws();
                    match self.peek().clone() {
                        CssToken::Char('+') | CssToken::Char('-') => {
                            self.bump();
                            if !matches!(self.peek(), CssToken::Number(_)) {
                                return None;
                            }
                            self.bump();
                        }
                        CssToken::Number(_) | CssToken::Ident(_) => {
                            self.bump();
                        }
                        _ => return None,
                    }
                    self.skip_ws();
                    if !matches!(self.peek(), CssToken::Char(')')) {
                        return None;
                    }
                    self.bump();
                    Some(VlcCssSelector::new(
                        VlcCssSelectorType::PseudoClass,
                        name,
                    ))
                }
                _ => None,
            }
        }
    }

    fn parse_declaration_list(&mut self) -> Option<VlcCssDeclaration> {
        let mut head: Option<VlcCssDeclaration> = None;
        loop {
            self.skip_ws();
            if matches!(self.peek(), CssToken::Char('}') | CssToken::Eof) {
                break;
            }
            if matches!(self.peek(), CssToken::Char(';')) {
                self.bump();
                continue;
            }

            let start = self.pos;
            if let Some(decl) = self.parse_declaration() {
                match &mut head {
                    Some(h) => h.append(decl),
                    None => head = Some(decl),
                }
            } else {
                // Recover to ';' or '}' (skipping nested invalid blocks).
                while !matches!(
                    self.peek(),
                    CssToken::Eof | CssToken::Char(';') | CssToken::Char('}')
                ) {
                    if matches!(self.peek(), CssToken::Char('{')) {
                        self.skip_invalid_block();
                    } else {
                        self.bump();
                    }
                }
            }

            if matches!(self.peek(), CssToken::Char(';')) {
                self.bump();
            }
            if self.pos == start && !matches!(self.peek(), CssToken::Eof | CssToken::Char('}')) {
                self.bump();
            }
        }
        head
    }

    fn parse_declaration(&mut self) -> Option<VlcCssDeclaration> {
        let prop = match self.peek().clone() {
            CssToken::Ident(name) => {
                self.bump();
                name
            }
            _ => return None,
        };
        self.skip_ws();
        if !matches!(self.peek(), CssToken::Char(':')) {
            return None;
        }
        self.bump();
        self.skip_ws();

        let expr = self.parse_expr()?;
        if matches!(self.peek(), CssToken::ImportantSym) {
            self.bump();
            self.skip_ws();
        }

        if !matches!(
            self.peek(),
            CssToken::Char(';') | CssToken::Char('}') | CssToken::Eof
        ) {
            return None;
        }

        let mut decl = VlcCssDeclaration::new(&prop);
        decl.expr = Some(Box::new(expr));
        Some(decl)
    }

    fn parse_expr(&mut self) -> Option<VlcCssExpr> {
        let first = self.parse_term()?;
        let mut expr = VlcCssExpr::new(first);

        loop {
            let start = self.pos;
            let op = match self.peek() {
                CssToken::Char('/') => {
                    self.bump();
                    self.skip_ws();
                    '/'
                }
                CssToken::Char(',') => {
                    self.bump();
                    self.skip_ws();
                    ','
                }
                _ => ' ',
            };
            if let Some(term) = self.parse_term() {
                expr.add_term(op, term);
            } else {
                // If an explicit '/' or ',' had no following term, restore or fail.
                if op != ' ' {
                    self.pos = start;
                }
                break;
            }
        }

        Some(expr)
    }

    fn parse_term(&mut self) -> Option<VlcCssTerm> {
        let save = self.pos;
        let unary: Option<f32> = match self.peek() {
            CssToken::Char('-') => {
                self.bump();
                Some(-1.0)
            }
            CssToken::Char('+') => {
                self.bump();
                Some(1.0)
            }
            _ => None,
        };

        if let Some(sign) = unary {
            let term = match self.peek().clone() {
                CssToken::Number(mut t)
                | CssToken::Percentage(mut t)
                | CssToken::Length(mut t)
                | CssToken::Angle(mut t)
                | CssToken::Time(mut t)
                | CssToken::Freq(mut t) => {
                    self.bump();
                    t.val *= sign;
                    self.skip_ws();
                    Some(t)
                }
                CssToken::Dimen(t) => {
                    self.bump();
                    self.skip_ws();
                    Some(t)
                }
                _ => None,
            };
            if term.is_some() {
                return term;
            }
            self.pos = save;
            return None;
        }

        match self.peek().clone() {
            CssToken::Number(t)
            | CssToken::Percentage(t)
            | CssToken::Length(t)
            | CssToken::Angle(t)
            | CssToken::Time(t)
            | CssToken::Freq(t)
            | CssToken::Dimen(t) => {
                self.bump();
                self.skip_ws();
                Some(t)
            }
            CssToken::String(s) => {
                self.bump();
                self.skip_ws();
                Some(VlcCssTerm::with_string(VlcCssTermType::String, s))
            }
            CssToken::Ident(s) => {
                self.bump();
                self.skip_ws();
                Some(VlcCssTerm::with_string(VlcCssTermType::Identifier, s))
            }
            CssToken::Uri(s) => {
                self.bump();
                self.skip_ws();
                Some(VlcCssTerm::with_string(VlcCssTermType::Uri, s))
            }
            CssToken::UnicodeRange(s) => {
                self.bump();
                self.skip_ws();
                Some(VlcCssTerm::with_string(VlcCssTermType::UnicodeRange, s))
            }
            CssToken::IdSel(s) | CssToken::Hash(s) => {
                self.bump();
                self.skip_ws();
                Some(VlcCssTerm::with_string(VlcCssTermType::HexColor, s))
            }
            CssToken::Char('#') => {
                self.bump();
                self.skip_ws();
                Some(VlcCssTerm::numeric(VlcCssTermType::Invalid, 0.0))
            }
            CssToken::Char('%') => {
                self.bump();
                self.skip_ws();
                Some(VlcCssTerm::numeric(VlcCssTermType::Percent, 0.0))
            }
            CssToken::Function(func_raw) => {
                self.bump();
                let name = Self::strip_trailing_paren(&func_raw).to_owned();
                self.skip_ws();
                let args = if matches!(self.peek(), CssToken::Char(')') | CssToken::Eof) {
                    None
                } else {
                    self.parse_expr().map(Box::new)
                };
                if matches!(self.peek(), CssToken::Char(')')) {
                    self.bump();
                    self.skip_ws();
                }
                Some(VlcCssTerm::with_function(name, args))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unescape_and_unquote() {
        assert_eq!(vlc_css_unquoted("\"hello\""), "hello");
        assert_eq!(vlc_css_unquoted("'world'"), "world");
        assert_eq!(vlc_css_unquoted("\"mismatched'"), "\"mismatched'");
        assert_eq!(vlc_css_unquoted("\""), "\"");

        // Hex escape with optional trailing space, \n, \f, \r, \rn, and escaped punctuation.
        assert_eq!(
            vlc_css_unquotedunescaped("\"a\\41 b\\000042c\\n\\f\\r\\rn\\:\""),
            "aAbBc\n\x0C\r\r\n:"
        );

        let mut buf = [0u8; 6];
        assert_eq!(code_point_to_utf8(0x41, &mut buf), 1);
        assert_eq!(buf[0], b'A');
        assert_eq!(code_point_to_utf8(0x1F600, &mut buf), 4);
        assert_eq!(&buf[..4], "😀".as_bytes());
    }

    #[test]
    fn test_parse_webvtt_cue_stylesheet() {
        let css = r#"
            /* WebVTT styling */
            ::cue(v[voice="Esmeralda"]) {
                color: #ff00aa;
                background-color: rgba(0, 0, 0, 0.5);
                font-size: 16px;
                margin-top: -2.5em;
            }
        "#;
        let mut parser = VlcCssParser::new();
        assert!(parser.parse_string(css));

        let rules: Vec<&VlcCssRule> = parser.iter_rules().collect();
        assert_eq!(rules.len(), 1);
        let rule = rules[0];
        assert!(rule.b_valid);

        let sel = rule.p_selectors.as_ref().expect("selector expected");
        assert_eq!(sel.selector_type, VlcCssSelectorType::PseudoElement);
        assert_eq!(sel.psz_name, "cue");

        let inner = sel.specifiers.as_ref().expect("inner cue selector");
        assert_eq!(inner.selector_type, VlcCssSelectorType::Simple);
        assert_eq!(inner.psz_name, "v");
        assert_eq!(inner.combinator, VlcCssRelation::SelfRel);

        let attrib = inner.specifiers.as_ref().expect("attribute specifier");
        assert_eq!(attrib.selector_type, VlcCssSelectorType::SpecifierAttrib);
        assert_eq!(attrib.psz_name, "voice");
        assert_eq!(attrib.match_op, VlcCssMatch::Equals);
        assert_eq!(
            attrib.p_matchsel.as_ref().map(|m| m.psz_name.as_str()),
            Some("Esmeralda")
        );

        let d0 = rule.p_declarations.as_ref().expect("first declaration");
        assert_eq!(d0.psz_property, "color");
        let e0 = d0.expr.as_ref().unwrap();
        assert_eq!(e0.seq[0].term.term_type, VlcCssTermType::HexColor);
        assert_eq!(e0.seq[0].term.psz.as_deref(), Some("#ff00aa"));

        let d1 = d0.p_next.as_ref().expect("second declaration");
        assert_eq!(d1.psz_property, "background-color");
        let fn_term = &d1.expr.as_ref().unwrap().seq[0].term;
        assert_eq!(fn_term.term_type, VlcCssTermType::Function);
        assert_eq!(fn_term.psz.as_deref(), Some("rgba"));
        let fn_args = fn_term.function.as_ref().unwrap();
        assert_eq!(fn_args.seq.len(), 4);
        assert_eq!(fn_args.seq[1].op, ',');
        assert!((fn_args.seq[3].term.val - 0.5).abs() < 1e-6);

        let d2 = d1.p_next.as_ref().expect("third declaration");
        assert_eq!(d2.psz_property, "font-size");
        assert_eq!(d2.expr.as_ref().unwrap().seq[0].term.term_type, VlcCssTermType::Pixels);
        assert_eq!(d2.expr.as_ref().unwrap().seq[0].term.val, 16.0);

        let d3 = d2.p_next.as_ref().expect("fourth declaration");
        assert_eq!(d3.psz_property, "margin-top");
        assert_eq!(d3.expr.as_ref().unwrap().seq[0].term.term_type, VlcCssTermType::Ems);
        assert_eq!(d3.expr.as_ref().unwrap().seq[0].term.val, -2.5);
    }

    #[test]
    fn test_combinators_and_error_recovery() {
        let css = r#"
            @font-face { font-family: "Ignored"; }
            div.a.b > span + p, h1 ~ h2 {
                padding: 10mm 50% / 2s !important;
                bad-prop: ;
                opacity: 0.75;
            }
        "#;
        let mut parser = VlcCssParser::new();
        assert!(parser.parse_bytes(css.as_bytes()));

        let rules: Vec<&VlcCssRule> = parser.iter_rules().collect();
        // @font-face is parsed and discarded just like CSSGrammar.y
        assert_eq!(rules.len(), 1);

        let sel1 = rules[0].p_selectors.as_ref().unwrap();
        assert_eq!(sel1.psz_name, "div");
        let spec_a = sel1.specifiers.as_ref().unwrap();
        assert_eq!(spec_a.psz_name, "a");
        let spec_b = spec_a.specifiers.as_ref().unwrap();
        assert_eq!(spec_b.psz_name, "b");
        let span = spec_a.p_next.as_ref().unwrap();
        assert_eq!(span.psz_name, "span");
        assert_eq!(span.combinator, VlcCssRelation::Child);
        let p = span.p_next.as_ref().unwrap();
        assert_eq!(p.psz_name, "p");
        assert_eq!(p.combinator, VlcCssRelation::DirectAdjacent);

        let sel2 = sel1.p_next.as_ref().unwrap();
        assert_eq!(sel2.psz_name, "h1");
        let h2 = sel2.specifiers.as_ref().unwrap();
        assert_eq!(h2.psz_name, "h2");
        assert_eq!(h2.combinator, VlcCssRelation::IndirectAdjacent);

        let d0 = rules[0].p_declarations.as_ref().unwrap();
        assert_eq!(d0.psz_property, "padding");
        let seq = &d0.expr.as_ref().unwrap().seq;
        assert_eq!(seq.len(), 3);
        assert_eq!(seq[0].term.term_type, VlcCssTermType::Millimeters);
        assert_eq!(seq[1].op, ' ');
        assert_eq!(seq[1].term.term_type, VlcCssTermType::Percent);
        assert_eq!(seq[2].op, '/');
        assert_eq!(seq[2].term.term_type, VlcCssTermType::Milliseconds);
        assert_eq!(seq[2].term.val, 2000.0);

        // `bad-prop: ;` was skipped, next declaration `opacity` survived.
        let d1 = d0.p_next.as_ref().unwrap();
        assert_eq!(d1.psz_property, "opacity");
        assert!((d1.expr.as_ref().unwrap().seq[0].term.val - 0.75).abs() < 1e-6);

        let dbg = vlc_css_parser_debug(&parser);
        assert!(dbg.contains("rule 0:"));
        assert!(dbg.contains("declaration: padding"));
    }

    #[test]
    fn test_ast_helpers_and_clean() {
        let mut expr = vlc_css_expression_new(VlcCssTerm::numeric(VlcCssTermType::Pixels, 12.0));
        assert!(vlc_css_expression_add_term(
            &mut expr,
            ' ',
            VlcCssTerm::with_string(VlcCssTermType::Identifier, "solid")
        ));
        assert_eq!(expr.seq.len(), 2);

        let mut decl = vlc_css_declaration_new("border");
        decl.expr = Some(Box::new(expr));
        let decl2 = vlc_css_declaration_new("color");
        vlc_css_declarations_append(&mut decl, decl2);
        assert_eq!(decl.p_next.as_ref().unwrap().psz_property, "color");

        let mut parser = VlcCssParser::new();
        let mut rule = vlc_css_rule_new();
        rule.b_valid = true;
        rule.p_declarations = Some(Box::new(decl));
        vlc_css_parser_add_rule(&mut parser, rule);
        assert_eq!(parser.iter_rules().count(), 1);

        vlc_css_parser_clean(&mut parser);
        assert_eq!(parser.iter_rules().count(), 0);
    }
}
