//! Pure-Rust port of `videolan/vlc` `modules/access/dcp/dcpparser.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/access/dcp/dcpparser.h`
//! - Copyright (C) 2013 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Parses Digital Cinema Package (DCP) XML manifests (`AssetMap`, `PKL`,
//! `CPL`, `KDM`) and associated `Asset`, `Chunk`, `Reel`, `AESKey`, and
//! `RSAKey` structures.

use crate::prelude::*;

/// Length in bytes of a DCP AES-128 content decryption key.
pub const AES_KEY_SIZE: usize = 16;

/// Elementary track category inside a DCP reel (`TrackType_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum TrackType {
    #[default]
    Unknown = 0,
    Picture = 1,
    Sound = 2,
    Subtitle = 3,
}

/// Upstream C typedef alias for [`TrackType`].
pub type TrackTypeT = TrackType;

/// Token types emitted by [`XmlReader`] (mirroring `vlc_xml` reader node types).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum XmlNodeType {
    #[default]
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

/// Collection of [`Asset`] entries (`AssetList`).
pub type AssetList = Vec<Asset>;

/// Collection of [`AesKey`] entries (`AESKeyList`).
pub type AesKeyList = Vec<AesKey>;

/// Information about a single MXF reel segment used during demuxing (`info_reel`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InfoReel {
    pub filename: String,
    pub entrypoint: i32,
    pub duration: i32,
    /// `entrypoint - sum of previous durations`.
    pub correction: i32,
    /// `correction + duration`.
    pub absolute_end: u32,
    pub key: Option<AesKey>,
}

impl InfoReel {
    /// Creates an [`InfoReel`] computing `correction` and `absolute_end` from
    /// the preceding cumulative duration.
    pub fn with_timing(
        filename: impl Into<String>,
        entrypoint: i32,
        duration: i32,
        prev_duration_sum: i32,
        key: Option<AesKey>,
    ) -> VlcResult<Self> {
        let correction = entrypoint
            .checked_sub(prev_duration_sum)
            .ok_or_else(|| VlcError::InvalidArg("reel correction overflow".into()))?;
        let abs_end_signed = correction
            .checked_add(duration)
            .ok_or_else(|| VlcError::InvalidArg("reel absolute_end overflow".into()))?;
        if abs_end_signed < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative reel absolute_end: {abs_end_signed}"
            )));
        }
        Ok(Self {
            filename: filename.into(),
            entrypoint,
            duration,
            correction,
            absolute_end: abs_end_signed as u32,
            key,
        })
    }
}

/// Top-level DCP package state (`dcp_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dcp {
    /// Path to DCP directory.
    pub path: String,
    pub pkls: Vec<Pkl>,
    pub asset_list: Option<AssetList>,
    pub key_list: Option<AesKeyList>,
    pub audio_reels: Vec<InfoReel>,
    pub video_reels: Vec<InfoReel>,
}

impl Dcp {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            ..Self::default()
        }
    }
}

/// Pure-Rust streaming XML token reader replacing `xml_reader_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlReader {
    tokens: Vec<(XmlNodeType, String)>,
    cursor: usize,
}

impl XmlReader {
    /// Parses an XML document string into a sequence of node tokens.
    pub fn from_xml_str(input: &str) -> VlcResult<Self> {
        let mut tokens = Vec::new();
        let bytes = input.as_bytes();
        let mut i = 0;

        while i < bytes.len() {
            if bytes[i] == b'<' {
                if input[i..].starts_with("<!--") {
                    let end = input[i + 4..]
                        .find("-->")
                        .ok_or_else(|| VlcError::Generic("unterminated XML comment".into()))?;
                    i = i + 4 + end + 3;
                    continue;
                }
                if input[i..].starts_with("<?") {
                    let end = input[i + 2..]
                        .find("?>")
                        .ok_or_else(|| VlcError::Generic("unterminated XML processing instruction".into()))?;
                    i = i + 2 + end + 2;
                    continue;
                }
                if input[i..].starts_with("<!") {
                    let end = input[i + 2..]
                        .find('>')
                        .ok_or_else(|| VlcError::Generic("unterminated XML declaration".into()))?;
                    i = i + 2 + end + 1;
                    continue;
                }

                let close = input[i + 1..]
                    .find('>')
                    .ok_or_else(|| VlcError::Generic("unterminated XML tag".into()))?;
                let raw_tag = input[i + 1..i + 1 + close].trim();
                i = i + 1 + close + 1;

                if raw_tag.is_empty() {
                    return Err(VlcError::Generic("empty XML tag".into()));
                }

                if let Some(rest) = raw_tag.strip_prefix('/') {
                    let name = extract_tag_name(rest)?;
                    tokens.push((XmlNodeType::EndElem, name));
                } else if let Some(rest) = raw_tag.strip_suffix('/') {
                    let name = extract_tag_name(rest)?;
                    tokens.push((XmlNodeType::StartElem, name.clone()));
                    tokens.push((XmlNodeType::EndElem, name));
                } else {
                    let name = extract_tag_name(raw_tag)?;
                    tokens.push((XmlNodeType::StartElem, name));
                }
            } else {
                let next_lt = input[i..].find('<').unwrap_or(input.len() - i);
                let text = &input[i..i + next_lt];
                i += next_lt;
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    tokens.push((XmlNodeType::Text, trimmed.to_string()));
                }
            }
        }

        Ok(Self { tokens, cursor: 0 })
    }

    /// Reads the next XML node, returning `(XmlNodeType::None, String::new())` at EOF.
    pub fn next_node(&mut self) -> (XmlNodeType, String) {
        if let Some((ty, val)) = self.tokens.get(self.cursor) {
            self.cursor += 1;
            (*ty, val.clone())
        } else {
            (XmlNodeType::None, String::new())
        }
    }

    /// Peeks at the next XML node without advancing the cursor.
    pub fn peek_node(&self) -> Option<(XmlNodeType, &str)> {
        self.tokens
            .get(self.cursor)
            .map(|(ty, val)| (*ty, val.as_str()))
    }
}

fn extract_tag_name(raw: &str) -> VlcResult<String> {
    let name = raw
        .split(|c: char| c.is_ascii_whitespace())
        .next()
        .unwrap_or("")
        .trim();
    if name.is_empty() {
        return Err(VlcError::Generic("missing XML element name".into()));
    }
    Ok(strip_xml_ns(name).to_string())
}

fn strip_xml_ns(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

/// Abstract parser interface corresponding to `XmlFile::Parse() = 0`.
pub trait XmlFileParser {
    fn parse(&mut self) -> VlcResult<()>;
}

/// Base XML file wrapper (`XmlFile`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlFile {
    pub path: String,
    pub reader: Option<XmlReader>,
}

impl XmlFile {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            reader: None,
        }
    }

    /// Opens an XML document from disk into `self.reader` (`OpenXml`).
    pub fn open_xml(&mut self) -> VlcResult<()> {
        let contents = std::fs::read_to_string(&self.path)
            .map_err(|e| VlcError::Io(format!("failed to read {}: {e}", self.path)))?;
        self.open_xml_str(&contents)
    }

    /// Opens an XML document from an in-memory string (`OpenXml` helper for pure-Rust callers).
    pub fn open_xml_str(&mut self, xml: &str) -> VlcResult<()> {
        self.reader = Some(XmlReader::from_xml_str(xml)?);
        Ok(())
    }

    /// Closes the active XML reader (`CloseXml`).
    pub fn close_xml(&mut self) {
        self.reader = None;
    }

    /// Reads the next XML node (`XmlFile::ReadNextNode`).
    pub fn read_next_node(reader: &mut XmlReader) -> VlcResult<(XmlNodeType, String)> {
        let (node_type, node) = reader.next_node();
        if node_type == XmlNodeType::None {
            return Err(VlcError::Eof);
        }
        Ok((node_type, node))
    }

    /// Reads the text value of a leaf element and consumes its matching closing tag
    /// (`XmlFile::ReadEndNode`).
    pub fn read_end_node(
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<String> {
        if node_type != XmlNodeType::StartElem {
            return Err(VlcError::InvalidArg(format!(
                "expected StartElem for <{node}>, got {node_type:?}"
            )));
        }

        let (next_type, next_val) = reader.next_node();
        match next_type {
            XmlNodeType::EndElem => {
                if next_val == node {
                    Ok(String::new())
                } else {
                    Err(VlcError::Generic(format!(
                        "mismatched closing tag </{next_val}> for <{node}>"
                    )))
                }
            }
            XmlNodeType::Text => {
                let (end_type, end_val) = reader.next_node();
                if end_type != XmlNodeType::EndElem || end_val != node {
                    return Err(VlcError::Generic(format!(
                        "expected </{node}> after text, got {end_type:?}({end_val})"
                    )));
                }
                Ok(next_val)
            }
            other => Err(VlcError::Generic(format!(
                "unexpected node {other:?} inside <{node}>"
            ))),
        }
    }

    /// Checks whether the opened XML document is a Composition Playlist (`isCPL`).
    pub fn is_cpl(&mut self) -> VlcResult<bool> {
        let reader = self
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("XML reader is not open".into()))?;
        let (node_type, node) = Self::read_next_node(reader)?;
        Ok(node_type == XmlNodeType::StartElem && node == "CompositionPlaylist")
    }
}

/// File chunk descriptor inside an [`Asset`] (`Chunk`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Chunk {
    path: String,
    vol_index: i32,
    offset: i32,
    length: i32,
}

impl Default for Chunk {
    fn default() -> Self {
        Self::new()
    }
}

impl Chunk {
    pub fn new() -> Self {
        Self {
            path: String::new(),
            vol_index: 1,
            offset: 0,
            length: 0,
        }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn vol_index(&self) -> i32 {
        self.vol_index
    }

    pub fn offset(&self) -> i32 {
        self.offset
    }

    pub fn length(&self) -> i32 {
        self.length
    }

    /// Parses a `<Chunk>` element from `reader`.
    pub fn parse(
        &mut self,
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Chunk" {
            return Err(VlcError::InvalidArg(format!(
                "expected <Chunk> start element, got {node_type:?}({node})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => {
                    let val = XmlFile::read_end_node(reader, &name, ty)?;
                    match name.as_str() {
                        "Path" => self.path = val,
                        "VolumeIndex" => {
                            self.vol_index = val.parse::<i32>().map_err(|_| {
                                VlcError::InvalidArg(format!("invalid VolumeIndex: {val}"))
                            })?;
                        }
                        "Offset" => {
                            self.offset = val.parse::<i32>().map_err(|_| {
                                VlcError::InvalidArg(format!("invalid Offset: {val}"))
                            })?;
                        }
                        "Length" => {
                            self.length = val.parse::<i32>().map_err(|_| {
                                VlcError::InvalidArg(format!("invalid Length: {val}"))
                            })?;
                        }
                        _ => {}
                    }
                }
                XmlNodeType::EndElem if name == "Chunk" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

/// Asset metadata parsed from `AssetMap`, `PKL`, or `CPL` (`Asset`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Asset {
    id: String,
    path: String,
    annotation: String,
    is_packing_list: bool,
    hash: String,
    size: u32,
    asset_type: String,
    original_filename: String,
    edit_rate: String,
    intrinsic_duration: i32,
    entry_point: i32,
    duration: i32,
    /* encryption attribute */
    key_id: String,
    /* picture attributes */
    frame_rate: String,
    screen_aspect_ratio: String,
    /* sound and subtitle */
    language: String,
    chunk_vec: Vec<Chunk>,
}

impl Asset {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_id(&mut self, value: impl Into<String>) {
        self.id = value.into();
    }

    pub fn set_path(&mut self, value: impl Into<String>) {
        self.path = value.into();
    }

    /// Appends an annotation string, joining multiple annotations with `"--"`.
    pub fn set_annotation(&mut self, value: impl Into<String>) {
        let value = value.into();
        if self.annotation.is_empty() {
            self.annotation = value;
        } else {
            self.annotation.push_str("--");
            self.annotation.push_str(&value);
        }
    }

    pub fn set_key_id(&mut self, value: impl Into<String>) {
        self.key_id = value.into();
    }

    pub fn set_packing_list(&mut self, value: bool) {
        self.is_packing_list = value;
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

    pub fn set_hash(&mut self, value: impl Into<String>) {
        self.hash = value.into();
    }

    pub fn set_size(&mut self, val: u32) {
        self.size = val;
    }

    pub fn set_type(&mut self, value: impl Into<String>) {
        self.asset_type = value.into();
    }

    pub fn set_original_filename(&mut self, value: impl Into<String>) {
        self.original_filename = value.into();
    }

    pub fn set_edit_rate(&mut self, value: impl Into<String>) {
        self.edit_rate = value.into();
    }

    pub fn set_frame_rate(&mut self, value: impl Into<String>) {
        self.frame_rate = value.into();
    }

    pub fn set_screen_aspect_ratio(&mut self, value: impl Into<String>) {
        self.screen_aspect_ratio = value.into();
    }

    pub fn set_language(&mut self, value: impl Into<String>) {
        self.language = value.into();
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn annotation(&self) -> &str {
        &self.annotation
    }

    pub fn hash(&self) -> &str {
        &self.hash
    }

    pub fn size(&self) -> u32 {
        self.size
    }

    pub fn asset_type(&self) -> &str {
        &self.asset_type
    }

    pub fn original_filename(&self) -> &str {
        &self.original_filename
    }

    pub fn edit_rate(&self) -> &str {
        &self.edit_rate
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn frame_rate(&self) -> &str {
        &self.frame_rate
    }

    pub fn screen_aspect_ratio(&self) -> &str {
        &self.screen_aspect_ratio
    }

    pub fn language(&self) -> &str {
        &self.language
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

    pub fn chunks(&self) -> &[Chunk] {
        &self.chunk_vec
    }

    /// Parses an `<Asset>` block from an `AssetMap` XML stream (`Asset::Parse`).
    pub fn parse(
        &mut self,
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Asset" {
            return Err(VlcError::InvalidArg(format!(
                "expected <Asset> start element, got {node_type:?}({node})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => match name.as_str() {
                    "Id" => self.set_id(XmlFile::read_end_node(reader, &name, ty)?),
                    "AnnotationText" => {
                        self.set_annotation(XmlFile::read_end_node(reader, &name, ty)?);
                    }
                    "PackingList" => {
                        let val = XmlFile::read_end_node(reader, &name, ty)?;
                        self.set_packing_list(val == "true" || val == "1");
                    }
                    "ChunkList" => self.parse_chunk_list(reader, &name, ty)?,
                    _ => {
                        let _ = self.skip_or_read_leaf(reader, &name, ty);
                    }
                },
                XmlNodeType::EndElem if name == "Asset" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    /// Parses `<Asset>` fields inside a `PKL` (`Asset::ParsePKL`).
    pub fn parse_pkl(&mut self, reader: &mut XmlReader) -> VlcResult<()> {
        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => {
                    let val = XmlFile::read_end_node(reader, &name, ty)?;
                    match name.as_str() {
                        "Id" => self.set_id(val),
                        "AnnotationText" => self.set_annotation(val),
                        "Hash" => self.hash = val,
                        "Size" => {
                            self.size = val.parse::<u32>().map_err(|_| {
                                VlcError::InvalidArg(format!("invalid Asset Size: {val}"))
                            })?;
                        }
                        "Type" => self.asset_type = val,
                        "OriginalFileName" => self.original_filename = val,
                        _ => {}
                    }
                }
                XmlNodeType::EndElem if name == "Asset" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    /// Parses a `<ChunkList>` container (`Asset::parseChunkList`).
    fn parse_chunk_list(
        &mut self,
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "ChunkList" {
            return Err(VlcError::InvalidArg(format!(
                "expected <ChunkList>, got {node_type:?}({node})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem if name == "Chunk" => {
                    let mut chunk = Chunk::new();
                    chunk.parse(reader, &name, ty)?;
                    if self.path.is_empty() && !chunk.path().is_empty() {
                        self.path = chunk.path().to_string();
                    }
                    self.chunk_vec.push(chunk);
                }
                XmlNodeType::EndElem if name == "ChunkList" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    fn skip_or_read_leaf(
        &self,
        reader: &mut XmlReader,
        node: &str,
        _node_type: XmlNodeType,
    ) -> VlcResult<()> {
        let mut depth = 1usize;
        while depth > 0 {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => depth += 1,
                XmlNodeType::EndElem => {
                    if depth == 1 && name == node {
                        return Ok(());
                    }
                    depth = depth.saturating_sub(1);
                }
                XmlNodeType::None => return Err(VlcError::Eof),
                XmlNodeType::Text => {}
            }
        }
        Ok(())
    }

    /// Looks up an [`AesKey`] in `keys` by its UUID (`Asset::getAESKeyById`).
    pub fn get_aes_key_by_id<'a>(keys: &'a [AesKey], id: &str) -> Option<&'a AesKey> {
        keys.iter().find(|k| k.key_id() == id)
    }
}

/// Reel container within a Composition Playlist (`Reel`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reel {
    id: String,
    annotation: String,
    picture_track: Option<Asset>,
    sound_track: Option<Asset>,
    subtitle_track: Option<Asset>,
}

impl Reel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn annotation(&self) -> &str {
        &self.annotation
    }

    /// Assigns an asset to the specified track slot.
    pub fn set_track(&mut self, track: TrackType, asset: Asset) {
        match track {
            TrackType::Picture => self.picture_track = Some(asset),
            TrackType::Sound => self.sound_track = Some(asset),
            TrackType::Subtitle => self.subtitle_track = Some(asset),
            TrackType::Unknown => {}
        }
    }

    /// Returns a reference to the asset for `track` (`Reel::getTrack`).
    pub fn get_track(&self, track: TrackType) -> Option<&Asset> {
        match track {
            TrackType::Picture => self.picture_track.as_ref(),
            TrackType::Sound => self.sound_track.as_ref(),
            TrackType::Subtitle => self.subtitle_track.as_ref(),
            TrackType::Unknown => None,
        }
    }

    /// Parses a `<Reel>` element using `asset_list` to resolve referenced UUIDs.
    pub fn parse(
        &mut self,
        reader: &mut XmlReader,
        asset_list: &[Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Reel" {
            return Err(VlcError::InvalidArg(format!(
                "expected <Reel>, got {node_type:?}({node})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => match name.as_str() {
                    "Id" => self.id = XmlFile::read_end_node(reader, &name, ty)?,
                    "AnnotationText" => {
                        self.annotation = XmlFile::read_end_node(reader, &name, ty)?;
                    }
                    "AssetList" => self.parse_asset_list(reader, asset_list, &name, ty)?,
                    _ => {}
                },
                XmlNodeType::EndElem if name == "Reel" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    fn parse_asset_list(
        &mut self,
        reader: &mut XmlReader,
        asset_list: &[Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "AssetList" {
            return Err(VlcError::InvalidArg(format!(
                "expected <AssetList>, got {node_type:?}({node})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => {
                    let track = match name.as_str() {
                        "MainPicture" => TrackType::Picture,
                        "MainSound" => TrackType::Sound,
                        "MainSubtitle" => TrackType::Subtitle,
                        _ => TrackType::Unknown,
                    };
                    if track != TrackType::Unknown {
                        self.parse_asset(reader, asset_list, &name, ty, track)?;
                    }
                }
                XmlNodeType::EndElem if name == "AssetList" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    fn parse_asset(
        &mut self,
        reader: &mut XmlReader,
        asset_list: &[Asset],
        node: &str,
        node_type: XmlNodeType,
        track: TrackType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem {
            return Err(VlcError::InvalidArg("expected track StartElem".into()));
        }

        let mut asset = Asset::new();
        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => {
                    let val = XmlFile::read_end_node(reader, &name, ty)?;
                    match name.as_str() {
                        "Id" => {
                            if let Some(found) = AssetMap::get_asset_by_id(asset_list, &val) {
                                asset = found.clone();
                            } else {
                                asset.set_id(val);
                            }
                        }
                        "AnnotationText" => asset.set_annotation(val),
                        "EditRate" => asset.set_edit_rate(val),
                        "IntrinsicDuration" => {
                            let d = val.parse::<i32>().map_err(|_| {
                                VlcError::InvalidArg(format!("invalid IntrinsicDuration: {val}"))
                            })?;
                            asset.set_intrinsic_duration(d);
                        }
                        "EntryPoint" => {
                            let ep = val.parse::<i32>().map_err(|_| {
                                VlcError::InvalidArg(format!("invalid EntryPoint: {val}"))
                            })?;
                            asset.set_entry_point(ep);
                        }
                        "Duration" => {
                            let d = val.parse::<i32>().map_err(|_| {
                                VlcError::InvalidArg(format!("invalid Duration: {val}"))
                            })?;
                            asset.set_duration(d);
                        }
                        "KeyId" => asset.set_key_id(val),
                        "FrameRate" => asset.set_frame_rate(val),
                        "ScreenAspectRatio" => asset.set_screen_aspect_ratio(val),
                        "Language" => asset.set_language(val),
                        _ => {}
                    }
                }
                XmlNodeType::EndElem if name == node => {
                    self.set_track(track, asset);
                    return Ok(());
                }
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

/// Composition Playlist parser (`CPL`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cpl {
    pub xml: XmlFile,
    pub id: String,
    pub annotation: String,
    pub icon_id: String,
    pub issue_date: String,
    pub issuer: String,
    pub creator: String,
    pub content_title: String,
    pub content_kind: String,
    reels: Vec<Reel>,
}

impl Cpl {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            xml: XmlFile::new(path),
            ..Self::default()
        }
    }

    pub fn get_reel(&self, pos: usize) -> Option<&Reel> {
        self.reels.get(pos)
    }

    pub fn get_reel_list(&self) -> &[Reel] {
        &self.reels
    }

    /// Parses the CPL document using `asset_list` to resolve reel asset IDs.
    pub fn parse_with_assets(&mut self, asset_list: &[Asset]) -> VlcResult<()> {
        if self.xml.reader.is_none() {
            self.xml.open_xml()?;
        }
        let reader = self
            .xml
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("CPL reader not open".into()))?;

        let (root_ty, root_name) = XmlFile::read_next_node(reader)?;
        if root_ty != XmlNodeType::StartElem || root_name != "CompositionPlaylist" {
            return Err(VlcError::Generic(format!(
                "expected <CompositionPlaylist>, got {root_ty:?}({root_name})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => match name.as_str() {
                    "Id" => self.id = XmlFile::read_end_node(reader, &name, ty)?,
                    "AnnotationText" => {
                        self.annotation = XmlFile::read_end_node(reader, &name, ty)?;
                    }
                    "IconId" => self.icon_id = XmlFile::read_end_node(reader, &name, ty)?,
                    "IssueDate" => self.issue_date = XmlFile::read_end_node(reader, &name, ty)?,
                    "Issuer" => self.issuer = XmlFile::read_end_node(reader, &name, ty)?,
                    "Creator" => self.creator = XmlFile::read_end_node(reader, &name, ty)?,
                    "ContentTitleText" => {
                        self.content_title = XmlFile::read_end_node(reader, &name, ty)?;
                    }
                    "ContentKind" => {
                        self.content_kind = XmlFile::read_end_node(reader, &name, ty)?;
                    }
                    "ReelList" => {
                        Self::parse_reel_list(&mut self.reels, reader, asset_list, &name, ty)?;
                    }
                    _ => Self::dummy_parse(reader, &name, ty)?,
                },
                XmlNodeType::EndElem if name == "CompositionPlaylist" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    fn dummy_parse(reader: &mut XmlReader, node: &str, _node_type: XmlNodeType) -> VlcResult<()> {
        let mut depth = 1usize;
        while depth > 0 {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => depth += 1,
                XmlNodeType::EndElem => {
                    if depth == 1 && name == node {
                        return Ok(());
                    }
                    depth = depth.saturating_sub(1);
                }
                XmlNodeType::None => return Err(VlcError::Eof),
                XmlNodeType::Text => {}
            }
        }
        Ok(())
    }

    fn parse_reel_list(
        reels: &mut Vec<Reel>,
        reader: &mut XmlReader,
        asset_list: &[Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "ReelList" {
            return Err(VlcError::InvalidArg(format!(
                "expected <ReelList>, got {node_type:?}({node})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem if name == "Reel" => {
                    let mut reel = Reel::new();
                    reel.parse(reader, asset_list, &name, ty)?;
                    reels.push(reel);
                }
                XmlNodeType::EndElem if name == "ReelList" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

impl XmlFileParser for Cpl {
    fn parse(&mut self) -> VlcResult<()> {
        self.parse_with_assets(&[])
    }
}

/// Packing List parser (`PKL`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pkl {
    pub xml: XmlFile,
    pub id: String,
    pub annotation: String,
    pub issue_date: String,
    pub issuer: String,
    pub creator: String,
    pub icon_id: String,
    pub group_id: String,
    pub dcp_path: String,
    cpls: Vec<Cpl>,
}

impl Pkl {
    pub fn new(path: impl Into<String>, dcp_path: impl Into<String>) -> Self {
        Self {
            xml: XmlFile::new(path),
            dcp_path: dcp_path.into(),
            ..Self::default()
        }
    }

    pub fn get_cpl(&self, pos: usize) -> Option<&Cpl> {
        self.cpls.get(pos)
    }

    pub fn cpls(&self) -> &[Cpl] {
        &self.cpls
    }

    /// Discovers CPL assets in `asset_list` referenced by this PKL (`PKL::FindCPLs`).
    pub fn find_cpls(&mut self, asset_list: &[Asset]) -> VlcResult<usize> {
        for asset in asset_list {
            let is_xml = asset.asset_type() == "text/xml"
                || asset.asset_type() == "application/xml"
                || asset.path().ends_with(".xml");
            if is_xml && !asset.is_packing_list() && !asset.path().is_empty() {
                let full_path = if self.dcp_path.is_empty() {
                    asset.path().to_string()
                } else {
                    format!(
                        "{}/{}",
                        self.dcp_path.trim_end_matches(['/', '\\']),
                        asset.path().trim_start_matches(['/', '\\'])
                    )
                };
                self.cpls.push(Cpl::new(full_path));
            }
        }
        Ok(self.cpls.len())
    }

    /// Parses the PKL XML document and updates matching assets in `asset_list`.
    pub fn parse_with_assets(&mut self, asset_list: &mut [Asset]) -> VlcResult<()> {
        if self.xml.reader.is_none() {
            self.xml.open_xml()?;
        }
        let reader = self
            .xml
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("PKL reader not open".into()))?;

        let (root_ty, root_name) = XmlFile::read_next_node(reader)?;
        if root_ty != XmlNodeType::StartElem || root_name != "PackingList" {
            return Err(VlcError::Generic(format!(
                "expected <PackingList>, got {root_ty:?}({root_name})"
            )));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => match name.as_str() {
                    "Id" => self.id = XmlFile::read_end_node(reader, &name, ty)?,
                    "AnnotationText" => {
                        self.annotation = XmlFile::read_end_node(reader, &name, ty)?;
                    }
                    "IssueDate" => self.issue_date = XmlFile::read_end_node(reader, &name, ty)?,
                    "Issuer" => self.issuer = XmlFile::read_end_node(reader, &name, ty)?,
                    "Creator" => self.creator = XmlFile::read_end_node(reader, &name, ty)?,
                    "IconId" => self.icon_id = XmlFile::read_end_node(reader, &name, ty)?,
                    "GroupId" => self.group_id = XmlFile::read_end_node(reader, &name, ty)?,
                    "AssetList" => Self::parse_asset_list(reader, asset_list, &name, ty)?,
                    "Signer" => Self::parse_signer(reader, &name, ty)?,
                    "Signature" => Self::parse_signature(reader, &name, ty)?,
                    _ => {}
                },
                XmlNodeType::EndElem if name == "PackingList" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    fn parse_asset_list(
        reader: &mut XmlReader,
        asset_list: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "AssetList" {
            return Err(VlcError::InvalidArg("expected <AssetList>".into()));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem if name == "Asset" => {
                    Self::parse_asset(reader, asset_list, &name, ty)?;
                }
                XmlNodeType::EndElem if name == "AssetList" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }

    fn parse_asset(
        reader: &mut XmlReader,
        asset_list: &mut [Asset],
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "Asset" {
            return Err(VlcError::InvalidArg("expected <Asset>".into()));
        }

        let mut parsed = Asset::new();
        parsed.parse_pkl(reader)?;
        if let Some(existing) = asset_list.iter_mut().find(|a| a.id() == parsed.id()) {
            if !parsed.annotation().is_empty() {
                existing.set_annotation(parsed.annotation());
            }
            if !parsed.hash().is_empty() {
                existing.set_hash(parsed.hash());
            }
            if parsed.size() > 0 {
                existing.set_size(parsed.size());
            }
            if !parsed.asset_type().is_empty() {
                existing.set_type(parsed.asset_type());
            }
            if !parsed.original_filename().is_empty() {
                existing.set_original_filename(parsed.original_filename());
            }
        }
        Ok(())
    }

    fn parse_signer(reader: &mut XmlReader, node: &str, node_type: XmlNodeType) -> VlcResult<()> {
        Cpl::dummy_parse(reader, node, node_type)
    }

    fn parse_signature(
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        Cpl::dummy_parse(reader, node, node_type)
    }
}

impl XmlFileParser for Pkl {
    fn parse(&mut self) -> VlcResult<()> {
        self.parse_with_assets(&mut [])
    }
}

/// DCP AssetMap XML parser (`AssetMap`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AssetMap {
    pub xml: XmlFile,
    pub assets: AssetList,
}

impl AssetMap {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            xml: XmlFile::new(path),
            assets: Vec::new(),
        }
    }

    /// Finds an asset by UUID inside `assets` (`AssetMap::getAssetById`).
    pub fn get_asset_by_id<'a>(assets: &'a [Asset], id: &str) -> Option<&'a Asset> {
        assets.iter().find(|a| a.id() == id)
    }

    fn parse_asset_list(
        &mut self,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem || node != "AssetList" {
            return Err(VlcError::InvalidArg(format!(
                "expected <AssetList>, got {node_type:?}({node})"
            )));
        }

        let reader = self
            .xml
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("AssetMap reader not open".into()))?;

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem if name == "Asset" => {
                    let mut asset = Asset::new();
                    asset.parse(reader, &name, ty)?;
                    self.assets.push(asset);
                }
                XmlNodeType::EndElem if name == "AssetList" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

impl XmlFileParser for AssetMap {
    fn parse(&mut self) -> VlcResult<()> {
        if self.xml.reader.is_none() {
            self.xml.open_xml()?;
        }

        loop {
            let (ty, name) = {
                let reader = self
                    .xml
                    .reader
                    .as_mut()
                    .ok_or_else(|| VlcError::InvalidArg("AssetMap reader not open".into()))?;
                XmlFile::read_next_node(reader)?
            };
            match ty {
                XmlNodeType::StartElem if name == "AssetList" => {
                    self.parse_asset_list(&name, ty)?;
                }
                XmlNodeType::EndElem if name == "AssetMap" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

/// Key Delivery Message parser (`KDM`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Kdm {
    pub xml: XmlFile,
    pub keys: AesKeyList,
}

impl Kdm {
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            xml: XmlFile::new(path),
            keys: Vec::new(),
        }
    }

    fn parse_private(&mut self, node: &str, node_type: XmlNodeType) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem {
            return Err(VlcError::InvalidArg("expected StartElem in KDM private block".into()));
        }

        let reader = self
            .xml
            .reader
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("KDM reader not open".into()))?;

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem if name == "CipherData" || name == "EncryptedKey" => {
                    let mut key = AesKey::new();
                    if key.parse(reader, &name, ty).is_ok() && !key.key_id().is_empty() {
                        self.keys.push(key);
                    }
                }
                XmlNodeType::EndElem if name == node => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

impl XmlFileParser for Kdm {
    fn parse(&mut self) -> VlcResult<()> {
        if self.xml.reader.is_none() {
            self.xml.open_xml()?;
        }

        loop {
            let (ty, name) = {
                let reader = self
                    .xml
                    .reader
                    .as_mut()
                    .ok_or_else(|| VlcError::InvalidArg("KDM reader not open".into()))?;
                XmlFile::read_next_node(reader)?
            };
            match ty {
                XmlNodeType::StartElem if name == "AuthenticatedPrivate" => {
                    self.parse_private(&name, ty)?;
                }
                XmlNodeType::EndElem if name == "DCinemaSecurityMessage" => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

/// AES-128 content key extracted from a KDM (`AESKey`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AesKey {
    key_id: String,
    key: [u8; AES_KEY_SIZE],
}

impl AesKey {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_parts(key_id: impl Into<String>, key: [u8; AES_KEY_SIZE]) -> Self {
        Self {
            key_id: key_id.into(),
            key,
        }
    }

    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    pub fn key(&self) -> &[u8; AES_KEY_SIZE] {
        &self.key
    }

    /// Parses an `<EncryptedKey>` / `<CipherData>` block for cipher value / key metadata.
    pub fn parse(
        &mut self,
        reader: &mut XmlReader,
        node: &str,
        node_type: XmlNodeType,
    ) -> VlcResult<()> {
        if node_type != XmlNodeType::StartElem {
            return Err(VlcError::InvalidArg("expected StartElem for AesKey".into()));
        }

        loop {
            let (ty, name) = XmlFile::read_next_node(reader)?;
            match ty {
                XmlNodeType::StartElem => {
                    if name == "KeyId" {
                        self.key_id = XmlFile::read_end_node(reader, &name, ty)?;
                    } else if name == "CipherValue" {
                        let b64 = XmlFile::read_end_node(reader, &name, ty)?;
                        let decoded = decode_base64(&b64)?;
                        if decoded.len() >= AES_KEY_SIZE {
                            let start = decoded.len() - AES_KEY_SIZE;
                            self.key.copy_from_slice(&decoded[start..]);
                        }
                    }
                }
                XmlNodeType::EndElem if name == node => return Ok(()),
                XmlNodeType::None => return Err(VlcError::Eof),
                _ => {}
            }
        }
    }
}

/// ASN.1 TLV header metadata parsed by [`RsaKey::parse_tag`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TagInfo {
    /// ASN.1 object class (0 = Universal, 1 = Application, 2 = Context, 3 = Private).
    pub class_: i32,
    /// Tag number.
    pub tag: u64,
    /// Payload length in bytes.
    pub length: u64,
    /// Header length in bytes (tag + length octets).
    pub nhdr: i32,
    /// Indefinite-length encoding flag.
    pub ndef: bool,
    /// Constructed object flag.
    pub cons: bool,
}

/// RSA private key reader supporting PEM and ASN.1 DER (`RSAKey`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RsaKey {
    path: String,
    priv_key_der: Vec<u8>,
}

impl RsaKey {
    /// ASN.1 Universal INTEGER tag.
    pub const TAG_INTEGER: u64 = 2;
    /// ASN.1 Universal SEQUENCE tag.
    pub const TAG_SEQUENCE: u64 = 16;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_path(&mut self, path: impl Into<String>) {
        self.path = path.into();
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn priv_key_der(&self) -> &[u8] {
        &self.priv_key_der
    }

    /// Reads and validates a PEM-encoded RSA private key from `self.path` (`RSAKey::readPEM`).
    pub fn read_pem(&mut self) -> VlcResult<()> {
        let pem = std::fs::read_to_string(&self.path)
            .map_err(|e| VlcError::Io(format!("failed to read PEM {}: {e}", self.path)))?;
        self.read_pem_str(&pem)
    }

    /// Decodes PEM armor from `pem_text` and validates the inner DER payload.
    pub fn read_pem_str(&mut self, pem_text: &str) -> VlcResult<()> {
        let mut in_body = false;
        let mut b64 = String::new();
        for line in pem_text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("-----BEGIN ") && trimmed.ends_with("-----") {
                in_body = true;
                continue;
            }
            if in_body && trimmed.starts_with("-----END ") && trimmed.ends_with("-----") {
                break;
            }
            if in_body {
                b64.push_str(trimmed);
            }
        }
        if b64.is_empty() {
            return Err(VlcError::InvalidArg("empty or missing PEM body".into()));
        }
        let der = decode_base64(&b64)?;
        self.read_der(&der)
    }

    /// Validates an ASN.1 DER RSA private key buffer (`RSAKey::readDER`).
    pub fn read_der(&mut self, data_der: &[u8]) -> VlcResult<()> {
        let (ti, rest) = Self::parse_tag(data_der)?;
        if ti.tag != Self::TAG_SEQUENCE || !ti.cons {
            return Err(VlcError::InvalidArg(format!(
                "expected constructed ASN.1 SEQUENCE, got tag={} cons={}",
                ti.tag, ti.cons
            )));
        }
        if !ti.ndef && (rest.len() as u64) < ti.length {
            return Err(VlcError::InvalidArg("truncated ASN.1 DER SEQUENCE".into()));
        }
        self.priv_key_der = data_der.to_vec();
        Ok(())
    }

    /// Parses a single ASN.1 BER/DER tag-length header (`RSAKey::parseTag`),
    /// returning `(TagInfo, remaining_slice)`.
    pub fn parse_tag(buffer: &[u8]) -> VlcResult<(TagInfo, &[u8])> {
        if buffer.is_empty() {
            return Err(VlcError::InvalidArg("empty ASN.1 buffer".into()));
        }

        let mut pos = 0usize;
        let first = buffer[pos];
        pos += 1;

        let class_ = ((first & 0xC0) >> 6) as i32;
        let cons = (first & 0x20) != 0;
        let mut tag = (first & 0x1F) as u64;

        if tag == 0x1F {
            tag = 0;
            loop {
                if pos >= buffer.len() {
                    return Err(VlcError::InvalidArg("truncated ASN.1 high-tag-number".into()));
                }
                let b = buffer[pos];
                pos += 1;
                tag = (tag << 7) | ((b & 0x7F) as u64);
                if (b & 0x80) == 0 {
                    break;
                }
            }
        }

        if pos >= buffer.len() {
            return Err(VlcError::InvalidArg("missing ASN.1 length octet".into()));
        }

        let len_byte = buffer[pos];
        pos += 1;

        let (length, ndef) = if len_byte == 0x80 {
            (0u64, true)
        } else if (len_byte & 0x80) == 0 {
            (len_byte as u64, false)
        } else {
            let num_octets = (len_byte & 0x7F) as usize;
            if num_octets == 0 || num_octets > 8 || pos + num_octets > buffer.len() {
                return Err(VlcError::InvalidArg("invalid ASN.1 length encoding".into()));
            }
            let mut len = 0u64;
            for &b in &buffer[pos..pos + num_octets] {
                len = (len << 8) | (b as u64);
            }
            pos += num_octets;
            (len, false)
        };

        let ti = TagInfo {
            class_,
            tag,
            length,
            nhdr: pos as i32,
            ndef,
            cons,
        };
        Ok((ti, &buffer[pos..]))
    }
}

fn decode_base64(input: &str) -> VlcResult<Vec<u8>> {
    let mut vals = Vec::with_capacity(input.len());
    let mut pad = 0usize;
    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            pad += 1;
            vals.push(0u8);
            continue;
        }
        if pad > 0 {
            return Err(VlcError::InvalidArg("unexpected base64 data after padding".into()));
        }
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return Err(VlcError::InvalidArg(format!("invalid base64 byte: {b}"))),
        };
        vals.push(v);
    }

    if vals.len() % 4 != 0 || pad > 2 {
        return Err(VlcError::InvalidArg("invalid base64 length or padding".into()));
    }

    let mut out = Vec::with_capacity((vals.len() / 4) * 3);
    for (idx, chunk) in vals.chunks_exact(4).enumerate() {
        let is_last = (idx + 1) * 4 == vals.len();
        let n = ((chunk[0] as u32) << 18)
            | ((chunk[1] as u32) << 12)
            | ((chunk[2] as u32) << 6)
            | (chunk[3] as u32);
        out.push(((n >> 16) & 0xFF) as u8);
        if !is_last || pad < 2 {
            out.push(((n >> 8) & 0xFF) as u8);
        }
        if !is_last || pad == 0 {
            out.push((n & 0xFF) as u8);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_annotation_and_lookups() {
        let mut asset = Asset::new();
        asset.set_id("urn:uuid:1111");
        asset.set_annotation("First");
        asset.set_annotation("Second");
        asset.set_packing_list(true);
        assert_eq!(asset.annotation(), "First--Second");
        assert!(asset.is_packing_list());

        let assets = vec![asset];
        assert_eq!(
            AssetMap::get_asset_by_id(&assets, "urn:uuid:1111").map(|a| a.id()),
            Some("urn:uuid:1111")
        );
        assert!(AssetMap::get_asset_by_id(&assets, "urn:uuid:missing").is_none());

        let keys = vec![AesKey::with_parts("key-1", [0xAB; AES_KEY_SIZE])];
        let found = Asset::get_aes_key_by_id(&keys, "key-1").expect("key found");
        assert_eq!(found.key(), &[0xAB; AES_KEY_SIZE]);
    }

    #[test]
    fn info_reel_timing_and_reel_tracks() {
        let info = InfoReel::with_timing("reel1.mxf", 120, 240, 100, None).unwrap();
        assert_eq!(info.correction, 20);
        assert_eq!(info.absolute_end, 260);

        let mut reel = Reel::new();
        let mut pic = Asset::new();
        pic.set_id("pic-id");
        reel.set_track(TrackType::Picture, pic);
        assert_eq!(
            reel.get_track(TrackType::Picture).map(|a| a.id()),
            Some("pic-id")
        );
        assert!(reel.get_track(TrackType::Sound).is_none());
        assert!(reel.get_track(TrackType::Unknown).is_none());
    }

    #[test]
    fn xml_cpl_detection_and_asset_map_parse() {
        let cpl_xml = r#"<?xml version="1.0"?><CompositionPlaylist><Id>cpl-1</Id></CompositionPlaylist>"#;
        let mut xml_file = XmlFile::new("cpl.xml");
        xml_file.open_xml_str(cpl_xml).unwrap();
        assert!(xml_file.is_cpl().unwrap());

        let am_xml = r#"<AssetMap><AssetList><Asset><Id>a1</Id><PackingList>true</PackingList><ChunkList><Chunk><Path>video.mxf</Path><VolumeIndex>2</VolumeIndex><Offset>0</Offset><Length>512</Length></Chunk></ChunkList></Asset></AssetList></AssetMap>"#;
        let mut am = AssetMap::new("ASSETMAP.xml");
        am.xml.open_xml_str(am_xml).unwrap();
        am.parse().unwrap();
        assert_eq!(am.assets.len(), 1);
        assert_eq!(am.assets[0].id(), "a1");
        assert!(am.assets[0].is_packing_list());
        assert_eq!(am.assets[0].path(), "video.mxf");
        assert_eq!(am.assets[0].chunks()[0].vol_index(), 2);
        assert_eq!(am.assets[0].chunks()[0].length(), 512);
    }

    #[test]
    fn rsa_key_parse_tag_der_and_pem() {
        // DER SEQUENCE (0x30, len 3) containing INTEGER (0x02, len 1, val 0x05)
        let der = [0x30u8, 0x03, 0x02, 0x01, 0x05];
        let (ti, rest) = RsaKey::parse_tag(&der).unwrap();
        assert_eq!(ti.tag, RsaKey::TAG_SEQUENCE);
        assert!(ti.cons);
        assert_eq!(ti.length, 3);
        assert_eq!(ti.nhdr, 2);
        assert_eq!(rest, &[0x02, 0x01, 0x05]);

        let (inner, inner_rest) = RsaKey::parse_tag(rest).unwrap();
        assert_eq!(inner.tag, RsaKey::TAG_INTEGER);
        assert!(!inner.cons);
        assert_eq!(inner_rest, &[0x05]);

        // Base64 of [0x30, 0x03, 0x02, 0x01, 0x05] is "MAMCAQU="
        let pem = "-----BEGIN RSA PRIVATE KEY-----\nMAMCAQU=\n-----END RSA PRIVATE KEY-----\n";
        let mut rsa = RsaKey::new();
        rsa.read_pem_str(pem).unwrap();
        assert_eq!(rsa.priv_key_der(), &der);

        // Non-sequence tag must fail read_der
        assert!(rsa.read_der(&[0x02, 0x01, 0x05]).is_err());
    }

    #[test]
    fn cpl_pkl_and_kdm_parse_end_to_end() {
        let mut pic_asset = Asset::new();
        pic_asset.set_id("urn:uuid:pic-1");
        pic_asset.set_path("video.mxf");

        let mut cpl_asset = Asset::new();
        cpl_asset.set_id("urn:uuid:cpl-1");
        cpl_asset.set_path("cpl.xml");
        cpl_asset.set_type("text/xml");

        let mut assets = vec![pic_asset, cpl_asset];

        let pkl_xml = r#"<PackingList><Id>pkl-1</Id><AnnotationText>Main PKL</AnnotationText><AssetList><Asset><Id>urn:uuid:pic-1</Id><Hash>abc123</Hash><Size>4096</Size><Type>application/mxf</Type><OriginalFileName>orig_video.mxf</OriginalFileName></Asset></AssetList></PackingList>"#;
        let mut pkl = Pkl::new("PKL.xml", "/dcp");
        pkl.xml.open_xml_str(pkl_xml).unwrap();
        pkl.parse_with_assets(&mut assets).unwrap();
        assert_eq!(pkl.id, "pkl-1");
        assert_eq!(assets[0].hash(), "abc123");
        assert_eq!(assets[0].size(), 4096);
        assert_eq!(assets[0].original_filename(), "orig_video.mxf");
        assert_eq!(pkl.find_cpls(&assets).unwrap(), 1);
        assert_eq!(pkl.get_cpl(0).unwrap().xml.path, "/dcp/cpl.xml");

        let cpl_xml = r#"<CompositionPlaylist><Id>cpl-1</Id><ContentTitleText>Feature</ContentTitleText><ContentKind>feature</ContentKind><ReelList><Reel><Id>reel-1</Id><AssetList><MainPicture><Id>urn:uuid:pic-1</Id><EditRate>24 1</EditRate><IntrinsicDuration>240</IntrinsicDuration><EntryPoint>10</EntryPoint><Duration>200</Duration><FrameRate>24 1</FrameRate><KeyId>urn:uuid:key-1</KeyId></MainPicture></AssetList></Reel></ReelList></CompositionPlaylist>"#;
        let mut cpl = Cpl::new("cpl.xml");
        cpl.xml.open_xml_str(cpl_xml).unwrap();
        cpl.parse_with_assets(&assets).unwrap();
        assert_eq!(cpl.id, "cpl-1");
        assert_eq!(cpl.content_title, "Feature");
        assert_eq!(cpl.get_reel_list().len(), 1);
        let pic = cpl.get_reel(0).unwrap().get_track(TrackType::Picture).unwrap();
        assert_eq!(pic.path(), "video.mxf");
        assert_eq!(pic.entry_point(), 10);
        assert_eq!(pic.duration(), 200);
        assert_eq!(pic.key_id(), "urn:uuid:key-1");

        // 16 zero bytes in base64 is "AAAAAAAAAAAAAAAAAAAAAA=="
        let kdm_xml = r#"<DCinemaSecurityMessage><AuthenticatedPrivate><EncryptedKey><KeyId>urn:uuid:key-1</KeyId><CipherData><CipherValue>AAAAAAAAAAAAAAAAAAAAAA==</CipherValue></CipherData></EncryptedKey></AuthenticatedPrivate></DCinemaSecurityMessage>"#;
        let mut kdm = Kdm::new("kdm.xml");
        kdm.xml.open_xml_str(kdm_xml).unwrap();
        kdm.parse().unwrap();
        assert_eq!(kdm.keys.len(), 1);
        assert_eq!(kdm.keys[0].key_id(), "urn:uuid:key-1");
        assert_eq!(kdm.keys[0].key(), &[0u8; AES_KEY_SIZE]);
    }
}
