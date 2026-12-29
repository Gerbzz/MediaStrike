//! Pure-Rust port of `videolan/vlc` header `include/vlc_stream_extractor.h`
//! (Stream Extractor & Stream Directory interfaces, MRL creation, and stream attachment).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `include/vlc_stream_extractor.h`
//!   (with MRL fragment and attachment semantics matching `src/input/stream_extractor.c`
//!   and `src/input/mrl_helpers.h`)
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::any::Any;
use std::fmt;
use std::fs::File;
use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module capability string for stream directory listing (`stream_directory_t`).
pub const STREAM_DIRECTORY_CAPABILITY: &str = "stream_directory";

/// Module capability string for single-entity stream extraction (`stream_extractor_t`).
pub const STREAM_EXTRACTOR_CAPABILITY: &str = "stream_extractor";

/// Standard VLC numeric return codes for C-compatible callers.
pub const VLC_SUCCESS: i32 = 0;
pub const VLC_EGENERIC: i32 = -1;
pub const VLC_ENOMEM: i32 = -12;

/// Stream control query identifiers (`enum stream_query_e` from `vlc_stream.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetMtime,
    GetPtsDelay,
    GetContentType,
    SetPauseState(bool),
    Custom(i32),
}

/// Typed response returned by [`Stream::control`] / [`StreamExtractor::control`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamQueryResult {
    Bool(bool),
    Size(u64),
    Mtime(u64),
    PtsDelay(VlcTick),
    Text(String),
    Ack,
}

/// Lightweight VLC object descriptor (`vlc_object_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObject {
    pub object_name: String,
    pub preparsing: bool,
    pub parent_name: Option<String>,
}

impl VlcObject {
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            preparsing: false,
            parent_name: None,
        }
    }

    pub fn with_parent(object_name: impl Into<String>, parent: Option<&VlcObject>) -> Self {
        Self {
            object_name: object_name.into(),
            preparsing: parent.is_some_and(|p| p.preparsing),
            parent_name: parent.map(|p| p.object_name.clone()),
        }
    }
}

#[allow(non_camel_case_types)]
pub type vlc_object_t = VlcObject;

/// Entry type for items discovered via [`StreamDirectory::readdir`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Tree node representing an entry listed by a stream directory (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemNode {
    pub name: String,
    pub mrl: String,
    pub item_type: InputItemType,
    pub size: Option<u64>,
    pub meta: VlcMeta,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(name: impl Into<String>, mrl: impl Into<String>, item_type: InputItemType) -> Self {
        Self {
            name: name.into(),
            mrl: mrl.into(),
            item_type,
            size: None,
            meta: VlcMeta::new(),
            children: Vec::new(),
        }
    }

    pub fn root(mrl: impl Into<String>) -> Self {
        Self::new("", mrl, InputItemType::Node)
    }

    pub fn add_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

#[allow(non_camel_case_types)]
pub type input_item_node_t = InputItemNode;

/// Callback signatures for `stream_t`.
pub type StreamReadFn = fn(&mut Stream, &mut [u8]) -> VlcResult<usize>;
pub type StreamBlockFn = fn(&mut Stream, &mut bool) -> VlcResult<Option<VlcFrame>>;
pub type StreamSeekFn = fn(&mut Stream, u64) -> VlcResult<()>;
pub type StreamReadDirFn = fn(&mut Stream, &mut InputItemNode) -> VlcResult<()>;
pub type StreamControlFn = fn(&mut Stream, StreamQuery) -> VlcResult<StreamQueryResult>;

/// Readable / seekable / directory-listable VLC stream (`stream_t`).
pub struct Stream {
    pub obj: VlcObject,
    pub psz_url: Option<String>,
    pub pf_read: Option<StreamReadFn>,
    pub pf_block: Option<StreamBlockFn>,
    pub pf_seek: Option<StreamSeekFn>,
    pub pf_readdir: Option<StreamReadDirFn>,
    pub pf_control: Option<StreamControlFn>,
    pub source: Option<Box<Stream>>,
    pub p_sys: Option<Box<dyn Any + Send>>,
    pub offset: u64,
}

impl Default for Stream {
    fn default() -> Self {
        Self::new(None)
    }
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("obj", &self.obj)
            .field("psz_url", &self.psz_url)
            .field("offset", &self.offset)
            .field("has_read", &self.pf_read.is_some())
            .field("has_block", &self.pf_block.is_some())
            .field("has_seek", &self.pf_seek.is_some())
            .field("has_readdir", &self.pf_readdir.is_some())
            .field("has_control", &self.pf_control.is_some())
            .field("has_source", &self.source.is_some())
            .finish()
    }
}

#[allow(non_camel_case_types)]
pub type stream_t = Stream;

impl Stream {
    pub fn new(url: Option<String>) -> Self {
        Self {
            obj: VlcObject::new("stream"),
            psz_url: url,
            pf_read: None,
            pf_block: None,
            pf_seek: None,
            pf_readdir: None,
            pf_control: None,
            source: None,
            p_sys: None,
            offset: 0,
        }
    }

    /// Creates an in-memory seekable byte stream backed by `Cursor<Vec<u8>>`.
    pub fn from_bytes(url: impl Into<String>, data: Vec<u8>) -> Box<Self> {
        let mut s = Self::new(Some(url.into()));
        s.pf_read = Some(memory_stream_read);
        s.pf_seek = Some(memory_stream_seek);
        s.pf_control = Some(memory_stream_control);
        s.set_sys(Cursor::new(data));
        Box::new(s)
    }

    /// Creates a seekable read-only file stream backed by `std::fs::File`.
    pub fn from_file(url: impl Into<String>, file: File) -> Box<Self> {
        let mut s = Self::new(Some(url.into()));
        s.pf_read = Some(file_stream_read);
        s.pf_seek = Some(file_stream_seek);
        s.pf_control = Some(file_stream_control);
        s.set_sys(file);
        Box::new(s)
    }

    pub fn set_sys<T: Any + Send>(&mut self, state: T) {
        self.p_sys = Some(Box::new(state));
    }

    pub fn sys<T: Any + Send>(&self) -> Option<&T> {
        self.p_sys.as_deref()?.downcast_ref::<T>()
    }

    pub fn sys_mut<T: Any + Send>(&mut self) -> Option<&mut T> {
        self.p_sys.as_deref_mut()?.downcast_mut::<T>()
    }

    /// Reads bytes into `buf` using `pf_read`, or falls back to `pf_block` if only block mode is set.
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if let Some(read_fn) = self.pf_read {
            let n = read_fn(self, buf)?;
            self.offset = self.offset.saturating_add(n as u64);
            return Ok(n);
        }
        if let Some(block_fn) = self.pf_block {
            if buf.is_empty() {
                return Ok(0);
            }
            let mut eof = false;
            match block_fn(self, &mut eof)? {
                Some(frame) => {
                    let n = buf.len().min(frame.data.len());
                    buf[..n].copy_from_slice(&frame.data[..n]);
                    self.offset = self.offset.saturating_add(n as u64);
                    Ok(n)
                }
                None => Ok(0),
            }
        } else {
            Err(VlcError::Unsupported(
                "stream has neither pf_read nor pf_block".to_owned(),
            ))
        }
    }

    /// Reads all remaining bytes from the stream into a `Vec<u8>`.
    pub fn read_to_end(&mut self) -> VlcResult<Vec<u8>> {
        let mut out = Vec::new();
        if self.pf_read.is_some() {
            let mut chunk = [0u8; 4096];
            loop {
                let n = self.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                out.extend_from_slice(&chunk[..n]);
            }
            return Ok(out);
        }
        if self.pf_block.is_some() {
            loop {
                let mut eof = false;
                match self.read_block(&mut eof)? {
                    Some(frame) => out.extend_from_slice(&frame.data),
                    None => break,
                }
                if eof {
                    break;
                }
            }
            return Ok(out);
        }
        Err(VlcError::Unsupported(
            "stream has neither pf_read nor pf_block".to_owned(),
        ))
    }

    /// Reads one frame/block using `pf_block`.
    pub fn read_block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        let block_fn = self.pf_block.ok_or_else(|| {
            VlcError::Unsupported("stream does not implement pf_block".to_owned())
        })?;
        let block = block_fn(self, eof)?;
        if let Some(ref frame) = block {
            self.offset = self.offset.saturating_add(frame.data.len() as u64);
        }
        Ok(block)
    }

    /// Seeks to `offset` bytes from the start of the stream.
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let seek_fn = self.pf_seek.ok_or_else(|| {
            VlcError::Unsupported("stream does not implement pf_seek".to_owned())
        })?;
        seek_fn(self, offset)?;
        self.offset = offset;
        Ok(())
    }

    /// Populates `node` with entries listed by a stream directory.
    pub fn readdir(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
        let readdir_fn = self.pf_readdir.ok_or_else(|| {
            VlcError::Unsupported("stream does not implement pf_readdir".to_owned())
        })?;
        readdir_fn(self, node)
    }

    /// Issues a control query on the stream.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamQueryResult> {
        let ctrl_fn = self.pf_control.ok_or_else(|| {
            VlcError::Unsupported("stream does not implement pf_control".to_owned())
        })?;
        ctrl_fn(self, query)
    }
}

fn memory_stream_read(stream: &mut Stream, buf: &mut [u8]) -> VlcResult<usize> {
    let cursor = stream
        .sys_mut::<Cursor<Vec<u8>>>()
        .ok_or(VlcError::NoObj)?;
    cursor
        .read(buf)
        .map_err(|e| VlcError::Io(format!("memory stream read failed: {e}")))
}

fn memory_stream_seek(stream: &mut Stream, offset: u64) -> VlcResult<()> {
    let cursor = stream
        .sys_mut::<Cursor<Vec<u8>>>()
        .ok_or(VlcError::NoObj)?;
    cursor
        .seek(SeekFrom::Start(offset))
        .map(|_| ())
        .map_err(|e| VlcError::Io(format!("memory stream seek failed: {e}")))
}

fn memory_stream_control(stream: &mut Stream, query: StreamQuery) -> VlcResult<StreamQueryResult> {
    let cursor = stream.sys::<Cursor<Vec<u8>>>().ok_or(VlcError::NoObj)?;
    match query {
        StreamQuery::CanSeek | StreamQuery::CanFastSeek => Ok(StreamQueryResult::Bool(true)),
        StreamQuery::CanPause | StreamQuery::CanControlPace | StreamQuery::CanDownload => {
            Ok(StreamQueryResult::Bool(false))
        }
        StreamQuery::GetSize => Ok(StreamQueryResult::Size(cursor.get_ref().len() as u64)),
        StreamQuery::GetPtsDelay => Ok(StreamQueryResult::PtsDelay(0)),
        _ => Err(VlcError::Unsupported(format!(
            "unsupported memory stream query: {query:?}"
        ))),
    }
}

fn file_stream_read(stream: &mut Stream, buf: &mut [u8]) -> VlcResult<usize> {
    let file = stream.sys_mut::<File>().ok_or(VlcError::NoObj)?;
    file.read(buf)
        .map_err(|e| VlcError::Io(format!("file stream read failed: {e}")))
}

fn file_stream_seek(stream: &mut Stream, offset: u64) -> VlcResult<()> {
    let file = stream.sys_mut::<File>().ok_or(VlcError::NoObj)?;
    file.seek(SeekFrom::Start(offset))
        .map(|_| ())
        .map_err(|e| VlcError::Io(format!("file stream seek failed: {e}")))
}

fn file_stream_control(stream: &mut Stream, query: StreamQuery) -> VlcResult<StreamQueryResult> {
    let file = stream.sys::<File>().ok_or(VlcError::NoObj)?;
    match query {
        StreamQuery::CanSeek | StreamQuery::CanFastSeek => Ok(StreamQueryResult::Bool(true)),
        StreamQuery::CanPause | StreamQuery::CanControlPace | StreamQuery::CanDownload => {
            Ok(StreamQueryResult::Bool(false))
        }
        StreamQuery::GetSize => {
            let meta = file
                .metadata()
                .map_err(|e| VlcError::Io(format!("stat failed: {e}")))?;
            Ok(StreamQueryResult::Size(meta.len()))
        }
        StreamQuery::GetPtsDelay => Ok(StreamQueryResult::PtsDelay(0)),
        _ => Err(VlcError::Unsupported(format!(
            "unsupported file stream query: {query:?}"
        ))),
    }
}

/// Callback signatures for `stream_extractor_t`.
pub type ExtractorReadFn = fn(&mut StreamExtractor, &mut [u8]) -> VlcResult<usize>;
pub type ExtractorBlockFn = fn(&mut StreamExtractor, &mut bool) -> VlcResult<Option<VlcFrame>>;
pub type ExtractorSeekFn = fn(&mut StreamExtractor, u64) -> VlcResult<()>;
pub type ExtractorControlFn = fn(&mut StreamExtractor, StreamQuery) -> VlcResult<StreamQueryResult>;

/// Entity-extraction descriptor (`struct stream_extractor_t`).
///
/// Extracts data associated with one specific named entry (`identifier`) within
/// a `source` stream (for example, a file inside a compressed archive).
pub struct StreamExtractor {
    pub obj: VlcObject,
    pub pf_read: Option<ExtractorReadFn>,
    pub pf_block: Option<ExtractorBlockFn>,
    pub pf_seek: Option<ExtractorSeekFn>,
    pub pf_control: Option<ExtractorControlFn>,
    pub volumes: Vec<String>,
    pub identifier: String,
    pub source: Option<Box<Stream>>,
    pub p_sys: Option<Box<dyn Any + Send>>,
}

impl fmt::Debug for StreamExtractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamExtractor")
            .field("obj", &self.obj)
            .field("identifier", &self.identifier)
            .field("volumes", &self.volumes)
            .field("has_read", &self.pf_read.is_some())
            .field("has_block", &self.pf_block.is_some())
            .field("has_seek", &self.pf_seek.is_some())
            .field("has_control", &self.pf_control.is_some())
            .field("has_source", &self.source.is_some())
            .finish()
    }
}

#[allow(non_camel_case_types)]
pub type stream_extractor_t = StreamExtractor;

impl StreamExtractor {
    pub fn new(identifier: impl Into<String>, source: Box<Stream>) -> Self {
        Self {
            obj: VlcObject::new(STREAM_EXTRACTOR_CAPABILITY),
            pf_read: None,
            pf_block: None,
            pf_seek: None,
            pf_control: None,
            volumes: Vec::new(),
            identifier: identifier.into(),
            source: Some(source),
            p_sys: None,
        }
    }

    pub fn volumes_count(&self) -> usize {
        self.volumes.len()
    }

    pub fn set_sys<T: Any + Send>(&mut self, state: T) {
        self.p_sys = Some(Box::new(state));
    }

    pub fn sys<T: Any + Send>(&self) -> Option<&T> {
        self.p_sys.as_deref()?.downcast_ref::<T>()
    }

    pub fn sys_mut<T: Any + Send>(&mut self) -> Option<&mut T> {
        self.p_sys.as_deref_mut()?.downcast_mut::<T>()
    }

    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let f = self.pf_read.ok_or_else(|| {
            VlcError::Unsupported("stream_extractor does not implement pf_read".to_owned())
        })?;
        f(self, buf)
    }

    pub fn block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        let f = self.pf_block.ok_or_else(|| {
            VlcError::Unsupported("stream_extractor does not implement pf_block".to_owned())
        })?;
        f(self, eof)
    }

    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let f = self.pf_seek.ok_or_else(|| {
            VlcError::Unsupported("stream_extractor does not implement pf_seek".to_owned())
        })?;
        f(self, offset)
    }

    pub fn control(&mut self, request: StreamQuery) -> VlcResult<StreamQueryResult> {
        let f = self.pf_control.ok_or_else(|| {
            VlcError::Unsupported("stream_extractor does not implement pf_control".to_owned())
        })?;
        f(self, request)
    }
}

/// Callback signature for `stream_directory_t`.
pub type DirectoryReadDirFn = fn(&mut StreamDirectory, &mut InputItemNode) -> VlcResult<()>;

/// Stream-directory listing descriptor (`struct stream_directory_t`).
///
/// Lists the logical entries within a `source` stream (such as files inside an
/// archive) using `pf_readdir`.
pub struct StreamDirectory {
    pub obj: VlcObject,
    pub pf_readdir: Option<DirectoryReadDirFn>,
    pub volumes: Vec<String>,
    pub source: Option<Box<Stream>>,
    pub p_sys: Option<Box<dyn Any + Send>>,
}

impl fmt::Debug for StreamDirectory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamDirectory")
            .field("obj", &self.obj)
            .field("volumes", &self.volumes)
            .field("has_readdir", &self.pf_readdir.is_some())
            .field("has_source", &self.source.is_some())
            .finish()
    }
}

#[allow(non_camel_case_types)]
pub type stream_directory_t = StreamDirectory;

impl StreamDirectory {
    pub fn new(source: Box<Stream>) -> Self {
        Self {
            obj: VlcObject::new(STREAM_DIRECTORY_CAPABILITY),
            pf_readdir: None,
            volumes: Vec::new(),
            source: Some(source),
            p_sys: None,
        }
    }

    pub fn volumes_count(&self) -> usize {
        self.volumes.len()
    }

    pub fn set_sys<T: Any + Send>(&mut self, state: T) {
        self.p_sys = Some(Box::new(state));
    }

    pub fn sys<T: Any + Send>(&self) -> Option<&T> {
        self.p_sys.as_deref()?.downcast_ref::<T>()
    }

    pub fn sys_mut<T: Any + Send>(&mut self) -> Option<&mut T> {
        self.p_sys.as_deref_mut()?.downcast_mut::<T>()
    }

    pub fn readdir(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
        let f = self.pf_readdir.ok_or_else(|| {
            VlcError::Unsupported("stream_directory does not implement pf_readdir".to_owned())
        })?;
        f(self, node)
    }

    /// Convenience wrapper around [`vlc_stream_extractor_CreateMRL`].
    pub fn create_mrl(&self, subentry: &str, volumes: &[&str]) -> VlcResult<String> {
        vlc_stream_extractor_CreateMRL(self, subentry, volumes)
    }
}

/// Parsed MRL fragment components (`mrl_info` from `mrl_helpers.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MrlInfo {
    pub identifiers: Vec<String>,
    pub volumes: Vec<String>,
    pub extra: Option<String>,
}

/// Escapes a fragment identifier according to VLC's MRL specification
/// (`mrl_EscapeFragmentIdentifier` in `src/input/mrl_helpers.h`).
///
/// Unescaped characters are RFC 3986 fragment characters excluding `!` and `?`.
/// All other bytes (including `!`, `?`, `%`, spaces, and UTF-8 continuation bytes)
/// are percent-encoded as lowercase `%xx`.
pub fn escape_fragment_identifier(payload: &str) -> String {
    let mut out = String::with_capacity(payload.len());
    for &b in payload.as_bytes() {
        if is_unescaped_mrl_fragment_byte(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_lower(b >> 4));
            out.push(hex_lower(b & 0x0f));
        }
    }
    out
}

const fn is_unescaped_mrl_fragment_byte(b: u8) -> bool {
    matches!(
        b,
        b'a'..=b'z'
            | b'A'..=b'Z'
            | b'0'..=b'9'
            | b'-'
            | b'.'
            | b'_'
            | b'~'
            | b'$'
            | b'&'
            | b'\''
            | b'('
            | b')'
            | b'*'
            | b'+'
            | b','
            | b';'
            | b'='
            | b':'
            | b'@'
            | b'/'
    )
}

const fn hex_lower(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'a' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Percent-decodes an MRL fragment component (`vlc_uri_decode` semantics).
pub fn unescape_fragment_identifier(encoded: &str) -> VlcResult<String> {
    let bytes = encoded.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated percent-encoding in MRL fragment: '{encoded}'"
                )));
            }
            let hi = hex_val(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid percent-encoding in '{encoded}'"))
            })?;
            let lo = hex_val(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg(format!("invalid percent-encoding in '{encoded}'"))
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| {
        VlcError::InvalidArg(format!("decoded MRL fragment is not valid UTF-8: '{encoded}'"))
    })
}

/// Splits an MRL into `(base_url, optional_fragment_without_hash)`.
pub fn split_mrl(mrl: &str) -> (&str, Option<&str>) {
    match mrl.find('#') {
        Some(idx) => (&mrl[..idx], Some(&mrl[idx + 1..])),
        None => (mrl, None),
    }
}

/// Parses an MRL anchor fragment (`!/id...` / `!+vol...` / `?extra`) into [`MrlInfo`],
/// matching `mrl_FragmentSplit`.
pub fn parse_mrl_fragment(payload: &str) -> VlcResult<MrlInfo> {
    let mut info = MrlInfo::default();
    let mut rest = payload;

    while let Some(after) = rest.strip_prefix("!/") {
        let len = after.find(['!', '?']).unwrap_or(after.len());
        let decoded = unescape_fragment_identifier(&after[..len])?;
        info.identifiers.push(decoded);
        rest = &after[len..];
    }

    while let Some(after) = rest.strip_prefix("!+") {
        let len = after.find(['!', '?']).unwrap_or(after.len());
        let decoded = unescape_fragment_identifier(&after[..len])?;
        info.volumes.push(decoded);
        rest = &after[len..];
    }

    if !rest.is_empty() {
        if rest.starts_with('!') {
            return Err(VlcError::InvalidArg(format!(
                "malformed MRL fragment directive near '{rest}'"
            )));
        }
        if let Some(after_q) = rest.strip_prefix('?') {
            if !info.identifiers.is_empty() {
                rest = after_q;
            }
        }
        info.extra = Some(rest.to_owned());
    }

    Ok(info)
}

/// Creates a relative MRL referring to `subentry` within `base` (`StreamExtractorCreateMRL`).
pub fn create_extractor_mrl(base: &str, subentry: &str, volumes: &[&str]) -> VlcResult<String> {
    if base.is_empty() {
        return Err(VlcError::InvalidArg("base MRL must not be empty".to_owned()));
    }
    let escaped = escape_fragment_identifier(subentry);
    let mut out = String::with_capacity(base.len() + escaped.len() + 8);
    out.push_str(base);
    if !base.contains('#') {
        out.push('#');
    }
    out.push_str("!/");
    out.push_str(&escaped);
    for vol in volumes {
        out.push_str("!+");
        out.push_str(vol);
    }
    Ok(out)
}

/// Port of `vlc_stream_extractor_CreateMRL(stream_directory_t *extractor, char const *subentry, char const **volumes, size_t volumes_count)`.
///
/// Generates an MRL that refers to `subentry` within `extractor`'s source stream.
/// Normally invoked inside `pf_readdir` to populate the virtual MRL of listed entries.
#[allow(non_snake_case)]
pub fn vlc_stream_extractor_CreateMRL(
    extractor: &StreamDirectory,
    subentry: &str,
    volumes: &[&str],
) -> VlcResult<String> {
    let base = extractor
        .source
        .as_ref()
        .and_then(|s| s.psz_url.as_deref())
        .ok_or_else(|| {
            VlcError::InvalidArg("stream_directory source stream has no psz_url".to_owned())
        })?;
    create_extractor_mrl(base, subentry, volumes)
}

/// Opener callback signature for a registered `"stream_extractor"` module.
pub type ExtractorOpenFn = fn(&mut StreamExtractor) -> VlcResult<()>;

/// Opener callback signature for a registered `"stream_directory"` module.
pub type DirectoryOpenFn = fn(&mut StreamDirectory) -> VlcResult<()>;

/// Descriptor for a `stream_extractor` module.
#[derive(Copy, Clone)]
pub struct StreamExtractorModule {
    pub name: &'static str,
    pub priority: i32,
    pub open: ExtractorOpenFn,
}

impl fmt::Debug for StreamExtractorModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamExtractorModule")
            .field("name", &self.name)
            .field("priority", &self.priority)
            .finish()
    }
}

/// Descriptor for a `stream_directory` module.
#[derive(Copy, Clone)]
pub struct StreamDirectoryModule {
    pub name: &'static str,
    pub priority: i32,
    pub open: DirectoryOpenFn,
}

impl fmt::Debug for StreamDirectoryModule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamDirectoryModule")
            .field("name", &self.name)
            .field("priority", &self.priority)
            .finish()
    }
}

/// Registry of `stream_extractor` and `stream_directory` modules for probing and MRL opening.
#[derive(Debug, Default, Clone)]
pub struct StreamExtractorRegistry {
    extractors: Vec<StreamExtractorModule>,
    directories: Vec<StreamDirectoryModule>,
}

impl StreamExtractorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_extractor(&mut self, module: StreamExtractorModule) {
        self.extractors.push(module);
        self.extractors.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    pub fn register_directory(&mut self, module: StreamDirectoryModule) {
        self.directories.push(module);
        self.directories.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    pub fn extractors(&self) -> &[StreamExtractorModule] {
        &self.extractors
    }

    pub fn directories(&self) -> &[StreamDirectoryModule] {
        &self.directories
    }

    /// Probes and attaches a matching `"stream_extractor"` module to `source`.
    /// On failure, `source` is left untouched.
    pub fn attach_extractor(
        &self,
        source: &mut Box<Stream>,
        identifier: &str,
        module_name: Option<&str>,
        volumes: &[&str],
    ) -> VlcResult<()> {
        let candidates: Vec<&StreamExtractorModule> = match module_name {
            Some(name) => self.extractors.iter().filter(|m| m.name == name).collect(),
            None => self.extractors.iter().collect(),
        };
        if candidates.is_empty() {
            return Err(VlcError::NotFound(match module_name {
                Some(name) => format!("stream_extractor module '{name}' not found"),
                None => "no stream_extractor modules registered".to_owned(),
            }));
        }

        let original = std::mem::take(source);
        let mut extractor = StreamExtractor::new(identifier, original);
        extractor.volumes = volumes.iter().map(|&v| v.to_owned()).collect();

        for module in candidates {
            match (module.open)(&mut extractor) {
                Ok(()) => match wrap_stream_extractor(extractor) {
                    Ok(wrapped) => {
                        *source = wrapped;
                        return Ok(());
                    }
                    Err((err, recovered)) => {
                        if let Some(orig) = recovered.source {
                            *source = orig;
                        }
                        return Err(err);
                    }
                },
                Err(_) => {
                    // Reset per-attempt callbacks/state before probing next candidate.
                    extractor.pf_read = None;
                    extractor.pf_block = None;
                    extractor.pf_seek = None;
                    extractor.pf_control = None;
                    extractor.p_sys = None;
                }
            }
        }

        if let Some(orig) = extractor.source {
            *source = orig;
        }
        Err(VlcError::NotFound(format!(
            "no stream_extractor could extract '{identifier}'"
        )))
    }

    /// Probes and attaches a matching `"stream_directory"` module to `source`.
    /// On failure, `source` is left untouched.
    pub fn attach_directory(
        &self,
        source: &mut Box<Stream>,
        module_name: Option<&str>,
        volumes: &[&str],
    ) -> VlcResult<()> {
        let candidates: Vec<&StreamDirectoryModule> = match module_name {
            Some(name) => self.directories.iter().filter(|m| m.name == name).collect(),
            None => self.directories.iter().collect(),
        };
        if candidates.is_empty() {
            return Err(VlcError::NotFound(match module_name {
                Some(name) => format!("stream_directory module '{name}' not found"),
                None => "no stream_directory modules registered".to_owned(),
            }));
        }

        let original = std::mem::take(source);
        let mut directory = StreamDirectory::new(original);
        directory.volumes = volumes.iter().map(|&v| v.to_owned()).collect();

        for module in candidates {
            match (module.open)(&mut directory) {
                Ok(()) => match wrap_stream_directory(directory) {
                    Ok(wrapped) => {
                        *source = wrapped;
                        return Ok(());
                    }
                    Err((err, recovered)) => {
                        if let Some(orig) = recovered.source {
                            *source = orig;
                        }
                        return Err(err);
                    }
                },
                Err(_) => {
                    directory.pf_readdir = None;
                    directory.p_sys = None;
                }
            }
        }

        if let Some(orig) = directory.source {
            *source = orig;
        }
        Err(VlcError::NotFound(
            "no stream_directory module could open source stream".to_owned(),
        ))
    }

    /// Attaches a chain of extractors parsed from an MRL fragment (`stream_extractor_AttachParsed`).
    pub fn attach_parsed(&self, source: &mut Box<Stream>, mrli: &MrlInfo) -> VlcResult<()> {
        let vol_refs: Vec<&str> = mrli.volumes.iter().map(String::as_str).collect();
        for id in &mrli.identifiers {
            self.attach_extractor(source, id, None, &vol_refs)?;
        }
        Ok(())
    }

    /// Opens an MRL using `base_opener` for the base URL and attaches any `#!/...` extractors.
    pub fn new_mrl_with_opener<F>(
        &self,
        obj: Option<&VlcObject>,
        mrl: &str,
        base_opener: F,
    ) -> VlcResult<Box<Stream>>
    where
        F: FnOnce(Option<&VlcObject>, &str) -> VlcResult<Box<Stream>>,
    {
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg("MRL must not be empty".to_owned()));
        }
        let (base, fragment) = split_mrl(mrl);
        let mut stream = base_opener(obj, base)?;
        if stream.psz_url.is_none() {
            stream.psz_url = Some(base.to_owned());
        }

        if let Some(frag) = fragment {
            if frag.starts_with("!/") || frag.starts_with("!+") {
                let mrli = parse_mrl_fragment(frag)?;
                if !mrli.identifiers.is_empty() {
                    self.attach_parsed(&mut stream, &mrli)?;
                }
            }
        }

        Ok(stream)
    }
}

fn wrap_stream_extractor(extractor: StreamExtractor) -> Result<Box<Stream>, (VlcError, StreamExtractor)> {
    if extractor.pf_read.is_none() && extractor.pf_block.is_none() {
        return Err((
            VlcError::InvalidArg(
                "stream_extractor must set either pf_read or pf_block".to_owned(),
            ),
            extractor,
        ));
    }

    let base_url = match extractor
        .source
        .as_ref()
        .and_then(|s| s.psz_url.as_deref())
    {
        Some(url) if !url.is_empty() => url,
        _ => {
            return Err((
                VlcError::InvalidArg("extractor source stream has no psz_url".to_owned()),
                extractor,
            ))
        }
    };

    let vol_refs: Vec<&str> = extractor.volumes.iter().map(String::as_str).collect();
    let wrapped_url = match create_extractor_mrl(base_url, &extractor.identifier, &vol_refs) {
        Ok(u) => u,
        Err(e) => return Err((e, extractor)),
    };

    let mut wrapper = Stream::new(Some(wrapped_url));
    wrapper.obj = VlcObject::with_parent("stream_extractor_wrapper", Some(&extractor.obj));
    if extractor.pf_read.is_some() {
        wrapper.pf_read = Some(se_stream_read);
    } else {
        wrapper.pf_block = Some(se_stream_block);
    }
    if extractor.pf_seek.is_some() {
        wrapper.pf_seek = Some(se_stream_seek);
    }
    if extractor.pf_control.is_some() {
        wrapper.pf_control = Some(se_stream_control);
    }
    wrapper.set_sys(extractor);
    Ok(Box::new(wrapper))
}

fn wrap_stream_directory(directory: StreamDirectory) -> Result<Box<Stream>, (VlcError, StreamDirectory)> {
    if directory.pf_readdir.is_none() {
        return Err((
            VlcError::InvalidArg("stream_directory must set pf_readdir".to_owned()),
            directory,
        ));
    }

    let base_url = directory
        .source
        .as_ref()
        .and_then(|s| s.psz_url.clone())
        .ok_or_else(|| {
            VlcError::InvalidArg("directory source stream has no psz_url".to_owned())
        });

    let base_url = match base_url {
        Ok(u) => u,
        Err(e) => return Err((e, directory)),
    };

    let mut wrapper = Stream::new(Some(base_url));
    wrapper.obj = VlcObject::with_parent("stream_directory_wrapper", Some(&directory.obj));
    wrapper.pf_readdir = Some(se_stream_readdir);
    wrapper.pf_control = Some(se_dir_control);
    wrapper.set_sys(directory);
    Ok(Box::new(wrapper))
}

fn se_stream_read(stream: &mut Stream, buf: &mut [u8]) -> VlcResult<usize> {
    let extractor = stream.sys_mut::<StreamExtractor>().ok_or(VlcError::NoObj)?;
    extractor.read(buf)
}

fn se_stream_block(stream: &mut Stream, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
    let extractor = stream.sys_mut::<StreamExtractor>().ok_or(VlcError::NoObj)?;
    extractor.block(eof)
}

fn se_stream_seek(stream: &mut Stream, offset: u64) -> VlcResult<()> {
    let extractor = stream.sys_mut::<StreamExtractor>().ok_or(VlcError::NoObj)?;
    extractor.seek(offset)
}

fn se_stream_control(stream: &mut Stream, req: StreamQuery) -> VlcResult<StreamQueryResult> {
    let extractor = stream.sys_mut::<StreamExtractor>().ok_or(VlcError::NoObj)?;
    extractor.control(req)
}

fn se_stream_readdir(stream: &mut Stream, node: &mut InputItemNode) -> VlcResult<()> {
    let directory = stream.sys_mut::<StreamDirectory>().ok_or(VlcError::NoObj)?;
    directory.readdir(node)
}

fn se_dir_control(_stream: &mut Stream, _req: StreamQuery) -> VlcResult<StreamQueryResult> {
    Err(VlcError::Generic(
        "stream_directory does not support control queries".to_owned(),
    ))
}

/// Attaches a stream extractor directly using an explicit `open` callback (bypassing registry probing).
/// On failure, `source` is left untouched.
pub fn attach_stream_extractor_with_opener(
    source: &mut Box<Stream>,
    identifier: &str,
    volumes: &[&str],
    open: ExtractorOpenFn,
) -> VlcResult<()> {
    let mut reg = StreamExtractorRegistry::new();
    reg.register_extractor(StreamExtractorModule {
        name: "inline_extractor",
        priority: 0,
        open,
    });
    reg.attach_extractor(source, identifier, None, volumes)
}

/// Attaches a stream directory directly using an explicit `open` callback (bypassing registry probing).
/// On failure, `source` is left untouched.
pub fn attach_stream_directory_with_opener(
    source: &mut Box<Stream>,
    volumes: &[&str],
    open: DirectoryOpenFn,
) -> VlcResult<()> {
    let mut reg = StreamExtractorRegistry::new();
    reg.register_directory(StreamDirectoryModule {
        name: "inline_directory",
        priority: 0,
        open,
    });
    reg.attach_directory(source, None, volumes)
}

/// Port of `vlc_stream_extractor_Attach(stream_t** source, char const* identifier, char const* module_name, const char **volumes, size_t volumes_count)`.
///
/// Attaches an entity extractor (when `identifier` is `Some`) or stream directory
/// (when `identifier` is `None`) to `source` using `registry` (or an empty registry
/// when `None`). On failure, `source` is left untouched.
#[allow(non_snake_case)]
pub fn vlc_stream_extractor_Attach(
    source: &mut Box<Stream>,
    identifier: Option<&str>,
    module_name: Option<&str>,
    volumes: &[&str],
    registry: Option<&StreamExtractorRegistry>,
) -> VlcResult<()> {
    let empty = StreamExtractorRegistry::new();
    let reg = registry.unwrap_or(&empty);
    match identifier {
        Some(id) => reg.attach_extractor(source, id, module_name, volumes),
        None => reg.attach_directory(source, module_name, volumes),
    }
}

/// Port of `vlc_stream_directory_Attach(stream_t** source, char const* module_name, const char **volumes, size_t volumes_count)`.
///
/// Attaches a stream directory to `source`. On failure, `source` is left untouched.
#[allow(non_snake_case)]
pub fn vlc_stream_directory_Attach(
    source: &mut Box<Stream>,
    module_name: Option<&str>,
    volumes: &[&str],
    registry: Option<&StreamExtractorRegistry>,
) -> VlcResult<()> {
    let empty = StreamExtractorRegistry::new();
    let reg = registry.unwrap_or(&empty);
    reg.attach_directory(source, module_name, volumes)
}

/// Port of `vlc_stream_NewMRL(vlc_object_t *obj, const char *mrl)`.
///
/// Opens a `Stream` for `mrl` (built-in support for `file://` MRLs, plus optional
/// `#!/"..."` stream-extractor attachment when a `registry` is supplied).
#[allow(non_snake_case)]
pub fn vlc_stream_NewMRL(
    obj: Option<&VlcObject>,
    mrl: &str,
    registry: Option<&StreamExtractorRegistry>,
) -> VlcResult<Box<Stream>> {
    let empty = StreamExtractorRegistry::new();
    let reg = registry.unwrap_or(&empty);
    reg.new_mrl_with_opener(obj, mrl, open_builtin_base_stream)
}

fn open_builtin_base_stream(obj: Option<&VlcObject>, base: &str) -> VlcResult<Box<Stream>> {
    let scheme_end = base.find("://").ok_or_else(|| {
        VlcError::InvalidArg(format!("MRL missing scheme separator '://': '{base}'"))
    })?;
    let scheme = &base[..scheme_end];
    if !scheme.eq_ignore_ascii_case("file") {
        return Err(VlcError::NotFound(format!(
            "no built-in stream opener for scheme '{scheme}'"
        )));
    }

    let rest = &base[scheme_end + 3..];
    let raw_path = if let Some(after_host) = rest.strip_prefix("localhost/") {
        format!("/{after_host}")
    } else {
        rest.to_owned()
    };

    let decoded = unescape_fragment_identifier(&raw_path)?;
    // Strip leading slash on Windows drive paths like `/C:/foo`.
    let local_path = if decoded.len() >= 3
        && decoded.as_bytes()[0] == b'/'
        && decoded.as_bytes()[1].is_ascii_alphabetic()
        && decoded.as_bytes()[2] == b':'
    {
        &decoded[1..]
    } else {
        decoded.as_str()
    };

    let file = File::open(local_path)
        .map_err(|e| VlcError::Io(format!("unable to open '{local_path}': {e}")))?;
    let mut stream = Stream::from_file(base, file);
    if let Some(parent) = obj {
        stream.obj = VlcObject::with_parent("stream", Some(parent));
    }
    Ok(stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[derive(Debug)]
    struct ArchiveEntry {
        name: &'static str,
        payload: &'static [u8],
    }

    const DEMO_ARCHIVE: &[ArchiveEntry] = &[
        ArchiveEntry {
            name: "dir/hello!.txt",
            payload: b"Hello from archive!",
        },
        ArchiveEntry {
            name: "meta/info?v=1.json",
            payload: b"{\"ok\":true}",
        },
    ];

    struct MemExtractorState {
        data: Vec<u8>,
        pos: usize,
    }

    fn demo_extractor_open(ext: &mut StreamExtractor) -> VlcResult<()> {
        let entry = DEMO_ARCHIVE
            .iter()
            .find(|e| e.name == ext.identifier)
            .ok_or_else(|| VlcError::NotFound(ext.identifier.clone()))?;

        // Verify source stream is accessible during open.
        let src = ext
            .source
            .as_mut()
            .ok_or_else(|| VlcError::InvalidArg("missing source".to_owned()))?;
        let _src_size = src.control(StreamQuery::GetSize)?;

        ext.set_sys(MemExtractorState {
            data: entry.payload.to_vec(),
            pos: 0,
        });
        ext.pf_read = Some(demo_ext_read);
        ext.pf_seek = Some(demo_ext_seek);
        ext.pf_control = Some(demo_ext_control);
        Ok(())
    }

    fn demo_ext_read(ext: &mut StreamExtractor, buf: &mut [u8]) -> VlcResult<usize> {
        let st = ext.sys_mut::<MemExtractorState>().ok_or(VlcError::NoObj)?;
        let avail = st.data.len().saturating_sub(st.pos);
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&st.data[st.pos..st.pos + n]);
        st.pos += n;
        Ok(n)
    }

    fn demo_ext_seek(ext: &mut StreamExtractor, offset: u64) -> VlcResult<()> {
        let st = ext.sys_mut::<MemExtractorState>().ok_or(VlcError::NoObj)?;
        let off = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".to_owned()))?;
        if off > st.data.len() {
            return Err(VlcError::InvalidArg("seek past end of entry".to_owned()));
        }
        st.pos = off;
        Ok(())
    }

    fn demo_ext_control(
        ext: &mut StreamExtractor,
        query: StreamQuery,
    ) -> VlcResult<StreamQueryResult> {
        let st = ext.sys::<MemExtractorState>().ok_or(VlcError::NoObj)?;
        match query {
            StreamQuery::CanSeek | StreamQuery::CanFastSeek => Ok(StreamQueryResult::Bool(true)),
            StreamQuery::GetSize => Ok(StreamQueryResult::Size(st.data.len() as u64)),
            _ => Err(VlcError::Unsupported("unsupported query".to_owned())),
        }
    }

    fn demo_directory_open(dir: &mut StreamDirectory) -> VlcResult<()> {
        dir.pf_readdir = Some(demo_dir_readdir);
        Ok(())
    }

    fn demo_dir_readdir(dir: &mut StreamDirectory, node: &mut InputItemNode) -> VlcResult<()> {
        let vol_refs: Vec<&str> = dir.volumes.iter().map(String::as_str).collect();
        for entry in DEMO_ARCHIVE {
            let mrl = vlc_stream_extractor_CreateMRL(dir, entry.name, &vol_refs)?;
            let mut child = InputItemNode::new(entry.name, mrl, InputItemType::File);
            child.size = Some(entry.payload.len() as u64);
            node.add_child(child);
        }
        Ok(())
    }

    #[test]
    fn mrl_escape_create_and_fragment_roundtrip() {
        let src = Stream::from_bytes("file:///archives/pack.zip", b"PK".to_vec());
        let mut dir = StreamDirectory::new(src);
        dir.volumes = vec!["part02.zip".to_owned()];

        let mrl = vlc_stream_extractor_CreateMRL(
            &dir,
            "dir/hello!.txt",
            &["part02.zip", "part03.zip"],
        )
        .unwrap();
        assert_eq!(
            mrl,
            "file:///archives/pack.zip#!/dir/hello%21.txt!+part02.zip!+part03.zip"
        );

        let (base, frag) = split_mrl(&mrl);
        assert_eq!(base, "file:///archives/pack.zip");
        let parsed = parse_mrl_fragment(frag.unwrap()).unwrap();
        assert_eq!(parsed.identifiers, vec!["dir/hello!.txt"]);
        assert_eq!(parsed.volumes, vec!["part02.zip", "part03.zip"]);
        assert_eq!(parsed.extra, None);

        // Chained nested extractor + `?extra` query parameter.
        let nested = parse_mrl_fragment("!/outer.tar!/inner%3fv%3d1.mkv?t=10").unwrap();
        assert_eq!(nested.identifiers, vec!["outer.tar", "inner?v=1.mkv"]);
        assert_eq!(nested.extra.as_deref(), Some("t=10"));
    }

    #[test]
    fn directory_and_extractor_attach_read_seek() {
        let mut reg = StreamExtractorRegistry::new();
        reg.register_directory(StreamDirectoryModule {
            name: "demo_dir",
            priority: 10,
            open: demo_directory_open,
        });
        reg.register_extractor(StreamExtractorModule {
            name: "demo_ext",
            priority: 10,
            open: demo_extractor_open,
        });

        let mut dir_stream = Stream::from_bytes("file:///tmp/demo.arc", b"ARC".to_vec());
        vlc_stream_directory_Attach(&mut dir_stream, Some("demo_dir"), &["vol2.arc"], Some(&reg))
            .unwrap();
        assert!(matches!(
            dir_stream.control(StreamQuery::CanSeek),
            Err(VlcError::Generic(_))
        ));

        let mut root = InputItemNode::root("file:///tmp/demo.arc");
        dir_stream.readdir(&mut root).unwrap();
        assert_eq!(root.children.len(), 2);
        assert_eq!(
            root.children[1].mrl,
            "file:///tmp/demo.arc#!/meta/info%3fv=1.json!+vol2.arc"
        );

        let mut ext_stream = Stream::from_bytes("file:///tmp/demo.arc", b"ARC".to_vec());
        vlc_stream_extractor_Attach(
            &mut ext_stream,
            Some("dir/hello!.txt"),
            Some("demo_ext"),
            &[],
            Some(&reg),
        )
        .unwrap();
        assert_eq!(
            ext_stream.psz_url.as_deref(),
            Some("file:///tmp/demo.arc#!/dir/hello%21.txt")
        );
        assert_eq!(
            ext_stream.control(StreamQuery::GetSize),
            Ok(StreamQueryResult::Size(19))
        );

        ext_stream.seek(11).unwrap();
        assert_eq!(ext_stream.read_to_end().unwrap(), b"archive!");
    }

    #[test]
    fn failed_attach_leaves_source_untouched() {
        let mut reg = StreamExtractorRegistry::new();
        reg.register_extractor(StreamExtractorModule {
            name: "demo_ext",
            priority: 10,
            open: demo_extractor_open,
        });

        let mut stream = Stream::from_bytes("file:///tmp/demo.arc", b"ORIGINAL_BYTES".to_vec());
        let err = vlc_stream_extractor_Attach(
            &mut stream,
            Some("missing_entry.bin"),
            None,
            &[],
            Some(&reg),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
        assert_eq!(stream.psz_url.as_deref(), Some("file:///tmp/demo.arc"));
        assert_eq!(stream.read_to_end().unwrap(), b"ORIGINAL_BYTES");
    }

    #[test]
    fn new_mrl_opens_file_and_attaches_extractor_from_fragment() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp_path = std::env::temp_dir().join(format!("vlc_stream_ext_test_{nanos}.bin"));
        {
            let mut f = File::create(&tmp_path).unwrap();
            f.write_all(b"ARCHIVE-HEADER").unwrap();
        }

        let norm = tmp_path.to_string_lossy().replace('\\', "/");
        let base_mrl = if norm.starts_with('/') {
            format!("file://{norm}")
        } else {
            format!("file:///{norm}")
        };
        let entry_mrl = format!("{base_mrl}#!/meta/info%3fv%3d1.json");

        let mut reg = StreamExtractorRegistry::new();
        reg.register_extractor(StreamExtractorModule {
            name: "demo_ext",
            priority: 10,
            open: demo_extractor_open,
        });

        let obj = VlcObject::new("test_player");
        let mut raw = vlc_stream_NewMRL(Some(&obj), &base_mrl, None).unwrap();
        assert_eq!(raw.read_to_end().unwrap(), b"ARCHIVE-HEADER");

        let mut extracted = vlc_stream_NewMRL(Some(&obj), &entry_mrl, Some(&reg)).unwrap();
        assert_eq!(extracted.read_to_end().unwrap(), b"{\"ok\":true}");

        drop(raw);
        drop(extracted);
        let _ = std::fs::remove_file(&tmp_path);
    }
}
