//! Stream Output Chain (`SoutChain`, `SoutModule`, `SoutOption`) builder for MRLs.
//!
//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/soutchain.hpp`
//! (and its inline/paired definitions from `modules/gui/qt/util/soutchain.cpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2019 Jérôme Froissart <software@froiss.art>
//! - License: GPL-2.0-or-later

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Escapes `'`, `"`, and `\` with a leading `\`, matching VLC's `config_StringEscape`.
fn config_string_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\'' | '"' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Formats a signed 32-bit integer in the given radix (`2..=36`), matching `QString::number(int, int)`.
fn format_int_radix(value: i32, radix: u32) -> String {
    let radix = if (2..=36).contains(&radix) { radix } else { 10 };
    if radix == 10 {
        return value.to_string();
    }

    let negative = value < 0;
    let mut mag = i64::from(value).unsigned_abs();
    if mag == 0 {
        return "0".to_owned();
    }

    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut buf = Vec::new();
    let base = u64::from(radix);
    while mag > 0 {
        let rem = (mag % base) as usize;
        buf.push(DIGITS[rem]);
        mag /= base;
    }
    if negative {
        buf.push(b'-');
    }
    buf.reverse();
    // All pushed bytes are ASCII digits, lowercase letters, or '-'.
    String::from_utf8(buf).unwrap_or_else(|_| value.to_string())
}

/// Discriminant for [`SoutOption`] storage and formatting.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoutOptionKind {
    String,
    EscapedString,
    Nested,
}

/// Option value attached to a [`SoutModule`], which may be a plain string,
/// a pre-escaped string, or a nested [`SoutModule`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutOption {
    kind: SoutOptionKind,
    string_value: String,
    nested_module: SoutModule,
}

impl SoutOption {
    /// Constructs a string option. If `escaped` is `true`, [`Self::to_string`] returns `value` verbatim.
    pub fn new(value: impl Into<String>, escaped: bool) -> Self {
        Self {
            kind: if escaped {
                SoutOptionKind::EscapedString
            } else {
                SoutOptionKind::String
            },
            string_value: value.into(),
            nested_module: SoutModule::new(""),
        }
    }

    /// Constructs an unescaped string option.
    pub fn from_string(value: impl Into<String>) -> Self {
        Self::new(value, false)
    }

    /// Constructs a pre-escaped string option.
    pub fn escaped(value: impl Into<String>) -> Self {
        Self::new(value, true)
    }

    /// Constructs a nested module option.
    pub fn from_module(module: SoutModule) -> Self {
        Self {
            kind: SoutOptionKind::Nested,
            string_value: String::new(),
            nested_module: module,
        }
    }

    /// Returns the kind of this option.
    pub fn kind(&self) -> SoutOptionKind {
        self.kind
    }

    /// Formats this option value for inclusion in an MRL string.
    pub fn to_string(&self) -> String {
        match self.kind {
            SoutOptionKind::EscapedString => self.string_value.clone(),
            SoutOptionKind::String => {
                if self.string_value.is_empty() {
                    return String::new();
                }
                let needs_quotes = self.string_value.contains(['=', ',', ' ', '\t']);
                let escaped = config_string_escape(&self.string_value);
                if needs_quotes {
                    format!("'{escaped}'")
                } else {
                    escaped
                }
            }
            SoutOptionKind::Nested => self.nested_module.to_string(),
        }
    }
}

impl fmt::Display for SoutOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string())
    }
}

impl From<&str> for SoutOption {
    fn from(value: &str) -> Self {
        Self::new(value, false)
    }
}

impl From<String> for SoutOption {
    fn from(value: String) -> Self {
        Self::new(value, false)
    }
}

impl From<SoutModule> for SoutOption {
    fn from(module: SoutModule) -> Self {
        Self::from_module(module)
    }
}

/// A single stream-output module with an ordered list of key/value options.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutModule {
    module_name: String,
    options: Vec<(String, SoutOption)>,
}

impl SoutModule {
    /// Creates a new module with the given name and no options.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            module_name: name.into(),
            options: Vec::new(),
        }
    }

    /// Returns the module's name.
    pub fn module_name(&self) -> &str {
        &self.module_name
    }

    /// Returns the ordered slice of `(name, value)` options.
    pub fn options(&self) -> &[(String, SoutOption)] {
        &self.options
    }

    /// Appends an option with a [`SoutOption`] (or convertible) value.
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<SoutOption>) {
        self.options.push((name.into(), value.into()));
    }

    /// Appends a string option with explicit escaping control.
    pub fn option_str(
        &mut self,
        name: impl Into<String>,
        value: impl Into<String>,
        escaped: bool,
    ) {
        self.options
            .push((name.into(), SoutOption::new(value, escaped)));
    }

    /// Appends a valueless flag option.
    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.options.push((name.into(), SoutOption::new("", false)));
    }

    /// Serializes the module as `name` or `name{opt1,opt2=val,...}`.
    pub fn to_string(&self) -> String {
        let mut s = self.module_name.clone();
        if !self.options.is_empty() {
            s.push('{');
            for (idx, (key, opt)) in self.options.iter().enumerate() {
                s.push_str(key);
                let value = opt.to_string();
                if !value.is_empty() {
                    s.push('=');
                    s.push_str(&value);
                }
                if idx + 1 < self.options.len() {
                    s.push(',');
                }
            }
            s.push('}');
        }
        s
    }
}

impl fmt::Display for SoutModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string())
    }
}

/// Helps build VLC Stream Output MRLs.
///
/// An MRL has the following structure:
/// - a header
/// - any number of modules, which have:
///   - a name
///   - any number of `key(=value)` pairs, where values can be nested modules
///
/// Example of MRL:
/// `HEADERmodule1{a,b=val}:module2:module3{opt,arg=\"value with automatically escaped quotes\",stuff=nestedModule{subkey=subvalue}}`
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SoutChain {
    hdr: String,
    modules: Vec<SoutModule>,
}

impl SoutChain {
    /// Creates a new `SoutChain` with the given header string (use `""` for no header).
    pub fn new(header: impl Into<String>) -> Self {
        Self {
            hdr: header.into(),
            modules: Vec::new(),
        }
    }

    /// Clears the header and all modules from this chain.
    pub fn clear(&mut self) {
        self.hdr.clear();
        self.modules.clear();
    }

    /// Replaces the chain header.
    pub fn header(&mut self, new_header: impl Into<String>) {
        self.hdr = new_header.into();
    }

    /// Appends a new module with the given name and returns a mutable reference to it.
    pub fn begin(&mut self, module: impl Into<String>) -> &mut SoutModule {
        let idx = self.modules.len();
        self.modules.push(SoutModule::new(module));
        &mut self.modules[idx]
    }

    /// Compatibility no-op kept from the older `SoutChain` API.
    pub fn end(&mut self) {}

    /// Appends an already constructed [`SoutModule`] to the chain.
    pub fn module(&mut self, module: SoutModule) {
        self.modules.push(module);
    }

    /// Returns the modules currently in this chain.
    pub fn modules(&self) -> &[SoutModule] {
        &self.modules
    }

    /// Compatibility method: appends a string option to the most recently added module, if any.
    pub fn option(
        &mut self,
        name: impl Into<String>,
        value: impl Into<String>,
        escaped: bool,
    ) {
        if let Some(last) = self.modules.last_mut() {
            last.option_str(name, value, escaped);
        }
    }

    /// Compatibility method: appends a valueless option to the most recently added module, if any.
    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.option(name, "", false);
    }

    /// Compatibility method: appends an integer option formatted in `radix` (default `10`).
    pub fn option_int(&mut self, name: impl Into<String>, value: i32, radix: u32) {
        self.option(name, format_int_radix(value, radix), false);
    }

    /// Compatibility method: appends a floating-point option to the most recently added module.
    pub fn option_float(&mut self, name: impl Into<String>, value: f64) {
        self.option(name, value.to_string(), false);
    }

    /// Compatibility method: appends a `<base>:<int>` option formatted in `radix` (default `10`).
    pub fn option_base_int(
        &mut self,
        name: impl Into<String>,
        base: &str,
        value: i32,
        radix: u32,
    ) {
        let combined = format!("{base}:{}", format_int_radix(value, radix));
        self.option(name, combined, false);
    }

    /// Compatibility method: appends a nested module option to the most recently added module.
    pub fn option_nested(&mut self, name: impl Into<String>, nested: SoutModule) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, SoutOption::from_module(nested));
        }
    }

    /// Returns the chain header.
    pub fn get_header(&self) -> &str {
        &self.hdr
    }

    /// Serializes the entire chain as `<header><mod1>:<mod2>:...`.
    pub fn to_string(&self) -> String {
        let mut chain = self.hdr.clone();
        for (idx, module) in self.modules.iter().enumerate() {
            chain.push_str(&module.to_string());
            if idx + 1 < self.modules.len() {
                chain.push(':');
            }
        }
        chain
    }
}

impl fmt::Display for SoutChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_escaping_and_quoting() {
        assert_eq!(SoutOption::new("", false).to_string(), "");
        assert_eq!(SoutOption::new("simple", false).to_string(), "simple");
        assert_eq!(
            SoutOption::new("hello world", false).to_string(),
            "'hello world'"
        );
        assert_eq!(
            SoutOption::new("a=\"b\"", false).to_string(),
            "'a=\\\"b\\\"'"
        );
        assert_eq!(
            SoutOption::new("foo'bar\\baz", false).to_string(),
            "foo\\'bar\\\\baz"
        );
        assert_eq!(
            SoutOption::new("\\\"already escaped\\\"", true).to_string(),
            "\\\"already escaped\\\""
        );
    }

    #[test]
    fn module_with_nested_module_and_flags() {
        let mut nested = SoutModule::new("nestedModule");
        nested.option("subkey", "subvalue");

        let mut mod3 = SoutModule::new("module3");
        mod3.option_flag("opt");
        mod3.option_str("arg", "value with quotes", false);
        mod3.option("stuff", nested);

        assert_eq!(
            mod3.to_string(),
            "module3{opt,arg='value with quotes',stuff=nestedModule{subkey=subvalue}}"
        );
    }

    #[test]
    fn chain_build_clear_and_compat_options() {
        let mut chain = SoutChain::new(":sout=#");
        assert_eq!(chain.get_header(), ":sout=#");

        {
            let m1 = chain.begin("module1");
            m1.option_flag("a");
            m1.option("b", "val");
        }
        chain.end();
        chain.module(SoutModule::new("module2"));

        let mut m3 = SoutModule::new("module3");
        m3.option_flag("opt");
        chain.module(m3);
        chain.option_int("vb", 255, 16);
        chain.option_float("scale", 1.5);
        chain.option_base_int("port", "127.0.0.1", 8080, 10);

        let mut sub = SoutModule::new("std");
        sub.option("access", "http");
        chain.option_nested("dst", sub);

        assert_eq!(
            chain.to_string(),
            ":sout=#module1{a,b=val}:module2:module3{opt,vb=ff,scale=1.5,port=127.0.0.1:8080,dst=std{access=http}}"
        );

        chain.clear();
        assert_eq!(chain.get_header(), "");
        assert_eq!(chain.to_string(), "");

        // Compatibility options on an empty chain are safe no-ops.
        chain.option_int("ignored", 42, 10);
        assert_eq!(chain.to_string(), "");
    }

    #[test]
    fn int_radix_formatting_edge_cases() {
        assert_eq!(format_int_radix(0, 16), "0");
        assert_eq!(format_int_radix(-255, 16), "-ff");
        assert_eq!(format_int_radix(i32::MIN, 10), i32::MIN.to_string());
        assert_eq!(format_int_radix(10, 2), "1010");
        // Invalid radix falls back to base 10.
        assert_eq!(format_int_radix(42, 1), "42");
    }
}
