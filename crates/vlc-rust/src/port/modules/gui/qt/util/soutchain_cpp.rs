//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/soutchain.cpp`
//! (with declarations from `modules/gui/qt/util/soutchain.hpp`).
//!
//! Upstream copyright: (C) 2019 Jérôme Froissart <software@froiss.art>.
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), consistent with upstream `soutchain.cpp`.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Escapes `'`, `"`, and `\` with a leading backslash, matching VLC's
/// `config_StringEscape` in `src/config/chain.c`.
pub fn config_string_escape(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\'' | '"' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

/// Formats an integer in the given radix (`2..=36`, defaulting to `10` if out
/// of range), matching Qt's `QString::number(int, int base)`.
fn format_int_radix(value: i32, base: i32) -> String {
    let radix = if (2..=36).contains(&base) {
        base as u32
    } else {
        10
    };
    if value == 0 {
        return "0".to_string();
    }

    let negative = value < 0;
    let mut mag = i64::from(value).unsigned_abs();
    let mut digits = Vec::new();
    while mag > 0 {
        let rem = (mag % u64::from(radix)) as u32;
        if let Some(ch) = char::from_digit(rem, radix) {
            digits.push(ch);
        }
        mag /= u64::from(radix);
    }

    let mut out = String::with_capacity(digits.len() + usize::from(negative));
    if negative {
        out.push('-');
    }
    for ch in digits.into_iter().rev() {
        out.push(ch);
    }
    out
}

/// Kind tag matching `SoutOption::Kind` in `soutchain.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoutOptionKind {
    String,
    EscapedString,
    Nested,
}

/// Option value attached to a [`SoutModule`], matching `SoutOption`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SoutOption {
    /// Raw string value that will be escaped and quoted if needed on serialization.
    String(String),
    /// Pre-escaped string value emitted verbatim on serialization.
    EscapedString(String),
    /// Nested module value serialized via [`SoutModule`].
    Nested(SoutModule),
}

impl SoutOption {
    /// Constructs a string option (`escaped == false`) or pre-escaped option (`escaped == true`).
    pub fn new(value: impl Into<String>, escaped: bool) -> Self {
        if escaped {
            Self::EscapedString(value.into())
        } else {
            Self::String(value.into())
        }
    }

    /// Constructs a pre-escaped string option.
    pub fn escaped(value: impl Into<String>) -> Self {
        Self::EscapedString(value.into())
    }

    /// Constructs a nested module option.
    pub fn nested(module: SoutModule) -> Self {
        Self::Nested(module)
    }

    /// Returns the option's kind tag.
    pub fn kind(&self) -> SoutOptionKind {
        match self {
            Self::String(_) => SoutOptionKind::String,
            Self::EscapedString(_) => SoutOptionKind::EscapedString,
            Self::Nested(_) => SoutOptionKind::Nested,
        }
    }
}

impl From<&str> for SoutOption {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<String> for SoutOption {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<SoutModule> for SoutOption {
    fn from(module: SoutModule) -> Self {
        Self::Nested(module)
    }
}

impl fmt::Display for SoutOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EscapedString(s) => f.write_str(s),
            Self::String(s) => {
                if s.is_empty() {
                    return Ok(());
                }
                let needs_quotes = s.contains(['=', ',', ' ', '\t']);
                let escaped = config_string_escape(s);
                if needs_quotes {
                    write!(f, "'{escaped}'")
                } else {
                    f.write_str(&escaped)
                }
            }
            Self::Nested(module) => fmt::Display::fmt(module, f),
        }
    }
}

/// A single stream-output module with ordered `key[=value]` options (`SoutModule`).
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

    /// Returns the module name.
    pub fn name(&self) -> &str {
        &self.module_name
    }

    /// Returns the ordered list of `(key, value)` options.
    pub fn options(&self) -> &[(String, SoutOption)] {
        &self.options
    }

    /// Appends a `(name, SoutOption)` pair.
    pub fn option(&mut self, name: impl Into<String>, value: SoutOption) {
        self.options.push((name.into(), value));
    }

    /// Appends a string option with optional pre-escaped flag.
    pub fn option_str(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        self.options
            .push((name.into(), SoutOption::new(value, escaped)));
    }

    /// Appends a valueless flag option (`name` with empty string value).
    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.options
            .push((name.into(), SoutOption::String(String::new())));
    }

    /// Appends a nested module option.
    pub fn option_nested(&mut self, name: impl Into<String>, nested: SoutModule) {
        self.options.push((name.into(), SoutOption::Nested(nested)));
    }
}

impl fmt::Display for SoutModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.module_name)?;
        if !self.options.is_empty() {
            f.write_str("{")?;
            for (idx, (key, value)) in self.options.iter().enumerate() {
                if idx > 0 {
                    f.write_str(",")?;
                }
                f.write_str(key)?;
                let rendered = value.to_string();
                if !rendered.is_empty() {
                    write!(f, "={rendered}")?;
                }
            }
            f.write_str("}")?;
        }
        Ok(())
    }
}

/// Builder for VLC stream-output MRL chains (`SoutChain`).
///
/// An MRL consists of an optional header followed by `:`-separated [`SoutModule`]s,
/// e.g. `HEADERmodule1{a,b=val}:module2:module3{opt,stuff=nested{k=v}}`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SoutChain {
    hdr: String,
    modules: Vec<SoutModule>,
}

impl SoutChain {
    /// Creates a new chain with the given header string (use `""` for no header).
    pub fn new(header: impl Into<String>) -> Self {
        Self {
            hdr: header.into(),
            modules: Vec::new(),
        }
    }

    /// Clears both header and all appended modules.
    pub fn clear(&mut self) {
        self.hdr.clear();
        self.modules.clear();
    }

    /// Replaces the chain header string.
    pub fn header(&mut self, new_header: impl Into<String>) {
        self.hdr = new_header.into();
    }

    /// Returns the current header string (`SoutChain::getHeader`).
    pub fn get_header(&self) -> &str {
        &self.hdr
    }

    /// Appends a new module by name and returns a mutable reference to it.
    pub fn begin(&mut self, module: impl Into<String>) -> &mut SoutModule {
        self.modules.push(SoutModule::new(module));
        let idx = self.modules.len() - 1;
        &mut self.modules[idx]
    }

    /// No-op kept for compatibility with the upstream `SoutChain::end()` API.
    pub fn end(&mut self) {}

    /// Appends a pre-built [`SoutModule`] to the chain.
    pub fn module(&mut self, module: SoutModule) {
        self.modules.push(module);
    }

    /// Returns the modules currently in the chain.
    pub fn modules(&self) -> &[SoutModule] {
        &self.modules
    }

    /// Appends a string option to the last module in the chain, if any.
    pub fn option(&mut self, name: impl Into<String>, value: impl Into<String>, escaped: bool) {
        if let Some(last) = self.modules.last_mut() {
            last.option_str(name, value, escaped);
        }
    }

    /// Appends a valueless flag option to the last module in the chain, if any.
    pub fn option_flag(&mut self, name: impl Into<String>) {
        self.option(name, "", false);
    }

    /// Appends an integer option formatted in radix `base` (default `10`) to the last module.
    pub fn option_int(&mut self, name: impl Into<String>, value: i32, base: i32) {
        self.option(name, format_int_radix(value, base), false);
    }

    /// Appends a floating-point option to the last module.
    pub fn option_double(&mut self, name: impl Into<String>, value: f64) {
        self.option(name, value.to_string(), false);
    }

    /// Appends a `base:value` option formatted in radix `radix` to the last module.
    pub fn option_base_int(
        &mut self,
        name: impl Into<String>,
        base: impl Into<String>,
        value: i32,
        radix: i32,
    ) {
        let formatted = format!("{}:{}", base.into(), format_int_radix(value, radix));
        self.option(name, formatted, false);
    }

    /// Appends a nested [`SoutModule`] option to the last module in the chain, if any.
    pub fn option_nested(&mut self, name: impl Into<String>, nested: SoutModule) {
        if let Some(last) = self.modules.last_mut() {
            last.option(name, SoutOption::Nested(nested));
        }
    }
}

impl fmt::Display for SoutChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.hdr)?;
        for (idx, module) in self.modules.iter().enumerate() {
            if idx > 0 {
                f.write_str(":")?;
            }
            fmt::Display::fmt(module, f)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_escaping_and_quoting() {
        assert_eq!(SoutOption::new("", false).to_string(), "");
        assert_eq!(SoutOption::new("mp4", false).to_string(), "mp4");
        assert_eq!(
            SoutOption::new("hello world", false).to_string(),
            "'hello world'"
        );
        assert_eq!(
            SoutOption::new("a=b,c\td", false).to_string(),
            "'a=b,c\td'"
        );
        assert_eq!(
            SoutOption::new(r#"say "hi" \ 'bye'"#, false).to_string(),
            r#"'say \"hi\" \\ \'bye\''"#
        );
        assert_eq!(
            SoutOption::new(r#"already="escaped""#, true).to_string(),
            r#"already="escaped""#
        );
    }

    #[test]
    fn module_and_nested_serialization() {
        let mut nested = SoutModule::new("std");
        nested.option_str("access", "file", false);
        nested.option_str("dst", "/tmp/out file.ts", false);

        let mut transcode = SoutModule::new("transcode");
        transcode.option_flag("vcodec");
        transcode.option_str("acodec", "mp4a", false);
        transcode.option_nested("out", nested);

        assert_eq!(
            transcode.to_string(),
            "transcode{vcodec,acodec=mp4a,out=std{access=file,dst='/tmp/out file.ts'}}"
        );
    }

    #[test]
    fn chain_builder_methods_and_header() {
        let mut chain = SoutChain::new(":sout=#");
        assert_eq!(chain.get_header(), ":sout=#");

        // Options before any module are safely ignored.
        chain.option("ignored", "val", false);
        assert_eq!(chain.to_string(), ":sout=#");

        chain.begin("transcode");
        chain.option_int("vb", 800, 10);
        chain.option_double("scale", 0.5);
        chain.option_base_int("fps", "num", 25, 10);
        chain.option_int("mask", 255, 16);
        chain.end();

        let mut std_mod = SoutModule::new("std");
        std_mod.option_str("mux", "ts", false);
        chain.module(std_mod);

        assert_eq!(
            chain.to_string(),
            ":sout=#transcode{vb=800,scale=0.5,fps=num:25,mask=ff}:std{mux=ts}"
        );

        chain.header(":sout=#duplicate{}:");
        assert_eq!(chain.get_header(), ":sout=#duplicate{}:");
        chain.clear();
        assert_eq!(chain.get_header(), "");
        assert_eq!(chain.to_string(), "");
    }

    #[test]
    fn radix_formatting_edge_cases() {
        assert_eq!(format_int_radix(0, 10), "0");
        assert_eq!(format_int_radix(-42, 10), "-42");
        assert_eq!(format_int_radix(255, 16), "ff");
        assert_eq!(format_int_radix(i32::MIN, 10), "-2147483648");
        assert_eq!(format_int_radix(15, 99), "15");
    }
}
