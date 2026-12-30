//! Pure-Rust port of `videolan/vlc` `modules/access/dcp/dcpparser.cpp` (and its
//! companion declarations from `modules/access/dcp/dcpparser.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/access/dcp/dcpparser.cpp`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! - Copyright (C) 2013 VLC authors and VideoLAN
//!
//! Parses Digital Cinema Package (DCP) XML metadata files:
//! - `ASSETMAP` / `ASSETMAP.xml` ([`AssetMap`], [`Asset`], [`Chunk`])
//! - Packing List (`PKL`) ([`Pkl`])
//! - Composition Playlist (`CPL`) ([`Cpl`], [`Reel`])
//! - Populates [`Dcp`] with video and audio [`InfoReel`] timelines.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Elementary track category inside a DCP [`Reel`] (`TrackType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TrackType {
    #[default]
    Unknown = 0,
    Picture = 1,
    Sound = 2,
    Subtitle = 3,
}

/// XML element tags recognized inside a `<Chunk>` element (`ChunkTag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ChunkTag {
    #[default]
    Unknown = 0,
    Path = 1,
    VolIndex = 2,
    Offset = 3,
    Length = 4,
}

const CHUNK_TAG_NAMES: [&str; 4] = ["Path", "VolumeIndex", "Offset", "Length"];

impl ChunkTag {
    /// Maps an XML local element name to a [`ChunkTag`].
    pub fn from_name(name: &str) -> Self {
        match CHUNK_TAG_NAMES.iter().position(|&n| n == name) {
            Some(0) => Self::Path,
            Some(1) => Self::VolIndex,
            Some(2) => Self::Offset,
            Some(3) => Self::Length,
            _ => Self::Unknown,
        }
    }
}

/// XML element tags recognized inside an `<Asset>` element (`AssetTag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AssetTag {
    #[default]
    Unknown = 0,
    Id = 1,
    AnnotationText = 2,
    PackingList = 3,
    ChunkList = 4,
    Hash = 5,
    Size = 6,
    Type = 7,
    OriginalFileName = 8,
}

const ASSET_TAG_NAMES: [&str; 8] = [
    "Id",
    "AnnotationText",
    "PackingList",
    "ChunkList",
    "Hash",
    "Size",
    "Type",
    "OriginalFileName",
];

impl AssetTag {
    /// Maps an XML local element name to an [`AssetTag`].
    pub fn from_name(name: &str) -> Self {
        match ASSET_TAG_NAMES.iter().position(|&n| n == name) {
            Some(0) => Self::Id,
            Some(1) => Self::AnnotationText,
            Some(2) => Self::PackingList,
            Some(3) => Self::ChunkList,
            Some(4) => Self::Hash,
            Some(5) => Self::Size,
            Some(6) => Self::Type,
            Some(7) => Self::OriginalFileName,
            _ => Self::Unknown,
        }
    }
}

/// XML element tags recognized inside a `<PackingList>` element (`PKLTag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PklTag {
    #[default]
    Unknown = 0,
    Id = 1,
    IssueDate = 2,
    Issuer = 3,
    Creator = 4,
    AssetList = 5,
    AnnotationText = 6,
    IconId = 7,
    GroupId = 8,
    Signer = 9,
    Signature = 10,
}

const PKL_TAG_NAMES: [&str; 10] = [
    "Id",
    "IssueDate",
    "Issuer",
    "Creator",
    "AssetList",
    "AnnotationText",
    "IconId",
    "GroupId",
    "Signer",
    "Signature",
];

impl PklTag {
    /// Maps an XML local element name to a [`PklTag`].
    pub fn from_name(name: &str) -> Self {
        match PKL_TAG_NAMES.iter().position(|&n| n == name) {
            Some(0) => Self::Id,
            Some(1) => Self::IssueDate,
            Some(2) => Self::Issuer,
            Some(3) => Self::Creator,
            Some(4) => Self::AssetList,
            Some(5) => Self::AnnotationText,
            Some(6) => Self::IconId,
            Some(7) => Self::GroupId,
            Some(8) => Self::Signer,
            Some(9) => Self::Signature,
            _ => Self::Unknown,
        }
    }
}

/// XML element tags recognized inside a `<CompositionPlaylist>` element (`CPLTag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CplTag {
    #[default]
    Unknown = 0,
    Id = 1,
    AnnotationText = 2,
    IconId = 3,
    IssueDate = 4,
    Issuer = 5,
    Creator = 6,
    ContentTitle = 7,
    ContentKind = 8,
    ContentVersion = 9,
    RatingList = 10,
    ReelList = 11,
    Signer = 12,
    Signature = 13,
}

const CPL_TAG_NAMES: [&str; 13] = [
    "Id",
    "AnnotationText",
    "IconId",
    "IssueDate",
    "Issuer",
    "Creator",
    "ContentTitleText",
    "ContentKind",
    "ContentVersion",
    "RatingList",
    "ReelList",
    "Signer",
    "Signature",
];

impl CplTag {
    /// Maps an XML local element name to a [`CplTag`].
    pub fn from_name(name: &str) -> Self {
        match CPL_TAG_NAMES.iter().position(|&n| n == name) {
            Some(0) => Self::Id,
            Some(1) => Self::AnnotationText,
            Some(2) => Self::IconId,
            Some(3) => Self::IssueDate,
            Some(4) => Self::Issuer,
            Some(5) => Self::Creator,
            Some(6) => Self::ContentTitle,
            Some(7) => Self::ContentKind,
            Some(8) => Self::ContentVersion,
            Some(9) => Self::RatingList,
            Some(10) => Self::ReelList,
            Some(11) => Self::Signer,
            Some(12) => Self::Signature,
            _ => Self::Unknown,
        }
    }
}

/// Token types emitted by [`XmlReader`] (mirroring VLC `XML_READER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XmlNodeType {
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

/// Source abstraction for loading DCP XML documents by path or URI.
pub trait XmlSource {
    /// Loads the UTF-8 contents of an XML document at `path`.
    fn load_xml(&self, path: &str) -> VlcResult<String>;
}

/// Default filesystem-backed [`XmlSource`].
#[derive(Debug, Default, Copy, Clone)]
pub struct FsXmlSource;

impl XmlSource for FsXmlSource {
    fn load_xml(&self, path: &str) -> VlcResult<String> {
        let normalized = path.strip_prefix("file://").unwrap_or(path);
        fs::read_to_string(Path::new(normalized))
            .map_err(|e| VlcError::Io(format!("failed to read XML '{path}': {e}")))
    }
}

/// In-memory [`XmlSource`] keyed by path, useful for unit tests and virtual packages.
#[derive(Debug, Default, Clone)]
pub struct MemoryXmlSource {
    files: HashMap<String, String>,
}

impl MemoryXmlSource {
    /// Creates an empty in-memory XML store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an XML document under `path`.
    pub fn insert(&mut self, path: impl Into<String>, xml: impl Into<String>) {
        self.files.insert(path.into(), xml.into());
    }
}

impl XmlSource for MemoryXmlSource {
    fn load_xml(&self, path: &str) -> VlcResult<String> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("XML document not found: {path}")))
    }
}

/// Optional resolver invoked when encrypted assets carry a `KeyId` (`KDM` hook).
pub trait KdmResolver {
    /// Resolves decryption keys for `dcp` from `kdm_path`.
    fn resolve_kdm(&self, kdm_path: &str, dcp: &mut Dcp) -> VlcResult<()>;
}

/// Pure-Rust streaming XML pull reader modeled after VLC's `xml_reader_t`.
#[derive(Debug, Clone)]
pub struct XmlReader {
    input: String,
    pos: usize,
    empty_elem: bool,
}

impl XmlReader {
    /// Creates a new pull reader over `input`, stripping a leading UTF-8 BOM if present.
    pub fn new(input: impl Into<String>) -> Self {
        let raw = input.into();
        let pos = if raw.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        Self {
            input: raw,
            pos,
            empty_elem: false,
        }
    }

    /// Returns `true` if the most recently read [`XmlNodeType::StartElem`] was self-closing (`<Tag/>`).
    pub fn is_empty_element(&self) -> bool {
        self.empty_elem
    }

    /// Reads the next XML node (`StartElem`, `EndElem`, or non-whitespace `Text`).
    /// Returns `Ok(None)` cleanly at EOF.
    pub fn next_node(&mut self) -> VlcResult<Option<(XmlNodeType, String)>> {
        let bytes = self.input.as_bytes();
        let len = bytes.len();

        while self.pos < len {
            if bytes[self.pos] != b'<' {
                let start = self.pos;
                while self.pos < len && bytes[self.pos] != b'<' {
                    self.pos += 1;
                }
                let raw = &self.input[start..self.pos];
                if raw.trim().is_empty() {
                    continue;
                }
                self.empty_elem = false;
                let unescaped = unescape_xml_entities(raw)?;
                if unescaped.trim().is_empty() {
                    continue;
                }
                return Ok(Some((XmlNodeType::Text, unescaped)));
            }

            // Starts with '<'
            let rest = &self.input[self.pos..];
            if rest.starts_with("<!--") {
                if let Some(end_rel) = rest[4..].find("-->") {
                    self.pos += 4 + end_rel + 3;
                    continue;
                }
                return Err(VlcError::InvalidArg("unterminated XML comment".into()));
            }

            if rest.starts_with("<![CDATA[") {
                if let Some(end_rel) = rest[9..].find("]]>") {
                    let cdata = &rest[9..9 + end_rel];
                    self.pos += 9 + end_rel + 3;
                    if cdata.trim().is_empty() {
                        continue;
                    }
                    self.empty_elem = false;
                    return Ok(Some((XmlNodeType::Text, cdata.to_string())));
                }
                return Err(VlcError::InvalidArg("unterminated CDATA section".into()));
            }

            if rest.starts_with("<?") {
                if let Some(end_rel) = rest[2..].find("?>") {
                    self.pos += 2 + end_rel + 2;
                    continue;
                }
                return Err(VlcError::InvalidArg(
                    "unterminated XML processing instruction".into(),
                ));
            }

            if rest.starts_with("<!") {
                let mut p = self.pos + 2;
                let mut quote: Option<u8> = None;
                let mut bracket_depth: usize = 0;
                let mut closed = false;
                while p < len {
                    let b = bytes[p];
                    if let Some(q) = quote {
                        if b == q {
                            quote = None;
                        }
                    } else if b == b'"' || b == b'\'' {
                        quote = Some(b);
                    } else if b == b'[' {
                        bracket_depth += 1;
                    } else if b == b']' && bracket_depth > 0 {
                        bracket_depth -= 1;
                    } else if b == b'>' && bracket_depth == 0 {
                        p += 1;
                        closed = true;
                        break;
                    }
                    p += 1;
                }
                if !closed {
                    return Err(VlcError::InvalidArg("unterminated XML declaration".into()));
                }
                self.pos = p;
                continue;
            }

            if rest.starts_with("</") {
                let mut p = self.pos + 2;
                let name_start = p;
                while p < len && !bytes[p].is_ascii_whitespace() && bytes[p] != b'>' {
                    p += 1;
                }
                let name = &self.input[name_start..p];
                if name.is_empty() {
                    return Err(VlcError::InvalidArg("empty XML end tag name".into()));
                }
                while p < len && bytes[p].is_ascii_whitespace() {
                    p += 1;
                }
                if p >= len || bytes[p] != b'>' {
                    return Err(VlcError::InvalidArg(format!(
                        "malformed XML end tag </{name}"
                    )));
                }
                self.pos = p + 1;
                self.empty_elem = false;
                return Ok(Some((XmlNodeType::EndElem, name.to_string())));
            }

            // Start element: <name ...> or <name .../>
            let mut p = self.pos + 1;
            let name_start = p;
            while p < len
                && !bytes[p].is_ascii_whitespace()
                && bytes[p] != b'/'
                && bytes[p] != b'>'
            {
                p += 1;
            }
            let name = &self.input[name_start..p];
            if name.is_empty() {
                return Err(VlcError::InvalidArg("empty XML start tag name".into()));
            }

            let mut quote: Option<u8> = None;
            let mut is_empty = false;
            let mut closed = false;
            while p < len {
                let b = bytes[p];
                if let Some(q) = quote {
                    if b == q {
                        quote = None;
                    }
                    p += 1;
                } else if b == b'"' || b == b'\'' {
                    quote = Some(b);
                    p += 1;
                } else if b == b'/' && p + 1 < len && bytes[p + 1] == b'>' {
                    is_empty = true;
                    p += 2;
                    closed = true;
                    break;
                } else if b == b'>' {
                    p += 1;
                    closed = true;
                    break;
                } else {
                    p += 1;
                }
            }

            if !closed {
                return Err(VlcError::InvalidArg(format!(
                    "unterminated XML start tag <{name}"
                )));
            }
            self.pos = p;
            self.empty_elem = is_empty;
            return Ok(Some((XmlNodeType::StartElem, name.to_string())));
        }

        self.empty_elem = false;
        Ok(None)
    }
}

fn unescape_xml_entities(raw: &str) -> VlcResult<String> {
    if !raw.contains('&') {
        return Ok(raw.to_string());
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';') else {
            return Err(VlcError::InvalidArg("unterminated XML entity".into()));
        };
        let entity = &after_amp[..semi_idx];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let code = u32::from_str_radix(&entity[2..], 16)
                    .map_err(|_| VlcError::InvalidArg(format!("invalid hex entity: &{entity};")))?;
                let ch = char::from_u32(code)
                    .ok_or_else(|| VlcError::InvalidArg(format!("invalid codepoint: &{entity};")))?;
                out.push(ch);
            }
            _ if entity.starts_with('#') => {
                let code = entity[1..]
                    .parse::<u32>()
                    .map_err(|_| VlcError::InvalidArg(format!("invalid dec entity: &{entity};")))?;
                let ch = char::from_u32(code)
                    .ok_or_else(|| VlcError::InvalidArg(format!("invalid codepoint: &{entity};")))?;
                out.push(ch);
            }
            _ => {
                out.push('&');
                out.push_str(entity);
                out.push(';');
            }
        }
        rest = &after_amp[semi_idx + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Parses an integer matching C `atoi` semantics (leading whitespace, optional sign, base-10 digits).
fn parse_c_int(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let (neg, digits_src) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };
    let mut acc: i64 = 0;
    let mut any = false;
    for b in digits_src.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        any = true;
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
    }
    if !any {
        return 0;
    }
    let val = if neg { -acc } else { acc };
    val.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Parses an unsigned size matching `atol` semantics into `u64`.
fn parse_c_u64(s: &str) -> u64 {
    let trimmed = s.trim_start();
    let digits_src = trimmed.strip_prefix('+').unwrap_or(trimmed);
    let mut acc: u64 = 0;
    for b in digits_src.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as u64);
    }
    acc
}

/// Common XML file helpers corresponding to `XmlFile` in `dcpparser.cpp`.
pub struct XmlFile;

impl XmlFile {
    /// Opens an XML document through `source` and constructs an [`XmlReader`].
    pub fn open_xml(source: &dyn XmlSource, path: &str) -> VlcResult<XmlReader> {
        let content = source.load_xml(path)?;
        Ok(XmlReader::new(content))
    }

    /// Reads the next XML node and strips any XML namespace prefix (`ns:Name` -> `Name`)
    /// on start and end elements.
    pub fn read_next_node(reader: &mut XmlReader) -> VlcResult<Option<(XmlNodeType, String)>> {
        let Some((node_type, raw_node)) = reader.next_node()? else {
            return Ok(None);
        };
        let node = match node_type {
            XmlNodeType::StartElem | XmlNodeType::EndElem => {
                if let Some(pos) = raw_node.find(':') {
                    raw_node[pos + 1..].to_string()
                } else {
                    raw_node
                }
            }
            XmlNodeType::Text | XmlNodeType::None => raw_node,
        };
        Ok(Some((node_type, node)))
    }

    /// Reads the text content (if any) and verifies the matching closing element for `node`.
    pub fn read_end_node(
        reader: &mut XmlReader,
        expected_node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<String> {
        if reader.is_empty_element() {
            return Ok(String::new());
        }
        if node_type != XmlNodeType::StartElem {
            return Err(VlcError::InvalidArg(format!(
                "expected StartElem for '{expected_node}'"
            )));
        }
        let mut value = String::new();
        let Some((mut next_type, mut next_name)) = Self::read_next_node(reader)? else {
            return Err(VlcError::Eof);
        };
        if next_type == XmlNodeType::Text {
            value = next_name;
            let Some((t, n)) = Self::read_next_node(reader)? else {
                return Err(VlcError::Eof);
            };
            next_type = t;
            next_name = n;
            if next_type == XmlNodeType::EndElem && next_name == expected_node {
                return Ok(value);
            }
            return Err(VlcError::InvalidArg(format!(
                "expected </{expected_node}>, got {next_type:?} '{next_name}'"
            )));
        }
        if next_type == XmlNodeType::EndElem {
            Ok(value)
        } else {
            Err(VlcError::InvalidArg(format!(
                "unexpected node inside <{expected_node}>: {next_type:?} '{next_name}'"
            )))
        }
    }

    /// Reads the first node in an XML document and returns `Ok(true)` if it is
    /// `<CompositionPlaylist>`, `Ok(false)` otherwise.
    pub fn is_cpl(source: &dyn XmlSource, path: &str) -> VlcResult<bool> {
        let mut reader = Self::open_xml(source, path)?;
        let Some((node_type, node)) = Self::read_next_node(&mut reader)? else {
            return Ok(false);
        };
        Ok(node_type == XmlNodeType::StartElem && node == "CompositionPlaylist")
    }
}

/// Ordered list of [`Chunk`] items (`ChunkList` in `dcpparser.cpp`).
pub type ChunkList = Vec<Chunk>;

/// Represents a `<Chunk>` entry inside an AssetMap `<ChunkList>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Chunk {
    pub path: String,
    pub vol_index: i32,
    pub offset: i32,
    pub length: i32,
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new()
    }
}

impl Chunk {
    /// Creates a new [`Chunk`] with VLC default `vol_index = 1`, `offset = 0`, `length = 0`.
    pub fn new() -> Self {
        Self {
            path: String::new(),
            vol_index: 1,
            offset: 0,
            length: 0,
        }
    }

    /// Returns the chunk relative file path.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Parses a `<Chunk>` element from `reader`.
    pub fn parse(
        &mut self,
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Chunk" {
            return Err(VlcError::InvalidArg("expected <Chunk> start element".into()));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    let tag = ChunkTag::from_name(&cur_node);
                    if tag == ChunkTag::Unknown {
                        return Err(VlcError::InvalidArg(format!(
                            "unknown Chunk tag: {cur_node}"
                        )));
                    }
                    let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                    match tag {
                        ChunkTag::Path => self.path = val,
                        ChunkTag::VolIndex => self.vol_index = parse_c_int(&val),
                        ChunkTag::Offset => self.offset = parse_c_int(&val),
                        ChunkTag::Length => self.length = parse_c_int(&val),
                        ChunkTag::Unknown => {}
                    }
                }
                XmlNodeType::Text => {
                    if cur_node.is_empty() {
                        return Err(VlcError::InvalidArg("empty text node in Chunk".into()));
                    }
                }
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        if self.path.is_empty() {
                            return Err(VlcError::InvalidArg("Chunk::Parse No path found".into()));
                        }
                        if self.vol_index != 1 {
                            return Err(VlcError::Unsupported(
                                "Only one VOLINDEX supported".into(),
                            ));
                        }
                        return Ok(());
                    }
                }
                XmlNodeType::None => break,
            }
        }

        Err(VlcError::Eof)
    }
}

/// Decrypted AES-128 content key extracted from a KDM (`AESKey` in `dcpparser.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AesKey {
    pub key_id: String,
    pub key: [u8; 16],
}

impl AesKey {
    /// Creates a new [`AesKey`].
    pub fn new(key_id: impl Into<String>, key: [u8; 16]) -> Self {
        Self {
            key_id: key_id.into(),
            key,
        }
    }

    /// Returns the key UUID string.
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// Returns the 16-byte AES key.
    pub fn key(&self) -> &[u8; 16] {
        &self.key
    }
}

/// Collection of [`AesKey`] entries (`AESKeyList`).
pub type AesKeyList = Vec<AesKey>;

/// Stores playback timing and decryption metadata for one reel MXF track (`info_reel`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InfoReel {
    pub filename: String,
    pub entrypoint: i32,
    pub duration: i32,
    pub correction: i32,
    pub absolute_end: u32,
    pub key: Option<AesKey>,
}

/// Represents a DCP asset across `ASSETMAP`, `PKL`, and `CPL` (`Asset`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Asset {
    pub id: String,
    pub path: String,
    pub annotation: String,
    pub is_packing_list: bool,
    pub hash: String,
    pub size: u64,
    pub asset_type: String,
    pub original_filename: String,
    pub edit_rate: String,
    pub intrinsic_duration: i32,
    pub entry_point: i32,
    pub duration: i32,
    pub key_id: String,
    pub frame_rate: String,
    pub screen_aspect_ratio: String,
    pub language: String,
    pub chunks: Vec<Chunk>,
}

/// Collection of [`Asset`] items (`AssetList`).
pub type AssetList = Vec<Asset>;

impl Asset {
    /// Creates a new empty [`Asset`].
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_id(&mut self, s: impl Into<String>) {
        self.id = s.into();
    }

    pub fn set_path(&mut self, s: impl Into<String>) {
        self.path = s.into();
    }

    /// Sets or appends `AnnotationText` joined by `"--"`, matching upstream `dcpparser`.
    pub fn set_annotation(&mut self, s: impl Into<String>) {
        let val = s.into();
        if self.annotation.is_empty() {
            self.annotation = val;
        } else {
            self.annotation.push_str("--");
            self.annotation.push_str(&val);
        }
    }

    pub fn set_key_id(&mut self, s: impl Into<String>) {
        self.key_id = s.into();
    }

    pub fn set_packing_list(&mut self, val: bool) {
        self.is_packing_list = val;
    }

    pub fn set_entry_point(&mut self, val: i32) {
        self.entry_point = val;
    }

    pub fn set_duration(&mut self, val: i32) {
        self.duration = val;
    }

    pub fn set_intrinsic_duration(&mut self, val: i32) {
        self.intrinsic_duration = val;
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn asset_type(&self) -> &str {
        &self.asset_type
    }

    pub fn original_filename(&self) -> &str {
        &self.original_filename
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn entry_point(&self) -> i32 {
        self.entry_point
    }

    pub fn duration(&self) -> i32 {
        self.duration
    }

    pub fn intrinsic_duration(&self) -> i32 {
        self.intrinsic_duration
    }

    pub fn is_packing_list(&self) -> bool {
        self.is_packing_list
    }

    /// Parses an `<Asset>` node inside an `ASSETMAP` document.
    pub fn parse(
        &mut self,
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        const ROOT_NODE: &str = "Asset";
        if node_type != XmlNodeType::StartElem || node != ROOT_NODE {
            return Err(VlcError::InvalidArg("expected <Asset> start element".into()));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    let tag = AssetTag::from_name(&cur_node);
                    match tag {
                        AssetTag::Unknown => {
                            return Err(VlcError::InvalidArg(format!(
                                "Unknown ASSET_TAG: {cur_node}"
                            )));
                        }
                        AssetTag::PackingList => {
                            if reader.is_empty_element() {
                                self.is_packing_list = true;
                            } else {
                                let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                                if val == "true" {
                                    self.is_packing_list = true;
                                }
                            }
                        }
                        AssetTag::ChunkList => {
                            self.parse_chunk_list(reader, &cur_node, cur_type)?;
                            self.path = self.chunks[0].path().to_string();
                        }
                        AssetTag::Id => {
                            self.id = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        }
                        AssetTag::AnnotationText => {
                            self.annotation = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        }
                        AssetTag::OriginalFileName
                        | AssetTag::Hash
                        | AssetTag::Type
                        | AssetTag::Size => {
                            // Asset tags not in AssetMap
                        }
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::InvalidArg(
                        "Text element found in Asset".into(),
                    ));
                }
                XmlNodeType::EndElem => {
                    if cur_node != ROOT_NODE {
                        return Err(VlcError::InvalidArg(format!(
                            "unexpected end element '{cur_node}' in Asset"
                        )));
                    }
                    if self.id.is_empty() {
                        return Err(VlcError::InvalidArg("No Id element found in Asset".into()));
                    }
                    if self.path.is_empty() {
                        return Err(VlcError::InvalidArg(
                            "No path element found in Asset".into(),
                        ));
                    }
                    return Ok(());
                }
                XmlNodeType::None => break,
            }
        }

        Err(VlcError::Eof)
    }

    /// Parses the remaining PKL metadata tags for an `<Asset>` after `<Id>` was matched.
    pub fn parse_pkl(&mut self, reader: &mut XmlReader) -> VlcResult<()> {
        const ROOT_NODE: &str = "Asset";

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    let tag = AssetTag::from_name(&cur_node);
                    match tag {
                        AssetTag::Unknown => {
                            return Err(VlcError::InvalidArg(format!(
                                "Unknown PKL ASSET_TAG: {cur_node}"
                            )));
                        }
                        AssetTag::AnnotationText => {
                            let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                            self.set_annotation(val);
                        }
                        AssetTag::Hash => {
                            self.hash = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        }
                        AssetTag::Size => {
                            let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                            self.size = parse_c_u64(&val);
                        }
                        AssetTag::Type => {
                            self.asset_type = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        }
                        AssetTag::OriginalFileName => {
                            self.original_filename =
                                XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        }
                        AssetTag::Id | AssetTag::PackingList | AssetTag::ChunkList => {
                            // Asset tags not in PKL body (Id already verified)
                        }
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::InvalidArg(
                        "unexpected text node in PKL Asset".into(),
                    ));
                }
                XmlNodeType::EndElem => {
                    if cur_node != ROOT_NODE {
                        return Err(VlcError::InvalidArg(format!(
                            "unexpected end element '{cur_node}' in PKL Asset"
                        )));
                    }
                    if self.hash.is_empty() {
                        return Err(VlcError::InvalidArg("Asset Hash tag invalid".into()));
                    }
                    if self.size == 0 {
                        return Err(VlcError::InvalidArg("Asset Size tag invalid".into()));
                    }
                    if self.asset_type.is_empty() {
                        return Err(VlcError::InvalidArg("Asset Type tag invalid".into()));
                    }
                    return Ok(());
                }
                XmlNodeType::None => break,
            }
        }

        Err(VlcError::Eof)
    }

    /// Formats diagnostic fields matching `Asset::Dump()`.
    pub fn dump(&self) -> Vec<String> {
        vec![
            format!("Id              = {}", self.id),
            format!("Path            = {}", self.path),
            format!(
                "Is PKL          = {}",
                if self.is_packing_list { "True" } else { "False" }
            ),
            format!("Hash            = {}", self.hash),
            format!("Size            = {}", self.size),
            format!("Type            = {}", self.asset_type),
            format!("OrignalFileName = {}", self.original_filename),
            format!("AnnotationText  = {}", self.annotation),
        ]
    }

    fn parse_chunk_list(
        &mut self,
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "ChunkList" {
            return Err(VlcError::InvalidArg("expected <ChunkList>".into()));
        }
        let mut chunk_vec = Vec::new();
        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    if cur_node != "Chunk" {
                        return Err(VlcError::InvalidArg(format!(
                            "expected <Chunk>, got <{cur_node}>"
                        )));
                    }
                    let mut chunk = Chunk::new();
                    chunk.parse(reader, &cur_node, cur_type)?;
                    chunk_vec.push(chunk);
                }
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        if chunk_vec.len() != 1 {
                            return Err(VlcError::Unsupported(
                                "chunklist of size greater than one not supported".into(),
                            ));
                        }
                        self.chunks = chunk_vec;
                        return Ok(());
                    }
                }
                XmlNodeType::Text | XmlNodeType::None => {}
            }
        }
        Err(VlcError::Eof)
    }

    /// Finds an [`AesKey`] in `key_list` matching `id`, returning `None` if unencrypted or missing.
    pub fn get_aes_key_by_id<'a>(key_list: &'a [AesKey], id: &str) -> Option<&'a AesKey> {
        if id.is_empty() {
            return None;
        }
        key_list.iter().find(|k| k.key_id() == id)
    }
}

/// Represents a `<Reel>` inside a Composition Playlist (`Reel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Reel {
    pub id: String,
    pub annotation: String,
    pub picture_track: Option<usize>,
    pub sound_track: Option<usize>,
    pub subtitle_track: Option<usize>,
}

impl Reel {
    /// Creates an empty [`Reel`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the [`Asset`] corresponding to `track` from `assets`.
    pub fn get_track<'a>(&self, track: TrackType, assets: &'a [Asset]) -> Option<&'a Asset> {
        self.get_track_index(track).and_then(|idx| assets.get(idx))
    }

    /// Returns the index in `AssetList` corresponding to `track`.
    pub fn get_track_index(&self, track: TrackType) -> Option<usize> {
        match track {
            TrackType::Picture => self.picture_track,
            TrackType::Sound => self.sound_track,
            TrackType::Subtitle => self.subtitle_track,
            TrackType::Unknown => None,
        }
    }

    /// Parses a `<Reel>` node and updates referenced assets in `assets`.
    pub fn parse(
        &mut self,
        reader: &mut XmlReader,
        assets: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Reel" {
            return Err(VlcError::InvalidArg("expected <Reel>".into()));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    if cur_node == "Id" {
                        self.id = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                    } else if cur_node == "AnnotationText" {
                        self.annotation = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                    } else if cur_node == "AssetList" {
                        self.parse_asset_list(reader, assets, &cur_node, cur_type)?;
                    } else {
                        return Err(VlcError::InvalidArg(format!(
                            "Reel::Parse, unknown tag: {cur_node}"
                        )));
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::InvalidArg("Reel parsing error".into()));
                }
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        return Ok(());
                    }
                }
                XmlNodeType::None => break,
            }
        }

        Err(VlcError::Eof)
    }

    fn parse_asset_list(
        &mut self,
        reader: &mut XmlReader,
        assets: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "AssetList" {
            return Err(VlcError::InvalidArg("expected <AssetList> in Reel".into()));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    if cur_node == "MainPicture" {
                        self.parse_asset(reader, assets, &cur_node, cur_type, TrackType::Picture)?;
                    } else if cur_node == "MainSound" {
                        self.parse_asset(reader, assets, &cur_node, cur_type, TrackType::Sound)?;
                    } else if cur_node == "MainSubtitle" {
                        self.parse_asset(reader, assets, &cur_node, cur_type, TrackType::Subtitle)?;
                    } else {
                        return Err(VlcError::InvalidArg(format!(
                            "Reel::ParseAssetList, unknown tag: {cur_node}"
                        )));
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::InvalidArg("AssetList parsing error".into()));
                }
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        return Ok(());
                    }
                }
                XmlNodeType::None => break,
            }
        }

        Err(VlcError::Eof)
    }

    fn parse_asset(
        &mut self,
        reader: &mut XmlReader,
        assets: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
        track: TrackType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem {
            return Err(VlcError::InvalidArg("expected track asset start element".into()));
        }

        let Some((id_type, id_node)) = XmlFile::read_next_node(reader)? else {
            return Err(VlcError::Eof);
        };
        if id_type != XmlNodeType::StartElem || id_node != "Id" {
            return Err(VlcError::InvalidArg(
                "1st node of Reel asset shall be <Id>".into(),
            ));
        }

        let id_val = XmlFile::read_end_node(reader, &id_node, id_type)?;
        let asset_idx = AssetMap::get_asset_index_by_id(assets, &id_val).ok_or_else(|| {
            VlcError::NotFound(format!("Reel asset Id '{id_val}' not found in AssetMap"))
        })?;

        let mut stop_parse = false;
        while !stop_parse {
            let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? else {
                return Err(VlcError::Eof);
            };
            match cur_type {
                XmlNodeType::StartElem => {
                    if cur_node == "EditRate" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].edit_rate = val;
                    } else if cur_node == "AnnotationText" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].set_annotation(val);
                    } else if cur_node == "IntrinsicDuration" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].set_intrinsic_duration(parse_c_int(&val));
                    } else if cur_node == "EntryPoint" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].set_entry_point(parse_c_int(&val));
                    } else if cur_node == "Duration" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].set_duration(parse_c_int(&val));
                    } else if cur_node == "KeyId" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].set_key_id(val);
                    } else if cur_node == "Hash" {
                        let _ = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                    } else if cur_node == "FrameRate" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].frame_rate = val;
                    } else if cur_node == "ScreenAspectRatio" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].screen_aspect_ratio = val;
                    } else if cur_node == "Language" {
                        let val = XmlFile::read_end_node(reader, &cur_node, cur_type)?;
                        assets[asset_idx].language = val;
                    } else {
                        return Err(VlcError::InvalidArg(format!(
                            "Reel::ParseAsset unknown tag: {cur_node}"
                        )));
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::InvalidArg(
                        "unexpected text node in Reel::ParseAsset".into(),
                    ));
                }
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        stop_parse = true;
                    }
                }
                XmlNodeType::None => return Err(VlcError::Eof),
            }
        }

        match track {
            TrackType::Picture => self.picture_track = Some(asset_idx),
            TrackType::Sound => self.sound_track = Some(asset_idx),
            TrackType::Subtitle => self.subtitle_track = Some(asset_idx),
            TrackType::Unknown => {}
        }
        Ok(())
    }
}

/// Composition Playlist (`CPL`) parser.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Cpl {
    pub path: String,
    pub id: String,
    pub annotation: String,
    pub icon_id: String,
    pub issue_date: String,
    pub issuer: String,
    pub creator: String,
    pub content_title: String,
    pub content_kind: String,
    pub reels: Vec<Reel>,
}

impl Cpl {
    /// Creates a new [`Cpl`] bound to `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            ..Self::default()
        }
    }

    /// Returns `true` if the XML document at `self.path` starts with `<CompositionPlaylist>`.
    pub fn is_cpl(&self, source: &dyn XmlSource) -> VlcResult<bool> {
        XmlFile::is_cpl(source, &self.path)
    }

    /// Returns the reel at `pos`, if present.
    pub fn get_reel(&self, pos: usize) -> Option<&Reel> {
        self.reels.get(pos)
    }

    /// Returns the parsed reel slice.
    pub fn reel_list(&self) -> &[Reel] {
        &self.reels
    }

    /// Converts parsed CPL header fields into a [`VlcMeta`] map.
    pub fn to_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if !self.content_title.is_empty() {
            meta.set("title", self.content_title.clone());
        }
        if !self.content_kind.is_empty() {
            meta.set("genre", self.content_kind.clone());
        }
        if !self.issuer.is_empty() {
            meta.set("publisher", self.issuer.clone());
        }
        if !self.creator.is_empty() {
            meta.set("encoded_by", self.creator.clone());
        }
        if !self.issue_date.is_empty() {
            meta.set("date", self.issue_date.clone());
        }
        if !self.annotation.is_empty() {
            meta.set("description", self.annotation.clone());
        }
        meta
    }

    /// Parses the `<CompositionPlaylist>` document from `source`, updating referenced `assets`.
    pub fn parse(&mut self, source: &dyn XmlSource, assets: &mut [Asset]) -> VlcResult<()> {
        const ROOT_NODE: &str = "CompositionPlaylist";
        let mut reader = XmlFile::open_xml(source, &self.path)?;

        let Some((first_type, first_node)) = XmlFile::read_next_node(&mut reader)? else {
            return Err(VlcError::InvalidArg("Not a valid XML Composition Playlist".into()));
        };
        if first_type != XmlNodeType::StartElem || first_node != ROOT_NODE {
            return Err(VlcError::InvalidArg(
                "Not a valid XML Composition Playlist".into(),
            ));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(&mut reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    let tag = CplTag::from_name(&cur_node);
                    match tag {
                        CplTag::Unknown => {
                            return Err(VlcError::InvalidArg(format!(
                                "Unknown CPL tag: {cur_node}"
                            )));
                        }
                        CplTag::ReelList => {
                            self.parse_reel_list(&mut reader, assets, &cur_node, cur_type)?;
                        }
                        CplTag::ContentVersion
                        | CplTag::Signer
                        | CplTag::Signature
                        | CplTag::RatingList => {
                            Self::dummy_parse(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::Id => {
                            self.id = XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::AnnotationText => {
                            self.annotation =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::IconId => {
                            self.icon_id =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::IssueDate => {
                            self.issue_date =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::Issuer => {
                            self.issuer =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::Creator => {
                            self.creator =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::ContentTitle => {
                            self.content_title =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        CplTag::ContentKind => {
                            self.content_kind =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::InvalidArg(
                        "unexpected text node in CPL".into(),
                    ));
                }
                XmlNodeType::EndElem => {
                    if cur_node != ROOT_NODE {
                        return Err(VlcError::InvalidArg(format!(
                            "unexpected end element '{cur_node}' in CPL"
                        )));
                    }
                }
                XmlNodeType::None => break,
            }
        }

        Ok(())
    }

    fn parse_reel_list(
        &mut self,
        reader: &mut XmlReader,
        assets: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "ReelList" {
            return Err(VlcError::InvalidArg("expected <ReelList>".into()));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    if cur_node != "Reel" {
                        return Err(VlcError::InvalidArg(format!(
                            "expected <Reel>, got <{cur_node}>"
                        )));
                    }
                    let mut reel = Reel::new();
                    reel.parse(reader, assets, &cur_node, cur_type)?;
                    self.reels.push(reel);
                }
                XmlNodeType::Text => {}
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        return Ok(());
                    }
                }
                XmlNodeType::None => break,
            }
        }

        Err(VlcError::Eof)
    }

    fn dummy_parse(reader: &mut XmlReader, node: &str, node_type: XmlNodeType) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem {
            return Err(VlcError::InvalidArg("expected StartElem in DummyParse".into()));
        }
        if reader.is_empty_element() {
            return Ok(());
        }
        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            if cur_node == node && cur_type == XmlNodeType::EndElem {
                return Ok(());
            }
        }
        Err(VlcError::Eof)
    }
}

/// Packing List (`PKL`) parser.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Pkl {
    pub path: String,
    pub dcp_path: String,
    pub id: String,
    pub annotation: String,
    pub issue_date: String,
    pub issuer: String,
    pub creator: String,
    pub icon_id: String,
    pub group_id: String,
    pub cpls: Vec<Cpl>,
}

impl Pkl {
    /// Creates a new [`Pkl`] for `path` within `dcp_path`.
    pub fn new(path: impl Into<String>, dcp_path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            dcp_path: dcp_path.into(),
            ..Self::default()
        }
    }

    /// Returns the CPL at `pos`, if present.
    pub fn get_cpl(&self, pos: usize) -> Option<&Cpl> {
        self.cpls.get(pos)
    }

    /// Returns a mutable reference to the CPL at `pos`, if present.
    pub fn get_cpl_mut(&mut self, pos: usize) -> Option<&mut Cpl> {
        self.cpls.get_mut(pos)
    }

    /// Parses the `<PackingList>` document from `source`, updating matching entries in `assets`.
    pub fn parse(&mut self, source: &dyn XmlSource, assets: &mut [Asset]) -> VlcResult<()> {
        const ROOT_NODE: &str = "PackingList";
        let mut reader = XmlFile::open_xml(source, &self.path)?;

        let Some((first_type, first_node)) = XmlFile::read_next_node(&mut reader)? else {
            return Err(VlcError::InvalidArg("Not a valid XML Packing List".into()));
        };
        if first_type != XmlNodeType::StartElem || first_node != ROOT_NODE {
            return Err(VlcError::InvalidArg("Not a valid XML Packing List".into()));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(&mut reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    let tag = PklTag::from_name(&cur_node);
                    match tag {
                        PklTag::Unknown => {
                            return Err(VlcError::InvalidArg(format!(
                                "Unknown PKL tag: {cur_node}"
                            )));
                        }
                        PklTag::AssetList => {
                            self.parse_asset_list(&mut reader, assets, &cur_node, cur_type)?;
                        }
                        PklTag::Signer => {
                            Self::parse_signer(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::Signature => {
                            Self::parse_signature(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::Id => {
                            self.id = XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::IssueDate => {
                            self.issue_date =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::Issuer => {
                            self.issuer =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::Creator => {
                            self.creator =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::AnnotationText => {
                            self.annotation =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::IconId => {
                            self.icon_id =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                        PklTag::GroupId => {
                            self.group_id =
                                XmlFile::read_end_node(&mut reader, &cur_node, cur_type)?;
                        }
                    }
                }
                XmlNodeType::Text => {
                    return Err(VlcError::InvalidArg(
                        "PKL parsing failed: unexpected text node".into(),
                    ));
                }
                XmlNodeType::EndElem => {
                    if cur_node != ROOT_NODE {
                        return Err(VlcError::InvalidArg(format!(
                            "Something goes wrong in PKL parsing (node {cur_node})"
                        )));
                    }
                }
                XmlNodeType::None => break,
            }
        }

        Ok(())
    }

    /// Scans `assets` for `text/xml` entries that parse as CPLs and stores them in `self.cpls`.
    pub fn find_cpls(&mut self, source: &dyn XmlSource, assets: &[Asset]) -> VlcResult<usize> {
        if !self.cpls.is_empty() {
            return Err(VlcError::Generic("CPLs already checked".into()));
        }
        for asset in assets {
            if !asset.asset_type().contains("text/xml") {
                continue;
            }
            let cpl_path = format!("{}{}", self.dcp_path, asset.path());
            let cpl = Cpl::new(cpl_path);
            if cpl.is_cpl(source)? {
                self.cpls.push(cpl);
            }
        }
        Ok(self.cpls.len())
    }

    fn parse_asset_list(
        &mut self,
        reader: &mut XmlReader,
        assets: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "AssetList" {
            return Err(VlcError::InvalidArg("expected <AssetList> in PKL".into()));
        }
        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    if cur_node == "Asset" {
                        Self::parse_asset(reader, assets, &cur_node, cur_type)?;
                    } else {
                        return Err(VlcError::InvalidArg(format!(
                            "expected <Asset> in PKL AssetList, got <{cur_node}>"
                        )));
                    }
                }
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        return Ok(());
                    }
                }
                XmlNodeType::Text | XmlNodeType::None => {}
            }
        }
        Ok(())
    }

    fn parse_asset(
        reader: &mut XmlReader,
        assets: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Asset" {
            return Err(VlcError::InvalidArg("expected <Asset> in PKL".into()));
        }

        let Some((id_type, id_node)) = XmlFile::read_next_node(reader)? else {
            return Err(VlcError::Eof);
        };
        if id_type != XmlNodeType::StartElem || id_node != "Id" {
            return Err(VlcError::InvalidArg(
                "1st node of PKL Asset shall be <Id>".into(),
            ));
        }

        let Some((text_type, text_val)) = XmlFile::read_next_node(reader)? else {
            return Err(VlcError::Eof);
        };
        if text_type != XmlNodeType::Text || text_val.is_empty() {
            return Err(VlcError::InvalidArg("missing PKL Asset Id text".into()));
        }

        let Some((end_type, _end_node)) = XmlFile::read_next_node(reader)? else {
            return Err(VlcError::Eof);
        };
        if end_type != XmlNodeType::EndElem {
            return Err(VlcError::InvalidArg("expected </Id> in PKL Asset".into()));
        }

        let asset = AssetMap::get_asset_by_id_mut(assets, &text_val).ok_or_else(|| {
            VlcError::NotFound(format!("PKL Asset Id '{text_val}' not found in AssetMap"))
        })?;
        asset.parse_pkl(reader)
    }

    fn parse_signer(reader: &mut XmlReader, node: &str, node_type: XmlNodeType) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Signer" {
            return Err(VlcError::InvalidArg("expected <Signer>".into()));
        }
        if reader.is_empty_element() {
            return Ok(());
        }
        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            if cur_node == node && cur_type == XmlNodeType::EndElem {
                return Ok(());
            }
        }
        Err(VlcError::InvalidArg("Parse of Signer finished bad".into()))
    }

    fn parse_signature(
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Signature" {
            return Err(VlcError::InvalidArg("expected <Signature>".into()));
        }
        if reader.is_empty_element() {
            return Ok(());
        }
        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            if cur_node == node && cur_type == XmlNodeType::EndElem {
                return Ok(());
            }
        }
        Err(VlcError::InvalidArg(
            "Parse of Signature finished bad".into(),
        ))
    }
}

/// Top-level parsed DCP package state (`dcp_t` in `dcpparser.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Dcp {
    pub path: String,
    pub pkls: Vec<Pkl>,
    pub asset_list: AssetList,
    pub key_list: AesKeyList,
    pub audio_reels: Vec<InfoReel>,
    pub video_reels: Vec<InfoReel>,
    pub kdm_path: Option<String>,
}

impl Dcp {
    /// Creates a new [`Dcp`] rooted at `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            ..Self::default()
        }
    }
}

/// `ASSETMAP` parser that orchestrates `AssetMap` -> `PKL` -> `CPL` -> `Reel` extraction.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AssetMap {
    pub path: String,
}

impl AssetMap {
    /// Creates a new [`AssetMap`] pointing to `path`.
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }

    /// Parses the `ASSETMAP`, its first `PKL`, its first `CPL`, and builds `video_reels` and
    /// `audio_reels` inside `dcp`.
    pub fn parse(&self, source: &dyn XmlSource, dcp: &mut Dcp) -> VlcResult<()> {
        self.parse_with_kdm(source, dcp, None)
    }

    /// Parses the `ASSETMAP` with an optional [`KdmResolver`] for encrypted DCPs.
    pub fn parse_with_kdm(
        &self,
        source: &dyn XmlSource,
        dcp: &mut Dcp,
        kdm_resolver: Option<&dyn KdmResolver>,
    ) -> VlcResult<()> {
        let mut reader = XmlFile::open_xml(source, &self.path)?;

        let mut found_asset_list = false;
        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(&mut reader)? {
            if cur_type == XmlNodeType::StartElem && cur_node == "AssetList" {
                Self::parse_asset_list(&mut reader, &mut dcp.asset_list, &cur_node, cur_type)?;
                found_asset_list = true;
                break;
            }
        }

        if !found_asset_list || dcp.asset_list.is_empty() {
            return Err(VlcError::InvalidArg("Asset list empty".into()));
        }

        let mut pkl_files = Vec::new();
        for asset in &dcp.asset_list {
            if asset.path().is_empty() {
                continue;
            }
            if asset.is_packing_list() {
                pkl_files.push(format!("{}{}", dcp.path, asset.path()));
            }
        }

        if pkl_files.is_empty() || pkl_files[0].is_empty() {
            return Err(VlcError::NotFound(
                "Could not find PKL file in ASSETMAP".into(),
            ));
        }

        let mut pkl = Pkl::new(pkl_files[0].clone(), dcp.path.clone());
        pkl.parse(source, &mut dcp.asset_list)?;
        let cpl_count = pkl.find_cpls(source, &dcp.asset_list)?;
        if cpl_count == 0 {
            return Err(VlcError::NotFound("No CPL found".into()));
        }

        {
            let cpl = pkl
                .get_cpl_mut(0)
                .ok_or_else(|| VlcError::NotFound("No CPL found".into()))?;
            cpl.parse(source, &mut dcp.asset_list)?;
        }

        dcp.pkls.push(pkl);

        let needs_kdm = dcp.asset_list.iter().any(|a| !a.key_id().is_empty());
        if needs_kdm {
            let kdm_path = dcp.kdm_path.clone().unwrap_or_default();
            if kdm_path.is_empty() {
                return Err(VlcError::Generic(
                    "cryptographic key IDs found in CPL and no path to KDM given".into(),
                ));
            }
            if let Some(resolver) = kdm_resolver {
                resolver.resolve_kdm(&kdm_path, dcp)?;
            } else if dcp.key_list.is_empty() {
                return Err(VlcError::Unsupported(
                    "KDM parsing requires a KdmResolver".into(),
                ));
            }
        }

        let mut sum_duration_vid: i32 = 0;
        let mut sum_duration_aud: i32 = 0;

        let reels = dcp.pkls[0]
            .get_cpl(0)
            .ok_or_else(|| VlcError::NotFound("No CPL found".into()))?
            .reel_list();

        for reel in reels {
            if let Some(asset) = reel.get_track(TrackType::Picture, &dcp.asset_list) {
                sum_duration_vid += asset.duration();
                let entrypoint = asset.entry_point();
                let duration = asset.duration();
                let correction = entrypoint - sum_duration_vid + duration;
                let absolute_end = sum_duration_vid as u32;
                let key = Asset::get_aes_key_by_id(&dcp.key_list, asset.key_id()).cloned();
                dcp.video_reels.push(InfoReel {
                    filename: format!("{}{}", dcp.path, asset.path()),
                    entrypoint,
                    duration,
                    correction,
                    absolute_end,
                    key,
                });
            }

            if let Some(asset) = reel.get_track(TrackType::Sound, &dcp.asset_list) {
                sum_duration_aud += asset.duration();
                let entrypoint = asset.entry_point();
                let duration = asset.duration();
                let correction = entrypoint - sum_duration_aud + duration;
                let absolute_end = sum_duration_aud as u32;
                let key = Asset::get_aes_key_by_id(&dcp.key_list, asset.key_id()).cloned();
                dcp.audio_reels.push(InfoReel {
                    filename: format!("{}{}", dcp.path, asset.path()),
                    entrypoint,
                    duration,
                    correction,
                    absolute_end,
                    key,
                });
            }
        }

        Ok(())
    }

    fn parse_asset_list(
        reader: &mut XmlReader,
        asset_list: &mut AssetList,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "AssetList" {
            return Err(VlcError::InvalidArg("expected <AssetList>".into()));
        }

        while let Some((cur_type, cur_node)) = XmlFile::read_next_node(reader)? {
            match cur_type {
                XmlNodeType::StartElem => {
                    if cur_node != "Asset" {
                        return Err(VlcError::InvalidArg(format!(
                            "expected <Asset>, got <{cur_node}>"
                        )));
                    }
                    let mut asset = Asset::new();
                    asset.parse(reader, &cur_node, cur_type)?;
                    asset_list.push(asset);
                }
                XmlNodeType::EndElem => {
                    if cur_node == node {
                        return Ok(());
                    }
                }
                XmlNodeType::Text | XmlNodeType::None => {
                    return Err(VlcError::InvalidArg(
                        "Error parsing AssetList in AssetMap".into(),
                    ));
                }
            }
        }

        Err(VlcError::Eof)
    }

    /// Finds an immutable [`Asset`] in `asset_list` by UUID `id`.
    pub fn get_asset_by_id<'a>(asset_list: &'a [Asset], id: &str) -> Option<&'a Asset> {
        asset_list.iter().find(|a| a.id() == id)
    }

    /// Finds a mutable [`Asset`] in `asset_list` by UUID `id`.
    pub fn get_asset_by_id_mut<'a>(asset_list: &'a mut [Asset], id: &str) -> Option<&'a mut Asset> {
        asset_list.iter_mut().find(|a| a.id() == id)
    }

    /// Finds the index of an [`Asset`] in `asset_list` by UUID `id`.
    pub fn get_asset_index_by_id(asset_list: &[Asset], id: &str) -> Option<usize> {
        asset_list.iter().position(|a| a.id() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_ASSETMAP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<am:AssetMap xmlns:am="http://www.smpte-ra.org/schemas/429-9/2007/AM">
  <am:Id>urn:uuid:00000000-0000-0000-0000-000000000001</am:Id>
  <am:AssetList>
    <am:Asset>
      <am:Id>urn:uuid:10000000-0000-0000-0000-000000000001</am:Id>
      <am:PackingList/>
      <am:ChunkList>
        <am:Chunk>
          <am:Path>pkl.xml</am:Path>
          <am:VolumeIndex>1</am:VolumeIndex>
          <am:Offset>0</am:Offset>
          <am:Length>512</am:Length>
        </am:Chunk>
      </am:ChunkList>
    </am:Asset>
    <am:Asset>
      <am:Id>urn:uuid:20000000-0000-0000-0000-000000000002</am:Id>
      <am:ChunkList>
        <am:Chunk>
          <am:Path>cpl.xml</am:Path>
        </am:Chunk>
      </am:ChunkList>
    </am:Asset>
    <am:Asset>
      <am:Id>urn:uuid:30000000-0000-0000-0000-000000000003</am:Id>
      <am:ChunkList>
        <am:Chunk>
          <am:Path>video_reel1.mxf</am:Path>
        </am:Chunk>
      </am:ChunkList>
    </am:Asset>
    <am:Asset>
      <am:Id>urn:uuid:40000000-0000-0000-0000-000000000004</am:Id>
      <am:ChunkList>
        <am:Chunk>
          <am:Path>audio_reel1.mxf</am:Path>
        </am:Chunk>
      </am:ChunkList>
    </am:Asset>
  </am:AssetList>
</am:AssetMap>"#;

    const SAMPLE_PKL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PackingList xmlns="http://www.smpte-ra.org/schemas/429-8/2007/PKL">
  <Id>urn:uuid:10000000-0000-0000-0000-000000000001</Id>
  <AnnotationText>Test PKL</AnnotationText>
  <IssueDate>2025-01-01T00:00:00+00:00</IssueDate>
  <Issuer>MediaStrike</Issuer>
  <Creator>VLC-Rust</Creator>
  <AssetList>
    <Asset>
      <Id>urn:uuid:20000000-0000-0000-0000-000000000002</Id>
      <Hash>cplhash==</Hash>
      <Size>1024</Size>
      <Type>text/xml</Type>
      <OriginalFileName>cpl.xml</OriginalFileName>
    </Asset>
    <Asset>
      <Id>urn:uuid:30000000-0000-0000-0000-000000000003</Id>
      <AnnotationText>Picture</AnnotationText>
      <Hash>vidhash==</Hash>
      <Size>4096000</Size>
      <Type>application/mxf</Type>
      <OriginalFileName>video_reel1.mxf</OriginalFileName>
    </Asset>
    <Asset>
      <Id>urn:uuid:40000000-0000-0000-0000-000000000004</Id>
      <Hash>audhash==</Hash>
      <Size>1024000</Size>
      <Type>application/mxf</Type>
    </Asset>
  </AssetList>
</PackingList>"#;

    const SAMPLE_CPL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<CompositionPlaylist xmlns="http://www.smpte-ra.org/schemas/429-7/2007/CPL">
  <Id>urn:uuid:20000000-0000-0000-0000-000000000002</Id>
  <AnnotationText>Main Feature</AnnotationText>
  <IssueDate>2025-01-01T00:00:00+00:00</IssueDate>
  <Issuer>MediaStrike</Issuer>
  <Creator>VLC-Rust</Creator>
  <ContentTitleText>Test &amp; Demo</ContentTitleText>
  <ContentKind>feature</ContentKind>
  <ContentVersion/>
  <ReelList>
    <Reel>
      <Id>urn:uuid:50000000-0000-0000-0000-000000000005</Id>
      <AssetList>
        <MainPicture>
          <Id>urn:uuid:30000000-0000-0000-0000-000000000003</Id>
          <EditRate>24 1</EditRate>
          <IntrinsicDuration>480</IntrinsicDuration>
          <EntryPoint>24</EntryPoint>
          <Duration>240</Duration>
          <FrameRate>24 1</FrameRate>
          <ScreenAspectRatio>1998 1080</ScreenAspectRatio>
        </MainPicture>
        <MainSound>
          <Id>urn:uuid:40000000-0000-0000-0000-000000000004</Id>
          <EditRate>24 1</EditRate>
          <IntrinsicDuration>480</IntrinsicDuration>
          <EntryPoint>0</EntryPoint>
          <Duration>240</Duration>
          <Language>en</Language>
        </MainSound>
      </AssetList>
    </Reel>
  </ReelList>
</CompositionPlaylist>"#;

    #[test]
    fn parses_full_dcp_assetmap_pkl_cpl_pipeline() {
        let mut store = MemoryXmlSource::new();
        store.insert("/dcp/ASSETMAP.xml", SAMPLE_ASSETMAP);
        store.insert("/dcp/pkl.xml", SAMPLE_PKL);
        store.insert("/dcp/cpl.xml", SAMPLE_CPL);

        let mut dcp = Dcp::new("/dcp/");
        let asset_map = AssetMap::new("/dcp/ASSETMAP.xml");
        asset_map.parse(&store, &mut dcp).expect("DCP parse succeeds");

        assert_eq!(dcp.asset_list.len(), 4);
        assert_eq!(dcp.pkls.len(), 1);
        assert_eq!(dcp.video_reels.len(), 1);
        assert_eq!(dcp.audio_reels.len(), 1);

        let vid = &dcp.video_reels[0];
        assert_eq!(vid.filename, "/dcp/video_reel1.mxf");
        assert_eq!(vid.entrypoint, 24);
        assert_eq!(vid.duration, 240);
        assert_eq!(vid.correction, 24);
        assert_eq!(vid.absolute_end, 240);
        assert!(vid.key.is_none());

        let aud = &dcp.audio_reels[0];
        assert_eq!(aud.filename, "/dcp/audio_reel1.mxf");
        assert_eq!(aud.entrypoint, 0);
        assert_eq!(aud.duration, 240);
        assert_eq!(aud.correction, 0);
        assert_eq!(aud.absolute_end, 240);

        let cpl = dcp.pkls[0].get_cpl(0).expect("first CPL present");
        let meta = cpl.to_meta();
        assert_eq!(meta.get("title"), Some("Test & Demo"));
        assert_eq!(meta.get("genre"), Some("feature"));
    }

    #[test]
    fn rejects_unsupported_volume_index_and_multi_chunk() {
        let bad_vol_xml = r#"<Chunk><Path>a.mxf</Path><VolumeIndex>2</VolumeIndex></Chunk>"#;
        let mut r1 = XmlReader::new(bad_vol_xml);
        let (t, n) = XmlFile::read_next_node(&mut r1).unwrap().unwrap();
        let mut chunk = Chunk::new();
        let err = chunk.parse(&mut r1, &n, t).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let multi_chunk_asset = r#"
        <Asset>
          <Id>urn:uuid:1</Id>
          <ChunkList>
            <Chunk><Path>a.mxf</Path></Chunk>
            <Chunk><Path>b.mxf</Path></Chunk>
          </ChunkList>
        </Asset>"#;
        let mut r2 = XmlReader::new(multi_chunk_asset);
        let (t2, n2) = XmlFile::read_next_node(&mut r2).unwrap().unwrap();
        let mut asset = Asset::new();
        let err2 = asset.parse(&mut r2, &n2, t2).unwrap_err();
        assert!(matches!(err2, VlcError::Unsupported(_)));
    }

    #[test]
    fn encrypted_cpl_without_kdm_returns_error_and_with_kdm_resolves_key() {
        struct MockKdm;
        impl KdmResolver for MockKdm {
            fn resolve_kdm(&self, _kdm_path: &str, dcp: &mut Dcp) -> VlcResult<()> {
                dcp.key_list.push(AesKey::new(
                    "urn:uuid:key-1",
                    [0x11; 16],
                ));
                Ok(())
            }
        }

        let encrypted_cpl = SAMPLE_CPL.replace(
            "<FrameRate>24 1</FrameRate>",
            "<KeyId>urn:uuid:key-1</KeyId><FrameRate>24 1</FrameRate>",
        );

        let mut store = MemoryXmlSource::new();
        store.insert("/dcp/ASSETMAP.xml", SAMPLE_ASSETMAP);
        store.insert("/dcp/pkl.xml", SAMPLE_PKL);
        store.insert("/dcp/cpl.xml", encrypted_cpl);

        let asset_map = AssetMap::new("/dcp/ASSETMAP.xml");
        let mut dcp_no_kdm = Dcp::new("/dcp/");
        let err = asset_map.parse(&store, &mut dcp_no_kdm).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut dcp_with_kdm = Dcp::new("/dcp/");
        dcp_with_kdm.kdm_path = Some("/dcp/kdm.xml".into());
        asset_map
            .parse_with_kdm(&store, &mut dcp_with_kdm, Some(&MockKdm))
            .expect("KDM resolver supplies AES key");
        assert_eq!(
            dcp_with_kdm.video_reels[0]
                .key
                .as_ref()
                .map(|k| k.key()),
            Some(&[0x11; 16])
        );
    }

    #[test]
    fn tag_mappings_and_namespace_stripping_match_upstream() {
        assert_eq!(ChunkTag::from_name("VolumeIndex"), ChunkTag::VolIndex);
        assert_eq!(AssetTag::from_name("OriginalFileName"), AssetTag::OriginalFileName);
        assert_eq!(PklTag::from_name("Signature"), PklTag::Signature);
        assert_eq!(CplTag::from_name("ContentTitleText"), CplTag::ContentTitle);

        let mut reader = XmlReader::new(r#"<ns:PackingList xmlns:ns="urn:test"/>"#);
        let (t, name) = XmlFile::read_next_node(&mut reader).unwrap().unwrap();
        assert_eq!(t, XmlNodeType::StartElem);
        assert_eq!(name, "PackingList");
        assert!(reader.is_empty_element());
    }
}
