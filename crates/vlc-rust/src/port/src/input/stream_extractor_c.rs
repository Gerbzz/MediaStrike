//! Pure-Rust port of `videolan/vlc` `src/input/stream_extractor.c`.
//!
//! Upstream provenance:
//! - File: `src/input/stream_extractor.c` (alongside companion declarations in
//!   `include/vlc_stream_extractor.h` and `src/input/mrl_helpers.h`)
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Provides stream-extractor and stream-directory attachment over an underlying
//! [`Stream`], MRL fragment escaping/splitting (`!/` identifiers, `!+` volumes),
//! wrapper filter-chain attachment (`"prefetch,cache"`), and deterministic
//! resource cleanup.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Module capability string for entity stream extractors (`"stream_extractor"`).
pub const CAPABILITY_STREAM_EXTRACTOR: &str = "stream_extractor";

/// Module capability string for stream directories (`"stream_directory"`).
pub const CAPABILITY_STREAM_DIRECTORY: &str = "stream_directory";

/// Default filter chain applied around a newly attached wrapper stream
/// (`stream_FilterChainNew(priv->wrapper, "prefetch,cache")`).
pub const DEFAULT_FILTER_CHAIN: &str = "prefetch,cache";

/// MRL fragment delimiter introducing a sub-entry identifier (`"!/"`).
pub const MRL_FRAGMENT_PREFIX: &str = "!/";

/// MRL fragment delimiter introducing an additional volume MRL (`"!+"`).
pub const MRL_VOLUME_PREFIX: &str = "!+";

/// Returns `true` if `byte` is permitted unescaped inside an RFC 3986 fragment
/// excluding `'!'` and `'?'`, matching `mrl_EscapeFragmentIdentifier` in
/// `src/input/mrl_helpers.h`.
#[inline]
fn is_unescaped_mrl_fragment_byte(byte: u8) -> bool {
    if byte == b'!' || byte == b'?' {
        return false;
    }
    matches!(
        byte,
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

/// Escapes a fragment identifier for use within an MRL
/// (`mrl_EscapeFragmentIdentifier`).
pub fn mrl_escape_fragment_identifier(payload: &str) -> String {
    let mut out = String::with_capacity(payload.len());
    for &b in payload.as_bytes() {
        if is_unescaped_mrl_fragment_byte(b) {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0f;
            let lo = b & 0x0f;
            out.push(char::from_digit(hi as u32, 16).unwrap_or('0'));
            out.push(char::from_digit(lo as u32, 16).unwrap_or('0'));
        }
    }
    out
}

/// Percent-decodes a single MRL fragment component (`vlc_uri_decode`), rejecting
/// invalid percent-escapes or embedded NUL bytes (`%00`).
fn decode_uri_component(input: &str) -> VlcResult<String> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "truncated percent escape in MRL component: {input}"
                )));
            }
            let hi = (bytes[i + 1] as char)
                .to_digit(16)
                .ok_or_else(|| VlcError::InvalidArg(format!("invalid hex in MRL: {input}")))?;
            let lo = (bytes[i + 2] as char)
                .to_digit(16)
                .ok_or_else(|| VlcError::InvalidArg(format!("invalid hex in MRL: {input}")))?;
            let val = ((hi << 4) | lo) as u8;
            if val == 0 {
                return Err(VlcError::InvalidArg(
                    "embedded NUL byte in MRL component".to_owned(),
                ));
            }
            decoded.push(val);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in MRL component: {e}")))
}

/// Parsed MRL fragment metadata (`struct mrl_info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MrlInfo {
    /// Ordered list of nested `!/` sub-entry identifiers (decoded).
    pub identifiers: Vec<String>,
    /// Ordered list of `!+` additional volume MRLs (decoded).
    pub volumes: Vec<String>,
    /// Optional trailing query/extra fragment payload.
    pub extra: Option<String>,
}

impl MrlInfo {
    /// Creates an empty [`MrlInfo`] (`mrl_info_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears parsed identifiers, volumes, and extra data (`mrl_info_Clean`).
    pub fn clear(&mut self) {
        self.identifiers.clear();
        self.volumes.clear();
        self.extra = None;
    }
}

/// Splits an MRL fragment payload into nested `!/` identifiers, `!+` volumes,
/// and optional trailing extra data (`mrl_FragmentSplit`).
pub fn mrl_fragment_split(payload: &str) -> VlcResult<MrlInfo> {
    let mut info = MrlInfo::new();
    let mut rest = payload;

    while let Some(after_prefix) = rest.strip_prefix(MRL_FRAGMENT_PREFIX) {
        let len = after_prefix.find(['!', '?']).unwrap_or(after_prefix.len());
        let raw_id = &after_prefix[..len];
        info.identifiers.push(decode_uri_component(raw_id)?);
        rest = &after_prefix[len..];
    }

    while let Some(after_prefix) = rest.strip_prefix(MRL_VOLUME_PREFIX) {
        let len = after_prefix.find(['!', '?']).unwrap_or(after_prefix.len());
        let raw_vol = &after_prefix[..len];
        info.volumes.push(decode_uri_component(raw_vol)?);
        rest = &after_prefix[len..];
    }

    if !rest.is_empty() {
        if rest.starts_with('!') {
            return Err(VlcError::Generic(format!(
                "unexpected '!' directive in MRL fragment: {rest}"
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

/// Creates an MRL referring to `subentry` within `base` (`StreamExtractorCreateMRL`).
pub fn stream_extractor_create_mrl(base: &str, subentry: &str, volumes: &[&str]) -> String {
    let escaped = mrl_escape_fragment_identifier(subentry);
    let mut out = String::with_capacity(base.len() + escaped.len() + 8);
    out.push_str(base);
    if !base.contains('#') {
        out.push('#');
    }
    out.push_str(MRL_FRAGMENT_PREFIX);
    out.push_str(&escaped);
    for vol in volumes {
        out.push_str(MRL_VOLUME_PREFIX);
        out.push_str(vol);
    }
    out
}

/// Input item node kind for directory listings.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    File,
    Directory,
    Disc,
    Playlist,
    Node,
}

/// Child entry appended by [`StreamDirectoryModule::readdir`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemEntry {
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
}

/// Directory listing node passed to `pf_readdir` (`input_item_node_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemNode {
    pub children: Vec<InputItemEntry>,
}

impl InputItemNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append(&mut self, uri: impl Into<String>, name: impl Into<String>, item_type: InputItemType) {
        self.children.push(InputItemEntry {
            uri: uri.into(),
            name: name.into(),
            item_type,
        });
    }
}

/// Stream control requests matching VLC `stream_query_e` (`pf_control`).
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlRequest {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPosition,
    GetTitle,
    GetSeekpoint,
    GetContentType,
    GetTags,
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    Custom { request_id: i32, arg: VlcValue },
}

/// Reply returned from [`StreamControlRequest`].
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlReply {
    None,
    Bool(bool),
    Size(u64),
    Int(i64),
    String(String),
    Meta(VlcMeta),
    Value(VlcValue),
}

/// Context passed to a [`StreamExtractorModule`] (`stream_extractor_t` fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamExtractorContext {
    pub identifier: String,
    pub volumes: Vec<String>,
    pub source_url: String,
}

/// Context passed to a [`StreamDirectoryModule`] (`stream_directory_t` fields).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamDirectoryContext {
    pub volumes: Vec<String>,
    pub source_url: String,
}

impl StreamDirectoryContext {
    /// Creates a relative MRL for an entity inside this stream directory
    /// (`vlc_stream_extractor_CreateMRL`).
    pub fn create_mrl(&self, subentry: &str, volumes: &[&str]) -> String {
        stream_extractor_create_mrl(&self.source_url, subentry, volumes)
    }
}

/// Creates a relative MRL for an entity belonging to `directory`
/// (`vlc_stream_extractor_CreateMRL`).
pub fn vlc_stream_extractor_create_mrl(
    directory: &StreamDirectoryContext,
    subentry: &str,
    volumes: &[&str],
) -> String {
    stream_extractor_create_mrl(&directory.source_url, subentry, volumes)
}

/// Trait implemented by concrete stream-extractor modules (`stream_extractor_t`).
pub trait StreamExtractorModule: Send {
    /// Module name (for diagnostics/probing).
    fn module_name(&self) -> &str;

    /// Whether this module implements byte-oriented `pf_read` instead of `pf_block`.
    ///
    /// Mirrors `if (priv->extractor.pf_read) s->pf_read = se_StreamRead; else s->pf_block = se_StreamBlock;`.
    fn uses_read(&self) -> bool {
        true
    }

    /// Reads extracted bytes into `buf` (`pf_read`).
    fn read(
        &mut self,
        ctx: &StreamExtractorContext,
        source: &mut Stream,
        buf: &mut [u8],
    ) -> VlcResult<usize>;

    /// Reads the next extracted block/frame (`pf_block`).
    fn read_block(
        &mut self,
        _ctx: &StreamExtractorContext,
        _source: &mut Stream,
        eof: &mut bool,
    ) -> VlcResult<Option<VlcFrame>> {
        *eof = true;
        Err(VlcError::Unsupported(
            "stream extractor does not implement pf_block".to_owned(),
        ))
    }

    /// Seeks to byte `offset` within the extracted entity (`pf_seek`).
    fn seek(
        &mut self,
        ctx: &StreamExtractorContext,
        source: &mut Stream,
        offset: u64,
    ) -> VlcResult<()>;

    /// Handles stream control queries (`pf_control`).
    fn control(
        &mut self,
        ctx: &StreamExtractorContext,
        source: &mut Stream,
        req: StreamControlRequest,
    ) -> VlcResult<StreamControlReply>;

    /// Module cleanup callback invoked during `se_Release` (`module_unneed`).
    fn close(&mut self, _ctx: &StreamExtractorContext) {}
}

/// Trait implemented by concrete stream-directory modules (`stream_directory_t`).
pub trait StreamDirectoryModule: Send {
    /// Module name (for diagnostics/probing).
    fn module_name(&self) -> &str;

    /// Lists entries within the underlying archive/container stream (`pf_readdir`).
    fn readdir(
        &mut self,
        ctx: &StreamDirectoryContext,
        source: &mut Stream,
        node: &mut InputItemNode,
    ) -> VlcResult<()>;

    /// Module cleanup callback invoked during `se_Release` (`module_unneed`).
    fn close(&mut self, _ctx: &StreamDirectoryContext) {}
}

/// Base byte/block/directory stream trait representing an underlying `stream_t`.
pub trait RawStreamOps: Send {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    fn read_block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        let mut buf = [0u8; 4096];
        match self.read(&mut buf) {
            Ok(0) => {
                *eof = true;
                Ok(None)
            }
            Ok(n) => {
                *eof = false;
                Ok(Some(VlcFrame::new(buf[..n].to_vec())))
            }
            Err(VlcError::Eof) => {
                *eof = true;
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    fn readdir(&mut self, _node: &mut InputItemNode) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "raw stream does not support readdir".to_owned(),
        ))
    }

    fn control(&mut self, _req: StreamControlRequest) -> VlcResult<StreamControlReply> {
        Err(VlcError::Generic("control not implemented".to_owned()))
    }
}

/// Simple in-memory seekable byte stream useful for tests and buffered sources.
#[derive(Debug, Clone)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: usize,
}

impl MemoryStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn position(&self) -> usize {
        self.pos
    }
}

impl RawStreamOps for MemoryStream {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let avail = self.data.len() - self.pos;
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let target = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".to_owned()))?;
        if target > self.data.len() {
            return Err(VlcError::InvalidArg(format!(
                "seek offset {target} past end {}",
                self.data.len()
            )));
        }
        self.pos = target;
        Ok(())
    }

    fn control(&mut self, req: StreamControlRequest) -> VlcResult<StreamControlReply> {
        match req {
            StreamControlRequest::CanSeek | StreamControlRequest::CanFastSeek => {
                Ok(StreamControlReply::Bool(true))
            }
            StreamControlRequest::CanPause | StreamControlRequest::CanControlPace => {
                Ok(StreamControlReply::Bool(true))
            }
            StreamControlRequest::GetSize => Ok(StreamControlReply::Size(self.data.len() as u64)),
            StreamControlRequest::GetPosition => Ok(StreamControlReply::Size(self.pos as u64)),
            _ => Err(VlcError::Unsupported(
                "unsupported memory stream control".to_owned(),
            )),
        }
    }
}

/// Optional observer hook for verifying `pf_clean` / `se_Release` execution.
#[derive(Debug, Clone, Default)]
pub struct ReleaseTracker {
    released: Arc<AtomicBool>,
}

impl ReleaseTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_released(&self) {
        self.released.store(true, Ordering::SeqCst);
    }

    pub fn is_released(&self) -> bool {
        self.released.load(Ordering::SeqCst)
    }
}

/// Private state backing a wrapped stream-extractor or stream-directory
/// (`struct stream_extractor_private`).
struct StreamExtractorPrivate {
    role: ExtractorRole,
    source: Stream,
    module_name: String,
    cleaned: bool,
    tracker: Option<ReleaseTracker>,
}

enum ExtractorRole {
    Extractor {
        ctx: StreamExtractorContext,
        module: Box<dyn StreamExtractorModule>,
        uses_read: bool,
    },
    Directory {
        ctx: StreamDirectoryContext,
        module: Box<dyn StreamDirectoryModule>,
    },
}

impl StreamExtractorPrivate {
    /// Clean-up hook mirroring `se_CleanStreamExtractor`, `se_CleanStreamDirectory`,
    /// and `se_Release`.
    fn release(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        match &mut self.role {
            ExtractorRole::Extractor { ctx, module, .. } => {
                // Mirrors se_CleanStreamExtractor + module_unneed
                module.close(ctx);
                ctx.identifier.clear();
                ctx.volumes.clear();
            }
            ExtractorRole::Directory { ctx, module } => {
                // Mirrors se_CleanStreamDirectory + module_unneed
                module.close(ctx);
                ctx.volumes.clear();
            }
        }
        if let Some(tracker) = &self.tracker {
            tracker.mark_released();
        }
    }
}

impl Drop for StreamExtractorPrivate {
    fn drop(&mut self) {
        self.release();
    }
}

enum StreamBackend {
    Raw(Box<dyn RawStreamOps>),
    ExtractorPrivate(Box<StreamExtractorPrivate>),
    Detached,
}

/// Pure-Rust representation of `stream_t` capable of wrapping either a raw
/// source stream or an attached stream-extractor / stream-directory.
pub struct Stream {
    url: String,
    input_item: Option<String>,
    filter_chain: Vec<String>,
    backend: StreamBackend,
}

impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("url", &self.url)
            .field("input_item", &self.input_item)
            .field("filter_chain", &self.filter_chain)
            .finish()
    }
}

impl Stream {
    /// Creates a new raw `stream_t` with `url` and backing implementation.
    pub fn new(url: impl Into<String>, ops: Box<dyn RawStreamOps>) -> Self {
        Self {
            url: url.into(),
            input_item: None,
            filter_chain: Vec::new(),
            backend: StreamBackend::Raw(ops),
        }
    }

    fn new_detached() -> Self {
        Self {
            url: String::new(),
            input_item: None,
            filter_chain: Vec::new(),
            backend: StreamBackend::Detached,
        }
    }

    /// Returns the stream's `psz_url`.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Returns the optional associated `p_input_item` identifier.
    pub fn input_item(&self) -> Option<&str> {
        self.input_item.as_deref()
    }

    /// Associates an `input_item_t` label (`p_input_item`).
    pub fn set_input_item(&mut self, item: Option<String>) {
        self.input_item = item;
    }

    /// Returns the applied stream filter chain names (e.g. `["prefetch", "cache"]`).
    pub fn filter_chain(&self) -> &[String] {
        &self.filter_chain
    }

    /// Appends a colon/comma-separated filter chain (`stream_FilterChainNew`).
    pub fn apply_filter_chain(&mut self, list: &str) {
        for part in list.split([',', ':']).map(str::trim).filter(|s| !s.is_empty()) {
            self.filter_chain.push(part.to_owned());
        }
    }

    /// Returns the active module name if this stream wraps a stream-extractor or
    /// stream-directory.
    pub fn module_name(&self) -> Option<&str> {
        match &self.backend {
            StreamBackend::ExtractorPrivate(priv_data) => Some(&priv_data.module_name),
            _ => None,
        }
    }

    /// Returns `true` if this stream currently wraps a `stream_extractor`.
    pub fn is_extractor(&self) -> bool {
        matches!(
            &self.backend,
            StreamBackend::ExtractorPrivate(p)
                if matches!(p.role, ExtractorRole::Extractor { .. })
        )
    }

    /// Returns `true` if this stream currently wraps a `stream_directory`.
    pub fn is_directory(&self) -> bool {
        matches!(
            &self.backend,
            StreamBackend::ExtractorPrivate(p)
                if matches!(p.role, ExtractorRole::Directory { .. })
        )
    }

    /// Reads bytes from the stream (`se_StreamRead` / raw `pf_read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        match &mut self.backend {
            StreamBackend::Raw(raw) => raw.read(buf),
            StreamBackend::ExtractorPrivate(priv_data) => match &mut priv_data.role {
                ExtractorRole::Extractor {
                    ctx,
                    module,
                    uses_read,
                } => {
                    if *uses_read {
                        module.read(ctx, &mut priv_data.source, buf)
                    } else {
                        let mut eof = false;
                        match module.read_block(ctx, &mut priv_data.source, &mut eof)? {
                            Some(frame) => {
                                let n = frame.data.len().min(buf.len());
                                buf[..n].copy_from_slice(&frame.data[..n]);
                                Ok(n)
                            }
                            None => Ok(0),
                        }
                    }
                }
                ExtractorRole::Directory { .. } => Err(VlcError::Unsupported(
                    "cannot read bytes from a stream directory".to_owned(),
                )),
            },
            StreamBackend::Detached => Err(VlcError::NoObj),
        }
    }

    /// Reads a packet/frame block from the stream (`se_StreamBlock` / raw `pf_block`).
    pub fn read_block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        match &mut self.backend {
            StreamBackend::Raw(raw) => raw.read_block(eof),
            StreamBackend::ExtractorPrivate(priv_data) => match &mut priv_data.role {
                ExtractorRole::Extractor {
                    ctx,
                    module,
                    uses_read,
                } => {
                    if !*uses_read {
                        module.read_block(ctx, &mut priv_data.source, eof)
                    } else {
                        let mut buf = [0u8; 4096];
                        match module.read(ctx, &mut priv_data.source, &mut buf) {
                            Ok(0) => {
                                *eof = true;
                                Ok(None)
                            }
                            Ok(n) => {
                                *eof = false;
                                Ok(Some(VlcFrame::new(buf[..n].to_vec())))
                            }
                            Err(VlcError::Eof) => {
                                *eof = true;
                                Ok(None)
                            }
                            Err(e) => Err(e),
                        }
                    }
                }
                ExtractorRole::Directory { .. } => {
                    *eof = true;
                    Err(VlcError::Unsupported(
                        "cannot read blocks from a stream directory".to_owned(),
                    ))
                }
            },
            StreamBackend::Detached => {
                *eof = true;
                Err(VlcError::NoObj)
            }
        }
    }

    /// Seeks to `offset` in the stream (`se_StreamSeek`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        match &mut self.backend {
            StreamBackend::Raw(raw) => raw.seek(offset),
            StreamBackend::ExtractorPrivate(priv_data) => match &mut priv_data.role {
                ExtractorRole::Extractor { ctx, module, .. } => {
                    module.seek(ctx, &mut priv_data.source, offset)
                }
                ExtractorRole::Directory { .. } => Err(VlcError::Unsupported(
                    "cannot seek a stream directory".to_owned(),
                )),
            },
            StreamBackend::Detached => Err(VlcError::NoObj),
        }
    }

    /// Reads directory entries into `node` (`se_ReadDir`).
    pub fn readdir(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
        match &mut self.backend {
            StreamBackend::Raw(raw) => raw.readdir(node),
            StreamBackend::ExtractorPrivate(priv_data) => match &mut priv_data.role {
                ExtractorRole::Directory { ctx, module } => {
                    module.readdir(ctx, &mut priv_data.source, node)
                }
                ExtractorRole::Extractor { .. } => Err(VlcError::Unsupported(
                    "cannot readdir a stream extractor".to_owned(),
                )),
            },
            StreamBackend::Detached => Err(VlcError::NoObj),
        }
    }

    /// Sends a control request to the stream (`se_StreamControl` / `se_DirControl`).
    ///
    /// For stream directories, mirrors `se_DirControl` which always returns
    /// `VLC_EGENERIC`.
    pub fn control(&mut self, req: StreamControlRequest) -> VlcResult<StreamControlReply> {
        match &mut self.backend {
            StreamBackend::Raw(raw) => raw.control(req),
            StreamBackend::ExtractorPrivate(priv_data) => match &mut priv_data.role {
                ExtractorRole::Extractor { ctx, module, .. } => {
                    module.control(ctx, &mut priv_data.source, req)
                }
                ExtractorRole::Directory { .. } => {
                    // Mirrors se_DirControl returning VLC_EGENERIC unconditionally.
                    Err(VlcError::Generic(
                        "directory streams do not handle control requests".to_owned(),
                    ))
                }
            },
            StreamBackend::Detached => Err(VlcError::NoObj),
        }
    }

    /// Explicitly releases this stream (`vlc_stream_Delete` / `se_StreamDelete`),
    /// running `se_Release` on any attached private state.
    pub fn delete(mut self) {
        if let StreamBackend::ExtractorPrivate(priv_data) = &mut self.backend {
            priv_data.release();
        }
        drop(self);
    }
}

/// Module prober trait analogous to VLC's `module_need(obj, capability, module_name, true)`.
pub trait StreamModuleProber {
    /// Probes and instantiates a `"stream_extractor"` module matching `module_name`
    /// (if specified) and the given `ctx` / `source` stream.
    fn probe_extractor(
        &self,
        source: &mut Stream,
        ctx: &StreamExtractorContext,
        module_name: Option<&str>,
    ) -> VlcResult<Box<dyn StreamExtractorModule>>;

    /// Probes and instantiates a `"stream_directory"` module matching `module_name`
    /// (if specified) and the given `ctx` / `source` stream.
    fn probe_directory(
        &self,
        source: &mut Stream,
        ctx: &StreamDirectoryContext,
        module_name: Option<&str>,
    ) -> VlcResult<Box<dyn StreamDirectoryModule>>;
}

type ExtractorFactory = Box<
    dyn Fn(&mut Stream, &StreamExtractorContext) -> VlcResult<Box<dyn StreamExtractorModule>>
        + Send
        + Sync,
>;
type DirectoryFactory = Box<
    dyn Fn(&mut Stream, &StreamDirectoryContext) -> VlcResult<Box<dyn StreamDirectoryModule>>
        + Send
        + Sync,
>;

struct RegisteredExtractor {
    name: String,
    factory: ExtractorFactory,
}

struct RegisteredDirectory {
    name: String,
    factory: DirectoryFactory,
}

/// In-process registry implementing [`StreamModuleProber`] for `"stream_extractor"`
/// and `"stream_directory"` capabilities.
#[derive(Default)]
pub struct StreamExtractorRegistry {
    extractors: Vec<RegisteredExtractor>,
    directories: Vec<RegisteredDirectory>,
}

impl StreamExtractorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_extractor<F>(&mut self, name: impl Into<String>, factory: F)
    where
        F: Fn(&mut Stream, &StreamExtractorContext) -> VlcResult<Box<dyn StreamExtractorModule>>
            + Send
            + Sync
            + 'static,
    {
        self.extractors.push(RegisteredExtractor {
            name: name.into(),
            factory: Box::new(factory),
        });
    }

    pub fn register_directory<F>(&mut self, name: impl Into<String>, factory: F)
    where
        F: Fn(&mut Stream, &StreamDirectoryContext) -> VlcResult<Box<dyn StreamDirectoryModule>>
            + Send
            + Sync
            + 'static,
    {
        self.directories.push(RegisteredDirectory {
            name: name.into(),
            factory: Box::new(factory),
        });
    }
}

impl StreamModuleProber for StreamExtractorRegistry {
    fn probe_extractor(
        &self,
        source: &mut Stream,
        ctx: &StreamExtractorContext,
        module_name: Option<&str>,
    ) -> VlcResult<Box<dyn StreamExtractorModule>> {
        let mut last_err = None;
        for entry in &self.extractors {
            if let Some(wanted) = module_name {
                if entry.name != wanted {
                    continue;
                }
            }
            match (entry.factory)(source, ctx) {
                Ok(m) => return Ok(m),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| {
            VlcError::NotFound(format!(
                "no matching {CAPABILITY_STREAM_EXTRACTOR} module for '{}'",
                ctx.identifier
            ))
        }))
    }

    fn probe_directory(
        &self,
        source: &mut Stream,
        ctx: &StreamDirectoryContext,
        module_name: Option<&str>,
    ) -> VlcResult<Box<dyn StreamDirectoryModule>> {
        let mut last_err = None;
        for entry in &self.directories {
            if let Some(wanted) = module_name {
                if entry.name != wanted {
                    continue;
                }
            }
            match (entry.factory)(source, ctx) {
                Ok(m) => return Ok(m),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err.unwrap_or_else(|| {
            VlcError::NotFound(format!(
                "no matching {CAPABILITY_STREAM_DIRECTORY} module for '{}'",
                ctx.source_url
            ))
        }))
    }
}

/// Core attachment routine mirroring `StreamExtractorAttach` in
/// `src/input/stream_extractor.c`.
///
/// On failure, `*source` is left completely untouched. On success, `*source` is
/// replaced by the newly created wrapper stream (with `p_input_item` preserved
/// and `"prefetch,cache"` filter chain applied).
fn stream_extractor_attach_impl(
    source: &mut Stream,
    identifier: Option<&str>,
    module_name: Option<&str>,
    volumes: &[&str],
    prober: &dyn StreamModuleProber,
    tracker: Option<ReleaseTracker>,
) -> VlcResult<()> {
    let owned_volumes: Vec<String> = volumes.iter().map(|v| (*v).to_owned()).collect();

    match identifier {
        Some(id) => {
            let ctx = StreamExtractorContext {
                identifier: id.to_owned(),
                volumes: owned_volumes,
                source_url: source.url().to_owned(),
            };

            let module = prober.probe_extractor(source, &ctx, module_name)?;

            // Mirrors se_InitStream
            let uses_read = module.uses_read();
            let mod_name = module.module_name().to_owned();
            let wrapper_url = stream_extractor_create_mrl(&ctx.source_url, &ctx.identifier, volumes);
            let input_item = source.input_item().map(str::to_owned);

            // Move `source` into priv only after probing & se_InitStream succeed.
            let moved_source = std::mem::replace(source, Stream::new_detached());
            let priv_data = Box::new(StreamExtractorPrivate {
                role: ExtractorRole::Extractor {
                    ctx,
                    module,
                    uses_read,
                },
                source: moved_source,
                module_name: mod_name,
                cleaned: false,
                tracker,
            });

            let mut wrapper = Stream {
                url: wrapper_url,
                input_item,
                filter_chain: Vec::new(),
                backend: StreamBackend::ExtractorPrivate(priv_data),
            };
            wrapper.apply_filter_chain(DEFAULT_FILTER_CHAIN);
            *source = wrapper;
            Ok(())
        }
        None => {
            let ctx = StreamDirectoryContext {
                volumes: owned_volumes,
                source_url: source.url().to_owned(),
            };

            let module = prober.probe_directory(source, &ctx, module_name)?;

            // Mirrors se_InitDirectory
            let mod_name = module.module_name().to_owned();
            let wrapper_url = ctx.source_url.clone();
            let input_item = source.input_item().map(str::to_owned);

            let moved_source = std::mem::replace(source, Stream::new_detached());
            let priv_data = Box::new(StreamExtractorPrivate {
                role: ExtractorRole::Directory { ctx, module },
                source: moved_source,
                module_name: mod_name,
                cleaned: false,
                tracker,
            });

            let mut wrapper = Stream {
                url: wrapper_url,
                input_item,
                filter_chain: Vec::new(),
                backend: StreamBackend::ExtractorPrivate(priv_data),
            };
            wrapper.apply_filter_chain(DEFAULT_FILTER_CHAIN);
            *source = wrapper;
            Ok(())
        }
    }
}

/// Attaches a `stream_directory` module to `source` (`vlc_stream_directory_Attach`).
pub fn vlc_stream_directory_attach(
    source: &mut Stream,
    module_name: Option<&str>,
    volumes: &[&str],
    prober: &dyn StreamModuleProber,
) -> VlcResult<()> {
    stream_extractor_attach_impl(source, None, module_name, volumes, prober, None)
}

/// Attaches a `stream_extractor` module for `identifier` to `source`
/// (`vlc_stream_extractor_Attach`).
pub fn vlc_stream_extractor_attach(
    source: &mut Stream,
    identifier: &str,
    module_name: Option<&str>,
    volumes: &[&str],
    prober: &dyn StreamModuleProber,
) -> VlcResult<()> {
    stream_extractor_attach_impl(source, Some(identifier), module_name, volumes, prober, None)
}

/// Attaches a `stream_extractor` or `stream_directory` with a lifecycle
/// [`ReleaseTracker`] for observing `se_Release` / `pf_clean`.
pub fn vlc_stream_extractor_attach_tracked(
    source: &mut Stream,
    identifier: Option<&str>,
    module_name: Option<&str>,
    volumes: &[&str],
    prober: &dyn StreamModuleProber,
    tracker: ReleaseTracker,
) -> VlcResult<()> {
    stream_extractor_attach_impl(
        source,
        identifier,
        module_name,
        volumes,
        prober,
        Some(tracker),
    )
}

/// Attaches a chain of `stream_extractor`s for every identifier in `mrli`
/// (`stream_extractor_AttachParsed`).
///
/// Mirrors the upstream contract documented in `src/input/stream.h`: on
/// partial failure, `source` retains the last successfully attached wrapper
/// and an error is returned.
pub fn stream_extractor_attach_parsed(
    source: &mut Stream,
    mrli: &MrlInfo,
    prober: &dyn StreamModuleProber,
) -> VlcResult<()> {
    let vol_refs: Vec<&str> = mrli.volumes.iter().map(String::as_str).collect();
    let count = mrli.identifiers.len();
    let mut idx = 0;

    while idx < count {
        let id = &mrli.identifiers[idx];
        if vlc_stream_extractor_attach(source, id, None, &vol_refs, prober).is_err() {
            break;
        }
        idx += 1;
    }

    if idx == count {
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "attached {idx} of {count} parsed stream extractors"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct SubsliceExtractor {
        name: &'static str,
        start: u64,
        len: u64,
        pos: u64,
        uses_read: bool,
        closed: Arc<AtomicBool>,
    }

    impl StreamExtractorModule for SubsliceExtractor {
        fn module_name(&self) -> &str {
            self.name
        }

        fn uses_read(&self) -> bool {
            self.uses_read
        }

        fn read(
            &mut self,
            _ctx: &StreamExtractorContext,
            source: &mut Stream,
            buf: &mut [u8],
        ) -> VlcResult<usize> {
            if self.pos >= self.len {
                return Ok(0);
            }
            source.seek(self.start + self.pos)?;
            let remaining = (self.len - self.pos) as usize;
            let to_read = buf.len().min(remaining);
            let n = source.read(&mut buf[..to_read])?;
            self.pos += n as u64;
            Ok(n)
        }

        fn read_block(
            &mut self,
            ctx: &StreamExtractorContext,
            source: &mut Stream,
            eof: &mut bool,
        ) -> VlcResult<Option<VlcFrame>> {
            let mut tmp = vec![0u8; 64];
            let n = self.read(ctx, source, &mut tmp)?;
            if n == 0 {
                *eof = true;
                Ok(None)
            } else {
                *eof = false;
                tmp.truncate(n);
                Ok(Some(VlcFrame::new(tmp)))
            }
        }

        fn seek(
            &mut self,
            _ctx: &StreamExtractorContext,
            _source: &mut Stream,
            offset: u64,
        ) -> VlcResult<()> {
            if offset > self.len {
                return Err(VlcError::InvalidArg("seek past entity end".to_owned()));
            }
            self.pos = offset;
            Ok(())
        }

        fn control(
            &mut self,
            _ctx: &StreamExtractorContext,
            _source: &mut Stream,
            req: StreamControlRequest,
        ) -> VlcResult<StreamControlReply> {
            match req {
                StreamControlRequest::GetSize => Ok(StreamControlReply::Size(self.len)),
                StreamControlRequest::GetPosition => Ok(StreamControlReply::Size(self.pos)),
                StreamControlRequest::CanSeek => Ok(StreamControlReply::Bool(true)),
                _ => Err(VlcError::Unsupported("unsupported control".to_owned())),
            }
        }

        fn close(&mut self, _ctx: &StreamExtractorContext) {
            self.closed.store(true, Ordering::SeqCst);
        }
    }

    struct MockDirectory {
        entries: Vec<(String, String)>,
    }

    impl StreamDirectoryModule for MockDirectory {
        fn module_name(&self) -> &str {
            "mock_dir"
        }

        fn readdir(
            &mut self,
            ctx: &StreamDirectoryContext,
            _source: &mut Stream,
            node: &mut InputItemNode,
        ) -> VlcResult<()> {
            let vols: Vec<&str> = ctx.volumes.iter().map(String::as_str).collect();
            for (subentry, name) in &self.entries {
                let mrl = vlc_stream_extractor_create_mrl(ctx, subentry, &vols);
                node.append(mrl, name.clone(), InputItemType::File);
            }
            Ok(())
        }
    }

    #[test]
    fn test_mrl_escape_and_create_mrl() {
        let escaped = mrl_escape_fragment_identifier("dir/track!? 100%.wav");
        assert_eq!(escaped, "dir/track%21%3f%20100%25.wav");

        let mrl_no_hash = stream_extractor_create_mrl(
            "file:///tmp/archive.zip",
            "folder/a!b.mp3",
            &["file:///tmp/archive.z01", "file:///tmp/archive.z02"],
        );
        assert_eq!(
            mrl_no_hash,
            "file:///tmp/archive.zip#!/folder/a%21b.mp3!+file:///tmp/archive.z01!+file:///tmp/archive.z02"
        );

        let mrl_with_hash = stream_extractor_create_mrl(
            "file:///tmp/outer.tar#extra",
            "inner.bin",
            &[],
        );
        assert_eq!(mrl_with_hash, "file:///tmp/outer.tar#extra!/inner.bin");
    }

    #[test]
    fn test_mrl_fragment_split_identifiers_volumes_and_extra() {
        let info = mrl_fragment_split(
            "!/outer%211.tar!/dir/file%3f.flac!+vol%201.part!+vol2.part?t=10",
        )
        .expect("valid MRL fragment");
        assert_eq!(info.identifiers, vec!["outer!1.tar", "dir/file?.flac"]);
        assert_eq!(info.volumes, vec!["vol 1.part", "vol2.part"]);
        assert_eq!(info.extra.as_deref(), Some("t=10"));

        let invalid = mrl_fragment_split("!/ok!bad");
        assert!(invalid.is_err());
    }

    #[test]
    fn test_extractor_attach_read_seek_control_and_release() {
        let payload = b"HEADER--EXTRACTED_BODY--TAIL".to_vec();
        let mut stream = Stream::new("file:///pack.bin", Box::new(MemoryStream::new(payload)));
        stream.set_input_item(Some("item-42".to_owned()));

        let closed = Arc::new(AtomicBool::new(false));
        let closed_ref = Arc::clone(&closed);
        let mut registry = StreamExtractorRegistry::new();
        registry.register_extractor("subslice", move |_src, ctx| {
            if ctx.identifier == "body!1" {
                Ok(Box::new(SubsliceExtractor {
                    name: "subslice",
                    start: 8,
                    len: 14,
                    pos: 0,
                    uses_read: true,
                    closed: Arc::clone(&closed_ref),
                }))
            } else {
                Err(VlcError::NotFound("unknown subentry".to_owned()))
            }
        });

        let tracker = ReleaseTracker::new();
        vlc_stream_extractor_attach_tracked(
            &mut stream,
            Some("body!1"),
            Some("subslice"),
            &["vol1"],
            &registry,
            tracker.clone(),
        )
        .expect("extractor attach should succeed");

        assert!(stream.is_extractor());
        assert_eq!(stream.url(), "file:///pack.bin#!/body%211!+vol1");
        assert_eq!(stream.input_item(), Some("item-42"));
        assert_eq!(stream.filter_chain(), &["prefetch", "cache"]);
        assert_eq!(
            stream.control(StreamControlRequest::GetSize).unwrap(),
            StreamControlReply::Size(14)
        );

        let mut buf = [0u8; 14];
        let n = stream.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"EXTRACTED_BODY");

        stream.seek(10).unwrap();
        let mut tail = [0u8; 4];
        let n2 = stream.read(&mut tail).unwrap();
        assert_eq!(&tail[..n2], b"BODY");

        stream.delete();
        assert!(closed.load(Ordering::SeqCst));
        assert!(tracker.is_released());
    }

    #[test]
    fn test_directory_attach_readdir_and_dir_control() {
        let mut stream = Stream::new(
            "file:///bundle.tar",
            Box::new(MemoryStream::new(b"tar-bytes".to_vec())),
        );
        let mut registry = StreamExtractorRegistry::new();
        registry.register_directory("mock_dir", |_src, _ctx| {
            Ok(Box::new(MockDirectory {
                entries: vec![
                    ("track 1.ogg".to_owned(), "Track 1".to_owned()),
                    ("sub/info?.txt".to_owned(), "Info".to_owned()),
                ],
            }))
        });

        vlc_stream_directory_attach(&mut stream, None, &["part2.tar"], &registry)
            .expect("directory attach should succeed");

        assert!(stream.is_directory());
        assert_eq!(stream.url(), "file:///bundle.tar");
        assert_eq!(stream.filter_chain(), &["prefetch", "cache"]);

        let mut node = InputItemNode::new();
        stream.readdir(&mut node).expect("readdir should succeed");
        assert_eq!(node.children.len(), 2);
        assert_eq!(
            node.children[0].uri,
            "file:///bundle.tar#!/track%201.ogg!+part2.tar"
        );
        assert_eq!(
            node.children[1].uri,
            "file:///bundle.tar#!/sub/info%3f.txt!+part2.tar"
        );

        // se_DirControl always returns VLC_EGENERIC
        assert!(matches!(
            stream.control(StreamControlRequest::CanSeek),
            Err(VlcError::Generic(_))
        ));
        assert!(stream.read(&mut [0u8; 4]).is_err());
    }

    #[test]
    fn test_attach_parsed_and_failure_preservation() {
        let payload = b"0123456789ABCDEF".to_vec();
        let mut stream = Stream::new("file:///nested.bin", Box::new(MemoryStream::new(payload)));

        let mut registry = StreamExtractorRegistry::new();
        registry.register_extractor("block_ext", |_src, ctx| {
            if ctx.identifier == "first" {
                Ok(Box::new(SubsliceExtractor {
                    name: "block_ext",
                    start: 2,
                    len: 10,
                    pos: 0,
                    uses_read: false,
                    closed: Arc::new(AtomicBool::new(false)),
                }))
            } else {
                Err(VlcError::NotFound(ctx.identifier.clone()))
            }
        });

        // Failed single attach leaves source completely untouched.
        let err = vlc_stream_extractor_attach(&mut stream, "missing", None, &[], &registry);
        assert!(err.is_err());
        assert!(!stream.is_extractor());
        assert_eq!(stream.url(), "file:///nested.bin");

        // Parsed attach with ["first", "second"]: attaches "first" (block mode), fails on "second".
        let parsed = mrl_fragment_split("!/first!/second").unwrap();
        let res = stream_extractor_attach_parsed(&mut stream, &parsed, &registry);
        assert!(res.is_err());
        assert!(stream.is_extractor());
        assert_eq!(stream.url(), "file:///nested.bin#!/first");

        let mut eof = false;
        let frame = stream.read_block(&mut eof).unwrap().unwrap();
        assert!(!eof);
        assert_eq!(frame.data, b"23456789AB");
    }
}
