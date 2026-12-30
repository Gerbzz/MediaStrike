//! Pure-Rust port of `videolan/vlc` `modules/demux/ttml.c` (TTML subtitles demuxer).
//!
//! Upstream provenance:
//! - Source file: `modules/demux/ttml.c` (with helper contracts from `modules/codec/ttml/ttml.h`)
//! - Copyright (C) 2015-2017 VLC authors and VideoLAN
//! - Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>, Sushma Reddy <sushma.reddy@research.iiit.ac.in>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::BTreeMap;

use crate::prelude::*;

/// FourCC for TTML subtitle elementary streams (`VLC_CODEC_TTML`).
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"ttml");

/// Default TTML frame rate used for frame-based time expressions (`TT_FRAME_RATE`).
pub const TT_FRAME_RATE: u32 = 30;

/// Primary TTML XML namespace (`TT_NS`).
pub const TT_NS: &str = "http://www.w3.org/ns/ttml";
/// TTML parameter namespace (`TT_NS_PARAMETER`).
pub const TT_NS_PARAMETER: &str = "http://www.w3.org/ns/ttml#parameter";
/// TTML styling namespace (`TT_NS_STYLING`).
pub const TT_NS_STYLING: &str = "http://www.w3.org/ns/ttml#styling";
/// TTML metadata namespace (`TT_NS_METADATA`).
pub const TT_NS_METADATA: &str = "http://www.w3.org/ns/ttml#metadata";
/// XML namespace (`TT_NS_XML`).
pub const TT_NS_XML: &str = "http://www.w3.org/XML/1998/namespace";

/// Maximum number of bytes peeked during TTML probing (`vlc_stream_Peek(..., 2048)`).
pub const TTML_PROBE_PEEK_BYTES: usize = 2048;

/// Minimum number of bytes required for TTML probing (`i_peek > 32`).
pub const TTML_PROBE_MIN_BYTES: usize = 33;

/// PCR advance step per non-slave demux iteration (`VLC_TICK_FROM_MS(125)`).
pub const TTML_DEMUX_STEP: VlcTick = vlc_tick_from_ms(125);

/// Margin added to final timestamp in `DEMUX_GET_POSITION` (`VLC_TICK_FROM_MS(500)`).
pub const TTML_POSITION_TAIL_MARGIN: VlcTick = vlc_tick_from_ms(500);

/// Accepted TTML namespace attribute fragments checked during `tt_OpenDemux` probing.
pub const TTML_PROBE_NAMESPACE_ATTRS: [&str; 4] = [
    "=\"http://www.w3.org/ns/ttml\"",
    "=\"http://www.w3.org/2004/11/ttaf1\"",
    "=\"http://www.w3.org/2006/04/ttaf1\"",
    "=\"http://www.w3.org/2006/10/ttaf1\"",
];

/// Detected character encoding from the initial 8-byte / 4-byte probe header (RFC 3023 Part 4).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TtmlProbeEncoding {
    Utf8,
    Utf16Bom,
    Utf16Le,
    Utf16Be,
}

/// Time container semantics (`TT_TIMINGS_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TtTimingsType {
    #[default]
    Unspec = 0,
    Parallel = 1,
    Sequential = 2,
}

/// TTML timing value (`tt_time_t`) with microsecond base and frame offset.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtTime {
    pub base: VlcTick,
    pub frames: u32,
}

impl Default for TtTime {
    fn default() -> Self {
        Self::invalid()
    }
}

impl TtTime {
    /// Initializes an invalid `TtTime` (`tt_time_Init`).
    pub const fn invalid() -> Self {
        Self {
            base: -1,
            frames: 0,
        }
    }

    /// Creates a valid `TtTime` from a `VlcTick` base (`tt_time_Create`).
    pub const fn create(base: VlcTick) -> Self {
        Self { base, frames: 0 }
    }

    /// Creates a valid `TtTime` from a `VlcTick` base and frame count.
    pub const fn with_frames(base: VlcTick, frames: u32) -> Self {
        Self { base, frames }
    }

    /// Returns `true` if this timestamp is valid (`tt_time_Valid`).
    pub const fn is_valid(&self) -> bool {
        self.base != -1
    }

    /// Converts to a `VlcTick` (`tt_time_Convert`).
    pub const fn convert(&self) -> VlcTick {
        if !self.is_valid() {
            VLC_TICK_INVALID
        } else {
            self.base
                + (self.frames as i64 * CLOCK_FREQ) / (TT_FRAME_RATE as i64)
        }
    }

    /// Adds two `TtTime` values with frame carry normalization (`tt_time_Add`).
    pub const fn add(self, rhs: Self) -> Self {
        let total_frames = self.frames + rhs.frames;
        let carry_secs = (total_frames / TT_FRAME_RATE) as i64;
        Self {
            base: self.base + rhs.base + vlc_tick_from_sec(carry_secs),
            frames: total_frames % TT_FRAME_RATE,
        }
    }

    /// Subtracts `rhs` from `self` with frame borrow normalization (`tt_time_Sub`).
    pub const fn sub(self, rhs: Self) -> Self {
        let mut base = self.base;
        let mut frames = self.frames;
        if rhs.frames > frames {
            let diff = (rhs.frames - frames + TT_FRAME_RATE - 1) / TT_FRAME_RATE;
            base -= vlc_tick_from_sec(diff as i64);
            frames += diff * TT_FRAME_RATE;
        }
        frames -= rhs.frames;
        base -= rhs.base;
        Self { base, frames }
    }
}

impl Ord for TtTime {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.convert().cmp(&other.convert())
    }
}

impl PartialOrd for TtTime {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Resolved temporal attributes for a TTML node (`tt_timings_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TtTimings {
    pub timing_type: TtTimingsType,
    pub begin: TtTime,
    pub end: TtTime,
    pub dur: TtTime,
}

impl TtTimings {
    /// Returns `true` if `time` falls inside `[begin, end)` (`tt_timings_Contains`).
    pub fn contains(&self, time: &TtTime) -> bool {
        if !time.is_valid() {
            return true;
        }
        let t = time.convert();
        if self.begin.is_valid() && t < self.begin.convert() {
            return false;
        }
        if self.end.is_valid() && t >= self.end.convert() {
            return false;
        }
        true
    }
}

/// Returns the local name portion of an XML qualified name (`tt_LocalName`).
pub fn tt_local_name(qname: &str) -> &str {
    match qname.find(':') {
        Some(idx) => &qname[idx + 1..],
        None => qname,
    }
}

/// Binary-searches `times` for `time` (`tt_timings_FindLowerIndex`).
/// Returns `(index, found)` where `index` is the insertion / lower-bound index.
pub fn tt_timings_find_lower_index(times: &[TtTime], time: TtTime) -> (usize, bool) {
    match times.binary_search(&time) {
        Ok(idx) => (idx, true),
        Err(idx) => (idx, false),
    }
}

/// XML namespace prefix <-> URI registry (`tt_namespaces_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TtNamespaces {
    /// Maps namespace prefix (empty string for default namespace) to URI.
    prefix_to_uri: BTreeMap<String, String>,
}

impl TtNamespaces {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a prefix-to-URI mapping (`tt_namespaces_Register`).
    pub fn register(&mut self, prefix: impl Into<String>, uri: impl Into<String>) {
        self.prefix_to_uri.insert(prefix.into(), uri.into());
    }

    /// Looks up the URI for a qualified name or prefix (`tt_namespaces_GetURI`).
    pub fn get_uri(&self, qname_or_prefix: &str) -> Option<&str> {
        let prefix = match qname_or_prefix.find(':') {
            Some(idx) => &qname_or_prefix[..idx],
            None => "",
        };
        self.prefix_to_uri
            .get(prefix)
            .or_else(|| self.prefix_to_uri.get(qname_or_prefix))
            .map(String::as_str)
    }

    /// Looks up the first registered prefix for a URI (`tt_namespaces_GetPrefix`).
    pub fn get_prefix(&self, uri: &str) -> Option<&str> {
        self.prefix_to_uri
            .iter()
            .find_map(|(k, v)| if v == uri { Some(k.as_str()) } else { None })
    }

    /// Clears all namespace bindings (`tt_namespaces_Clean`).
    pub fn clear(&mut self) {
        self.prefix_to_uri.clear();
    }
}

/// Element or text node in the parsed TTML DOM (`tt_node_t` / `tt_textnode_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtNode {
    Element(TtElementNode),
    Text(String),
}

/// Element node (`tt_node_t`) in the parsed TTML DOM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtElementNode {
    pub name: String,
    pub namespace: Option<String>,
    pub attributes: BTreeMap<String, String>,
    pub timings: TtTimings,
    pub children: Vec<TtNode>,
}

impl TtElementNode {
    pub fn new(name: impl Into<String>, namespace: Option<String>) -> Self {
        Self {
            name: name.into(),
            namespace,
            attributes: BTreeMap::new(),
            timings: TtTimings::default(),
            children: Vec::new(),
        }
    }

    pub fn add_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(key.into(), value.into());
    }

    pub fn get_attribute(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }
}

/// Elementary stream descriptor created by `tt_OpenDemux`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtmlEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
}

impl Default for TtmlEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Spu,
            codec: VLC_CODEC_TTML,
            id: 0,
        }
    }
}

/// Output sink receiving PCR updates and demuxed SPU frames (`es_out_t`).
pub trait TtmlDemuxOut {
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send_frame(&mut self, es_id: i32, frame: VlcFrame);
}

/// In-memory `TtmlDemuxOut` collector for standalone demuxing and testing.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct VecTtmlOut {
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(i32, VlcFrame)>,
}

impl TtmlDemuxOut for VecTtmlOut {
    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send_frame(&mut self, es_id: i32, frame: VlcFrame) {
        self.frames.push((es_id, frame));
    }
}

/// Return status of `TtmlDemux::demux` (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Queries handled by `Control` in `modules/demux/ttml.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum TtmlDemuxQuery {
    CanSeek,
    GetTime,
    SetTime(VlcTick),
    SetNextDemuxTime(VlcTick),
    GetLength,
    GetPosition,
    SetPosition(f64),
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
    GetFps,
    GetMeta,
    GetAttachments,
    GetTitleInfo,
    HasUnsupportedMeta,
    CanRecord,
}

/// Typed responses returned by `TtmlDemux::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum TtmlDemuxControlResponse {
    Ack,
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
}

/// Stream pace/pause capabilities forwarded via `demux_vaControlHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtmlStreamCapabilities {
    pub can_pause: bool,
    pub can_control_pace: bool,
}

impl Default for TtmlStreamCapabilities {
    fn default() -> Self {
        Self {
            can_pause: true,
            can_control_pace: true,
        }
    }
}

/// Probes raw header bytes (`p_peek`) and decodes the initial XML text if valid TTML.
///
/// Mirrors the RFC 3023 Part 4 encoding switch and simplified `"tt"` + namespace probing
/// implemented in `tt_OpenDemux`.
pub fn probe_ttml(peek: &[u8]) -> VlcResult<TtmlProbeEncoding> {
    if peek.len() < TTML_PROBE_MIN_BYTES {
        return Err(VlcError::Generic(
            "TTML probe input too short (must be > 32 bytes)".to_string(),
        ));
    }

    let slice = &peek[..peek.len().min(TTML_PROBE_PEEK_BYTES)];
    let qw = u64::from_be_bytes(slice[0..8].try_into().map_err(|_| {
        VlcError::Generic("TTML probe header shorter than 8 bytes".to_string())
    })?);

    let (encoding, decoded): (TtmlProbeEncoding, String) = match qw {
        // See RFC 3023 Part 4
        0xFFFE3C003F007800 | 0xFFFE3C003F007400 => {
            (TtmlProbeEncoding::Utf16Bom, decode_utf16_le(&slice[2..]))
        }
        0xFEFF003C003F0078 | 0xFEFF003C003F0074 => {
            (TtmlProbeEncoding::Utf16Bom, decode_utf16_be(&slice[2..]))
        }
        0x3C003F0078006D00 | 0x3C003F0074007400 => {
            (TtmlProbeEncoding::Utf16Le, decode_utf16_le(slice))
        }
        0x003C003F0078006D | 0x003C003F00740074 => {
            (TtmlProbeEncoding::Utf16Be, decode_utf16_be(slice))
        }
        0xEFBBBF3C3F786D6C | 0x3C3F786D6C207665 | 0xEFBBBF3C74742078 => (
            TtmlProbeEncoding::Utf8,
            String::from_utf8_lossy(slice).into_owned(),
        ),
        _ => {
            let dw = u32::from_be_bytes(slice[0..4].try_into().map_err(|_| {
                VlcError::Generic("TTML probe header shorter than 4 bytes".to_string())
            })?);
            if dw != 0x3C747420 {
                return Err(VlcError::Generic(
                    "Unrecognized TTML XML header signature".to_string(),
                ));
            }
            (
                TtmlProbeEncoding::Utf8,
                String::from_utf8_lossy(slice).into_owned(),
            )
        }
    };

    validate_probed_ttml_text(&decoded)?;
    Ok(encoding)
}

/// Validates decoded UTF-8 XML prefix text for `<tt` / `:tt` element and TTML namespace.
fn validate_probed_ttml_text(xml: &str) -> VlcResult<()> {
    let bytes = xml.as_bytes();
    let tt_pos = xml.find("tt").ok_or_else(|| {
        VlcError::Generic("TTML probe failed: missing <tt element".to_string())
    })?;

    if tt_pos == 0 || tt_pos + 2 >= bytes.len() {
        return Err(VlcError::Generic(
            "TTML probe failed: malformed tt token boundary".to_string(),
        ));
    }

    let prev = bytes[tt_pos - 1];
    let next = bytes[tt_pos + 2];
    if next.is_ascii_alphabetic() || (prev != b':' && prev != b'<') {
        return Err(VlcError::Generic(
            "TTML probe failed: invalid <tt delimiter".to_string(),
        ));
    }

    let search_slice = &xml[tt_pos..];
    let has_ns = TTML_PROBE_NAMESPACE_ATTRS
        .iter()
        .any(|ns_attr| search_slice.contains(ns_attr));
    if !has_ns {
        return Err(VlcError::Generic(
            "TTML probe failed: missing TTML namespace declaration".to_string(),
        ));
    }

    Ok(())
}

/// Decodes a full TTML byte stream into UTF-8 according to the probed encoding/BOM.
pub fn decode_ttml_bytes(data: &[u8]) -> VlcResult<String> {
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Ok(String::from_utf8_lossy(&data[3..]).into_owned());
    }
    if data.starts_with(&[0xFF, 0xFE]) {
        return Ok(decode_utf16_le(&data[2..]));
    }
    if data.starts_with(&[0xFE, 0xFF]) {
        return Ok(decode_utf16_be(&data[2..]));
    }

    if data.len() >= 8 {
        let qw = u64::from_be_bytes([
            data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
        ]);
        match qw {
            0x3C003F0078006D00 | 0x3C003F0074007400 => return Ok(decode_utf16_le(data)),
            0x003C003F0078006D | 0x003C003F00740074 => return Ok(decode_utf16_be(data)),
            _ => {}
        }
    }

    std::str::from_utf8(data)
        .map(str::to_owned)
        .map_err(|e| VlcError::Generic(format!("Invalid UTF-8 in TTML stream: {e}")))
}

fn decode_utf16_le(bytes: &[u8]) -> String {
    let units = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]));
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

fn decode_utf16_be(bytes: &[u8]) -> String {
    let units = bytes
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]));
    char::decode_utf16(units)
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// XML tokenizer event mirroring `xml_ReaderNextNodeNS`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum XmlEvent {
    StartElem {
        qname: String,
        namespace: Option<String>,
        attributes: Vec<(String, String)>,
        is_empty: bool,
    },
    EndElem {
        qname: String,
    },
    Text(String),
}

/// Minimal namespace-aware XML reader for TTML documents (`xml_reader_t` equivalent).
struct TtmlXmlReader<'a> {
    src: &'a str,
    pos: usize,
    ns_stack: Vec<BTreeMap<String, String>>,
}

impl<'a> TtmlXmlReader<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            ns_stack: vec![BTreeMap::new()],
        }
    }

    fn current_namespace_for(&self, qname: &str) -> Option<String> {
        let prefix = qname.find(':').map(|i| &qname[..i]).unwrap_or("");
        for scope in self.ns_stack.iter().rev() {
            if let Some(uri) = scope.get(prefix) {
                return Some(uri.clone());
            }
        }
        None
    }

    fn next_event(&mut self) -> VlcResult<Option<XmlEvent>> {
        loop {
            if self.pos >= self.src.len() {
                return Ok(None);
            }
            let rest = &self.src[self.pos..];
            if rest.starts_with('<') {
                if rest.starts_with("<?") {
                    let end = rest.find("?>").ok_or_else(|| {
                        VlcError::Generic("Unterminated XML processing instruction".to_string())
                    })?;
                    self.pos += end + 2;
                    continue;
                }
                if rest.starts_with("<!--") {
                    let end = rest.find("-->").ok_or_else(|| {
                        VlcError::Generic("Unterminated XML comment".to_string())
                    })?;
                    self.pos += end + 3;
                    continue;
                }
                if rest.starts_with("<![CDATA[") {
                    let end = rest.find("]]>").ok_or_else(|| {
                        VlcError::Generic("Unterminated XML CDATA section".to_string())
                    })?;
                    let text = rest[9..end].to_string();
                    self.pos += end + 3;
                    return Ok(Some(XmlEvent::Text(text)));
                }
                if rest.starts_with("<!") {
                    let end = rest.find('>').ok_or_else(|| {
                        VlcError::Generic("Unterminated XML declaration".to_string())
                    })?;
                    self.pos += end + 1;
                    continue;
                }
                if rest.starts_with("</") {
                    let end = rest.find('>').ok_or_else(|| {
                        VlcError::Generic("Unterminated XML closing tag".to_string())
                    })?;
                    let qname = rest[2..end].trim().to_string();
                    self.pos += end + 1;
                    if self.ns_stack.len() > 1 {
                        self.ns_stack.pop();
                    }
                    return Ok(Some(XmlEvent::EndElem { qname }));
                }

                // Opening or self-closing tag.
                let tag_end = find_tag_close(rest).ok_or_else(|| {
                    VlcError::Generic("Unterminated XML opening tag".to_string())
                })?;
                let inner = &rest[1..tag_end];
                let (trimmed_inner, is_empty) = match inner.strip_suffix('/') {
                    Some(s) => (s.trim(), true),
                    None => (inner.trim(), false),
                };
                self.pos += tag_end + 1;

                let (qname, attributes) = parse_tag_head(trimmed_inner)?;
                let mut scope = BTreeMap::new();
                for (k, v) in &attributes {
                    if k == "xmlns" {
                        scope.insert(String::new(), v.clone());
                    } else if let Some(prefix) = k.strip_prefix("xmlns:") {
                        scope.insert(prefix.to_string(), v.clone());
                    }
                }
                self.ns_stack.push(scope);
                let namespace = self.current_namespace_for(&qname);
                if is_empty && self.ns_stack.len() > 1 {
                    self.ns_stack.pop();
                }

                return Ok(Some(XmlEvent::StartElem {
                    qname,
                    namespace,
                    attributes,
                    is_empty,
                }));
            } else {
                let next_lt = rest.find('<').unwrap_or(rest.len());
                let raw_text = &rest[..next_lt];
                self.pos += next_lt;
                let decoded = unescape_xml(raw_text);
                if decoded.chars().all(|c| c.is_whitespace()) {
                    continue;
                }
                return Ok(Some(XmlEvent::Text(decoded)));
            }
        }
    }
}

fn find_tag_close(s: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn parse_tag_head(s: &str) -> VlcResult<(String, Vec<(String, String)>)> {
    let mut idx = 0;
    let bytes = s.as_bytes();
    while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
        idx += 1;
    }
    if idx == 0 {
        return Err(VlcError::Generic("Empty XML element name".to_string()));
    }
    let qname = s[..idx].to_string();
    let mut attrs = Vec::new();

    while idx < bytes.len() {
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() {
            break;
        }
        let key_start = idx;
        while idx < bytes.len() && bytes[idx] != b'=' && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        let key = s[key_start..idx].to_string();
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() || bytes[idx] != b'=' {
            return Err(VlcError::Generic(format!(
                "Malformed XML attribute '{key}'"
            )));
        }
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        if idx >= bytes.len() || (bytes[idx] != b'"' && bytes[idx] != b'\'') {
            return Err(VlcError::Generic(format!(
                "Missing quote for XML attribute '{key}'"
            )));
        }
        let quote = bytes[idx];
        idx += 1;
        let val_start = idx;
        while idx < bytes.len() && bytes[idx] != quote {
            idx += 1;
        }
        if idx >= bytes.len() {
            return Err(VlcError::Generic(format!(
                "Unterminated quote for XML attribute '{key}'"
            )));
        }
        let val = unescape_xml(&s[val_start..idx]);
        idx += 1;
        attrs.push((key, val));
    }

    Ok((qname, attrs))
}

fn unescape_xml(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..semi];
            match entity {
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "amp" => out.push('&'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    if let Ok(code) = u32::from_str_radix(&entity[2..], 16)
                        && let Some(ch) = char::from_u32(code)
                    {
                        out.push(ch);
                    }
                }
                _ if entity.starts_with('#') => {
                    if let Ok(code) = entity[1..].parse::<u32>()
                        && let Some(ch) = char::from_u32(code)
                    {
                        out.push(ch);
                    }
                }
                _ => {
                    out.push('&');
                    out.push_str(entity);
                    out.push(';');
                }
            }
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn escape_xml_text(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            _ => out.push(ch),
        }
    }
}

fn escape_xml_attr(s: &str, out: &mut String) {
    for ch in s.chars() {
        match ch {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

/// Parses a TTML time expression (`HH:MM:SS[.fff|:ff]` or offset `<num>(h|m|s|ms|f|t)`).
pub fn parse_ttml_time(expr: &str) -> Option<TtTime> {
    let s = expr.trim();
    if s.is_empty() {
        return None;
    }

    if let Some(val) = s.strip_suffix("ms") {
        let ms: f64 = val.trim().parse().ok()?;
        return Some(TtTime::create((ms * 1_000.0).round() as VlcTick));
    }
    if let Some(val) = s.strip_suffix('h') {
        let h: f64 = val.trim().parse().ok()?;
        return Some(TtTime::create((h * 3600.0 * CLOCK_FREQ as f64).round() as VlcTick));
    }
    if let Some(val) = s.strip_suffix('m') {
        let m: f64 = val.trim().parse().ok()?;
        return Some(TtTime::create((m * 60.0 * CLOCK_FREQ as f64).round() as VlcTick));
    }
    if let Some(val) = s.strip_suffix('s') {
        let sec: f64 = val.trim().parse().ok()?;
        return Some(TtTime::create((sec * CLOCK_FREQ as f64).round() as VlcTick));
    }
    if let Some(val) = s.strip_suffix('f') {
        let frames: u32 = val.trim().parse().ok()?;
        return Some(TtTime::with_frames(0, frames));
    }
    if let Some(val) = s.strip_suffix('t') {
        let ticks: i64 = val.trim().parse().ok()?;
        return Some(TtTime::create(ticks));
    }

    // Clock time: HH:MM:SS(.frac|:frames)?
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let hours: i64 = parts[0].parse().ok()?;
    let mins: i64 = parts[1].parse().ok()?;
    let (secs, frac_us) = if let Some((sec_str, frac_str)) = parts[2].split_once('.') {
        let sec: i64 = sec_str.parse().ok()?;
        let frac_f: f64 = format!("0.{frac_str}").parse().ok()?;
        (sec, (frac_f * CLOCK_FREQ as f64).round() as i64)
    } else {
        (parts[2].parse::<i64>().ok()?, 0)
    };
    let frames: u32 = if parts.len() == 4 {
        parts[3].parse().ok()?
    } else {
        0
    };

    let base = vlc_tick_from_sec(hours * 3600 + mins * 60 + secs) + frac_us;
    Some(TtTime::with_frames(base, frames))
}

/// Parses TTML XML text into the root `TtElementNode` (`ReadTTML` from `modules/demux/ttml.c`).
pub fn read_ttml(xml: &str, namespaces: &mut TtNamespaces) -> VlcResult<TtElementNode> {
    let mut reader = TtmlXmlReader::new(xml);
    let mut root: Option<TtElementNode> = None;

    while let Some(event) = reader.next_event()? {
        match event {
            XmlEvent::StartElem {
                qname,
                namespace,
                attributes,
                is_empty,
            } => {
                // Mirror ReadTTML root element check in modules/demux/ttml.c lines 177-180.
                if let Some(ref ns) = namespace
                    && ns != TT_NS
                {
                    return Err(VlcError::Generic(format!(
                        "Unexpected TTML root namespace '{ns}'"
                    )));
                }
                if tt_local_name(&qname) != "tt" || root.is_some() {
                    return Err(VlcError::Generic(format!(
                        "Unexpected root element '{qname}'"
                    )));
                }

                let mut node = build_element_node(&qname, namespace, &attributes, namespaces);
                if !is_empty {
                    read_node_children(&mut reader, namespaces, &mut node)?;
                }
                root = Some(node);
            }
            XmlEvent::EndElem { qname } => {
                let Some(ref r) = root else {
                    return Err(VlcError::Generic(format!(
                        "Unexpected closing element '{qname}' without root"
                    )));
                };
                if qname != r.name {
                    return Err(VlcError::Generic(format!(
                        "Mismatched root closing element '{qname}', expected '{}'",
                        r.name
                    )));
                }
            }
            XmlEvent::Text(_) => {}
        }
    }

    root.ok_or_else(|| VlcError::Generic("Empty TTML document: missing <tt> root".to_string()))
}

fn build_element_node(
    qname: &str,
    namespace: Option<String>,
    attributes: &[(String, String)],
    namespaces: &mut TtNamespaces,
) -> TtElementNode {
    let mut node = TtElementNode::new(qname, namespace);
    for (k, v) in attributes {
        if k == "xmlns" {
            namespaces.register("", v.clone());
        } else if let Some(prefix) = k.strip_prefix("xmlns:") {
            namespaces.register(prefix.to_string(), v.clone());
        }
        node.add_attribute(k.clone(), v.clone());
    }

    if let Some(tc) = node.get_attribute("timeContainer") {
        node.timings.timing_type = match tc {
            "seq" => TtTimingsType::Sequential,
            "par" => TtTimingsType::Parallel,
            _ => TtTimingsType::Unspec,
        };
    }
    if let Some(begin) = node.get_attribute("begin").and_then(parse_ttml_time) {
        node.timings.begin = begin;
    }
    if let Some(end) = node.get_attribute("end").and_then(parse_ttml_time) {
        node.timings.end = end;
    }
    if let Some(dur) = node.get_attribute("dur").and_then(parse_ttml_time) {
        node.timings.dur = dur;
    }
    node
}

fn read_node_children(
    reader: &mut TtmlXmlReader<'_>,
    namespaces: &mut TtNamespaces,
    parent: &mut TtElementNode,
) -> VlcResult<()> {
    while let Some(event) = reader.next_event()? {
        match event {
            XmlEvent::StartElem {
                qname,
                namespace,
                attributes,
                is_empty,
            } => {
                let mut child = build_element_node(&qname, namespace, &attributes, namespaces);
                if !is_empty {
                    read_node_children(reader, namespaces, &mut child)?;
                }
                parent.children.push(TtNode::Element(child));
            }
            XmlEvent::EndElem { qname } => {
                if qname != parent.name {
                    return Err(VlcError::Generic(format!(
                        "Mismatched closing tag '</{qname}>', expected '</{}>'",
                        parent.name
                    )));
                }
                return Ok(());
            }
            XmlEvent::Text(text) => {
                parent.children.push(TtNode::Text(text));
            }
        }
    }
    Err(VlcError::Generic(format!(
        "Unexpected EOF before closing '</{}>'",
        parent.name
    )))
}

/// Resolves node timings recursively and collects sorted unique change-point timestamps
/// (`tt_timings_Resolve`).
pub fn tt_timings_resolve(root: &mut TtElementNode, container_timings: &TtTimings) -> Vec<TtTime> {
    let mut points = Vec::new();
    resolve_node_timings_recursive(root, container_timings, &mut points);
    points.sort();
    points.dedup();
    points
}

fn resolve_node_timings_recursive(
    node: &mut TtElementNode,
    container_timings: &TtTimings,
    points: &mut Vec<TtTime>,
) {
    let base = if container_timings.begin.is_valid() {
        container_timings.begin
    } else {
        TtTime::create(0)
    };

    let resolved_begin = if node.timings.begin.is_valid() {
        base.add(node.timings.begin)
    } else {
        container_timings.begin
    };

    let mut resolved_end = if node.timings.end.is_valid() {
        base.add(node.timings.end)
    } else {
        container_timings.end
    };

    if !node.timings.end.is_valid() && node.timings.dur.is_valid() && resolved_begin.is_valid() {
        resolved_end = resolved_begin.add(node.timings.dur);
    }

    if container_timings.end.is_valid()
        && (!resolved_end.is_valid() || resolved_end > container_timings.end)
    {
        resolved_end = container_timings.end;
    }

    node.timings.begin = resolved_begin;
    node.timings.end = resolved_end;

    if tt_local_name(&node.name) != "tt" {
        if node.timings.begin.is_valid() {
            points.push(node.timings.begin);
        }
        if node.timings.end.is_valid() {
            points.push(node.timings.end);
        }
    }

    let child_container_type = if node.timings.timing_type == TtTimingsType::Unspec {
        TtTimingsType::Parallel
    } else {
        node.timings.timing_type
    };

    let mut seq_cursor = if resolved_begin.is_valid() {
        resolved_begin
    } else {
        TtTime::create(0)
    };

    for child in &mut node.children {
        if let TtNode::Element(elem) = child {
            let child_container = TtTimings {
                timing_type: child_container_type,
                begin: if child_container_type == TtTimingsType::Sequential {
                    seq_cursor
                } else {
                    resolved_begin
                },
                end: resolved_end,
                dur: TtTime::invalid(),
            };
            resolve_node_timings_recursive(elem, &child_container, points);
            if child_container_type == TtTimingsType::Sequential && elem.timings.end.is_valid() {
                seq_cursor = elem.timings.end;
            }
        }
    }
}

/// Serializes a TTML tree filtered at `playback_time` into XML text (`tt_node_ToText`).
pub fn tt_node_to_text(node: &TtElementNode, playback_time: &TtTime) -> String {
    let mut out = String::new();
    write_element_to_text(&mut out, node, playback_time);
    out
}

fn write_element_to_text(out: &mut String, node: &TtElementNode, playback_time: &TtTime) {
    if !node.timings.contains(playback_time) {
        return;
    }

    out.push('<');
    out.push_str(&node.name);
    for (k, v) in &node.attributes {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        escape_xml_attr(v, out);
        out.push('"');
    }

    if node.children.is_empty() {
        out.push_str("/>");
        return;
    }

    out.push('>');
    for child in &node.children {
        match child {
            TtNode::Element(elem) => write_element_to_text(out, elem, playback_time),
            TtNode::Text(text) => escape_xml_text(text, out),
        }
    }
    out.push_str("</");
    out.push_str(&node.name);
    out.push('>');
}

/// Stateful TTML subtitle demuxer (`demux_sys_t` + `demux_t` operations from `modules/demux/ttml.c`).
#[derive(Debug, Clone)]
pub struct TtmlDemux {
    pub es: TtmlEsFormat,
    pub next_demux_time: VlcTick,
    pub slave: bool,
    pub first_time: bool,
    pub root_node: TtElementNode,
    pub namespaces: TtNamespaces,
    pub temporal_extent: TtTimings,
    pub times: Vec<TtTime>,
    pub current_time_index: usize,
    pub capabilities: TtmlStreamCapabilities,
}

impl TtmlDemux {
    /// Probes and opens a TTML demuxer from raw input bytes (`tt_OpenDemux`).
    pub fn open(data: &[u8]) -> VlcResult<Self> {
        let _encoding = probe_ttml(data)?;
        let xml = decode_ttml_bytes(data)?;

        let mut namespaces = TtNamespaces::new();
        let mut root_node = read_ttml(&xml, &mut namespaces)?;

        let temporal_extent = TtTimings {
            timing_type: TtTimingsType::Parallel,
            begin: TtTime::create(0),
            end: TtTime::invalid(),
            dur: TtTime::invalid(),
        };

        let times = tt_timings_resolve(&mut root_node, &temporal_extent);

        Ok(Self {
            es: TtmlEsFormat::default(),
            next_demux_time: 0,
            slave: false,
            first_time: true,
            root_node,
            namespaces,
            temporal_extent,
            times,
            current_time_index: 0,
            capabilities: TtmlStreamCapabilities::default(),
        })
    }

    /// Runs one demux cycle (`Demux` in `modules/demux/ttml.c`).
    pub fn demux<O: TtmlDemuxOut>(&mut self, out: &mut O) -> VlcResult<DemuxStatus> {
        // Last entry in `times` must be an end time.
        while self.current_time_index + 1 < self.times.len()
            && self.times[self.current_time_index].convert() <= self.next_demux_time
        {
            let playback_time = self.times[self.current_time_index].convert();
            let playback_end_time = self.times[self.current_time_index + 1].convert() - 1;

            if !self.slave && self.first_time {
                out.set_pcr(VLC_TICK_0 + playback_time);
                self.first_time = false;
            }

            let xml_fragment = tt_node_to_text(&self.root_node, &self.times[self.current_time_index]);
            let mut frame = VlcFrame::new(xml_fragment.into_bytes());
            frame.dts = VLC_TICK_0 + playback_time;
            frame.pts = VLC_TICK_0 + playback_time;
            frame.length = playback_end_time - playback_time;
            out.send_frame(self.es.id, frame);

            self.current_time_index += 1;
        }

        if !self.slave {
            out.set_pcr(VLC_TICK_0 + self.next_demux_time);
            self.next_demux_time += TTML_DEMUX_STEP;
        }

        if self.current_time_index + 1 >= self.times.len() {
            Ok(DemuxStatus::Eof)
        } else {
            Ok(DemuxStatus::Success)
        }
    }

    /// Handles demux control queries (`Control` in `modules/demux/ttml.c`).
    pub fn control(&mut self, query: TtmlDemuxQuery) -> VlcResult<TtmlDemuxControlResponse> {
        match query {
            TtmlDemuxQuery::CanSeek => Ok(TtmlDemuxControlResponse::Bool(true)),
            TtmlDemuxQuery::GetTime => Ok(TtmlDemuxControlResponse::Tick(self.next_demux_time)),
            TtmlDemuxQuery::SetTime(tick) => {
                if !self.times.is_empty() {
                    let t = TtTime::create(tick - VLC_TICK_0);
                    let (idx, _) = tt_timings_find_lower_index(&self.times, t);
                    self.current_time_index = idx;
                    self.first_time = true;
                    return Ok(TtmlDemuxControlResponse::Ack);
                }
                Err(VlcError::Generic("No timings available for SetTime".to_string()))
            }
            TtmlDemuxQuery::SetNextDemuxTime(tick) => {
                self.next_demux_time = tick;
                self.slave = true;
                Ok(TtmlDemuxControlResponse::Ack)
            }
            TtmlDemuxQuery::GetLength => {
                if let Some(last) = self.times.last() {
                    let t = last.sub(self.temporal_extent.begin);
                    return Ok(TtmlDemuxControlResponse::Tick(t.convert()));
                }
                Err(VlcError::Generic(
                    "No timings available for GetLength".to_string(),
                ))
            }
            TtmlDemuxQuery::GetPosition => {
                let pos = if self.current_time_index >= self.times.len() {
                    1.0
                } else if let Some(last) = self.times.last() {
                    let total = last.convert();
                    self.next_demux_time as f64 / (total + TTML_POSITION_TAIL_MARGIN) as f64
                } else {
                    0.0
                };
                Ok(TtmlDemuxControlResponse::Position(pos))
            }
            TtmlDemuxQuery::SetPosition(f) => {
                if let Some(last) = self.times.last() {
                    let target = (f * last.convert() as f64) as VlcTick;
                    let t = TtTime::create(target);
                    let (idx, _) = tt_timings_find_lower_index(&self.times, t);
                    self.current_time_index = idx;
                    self.first_time = true;
                    return Ok(TtmlDemuxControlResponse::Ack);
                }
                Err(VlcError::Generic(
                    "No timings available for SetPosition".to_string(),
                ))
            }
            TtmlDemuxQuery::CanPause => Ok(TtmlDemuxControlResponse::Bool(
                self.capabilities.can_pause,
            )),
            TtmlDemuxQuery::SetPauseState(_) => Ok(TtmlDemuxControlResponse::Ack),
            TtmlDemuxQuery::CanControlPace => Ok(TtmlDemuxControlResponse::Bool(
                self.capabilities.can_control_pace,
            )),
            TtmlDemuxQuery::GetPtsDelay
            | TtmlDemuxQuery::GetFps
            | TtmlDemuxQuery::GetMeta
            | TtmlDemuxQuery::GetAttachments
            | TtmlDemuxQuery::GetTitleInfo
            | TtmlDemuxQuery::HasUnsupportedMeta
            | TtmlDemuxQuery::CanRecord => Err(VlcError::Generic(
                "Unsupported TTML demux control query".to_string(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_TTML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xml:lang="en">
  <body>
    <div>
      <p begin="00:00:00.000" end="00:00:01.000">First line</p>
      <p begin="00:00:01.500" dur="500ms">Second line</p>
    </div>
  </body>
</tt>"#;

    #[test]
    fn probe_accepts_utf8_utf16_and_rejects_invalid() {
        assert_eq!(
            probe_ttml(SAMPLE_TTML.as_bytes()),
            Ok(TtmlProbeEncoding::Utf8)
        );

        let no_decl = b"<tt xmlns=\"http://www.w3.org/ns/ttml\"><body></body></tt>";
        assert_eq!(probe_ttml(no_decl), Ok(TtmlProbeEncoding::Utf8));

        let mut utf16le_bom = vec![0xFF, 0xFE];
        for unit in SAMPLE_TTML.encode_utf16() {
            utf16le_bom.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(probe_ttml(&utf16le_bom), Ok(TtmlProbeEncoding::Utf16Bom));

        assert!(probe_ttml(b"<tt xmlns=\"http://www.w3.org\">").is_err());
        assert!(probe_ttml(b"<tt>short</tt>").is_err());
        assert!(probe_ttml(b"<?xml version=\"1.0\"?><svg xmlns=\"http://www.w3.org/2000/svg\"></svg>").is_err());
    }

    #[test]
    fn tt_time_math_and_binary_search() {
        let invalid = TtTime::invalid();
        assert!(!invalid.is_valid());
        assert_eq!(invalid.convert(), VLC_TICK_INVALID);

        let t1 = TtTime::with_frames(vlc_tick_from_sec(1), 15);
        assert_eq!(t1.convert(), vlc_tick_from_ms(1500));

        let t2 = TtTime::with_frames(vlc_tick_from_sec(0), 20);
        let sum = t1.add(t2);
        assert_eq!(sum.frames, 5);
        assert_eq!(sum.base, vlc_tick_from_sec(2));

        let diff = sum.sub(t2);
        assert_eq!(diff.convert(), t1.convert());

        let arr = [
            TtTime::create(0),
            TtTime::create(vlc_tick_from_sec(1)),
            TtTime::create(vlc_tick_from_sec(3)),
        ];
        assert_eq!(
            tt_timings_find_lower_index(&arr, TtTime::create(vlc_tick_from_sec(1))),
            (1, true)
        );
        assert_eq!(
            tt_timings_find_lower_index(&arr, TtTime::create(vlc_tick_from_sec(2))),
            (2, false)
        );
    }

    #[test]
    fn demux_and_control_lifecycle() {
        let mut demux = TtmlDemux::open(SAMPLE_TTML.as_bytes()).expect("valid TTML opens");
        assert_eq!(demux.es.category, EsCategory::Spu);
        assert_eq!(demux.es.codec, VLC_CODEC_TTML);
        assert_eq!(
            demux.control(TtmlDemuxQuery::CanSeek),
            Ok(TtmlDemuxControlResponse::Bool(true))
        );
        assert_eq!(
            demux.control(TtmlDemuxQuery::GetLength),
            Ok(TtmlDemuxControlResponse::Tick(vlc_tick_from_sec(2)))
        );

        let mut out = VecTtmlOut::default();
        assert_eq!(demux.demux(&mut out), Ok(DemuxStatus::Success));
        assert_eq!(out.frames.len(), 1);
        let first_text = std::str::from_utf8(&out.frames[0].1.data).unwrap();
        assert!(first_text.contains("First line"));
        assert!(!first_text.contains("Second line"));
        assert_eq!(out.frames[0].1.pts, VLC_TICK_0);
        assert_eq!(out.frames[0].1.length, vlc_tick_from_sec(1) - 1);

        // Seek directly to 1.5s in slave mode and demux the second subtitle.
        assert_eq!(
            demux.control(TtmlDemuxQuery::SetTime(VLC_TICK_0 + vlc_tick_from_ms(1500))),
            Ok(TtmlDemuxControlResponse::Ack)
        );
        assert_eq!(
            demux.control(TtmlDemuxQuery::SetNextDemuxTime(vlc_tick_from_ms(1500))),
            Ok(TtmlDemuxControlResponse::Ack)
        );
        assert_eq!(demux.demux(&mut out), Ok(DemuxStatus::Eof));
        assert_eq!(out.frames.len(), 2);
        let second_text = std::str::from_utf8(&out.frames[1].1.data).unwrap();
        assert!(second_text.contains("Second line"));
        assert!(!second_text.contains("First line"));
        assert_eq!(
            demux.control(TtmlDemuxQuery::GetPosition),
            Ok(TtmlDemuxControlResponse::Position(0.6))
        );
        assert_eq!(
            demux.control(TtmlDemuxQuery::SetTime(VLC_TICK_0 + vlc_tick_from_sec(3))),
            Ok(TtmlDemuxControlResponse::Ack)
        );
        assert_eq!(
            demux.control(TtmlDemuxQuery::GetPosition),
            Ok(TtmlDemuxControlResponse::Position(1.0))
        );
    }

    #[test]
    fn read_ttml_rejects_invalid_root_or_mismatch() {
        let mut ns = TtNamespaces::new();
        assert!(read_ttml("<div xmlns=\"http://www.w3.org/ns/ttml\"/>", &mut ns).is_err());
        assert!(read_ttml("<tt xmlns=\"http://example.com/other\"/>", &mut ns).is_err());
        assert!(read_ttml("<tt xmlns=\"http://www.w3.org/ns/ttml\"><body></tt>", &mut ns).is_err());
    }
}
