//! Pure-Rust port of `videolan/vlc` `src/input/stream.c`.
//!
//! Upstream provenance:
//! - Original C file: `src/input/stream.c`
//! - Copyright (C) 1999-2004 VLC authors and VideoLAN
//! - Copyright 2008-2015 Rémi Denis-Courmont
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements VLC's buffered input byte-stream abstraction (`stream_t` /
//! `stream_priv_t`), providing `read`, `read_partial`, `peek`, `read_block`, `block`,
//! `seek`, `tell`, `eof`, `read_line` (with UTF-16LE/BE BOM detection and UTF-8
//! transcoding), `read_dir`, and `control` (`vlc_stream_vaControl`).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::{
    VlcError, VlcFrame, VlcMeta, VlcResult, VlcTick, vlc_tick_from_ms,
};

/// Initial probe size for `vlc_stream_ReadLine` (`STREAM_PROBE_LINE`).
pub const STREAM_PROBE_LINE: usize = 2048;

/// Maximum line length accepted by `vlc_stream_ReadLine` (`STREAM_LINE_MAX`).
pub const STREAM_LINE_MAX: usize = 2048 * 100;

/// Default block allocation size in `vlc_stream_ReadBlock` when wrapping a byte-read backend.
pub const STREAM_READ_BLOCK_SIZE: usize = 4096;

/// Default PTS delay returned by `STREAM_GET_PTS_DELAY` when the backend does not override it
/// (`DEFAULT_PTS_DELAY = VLC_TICK_FROM_MS(300)`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Result of a single raw or partial read operation on a stream backend.
///
/// Mirrors the C `ssize_t` return convention of `pf_read` / `vlc_stream_ReadPartial`:
/// - `Data(n)` (`n > 0`): `n` bytes were read.
/// - `Eof` (`0`): end-of-stream or fatal error.
/// - `Retry` (`-1`): no data available yet (transient would-block).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamReadStatus {
    /// Positive byte count read into the destination buffer.
    Data(usize),
    /// End of stream (or fatal error).
    Eof,
    /// No data available yet; caller should retry.
    Retry,
}

/// Text encoding detected from BOM at stream offset 0 for `read_line`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum StreamTextEncoding {
    #[default]
    Utf8,
    Utf16Le,
    Utf16Be,
}

/// UTF-16 / UTF-8 line-reading state (`stream_priv_t::text`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct StreamTextState {
    pub encoding: StreamTextEncoding,
    pub char_width: usize,
    pub little_endian: bool,
}

impl Default for StreamTextState {
    fn default() -> Self {
        Self {
            encoding: StreamTextEncoding::Utf8,
            char_width: 1,
            little_endian: false,
        }
    }
}

impl StreamTextState {
    fn reset(&mut self) {
        self.encoding = StreamTextEncoding::Utf8;
        self.char_width = 1;
        self.little_endian = false;
    }
}

/// Title / chapter metadata descriptor (`input_title_t` summary for `STREAM_GET_TITLE_INFO`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamTitleInfo {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<(String, VlcTick, u64)>,
}

/// Directory entry node populated by `vlc_stream_ReadDir` (`input_item_node_t` representation).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamDirNode {
    pub name: String,
    pub uri: String,
    pub children: Vec<StreamDirNode>,
}

impl StreamDirNode {
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            children: Vec::new(),
        }
    }

    pub fn push_child(&mut self, child: StreamDirNode) {
        self.children.push(child);
    }
}

/// Stream control commands (`enum stream_query_e` from `include/vlc_stream.h`).
#[derive(Debug, Clone, PartialEq)]
pub enum StreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetMtime,
    GetPtsDelay,
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    GetMeta,
    GetContentType,
    GetSignal,
    GetTags,
    GetType,
    GetPrivateIdState(i32),
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    SetRecordState {
        record: bool,
        dir_path: Option<String>,
        ext: Option<String>,
    },
    SetPrivateIdState {
        priv_id: i32,
        selected: bool,
    },
    SetPrivateIdCa(Vec<u8>),
}

/// Typed response returned by `Stream::control` (`vlc_stream_vaControl`).
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlValue {
    None,
    Bool(bool),
    U32(u32),
    I32(i32),
    U64(u64),
    Tick(VlcTick),
    String(String),
    Meta(VlcMeta),
    Signal { quality: f64, strength: f64 },
    TitleInfo(Vec<StreamTitleInfo>),
    Tags(VlcFrame),
}

/// MRL fragment descriptor (`struct mrl_info` used by `vlc_stream_NewMRL`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamMrlInfo {
    pub identifiers: Vec<String>,
    pub extra: Option<String>,
}

/// Splits an MRL fragment string (the substring after `'#'`) into extractor identifiers
/// and trailing extra data, mirroring `mrl_FragmentSplit`.
pub fn split_mrl_fragment(fragment: &str) -> VlcResult<StreamMrlInfo> {
    if fragment.is_empty() {
        return Ok(StreamMrlInfo::default());
    }
    let mut info = StreamMrlInfo::default();
    let mut rest = fragment;
    while let Some(stripped) = rest.strip_prefix("!/") {
        match stripped.find("!/") {
            Some(next) => {
                let token = &stripped[..next];
                if token.is_empty() {
                    return Err(VlcError::InvalidArg(
                        "empty MRL extractor identifier".to_string(),
                    ));
                }
                info.identifiers.push(token.to_string());
                rest = &stripped[next..];
            }
            None => {
                if let Some(hash_extra) = stripped.find('#') {
                    let token = &stripped[..hash_extra];
                    if token.is_empty() {
                        return Err(VlcError::InvalidArg(
                            "empty MRL extractor identifier".to_string(),
                        ));
                    }
                    info.identifiers.push(token.to_string());
                    let extra = &stripped[hash_extra + 1..];
                    if !extra.is_empty() {
                        info.extra = Some(extra.to_string());
                    }
                } else {
                    if stripped.is_empty() {
                        return Err(VlcError::InvalidArg(
                            "empty MRL extractor identifier".to_string(),
                        ));
                    }
                    info.identifiers.push(stripped.to_string());
                }
                rest = "";
                break;
            }
        }
    }
    if !rest.is_empty() {
        info.extra = Some(rest.to_string());
    }
    Ok(info)
}

/// Internal sliding byte buffer matching VLC's `block_t` (`p_buffer` / `i_buffer`).
#[derive(Debug, Clone, Default)]
struct StreamBuffer {
    data: Vec<u8>,
    pos: usize,
}

impl StreamBuffer {
    fn with_capacity(cap: usize) -> Self {
        Self {
            data: Vec::with_capacity(cap),
            pos: 0,
        }
    }

    fn from_frame(frame: VlcFrame) -> Self {
        Self {
            data: frame.data,
            pos: 0,
        }
    }

    fn remaining_len(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn remaining(&self) -> &[u8] {
        &self.data[self.pos..]
    }

    fn advance(&mut self, count: usize) {
        self.pos = (self.pos + count).min(self.data.len());
    }

    /// Ensures the unread bytes start at index 0 and `data` has capacity for at least `min_len`.
    fn prepare_for_append(&mut self, min_len: usize) {
        if self.pos > 0 {
            let rem = self.remaining_len();
            self.data.copy_within(self.pos.., 0);
            self.data.truncate(rem);
            self.pos = 0;
        }
        if self.data.capacity() < min_len {
            self.data.reserve(min_len - self.data.len());
        }
    }

    fn into_remaining_frame(self) -> VlcFrame {
        if self.pos == 0 {
            VlcFrame::new(self.data)
        } else {
            VlcFrame::new(self.data[self.pos..].to_vec())
        }
    }
}

/// Backend operations implemented by access modules, stream filters, and test sources
/// (`struct vlc_stream_operations` and legacy `stream_t` callbacks).
pub trait StreamBackend {
    /// Returns true if this backend implements byte-oriented `read`.
    fn supports_read(&self) -> bool {
        false
    }

    /// Returns true if this backend implements block-oriented `read_block`.
    fn supports_block(&self) -> bool {
        false
    }

    /// Returns true if this backend implements `read_dir`.
    fn supports_readdir(&self) -> bool {
        false
    }

    /// Reads bytes into `buf` (`pf_read` / `ops.stream.read`).
    fn read(&mut self, _buf: &mut [u8]) -> StreamReadStatus {
        StreamReadStatus::Eof
    }

    /// Reads the next data block (`pf_block` / `ops.stream.block`).
    /// Sets `*eof = true` when end-of-stream is reached.
    fn read_block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        *eof = true;
        None
    }

    /// Reads directory entries into `node` (`pf_readdir` / `ops.stream.readdir`).
    fn read_dir(&mut self, _node: &mut StreamDirNode) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "directory reading not supported".to_string(),
        ))
    }

    /// Seeks to byte `offset` from the start of the stream (`pf_seek` / `ops.stream.seek`).
    fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Generic("seek not supported".to_string()))
    }

    fn can_seek(&self) -> bool {
        false
    }

    fn can_fastseek(&self) -> bool {
        false
    }

    fn can_pause(&self) -> bool {
        false
    }

    fn can_control_pace(&self) -> bool {
        false
    }

    fn can_download(&self) -> VlcResult<bool> {
        Err(VlcError::Generic("can_download not supported".to_string()))
    }

    fn get_size(&self) -> VlcResult<u64> {
        Err(VlcError::Generic("get_size not supported".to_string()))
    }

    fn get_mtime(&self) -> VlcResult<u64> {
        Err(VlcError::Generic("get_mtime not supported".to_string()))
    }

    fn get_pts_delay(&self) -> VlcTick {
        DEFAULT_PTS_DELAY
    }

    fn get_title_info(&self) -> VlcResult<Vec<StreamTitleInfo>> {
        Err(VlcError::Generic("get_title_info not supported".to_string()))
    }

    fn get_title(&self) -> VlcResult<u32> {
        Err(VlcError::Generic("get_title not supported".to_string()))
    }

    fn get_seekpoint(&self) -> VlcResult<u32> {
        Err(VlcError::Generic("get_seekpoint not supported".to_string()))
    }

    fn get_meta(&self, _meta: &mut VlcMeta) -> VlcResult<()> {
        Err(VlcError::Generic("get_meta not supported".to_string()))
    }

    fn get_content_type(&self) -> VlcResult<String> {
        Err(VlcError::Generic(
            "get_content_type not supported".to_string(),
        ))
    }

    fn get_signal(&self) -> VlcResult<(f64, f64)> {
        Err(VlcError::Generic("get_signal not supported".to_string()))
    }

    fn get_tags(&self) -> VlcResult<VlcFrame> {
        Err(VlcError::Generic("get_tags not supported".to_string()))
    }

    fn get_type(&self) -> VlcResult<i32> {
        Err(VlcError::Generic("get_type not supported".to_string()))
    }

    fn get_private_id_state(&self, _priv_data: i32) -> VlcResult<bool> {
        Err(VlcError::Generic(
            "get_private_id_state not supported".to_string(),
        ))
    }

    fn set_pause_state(&mut self, _pause_state: bool) -> VlcResult<()> {
        Err(VlcError::Generic(
            "set_pause_state not supported".to_string(),
        ))
    }

    fn set_title(&mut self, _title: i32) -> VlcResult<()> {
        Err(VlcError::Generic("set_title not supported".to_string()))
    }

    fn set_seekpoint(&mut self, _seekpoint: i32) -> VlcResult<()> {
        Err(VlcError::Generic("set_seekpoint not supported".to_string()))
    }

    fn set_record_state(
        &mut self,
        _record_state: bool,
        _dir_path: Option<&str>,
        _ext: Option<&str>,
    ) -> VlcResult<()> {
        Err(VlcError::Generic(
            "set_record_state not supported".to_string(),
        ))
    }

    fn set_private_id_state(&mut self, _priv_data: i32, _selected: bool) -> VlcResult<()> {
        Err(VlcError::Generic(
            "set_private_id_state not supported".to_string(),
        ))
    }

    fn set_private_id_ca(&mut self, _payload: &[u8]) -> VlcResult<()> {
        Err(VlcError::Generic(
            "set_private_id_ca not supported".to_string(),
        ))
    }

    /// Called before destruction (`ops.close` / `destroy`).
    fn close(&mut self) {}
}

impl<B: StreamBackend + ?Sized> StreamBackend for Box<B> {
    fn supports_read(&self) -> bool {
        (**self).supports_read()
    }
    fn supports_block(&self) -> bool {
        (**self).supports_block()
    }
    fn supports_readdir(&self) -> bool {
        (**self).supports_readdir()
    }
    fn read(&mut self, buf: &mut [u8]) -> StreamReadStatus {
        (**self).read(buf)
    }
    fn read_block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        (**self).read_block(eof)
    }
    fn read_dir(&mut self, node: &mut StreamDirNode) -> VlcResult<()> {
        (**self).read_dir(node)
    }
    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        (**self).seek(offset)
    }
    fn can_seek(&self) -> bool {
        (**self).can_seek()
    }
    fn can_fastseek(&self) -> bool {
        (**self).can_fastseek()
    }
    fn can_pause(&self) -> bool {
        (**self).can_pause()
    }
    fn can_control_pace(&self) -> bool {
        (**self).can_control_pace()
    }
    fn can_download(&self) -> VlcResult<bool> {
        (**self).can_download()
    }
    fn get_size(&self) -> VlcResult<u64> {
        (**self).get_size()
    }
    fn get_mtime(&self) -> VlcResult<u64> {
        (**self).get_mtime()
    }
    fn get_pts_delay(&self) -> VlcTick {
        (**self).get_pts_delay()
    }
    fn get_title_info(&self) -> VlcResult<Vec<StreamTitleInfo>> {
        (**self).get_title_info()
    }
    fn get_title(&self) -> VlcResult<u32> {
        (**self).get_title()
    }
    fn get_seekpoint(&self) -> VlcResult<u32> {
        (**self).get_seekpoint()
    }
    fn get_meta(&self, meta: &mut VlcMeta) -> VlcResult<()> {
        (**self).get_meta(meta)
    }
    fn get_content_type(&self) -> VlcResult<String> {
        (**self).get_content_type()
    }
    fn get_signal(&self) -> VlcResult<(f64, f64)> {
        (**self).get_signal()
    }
    fn get_tags(&self) -> VlcResult<VlcFrame> {
        (**self).get_tags()
    }
    fn get_type(&self) -> VlcResult<i32> {
        (**self).get_type()
    }
    fn get_private_id_state(&self, priv_data: i32) -> VlcResult<bool> {
        (**self).get_private_id_state(priv_data)
    }
    fn set_pause_state(&mut self, pause_state: bool) -> VlcResult<()> {
        (**self).set_pause_state(pause_state)
    }
    fn set_title(&mut self, title: i32) -> VlcResult<()> {
        (**self).set_title(title)
    }
    fn set_seekpoint(&mut self, seekpoint: i32) -> VlcResult<()> {
        (**self).set_seekpoint(seekpoint)
    }
    fn set_record_state(
        &mut self,
        record_state: bool,
        dir_path: Option<&str>,
        ext: Option<&str>,
    ) -> VlcResult<()> {
        (**self).set_record_state(record_state, dir_path, ext)
    }
    fn set_private_id_state(&mut self, priv_data: i32, selected: bool) -> VlcResult<()> {
        (**self).set_private_id_state(priv_data, selected)
    }
    fn set_private_id_ca(&mut self, payload: &[u8]) -> VlcResult<()> {
        (**self).set_private_id_ca(payload)
    }
    fn close(&mut self) {
        (**self).close();
    }
}

/// In-memory byte-stream backend (`vlc_stream_MemoryNew` equivalent).
#[derive(Debug, Clone)]
pub struct MemoryStreamBackend {
    data: Vec<u8>,
    pos: usize,
    chunk_limit: Option<usize>,
    seekable: bool,
    content_type: Option<String>,
    meta: VlcMeta,
    title: i32,
    seekpoint: i32,
    paused: bool,
}

impl MemoryStreamBackend {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            chunk_limit: None,
            seekable: true,
            content_type: None,
            meta: VlcMeta::new(),
            title: 0,
            seekpoint: 0,
            paused: false,
        }
    }

    pub fn with_chunk_limit(mut self, limit: usize) -> Self {
        self.chunk_limit = Some(limit.max(1));
        self
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }

    pub fn with_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    pub fn with_meta(mut self, meta: VlcMeta) -> Self {
        self.meta = meta;
        self
    }
}

impl StreamBackend for MemoryStreamBackend {
    fn supports_read(&self) -> bool {
        true
    }

    fn read(&mut self, buf: &mut [u8]) -> StreamReadStatus {
        if self.pos >= self.data.len() {
            return StreamReadStatus::Eof;
        }
        let avail = self.data.len() - self.pos;
        let mut to_copy = avail.min(buf.len());
        if let Some(limit) = self.chunk_limit {
            to_copy = to_copy.min(limit);
        }
        if to_copy == 0 {
            return StreamReadStatus::Data(0);
        }
        buf[..to_copy].copy_from_slice(&self.data[self.pos..self.pos + to_copy]);
        self.pos += to_copy;
        StreamReadStatus::Data(to_copy)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Generic("stream is not seekable".to_string()));
        }
        let off = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".to_string()))?;
        if off > self.data.len() {
            return Err(VlcError::InvalidArg("seek past end of memory buffer".to_string()));
        }
        self.pos = off;
        Ok(())
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fastseek(&self) -> bool {
        self.seekable
    }

    fn can_pause(&self) -> bool {
        true
    }

    fn can_control_pace(&self) -> bool {
        true
    }

    fn get_size(&self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }

    fn get_meta(&self, meta: &mut VlcMeta) -> VlcResult<()> {
        for (k, v) in &self.meta.fields {
            meta.set(k.clone(), v.clone());
        }
        Ok(())
    }

    fn get_content_type(&self) -> VlcResult<String> {
        self.content_type
            .clone()
            .ok_or_else(|| VlcError::NotFound("content-type unset".to_string()))
    }

    fn get_title(&self) -> VlcResult<u32> {
        u32::try_from(self.title).map_err(|_| VlcError::Generic("negative title".to_string()))
    }

    fn get_seekpoint(&self) -> VlcResult<u32> {
        u32::try_from(self.seekpoint)
            .map_err(|_| VlcError::Generic("negative seekpoint".to_string()))
    }

    fn set_pause_state(&mut self, pause_state: bool) -> VlcResult<()> {
        self.paused = pause_state;
        Ok(())
    }

    fn set_title(&mut self, title: i32) -> VlcResult<()> {
        if title < 0 {
            return Err(VlcError::InvalidArg("negative title".to_string()));
        }
        self.title = title;
        self.pos = 0;
        Ok(())
    }

    fn set_seekpoint(&mut self, seekpoint: i32) -> VlcResult<()> {
        if seekpoint < 0 {
            return Err(VlcError::InvalidArg("negative seekpoint".to_string()));
        }
        self.seekpoint = seekpoint;
        self.pos = 0;
        Ok(())
    }
}

/// Block-queue stream backend exercising `pf_block` / `ops.stream.block` including transient
/// `None` (`Retry` / `-1`) responses.
#[derive(Debug, Clone, Default)]
pub struct BlockStreamBackend {
    queue: VecDeque<Option<VlcFrame>>,
}

impl BlockStreamBackend {
    pub fn new(items: impl IntoIterator<Item = Option<VlcFrame>>) -> Self {
        Self {
            queue: items.into_iter().collect(),
        }
    }
}

impl StreamBackend for BlockStreamBackend {
    fn supports_block(&self) -> bool {
        true
    }

    fn read_block(&mut self, eof: &mut bool) -> Option<VlcFrame> {
        match self.queue.pop_front() {
            Some(Some(frame)) => {
                *eof = false;
                Some(frame)
            }
            Some(None) => {
                *eof = false;
                None
            }
            None => {
                *eof = true;
                None
            }
        }
    }
}

/// Buffered VLC input stream (`stream_t` + `stream_priv_t` from `src/input/stream.c`).
pub struct Stream<B: StreamBackend = Box<dyn StreamBackend>> {
    /// Stream type / module name (`psz_name`).
    pub name: Option<String>,
    /// Full URL or MRL (`psz_url`).
    pub url: Option<String>,
    /// Location with scheme stripped (`psz_location`).
    pub location: Option<String>,
    /// Local file path if applicable (`psz_filepath`).
    pub filepath: Option<String>,
    /// True if this stream is used for preparsing (`b_preparsing`).
    pub preparsing: bool,

    backend: B,
    block: Option<StreamBuffer>,
    peek: Option<StreamBuffer>,
    offset: u64,
    eof: bool,
    killed: bool,
    closed: bool,
    text: StreamTextState,
}

impl<B: StreamBackend + fmt::Debug> fmt::Debug for Stream<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("name", &self.name)
            .field("url", &self.url)
            .field("offset", &self.offset)
            .field("eof", &self.eof)
            .field("killed", &self.killed)
            .field("text", &self.text)
            .field("backend", &self.backend)
            .finish()
    }
}

impl<B: StreamBackend> Drop for Stream<B> {
    fn drop(&mut self) {
        if !self.closed {
            self.closed = true;
            self.backend.close();
        }
        self.peek = None;
        self.block = None;
    }
}

impl<B: StreamBackend> Stream<B> {
    /// Allocates and initializes a stream (`vlc_stream_CustomNew` / `vlc_stream_CommonNew`).
    pub fn new(backend: B) -> Self {
        Self {
            name: None,
            url: None,
            location: None,
            filepath: None,
            preparsing: false,
            backend,
            block: None,
            peek: None,
            offset: 0,
            eof: false,
            killed: false,
            closed: false,
            text: StreamTextState::default(),
        }
    }

    /// Creates a stream with a type name (`vlc_stream_CustomNew`).
    pub fn custom_new(backend: B, type_name: impl Into<String>) -> Self {
        let mut s = Self::new(backend);
        s.name = Some(type_name.into());
        s
    }

    /// Returns a shared reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Returns a mutable reference to the underlying backend.
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Marks the stream as interrupted/killed (`vlc_killed()`).
    pub fn kill(&mut self) {
        self.killed = true;
    }

    /// Returns whether the stream has been marked killed.
    pub fn is_killed(&self) -> bool {
        self.killed
    }

    /// Returns the current byte offset from the start of the stream (`vlc_stream_Tell`).
    pub fn tell(&self) -> u64 {
        self.offset
    }

    /// Returns whether end-of-stream was observed (`vlc_stream_Eof`).
    pub fn eof(&self) -> bool {
        self.eof
    }

    /// Copies up to `len` bytes from `slot` into `dst` (or skips them if `dst` is `None`).
    /// Mirrors `vlc_stream_CopyBlock`.
    fn copy_block(slot: &mut Option<StreamBuffer>, dst: Option<&mut [u8]>, len: usize) -> Option<usize> {
        let buf = slot.as_mut()?;
        let copy_len = len.min(buf.remaining_len());

        if copy_len > 0 {
            if let Some(out) = dst {
                out[..copy_len].copy_from_slice(&buf.remaining()[..copy_len]);
            }
        }

        buf.advance(copy_len);
        if buf.remaining_len() == 0 {
            *slot = None;
        }

        if copy_len > 0 { Some(copy_len) } else { None }
    }

    /// Reads directly from the backend or the internal `block` buffer (`vlc_stream_ReadRaw`).
    fn read_raw(&mut self, mut dst: Option<&mut [u8]>, len: usize) -> StreamReadStatus {
        debug_assert!(len <= isize::MAX as usize);

        if self.killed {
            return StreamReadStatus::Eof;
        }

        if self.backend.supports_read() {
            debug_assert!(self.block.is_none());
            return match dst {
                None => {
                    if len == 0 {
                        return StreamReadStatus::Data(0);
                    }
                    let mut dummy = [0u8; 256];
                    let chunk = len.min(dummy.len());
                    self.backend.read(&mut dummy[..chunk])
                }
                Some(out) => {
                    let chunk = len.min(out.len());
                    self.backend.read(&mut out[..chunk])
                }
            };
        }

        if let Some(n) = Self::copy_block(&mut self.block, dst.as_deref_mut(), len) {
            return StreamReadStatus::Data(n);
        }

        if self.backend.supports_block() {
            let mut eof = false;
            if let Some(frame) = self.backend.read_block(&mut eof) {
                self.block = Some(StreamBuffer::from_frame(frame));
            }
            if let Some(n) = Self::copy_block(&mut self.block, dst, len) {
                return StreamReadStatus::Data(n);
            }
            return if eof {
                StreamReadStatus::Eof
            } else {
                StreamReadStatus::Retry
            };
        }

        StreamReadStatus::Eof
    }

    fn read_partial_opt(&mut self, mut dst: Option<&mut [u8]>, len: usize) -> StreamReadStatus {
        if let Some(buf) = self.peek.as_mut() {
            let copy_len = len.min(buf.remaining_len());
            if copy_len > 0 {
                if let Some(out) = dst.as_deref_mut() {
                    out[..copy_len].copy_from_slice(&buf.remaining()[..copy_len]);
                }
            }
            buf.advance(copy_len);
            if buf.remaining_len() == 0 {
                self.peek = None;
            }
            if copy_len > 0 {
                self.offset += copy_len as u64;
                debug_assert!(copy_len <= len);
                return StreamReadStatus::Data(copy_len);
            }
        }

        let ret = self.read_raw(dst, len);
        match ret {
            StreamReadStatus::Data(n) if n > 0 => {
                self.offset += n as u64;
            }
            StreamReadStatus::Eof => {
                self.eof = len != 0;
            }
            _ => {}
        }
        ret
    }

    /// Reads partial data from the byte stream (`vlc_stream_ReadPartial`).
    pub fn read_partial(&mut self, buf: &mut [u8]) -> StreamReadStatus {
        let len = buf.len().min(isize::MAX as usize);
        self.read_partial_opt(Some(&mut buf[..len]), len)
    }

    /// Reads data from the stream until `buf` is filled, EOF is reached, or stream is killed
    /// (`vlc_stream_Read`). Returns the total number of bytes read.
    pub fn read(&mut self, mut buf: &mut [u8]) -> usize {
        let mut copied = 0usize;
        while !buf.is_empty() {
            let req = buf.len().min(isize::MAX as usize);
            match self.read_partial_opt(Some(&mut buf[..req]), req) {
                StreamReadStatus::Retry => continue,
                StreamReadStatus::Eof | StreamReadStatus::Data(0) => break,
                StreamReadStatus::Data(n) => {
                    debug_assert!(n <= buf.len());
                    buf = &mut buf[n..];
                    copied += n;
                }
            }
        }
        copied
    }

    /// Skips `len` bytes forward without allocating or copying into a caller buffer
    /// (equivalent to `vlc_stream_Read(s, NULL, len)`). Returns the number of bytes skipped.
    pub fn skip(&mut self, mut len: usize) -> usize {
        let mut skipped = 0usize;
        while len > 0 {
            let req = len.min(isize::MAX as usize);
            match self.read_partial_opt(None, req) {
                StreamReadStatus::Retry => continue,
                StreamReadStatus::Eof | StreamReadStatus::Data(0) => break,
                StreamReadStatus::Data(n) => {
                    debug_assert!(n <= len);
                    len -= n;
                    skipped += n;
                }
            }
        }
        skipped
    }

    /// Peeks up to `len` bytes from the stream without advancing the stream offset
    /// (`vlc_stream_Peek`).
    ///
    /// Returns a slice of up to `len` bytes (shorter if EOF is reached before `len` bytes).
    pub fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let mut peek = match self.peek.take() {
            Some(p) => p,
            None => self.block.take().unwrap_or_else(|| StreamBuffer::with_capacity(len)),
        };

        peek.prepare_for_append(len);

        while peek.remaining_len() < len {
            let avail = peek.remaining_len();
            let needed = len - avail;
            let mut scratch = vec![0u8; needed];
            let ret = self.read_raw(Some(&mut scratch), needed);
            match ret {
                StreamReadStatus::Retry => continue,
                StreamReadStatus::Eof | StreamReadStatus::Data(0) => {
                    let avail_now = peek.remaining_len();
                    self.peek = Some(peek);
                    let stored = self.peek.as_ref().expect("just inserted");
                    return Ok(&stored.remaining()[..avail_now]);
                }
                StreamReadStatus::Data(n) => {
                    peek.data.extend_from_slice(&scratch[..n]);
                }
            }
        }

        self.peek = Some(peek);
        let stored = self.peek.as_ref().expect("just inserted");
        Ok(&stored.remaining()[..len])
    }

    /// Dequeues the next data block from the stream (`vlc_stream_ReadBlock`).
    pub fn read_block(&mut self) -> Option<VlcFrame> {
        if self.killed {
            self.eof = true;
            return None;
        }

        let frame = if let Some(peek) = self.peek.take() {
            Some(peek.into_remaining_frame())
        } else if let Some(block) = self.block.take() {
            Some(block.into_remaining_frame())
        } else if self.backend.supports_block() {
            self.eof = false;
            self.backend.read_block(&mut self.eof)
        } else if self.backend.supports_read() {
            let mut buf = vec![0u8; STREAM_READ_BLOCK_SIZE];
            match self.backend.read(&mut buf) {
                StreamReadStatus::Data(n) if n > 0 => {
                    buf.truncate(n);
                    self.eof = false;
                    Some(VlcFrame::new(buf))
                }
                StreamReadStatus::Retry => {
                    self.eof = false;
                    None
                }
                StreamReadStatus::Eof | StreamReadStatus::Data(_) => {
                    self.eof = true;
                    None
                }
            }
        } else {
            self.eof = true;
            None
        };

        if let Some(ref f) = frame {
            self.offset += f.data.len() as u64;
        }

        frame
    }

    /// Reads exactly `size` bytes (or fewer at EOF) into a single `VlcFrame`
    /// (`vlc_stream_Block`).
    pub fn block(&mut self, size: usize) -> Option<VlcFrame> {
        if size > isize::MAX as usize {
            return None;
        }
        let mut buf = vec![0u8; size];
        let val = self.read(&mut buf);
        if val == 0 {
            return None;
        }
        buf.truncate(val);
        Some(VlcFrame::new(buf))
    }

    /// Seeks to `offset` bytes from the start of the stream (`vlc_stream_Seek`).
    ///
    /// Seeking forward within the already-buffered peek window completes in memory without
    /// calling the backend's `seek`.
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.eof = false;

        if let Some(peek) = self.peek.as_mut() {
            let peek_end = self.offset.saturating_add(peek.remaining_len() as u64);
            if offset >= self.offset && offset <= peek_end {
                let fwd = (offset - self.offset) as usize;
                peek.advance(fwd);
                self.offset = offset;
                if peek.remaining_len() == 0 {
                    self.peek = None;
                }
                return Ok(());
            }
        } else if self.offset == offset {
            return Ok(());
        }

        self.backend.seek(offset)?;
        self.offset = offset;
        self.peek = None;
        self.block = None;
        Ok(())
    }

    /// Sends a control command to the stream (`vlc_stream_vaControl`).
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::SetTitle(title) => {
                self.backend.set_title(title)?;
                self.offset = 0;
                self.peek = None;
                self.block = None;
                Ok(StreamControlValue::None)
            }
            StreamQuery::SetSeekpoint(seekpoint) => {
                self.backend.set_seekpoint(seekpoint)?;
                self.offset = 0;
                self.peek = None;
                self.block = None;
                Ok(StreamControlValue::None)
            }
            StreamQuery::CanSeek => Ok(StreamControlValue::Bool(self.backend.can_seek())),
            StreamQuery::CanFastSeek => {
                Ok(StreamControlValue::Bool(self.backend.can_fastseek()))
            }
            StreamQuery::CanPause => Ok(StreamControlValue::Bool(self.backend.can_pause())),
            StreamQuery::CanControlPace => {
                Ok(StreamControlValue::Bool(self.backend.can_control_pace()))
            }
            StreamQuery::CanDownload => {
                Ok(StreamControlValue::Bool(self.backend.can_download()?))
            }
            StreamQuery::GetSize => Ok(StreamControlValue::U64(self.backend.get_size()?)),
            StreamQuery::GetMtime => Ok(StreamControlValue::U64(self.backend.get_mtime()?)),
            StreamQuery::GetPtsDelay => {
                Ok(StreamControlValue::Tick(self.backend.get_pts_delay()))
            }
            StreamQuery::GetTitleInfo => {
                Ok(StreamControlValue::TitleInfo(self.backend.get_title_info()?))
            }
            StreamQuery::GetTitle => Ok(StreamControlValue::U32(self.backend.get_title()?)),
            StreamQuery::GetSeekpoint => {
                Ok(StreamControlValue::U32(self.backend.get_seekpoint()?))
            }
            StreamQuery::GetMeta => {
                let mut meta = VlcMeta::new();
                self.backend.get_meta(&mut meta)?;
                Ok(StreamControlValue::Meta(meta))
            }
            StreamQuery::GetContentType => {
                Ok(StreamControlValue::String(self.backend.get_content_type()?))
            }
            StreamQuery::GetSignal => {
                let (quality, strength) = self.backend.get_signal()?;
                Ok(StreamControlValue::Signal { quality, strength })
            }
            StreamQuery::GetTags => Ok(StreamControlValue::Tags(self.backend.get_tags()?)),
            StreamQuery::GetType => Ok(StreamControlValue::I32(self.backend.get_type()?)),
            StreamQuery::GetPrivateIdState(priv_id) => Ok(StreamControlValue::Bool(
                self.backend.get_private_id_state(priv_id)?,
            )),
            StreamQuery::SetPauseState(paused) => {
                self.backend.set_pause_state(paused)?;
                Ok(StreamControlValue::None)
            }
            StreamQuery::SetRecordState {
                record,
                dir_path,
                ext,
            } => {
                self.backend
                    .set_record_state(record, dir_path.as_deref(), ext.as_deref())?;
                Ok(StreamControlValue::None)
            }
            StreamQuery::SetPrivateIdState { priv_id, selected } => {
                self.backend.set_private_id_state(priv_id, selected)?;
                Ok(StreamControlValue::None)
            }
            StreamQuery::SetPrivateIdCa(payload) => {
                self.backend.set_private_id_ca(&payload)?;
                Ok(StreamControlValue::None)
            }
        }
    }

    /// Reads a directory listing into `node` (`vlc_stream_ReadDir`).
    pub fn read_dir(&mut self, node: &mut StreamDirNode) -> VlcResult<()> {
        debug_assert!(self.backend.supports_readdir());
        self.backend.read_dir(node)
    }

    /// Reads from the stream until the first newline (`\n` or `\r`), transcoding UTF-16LE/BE
    /// (detected via BOM at offset 0) to UTF-8 and stripping trailing `\r`/`\n`
    /// (`vlc_stream_ReadLine`).
    ///
    /// Returns raw UTF-8/byte line data without trailing `\r`/`\n`, or `None` on EOF,
    /// directory-only stream, or line exceeding `STREAM_LINE_MAX`.
    pub fn read_line_bytes(&mut self) -> Option<Vec<u8>> {
        if !self.backend.supports_read() && !self.backend.supports_block() {
            return None;
        }

        // BOM detection at offset 0
        if self.tell() == 0 {
            let bom = {
                let peeked = self.peek(2).ok()?;
                if peeked.is_empty() {
                    return None;
                }
                if peeked.len() >= 2 {
                    Some([peeked[0], peeked[1]])
                } else {
                    None
                }
            };
            self.text.reset();
            if let Some(bom) = bom {
                if &bom == b"\xFF\xFE" {
                    self.text.encoding = StreamTextEncoding::Utf16Le;
                    self.text.char_width = 2;
                    self.text.little_endian = true;
                } else if &bom == b"\xFE\xFF" {
                    self.text.encoding = StreamTextEncoding::Utf16Be;
                    self.text.char_width = 2;
                    self.text.little_endian = false;
                }
            }
        }

        let char_width = self.text.char_width;
        let little_endian = self.text.little_endian;
        let mut line_bytes = 0usize;

        loop {
            let probe = if line_bytes == 0 {
                STREAM_PROBE_LINE
            } else {
                (line_bytes.saturating_mul(2)).min(STREAM_LINE_MAX)
            };

            let peeked_len = {
                let data = self.peek(probe).ok()?;
                if data.is_empty() {
                    return None;
                }
                data.len()
            };

            // Lone incomplete UTF-16 byte at EOF
            if peeked_len < char_width {
                debug_assert_eq!(char_width, 2);
                let mut inc = [0u8; 1];
                let _ = self.read(&mut inc);
                return None;
            }

            let aligned_len = peeked_len - (peeked_len % char_width);
            if aligned_len == line_bytes {
                break;
            }
            debug_assert!(aligned_len > line_bytes);

            let eol_offset = {
                let data = self.peek(aligned_len).ok()?;
                let cur = &data[line_bytes..aligned_len];
                find_eol_offset(cur, char_width, little_endian)
            };

            if let Some(rel_pos) = eol_offset {
                line_bytes = line_bytes + rel_pos + char_width;
                break;
            }

            line_bytes = aligned_len;
            if line_bytes >= STREAM_LINE_MAX {
                return None;
            }
        }

        if line_bytes == 0 {
            return None;
        }

        let mut out = if char_width == 1 {
            let mut buf = vec![0u8; line_bytes];
            let got = self.read(&mut buf);
            if got == 0 {
                return None;
            }
            buf.truncate(got);
            buf
        } else {
            let converted = {
                let raw = self.peek(line_bytes).ok()?;
                if raw.len() < line_bytes {
                    return None;
                }
                decode_utf16_bytes(&raw[..line_bytes], little_endian)
            };
            let skipped = self.skip(line_bytes);
            if skipped == 0 {
                return None;
            }
            converted
        };

        while let Some(&last) = out.last() {
            if last == b'\r' || last == b'\n' {
                out.pop();
            } else {
                break;
            }
        }

        Some(out)
    }

    /// Reads a line as a UTF-8 `String` (`vlc_stream_ReadLine`), using lossy conversion if
    /// an 8-bit stream contains non-UTF-8 bytes.
    pub fn read_line(&mut self) -> Option<String> {
        let bytes = self.read_line_bytes()?;
        Some(match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
        })
    }

    // Convenience wrappers mirroring inline helpers in `include/vlc_stream.h`.

    pub fn can_seek(&mut self) -> bool {
        matches!(self.control(StreamQuery::CanSeek), Ok(StreamControlValue::Bool(true)))
    }

    pub fn can_fastseek(&mut self) -> bool {
        matches!(
            self.control(StreamQuery::CanFastSeek),
            Ok(StreamControlValue::Bool(true))
        )
    }

    pub fn can_pause(&mut self) -> bool {
        matches!(
            self.control(StreamQuery::CanPause),
            Ok(StreamControlValue::Bool(true))
        )
    }

    pub fn can_control_pace(&mut self) -> bool {
        matches!(
            self.control(StreamQuery::CanControlPace),
            Ok(StreamControlValue::Bool(true))
        )
    }

    pub fn pts_delay(&mut self) -> VlcTick {
        match self.control(StreamQuery::GetPtsDelay) {
            Ok(StreamControlValue::Tick(t)) => t,
            _ => DEFAULT_PTS_DELAY,
        }
    }

    pub fn size(&mut self) -> VlcResult<u64> {
        match self.control(StreamQuery::GetSize)? {
            StreamControlValue::U64(sz) => Ok(sz),
            _ => Err(VlcError::Generic("unexpected control value".to_string())),
        }
    }
}

/// Searches `cur` for `<LF>` first, falling back to `<CR>`, matching `stream.c` lines 308-345.
fn find_eol_offset(cur: &[u8], char_width: usize, little_endian: bool) -> Option<usize> {
    if char_width == 1 {
        if let Some(pos) = cur.iter().position(|&b| b == b'\n') {
            return Some(pos);
        }
        return cur.iter().position(|&b| b == b'\r');
    }

    debug_assert_eq!(char_width, 2);
    let lf = if little_endian {
        [0x0A, 0x00]
    } else {
        [0x00, 0x0A]
    };
    let cr = if little_endian {
        [0x0D, 0x00]
    } else {
        [0x00, 0x0D]
    };

    for (idx, pair) in cur.chunks_exact(2).enumerate() {
        if pair == lf {
            return Some(idx * 2);
        }
    }
    for (idx, pair) in cur.chunks_exact(2).enumerate() {
        if pair == cr {
            return Some(idx * 2);
        }
    }
    None
}

/// Decodes a UTF-16LE or UTF-16BE byte slice into UTF-8 bytes, mirroring `vlc_iconv`.
/// Stops cleanly if an invalid surrogate sequence is encountered (matching C behavior where
/// `vlc_iconv` errors and resets).
fn decode_utf16_bytes(bytes: &[u8], little_endian: bool) -> Vec<u8> {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let u = if little_endian {
            u16::from_le_bytes([pair[0], pair[1]])
        } else {
            u16::from_be_bytes([pair[0], pair[1]])
        };
        units.push(u);
    }

    let mut out = String::with_capacity(bytes.len() * 3 / 2);
    for decoded in std::char::decode_utf16(units) {
        match decoded {
            Ok(ch) => out.push(ch),
            Err(_) => break,
        }
    }
    out.into_bytes()
}

// ---------------------------------------------------------------------------
// Idiomatic C-named free function wrappers matching `src/input/stream.c`
// ---------------------------------------------------------------------------

pub fn vlc_stream_custom_new<B: StreamBackend>(backend: B, type_name: &str) -> Stream<B> {
    Stream::custom_new(backend, type_name)
}

pub fn vlc_stream_common_new<B: StreamBackend>(backend: B) -> Stream<B> {
    Stream::custom_new(backend, "stream")
}

pub fn vlc_stream_delete<B: StreamBackend>(stream: Stream<B>) {
    drop(stream);
}

pub fn vlc_stream_read_partial<B: StreamBackend>(
    stream: &mut Stream<B>,
    buf: &mut [u8],
) -> StreamReadStatus {
    stream.read_partial(buf)
}

pub fn vlc_stream_read<B: StreamBackend>(stream: &mut Stream<B>, buf: &mut [u8]) -> usize {
    stream.read(buf)
}

pub fn vlc_stream_peek<B: StreamBackend>(stream: &mut Stream<B>, len: usize) -> VlcResult<&[u8]> {
    stream.peek(len)
}

pub fn vlc_stream_read_block<B: StreamBackend>(stream: &mut Stream<B>) -> Option<VlcFrame> {
    stream.read_block()
}

pub fn vlc_stream_tell<B: StreamBackend>(stream: &Stream<B>) -> u64 {
    stream.tell()
}

pub fn vlc_stream_eof<B: StreamBackend>(stream: &Stream<B>) -> bool {
    stream.eof()
}

pub fn vlc_stream_seek<B: StreamBackend>(stream: &mut Stream<B>, offset: u64) -> VlcResult<()> {
    stream.seek(offset)
}

pub fn vlc_stream_va_control<B: StreamBackend>(
    stream: &mut Stream<B>,
    query: StreamQuery,
) -> VlcResult<StreamControlValue> {
    stream.control(query)
}

pub fn vlc_stream_block<B: StreamBackend>(stream: &mut Stream<B>, size: usize) -> Option<VlcFrame> {
    stream.block(size)
}

pub fn vlc_stream_read_line<B: StreamBackend>(stream: &mut Stream<B>) -> Option<String> {
    stream.read_line()
}

pub fn vlc_stream_read_dir<B: StreamBackend>(
    stream: &mut Stream<B>,
    node: &mut StreamDirNode,
) -> VlcResult<()> {
    stream.read_dir(node)
}

/// Opens a stream from a URL via a caller-supplied opener (`vlc_stream_NewURL`).
pub fn vlc_stream_new_url<B, F>(url: &str, opener: F) -> Option<Stream<B>>
where
    B: StreamBackend,
    F: FnOnce(&str) -> Option<Stream<B>>,
{
    if url.is_empty() {
        return None;
    }
    let mut s = opener(url)?;
    if s.url.is_none() {
        s.url = Some(url.to_string());
    }
    Some(s)
}

/// Opens a stream from an MRL and parses any `#` stream-extractor fragment (`vlc_stream_NewMRL`).
pub fn vlc_stream_new_mrl<B, F, A>(
    mrl: &str,
    opener: F,
    mut attach_extractors: A,
) -> Option<Stream<B>>
where
    B: StreamBackend,
    F: FnOnce(&str) -> Option<Stream<B>>,
    A: FnMut(Stream<B>, &StreamMrlInfo) -> VlcResult<Stream<B>>,
{
    let stream = vlc_stream_new_url(mrl, opener)?;
    let Some(hash_idx) = mrl.find('#') else {
        return Some(stream);
    };
    let info = split_mrl_fragment(&mrl[hash_idx + 1..]).ok()?;
    attach_extractors(stream, &info).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_read_peek_and_seek_within_peek_window() {
        let data = b"0123456789abcdef".to_vec();
        // Force small 3-byte backend reads to exercise loop & peek growth.
        let mut s = Stream::new(MemoryStreamBackend::new(data).with_chunk_limit(3));

        assert_eq!(vlc_stream_tell(&s), 0);
        assert!(!vlc_stream_eof(&s));

        // Peek 6 bytes; offset must remain 0.
        assert_eq!(vlc_stream_peek(&mut s, 6).unwrap(), b"012345");
        assert_eq!(vlc_stream_tell(&s), 0);

        // Expand peek buffer to 10 bytes.
        assert_eq!(vlc_stream_peek(&mut s, 10).unwrap(), b"0123456789");
        assert_eq!(vlc_stream_tell(&s), 0);

        // Seek forward within peek buffer (0 -> 4) without hitting backend seek.
        vlc_stream_seek(&mut s, 4).unwrap();
        assert_eq!(vlc_stream_tell(&s), 4);
        assert_eq!(vlc_stream_peek(&mut s, 4).unwrap(), b"4567");

        // Read 4 bytes from peek buffer, then skip 2, then read remainder.
        let mut buf = [0u8; 4];
        assert_eq!(vlc_stream_read(&mut s, &mut buf), 4);
        assert_eq!(&buf, b"4567");
        assert_eq!(s.skip(2), 2);
        assert_eq!(vlc_stream_tell(&s), 10);

        let mut tail = [0u8; 16];
        let n = vlc_stream_read(&mut s, &mut tail);
        assert_eq!(n, 6);
        assert_eq!(&tail[..n], b"abcdef");
        assert!(vlc_stream_eof(&s));
    }

    #[test]
    fn test_block_backend_retry_and_vlc_stream_block() {
        let backend = BlockStreamBackend::new([
            None, // transient retry
            Some(VlcFrame::new(b"hello ".to_vec())),
            None, // transient retry
            Some(VlcFrame::new(b"world!".to_vec())),
        ]);
        let mut s = vlc_stream_common_new(backend);

        // Partial read retries over initial `None` or returns Retry on read_partial?
        // read_partial returns Retry on `None`; read loops over Retry.
        let mut tmp = [0u8; 2];
        assert_eq!(vlc_stream_read_partial(&mut s, &mut tmp), StreamReadStatus::Retry);
        assert_eq!(
            vlc_stream_read_partial(&mut s, &mut tmp),
            StreamReadStatus::Data(2)
        );
        assert_eq!(&tmp, b"he");

        // `vlc_stream_block` loops over Retry and gathers remaining 10 bytes.
        let frame = vlc_stream_block(&mut s, 10).unwrap();
        assert_eq!(&frame.data, b"llo world!");
        assert_eq!(vlc_stream_tell(&s), 12);

        // Next read hits EOF.
        assert!(vlc_stream_read_block(&mut s).is_none());
        assert!(vlc_stream_eof(&s));
    }

    #[test]
    fn test_read_line_utf8_and_utf16_bom() {
        // UTF-8 with \r\n, \n, \r, and EOF without newline
        let utf8_data = b"first\r\nsecond\nthird\rfourth".to_vec();
        let mut s8 = Stream::new(MemoryStreamBackend::new(utf8_data));
        assert_eq!(vlc_stream_read_line(&mut s8).as_deref(), Some("first"));
        assert_eq!(vlc_stream_read_line(&mut s8).as_deref(), Some("second"));
        assert_eq!(vlc_stream_read_line(&mut s8).as_deref(), Some("third"));
        assert_eq!(vlc_stream_read_line(&mut s8).as_deref(), Some("fourth"));
        assert_eq!(vlc_stream_read_line(&mut s8), None);

        // UTF-16LE with BOM (0xFF 0xFE) + "A\nB" + stray trailing byte 0x7F
        let mut utf16le: Vec<u8> = Vec::new();
        for u in [0xFEFFu16, b'A' as u16, b'\n' as u16, b'B' as u16] {
            utf16le.extend_from_slice(&u.to_le_bytes());
        }
        utf16le.push(0x7F); // incomplete trailing UTF-16 byte at EOF

        let mut s16 = Stream::new(MemoryStreamBackend::new(utf16le));
        let line1 = vlc_stream_read_line(&mut s16).unwrap();
        assert_eq!(line1.trim_start_matches('\u{FEFF}'), "A");
        assert_eq!(vlc_stream_read_line(&mut s16).as_deref(), Some("B"));
        assert_eq!(vlc_stream_read_line(&mut s16), None);
    }

    #[test]
    fn test_control_queries_and_title_reset() {
        let mut meta = VlcMeta::new();
        meta.set("title", "TestTrack");
        let backend = MemoryStreamBackend::new(b"abcdefgh".to_vec())
            .with_content_type("audio/mpeg")
            .with_meta(meta);
        let mut s = Stream::new(backend);

        assert!(s.can_seek());
        assert!(s.can_fastseek());
        assert!(s.can_pause());
        assert!(s.can_control_pace());
        assert_eq!(s.pts_delay(), DEFAULT_PTS_DELAY);
        assert_eq!(s.size().unwrap(), 8);

        assert_eq!(
            vlc_stream_va_control(&mut s, StreamQuery::GetContentType).unwrap(),
            StreamControlValue::String("audio/mpeg".to_string())
        );

        // Populate peek & advance offset, then verify SetTitle resets offset & peek.
        assert_eq!(vlc_stream_peek(&mut s, 4).unwrap(), b"abcd");
        let mut buf = [0u8; 2];
        assert_eq!(vlc_stream_read(&mut s, &mut buf), 2);
        assert_eq!(vlc_stream_tell(&s), 2);

        vlc_stream_va_control(&mut s, StreamQuery::SetTitle(1)).unwrap();
        assert_eq!(vlc_stream_tell(&s), 0);
        assert_eq!(
            vlc_stream_va_control(&mut s, StreamQuery::GetTitle).unwrap(),
            StreamControlValue::U32(1)
        );
        assert_eq!(vlc_stream_peek(&mut s, 4).unwrap(), b"abcd");
    }

    #[test]
    fn test_kill_and_mrl_fragment_splitting() {
        let mut s = Stream::new(MemoryStreamBackend::new(b"123456".to_vec()));
        s.kill();
        let mut out = [0u8; 4];
        assert_eq!(vlc_stream_read(&mut s, &mut out), 0);
        assert!(vlc_stream_read_block(&mut s).is_none());
        assert!(vlc_stream_eof(&s));

        let mrl_info = split_mrl_fragment("!/zip://archive.zip!/track01.mp3#t=10").unwrap();
        assert_eq!(
            mrl_info.identifiers,
            vec!["zip://archive.zip", "track01.mp3"]
        );
        assert_eq!(mrl_info.extra.as_deref(), Some("t=10"));

        let mut attached_ids = Vec::new();
        let opened = vlc_stream_new_mrl(
            "file:///tmp/test.zip#!/inner.txt",
            |url| Some(Stream::new(MemoryStreamBackend::new(url.as_bytes().to_vec()))),
            |stream, info| {
                attached_ids = info.identifiers.clone();
                Ok(stream)
            },
        );
        assert!(opened.is_some());
        assert_eq!(attached_ids, vec!["inner.txt"]);
    }
}
