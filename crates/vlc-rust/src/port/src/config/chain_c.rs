//! Configuration module chain parsing and escaping.
//!
//! Ported from `videolan/vlc` upstream `src/config/chain.c`.
//!
//! Copyright (C) 2002-2007 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! or GNU General Public License (GPL-2.0-or-later), preserving upstream
//! VideoLAN provenance.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Linked-list node representing a parsed configuration option (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChain {
    /// Option name (`psz_name`).
    pub name: Option<String>,
    /// Option value (`psz_value`), if supplied.
    pub value: Option<String>,
    /// Next option in the chain (`p_next`).
    pub next: Option<Box<ConfigChain>>,
}

impl ConfigChain {
    /// Creates a single configuration chain node with no successor.
    pub fn new(name: Option<String>, value: Option<String>) -> Self {
        Self {
            name,
            value,
            next: None,
        }
    }

    /// Returns an iterator over all nodes in the chain.
    pub fn iter(&self) -> ConfigChainIter<'_> {
        ConfigChainIter { cur: Some(self) }
    }

    /// Returns the number of nodes in the chain.
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// Always returns `false` since a `ConfigChain` instance is at least one node.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Finds the first node matching `name`.
    pub fn find(&self, name: &str) -> Option<&ConfigChain> {
        self.iter().find(|n| n.name.as_deref() == Some(name))
    }

    /// Deep-clones this chain iteratively (mirrors `config_ChainDuplicate`).
    pub fn duplicate(&self) -> Box<ConfigChain> {
        config_chain_duplicate(Some(self)).expect("non-empty chain duplicates to Some")
    }
}

impl Drop for ConfigChain {
    fn drop(&mut self) {
        // Drop iteratively to avoid stack overflow on long chains.
        let mut cur = self.next.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

/// Iterator over borrowed [`ConfigChain`] nodes.
pub struct ConfigChainIter<'a> {
    cur: Option<&'a ConfigChain>,
}

impl<'a> Iterator for ConfigChainIter<'a> {
    type Item = &'a ConfigChain;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.cur?;
        self.cur = node.next.as_deref();
        Some(node)
    }
}

/// Config item class corresponding to `CONFIG_ITEM_*` (`CONFIG_CLASS(...)`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum ConfigItemType {
    Bool,
    Integer,
    Float,
    String,
    Other(i32),
}

/// Optional numeric bounds for integer/float configuration items.
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigBounds {
    None,
    Integer { min: i64, max: i64 },
    Float { min: f32, max: f32 },
}

/// Metadata describing a registered VLC parameter (`struct vlc_param` / `module_config_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcParam {
    pub item_type: ConfigItemType,
    pub obsolete: bool,
    pub bounds: ConfigBounds,
}

impl VlcParam {
    pub fn new(item_type: ConfigItemType) -> Self {
        Self {
            item_type,
            obsolete: false,
            bounds: ConfigBounds::None,
        }
    }

    pub fn with_obsolete(mut self, obsolete: bool) -> Self {
        self.obsolete = obsolete;
        self
    }

    pub fn with_bounds(mut self, bounds: ConfigBounds) -> Self {
        self.bounds = bounds;
        self
    }
}

/// Log severity emitted by `config_chain_parse`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum ChainLogLevel {
    Debug,
    Warn,
    Error,
}

/// Host context abstraction used by [`config_chain_parse`] (`vlc_object_t` + config registry).
pub trait ChainConfigContext {
    fn find_param(&self, name: &str) -> Option<&VlcParam>;
    fn var_create(&mut self, name: &str, item_type: ConfigItemType, inherit: bool) -> VlcResult<()>;
    fn var_set_minmax(&mut self, name: &str, min: VlcValue, max: VlcValue);
    fn var_get(&self, name: &str) -> Option<VlcValue>;
    fn var_set(&mut self, name: &str, val: VlcValue);
    fn log(&mut self, _level: ChainLogLevel, _message: &str) {}
}

/// In-memory [`ChainConfigContext`] implementation for standalone parsing and tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryChainContext {
    pub params: HashMap<String, VlcParam>,
    pub vars: HashMap<String, VlcValue>,
    pub bounds: HashMap<String, (VlcValue, VlcValue)>,
    pub logs: Vec<(ChainLogLevel, String)>,
}

impl MemoryChainContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_param(&mut self, name: impl Into<String>, param: VlcParam) {
        self.params.insert(name.into(), param);
    }
}

impl ChainConfigContext for MemoryChainContext {
    fn find_param(&self, name: &str) -> Option<&VlcParam> {
        self.params.get(name)
    }

    fn var_create(
        &mut self,
        name: &str,
        item_type: ConfigItemType,
        _inherit: bool,
    ) -> VlcResult<()> {
        self.vars.entry(name.to_string()).or_insert(match item_type {
            ConfigItemType::Bool => VlcValue::Bool(false),
            ConfigItemType::Integer => VlcValue::Int(0),
            ConfigItemType::Float => VlcValue::Float(0.0),
            ConfigItemType::String => VlcValue::String(String::new()),
            ConfigItemType::Other(_) => VlcValue::Void,
        });
        Ok(())
    }

    fn var_set_minmax(&mut self, name: &str, min: VlcValue, max: VlcValue) {
        self.bounds.insert(name.to_string(), (min, max));
    }

    fn var_get(&self, name: &str) -> Option<VlcValue> {
        self.vars.get(name).cloned()
    }

    fn var_set(&mut self, name: &str, val: VlcValue) {
        self.vars.insert(name.to_string(), val);
    }

    fn log(&mut self, level: ChainLogLevel, message: &str) {
        self.logs.push((level, message.to_string()));
    }
}

#[inline]
fn is_escape_needed_byte(b: u8) -> bool {
    b == b'\'' || b == b'"' || b == b'\\'
}

#[inline]
fn is_escape_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 2 && bytes[0] == b'\\' && is_escape_needed_byte(bytes[1])
}

#[inline]
fn is_space_byte(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

#[inline]
fn skip_space(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && is_space_byte(bytes[idx]) {
        idx += 1;
    }
    idx
}

#[inline]
fn skip_trailing_space(bytes: &[u8], start: usize, mut end: usize) -> usize {
    while end > start && is_space_byte(bytes[end - 1]) {
        end -= 1;
    }
    end
}

#[inline]
fn strcspn(bytes: &[u8], mut idx: usize, reject: &[u8]) -> usize {
    let start = idx;
    while idx < bytes.len() && !reject.contains(&bytes[idx]) {
        idx += 1;
    }
    idx - start
}

/// Returns the byte index immediately after the end of a string element (`ChainGetEnd`).
///
/// Searches for the matching closing delimiter:
/// - `}` for `{` (handling nested `{ ... }`)
/// - `"` for `"`
/// - `'` for `'`
fn chain_get_end(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = skip_space(bytes, 0);

    let open = loop {
        if i >= bytes.len() || bytes[i] == b',' || bytes[i] == b'}' {
            return i;
        }
        if bytes[i] == b'{' || bytes[i] == b'"' || bytes[i] == b'\'' {
            break bytes[i];
        }
        i += 1;
    };

    let close = if open == b'{' { b'}' } else { open };
    i += 1;

    loop {
        if i >= bytes.len() {
            return i;
        }
        if is_escape_bytes(&bytes[i..]) {
            i += 2;
        } else if bytes[i] == close {
            return i + 1;
        } else if bytes[i] == b'{' && close == b'}' {
            i += chain_get_end(&s[i..]);
        } else {
            i += 1;
        }
    }
}

/// Extracts an option value (`=...` or `{...}`), stripping a leading `=` while preserving `{}`
/// when the raw value starts directly with `{` (`ChainGetValue`).
fn chain_get_value(s: &str) -> (Option<String>, usize) {
    let bytes = s.as_bytes();
    let b_keep_brackets = bytes.first().copied() == Some(b'{');
    let mut p = if bytes.first().copied() == Some(b'=') {
        1
    } else {
        0
    };

    let mut end = p + chain_get_end(&s[p..]);
    if end > p {
        p = skip_space(bytes, p);
    }

    let raw = if end <= p {
        None
    } else if bytes[p] == b'\''
        || bytes[p] == b'"'
        || (!b_keep_brackets && bytes[p] == b'{')
    {
        p += 1;
        if bytes[end - 1] != b'\'' && bytes[end - 1] == b'"' {
            end = skip_trailing_space(bytes, p, end);
        }
        if end - 1 <= p {
            None
        } else {
            Some(&s[p..end - 1])
        }
    } else {
        let trimmed_end = skip_trailing_space(bytes, p, end);
        if trimmed_end <= p {
            None
        } else {
            Some(&s[p..trimmed_end])
        }
    };

    let value = raw.map(config_string_unescape);
    (value, end)
}

/// Parses all `name=value[,]` elements from `opts`, returning the parsed linked list
/// and the unconsumed trailing slice (`config_ChainParseOptions`).
pub fn config_chain_parse_options(opts: &str) -> (Option<Box<ConfigChain>>, &str) {
    let bytes = opts.as_bytes();
    let mut idx = 0usize;
    let mut first = true;

    let mut head: Option<Box<ConfigChain>> = None;
    let mut nodes: Vec<ConfigChain> = Vec::new();

    loop {
        if !first && idx < bytes.len() {
            idx += 1; // skip previous delimiter
        }
        idx = skip_space(bytes, idx);
        first = false;

        let len = strcspn(bytes, idx, b"=,{} \t");
        if len > 0 {
            let name = opts[idx..idx + len].to_string();
            idx += len;

            idx = skip_space(bytes, idx);
            let value = if idx < bytes.len() && (bytes[idx] == b'=' || bytes[idx] == b'{') {
                let (val, consumed) = chain_get_value(&opts[idx..]);
                idx += consumed;
                idx = skip_space(bytes, idx);
                val
            } else {
                None
            };

            nodes.push(ConfigChain::new(Some(name), value));
        }

        if idx >= bytes.len() || bytes[idx] == b'}' {
            break;
        }
    }

    if idx < bytes.len() {
        idx += 1; // skip '}'
    }
    idx = skip_space(bytes, idx);

    for mut node in nodes.into_iter().rev() {
        node.next = head;
        head = Some(Box::new(node));
    }

    (head, &opts[idx..])
}

/// Parses a configuration chain element of the form `name{opt1=val1,opt2=val2}:next`
/// (`config_ChainCreate`).
///
/// Returns `(name, options_chain, remainder_after_colon)`.
pub fn config_chain_create(
    chain: Option<&str>,
) -> (Option<String>, Option<Box<ConfigChain>>, Option<String>) {
    let Some(chain) = chain else {
        return (None, None, None);
    };

    let bytes = chain.as_bytes();
    let mut idx = skip_space(bytes, 0);

    let len = strcspn(bytes, idx, b"{: \t");
    let name = Some(chain[idx..idx + len].to_string());
    idx += len;

    idx = skip_space(bytes, idx);
    let mut rest = &chain[idx..];
    let mut cfg = None;

    if rest.starts_with('{') {
        let (parsed, after) = config_chain_parse_options(rest);
        cfg = parsed;
        rest = after;
    }

    let next_chain = rest.strip_prefix(':').map(|s| s.to_string());
    (name, cfg, next_chain)
}

/// Destroys a configuration chain iteratively (`config_ChainDestroy`).
pub fn config_chain_destroy(mut cfg: Option<Box<ConfigChain>>) {
    while let Some(mut node) = cfg {
        cfg = node.next.take();
    }
}

/// Deep-duplicates a configuration chain (`config_ChainDuplicate`).
pub fn config_chain_duplicate(src: Option<&ConfigChain>) -> Option<Box<ConfigChain>> {
    let mut items = Vec::new();
    let mut cur = src;
    while let Some(node) = cur {
        items.push((node.name.clone(), node.value.clone()));
        cur = node.next.as_deref();
    }

    let mut head: Option<Box<ConfigChain>> = None;
    for (name, value) in items.into_iter().rev() {
        head = Some(Box::new(ConfigChain {
            name,
            value,
            next: head,
        }));
    }
    head
}

/// Unescapes `\'`, `\"`, and `\\` sequences in a configuration string (`config_StringUnescape`).
pub fn config_string_unescape(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;

    while i < bytes.len() {
        if is_escape_bytes(&bytes[i..]) {
            i += 1;
        }
        out.push(bytes[i]);
        i += 1;
    }

    // All stripped bytes are ASCII '\\' preceding an ASCII delimiter, so valid UTF-8 remains valid.
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// Escapes `'`, `"`, and `\` characters in a configuration string (`config_StringEscape`).
pub fn config_string_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\'' || ch == '"' || ch == '\\' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Parses C `strtoll(s, NULL, 0)`-compatible integer literals (decimal, `0x` hex, `0` octal).
fn parse_c_int(s: &str) -> i64 {
    let s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if s.is_empty() {
        return 0;
    }

    let (neg, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    let (radix, digits) = if let Some(r) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X"))
    {
        if r.bytes().next().is_some_and(|b| b.is_ascii_hexdigit()) {
            (16u32, r)
        } else {
            (10u32, rest)
        }
    } else if rest.starts_with('0') {
        (8u32, rest)
    } else {
        (10u32, rest)
    };

    let mut acc: u64 = 0;
    let mut any_digit = false;
    let limit: u64 = if neg {
        (i64::MAX as u64) + 1
    } else {
        i64::MAX as u64
    };

    for b in digits.bytes() {
        let Some(d) = (b as char).to_digit(radix) else {
            break;
        };
        any_digit = true;
        acc = acc
            .saturating_mul(radix as u64)
            .saturating_add(d as u64)
            .min(limit);
    }

    if !any_digit {
        return 0;
    }

    if neg {
        if acc >= limit {
            i64::MIN
        } else {
            -(acc as i64)
        }
    } else {
        acc.min(i64::MAX as u64) as i64
    }
}

/// Parses C-locale floating-point strings (`vlc_atof_c`).
fn parse_vlc_atof_c(s: &str) -> f32 {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    trimmed.parse::<f64>().map(|v| v as f32).unwrap_or(0.0)
}

/// Creates variables for all `options` (with `prefix`) and applies values from `cfg`
/// (`config_ChainParse`).
pub fn config_chain_parse(
    ctx: &mut dyn ChainConfigContext,
    prefix: Option<&str>,
    options: &[&str],
    cfg: Option<&ConfigChain>,
) -> VlcResult<()> {
    let prefix = prefix.unwrap_or("");

    // First, var_Create all variables and configure min/max bounds.
    for &raw_opt in options {
        let optname = raw_opt.strip_prefix('*').unwrap_or(raw_opt);
        let name = format!("{prefix}{optname}");

        let (item_type, bounds) = match ctx.find_param(&name) {
            Some(param) => (param.item_type, param.bounds.clone()),
            None => (ConfigItemType::Other(0), ConfigBounds::None),
        };

        ctx.var_create(&name, item_type, true)?;

        match bounds {
            ConfigBounds::Integer { min, max } => {
                ctx.var_set_minmax(&name, VlcValue::Int(min), VlcValue::Int(max));
            }
            ConfigBounds::Float { min, max } => {
                ctx.var_set_minmax(&name, VlcValue::Float(min), VlcValue::Float(max));
            }
            ConfigBounds::None => {}
        }
    }

    // Now parse options and set values.
    let mut cur = cfg;
    while let Some(node) = cur {
        cur = node.next.as_deref();

        let Some(cfg_name) = node.name.as_deref() else {
            continue;
        };
        if cfg_name.is_empty() {
            continue;
        }

        let mut matched: Option<(&str, bool, bool)> = None;
        for &opt in options {
            if opt == cfg_name {
                matched = Some((opt, true, false));
                break;
            }
            if cfg_name.strip_prefix("no-") == Some(opt)
                || cfg_name.strip_prefix("no") == Some(opt)
            {
                matched = Some((opt, false, false));
                break;
            }
            if let Some(stripped) = opt.strip_prefix('*') {
                if stripped == cfg_name {
                    matched = Some((opt, true, true));
                    break;
                }
            }
        }

        let Some((opt, b_yes, b_once)) = matched else {
            ctx.log(
                ChainLogLevel::Warn,
                &format!("option {cfg_name} is unknown"),
            );
            continue;
        };

        let opt_suffix = if b_once { &opt[1..] } else { opt };
        let full_name = format!("{prefix}{opt_suffix}");

        let Some(param) = ctx.find_param(&full_name).cloned() else {
            ctx.log(
                ChainLogLevel::Warn,
                &format!("unknown option {full_name}"),
            );
            continue;
        };

        if param.obsolete {
            ctx.log(
                ChainLogLevel::Error,
                &format!("Option {full_name} is not supported any longer."),
            );
            continue;
        }

        if param.item_type != ConfigItemType::Bool && node.value.is_none() {
            ctx.log(
                ChainLogLevel::Warn,
                &format!("missing value for option {cfg_name}"),
            );
            continue;
        }
        if param.item_type != ConfigItemType::String && b_once {
            ctx.log(
                ChainLogLevel::Warn,
                "*option_name need to be a string option",
            );
            continue;
        }

        let val = match param.item_type {
            ConfigItemType::Bool => VlcValue::Bool(b_yes),
            ConfigItemType::Integer => {
                VlcValue::Int(parse_c_int(node.value.as_deref().unwrap_or("0")))
            }
            ConfigItemType::Float => {
                VlcValue::Float(parse_vlc_atof_c(node.value.as_deref().unwrap_or("0")))
            }
            ConfigItemType::String => VlcValue::String(node.value.clone().unwrap_or_default()),
            ConfigItemType::Other(t) => {
                ctx.log(
                    ChainLogLevel::Warn,
                    &format!("unhandled config var type ({t})"),
                );
                VlcValue::Void
            }
        };

        if b_once {
            if let Some(VlcValue::String(existing)) = ctx.var_get(&full_name) {
                if !existing.is_empty() {
                    ctx.log(
                        ChainLogLevel::Debug,
                        &format!("ignoring option {full_name} (not first occurrence)"),
                    );
                    continue;
                }
            }
        }

        ctx.var_set(&full_name, val);
        ctx.log(
            ChainLogLevel::Debug,
            &format!(
                "set config option: {full_name} to {}",
                node.value.as_deref().unwrap_or("(null)")
            ),
        );
    }

    Ok(())
}

impl fmt::Display for ConfigChain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, node) in self.iter().enumerate() {
            if i > 0 {
                f.write_str(",")?;
            }
            if let Some(name) = &node.name {
                f.write_str(name)?;
            }
            if let Some(val) = &node.value {
                write!(f, "=\"{}\"", config_string_escape(val))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chain_create_nested_and_remainder() {
        let input = "std{access=http,mux=ts,dst=:8080}:duplicate{dst=display}";
        let (name, cfg, next) = config_chain_create(Some(input));
        assert_eq!(name.as_deref(), Some("std"));
        assert_eq!(next.as_deref(), Some("duplicate{dst=display}"));

        let chain = cfg.expect("options parsed");
        let pairs: Vec<_> = chain
            .iter()
            .map(|n| (n.name.as_deref(), n.value.as_deref()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                (Some("access"), Some("http")),
                (Some("mux"), Some("ts")),
                (Some("dst"), Some(":8080")),
            ]
        );
    }

    #[test]
    fn test_chain_quoting_brackets_and_escapes() {
        let input = r#"transcode{vcodec=h264,venc=x264{preset=fast,tune="zero latency"},marq='it\'s \"ok\"',flag}"#;
        let (name, cfg, next) = config_chain_create(Some(input));
        assert_eq!(name.as_deref(), Some("transcode"));
        assert_eq!(next, None);

        let chain = cfg.expect("options parsed");
        assert_eq!(chain.find("vcodec").and_then(|n| n.value.as_deref()), Some("h264"));
        assert_eq!(
            chain.find("venc").and_then(|n| n.value.as_deref()),
            Some(r#"x264{preset=fast,tune="zero latency"}"#)
        );
        assert_eq!(
            chain.find("marq").and_then(|n| n.value.as_deref()),
            Some(r#"it's "ok""#)
        );
        assert_eq!(chain.find("flag").and_then(|n| n.value.as_deref()), None);
    }

    #[test]
    fn test_escape_unescape_and_duplicate() {
        let raw = r#"hello 'world' "test" \path\to\file"#;
        let escaped = config_string_escape(raw);
        assert_eq!(escaped, r#"hello \'world\' \"test\" \\path\\to\\file"#);
        assert_eq!(config_string_unescape(&escaped), raw);

        // Non-special backslash sequences remain intact.
        assert_eq!(config_string_unescape(r"a\nb"), r"a\nb");

        let (_, cfg, _) = config_chain_create(Some("mod{a=1,b=2}"));
        let dup = config_chain_duplicate(cfg.as_deref());
        assert_eq!(cfg, dup);
        config_chain_destroy(dup);
    }

    #[test]
    fn test_chain_parse_options_and_once_semantics() {
        let mut ctx = MemoryChainContext::new();
        ctx.register_param(
            "sout-foo-flag",
            VlcParam::new(ConfigItemType::Bool),
        );
        ctx.register_param(
            "sout-foo-count",
            VlcParam::new(ConfigItemType::Integer)
                .with_bounds(ConfigBounds::Integer { min: 0, max: 100 }),
        );
        ctx.register_param(
            "sout-foo-scale",
            VlcParam::new(ConfigItemType::Float)
                .with_bounds(ConfigBounds::Float { min: 0.0, max: 10.0 }),
        );
        ctx.register_param(
            "sout-foo-dst",
            VlcParam::new(ConfigItemType::String),
        );
        ctx.register_param(
            "sout-foo-old",
            VlcParam::new(ConfigItemType::String).with_obsolete(true),
        );

        let (_, cfg, _) = config_chain_create(Some(
            "foo{no-flag,count=0x10,scale=2.5,dst=first,dst=second,old=ignored,unknown=1}",
        ));
        config_chain_parse(
            &mut ctx,
            Some("sout-foo-"),
            &["flag", "count", "scale", "*dst", "old"],
            cfg.as_deref(),
        )
        .expect("chain parse succeeds");

        assert_eq!(ctx.vars.get("sout-foo-flag"), Some(&VlcValue::Bool(false)));
        assert_eq!(ctx.vars.get("sout-foo-count"), Some(&VlcValue::Int(16)));
        assert_eq!(ctx.vars.get("sout-foo-scale"), Some(&VlcValue::Float(2.5)));
        assert_eq!(
            ctx.vars.get("sout-foo-dst"),
            Some(&VlcValue::String("first".to_string()))
        );
        assert_eq!(
            ctx.bounds.get("sout-foo-count"),
            Some(&(VlcValue::Int(0), VlcValue::Int(100)))
        );
    }
}
