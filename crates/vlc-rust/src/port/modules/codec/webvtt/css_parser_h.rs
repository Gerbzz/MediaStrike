//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/css_parser.h`.
//!
//! CSS parser interface, AST types, selector/declaration/rule structures,
//! unescaping/unquoting helpers, and pure-Rust CSS parser implementation
//! for WebVTT styling.
//!
//! # Provenance & License
//!
//! Ported from `modules/codec/webvtt/css_parser.h` in `videolan/vlc`
//! (Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN).
//! Preserves upstream GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`) licensing terms.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// CSS term type (`vlc_css_term_t::type` anonymous enum).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcCssTermType {
    /// `TYPE_NONE = 0` / `TYPE_INVALID = 0`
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
    /// Alias matching upstream `TYPE_INVALID` (which shares discriminant `0` with `TYPE_NONE`).
    pub const INVALID: Self = Self::None;

    /// Returns `true` if this term carries string payload (`type >= TYPE_STRING`).
    pub const fn has_string_payload(self) -> bool {
        (self as u32) >= (Self::String as u32)
    }
}

pub const TYPE_INVALID: VlcCssTermType = VlcCssTermType::None;
pub const TYPE_NONE: VlcCssTermType = VlcCssTermType::None;
pub const TYPE_EMS: VlcCssTermType = VlcCssTermType::Ems;
pub const TYPE_EXS: VlcCssTermType = VlcCssTermType::Exs;
pub const TYPE_PIXELS: VlcCssTermType = VlcCssTermType::Pixels;
pub const TYPE_POINTS: VlcCssTermType = VlcCssTermType::Points;
pub const TYPE_MILLIMETERS: VlcCssTermType = VlcCssTermType::Millimeters;
pub const TYPE_PERCENT: VlcCssTermType = VlcCssTermType::Percent;
pub const TYPE_MILLISECONDS: VlcCssTermType = VlcCssTermType::Milliseconds;
pub const TYPE_HERTZ: VlcCssTermType = VlcCssTermType::Hertz;
pub const TYPE_DEGREES: VlcCssTermType = VlcCssTermType::Degrees;
pub const TYPE_DIMENSION: VlcCssTermType = VlcCssTermType::Dimension;
pub const TYPE_STRING: VlcCssTermType = VlcCssTermType::String;
pub const TYPE_FUNCTION: VlcCssTermType = VlcCssTermType::Function;
pub const TYPE_IDENTIFIER: VlcCssTermType = VlcCssTermType::Identifier;
pub const TYPE_HEXCOLOR: VlcCssTermType = VlcCssTermType::HexColor;
pub const TYPE_UNICODERANGE: VlcCssTermType = VlcCssTermType::UnicodeRange;
pub const TYPE_URI: VlcCssTermType = VlcCssTermType::Uri;

/// CSS expression term (`vlc_css_term_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssTerm {
    pub val: f32,
    pub psz: Option<String>,
    pub function: Option<Box<VlcCssExpr>>,
    pub term_type: VlcCssTermType,
}

impl VlcCssTerm {
    /// Creates a numeric term with the given type and floating-point value.
    pub fn number(term_type: VlcCssTermType, val: f32) -> Self {
        Self {
            val,
            psz: None,
            function: None,
            term_type,
        }
    }

    /// Creates a string-backed term (`String`, `Identifier`, `HexColor`, `Uri`, `UnicodeRange`, or `Dimension`).
    pub fn text(term_type: VlcCssTermType, text: impl Into<String>) -> Self {
        Self {
            val: 0.0,
            psz: Some(text.into()),
            function: None,
            term_type,
        }
    }

    /// Creates a function term (`TYPE_FUNCTION`).
    pub fn function_call(name: impl Into<String>, args: VlcCssExpr) -> Self {
        Self {
            val: 0.0,
            psz: Some(name.into()),
            function: Some(Box::new(args)),
            term_type: VlcCssTermType::Function,
        }
    }

    /// Releases owned string/function payloads (`vlc_css_term_Clean`).
    pub fn clean(&mut self) {
        if self.term_type.has_string_payload() {
            self.psz = None;
        }
        if self.term_type == VlcCssTermType::Function {
            self.function = None;
        }
        self.val = 0.0;
        self.term_type = VlcCssTermType::None;
    }
}

/// Single operator+term entry inside `VlcCssExpr::seq`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssExprItem {
    pub op: char,
    pub term: VlcCssTerm,
}

/// CSS expression (`vlc_css_expr_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssExpr {
    pub seq: Vec<VlcCssExprItem>,
}

impl VlcCssExpr {
    /// Creates a new expression seeded with an initial term (`vlc_css_expression_New`).
    pub fn new(term: VlcCssTerm) -> Self {
        let mut expr = Self::default();
        expr.add_term('\0', term);
        expr
    }

    /// Appends an operator and term to the expression (`vlc_css_expression_AddTerm`).
    pub fn add_term(&mut self, op: char, term: VlcCssTerm) -> bool {
        self.seq.push(VlcCssExprItem { op, term });
        true
    }

    /// Returns the number of terms in this expression (`i_count`).
    pub fn len(&self) -> usize {
        self.seq.len()
    }

    /// Returns `true` if the expression contains no terms.
    pub fn is_empty(&self) -> bool {
        self.seq.is_empty()
    }
}

/// CSS property declaration (`vlc_css_declaration_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssDeclaration {
    pub psz_property: String,
    pub expr: Option<Box<VlcCssExpr>>,
    pub p_next: Option<Box<VlcCssDeclaration>>,
}

impl VlcCssDeclaration {
    /// Creates a new declaration for `property` (`vlc_css_declaration_New`).
    pub fn new(property: impl Into<String>) -> Self {
        Self {
            psz_property: property.into(),
            expr: None,
            p_next: None,
        }
    }

    /// Appends `other` to the tail of this declaration chain (`vlc_css_declarations_Append`).
    pub fn append(&mut self, other: Box<VlcCssDeclaration>) {
        let mut cursor = &mut self.p_next;
        while let Some(node) = cursor {
            cursor = &mut node.p_next;
        }
        *cursor = Some(other);
    }

    /// Iterates over all declarations in this linked chain.
    pub fn iter(&self) -> VlcCssDeclarationIter<'_> {
        VlcCssDeclarationIter { next: Some(self) }
    }
}

impl Drop for VlcCssDeclaration {
    fn drop(&mut self) {
        // Iterative drop prevents stack overflow on long declaration chains.
        let mut current = self.p_next.take();
        while let Some(mut node) = current {
            current = node.p_next.take();
        }
    }
}

/// Borrowed iterator over a `VlcCssDeclaration` chain.
pub struct VlcCssDeclarationIter<'a> {
    next: Option<&'a VlcCssDeclaration>,
}

impl<'a> Iterator for VlcCssDeclarationIter<'a> {
    type Item = &'a VlcCssDeclaration;

    fn next(&mut self) -> Option<Self::Item> {
        let curr = self.next?;
        self.next = curr.p_next.as_deref();
        Some(curr)
    }
}

/// Attribute selector matching operator (`enum vlc_css_match_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcCssMatch {
    #[default]
    Equals = 0,
    Includes = 1,
    DashMatch = 2,
    BeginsWith = 3,
    EndsWith = 4,
    Contains = 5,
}

pub const MATCH_EQUALS: VlcCssMatch = VlcCssMatch::Equals;
pub const MATCH_INCLUDES: VlcCssMatch = VlcCssMatch::Includes;
pub const MATCH_DASHMATCH: VlcCssMatch = VlcCssMatch::DashMatch;
pub const MATCH_BEGINSWITH: VlcCssMatch = VlcCssMatch::BeginsWith;
pub const MATCH_ENDSWITH: VlcCssMatch = VlcCssMatch::EndsWith;
pub const MATCH_CONTAINS: VlcCssMatch = VlcCssMatch::Contains;

/// Selector combinator relationship (`enum vlc_css_relation_e`).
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
    /// Returns the combinator character (`'\0'` for `SelfRel`).
    pub const fn as_char(self) -> char {
        self as u8 as char
    }

    /// Parses a combinator character into `VlcCssRelation`.
    pub const fn from_char(ch: char) -> Option<Self> {
        match ch {
            '\0' => Some(Self::SelfRel),
            ' ' => Some(Self::Descendent),
            '+' => Some(Self::DirectAdjacent),
            '~' => Some(Self::IndirectAdjacent),
            '>' => Some(Self::Child),
            _ => None,
        }
    }
}

pub const RELATION_SELF: VlcCssRelation = VlcCssRelation::SelfRel;
pub const RELATION_DESCENDENT: VlcCssRelation = VlcCssRelation::Descendent;
pub const RELATION_DIRECTADJACENT: VlcCssRelation = VlcCssRelation::DirectAdjacent;
pub const RELATION_INDIRECTADJACENT: VlcCssRelation = VlcCssRelation::IndirectAdjacent;
pub const RELATION_CHILD: VlcCssRelation = VlcCssRelation::Child;

/// Selector / specifier kind (`vlc_css_selector_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcCssSelectorType {
    #[default]
    SelectorSimple = 0,
    SelectorPseudoClass = 1,
    SelectorPseudoElement = 2,
    SpecifierId = 3,
    SpecifierClass = 4,
    SpecifierAttrib = 5,
}

pub const SELECTOR_SIMPLE: VlcCssSelectorType = VlcCssSelectorType::SelectorSimple;
pub const SELECTOR_PSEUDOCLASS: VlcCssSelectorType = VlcCssSelectorType::SelectorPseudoClass;
pub const SELECTOR_PSEUDOELEMENT: VlcCssSelectorType = VlcCssSelectorType::SelectorPseudoElement;
pub const SPECIFIER_ID: VlcCssSelectorType = VlcCssSelectorType::SpecifierId;
pub const SPECIFIER_CLASS: VlcCssSelectorType = VlcCssSelectorType::SpecifierClass;
pub const SPECIFIER_ATTRIB: VlcCssSelectorType = VlcCssSelectorType::SpecifierAttrib;

impl VlcCssSelectorType {
    /// Converts a raw integer discriminant (matching C `int type` in `vlc_css_selector_New`).
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::SelectorSimple),
            1 => Some(Self::SelectorPseudoClass),
            2 => Some(Self::SelectorPseudoElement),
            3 => Some(Self::SpecifierId),
            4 => Some(Self::SpecifierClass),
            5 => Some(Self::SpecifierAttrib),
            _ => None,
        }
    }
}

/// Linked list head for selector specifiers (`vlc_css_selector_t::specifiers`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssSelectorList {
    pub p_first: Option<Box<VlcCssSelector>>,
}

impl VlcCssSelectorList {
    /// Appends a specifier chain to the end of this list.
    pub fn append(&mut self, spec: Box<VlcCssSelector>) {
        let mut cursor = &mut self.p_first;
        while let Some(node) = cursor {
            cursor = &mut node.p_next;
        }
        *cursor = Some(spec);
    }

    /// Iterates over selectors in this list.
    pub fn iter(&self) -> VlcCssSelectorIter<'_> {
        VlcCssSelectorIter {
            next: self.p_first.as_deref(),
        }
    }
}

/// CSS selector node (`vlc_css_selector_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssSelector {
    pub psz_name: String,
    pub selector_type: VlcCssSelectorType,
    pub specifiers: VlcCssSelectorList,
    pub match_op: VlcCssMatch,
    pub p_matchsel: Option<Box<VlcCssSelector>>,
    pub combinator: VlcCssRelation,
    pub p_next: Option<Box<VlcCssSelector>>,
}

impl VlcCssSelector {
    /// Creates a new selector node (`vlc_css_selector_New`).
    pub fn new(selector_type: VlcCssSelectorType, name: impl Into<String>) -> Self {
        Self {
            psz_name: name.into(),
            selector_type,
            specifiers: VlcCssSelectorList::default(),
            match_op: VlcCssMatch::Equals,
            p_matchsel: None,
            combinator: VlcCssRelation::SelfRel,
            p_next: None,
        }
    }

    /// Appends `other` to the tail of this selector chain (`vlc_css_selector_Append`).
    pub fn append(&mut self, other: Box<VlcCssSelector>) {
        let mut cursor = &mut self.p_next;
        while let Some(node) = cursor {
            cursor = &mut node.p_next;
        }
        *cursor = Some(other);
    }

    /// Adds a specifier (or specifier chain) to `self.specifiers` (`vlc_css_selector_AddSpecifier`).
    pub fn add_specifier(&mut self, spec: Box<VlcCssSelector>) {
        self.specifiers.append(spec);
    }

    /// Iterates over all selectors in this `p_next` chain.
    pub fn iter(&self) -> VlcCssSelectorIter<'_> {
        VlcCssSelectorIter { next: Some(self) }
    }
}

impl Drop for VlcCssSelector {
    fn drop(&mut self) {
        let mut current = self.p_next.take();
        while let Some(mut node) = current {
            current = node.p_next.take();
        }
    }
}

/// Borrowed iterator over a `VlcCssSelector` chain.
pub struct VlcCssSelectorIter<'a> {
    next: Option<&'a VlcCssSelector>,
}

impl<'a> Iterator for VlcCssSelectorIter<'a> {
    type Item = &'a VlcCssSelector;

    fn next(&mut self) -> Option<Self::Item> {
        let curr = self.next?;
        self.next = curr.p_next.as_deref();
        Some(curr)
    }
}

/// CSS rule (`vlc_css_rule_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssRule {
    pub b_valid: bool,
    pub p_selectors: Option<Box<VlcCssSelector>>,
    pub p_declarations: Option<Box<VlcCssDeclaration>>,
    pub p_next: Option<Box<VlcCssRule>>,
}

impl VlcCssRule {
    /// Creates an empty CSS rule (`vlc_css_rule_New`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Iterates over rules in this `p_next` chain.
    pub fn iter(&self) -> VlcCssRuleIter<'_> {
        VlcCssRuleIter { next: Some(self) }
    }
}

impl Drop for VlcCssRule {
    fn drop(&mut self) {
        let mut current = self.p_next.take();
        while let Some(mut node) = current {
            current = node.p_next.take();
        }
    }
}

/// Borrowed iterator over a `VlcCssRule` chain.
pub struct VlcCssRuleIter<'a> {
    next: Option<&'a VlcCssRule>,
}

impl<'a> Iterator for VlcCssRuleIter<'a> {
    type Item = &'a VlcCssRule;

    fn next(&mut self) -> Option<Self::Item> {
        let curr = self.next?;
        self.next = curr.p_next.as_deref();
        Some(curr)
    }
}

/// Linked list head for parsed CSS rules (`vlc_css_parser_t::rules`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssRuleList {
    pub p_first: Option<Box<VlcCssRule>>,
}

impl VlcCssRuleList {
    /// Appends a rule to the tail of the list.
    pub fn append(&mut self, rule: Box<VlcCssRule>) {
        let mut cursor = &mut self.p_first;
        while let Some(node) = cursor {
            cursor = &mut node.p_next;
        }
        *cursor = Some(rule);
    }

    /// Clears all rules in the list.
    pub fn clear(&mut self) {
        self.p_first = None;
    }

    /// Iterates over all rules in insertion order.
    pub fn iter(&self) -> VlcCssRuleIter<'_> {
        VlcCssRuleIter {
            next: self.p_first.as_deref(),
        }
    }

    /// Counts the rules in the list.
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// Returns `true` if no rules are stored.
    pub fn is_empty(&self) -> bool {
        self.p_first.is_none()
    }
}

/// CSS stylesheet parser state (`vlc_css_parser_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcCssParser {
    pub rules: VlcCssRuleList,
}

impl VlcCssParser {
    /// Initializes a parser instance (`vlc_css_parser_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the parser to an empty state (`vlc_css_parser_Init`).
    pub fn init(&mut self) {
        self.rules.clear();
    }

    /// Frees all parsed rules (`vlc_css_parser_Clean`).
    pub fn clean(&mut self) {
        self.rules.clear();
    }

    /// Appends a rule to the parser's rule list (`vlc_css_parser_AddRule`).
    pub fn add_rule(&mut self, rule: Box<VlcCssRule>) {
        self.rules.append(rule);
    }

    /// Parses CSS from a raw UTF-8 byte slice (`vlc_css_parser_ParseBytes`).
    pub fn parse_bytes(&mut self, data: &[u8]) -> bool {
        let stripped = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
        match std::str::from_utf8(stripped) {
            Ok(text) => self.parse_string(text),
            Err(_) => false,
        }
    }

    /// Parses CSS from a string slice (`vlc_css_parser_ParseString`).
    pub fn parse_string(&mut self, css: &str) -> bool {
        let css = css.strip_prefix('\u{FEFF}').unwrap_or(css);
        let mut cursor = CssCursor::new(css);
        cursor.skip_ws_and_comments();

        while !cursor.is_eof() {
            // Skip stray at-rules if present (e.g. @charset / @import) gracefully or fail?
            // WebVTT CSS ignores unknown at-rules terminated by ';' or '{...}'.
            if cursor.peek() == Some('@') {
                if !cursor.skip_at_rule() {
                    return false;
                }
                cursor.skip_ws_and_comments();
                continue;
            }

            let Some(rule) = cursor.parse_rule() else {
                return false;
            };
            self.add_rule(Box::new(rule));
            cursor.skip_ws_and_comments();
        }
        true
    }

    /// Formats a debug representation matching `vlc_css_parser_Debug`.
    pub fn debug_string(&self) -> String {
        let mut out = String::new();
        for (idx, rule) in self.rules.iter().enumerate() {
            out.push_str(&format!("rule {idx}:\n"));
            if let Some(sel) = rule.p_selectors.as_deref() {
                format_selectors_debug(sel, 1, &mut out);
            }
            if let Some(decl) = rule.p_declarations.as_deref() {
                format_declarations_debug(decl, 1, &mut out);
            }
        }
        out
    }
}

fn format_selectors_debug(sel: &VlcCssSelector, depth: usize, out: &mut String) {
    for node in sel.iter() {
        for _ in 0..depth {
            out.push(' ');
        }
        out.push_str(&format!(
            "selector {}{}:\n",
            node.combinator.as_char(),
            node.psz_name
        ));
        if let Some(ms) = node.p_matchsel.as_deref() {
            format_selectors_debug(ms, depth + 1, out);
        }
        if let Some(sp) = node.specifiers.p_first.as_deref() {
            format_selectors_debug(sp, depth + 1, out);
        }
    }
}

fn format_declarations_debug(decl: &VlcCssDeclaration, depth: usize, out: &mut String) {
    for node in decl.iter() {
        for _ in 0..depth {
            out.push(' ');
        }
        out.push_str(&format!("declaration: {}\n", node.psz_property));
        if let Some(expr) = node.expr.as_deref() {
            format_expr_debug(expr, depth + 1, out);
        }
    }
}

fn format_expr_debug(expr: &VlcCssExpr, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push(' ');
    }
    out.push_str("expression:\n");
    for item in &expr.seq {
        for _ in 0..=depth {
            out.push(' ');
        }
        let t = &item.term;
        if t.term_type.has_string_payload() {
            out.push_str(&format!(
                "term: {:x} {}\n",
                t.term_type as u32,
                t.psz.as_deref().unwrap_or("")
            ));
            if t.term_type == VlcCssTermType::Function {
                if let Some(func) = t.function.as_deref() {
                    format_expr_debug(func, depth + 2, out);
                }
            }
        } else {
            out.push_str(&format!("term: {:x} {}\n", t.term_type as u32, t.val));
        }
    }
}

// -----------------------------------------------------------------------------
// Upstream C-API-compatible free functions
// -----------------------------------------------------------------------------

#[allow(non_camel_case_types)]
pub type vlc_css_parser_t = VlcCssParser;
#[allow(non_camel_case_types)]
pub type vlc_css_selector_t = VlcCssSelector;
#[allow(non_camel_case_types)]
pub type vlc_css_declaration_t = VlcCssDeclaration;
#[allow(non_camel_case_types)]
pub type vlc_css_rule_t = VlcCssRule;
#[allow(non_camel_case_types)]
pub type vlc_css_expr_t = VlcCssExpr;
#[allow(non_camel_case_types)]
pub type vlc_css_term_t = VlcCssTerm;
#[allow(non_camel_case_types)]
pub type vlc_css_match_e = VlcCssMatch;
#[allow(non_camel_case_types)]
pub type vlc_css_relation_e = VlcCssRelation;

/// Cleans a `VlcCssTerm` in place (`vlc_css_term_Clean`).
pub fn vlc_css_term_clean(term: &mut VlcCssTerm) {
    term.clean();
}

/// Appends a term to `expr` (`vlc_css_expression_AddTerm`).
pub fn vlc_css_expression_add_term(expr: &mut VlcCssExpr, op: char, term: VlcCssTerm) -> bool {
    expr.add_term(op, term)
}

/// Creates a new expression initialized with `term` (`vlc_css_expression_New`).
pub fn vlc_css_expression_new(term: VlcCssTerm) -> Box<VlcCssExpr> {
    Box::new(VlcCssExpr::new(term))
}

/// Appends `b` to declaration chain `a` (`vlc_css_declarations_Append`).
pub fn vlc_css_declarations_append(
    a: &mut VlcCssDeclaration,
    b: Box<VlcCssDeclaration>,
) {
    a.append(b);
}

/// Creates a new declaration (`vlc_css_declaration_New`).
pub fn vlc_css_declaration_new(property: &str) -> Box<VlcCssDeclaration> {
    Box::new(VlcCssDeclaration::new(property))
}

/// Appends `b` to selector chain `a` (`vlc_css_selector_Append`).
pub fn vlc_css_selector_append(a: &mut VlcCssSelector, b: Box<VlcCssSelector>) {
    a.append(b);
}

/// Adds a specifier to `sel` (`vlc_css_selector_AddSpecifier`).
pub fn vlc_css_selector_add_specifier(sel: &mut VlcCssSelector, spec: Box<VlcCssSelector>) {
    sel.add_specifier(spec);
}

/// Creates a new selector (`vlc_css_selector_New`).
pub fn vlc_css_selector_new(
    selector_type: VlcCssSelectorType,
    name: &str,
) -> Box<VlcCssSelector> {
    Box::new(VlcCssSelector::new(selector_type, name))
}

/// Creates a new rule (`vlc_css_rule_New`).
pub fn vlc_css_rule_new() -> Box<VlcCssRule> {
    Box::new(VlcCssRule::new())
}

/// Adds `rule` to `parser` (`vlc_css_parser_AddRule`).
pub fn vlc_css_parser_add_rule(parser: &mut VlcCssParser, rule: Box<VlcCssRule>) {
    parser.add_rule(rule);
}

/// Formats debug output for `parser` (`vlc_css_parser_Debug`).
pub fn vlc_css_parser_debug(parser: &VlcCssParser) -> String {
    parser.debug_string()
}

/// Cleans `parser` (`vlc_css_parser_Clean`).
pub fn vlc_css_parser_clean(parser: &mut VlcCssParser) {
    parser.clean();
}

/// Initializes `parser` (`vlc_css_parser_Init`).
pub fn vlc_css_parser_init(parser: &mut VlcCssParser) {
    parser.init();
}

/// Parses CSS bytes (`vlc_css_parser_ParseBytes`).
pub fn vlc_css_parser_parse_bytes(parser: &mut VlcCssParser, data: &[u8]) -> bool {
    parser.parse_bytes(data)
}

/// Parses a CSS string (`vlc_css_parser_ParseString`).
pub fn vlc_css_parser_parse_string(parser: &mut VlcCssParser, css: &str) -> bool {
    parser.parse_string(css)
}

/// Formats a single selector node for debugging (`css_selector_Debug`).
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
        VlcCssSelectorType::SelectorSimple => out.push_str(&format!("<{}>\n", sel.psz_name)),
        VlcCssSelectorType::SelectorPseudoClass => out.push_str(&format!(":{}\n", sel.psz_name)),
        VlcCssSelectorType::SelectorPseudoElement => {
            out.push_str(&format!("::{}\n", sel.psz_name))
        }
        VlcCssSelectorType::SpecifierId => out.push_str(&format!("{}\n", sel.psz_name)),
        VlcCssSelectorType::SpecifierClass => out.push_str(&format!(".{}\n", sel.psz_name)),
        VlcCssSelectorType::SpecifierAttrib => out.push_str(&format!("[{}]\n", sel.psz_name)),
    }
    out
}

/// Formats a rule node for debugging (`css_rule_Debug`).
pub fn css_rule_debug(rule: &VlcCssRule) -> String {
    let mut out = String::from("add for rule nodes:\n");
    if let Some(selectors) = rule.p_selectors.as_deref() {
        for sel in selectors.iter() {
            out.push_str(&css_selector_debug(sel));
            for spec in sel.specifiers.iter() {
                out.push_str(&css_selector_debug(spec));
            }
            if sel.p_next.is_some() {
                out.push_str("add nodes\n");
            }
        }
    }
    if let Some(declarations) = rule.p_declarations.as_deref() {
        for decl in declarations.iter() {
            out.push_str(&format!("set {} to ", decl.psz_property));
            if let Some(expr) = decl.expr.as_deref() {
                for item in &expr.seq {
                    out.push_str(&format!(
                        "term {} ",
                        item.term.psz.as_deref().unwrap_or("")
                    ));
                }
            }
            out.push('\n');
        }
    }
    out
}

// -----------------------------------------------------------------------------
// Unescaping & Unquoting helpers (matching css_parser.c)
// -----------------------------------------------------------------------------

/// Unescapes CSS escape sequences in place (`vlc_css_unescape`).
///
/// Supports `\n`, `\f`, `\r` (and `\rn` -> `\r\n`), 1–6 hex-digit Unicode codepoints
/// (with optional single trailing space), and backslash-escaped literal characters.
pub fn vlc_css_unescape(s: &mut String) {
    let unescaped = vlc_css_unescaped(s);
    *s = unescaped;
}

/// Returns an unescaped copy of `s` (`vlc_css_unescaped`).
pub fn vlc_css_unescaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 1;
            if i >= bytes.len() {
                break;
            }
            match bytes[i] {
                b'n' => {
                    out.push('\n');
                    i += 1;
                }
                b'f' => {
                    out.push('\x0C');
                    i += 1;
                }
                b'r' => {
                    out.push('\r');
                    i += 1;
                    if i < bytes.len() && bytes[i] == b'n' {
                        out.push('\n');
                        i += 1;
                    }
                }
                c if c.is_ascii_hexdigit() => {
                    let start = i;
                    let mut count = 0;
                    while count < 6 && i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                        i += 1;
                        count += 1;
                    }
                    let hex_str = &s[start..i];
                    let codepoint = u32::from_str_radix(hex_str, 16).unwrap_or(0xFFFD);
                    if count < 6 && i < bytes.len() && bytes[i] == b' ' {
                        i += 1;
                    }
                    out.push(char::from_u32(codepoint).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                _ => {
                    if let Some(ch) = s[i..].chars().next() {
                        out.push(ch);
                        i += ch.len_utf8();
                    }
                }
            }
        } else if let Some(ch) = s[i..].chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        }
    }

    out
}

/// Strips matching surrounding single or double quotes (`vlc_css_unquoted`).
pub fn vlc_css_unquoted(s: &str) -> String {
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && (bytes[0] == b'\'' || bytes[0] == b'"') && bytes[bytes.len() - 1] == bytes[0]
    {
        s[1..s.len() - 1].to_owned()
    } else {
        s.to_owned()
    }
}

/// Strips matching quotes and unescapes CSS escape sequences (`vlc_css_unquotedunescaped`).
pub fn vlc_css_unquoted_unescaped(s: &str) -> String {
    vlc_css_unescaped(&vlc_css_unquoted(s))
}

/// Exact-name alias for `vlc_css_unquotedunescaped`.
pub fn vlc_css_unquotedunescaped(s: &str) -> String {
    vlc_css_unquoted_unescaped(s)
}

// -----------------------------------------------------------------------------
// Pure-Rust CSS recursive-descent parser for ParseBytes / ParseString
// -----------------------------------------------------------------------------

struct CssCursor<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> CssCursor<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.rest().starts_with(pat)
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws_and_comments(&mut self) -> bool {
        let mut saw_ws = false;
        loop {
            while let Some(ch) = self.peek() {
                if ch.is_ascii_whitespace() {
                    saw_ws = true;
                    self.bump();
                } else {
                    break;
                }
            }
            if self.starts_with("/*") {
                saw_ws = true;
                self.pos += 2;
                if let Some(end) = self.rest().find("*/") {
                    self.pos += end + 2;
                } else {
                    self.pos = self.src.len();
                    break;
                }
            } else {
                break;
            }
        }
        saw_ws
    }

    fn skip_at_rule(&mut self) -> bool {
        let mut brace_depth = 0usize;
        while let Some(ch) = self.peek() {
            if ch == '"' || ch == '\'' {
                if self.read_quoted_raw().is_none() {
                    return false;
                }
                continue;
            }
            if self.starts_with("/*") {
                self.skip_ws_and_comments();
                continue;
            }
            self.bump();
            match ch {
                '{' => brace_depth += 1,
                '}' => {
                    if brace_depth <= 1 {
                        return true;
                    }
                    brace_depth -= 1;
                }
                ';' if brace_depth == 0 => return true,
                _ => {}
            }
        }
        false
    }

    fn parse_rule(&mut self) -> Option<VlcCssRule> {
        let selectors = self.parse_selector_list()?;
        self.skip_ws_and_comments();
        if self.peek() != Some('{') {
            return None;
        }
        self.bump();

        let declarations = self.parse_declarations()?;
        self.skip_ws_and_comments();
        if self.peek() != Some('}') {
            return None;
        }
        self.bump();

        Some(VlcCssRule {
            b_valid: true,
            p_selectors: Some(Box::new(selectors)),
            p_declarations: declarations.map(Box::new),
            p_next: None,
        })
    }

    fn parse_selector_list(&mut self) -> Option<VlcCssSelector> {
        let mut head = self.parse_complex_selector()?;
        loop {
            self.skip_ws_and_comments();
            if self.peek() == Some(',') {
                self.bump();
                self.skip_ws_and_comments();
                let next_sel = self.parse_complex_selector()?;
                head.append(Box::new(next_sel));
            } else {
                break;
            }
        }
        Some(head)
    }

    fn parse_complex_selector(&mut self) -> Option<VlcCssSelector> {
        let mut head = self.parse_compound_selector(VlcCssRelation::SelfRel)?;
        loop {
            let saw_ws = self.skip_ws_and_comments();
            match self.peek() {
                None | Some('{') | Some(',') => break,
                Some('+') => {
                    self.bump();
                    self.skip_ws_and_comments();
                    let next = self.parse_compound_selector(VlcCssRelation::DirectAdjacent)?;
                    head.append(Box::new(next));
                }
                Some('~') => {
                    self.bump();
                    self.skip_ws_and_comments();
                    let next = self.parse_compound_selector(VlcCssRelation::IndirectAdjacent)?;
                    head.append(Box::new(next));
                }
                Some('>') => {
                    self.bump();
                    self.skip_ws_and_comments();
                    let next = self.parse_compound_selector(VlcCssRelation::Child)?;
                    head.append(Box::new(next));
                }
                Some(_) if saw_ws => {
                    let next = self.parse_compound_selector(VlcCssRelation::Descendent)?;
                    head.append(Box::new(next));
                }
                Some(_) => return None,
            }
        }
        Some(head)
    }

    fn parse_compound_selector(&mut self, combinator: VlcCssRelation) -> Option<VlcCssSelector> {
        let mut primary: Option<VlcCssSelector> = None;

        // Optional simple type / universal selector first.
        if let Some(ch) = self.peek() {
            if ch == '*' {
                self.bump();
                let mut sel = VlcCssSelector::new(VlcCssSelectorType::SelectorSimple, "*");
                sel.combinator = combinator;
                primary = Some(sel);
            } else if is_ident_start(ch) {
                let ident = self.read_ident()?;
                let mut sel = VlcCssSelector::new(VlcCssSelectorType::SelectorSimple, ident);
                sel.combinator = combinator;
                primary = Some(sel);
            }
        }

        // One or more specifiers (#id, .class, [attr...], :pseudo, ::pseudo).
        loop {
            let spec = match self.peek() {
                Some('#') => {
                    self.bump();
                    let name = self.read_ident()?;
                    Some(VlcCssSelector::new(
                        VlcCssSelectorType::SpecifierId,
                        format!("#{name}"),
                    ))
                }
                Some('.') => {
                    self.bump();
                    let name = self.read_ident()?;
                    Some(VlcCssSelector::new(VlcCssSelectorType::SpecifierClass, name))
                }
                Some('[') => Some(self.parse_attrib_specifier()?),
                Some(':') => Some(self.parse_pseudo_specifier()?),
                _ => None,
            };

            match spec {
                Some(mut s) => {
                    if let Some(ref mut p) = primary {
                        p.add_specifier(Box::new(s));
                    } else {
                        s.combinator = combinator;
                        primary = Some(s);
                    }
                }
                None => break,
            }
        }

        primary
    }

    fn parse_attrib_specifier(&mut self) -> Option<VlcCssSelector> {
        self.bump(); // '['
        self.skip_ws_and_comments();
        let attr = self.read_ident()?;
        let mut sel = VlcCssSelector::new(VlcCssSelectorType::SpecifierAttrib, attr);
        self.skip_ws_and_comments();

        let match_op = if self.starts_with("~=") {
            self.pos += 2;
            Some(VlcCssMatch::Includes)
        } else if self.starts_with("|=") {
            self.pos += 2;
            Some(VlcCssMatch::DashMatch)
        } else if self.starts_with("^=") {
            self.pos += 2;
            Some(VlcCssMatch::BeginsWith)
        } else if self.starts_with("$=") {
            self.pos += 2;
            Some(VlcCssMatch::EndsWith)
        } else if self.starts_with("*=") {
            self.pos += 2;
            Some(VlcCssMatch::Contains)
        } else if self.peek() == Some('=') {
            self.bump();
            Some(VlcCssMatch::Equals)
        } else {
            None
        };

        if let Some(op) = match_op {
            sel.match_op = op;
            self.skip_ws_and_comments();
            let val = match self.peek() {
                Some('"') | Some('\'') => vlc_css_unquoted_unescaped(&self.read_quoted_raw()?),
                _ => self.read_ident()?,
            };
            sel.p_matchsel = Some(Box::new(VlcCssSelector::new(
                VlcCssSelectorType::SelectorSimple,
                val,
            )));
            self.skip_ws_and_comments();
        }

        if self.peek() != Some(']') {
            return None;
        }
        self.bump();
        Some(sel)
    }

    fn parse_pseudo_specifier(&mut self) -> Option<VlcCssSelector> {
        self.bump(); // first ':'
        let is_element = if self.peek() == Some(':') {
            self.bump();
            true
        } else {
            false
        };
        let mut name = self.read_ident()?;
        if self.peek() == Some('(') {
            let args = self.read_balanced_parens()?;
            name.push('(');
            name.push_str(args.trim());
            name.push(')');
        }
        let kind = if is_element {
            VlcCssSelectorType::SelectorPseudoElement
        } else {
            VlcCssSelectorType::SelectorPseudoClass
        };
        Some(VlcCssSelector::new(kind, name))
    }

    fn parse_declarations(&mut self) -> Option<Option<VlcCssDeclaration>> {
        let mut head: Option<VlcCssDeclaration> = None;

        loop {
            self.skip_ws_and_comments();
            match self.peek() {
                None => return None,
                Some('}') => break,
                Some(';') => {
                    self.bump();
                    continue;
                }
                _ => {}
            }

            let prop = self.read_ident()?;
            self.skip_ws_and_comments();
            if self.peek() != Some(':') {
                return None;
            }
            self.bump();
            self.skip_ws_and_comments();

            let expr = self.parse_expression(&[';', '}'])?;
            let mut decl = VlcCssDeclaration::new(prop);
            decl.expr = Some(Box::new(expr));

            if let Some(ref mut existing) = head {
                existing.append(Box::new(decl));
            } else {
                head = Some(decl);
            }

            self.skip_ws_and_comments();
            if self.peek() == Some(';') {
                self.bump();
            } else if self.peek() != Some('}') {
                return None;
            }
        }

        Some(head)
    }

    fn parse_expression(&mut self, terminators: &[char]) -> Option<VlcCssExpr> {
        let mut expr = VlcCssExpr::default();
        let mut pending_op = '\0';

        loop {
            let saw_ws = self.skip_ws_and_comments();
            if !expr.is_empty() && pending_op == '\0' && saw_ws {
                pending_op = ' ';
            }
            match self.peek() {
                None => return None,
                Some(ch) if terminators.contains(&ch) => break,
                Some(',') | Some('/') => {
                    pending_op = self.bump()?;
                    continue;
                }
                Some('!') => {
                    // Handle !important gracefully by skipping the marker or parsing as identifier.
                    self.bump();
                    self.skip_ws_and_comments();
                    if let Some(ident) = self.read_ident() {
                        expr.add_term(
                            pending_op,
                            VlcCssTerm::text(VlcCssTermType::Identifier, format!("!{ident}")),
                        );
                        pending_op = '\0';
                        continue;
                    } else {
                        return None;
                    }
                }
                _ => {}
            }

            let term = self.parse_term()?;
            expr.add_term(pending_op, term);
            pending_op = '\0';
        }

        if expr.is_empty() {
            None
        } else {
            Some(expr)
        }
    }

    fn parse_term(&mut self) -> Option<VlcCssTerm> {
        self.skip_ws_and_comments();
        let ch = self.peek()?;

        // Quoted string
        if ch == '"' || ch == '\'' {
            let raw = self.read_quoted_raw()?;
            return Some(VlcCssTerm::text(
                VlcCssTermType::String,
                vlc_css_unquoted_unescaped(&raw),
            ));
        }

        // Hex color
        if ch == '#' {
            self.bump();
            let start = self.pos;
            while let Some(c) = self.peek() {
                if c.is_ascii_hexdigit() {
                    self.bump();
                } else {
                    break;
                }
            }
            if self.pos == start {
                return None;
            }
            let hex = format!("#{}", &self.src[start..self.pos]);
            return Some(VlcCssTerm::text(VlcCssTermType::HexColor, hex));
        }

        // Number / percentage / dimension (with optional leading +/-)
        if ch.is_ascii_digit()
            || ch == '.'
            || ((ch == '+' || ch == '-') && self.looks_like_number_after_sign())
        {
            return self.parse_numeric_term();
        }

        // Unicode range U+...
        if (ch == 'U' || ch == 'u') && self.rest().get(1..2) == Some("+") {
            let start = self.pos;
            self.pos += 2;
            while let Some(c) = self.peek() {
                if c.is_ascii_hexdigit() || c == '?' || c == '-' {
                    self.bump();
                } else {
                    break;
                }
            }
            return Some(VlcCssTerm::text(
                VlcCssTermType::UnicodeRange,
                &self.src[start..self.pos],
            ));
        }

        // Identifier, url(...), or function(...)
        let ident = self.read_ident()?;
        if self.peek() == Some('(') {
            if ident.eq_ignore_ascii_case("url") {
                let inner = self.read_balanced_parens()?;
                let cleaned = vlc_css_unquoted_unescaped(inner.trim());
                return Some(VlcCssTerm::text(VlcCssTermType::Uri, cleaned));
            }
            self.bump(); // '('
            let args = self.parse_expression(&[')'])?;
            if self.peek() != Some(')') {
                return None;
            }
            self.bump();
            return Some(VlcCssTerm::function_call(ident, args));
        }

        Some(VlcCssTerm::text(VlcCssTermType::Identifier, ident))
    }

    fn looks_like_number_after_sign(&self) -> bool {
        let mut chars = self.rest().chars();
        chars.next();
        match chars.next() {
            Some(c) if c.is_ascii_digit() => true,
            Some('.') => matches!(chars.next(), Some(d) if d.is_ascii_digit()),
            _ => false,
        }
    }

    fn parse_numeric_term(&mut self) -> Option<VlcCssTerm> {
        let start = self.pos;
        if matches!(self.peek(), Some('+') | Some('-')) {
            self.bump();
        }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.bump();
            } else {
                break;
            }
        }
        if self.peek() == Some('.') {
            self.bump();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    self.bump();
                } else {
                    break;
                }
            }
        }

        let num_str = &self.src[start..self.pos];
        let val: f32 = num_str.parse().ok()?;

        if self.peek() == Some('%') {
            self.bump();
            return Some(VlcCssTerm::number(VlcCssTermType::Percent, val));
        }

        if let Some(c) = self.peek() {
            if is_ident_start(c) {
                let unit = self.read_ident()?;
                let term_type = if unit.eq_ignore_ascii_case("em") {
                    VlcCssTermType::Ems
                } else if unit.eq_ignore_ascii_case("ex") {
                    VlcCssTermType::Exs
                } else if unit.eq_ignore_ascii_case("px") {
                    VlcCssTermType::Pixels
                } else if unit.eq_ignore_ascii_case("pt") {
                    VlcCssTermType::Points
                } else if unit.eq_ignore_ascii_case("mm") {
                    VlcCssTermType::Millimeters
                } else if unit.eq_ignore_ascii_case("ms") {
                    VlcCssTermType::Milliseconds
                } else if unit.eq_ignore_ascii_case("hz") {
                    VlcCssTermType::Hertz
                } else if unit.eq_ignore_ascii_case("deg") {
                    VlcCssTermType::Degrees
                } else {
                    let mut term = VlcCssTerm::number(VlcCssTermType::Dimension, val);
                    term.psz = Some(unit);
                    return Some(term);
                };
                return Some(VlcCssTerm::number(term_type, val));
            }
        }

        Some(VlcCssTerm::number(VlcCssTermType::None, val))
    }

    fn read_ident(&mut self) -> Option<String> {
        let start = self.pos;
        let first = self.peek()?;
        if !is_ident_start(first) {
            return None;
        }
        while let Some(c) = self.peek() {
            if is_ident_char(c) {
                self.bump();
            } else if c == '\\' {
                self.bump();
                if let Some(esc) = self.peek() {
                    if esc != '\n' && esc != '\r' {
                        self.bump();
                    }
                }
            } else {
                break;
            }
        }
        if self.pos == start {
            None
        } else {
            Some(vlc_css_unescaped(&self.src[start..self.pos]))
        }
    }

    fn read_quoted_raw(&mut self) -> Option<String> {
        let start = self.pos;
        let quote = self.bump()?;
        while let Some(c) = self.bump() {
            if c == '\\' {
                self.bump();
            } else if c == quote {
                return Some(self.src[start..self.pos].to_owned());
            }
        }
        None
    }

    fn read_balanced_parens(&mut self) -> Option<String> {
        if self.bump() != Some('(') {
            return None;
        }
        let start = self.pos;
        let mut depth = 1usize;
        while let Some(c) = self.peek() {
            if c == '"' || c == '\'' {
                self.read_quoted_raw()?;
                continue;
            }
            self.bump();
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(self.src[start..self.pos - 1].to_owned());
                    }
                }
                _ => {}
            }
        }
        None
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || ch == '-' || ch == '\\' || !ch.is_ascii()
}

fn is_ident_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || !ch.is_ascii()
}

impl fmt::Display for VlcCssParser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.debug_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_and_unquote_match_css_rules() {
        assert_eq!(vlc_css_unquoted("\"hello\""), "hello");
        assert_eq!(vlc_css_unquoted("'world'"), "world");
        assert_eq!(vlc_css_unquoted("'unclosed"), "'unclosed");
        assert_eq!(vlc_css_unquoted("\""), "\"");

        assert_eq!(vlc_css_unescaped("a\\nb\\fc\\r\\nd"), "a\nb\x0Cc\r\nd");
        assert_eq!(vlc_css_unescaped("a\\rn"), "a\r\n");
        assert_eq!(vlc_css_unescaped("\\41 B\\000043D"), "ABCD");
        assert_eq!(vlc_css_unquotedunescaped("\"foo\\:bar\\20 baz\""), "foo:bar baz");
    }

    #[test]
    fn parse_webvtt_css_rules_selectors_and_terms() {
        let css = r#"
            /* WebVTT cue styling */
            ::cue(v[voice="Esmeralda"]) {
                color: #00ff00;
                font-size: 1.5em;
                background-color: rgba(0, 0, 0, 50%);
            }
            c.yellow + c.bold > span#hi {
                opacity: 0.75;
            }
        "#;

        let mut parser = VlcCssParser::new();
        assert!(vlc_css_parser_parse_string(&mut parser, css));
        assert_eq!(parser.rules.len(), 2);

        let rules: Vec<&VlcCssRule> = parser.rules.iter().collect();
        assert!(rules[0].b_valid);
        let sel0 = rules[0].p_selectors.as_deref().unwrap();
        assert_eq!(sel0.selector_type, VlcCssSelectorType::SelectorPseudoElement);
        assert_eq!(sel0.psz_name, "cue(v[voice=\"Esmeralda\"])");

        let decls0: Vec<&VlcCssDeclaration> =
            rules[0].p_declarations.as_deref().unwrap().iter().collect();
        assert_eq!(decls0.len(), 3);
        assert_eq!(decls0[0].psz_property, "color");
        assert_eq!(
            decls0[0].expr.as_ref().unwrap().seq[0].term.term_type,
            VlcCssTermType::HexColor
        );
        assert_eq!(
            decls0[0].expr.as_ref().unwrap().seq[0].term.psz.as_deref(),
            Some("#00ff00")
        );

        assert_eq!(decls0[1].psz_property, "font-size");
        assert_eq!(
            decls0[1].expr.as_ref().unwrap().seq[0].term.term_type,
            VlcCssTermType::Ems
        );
        assert_eq!(decls0[1].expr.as_ref().unwrap().seq[0].term.val, 1.5);

        assert_eq!(decls0[2].psz_property, "background-color");
        let fn_term = &decls0[2].expr.as_ref().unwrap().seq[0].term;
        assert_eq!(fn_term.term_type, VlcCssTermType::Function);
        assert_eq!(fn_term.psz.as_deref(), Some("rgba"));
        assert_eq!(fn_term.function.as_ref().unwrap().len(), 4);

        let sel1_chain: Vec<&VlcCssSelector> = rules[1].p_selectors.as_deref().unwrap().iter().collect();
        assert_eq!(sel1_chain.len(), 3);
        assert_eq!(sel1_chain[0].combinator, VlcCssRelation::SelfRel);
        assert_eq!(sel1_chain[1].combinator, VlcCssRelation::DirectAdjacent);
        assert_eq!(sel1_chain[2].combinator, VlcCssRelation::Child);
        let spec_id = sel1_chain[2].specifiers.p_first.as_deref().unwrap();
        assert_eq!(spec_id.selector_type, VlcCssSelectorType::SpecifierId);
        assert_eq!(spec_id.psz_name, "#hi");
    }

    #[test]
    fn parse_bytes_utf8_bom_and_invalid_input() {
        let mut parser = VlcCssParser::new();
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(b"cue[lang|=\"en\"] { font-family: \"Arial\", sans-serif; }");
        assert!(vlc_css_parser_parse_bytes(&mut parser, &bytes));
        assert_eq!(parser.rules.len(), 1);

        let rule = parser.rules.p_first.as_deref().unwrap();
        let sel = rule.p_selectors.as_deref().unwrap();
        let attr = sel.specifiers.p_first.as_deref().unwrap();
        assert_eq!(attr.selector_type, VlcCssSelectorType::SpecifierAttrib);
        assert_eq!(attr.match_op, VlcCssMatch::DashMatch);
        assert_eq!(
            attr.p_matchsel.as_deref().map(|m| m.psz_name.as_str()),
            Some("en")
        );

        assert!(!vlc_css_parser_parse_bytes(&mut parser, &[0xFF, 0xFE]));
        assert!(!vlc_css_parser_parse_string(&mut parser, "div { color: red"));

        vlc_css_parser_clean(&mut parser);
        assert!(parser.rules.is_empty());
    }

    #[test]
    fn term_type_constants_and_chain_builders() {
        assert_eq!(TYPE_INVALID, TYPE_NONE);
        assert!(!VlcCssTermType::Pixels.has_string_payload());
        assert!(VlcCssTermType::String.has_string_payload());
        assert!(VlcCssTermType::Uri.has_string_payload());

        let mut term = VlcCssTerm::text(VlcCssTermType::Identifier, "bold");
        vlc_css_term_clean(&mut term);
        assert_eq!(term.term_type, VlcCssTermType::None);
        assert_eq!(term.psz, None);

        let mut expr = vlc_css_expression_new(VlcCssTerm::number(VlcCssTermType::Pixels, 12.0));
        assert!(vlc_css_expression_add_term(
            &mut expr,
            ' ',
            VlcCssTerm::number(VlcCssTermType::Percent, 100.0)
        ));
        assert_eq!(expr.len(), 2);

        let mut decl = vlc_css_declaration_new("margin");
        vlc_css_declarations_append(&mut decl, vlc_css_declaration_new("padding"));
        assert_eq!(decl.iter().count(), 2);
    }
}
