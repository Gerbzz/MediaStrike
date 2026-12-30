//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/qtl.c`
//! (QuickTime Media Link Importer).
//!
//! Upstream provenance:
//! - File: `modules/demux/playlist/qtl.c` (~264 LOC)
//! - Copyright (C) 2006 VLC authors and VideoLAN
//! - Author: Antoine Cellerier <dionoea -@t- videolan -Dot- org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use crate::prelude::*;

/// Maximum XML element depth searched for the `<embed>` root node
/// (`ROOT_NODE_MAX_DEPTH` in `qtl.c`).
pub const ROOT_NODE_MAX_DEPTH: usize = 2;

/// String names corresponding to [`QtlFullscreen`] variants
/// (`ppsz_fullscreen` in `qtl.c`).
pub const PPSZ_FULLSCREEN: [&str; 5] = ["normal", "double", "half", "current", "full"];

/// String names corresponding to [`QtlLoop`] variants
/// (`ppsz_loop` in `qtl.c`).
pub const PPSZ_LOOP: [&str; 3] = ["true", "false", "palindrome"];

/// Info category name passed to `input_item_AddInfo` in `qtl.c`.
pub const QTL_INFO_CATEGORY: &str = "QuickTime Media Link";

/// QuickTime Media Link `fullscreen` attribute values (`qtl_fullscreen_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum QtlFullscreen {
    #[default]
    Normal = 0,
    Double = 1,
    Half = 2,
    Current = 3,
    Full = 4,
}

impl QtlFullscreen {
    /// Parses a QTL `fullscreen` attribute string.
    pub fn from_attr(value: &str) -> Self {
        match value {
            "double" => Self::Double,
            "half" => Self::Half,
            "current" => Self::Current,
            "full" => Self::Full,
            _ => Self::Normal,
        }
    }

    /// Returns the canonical QTL attribute string from [`PPSZ_FULLSCREEN`].
    pub const fn as_str(self) -> &'static str {
        PPSZ_FULLSCREEN[self as usize]
    }
}

/// QuickTime Media Link `loop` attribute values (`qtl_loop_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum QtlLoop {
    True = 0,
    #[default]
    False = 1,
    Palindrome = 2,
}

impl QtlLoop {
    /// Parses a QTL `loop` attribute string.
    pub fn from_attr(value: &str) -> Self {
        match value {
            "true" => Self::True,
            "palindrome" => Self::Palindrome,
            _ => Self::False,
        }
    }

    /// Returns the canonical QTL attribute string from [`PPSZ_LOOP`].
    pub const fn as_str(self) -> &'static str {
        PPSZ_LOOP[self as usize]
    }
}

/// Parsed attributes from a QuickTime Media Link `<embed>` element.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtlAttributes {
    pub autoplay: bool,
    pub controller: bool,
    pub fullscreen: QtlFullscreen,
    pub href: Option<String>,
    pub kioskmode: bool,
    pub loop_mode: QtlLoop,
    pub movieid: i32,
    pub moviename: Option<String>,
    pub playeveryframe: bool,
    pub qtnext: Option<String>,
    pub quitwhendone: bool,
    pub src: Option<String>,
    pub mimetype: Option<String>,
    pub volume: i32,
}

impl Default for QtlAttributes {
    fn default() -> Self {
        Self {
            autoplay: false,
            controller: true,
            fullscreen: QtlFullscreen::Normal,
            href: None,
            kioskmode: false,
            loop_mode: QtlLoop::False,
            movieid: -1,
            moviename: None,
            playeveryframe: false,
            qtnext: None,
            quitwhendone: false,
            src: None,
            mimetype: None,
            volume: 100,
        }
    }
}

/// Key-value metadata entry mirroring `input_item_AddInfo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtlInfoEntry {
    pub category: String,
    pub key: String,
    pub value: String,
}

/// Playlist item produced by [`read_dir`] / [`import_qtl`] (mirrors `input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtlInputItem {
    pub uri: String,
    pub name: Option<String>,
    pub info: Vec<QtlInfoEntry>,
    pub meta: VlcMeta,
}

impl QtlInputItem {
    fn new(uri: String, name: Option<String>) -> Self {
        Self {
            uri,
            name,
            info: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    fn add_info(&mut self, key: &str, value: &str) {
        self.info.push(QtlInfoEntry {
            category: QTL_INFO_CATEGORY.to_string(),
            key: key.to_string(),
            value: value.to_string(),
        });
        self.meta.set(key, value);
    }
}

/// Checks whether `path_or_uri` ends with `.qtl` (case-insensitive), ignoring
/// any trailing URL query or fragment (`stream_HasExtension(p_demux, ".qtl")`).
pub fn has_qtl_extension(path_or_uri: &str) -> bool {
    let base = path_or_uri.split(['?', '#']).next().unwrap_or(path_or_uri);
    base.get(base.len().saturating_sub(4)..)
        .is_some_and(|ext| ext.eq_ignore_ascii_case(".qtl"))
}

/// Decodes standard XML named entities and numeric character references
/// (`vlc_xml_decode` in `qtl.c`).
pub fn vlc_xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];

        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            if let Some(decoded) = decode_xml_entity(entity) {
                out.push(decoded);
                rest = &after_amp[semi_idx + 1..];
                continue;
            }
        }

        out.push('&');
        rest = after_amp;
    }

    out.push_str(rest);
    out
}

fn decode_xml_entity(entity: &str) -> Option<char> {
    match entity {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            let hex = &entity[2..];
            if hex.is_empty() {
                return None;
            }
            let code = u32::from_str_radix(hex, 16).ok()?;
            if code == 0 {
                return None;
            }
            char::from_u32(code)
        }
        _ if entity.starts_with('#') => {
            let dec = &entity[1..];
            if dec.is_empty() {
                return None;
            }
            let code = dec.parse::<u32>().ok()?;
            if code == 0 {
                return None;
            }
            char::from_u32(code)
        }
        _ => None,
    }
}

/// Minimal C `atoi` parser used for `movieid` and `volume`.
fn c_atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let (neg, digits) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };

    let mut acc: i64 = 0;
    let mut saw_digit = false;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        saw_digit = true;
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
        if acc > i32::MAX as i64 + 1 {
            break;
        }
    }

    if !saw_digit {
        return 0;
    }

    if neg {
        acc.saturating_neg().clamp(i32::MIN as i64, i32::MAX as i64) as i32
    } else {
        acc.min(i32::MAX as i64) as i32
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
enum XmlNode {
    StartElem {
        name: String,
        attrs: Vec<(String, String)>,
    },
    EndElem,
    Text,
    Eof,
}

struct XmlScanner<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> XmlScanner<'a> {
    fn new(src: &'a str) -> Self {
        let pos = if src.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        Self { src, pos }
    }

    fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn next_node(&mut self) -> VlcResult<XmlNode> {
        loop {
            let rem = self.remaining();
            if rem.is_empty() {
                return Ok(XmlNode::Eof);
            }

            if !rem.starts_with('<') {
                let next_lt = rem.find('<').unwrap_or(rem.len());
                let text = &rem[..next_lt];
                self.pos += next_lt;
                // VLC's xml_ReaderNextNode skips insignificant whitespace between elements.
                if text.trim().is_empty() {
                    continue;
                }
                return Ok(XmlNode::Text);
            }

            if rem.starts_with("<!--") {
                let end = rem[4..].find("-->").ok_or_else(|| {
                    VlcError::Generic("unterminated XML comment in QTL stream".to_string())
                })?;
                self.pos += 4 + end + 3;
                continue;
            }

            if rem.starts_with("<?") {
                let end = rem[2..].find("?>").ok_or_else(|| {
                    VlcError::Generic(
                        "unterminated XML processing instruction in QTL stream".to_string(),
                    )
                })?;
                self.pos += 2 + end + 2;
                continue;
            }

            if rem.starts_with("<![CDATA[") {
                let end = rem[9..].find("]]>").ok_or_else(|| {
                    VlcError::Generic("unterminated CDATA section in QTL stream".to_string())
                })?;
                self.pos += 9 + end + 3;
                return Ok(XmlNode::Text);
            }

            if rem.starts_with("<!") {
                let end = skip_doctype_or_decl(rem).ok_or_else(|| {
                    VlcError::Generic("unterminated XML declaration in QTL stream".to_string())
                })?;
                self.pos += end;
                continue;
            }

            if rem.starts_with("</") {
                let end = rem[2..].find('>').ok_or_else(|| {
                    VlcError::Generic("unterminated XML end tag in QTL stream".to_string())
                })?;
                self.pos += 2 + end + 1;
                return Ok(XmlNode::EndElem);
            }

            return self.parse_start_elem();
        }
    }

    fn parse_start_elem(&mut self) -> VlcResult<XmlNode> {
        // Consume '<'.
        self.pos += 1;
        let rem = self.remaining();
        let name_len = rem
            .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
            .ok_or_else(|| VlcError::Generic("unterminated XML start tag".to_string()))?;
        if name_len == 0 {
            return Err(VlcError::Generic("empty XML tag name".to_string()));
        }
        let name = rem[..name_len].to_string();
        self.pos += name_len;

        let mut attrs = Vec::new();
        loop {
            self.skip_ascii_ws();
            let rem = self.remaining();
            if rem.is_empty() {
                return Err(VlcError::Generic("unterminated XML start tag".to_string()));
            }
            if rem.starts_with("/>") {
                self.pos += 2;
                break;
            }
            if rem.starts_with('>') {
                self.pos += 1;
                break;
            }

            let attr_name_len = rem
                .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '>' || c == '/')
                .ok_or_else(|| VlcError::Generic("unterminated XML attribute".to_string()))?;
            if attr_name_len == 0 {
                return Err(VlcError::Generic("invalid XML attribute name".to_string()));
            }
            let attr_name = rem[..attr_name_len].to_string();
            self.pos += attr_name_len;

            self.skip_ascii_ws();
            if !self.remaining().starts_with('=') {
                return Err(VlcError::Generic(format!(
                    "expected '=' after attribute '{attr_name}'"
                )));
            }
            self.pos += 1;
            self.skip_ascii_ws();

            let quote = self
                .remaining()
                .chars()
                .next()
                .filter(|&c| c == '"' || c == '\'')
                .ok_or_else(|| {
                    VlcError::Generic(format!(
                        "expected quoted value for attribute '{attr_name}'"
                    ))
                })?;
            self.pos += 1;

            let val_rem = self.remaining();
            let end_quote = val_rem.find(quote).ok_or_else(|| {
                VlcError::Generic(format!("unterminated value for attribute '{attr_name}'"))
            })?;
            let raw_val = &val_rem[..end_quote];
            self.pos += end_quote + 1;

            attrs.push((attr_name, vlc_xml_decode(raw_val)));
        }

        Ok(XmlNode::StartElem { name, attrs })
    }

    fn skip_ascii_ws(&mut self) {
        let ws_len = self
            .remaining()
            .find(|c: char| !c.is_ascii_whitespace())
            .unwrap_or(self.remaining().len());
        self.pos += ws_len;
    }
}

fn skip_doctype_or_decl(rem: &str) -> Option<usize> {
    let mut bracket_depth: usize = 0;
    let mut quote: Option<char> = None;

    for (idx, ch) in rem.char_indices().skip(2) {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            '>' if bracket_depth == 0 => return Some(idx + 1),
            _ => {}
        }
    }
    None
}

/// Parses QuickTime Media Link XML into [`QtlAttributes`].
///
/// Mirrors the root-node search (`ROOT_NODE_MAX_DEPTH`) and attribute loop
/// in `ReadDir` of `modules/demux/playlist/qtl.c`.
pub fn parse_qtl_attributes(xml: &str) -> VlcResult<QtlAttributes> {
    let mut scanner = XmlScanner::new(xml);
    let mut found_attrs = None;

    for _depth in 0..ROOT_NODE_MAX_DEPTH {
        match scanner.next_node()? {
            XmlNode::StartElem { name, attrs } => {
                if name == "embed" {
                    found_attrs = Some(attrs);
                    break;
                }
            }
            _ => {
                return Err(VlcError::Generic("unable to locate root-node".to_string()));
            }
        }
    }

    let raw_attrs = found_attrs
        .ok_or_else(|| VlcError::Generic("unable to locate root-node".to_string()))?;

    let mut out = QtlAttributes::default();
    for (attrname, value) in raw_attrs {
        match attrname.as_str() {
            "autoplay" => out.autoplay = value == "true",
            // Note: upstream qtl.c line 145 had `!strcmp(attrname, "false")`
            // (a typo for `value`); per the QTL spec in the header, `controller`
            // accepts "true"/"false" with default `true`.
            "controller" => out.controller = value != "false",
            "fullscreen" => out.fullscreen = QtlFullscreen::from_attr(&value),
            "href" => out.href = Some(value),
            "kioskmode" => out.kioskmode = value == "true",
            "loop" => out.loop_mode = QtlLoop::from_attr(&value),
            "movieid" => out.movieid = c_atoi(&value),
            "moviename" => out.moviename = Some(value),
            "playeveryframe" => out.playeveryframe = value == "true",
            "qtnext" => out.qtnext = Some(value),
            "quitwhendone" => out.quitwhendone = value == "true",
            "src" => out.src = Some(value),
            "mimetype" => out.mimetype = Some(value),
            "volume" => out.volume = c_atoi(&value),
            _ => {}
        }
    }

    Ok(out)
}

/// Reads playlist subitems from a QuickTime Media Link XML document.
///
/// Mirrors `ReadDir(stream_t *, input_item_node_t *)` in `qtl.c`:
/// - Returns `Err` if `<embed>` is not found within [`ROOT_NODE_MAX_DEPTH`] start elements.
/// - Returns `Ok(vec![])` when mandatory `src` is missing (matching `i_ret = 0`).
/// - Otherwise appends the primary `src` item (with `href` and `Mime` info) and,
///   if `qtnext` is present, decodes it with [`vlc_xml_decode`] and appends it too.
pub fn read_dir(xml: &str) -> VlcResult<Vec<QtlInputItem>> {
    let attrs = parse_qtl_attributes(xml)?;
    let mut items = Vec::new();

    let Some(src) = attrs.src else {
        return Ok(items);
    };

    let mut primary = QtlInputItem::new(src, attrs.moviename);
    if let Some(href) = attrs.href.as_deref() {
        primary.add_info("href", href);
    }
    if let Some(mimetype) = attrs.mimetype.as_deref() {
        primary.add_info("Mime", mimetype);
    }
    items.push(primary);

    if let Some(qtnext) = attrs.qtnext {
        let decoded = vlc_xml_decode(&qtnext);
        items.push(QtlInputItem::new(decoded, None));
    }

    Ok(items)
}

/// Main QTL playlist importer entry point (`Import_QTL` + `ReadDir` in `qtl.c`).
pub fn import_qtl(path_or_uri: &str, xml: &str) -> VlcResult<Vec<QtlInputItem>> {
    if !has_qtl_extension(path_or_uri) {
        return Err(VlcError::Generic(format!(
            "stream does not have .qtl extension: {path_or_uri}"
        )));
    }
    read_dir(xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_check_matches_qtl_case_insensitively() {
        assert!(has_qtl_extension("movie.qtl"));
        assert!(has_qtl_extension("https://example.com/Path/Demo.QTL?token=1#frag"));
        assert!(!has_qtl_extension("movie.m3u8"));
        assert!(!has_qtl_extension("qtl"));
    }

    #[test]
    fn xml_decode_handles_named_and_numeric_entities() {
        let raw = "http://example.com/next.mov?a=1&amp;b=&lt;2&gt;&amp;q=&#39;x&#x21;";
        assert_eq!(
            vlc_xml_decode(raw),
            "http://example.com/next.mov?a=1&b=<2>&q='x!"
        );
        assert_eq!(vlc_xml_decode("plain&unknown;text"), "plain&unknown;text");
    }

    #[test]
    fn parses_full_qtl_with_wrapper_pi_and_qtnext() {
        let xml = r#"<?xml version="1.0"?>
<?quicktime type="application/x-quicktime-media-link"?>
<!-- sample qtl -->
<qtl>
  <embed
    src="rtsp://stream.example.org/trailer.mov"
    moviename="Trailer &amp; Preview"
    href="https://example.org/info"
    mimetype="video/quicktime"
    qtnext="rtsp://stream.example.org/main.mov?a=1&amp;amp;b=2"
    autoplay="true"
    controller="false"
    fullscreen="double"
    kioskmode="true"
    loop="palindrome"
    movieid="42"
    playeveryframe="true"
    quitwhendone="true"
    volume="75"
  />
</qtl>"#;

        let attrs = parse_qtl_attributes(xml).expect("QTL attributes should parse");
        assert!(attrs.autoplay);
        assert!(!attrs.controller);
        assert_eq!(attrs.fullscreen, QtlFullscreen::Double);
        assert_eq!(attrs.fullscreen.as_str(), "double");
        assert_eq!(attrs.loop_mode, QtlLoop::Palindrome);
        assert_eq!(attrs.loop_mode.as_str(), "palindrome");
        assert_eq!(attrs.movieid, 42);
        assert_eq!(attrs.volume, 75);
        assert!(attrs.kioskmode);
        assert!(attrs.playeveryframe);
        assert!(attrs.quitwhendone);

        let items = import_qtl("https://example.org/trailer.qtl", xml).expect("import succeeds");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].uri, "rtsp://stream.example.org/trailer.mov");
        assert_eq!(items[0].name.as_deref(), Some("Trailer & Preview"));
        assert_eq!(items[0].meta.get("href"), Some("https://example.org/info"));
        assert_eq!(items[0].meta.get("Mime"), Some("video/quicktime"));
        assert_eq!(
            items[1].uri,
            "rtsp://stream.example.org/main.mov?a=1&b=2"
        );
        assert_eq!(items[1].name, None);
    }

    #[test]
    fn missing_src_returns_empty_vec_and_deep_root_fails() {
        let no_src = r#"<embed autoplay="true" volume="50" />"#;
        let items = read_dir(no_src).expect("missing src still returns Ok(empty) like qtl.c");
        assert!(items.is_empty());

        let too_deep = r#"<a><b><embed src="x.mov" /></b></a>"#;
        assert!(read_dir(too_deep).is_err());
    }
}
