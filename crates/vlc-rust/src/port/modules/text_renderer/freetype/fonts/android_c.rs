//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/fonts/android.c`.
//!
//! Copyright (C) 2002 - 2015 VLC authors and VideoLAN
//! Upstream provenance: `modules/text_renderer/freetype/fonts/android.c`
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Parses Android system font configurations:
//! - Nougat+ (`file:///system/etc/fonts.xml`) with `<family>`, `<font weight="..." style="...">`,
//!   and `<alias name="..." to="..." weight="..."/>`
//! - Legacy (`file:///system/etc/system_fonts.xml`, `file:///system/etc/fallback_fonts.xml`,
//!   `file:///vendor/etc/fallback_fonts.xml`) with `<nameset>/<name>` and `<fileset>/<file>`

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Nougat and newer Android system fonts XML path.
pub const ANDROID_SYSTEM_FONTS_NOUGAT: &str = "file:///system/etc/fonts.xml";
/// Legacy Android system fonts XML path.
pub const ANDROID_SYSTEM_FONTS_LEGACY: &str = "file:///system/etc/system_fonts.xml";
/// Legacy Android fallback fonts XML path.
pub const ANDROID_FALLBACK_FONTS: &str = "file:///system/etc/fallback_fonts.xml";
/// Legacy Android vendor fallback fonts XML path.
pub const ANDROID_VENDOR_FONTS: &str = "file:///vendor/etc/fallback_fonts.xml";

/// Android system font directory (`SYSTEM_FONT_PATH` under `__ANDROID__`).
pub const SYSTEM_FONT_PATH: &str = "/system/fonts";
/// Android default regular font filename.
pub const SYSTEM_DEFAULT_FONT_FILE: &str = "Roboto-Regular.ttf";
/// Android default font family name.
pub const SYSTEM_DEFAULT_FAMILY: &str = "sans-serif";
/// Android default monospace font filename.
pub const SYSTEM_DEFAULT_MONOSPACE_FONT_FILE: &str = "DroidSansMono.ttf";
/// Android default monospace family name.
pub const SYSTEM_DEFAULT_MONOSPACE_FAMILY: &str = "Monospace";

/// Fallback map key for attachment families.
pub const FB_LIST_ATTACHMENTS: &str = "attachments";
/// Fallback map key for default fallback families.
pub const FB_LIST_DEFAULT: &str = "default";
/// Marker substring and prefix for fallback family names.
pub const FB_NAME: &str = "fallback";

/// Font style flag: bold (`VLC_FONT_FLAG_BOLD`).
pub const VLC_FONT_FLAG_BOLD: u32 = 1 << 0;
/// Font style flag: italic (`VLC_FONT_FLAG_ITALIC`).
pub const VLC_FONT_FLAG_ITALIC: u32 = 1 << 1;

/// Unicode scalar codepoint representation (`uni_char_t`).
pub type UniChar = u32;

/// Representation of a font face entry (`vlc_font_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcFont {
    pub fontfile: String,
    pub index: i32,
    pub flags: u32,
}

/// Representation of a font family (`vlc_family_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcFamily {
    pub name: String,
    pub fonts: Vec<VlcFont>,
}

impl VlcFamily {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fonts: Vec::new(),
        }
    }
}

/// Font selection state (`vlc_font_select_t`).
#[derive(Debug, Clone)]
pub struct VlcFontSelect {
    /// Master list of owned font families (`p_families`).
    pub families: Vec<VlcFamily>,
    /// Lowercase family name / alias -> index in `families` (`family_map`).
    pub family_map: HashMap<String, usize>,
    /// Fallback list name (e.g. `"default"`) -> indices in `families` (`fallback_map`).
    pub fallback_map: HashMap<String, Vec<usize>>,
    /// Counter used to synthesize unique `"fallback-XXXX"` keys (`i_fallback_counter`).
    pub fallback_counter: usize,
    /// Diagnostic warnings emitted during parsing (mirrors `msg_Warn`).
    pub warnings: Vec<String>,
    /// Optional in-memory XML sources keyed by URL (`file:///...`) or filesystem path.
    pub virtual_files: HashMap<String, String>,
    /// Whether `open_url` falls back to host filesystem reads when a URL is absent from `virtual_files`.
    pub allow_host_fs: bool,
}

impl Default for VlcFontSelect {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcFontSelect {
    /// Creates an empty font selector that reads real files from the host filesystem.
    pub fn new() -> Self {
        Self {
            families: Vec::new(),
            family_map: HashMap::new(),
            fallback_map: HashMap::new(),
            fallback_counter: 0,
            warnings: Vec::new(),
            virtual_files: HashMap::new(),
            allow_host_fs: true,
        }
    }

    /// Creates a font selector backed only by the provided virtual XML files.
    pub fn with_virtual_files(virtual_files: HashMap<String, String>) -> Self {
        Self {
            families: Vec::new(),
            family_map: HashMap::new(),
            fallback_map: HashMap::new(),
            fallback_counter: 0,
            warnings: Vec::new(),
            virtual_files,
            allow_host_fs: false,
        }
    }

    /// Registers or replaces an in-memory XML source for a URL or path.
    pub fn add_virtual_file(&mut self, url: impl Into<String>, contents: impl Into<String>) {
        self.virtual_files.insert(url.into(), contents.into());
    }

    fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }

    fn open_url(&self, url: &str) -> VlcResult<String> {
        if let Some(content) = self.virtual_files.get(url) {
            return Ok(content.clone());
        }

        let stripped = strip_file_url(url);
        if let Some(content) = self.virtual_files.get(stripped) {
            return Ok(content.clone());
        }

        if !self.allow_host_fs {
            return Err(VlcError::NotFound(url.to_string()));
        }

        fs::read_to_string(Path::new(stripped))
            .map_err(|err| VlcError::Io(format!("{url}: {err}")))
    }
}

/// XML reader node kind (`XML_READER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum XmlNodeType {
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

/// Minimal safe pull-based XML reader mirroring `xml_ReaderNextNode` / `xml_ReaderNextAttr`.
#[derive(Debug, Clone)]
pub struct XmlReader<'a> {
    src: &'a str,
    pos: usize,
    pending_end_elem: Option<String>,
    current_attrs: Vec<(String, String)>,
    attr_cursor: usize,
}

impl<'a> XmlReader<'a> {
    pub fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            pending_end_elem: None,
            current_attrs: Vec::new(),
            attr_cursor: 0,
        }
    }

    /// Advances to the next XML node and returns `(node_type, node_value)`.
    pub fn next_node(&mut self) -> VlcResult<(XmlNodeType, String)> {
        self.current_attrs.clear();
        self.attr_cursor = 0;

        if let Some(tag) = self.pending_end_elem.take() {
            return Ok((XmlNodeType::EndElem, tag));
        }

        while self.pos < self.src.len() {
            let rest = &self.src[self.pos..];
            if !rest.starts_with('<') {
                let end = rest.find('<').unwrap_or(rest.len());
                let raw = &rest[..end];
                self.pos += end;
                return Ok((XmlNodeType::Text, decode_xml_entities(raw)));
            }

            if rest.starts_with("<!--") {
                let close = rest[4..]
                    .find("-->")
                    .ok_or_else(|| VlcError::Generic("unterminated XML comment".into()))?;
                self.pos += 4 + close + 3;
                continue;
            }

            if rest.starts_with("<?") {
                let close = rest[2..]
                    .find("?>")
                    .ok_or_else(|| VlcError::Generic("unterminated XML processing instruction".into()))?;
                self.pos += 2 + close + 2;
                continue;
            }

            if rest.starts_with("<![CDATA[") {
                let close = rest[9..]
                    .find("]]>")
                    .ok_or_else(|| VlcError::Generic("unterminated XML CDATA section".into()))?;
                let text = rest[9..9 + close].to_string();
                self.pos += 9 + close + 3;
                return Ok((XmlNodeType::Text, text));
            }

            if rest.starts_with("<!") {
                let close = rest[2..]
                    .find('>')
                    .ok_or_else(|| VlcError::Generic("unterminated XML declaration".into()))?;
                self.pos += 2 + close + 1;
                continue;
            }

            if rest.starts_with("</") {
                self.pos += 2;
                self.skip_ws();
                let name = self.read_name();
                if name.is_empty() {
                    return Err(VlcError::Generic("empty XML end tag name".into()));
                }
                self.skip_ws();
                if !self.consume_char('>') {
                    return Err(VlcError::Generic(format!(
                        "malformed XML end tag </{name}>"
                    )));
                }
                return Ok((XmlNodeType::EndElem, name));
            }

            // Start element `<tag ...>` or `<tag .../>`.
            self.pos += 1;
            let name = self.read_name();
            if name.is_empty() {
                return Err(VlcError::Generic("empty XML start tag name".into()));
            }

            loop {
                self.skip_ws();
                if self.starts_with("/>") || self.starts_with(">") {
                    break;
                }
                if self.pos >= self.src.len() {
                    return Err(VlcError::Generic(format!(
                        "unterminated XML start tag <{name}>"
                    )));
                }

                let attr_name = self.read_attr_name();
                if attr_name.is_empty() {
                    return Err(VlcError::Generic(format!(
                        "invalid XML attribute in <{name}>"
                    )));
                }

                self.skip_ws();
                let attr_val = if self.consume_char('=') {
                    self.skip_ws();
                    self.read_quoted_value(&name, &attr_name)?
                } else {
                    String::new()
                };

                self.current_attrs.push((attr_name, attr_val));
            }

            if self.starts_with("/>") {
                self.pos += 2;
                self.pending_end_elem = Some(name.clone());
                return Ok((XmlNodeType::StartElem, name));
            }

            if self.consume_char('>') {
                return Ok((XmlNodeType::StartElem, name));
            }

            return Err(VlcError::Generic(format!(
                "unterminated XML start tag <{name}>"
            )));
        }

        Ok((XmlNodeType::None, String::new()))
    }

    /// Returns the next `(name, value)` attribute of the current `StartElem` node.
    pub fn next_attr(&mut self) -> Option<(&str, &str)> {
        let idx = self.attr_cursor;
        let (k, v) = self.current_attrs.get(idx)?;
        self.attr_cursor += 1;
        Some((k.as_str(), v.as_str()))
    }

    fn starts_with(&self, pat: &str) -> bool {
        self.src[self.pos..].starts_with(pat)
    }

    fn consume_char(&mut self, expected: char) -> bool {
        if let Some(ch) = self.src[self.pos..].chars().next() {
            if ch == expected {
                self.pos += ch.len_utf8();
                return true;
            }
        }
        false
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.src[self.pos..].chars().next() {
            if matches!(ch, ' ' | '\t' | '\r' | '\n') {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn read_name(&mut self) -> String {
        let start = self.pos;
        while let Some(ch) = self.src[self.pos..].chars().next() {
            if matches!(ch, ' ' | '\t' | '\r' | '\n' | '/' | '>') {
                break;
            }
            self.pos += ch.len_utf8();
        }
        self.src[start..self.pos].to_string()
    }

    fn read_attr_name(&mut self) -> String {
        let start = self.pos;
        while let Some(ch) = self.src[self.pos..].chars().next() {
            if matches!(ch, ' ' | '\t' | '\r' | '\n' | '=' | '/' | '>') {
                break;
            }
            self.pos += ch.len_utf8();
        }
        self.src[start..self.pos].to_string()
    }

    fn read_quoted_value(&mut self, tag: &str, attr: &str) -> VlcResult<String> {
        let quote = self.src[self.pos..]
            .chars()
            .next()
            .filter(|&c| c == '"' || c == '\'')
            .ok_or_else(|| {
                VlcError::Generic(format!(
                    "expected quoted value for attribute '{attr}' in <{tag}>"
                ))
            })?;
        self.pos += quote.len_utf8();
        let rest = &self.src[self.pos..];
        let end = rest.find(quote).ok_or_else(|| {
            VlcError::Generic(format!(
                "unterminated attribute '{attr}' in <{tag}>"
            ))
        })?;
        let raw = &rest[..end];
        self.pos += end + quote.len_utf8();
        Ok(decode_xml_entities(raw))
    }
}

fn strip_file_url(url: &str) -> &str {
    url.strip_prefix("file://").unwrap_or(url)
}

fn decode_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let rest = &input[i..];
        if let Some(amp) = rest.find('&') {
            out.push_str(&rest[..amp]);
            let after_amp = &rest[amp + 1..];
            if let Some(semi) = after_amp.find(';') {
                let entity = &after_amp[..semi];
                let decoded = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                    }
                    _ if entity.starts_with('#') => {
                        entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                    }
                    _ => None,
                };
                if let Some(ch) = decoded {
                    out.push(ch);
                    i += amp + 1 + semi + 1;
                    continue;
                }
            }
            out.push('&');
            i += amp + 1;
        } else {
            out.push_str(rest);
            break;
        }
    }
    out
}

/// Converts a string to ASCII lowercase (`LowercaseDup`).
pub fn lowercase_dup(src: &str) -> String {
    src.to_ascii_lowercase()
}

/// Generates a unique fallback family key `"fallback-XXXX"` (`CreateUniqueFamilyKey`).
pub fn create_unique_family_key(fs: &mut VlcFontSelect) -> String {
    let idx = fs.fallback_counter;
    fs.fallback_counter += 1;
    format!("{FB_NAME}-{idx:04}")
}

/// Appends a font to a family, keeping regular (`flags == 0`) faces first (`NewFont`).
pub fn new_font(
    fontfile: String,
    index: i32,
    flags: u32,
    parent: Option<&mut VlcFamily>,
) -> VlcFont {
    let font = VlcFont {
        fontfile,
        index,
        flags,
    };

    if let Some(family) = parent {
        if family.fonts.first().is_some_and(|first| first.flags != 0) && flags == 0 {
            family.fonts.insert(0, font.clone());
        } else {
            family.fonts.push(font.clone());
        }
    }

    font
}

/// Creates a new family and optionally inserts it into `families` and `family_map` (`NewFamily`).
pub fn new_family(
    fs: &mut VlcFontSelect,
    lc_name: Option<&str>,
    _add_to_master_list: bool,
    insert_into_family_map: bool,
    dict_key: Option<&str>,
) -> usize {
    let resolved_name = match lc_name {
        Some(name) if !name.is_empty() => name.to_string(),
        _ => create_unique_family_key(fs),
    };

    let idx = fs.families.len();
    fs.families.push(VlcFamily::new(resolved_name.clone()));

    if insert_into_family_map {
        let key = dict_key.unwrap_or(&resolved_name).to_string();
        fs.family_map.entry(key).or_insert(idx);
    }

    idx
}

/// Lowercases mixed-case family/key names before calling `new_family` (`NewFamilyFromMixedCase`).
pub fn new_family_from_mixed_case(
    fs: &mut VlcFontSelect,
    family_name: Option<&str>,
    add_to_master_list: bool,
    insert_into_family_map: bool,
    dict_key: Option<&str>,
) -> usize {
    let lc_name = family_name
        .filter(|s| !s.is_empty())
        .map(lowercase_dup);
    let lc_key = if insert_into_family_map {
        dict_key.map(lowercase_dup)
    } else {
        None
    };

    new_family(
        fs,
        lc_name.as_deref(),
        add_to_master_list,
        insert_into_family_map,
        lc_key.as_deref(),
    )
}

fn register_default_fallback(fs: &mut VlcFontSelect, family_idx: usize) {
    let list = fs
        .fallback_map
        .entry(FB_LIST_DEFAULT.to_string())
        .or_default();
    if !list.contains(&family_idx) {
        list.push(family_idx);
    }
}

fn c_atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let mut chars = s.chars().peekable();
    let mut neg = false;
    match chars.peek().copied() {
        Some('-') => {
            neg = true;
            chars.next();
        }
        Some('+') => {
            chars.next();
        }
        _ => {}
    }

    let mut acc: i64 = 0;
    let mut any = false;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            any = true;
            acc = acc.saturating_mul(10).saturating_add(i64::from(d));
        } else {
            break;
        }
    }

    if !any {
        return 0;
    }

    if neg {
        (-acc).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    } else {
        acc.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    }
}

/// Parses a `<font>` element in Nougat+ `fonts.xml` (`Android_ParseFont`).
fn android_parse_font(
    fs: &mut VlcFontSelect,
    xml: &mut XmlReader<'_>,
    family_idx: usize,
) -> VlcResult<()> {
    let mut flags = 0u32;
    let mut weight = 0i32;

    while let Some((attr, val)) = xml.next_attr() {
        if val.is_empty() {
            continue;
        }
        if attr.eq_ignore_ascii_case("weight") {
            weight = c_atoi(val);
        } else if attr.eq_ignore_ascii_case("style") && val.eq_ignore_ascii_case("italic") {
            flags |= VLC_FONT_FLAG_ITALIC;
        }
    }

    if weight == 700 {
        flags |= VLC_FONT_FLAG_BOLD;
    }

    let (node_type, text) = xml.next_node()?;
    if node_type != XmlNodeType::Text || text.is_empty() {
        fs.warn("Android_ParseFont: no file name");
        return Err(VlcError::Generic("Android_ParseFont: no file name".into()));
    }

    // We don't need all font weights. Only 400 (regular) and 700 (bold).
    if weight == 400 || weight == 700 {
        let trimmed = text.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
        let fontfile = format!("{SYSTEM_FONT_PATH}/{trimmed}");
        new_font(fontfile, 0, flags, Some(&mut fs.families[family_idx]));
    }

    Ok(())
}

/// Parses a `<family>` block in Nougat+ `fonts.xml` (`Android_Nougat_ParseFamily`).
fn android_nougat_parse_family(
    fs: &mut VlcFontSelect,
    xml: &mut XmlReader<'_>,
) -> VlcResult<()> {
    let mut raw_name: Option<String> = None;

    while let Some((attr, val)) = xml.next_attr() {
        if attr.eq_ignore_ascii_case("name") && !val.is_empty() {
            raw_name = Some(val.to_string());
            break;
        }
    }

    let lc_name = raw_name.as_deref().map(lowercase_dup);
    let existing_idx = lc_name
        .as_deref()
        .and_then(|key| fs.family_map.get(key).copied());

    let family_idx = match existing_idx {
        Some(idx) => idx,
        None => new_family_from_mixed_case(fs, lc_name.as_deref(), true, true, None),
    };

    loop {
        let (node_type, node_name) = xml.next_node()?;
        match node_type {
            XmlNodeType::None => break,
            XmlNodeType::StartElem => {
                if node_name.eq_ignore_ascii_case("font") {
                    // Matches upstream: individual malformed <font> entries warn and do not abort the family.
                    let _ = android_parse_font(fs, xml, family_idx);
                }
            }
            XmlNodeType::EndElem => {
                if node_name.eq_ignore_ascii_case("family") {
                    if fs.families[family_idx]
                        .name
                        .to_ascii_lowercase()
                        .contains(FB_NAME)
                    {
                        register_default_fallback(fs, family_idx);
                    }
                    return Ok(());
                }
            }
            XmlNodeType::Text => {}
        }
    }

    fs.warn("Android_ParseFamily: Corrupt font configuration file");
    Err(VlcError::Generic(
        "Android_ParseFamily: Corrupt font configuration file".into(),
    ))
}

/// Parses an `<alias>` element in Nougat+ `fonts.xml` (`Android_ParseAlias`).
fn android_parse_alias(fs: &mut VlcFontSelect, xml: &mut XmlReader<'_>) -> VlcResult<()> {
    let mut name: Option<String> = None;
    let mut dest: Option<String> = None;
    let mut weight = 0i32;

    while let Some((attr, val)) = xml.next_attr() {
        if val.is_empty() {
            continue;
        }
        if attr.eq_ignore_ascii_case("weight") {
            weight = c_atoi(val);
        } else if attr.eq_ignore_ascii_case("to") {
            dest = Some(lowercase_dup(val));
        } else if attr.eq_ignore_ascii_case("name") {
            name = Some(lowercase_dup(val));
        }
    }

    let (Some(alias_name), Some(dest_name)) = (name, dest) else {
        return Err(VlcError::Generic(
            "Android_ParseAlias: missing 'name' or 'to' attribute".into(),
        ));
    };

    if weight == 0 {
        if let Some(&dest_idx) = fs.family_map.get(&dest_name) {
            fs.family_map.entry(alias_name).or_insert(dest_idx);
        }
    }

    Ok(())
}

/// Parses a `<family>` block in legacy `system_fonts.xml` / `fallback_fonts.xml` (`Android_Legacy_ParseFamily`).
fn android_legacy_parse_family(
    fs: &mut VlcFontSelect,
    xml: &mut XmlReader<'_>,
) -> VlcResult<()> {
    let mut family_idx: Option<usize> = None;
    let mut counter = 0usize;

    loop {
        let (node_type, node_name) = xml.next_node()?;
        match node_type {
            XmlNodeType::None => break,
            XmlNodeType::StartElem => {
                if node_name.eq_ignore_ascii_case("name") {
                    let (inner_type, inner_text) = xml.next_node()?;
                    if inner_type != XmlNodeType::Text || inner_text.is_empty() {
                        fs.warn("Android_ParseFamily: empty name");
                        continue;
                    }

                    let lc = lowercase_dup(&inner_text);
                    let idx = match family_idx {
                        Some(existing) => existing,
                        None => {
                            let found_or_new = match fs.family_map.get(&lc).copied() {
                                Some(found) => found,
                                None => new_family(fs, Some(&lc), true, false, None),
                            };
                            family_idx = Some(found_or_new);
                            found_or_new
                        }
                    };

                    fs.family_map.entry(lc).or_insert(idx);
                } else if node_name.eq_ignore_ascii_case("file") {
                    let (inner_type, inner_text) = xml.next_node()?;
                    if inner_type != XmlNodeType::Text || inner_text.is_empty() {
                        counter += 1;
                        continue;
                    }

                    let idx = match family_idx {
                        Some(existing) => existing,
                        None => {
                            let created = new_family(fs, None, true, true, None);
                            family_idx = Some(created);
                            created
                        }
                    };

                    let flags = match counter {
                        0 => 0,
                        1 => VLC_FONT_FLAG_BOLD,
                        2 => VLC_FONT_FLAG_ITALIC,
                        3 => VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC,
                        _ => {
                            fs.warn("Android_ParseFamily: too many files");
                            return Err(VlcError::Generic(
                                "Android_ParseFamily: too many files".into(),
                            ));
                        }
                    };

                    let fontfile = format!("{SYSTEM_FONT_PATH}/{inner_text}");
                    new_font(fontfile, 0, flags, Some(&mut fs.families[idx]));
                    counter += 1;
                }
            }
            XmlNodeType::EndElem => {
                if node_name.eq_ignore_ascii_case("family") {
                    let Some(idx) = family_idx else {
                        fs.warn("Android_ParseFamily: empty family");
                        return Err(VlcError::Generic(
                            "Android_ParseFamily: empty family".into(),
                        ));
                    };

                    if fs.families[idx]
                        .name
                        .to_ascii_lowercase()
                        .contains(FB_NAME)
                    {
                        register_default_fallback(fs, idx);
                    }

                    return Ok(());
                }
            }
            XmlNodeType::Text => {}
        }
    }

    fs.warn("Android_ParseOldFamily: Corrupt font configuration file");
    Err(VlcError::Generic(
        "Android_ParseOldFamily: Corrupt font configuration file".into(),
    ))
}

/// Parses an Android font configuration XML file (`Android_ParseSystemFonts`).
pub fn android_parse_system_fonts(
    fs: &mut VlcFontSelect,
    path: &str,
    new_format: bool,
) -> VlcResult<()> {
    let xml_source = fs.open_url(path)?;
    let mut xml = XmlReader::new(&xml_source);

    loop {
        let (node_type, node_name) = xml.next_node()?;
        if node_type == XmlNodeType::None {
            break;
        }
        if node_type != XmlNodeType::StartElem {
            continue;
        }

        if node_name.eq_ignore_ascii_case("family") {
            if new_format {
                android_nougat_parse_family(fs, &mut xml)?;
            } else {
                android_legacy_parse_family(fs, &mut xml)?;
            }
        } else if node_name.eq_ignore_ascii_case("alias") && new_format {
            android_parse_alias(fs, &mut xml)?;
        }
    }

    Ok(())
}

/// Loads Android system and fallback font configurations (`Android_Prepare`).
///
/// Tries `ANDROID_SYSTEM_FONTS_NOUGAT` first; if unavailable or invalid, falls back
/// to `ANDROID_SYSTEM_FONTS_LEGACY`, `ANDROID_FALLBACK_FONTS`, and `ANDROID_VENDOR_FONTS`.
pub fn android_prepare(fs: &mut VlcFontSelect) -> VlcResult<()> {
    if android_parse_system_fonts(fs, ANDROID_SYSTEM_FONTS_NOUGAT, true).is_err() {
        for legacy_path in [
            ANDROID_SYSTEM_FONTS_LEGACY,
            ANDROID_FALLBACK_FONTS,
            ANDROID_VENDOR_FONTS,
        ] {
            if let Err(VlcError::NoMem) = android_parse_system_fonts(fs, legacy_path, false) {
                return Err(VlcError::NoMem);
            }
        }
    }

    Ok(())
}

/// Looks up a font family by lowercase name (`Android_GetFamily`).
pub fn android_get_family<'a>(
    fs: &'a VlcFontSelect,
    lc_name: &str,
) -> VlcResult<Option<&'a VlcFamily>> {
    Ok(fs.family_map.get(lc_name).map(|&idx| &fs.families[idx]))
}

/// Looks up the fallback family list for a given lowercase name (`Android_GetFallbacks`).
pub fn android_get_fallbacks<'a>(
    fs: &'a VlcFontSelect,
    lc_name: &str,
    _codepoint: UniChar,
) -> VlcResult<Option<Vec<&'a VlcFamily>>> {
    Ok(fs
        .fallback_map
        .get(lc_name)
        .map(|indices| indices.iter().map(|&idx| &fs.families[idx]).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nougat_fonts_aliases_and_fallbacks() {
        let fonts_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<familyset version="22">
    <!-- Primary sans-serif family -->
    <family name="Sans-Serif">
        <font weight="100" style="normal">Roboto-Thin.ttf</font>
        <font weight="700" style="italic">Roboto-BoldItalic.ttf</font>
        <font weight="400" style="normal">
            Roboto-Regular.ttf
        </font>
    </family>
    <family>
        <font weight="400" style="normal">NotoSansArabic-Regular.ttf</font>
    </family>
    <alias name="Arial" to="Sans-Serif" />
    <alias name="sans-serif-thin" to="sans-serif" weight="100" />
</familyset>"#;

        let mut files = HashMap::new();
        files.insert(ANDROID_SYSTEM_FONTS_NOUGAT.to_string(), fonts_xml.to_string());
        let mut fs = VlcFontSelect::with_virtual_files(files);

        android_prepare(&mut fs).expect("nougat prepare should succeed");

        let sans = android_get_family(&fs, "sans-serif")
            .unwrap()
            .expect("sans-serif should exist");
        assert_eq!(sans.name, "sans-serif");
        assert_eq!(sans.fonts.len(), 2);
        // Regular (flags == 0) is promoted ahead of bold+italic.
        assert_eq!(sans.fonts[0].fontfile, "/system/fonts/Roboto-Regular.ttf");
        assert_eq!(sans.fonts[0].flags, 0);
        assert_eq!(
            sans.fonts[1].fontfile,
            "/system/fonts/Roboto-BoldItalic.ttf"
        );
        assert_eq!(sans.fonts[1].flags, VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC);

        // Weight-0 alias resolves to the same family.
        let arial = android_get_family(&fs, "arial")
            .unwrap()
            .expect("arial alias should resolve");
        assert_eq!(arial, sans);

        // Weighted alias (weight != 0) is ignored.
        assert!(android_get_family(&fs, "sans-serif-thin").unwrap().is_none());

        // Nameless family gets "fallback-0000" and enters FB_LIST_DEFAULT.
        let fallbacks = android_get_fallbacks(&fs, FB_LIST_DEFAULT, 0x0627)
            .unwrap()
            .expect("default fallbacks should exist");
        assert_eq!(fallbacks.len(), 1);
        assert_eq!(fallbacks[0].name, "fallback-0000");
        assert_eq!(
            fallbacks[0].fonts[0].fontfile,
            "/system/fonts/NotoSansArabic-Regular.ttf"
        );
    }

    #[test]
    fn legacy_system_fallback_and_vendor_fonts() {
        let system_fonts_xml = r#"<familyset>
    <family>
        <nameset>
            <name>Roboto</name>
            <name>sans-serif</name>
        </nameset>
        <fileset>
            <file>Roboto-Regular.ttf</file>
            <file>Roboto-Bold.ttf</file>
            <file>Roboto-Italic.ttf</file>
            <file>Roboto-BoldItalic.ttf</file>
        </fileset>
    </family>
</familyset>"#;

        let fallback_fonts_xml = r#"<familyset>
    <family>
        <fileset>
            <file/>
            <file>NotoSansCJK-Bold.ttc</file>
        </fileset>
    </family>
</familyset>"#;

        let vendor_fonts_xml = r#"<familyset>
    <family>
        <nameset><name>Vendor-Fallback</name></nameset>
        <fileset><file>Vendor.ttf</file></fileset>
    </family>
</familyset>"#;

        let mut files = HashMap::new();
        files.insert(
            ANDROID_SYSTEM_FONTS_LEGACY.to_string(),
            system_fonts_xml.to_string(),
        );
        files.insert(
            ANDROID_FALLBACK_FONTS.to_string(),
            fallback_fonts_xml.to_string(),
        );
        files.insert(
            ANDROID_VENDOR_FONTS.to_string(),
            vendor_fonts_xml.to_string(),
        );
        let mut fs = VlcFontSelect::with_virtual_files(files);

        android_prepare(&mut fs).expect("legacy prepare should succeed");

        let roboto = android_get_family(&fs, "roboto").unwrap().unwrap();
        let sans = android_get_family(&fs, "sans-serif").unwrap().unwrap();
        assert_eq!(roboto, sans);
        assert_eq!(roboto.fonts.len(), 4);
        assert_eq!(roboto.fonts[0].flags, 0);
        assert_eq!(roboto.fonts[1].flags, VLC_FONT_FLAG_BOLD);
        assert_eq!(roboto.fonts[2].flags, VLC_FONT_FLAG_ITALIC);
        assert_eq!(
            roboto.fonts[3].flags,
            VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC
        );

        let fallbacks = android_get_fallbacks(&fs, FB_LIST_DEFAULT, 0)
            .unwrap()
            .expect("legacy fallbacks should exist");
        assert_eq!(fallbacks.len(), 2);
        assert_eq!(fallbacks[0].name, "fallback-0000");
        // Empty <file/> placeholder advances counter to 1 -> bold flag.
        assert_eq!(
            fallbacks[0].fonts[0].fontfile,
            "/system/fonts/NotoSansCJK-Bold.ttc"
        );
        assert_eq!(fallbacks[0].fonts[0].flags, VLC_FONT_FLAG_BOLD);
        assert_eq!(fallbacks[1].name, "vendor-fallback");
    }

    #[test]
    fn merges_existing_attachment_family_and_rejects_corrupt_inputs() {
        let mut files = HashMap::new();
        files.insert(
            "mem://attach.xml".to_string(),
            r#"<familyset><family name="CustomFont"><font weight="400">Sys.ttf</font></family></familyset>"#
                .to_string(),
        );
        files.insert(
            "mem://too_many.xml".to_string(),
            r#"<familyset><family><fileset><file>a.ttf</file><file>b.ttf</file><file>c.ttf</file><file>d.ttf</file><file>e.ttf</file></fileset></family></familyset>"#
                .to_string(),
        );
        files.insert(
            "mem://bad_alias.xml".to_string(),
            r#"<familyset><alias name="only_name"/></familyset>"#.to_string(),
        );
        files.insert(
            "mem://unclosed.xml".to_string(),
            r#"<familyset><family name="open">"#.to_string(),
        );

        let mut fs = VlcFontSelect::with_virtual_files(files);
        let attach_idx = new_family(&mut fs, Some("customfont"), true, true, None);
        new_font(
            ":/0".to_string(),
            0,
            0,
            Some(&mut fs.families[attach_idx]),
        );

        android_parse_system_fonts(&mut fs, "mem://attach.xml", true).unwrap();
        let merged = android_get_family(&fs, "customfont").unwrap().unwrap();
        assert_eq!(merged.fonts.len(), 2);
        assert_eq!(merged.fonts[0].fontfile, ":/0");
        assert_eq!(merged.fonts[1].fontfile, "/system/fonts/Sys.ttf");

        assert!(android_parse_system_fonts(&mut fs, "mem://too_many.xml", false).is_err());
        assert!(android_parse_system_fonts(&mut fs, "mem://bad_alias.xml", true).is_err());
        assert!(android_parse_system_fonts(&mut fs, "mem://unclosed.xml", true).is_err());
        assert!(fs.warnings.iter().any(|w| w.contains("too many files")));
    }

    #[test]
    fn xml_reader_handles_entities_and_self_closing_tags() {
        let mut reader = XmlReader::new(
            r#"<root attr="A &amp; &#66;"><empty/><node>x&lt;y</node></root>"#,
        );
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::StartElem, "root".to_string())
        );
        assert_eq!(reader.next_attr(), Some(("attr", "A & B")));
        assert_eq!(reader.next_attr(), None);
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::StartElem, "empty".to_string())
        );
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::EndElem, "empty".to_string())
        );
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::StartElem, "node".to_string())
        );
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::Text, "x<y".to_string())
        );
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::EndElem, "node".to_string())
        );
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::EndElem, "root".to_string())
        );
        assert_eq!(
            reader.next_node().unwrap(),
            (XmlNodeType::None, String::new())
        );
    }
}
