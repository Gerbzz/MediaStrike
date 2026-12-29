//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/Chunk.cpp`
//! (with companion interface contracts from `Chunk.h`, `BytesRange.hpp`,
//! `ConnectionParams.hpp`, `HTTPConnection.hpp`, `HTTPConnectionManager.h`, and `ID.hpp`).
//!
//! Upstream provenance:
//! - `modules/demux/adaptive/http/Chunk.cpp`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

/// Frame header flag matching `BLOCK_FLAG_HEADER` (`VLC_FRAME_FLAG_HEADER` in `vlc_frame.h`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Maximum HTTP redirect hops followed by `HTTPChunkSource::prepare` (`http::MAX_REDIRECTS`).
pub const MAX_REDIRECTS: usize = 3;

/// Default block read size for HTTP chunks (`HTTPChunkSource::CHUNK_SIZE`).
pub const HTTP_CHUNK_SIZE: usize = 32768;

/// Storage cache key for buffered HTTP chunks (`adaptive::http::StorageID`).
pub type StorageId = String;

/// Classification of adaptive HTTP chunks (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Segment,
    Init,
    Index,
    Playlist,
    Key,
}

/// HTTP request outcome (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RequestStatus {
    #[default]
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    GenericError,
}

/// Adaptive stream/representation identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId {
    id: String,
}

impl AdaptiveId {
    pub fn from_str(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    pub fn from_u64(id: u64) -> Self {
        Self { id: id.to_string() }
    }

    pub fn as_str(&self) -> &str {
        &self.id
    }

    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }
}

/// Inclusive/exclusive HTTP byte range (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
    /// Default constructs an invalid range (`start = 2, end = 1`), matching `BytesRange.cpp`.
    fn default() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }
}

impl BytesRange {
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    pub const fn is_valid(&self) -> bool {
        if self.bytes_end < self.bytes_start {
            self.bytes_end == 0
        } else {
            true
        }
    }

    pub const fn get_start_byte(&self) -> usize {
        self.bytes_start
    }

    pub const fn get_end_byte(&self) -> usize {
        self.bytes_end
    }
}

/// Parsed HTTP connection parameters (`adaptive::http::ConnectionParams`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
    use_access: bool,
}

impl Default for ConnectionParams {
    fn default() -> Self {
        Self {
            uri: String::new(),
            scheme: String::new(),
            hostname: String::new(),
            path: String::new(),
            port: 80,
            use_access: false,
        }
    }
}

impl ConnectionParams {
    pub fn new(uri: impl Into<String>) -> Self {
        let mut params = Self {
            uri: uri.into(),
            ..Self::default()
        };
        params.parse();
        params
    }

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    pub fn get_url(&self) -> &str {
        &self.uri
    }

    pub fn get_scheme(&self) -> &str {
        &self.scheme
    }

    pub fn get_hostname(&self) -> &str {
        &self.hostname
    }

    pub fn get_path(&self) -> &str {
        &self.path
    }

    pub fn get_port(&self) -> u16 {
        self.port
    }

    pub fn is_local(&self) -> bool {
        self.scheme != "http" && self.scheme != "https"
    }

    pub fn set_path(&mut self, path: &str) {
        self.path = path.to_string();
        let mut composed = String::new();
        if !self.scheme.is_empty() {
            composed.push_str(&self.scheme);
            composed.push_str("://");
        }
        if !self.hostname.is_empty() {
            if self.hostname.contains(':') && !self.hostname.starts_with('[') {
                composed.push('[');
                composed.push_str(&self.hostname);
                composed.push(']');
            } else {
                composed.push_str(&self.hostname);
            }
            let non_default_port = (self.port != 80 && self.scheme == "http")
                || (self.port != 443 && self.scheme == "https");
            if non_default_port && self.port != 0 {
                composed.push(':');
                composed.push_str(&self.port.to_string());
            }
        }
        composed.push_str(path);
        self.uri = composed;
    }

    fn parse(&mut self) {
        let raw = self.uri.as_str();
        let Some(scheme_end) = raw.find("://") else {
            self.path = raw.to_string();
            self.port = 80;
            return;
        };

        self.scheme = raw[..scheme_end].to_ascii_lowercase();
        let rest = &raw[scheme_end + 3..];

        let (authority, path_and_query) = match rest.find(['/', '?', '#']) {
            Some(idx) => {
                let tail = &rest[idx..];
                let path = match tail.find('#') {
                    Some(frag) => &tail[..frag],
                    None => tail,
                };
                (&rest[..idx], path)
            }
            None => (rest, ""),
        };

        self.path = path_and_query.to_string();

        let host_port = match authority.rfind('@') {
            Some(at) => &authority[at + 1..],
            None => authority,
        };

        let mut parsed_port: Option<u16> = None;
        if let Some(stripped) = host_port.strip_prefix('[') {
            if let Some(close) = stripped.find(']') {
                self.hostname = stripped[..close].to_string();
                let after = &stripped[close + 1..];
                if let Some(port_str) = after.strip_prefix(':') {
                    parsed_port = port_str.parse::<u16>().ok().filter(|&p| p != 0);
                }
            } else {
                self.hostname = host_port.to_string();
            }
        } else if let Some(colon) = host_port.rfind(':') {
            if let Ok(p) = host_port[colon + 1..].parse::<u16>() {
                self.hostname = host_port[..colon].to_string();
                if p != 0 {
                    parsed_port = Some(p);
                }
            } else {
                self.hostname = host_port.to_string();
            }
        } else {
            self.hostname = host_port.to_string();
        }

        self.port = parsed_port.unwrap_or(if self.scheme == "https" { 443 } else { 80 });
    }
}

/// Abstract HTTP transport connection (`adaptive::http::AbstractConnection`).
pub trait HttpConnection: Send {
    fn request(&mut self, path: &str, range: &BytesRange) -> RequestStatus;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn get_content_length(&self) -> usize;
    fn get_bytes_read(&self) -> usize;
    fn get_content_type(&self) -> &str;
    fn get_redirection(&self) -> Option<ConnectionParams>;
    fn set_used(&mut self, used: bool);
}

/// Connection & download manager contract (`adaptive::http::AbstractConnectionManager`).
pub trait ConnectionManager: Send + Sync {
    fn get_connection(&self, params: &mut ConnectionParams) -> Option<Box<dyn HttpConnection>>;
    fn make_source(
        &self,
        url: &str,
        id: &AdaptiveId,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> Option<Box<dyn ChunkSource>>;
    fn recycle_source(&self, storage_id: &StorageId);
    fn start(&self, storage_id: &StorageId);
    fn cancel(&self, storage_id: &StorageId);
    fn update_download_rate(
        &self,
        id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    );
}

/// Monotonic microsecond clock matching `vlc_tick_now()`.
fn vlc_tick_now() -> VlcTick {
    static START: OnceLock<Instant> = OnceLock::new();
    let base = START.get_or_init(Instant::now);
    let micros = base.elapsed().as_micros();
    let max_delta = (i64::MAX - VLC_TICK_0) as u128;
    VLC_TICK_0 + micros.min(max_delta) as i64
}

/// Unified readable chunk interface (`adaptive::http::ChunkInterface`).
pub trait ChunkInterface {
    fn get_content_type(&self) -> String;
    fn get_request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, size: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn get_bytes_read(&self) -> usize;
}

/// Chunk data source interface (`adaptive::http::AbstractChunkSource`).
pub trait ChunkSource: ChunkInterface + Send {
    fn get_bytes_range(&self) -> BytesRange;
    fn get_chunk_type(&self) -> ChunkType;
    fn get_storage_id(&self) -> &StorageId;
    fn recycle(&mut self);
}

/// Base metadata state for chunk sources (`adaptive::http::AbstractChunkSource`).
#[derive(Debug, Clone)]
pub struct AbstractChunkSource {
    store_id: StorageId,
    chunk_type: ChunkType,
    request_status: RequestStatus,
    content_length: usize,
    bytes_range: BytesRange,
}

impl AbstractChunkSource {
    pub fn new(chunk_type: ChunkType, range: BytesRange) -> Self {
        let mut content_length = 0;
        if range.is_valid() && range.get_end_byte() != 0 {
            content_length = range.get_end_byte().saturating_sub(range.get_start_byte());
        }
        Self {
            store_id: String::new(),
            chunk_type,
            request_status: RequestStatus::Success,
            content_length,
            bytes_range: range,
        }
    }

    pub fn get_bytes_range(&self) -> &BytesRange {
        &self.bytes_range
    }

    pub fn get_content_type(&self) -> String {
        String::new()
    }

    pub fn get_request_status(&self) -> RequestStatus {
        self.request_status
    }

    pub fn get_storage_id(&self) -> &StorageId {
        &self.store_id
    }

    pub fn get_chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    pub fn get_content_length(&self) -> usize {
        self.content_length
    }
}

/// Download callback invoked by `AbstractChunk::do_read` (`AbstractChunk::onDownload`).
pub type DownloadCallback = Box<dyn FnMut(&mut VlcFrame) + Send>;

/// Chunk wrapper managing header flagging, byte accounting, and source recycling (`AbstractChunk`).
pub struct AbstractChunk {
    source: Option<Box<dyn ChunkSource>>,
    bytes_read: usize,
    on_download: DownloadCallback,
}

impl AbstractChunk {
    pub fn new(source: Box<dyn ChunkSource>, on_download: DownloadCallback) -> Self {
        Self {
            source: Some(source),
            bytes_read: 0,
            on_download,
        }
    }

    pub fn with_noop_download(source: Box<dyn ChunkSource>) -> Self {
        Self::new(source, Box::new(|_| {}))
    }

    pub fn get_start_byte_in_file(&self) -> u64 {
        let Some(source) = self.source.as_ref() else {
            return 0;
        };
        let range = source.get_bytes_range();
        if !range.is_valid() {
            return 0;
        }
        range.get_start_byte() as u64
    }

    pub fn get_storage_id(&self) -> Option<&StorageId> {
        self.source.as_ref().map(|s| s.get_storage_id())
    }

    fn do_read(&mut self, size: usize, is_block: bool) -> Option<VlcFrame> {
        let source = self.source.as_mut()?;
        let mut block = if is_block {
            source.read_block()
        } else {
            source.read(size)
        }?;

        if self.bytes_read == 0 {
            block.flags |= BLOCK_FLAG_HEADER;
        }
        self.bytes_read += block.data.len();
        (self.on_download)(&mut block);
        block.flags &= !BLOCK_FLAG_HEADER;

        Some(block)
    }
}

impl Drop for AbstractChunk {
    fn drop(&mut self) {
        if let Some(mut source) = self.source.take() {
            source.recycle();
        }
    }
}

impl ChunkInterface for AbstractChunk {
    fn get_content_type(&self) -> String {
        self.source
            .as_ref()
            .map_or_else(String::new, |s| s.get_content_type())
    }

    fn get_request_status(&self) -> RequestStatus {
        self.source
            .as_ref()
            .map_or(RequestStatus::GenericError, |s| s.get_request_status())
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        self.do_read(0, true)
    }

    fn read(&mut self, size: usize) -> Option<VlcFrame> {
        self.do_read(size, false)
    }

    fn has_more_data(&self) -> bool {
        self.source.as_ref().is_some_and(|s| s.has_more_data())
    }

    fn get_bytes_read(&self) -> usize {
        self.bytes_read
    }
}

struct HttpChunkSourceInner {
    base: AbstractChunkSource,
    connection: Option<Box<dyn HttpConnection>>,
    consumed: usize,
    prepared: bool,
    eof: bool,
    source_id: AdaptiveId,
    request_start_time: VlcTick,
    response_time: VlcTick,
    download_end_time: VlcTick,
    params: ConnectionParams,
    use_access: bool,
}

impl HttpChunkSourceInner {
    fn new(
        url: &str,
        id: AdaptiveId,
        chunk_type: ChunkType,
        range: BytesRange,
        access: bool,
    ) -> Self {
        let mut base = AbstractChunkSource::new(chunk_type, range);
        base.store_id = HttpChunkSource::make_storage_id(url, &range);
        let mut inner = Self {
            base,
            connection: None,
            consumed: 0,
            prepared: false,
            eof: false,
            source_id: id,
            request_start_time: VLC_TICK_INVALID,
            response_time: VLC_TICK_INVALID,
            download_end_time: VLC_TICK_INVALID,
            params: ConnectionParams::default(),
            use_access: access,
        };
        if !inner.init(url) {
            inner.eof = true;
        }
        inner
    }

    fn init(&mut self, url: &str) -> bool {
        self.params = ConnectionParams::new(url);
        self.params.set_use_access(self.use_access);

        if self.params.get_scheme() != "http" && self.params.get_scheme() != "https" {
            return false;
        }
        if self.params.get_path().is_empty() || self.params.get_hostname().is_empty() {
            return false;
        }
        true
    }

    fn prepare(&mut self, conn_manager: Option<&Arc<dyn ConnectionManager>>) -> bool {
        if self.prepared {
            return true;
        }
        let Some(manager) = conn_manager else {
            return false;
        };

        let mut conn_params = self.params.clone();
        self.request_start_time = vlc_tick_now();

        let mut redirects = 0;
        while redirects < MAX_REDIRECTS {
            redirects += 1;

            if self.connection.is_none() {
                self.connection = manager.get_connection(&mut conn_params);
                if self.connection.is_none() {
                    break;
                }
            }

            let status = {
                let conn = self.connection.as_mut().expect("checked is_some");
                conn.request(conn_params.get_path(), &self.base.bytes_range)
            };
            self.base.request_status = status;

            if status != RequestStatus::Success {
                if status == RequestStatus::Redirection {
                    let redir = self
                        .connection
                        .as_ref()
                        .and_then(|c| c.get_redirection());
                    if let Some(mut conn) = self.connection.take() {
                        conn.set_used(false);
                    }
                    if let Some(next_params) = redir {
                        if !next_params.get_url().is_empty() {
                            conn_params = next_params;
                            continue;
                        }
                    }
                }
                break;
            }

            if let Some(conn) = self.connection.as_ref() {
                self.base.content_length = conn.get_content_length();
            }
            self.prepared = true;
            self.response_time = vlc_tick_now();
            return true;
        }

        false
    }
}

/// Direct HTTP chunk source (`adaptive::http::HTTPChunkSource`).
pub struct HttpChunkSource {
    conn_manager: Option<Arc<dyn ConnectionManager>>,
    store_id: StorageId,
    chunk_type: ChunkType,
    bytes_range: BytesRange,
    lock: Mutex<HttpChunkSourceInner>,
}

impl HttpChunkSource {
    pub const CHUNK_SIZE: usize = HTTP_CHUNK_SIZE;

    pub fn new(
        url: &str,
        manager: Option<Arc<dyn ConnectionManager>>,
        id: AdaptiveId,
        chunk_type: ChunkType,
        range: BytesRange,
        access: bool,
    ) -> Self {
        let inner = HttpChunkSourceInner::new(url, id, chunk_type, range, access);
        let store_id = inner.base.store_id.clone();
        Self {
            conn_manager: manager,
            store_id,
            chunk_type,
            bytes_range: range,
            lock: Mutex::new(inner),
        }
    }

    pub fn make_storage_id(url: &str, range: &BytesRange) -> StorageId {
        format!("{}{}@{url}", range.get_start_byte(), range.get_end_byte())
    }

    pub fn prepare(&mut self) -> bool {
        let Ok(mut inner) = self.lock.lock() else {
            return false;
        };
        inner.prepare(self.conn_manager.as_ref())
    }

    pub fn uses_access(&self) -> bool {
        self.lock
            .lock()
            .map_or(false, |inner| inner.use_access)
    }

    pub fn set_use_access(&self, use_access: bool) {
        if let Ok(mut inner) = self.lock.lock() {
            inner.use_access = use_access;
            inner.params.set_use_access(use_access);
        }
    }
}

impl Drop for HttpChunkSource {
    fn drop(&mut self) {
        if let Ok(mut inner) = self.lock.lock() {
            if let Some(mut conn) = inner.connection.take() {
                conn.set_used(false);
            }
        }
    }
}

impl ChunkInterface for HttpChunkSource {
    fn get_content_type(&self) -> String {
        let Ok(inner) = self.lock.lock() else {
            return String::new();
        };
        inner
            .connection
            .as_ref()
            .map_or_else(String::new, |c| c.get_content_type().to_string())
    }

    fn get_request_status(&self) -> RequestStatus {
        self.lock
            .lock()
            .map_or(RequestStatus::GenericError, |inner| inner.base.request_status)
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        self.read(Self::CHUNK_SIZE)
    }

    fn read(&mut self, mut readsize: usize) -> Option<VlcFrame> {
        let (rate_args, frame) = {
            let mut inner = self.lock.lock().ok()?;
            if !inner.prepare(self.conn_manager.as_ref()) {
                inner.eof = true;
                return None;
            }

            if inner.consumed == inner.base.content_length && inner.consumed > 0 {
                inner.eof = true;
                return None;
            }

            if inner.base.content_length != 0
                && readsize > inner.base.content_length.saturating_sub(inner.consumed)
            {
                readsize = inner.base.content_length.saturating_sub(inner.consumed);
            }

            let mut buf = vec![0u8; readsize];
            let read_res = match inner.connection.as_mut() {
                Some(conn) => conn.read(&mut buf),
                None => Err(VlcError::Io("no active HTTP connection".to_string())),
            };

            match read_res {
                Err(_) => {
                    inner.eof = true;
                    inner.download_end_time = vlc_tick_now();
                    return None;
                }
                Ok(ret) => {
                    buf.truncate(ret);
                    inner.consumed += ret;
                    if ret < readsize {
                        inner.eof = true;
                        inner.download_end_time = vlc_tick_now();
                    }
                    let conn_bytes_read = inner
                        .connection
                        .as_ref()
                        .map_or(0, |c| c.get_bytes_read());
                    let rate_args = if ret > 0
                        && conn_bytes_read > 0
                        && inner.download_end_time > inner.request_start_time
                        && inner.base.chunk_type == ChunkType::Segment
                    {
                        Some((
                            inner.source_id.clone(),
                            conn_bytes_read,
                            inner.download_end_time - inner.request_start_time,
                            inner.download_end_time - inner.response_time,
                        ))
                    } else {
                        None
                    };
                    (rate_args, VlcFrame::new(buf))
                }
            }
        };

        if let (Some(manager), Some((id, size, time, latency))) =
            (self.conn_manager.as_ref(), rate_args)
        {
            manager.update_download_rate(&id, size, time, latency);
        }

        Some(frame)
    }

    fn has_more_data(&self) -> bool {
        let Ok(inner) = self.lock.lock() else {
            return false;
        };
        if inner.eof {
            false
        } else if inner.base.content_length != 0 {
            inner.consumed < inner.base.content_length
        } else {
            true
        }
    }

    fn get_bytes_read(&self) -> usize {
        self.lock
            .lock()
            .map_or(0, |inner| inner.consumed)
    }
}

impl ChunkSource for HttpChunkSource {
    fn get_bytes_range(&self) -> BytesRange {
        self.bytes_range
    }

    fn get_chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    fn get_storage_id(&self) -> &StorageId {
        &self.store_id
    }

    fn recycle(&mut self) {
        if let Ok(mut inner) = self.lock.lock() {
            if let Some(mut conn) = inner.connection.take() {
                conn.set_used(false);
            }
        }
    }
}

struct BufferedSourceInner {
    source: HttpChunkSourceInner,
    blocks: Vec<VlcFrame>,
    read_index: usize,
    inblock_read_offset: usize,
    buffered: usize,
    done: bool,
    eof: bool,
    held: bool,
}

/// Asynchronous buffered HTTP chunk source (`adaptive::http::HTTPChunkBufferedSource`).
pub struct HttpChunkBufferedSource {
    conn_manager: Option<Arc<dyn ConnectionManager>>,
    store_id: StorageId,
    chunk_type: ChunkType,
    bytes_range: BytesRange,
    lock: Mutex<BufferedSourceInner>,
    avail: Condvar,
}

impl HttpChunkBufferedSource {
    pub fn new(
        url: &str,
        manager: Option<Arc<dyn ConnectionManager>>,
        id: AdaptiveId,
        chunk_type: ChunkType,
        range: BytesRange,
        access: bool,
    ) -> Self {
        let source = HttpChunkSourceInner::new(url, id, chunk_type, range, access);
        let store_id = source.base.store_id.clone();
        Self {
            conn_manager: manager,
            store_id,
            chunk_type,
            bytes_range: range,
            lock: Mutex::new(BufferedSourceInner {
                source,
                blocks: Vec::new(),
                read_index: 0,
                inblock_read_offset: 0,
                buffered: 0,
                done: false,
                eof: false,
                held: false,
            }),
            avail: Condvar::new(),
        }
    }

    pub fn is_done(&self) -> bool {
        self.lock.lock().map_or(true, |state| state.done)
    }

    pub fn hold(&self) {
        if let Ok(mut state) = self.lock.lock() {
            state.held = true;
        }
    }

    pub fn release(&self) {
        if let Ok(mut state) = self.lock.lock() {
            state.held = false;
            self.avail.notify_all();
        }
    }

    pub fn bufferize(&self, mut readsize: usize) {
        let (mut conn, source_id, chunk_type) = {
            let Ok(mut state) = self.lock.lock() else {
                return;
            };
            if !state.source.prepare(self.conn_manager.as_ref()) {
                state.done = true;
                state.eof = true;
                self.avail.notify_all();
                return;
            }

            if readsize < HTTP_CHUNK_SIZE {
                readsize = HTTP_CHUNK_SIZE;
            }
            if state.source.base.content_length != 0
                && readsize > state.source.base.content_length.saturating_sub(state.buffered)
            {
                readsize = state
                    .source
                    .base
                    .content_length
                    .saturating_sub(state.buffered);
            }

            let Some(conn) = state.source.connection.take() else {
                state.done = true;
                state.eof = true;
                self.avail.notify_all();
                return;
            };
            (conn, state.source.source_id.clone(), state.source.base.chunk_type)
        };

        let mut buf = vec![0u8; readsize];
        let read_res = conn.read(&mut buf);

        let mut rate_size = 0usize;
        let mut rate_time: VlcTick = 0;
        let mut rate_latency: VlcTick = 0;

        {
            let Ok(mut state) = self.lock.lock() else {
                return;
            };
            if state.source.connection.is_none() {
                state.source.connection = Some(conn);
            }

            match read_res {
                Ok(ret) if ret > 0 => {
                    buf.truncate(ret);
                    state.buffered += ret;
                    state.blocks.push(VlcFrame::new(buf));
                    let reached_end = ret < readsize
                        || (state.source.base.content_length != 0
                            && state.buffered >= state.source.base.content_length);
                    if reached_end {
                        state.done = true;
                        state.source.download_end_time = vlc_tick_now();
                        rate_size = state.buffered;
                        rate_time =
                            state.source.download_end_time - state.source.request_start_time;
                        rate_latency =
                            state.source.response_time - state.source.request_start_time;
                    }
                    self.avail.notify_all();
                }
                _ => {
                    state.done = true;
                    state.source.download_end_time = vlc_tick_now();
                    rate_size = state.buffered;
                    rate_time = state.source.download_end_time - state.source.request_start_time;
                    rate_latency = state.source.response_time - state.source.request_start_time;
                    self.avail.notify_all();
                }
            }
        }

        if rate_size > 0 && rate_time != 0 && chunk_type == ChunkType::Segment {
            if let Some(manager) = self.conn_manager.as_ref() {
                manager.update_download_rate(&source_id, rate_size, rate_time, rate_latency);
            }
        }
    }
}

impl Drop for HttpChunkBufferedSource {
    fn drop(&mut self) {
        if let Some(manager) = self.conn_manager.as_ref() {
            manager.cancel(&self.store_id);
        }

        if let Ok(mut state) = self.lock.lock() {
            state.done = true;
            while state.held {
                let Ok(next) = self.avail.wait(state) else {
                    return;
                };
                state = next;
            }
            state.blocks.clear();
            state.read_index = 0;
            state.buffered = 0;
            if let Some(mut conn) = state.source.connection.take() {
                conn.set_used(false);
            }
        }
    }
}

impl ChunkInterface for HttpChunkBufferedSource {
    fn get_content_type(&self) -> String {
        let Ok(state) = self.lock.lock() else {
            return String::new();
        };
        state
            .source
            .connection
            .as_ref()
            .map_or_else(String::new, |c| c.get_content_type().to_string())
    }

    fn get_request_status(&self) -> RequestStatus {
        self.lock
            .lock()
            .map_or(RequestStatus::GenericError, |state| {
                state.source.base.request_status
            })
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        let Ok(mut state) = self.lock.lock() else {
            return None;
        };

        while state.read_index >= state.blocks.len() && !state.done {
            let Ok(next) = self.avail.wait(state) else {
                return None;
            };
            state = next;
        }

        if state.read_index >= state.blocks.len() && state.done {
            let block = if !state.eof {
                Some(VlcFrame::new(Vec::new()))
            } else {
                None
            };
            state.eof = true;
            return block;
        }

        let block = state.blocks[state.read_index].clone();
        state.source.consumed += block.data.len();
        state.read_index += 1;
        state.inblock_read_offset = 0;
        if state.read_index >= state.blocks.len() && state.done {
            state.eof = true;
        }

        Some(block)
    }

    fn read(&mut self, mut readsize: usize) -> Option<VlcFrame> {
        let Ok(mut state) = self.lock.lock() else {
            return None;
        };

        while readsize > state.buffered.saturating_sub(state.source.consumed) && !state.done {
            let Ok(next) = self.avail.wait(state) else {
                return None;
            };
            state = next;
        }

        if readsize == 0 || state.buffered == state.source.consumed {
            state.eof = true;
            return None;
        }

        let mut out = Vec::with_capacity(readsize);
        let mut copied = 0usize;
        while state.buffered != 0 && readsize != 0 && state.read_index < state.blocks.len() {
            let cur_len = state.blocks[state.read_index].data.len();
            let avail_in_block = cur_len.saturating_sub(state.inblock_read_offset);
            let to_consume = avail_in_block.min(readsize);
            let start = state.inblock_read_offset;
            out.extend_from_slice(&state.blocks[state.read_index].data[start..start + to_consume]);
            copied += to_consume;
            readsize -= to_consume;
            state.inblock_read_offset += to_consume;
            if state.inblock_read_offset >= cur_len {
                state.read_index += 1;
                state.inblock_read_offset = 0;
            }
        }

        state.source.consumed += copied;

        if copied < readsize {
            state.eof = true;
        }

        Some(VlcFrame::new(out))
    }

    fn has_more_data(&self) -> bool {
        self.lock.lock().map_or(false, |state| !state.eof)
    }

    fn get_bytes_read(&self) -> usize {
        self.lock
            .lock()
            .map_or(0, |state| state.source.consumed)
    }
}

impl ChunkSource for HttpChunkBufferedSource {
    fn get_bytes_range(&self) -> BytesRange {
        self.bytes_range
    }

    fn get_chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    fn get_storage_id(&self) -> &StorageId {
        &self.store_id
    }

    fn recycle(&mut self) {
        if let Ok(mut state) = self.lock.lock() {
            state.read_index = 0;
            state.inblock_read_offset = 0;
            state.source.consumed = 0;
            state.source.base.content_length = state.buffered;
            state.eof = false;
        }
        if let Some(manager) = self.conn_manager.as_ref() {
            manager.recycle_source(&self.store_id);
        }
    }
}

/// High-level HTTP chunk created via a `ConnectionManager` (`adaptive::http::HTTPChunk`).
pub struct HttpChunk {
    inner: AbstractChunk,
}

impl HttpChunk {
    pub fn new(
        url: &str,
        manager: &dyn ConnectionManager,
        id: &AdaptiveId,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> Option<Self> {
        let source = manager.make_source(url, id, chunk_type, range)?;
        let storage_id = source.get_storage_id().clone();
        let inner = AbstractChunk::with_noop_download(source);
        manager.start(&storage_id);
        Some(Self { inner })
    }

    pub fn get_start_byte_in_file(&self) -> u64 {
        self.inner.get_start_byte_in_file()
    }
}

impl ChunkInterface for HttpChunk {
    fn get_content_type(&self) -> String {
        self.inner.get_content_type()
    }

    fn get_request_status(&self) -> RequestStatus {
        self.inner.get_request_status()
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        self.inner.read_block()
    }

    fn read(&mut self, size: usize) -> Option<VlcFrame> {
        self.inner.read(size)
    }

    fn has_more_data(&self) -> bool {
        self.inner.has_more_data()
    }

    fn get_bytes_read(&self) -> usize {
        self.inner.get_bytes_read()
    }
}

/// Lookahead-capable chunk wrapper (`adaptive::http::ProbeableChunk`).
pub struct ProbeableChunk {
    source: Box<dyn ChunkInterface>,
    peek_block: Option<VlcFrame>,
}

impl ProbeableChunk {
    pub fn new(source: Box<dyn ChunkInterface>) -> Self {
        Self {
            source,
            peek_block: None,
        }
    }

    pub fn peek(&mut self) -> &[u8] {
        if self.peek_block.is_none() {
            self.peek_block = self.source.read_block();
        }
        self.peek_block
            .as_ref()
            .map_or(&[], |b| b.data.as_slice())
    }
}

impl ChunkInterface for ProbeableChunk {
    fn get_content_type(&self) -> String {
        self.source.get_content_type()
    }

    fn get_request_status(&self) -> RequestStatus {
        self.source.get_request_status()
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        if let Some(block) = self.peek_block.take() {
            return Some(block);
        }
        self.source.read_block()
    }

    fn read(&mut self, sz: usize) -> Option<VlcFrame> {
        let Some(peek) = self.peek_block.as_mut() else {
            return self.source.read(sz);
        };

        if sz < peek.data.len() {
            let mut out = VlcFrame::new(peek.data[..sz].to_vec());
            out.flags = peek.flags;
            peek.flags = 0;
            peek.data.drain(..sz);
            Some(out)
        } else {
            let mut peek = self.peek_block.take().expect("checked is_some");
            if sz > peek.data.len() {
                if let Some(append) = self.source.read(sz - peek.data.len()) {
                    peek.data.extend_from_slice(&append.data);
                }
            }
            Some(peek)
        }
    }

    fn has_more_data(&self) -> bool {
        self.peek_block.is_some() || self.source.has_more_data()
    }

    fn get_bytes_read(&self) -> usize {
        let unconsumed = self.peek_block.as_ref().map_or(0, |b| b.data.len());
        self.source.get_bytes_read().saturating_sub(unconsumed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct MockConnection {
        content_type: String,
        content_length: usize,
        bytes_read: usize,
        payload: VecDeque<u8>,
        redirect: Option<ConnectionParams>,
        fail_read: bool,
        used_flag: Arc<AtomicBool>,
    }

    impl MockConnection {
        fn ok(content_type: &str, data: &[u8], used_flag: Arc<AtomicBool>) -> Self {
            Self {
                content_type: content_type.to_string(),
                content_length: data.len(),
                bytes_read: 0,
                payload: data.iter().copied().collect(),
                redirect: None,
                fail_read: false,
                used_flag,
            }
        }

        fn redirect(url: &str, used_flag: Arc<AtomicBool>) -> Self {
            Self {
                content_type: String::new(),
                content_length: 0,
                bytes_read: 0,
                payload: VecDeque::new(),
                redirect: Some(ConnectionParams::new(url)),
                fail_read: false,
                used_flag,
            }
        }
    }

    impl HttpConnection for MockConnection {
        fn request(&mut self, _path: &str, _range: &BytesRange) -> RequestStatus {
            if self.redirect.is_some() {
                RequestStatus::Redirection
            } else {
                RequestStatus::Success
            }
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.fail_read {
                return Err(VlcError::Io("mock read failure".to_string()));
            }
            let n = buf.len().min(self.payload.len());
            for slot in buf.iter_mut().take(n) {
                *slot = self.payload.pop_front().expect("bounded by len");
            }
            self.bytes_read += n;
            Ok(n)
        }

        fn get_content_length(&self) -> usize {
            self.content_length
        }

        fn get_bytes_read(&self) -> usize {
            self.bytes_read
        }

        fn get_content_type(&self) -> &str {
            &self.content_type
        }

        fn get_redirection(&self) -> Option<ConnectionParams> {
            self.redirect.clone()
        }

        fn set_used(&mut self, used: bool) {
            self.used_flag.store(used, Ordering::SeqCst);
        }
    }

    struct MockManager {
        connections: Mutex<VecDeque<Box<dyn HttpConnection>>>,
        recycled: Mutex<Vec<StorageId>>,
        rate_updates: AtomicUsize,
    }

    impl MockManager {
        fn new(conns: Vec<Box<dyn HttpConnection>>) -> Arc<Self> {
            Arc::new(Self {
                connections: Mutex::new(conns.into_iter().collect()),
                recycled: Mutex::new(Vec::new()),
                rate_updates: AtomicUsize::new(0),
            })
        }
    }

    impl ConnectionManager for MockManager {
        fn get_connection(&self, params: &mut ConnectionParams) -> Option<Box<dyn HttpConnection>> {
            if params.is_local() {
                return None;
            }
            self.connections.lock().ok()?.pop_front()
        }

        fn make_source(
            &self,
            _url: &str,
            _id: &AdaptiveId,
            _chunk_type: ChunkType,
            _range: &BytesRange,
        ) -> Option<Box<dyn ChunkSource>> {
            None
        }

        fn recycle_source(&self, storage_id: &StorageId) {
            if let Ok(mut list) = self.recycled.lock() {
                list.push(storage_id.clone());
            }
        }

        fn start(&self, _storage_id: &StorageId) {}
        fn cancel(&self, _storage_id: &StorageId) {}

        fn update_download_rate(
            &self,
            _id: &AdaptiveId,
            _size: usize,
            _time: VlcTick,
            _latency: VlcTick,
        ) {
            self.rate_updates.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn test_bytes_range_and_storage_id() {
        let invalid = BytesRange::default();
        assert!(!invalid.is_valid());
        let src_invalid = AbstractChunkSource::new(ChunkType::Init, invalid);
        assert_eq!(src_invalid.get_content_length(), 0);

        let valid = BytesRange::new(100, 356);
        assert!(valid.is_valid());
        let src_valid = AbstractChunkSource::new(ChunkType::Segment, valid);
        assert_eq!(src_valid.get_content_length(), 256);
        assert_eq!(src_valid.get_chunk_type(), ChunkType::Segment);
        assert_eq!(src_valid.get_request_status(), RequestStatus::Success);

        let sid = HttpChunkSource::make_storage_id("https://example.com/seg.m4s", &valid);
        assert_eq!(sid, "100356@https://example.com/seg.m4s");
    }

    #[test]
    fn test_http_chunk_source_redirect_and_read() {
        let u1 = Arc::new(AtomicBool::new(true));
        let u2 = Arc::new(AtomicBool::new(true));
        let manager = MockManager::new(vec![
            Box::new(MockConnection::redirect("https://cdn.example.com/final.mp4", u1.clone())),
            Box::new(MockConnection::ok("video/mp4", b"abcdef", u2.clone())),
        ]);

        let mut bad = HttpChunkSource::new(
            "ftp://example.com/file.mp4",
            Some(manager.clone()),
            AdaptiveId::from_u64(1),
            ChunkType::Segment,
            BytesRange::default(),
            false,
        );
        assert!(!bad.has_more_data());
        assert!(bad.read(4).is_none());

        let mut src = HttpChunkSource::new(
            "http://example.com/start.mp4",
            Some(manager),
            AdaptiveId::from_u64(2),
            ChunkType::Segment,
            BytesRange::default(),
            false,
        );
        assert!(src.has_more_data());

        let first = src.read(4).expect("first read");
        assert_eq!(&first.data, b"abcd");
        assert!(!u1.load(Ordering::SeqCst));
        assert_eq!(src.get_content_type(), "video/mp4");
        assert_eq!(src.get_bytes_read(), 4);
        assert!(src.has_more_data());

        let second = src.read(4).expect("second read clamped to remaining 2");
        assert_eq!(&second.data, b"ef");
        assert_eq!(src.get_bytes_read(), 6);
        assert!(!src.has_more_data());
        assert!(src.read(4).is_none());

        src.recycle();
        assert!(!u2.load(Ordering::SeqCst));
    }

    #[test]
    fn test_http_chunk_buffered_source_and_recycle() {
        let used = Arc::new(AtomicBool::new(true));
        let manager = MockManager::new(vec![Box::new(MockConnection::ok(
            "application/octet-stream",
            b"0123456789",
            used,
        ))]);

        let mut buffered = HttpChunkBufferedSource::new(
            "https://example.com/seg.ts",
            Some(manager.clone()),
            AdaptiveId::from_str("rep-0"),
            ChunkType::Segment,
            BytesRange::default(),
            false,
        );

        buffered.bufferize(1024);
        assert!(buffered.is_done());
        assert!(buffered.has_more_data());

        let part1 = buffered.read(4).expect("read 4");
        assert_eq!(&part1.data, b"0123");
        let part2 = buffered.read(6).expect("read 6");
        assert_eq!(&part2.data, b"456789");
        assert_eq!(buffered.get_bytes_read(), 10);

        // Next read_block after reaching end sees buffered blocks exhausted and yields empty block once.
        let tail = buffered.read_block().expect("eof sentinel block");
        assert!(tail.data.is_empty());
        assert!(!buffered.has_more_data());
        assert!(buffered.read_block().is_none());

        buffered.recycle();
        assert!(buffered.has_more_data());
        assert_eq!(buffered.get_bytes_read(), 0);
        let replayed = buffered.read_block().expect("replayed cached block");
        assert_eq!(&replayed.data, b"0123456789");
        assert_eq!(manager.recycled.lock().unwrap().len(), 1);
    }

    #[test]
    fn test_abstract_chunk_and_probeable_chunk() {
        let used = Arc::new(AtomicBool::new(true));
        let manager = MockManager::new(vec![Box::new(MockConnection::ok(
            "video/iso.segment",
            b"HEADER_PAYLOAD",
            used,
        ))]);

        let src = HttpChunkSource::new(
            "https://example.com/init.mp4",
            Some(manager),
            AdaptiveId::from_u64(9),
            ChunkType::Init,
            BytesRange::new(64, 78),
            false,
        );

        let seen_first_header = Arc::new(AtomicBool::new(false));
        let seen_second_header = Arc::new(AtomicBool::new(false));
        let c1 = seen_first_header.clone();
        let c2 = seen_second_header.clone();
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_cb = calls.clone();

        let chunk = AbstractChunk::new(
            Box::new(src),
            Box::new(move |frame| {
                let idx = calls_cb.fetch_add(1, Ordering::SeqCst);
                let has_hdr = (frame.flags & BLOCK_FLAG_HEADER) != 0;
                if idx == 0 {
                    c1.store(has_hdr, Ordering::SeqCst);
                } else {
                    c2.store(has_hdr, Ordering::SeqCst);
                }
            }),
        );
        assert_eq!(chunk.get_start_byte_in_file(), 64);

        let mut probeable = ProbeableChunk::new(Box::new(chunk));
        assert_eq!(probeable.peek(), b"HEADER_PAYLOAD");
        // Unconsumed peek bytes are subtracted from reported bytes read.
        assert_eq!(probeable.get_bytes_read(), 0);
        assert!(probeable.has_more_data());

        let head = probeable.read(6).expect("partial peek read");
        assert_eq!(&head.data, b"HEADER");
        assert_eq!(probeable.get_bytes_read(), 6);
        assert!(seen_first_header.load(Ordering::SeqCst));
        assert!(!seen_second_header.load(Ordering::SeqCst));

        let rest = probeable.read_block().expect("remaining peek block");
        assert_eq!(&rest.data, b"_PAYLOAD");
        assert_eq!(probeable.get_bytes_read(), 14);
        assert!(!probeable.has_more_data());
    }
}
