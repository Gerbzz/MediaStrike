//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/Chunk.h`
//! (with self-contained companion types and state-machine logic from `Chunk.cpp`,
//! `BytesRange.hpp`, `ConnectionParams.hpp`, and `ID.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/http/Chunk.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as part of VideoLAN / VLC.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Frame header flag mirroring `VLC_FRAME_FLAG_HEADER` (`BLOCK_FLAG_HEADER`).
pub const VLC_FRAME_FLAG_HEADER: u32 = 0x0020;

/// Default read chunk size (`HTTPChunkSource::CHUNK_SIZE`).
pub const HTTP_CHUNK_SIZE: usize = 32768;

/// Maximum HTTP redirections followed by `HttpChunkSource::prepare`.
pub const HTTP_MAX_REDIRECTS: u32 = 5;

/// Storage identifier (`adaptive::http::StorageID`).
pub type StorageId = String;

/// Adaptive HTTP chunk classification (`adaptive::http::ChunkType`).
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

/// Inclusive byte range (`adaptive::http::BytesRange`).
///
/// A default-constructed range has `start = 2, end = 1`, which is invalid
/// (`is_valid() == false`). An open-ended range from `start` has `end == 0`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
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

/// Adaptive stream/source identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Id {
    id: String,
}

impl Default for Id {
    fn default() -> Self {
        Self::from_u64(0)
    }
}

impl Id {
    pub fn from_str_id(s: &str) -> Self {
        Self { id: s.to_owned() }
    }

    pub fn from_u64(v: u64) -> Self {
        Self { id: v.to_string() }
    }

    pub fn as_str(&self) -> &str {
        &self.id
    }

    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }
}

/// Connection parameters and backend access preference (`ConnectionParams` +
/// `BackendPrefInterface`).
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
    pub fn new(uri: &str) -> Self {
        let mut params = Self {
            uri: uri.to_owned(),
            ..Self::default()
        };
        params.parse();
        params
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

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    pub fn set_path(&mut self, new_path: &str) {
        self.path = new_path.to_owned();
        if self.scheme.is_empty() && self.hostname.is_empty() {
            self.uri = self.path.clone();
            return;
        }
        let default_port = if self.scheme == "https" { 443 } else { 80 };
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
            if self.port != 0 && self.port != default_port {
                composed.push(':');
                composed.push_str(&self.port.to_string());
            }
        }
        composed.push_str(&self.path);
        self.uri = composed;
    }

    fn parse(&mut self) {
        let trimmed = self.uri.trim();
        let rest = if let Some(idx) = trimmed.find("://") {
            self.scheme = trimmed[..idx].to_ascii_lowercase();
            &trimmed[idx + 3..]
        } else {
            self.scheme.clear();
            trimmed
        };

        let (authority, path_part) = if let Some(slash_idx) = rest.find('/') {
            (&rest[..slash_idx], &rest[slash_idx..])
        } else if let Some(q_idx) = rest.find('?') {
            (&rest[..q_idx], &rest[q_idx..])
        } else {
            (rest, "")
        };

        // Strip optional userinfo (`user@host`).
        let host_port = match authority.rsplit_once('@') {
            Some((_, hp)) => hp,
            None => authority,
        };

        let mut parsed_port: Option<u16> = None;
        if let Some(after_open) = host_port.strip_prefix('[') {
            if let Some(close_idx) = after_open.find(']') {
                self.hostname = after_open[..close_idx].to_owned();
                let tail = &after_open[close_idx + 1..];
                if let Some(port_str) = tail.strip_prefix(':') {
                    parsed_port = port_str.parse::<u16>().ok();
                }
            } else {
                self.hostname = host_port.to_owned();
            }
        } else if let Some((h, port_str)) = host_port.rsplit_once(':') {
            if let Ok(p) = port_str.parse::<u16>() {
                self.hostname = h.to_owned();
                parsed_port = Some(p);
            } else {
                self.hostname = host_port.to_owned();
            }
        } else {
            self.hostname = host_port.to_owned();
        }

        // Strip fragment if present.
        let path_no_frag = match path_part.split_once('#') {
            Some((p, _)) => p,
            None => path_part,
        };
        self.path = path_no_frag.to_owned();
        self.port = parsed_port.unwrap_or_else(|| if self.scheme == "https" { 443 } else { 80 });
    }
}

/// Core chunk stream contract (`adaptive::http::ChunkInterface`).
pub trait ChunkInterface: Send {
    fn get_content_type(&self) -> String;
    fn get_request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, size: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn get_bytes_read(&self) -> usize;
}

/// Source-level chunk contract (`adaptive::http::AbstractChunkSource`).
pub trait ChunkSource: ChunkInterface {
    fn get_bytes_range(&self) -> &BytesRange;
    fn get_chunk_type(&self) -> ChunkType;
    fn get_storage_id(&self) -> &StorageId;
    fn recycle(&mut self);
}

/// Shared base state for `AbstractChunkSource`.
#[derive(Debug, Clone)]
pub struct AbstractChunkSourceBase {
    pub store_id: StorageId,
    pub chunk_type: ChunkType,
    pub request_status: RequestStatus,
    pub content_length: usize,
    pub bytes_range: BytesRange,
}

impl AbstractChunkSourceBase {
    pub fn new(chunk_type: ChunkType, bytes_range: BytesRange) -> Self {
        let content_length = if bytes_range.is_valid() && bytes_range.get_end_byte() > 0 {
            bytes_range
                .get_end_byte()
                .saturating_sub(bytes_range.get_start_byte())
        } else {
            0
        };
        Self {
            store_id: String::new(),
            chunk_type,
            request_status: RequestStatus::Success,
            content_length,
            bytes_range,
        }
    }

    pub fn get_bytes_range(&self) -> &BytesRange {
        &self.bytes_range
    }

    pub fn get_chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    pub fn get_storage_id(&self) -> &StorageId {
        &self.store_id
    }

    pub fn get_content_type(&self) -> &str {
        ""
    }

    pub fn get_request_status(&self) -> RequestStatus {
        self.request_status
    }
}

/// Download callback hook (`AbstractChunk::onDownload`).
pub trait DownloadCallback: Send {
    fn on_download(&mut self, frame: &mut VlcFrame);
}

/// No-op download callback used by `HttpChunk`.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopDownloadCallback;

impl DownloadCallback for NoopDownloadCallback {
    fn on_download(&mut self, _frame: &mut VlcFrame) {}
}

/// High-level chunk wrapper (`adaptive::http::AbstractChunk`).
///
/// Tracks total bytes read, marks the first returned frame with
/// `VLC_FRAME_FLAG_HEADER` for the `on_download` hook, clears the header flag
/// afterwards, and recycles the underlying source on `Drop`.
pub struct AbstractChunk {
    source: Option<Box<dyn ChunkSource>>,
    bytes_read: usize,
    callback: Box<dyn DownloadCallback>,
}

impl AbstractChunk {
    pub fn new(source: Box<dyn ChunkSource>, callback: Box<dyn DownloadCallback>) -> Self {
        Self {
            source: Some(source),
            bytes_read: 0,
            callback,
        }
    }

    pub fn get_start_byte_in_file(&self) -> u64 {
        match &self.source {
            Some(src) if src.get_bytes_range().is_valid() => {
                src.get_bytes_range().get_start_byte() as u64
            }
            _ => 0,
        }
    }

    fn do_read(&mut self, size: usize, is_block: bool) -> Option<VlcFrame> {
        let src = self.source.as_mut()?;
        let mut frame = if is_block {
            src.read_block()?
        } else {
            src.read(size)?
        };
        if self.bytes_read == 0 {
            frame.flags |= VLC_FRAME_FLAG_HEADER;
        }
        self.bytes_read += frame.data.len();
        self.callback.on_download(&mut frame);
        frame.flags &= !VLC_FRAME_FLAG_HEADER;
        Some(frame)
    }
}

impl Drop for AbstractChunk {
    fn drop(&mut self) {
        if let Some(mut src) = self.source.take() {
            src.recycle();
        }
    }
}

impl ChunkInterface for AbstractChunk {
    fn get_content_type(&self) -> String {
        self.source
            .as_ref()
            .map(|s| s.get_content_type())
            .unwrap_or_default()
    }

    fn get_request_status(&self) -> RequestStatus {
        self.source
            .as_ref()
            .map(|s| s.get_request_status())
            .unwrap_or(RequestStatus::GenericError)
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

/// Minimal connection interface matching forward-declared `AbstractConnection`.
pub trait AbstractConnection: Send {
    fn request(&mut self, path: &str, range: &BytesRange) -> RequestStatus;
    fn get_redirection(&self) -> ConnectionParams;
    fn read(&mut self, dst: &mut [u8]) -> VlcResult<usize>;
    fn get_content_length(&self) -> usize;
    fn get_content_type(&self) -> &str;
    fn get_bytes_read(&self) -> usize;
    fn set_used(&mut self, used: bool);
}

/// Minimal connection manager interface matching forward-declared
/// `AbstractConnectionManager` / `HTTPConnectionManager`.
pub trait AbstractConnectionManager: Send + Sync {
    fn get_connection(&self, params: &ConnectionParams) -> Option<Box<dyn AbstractConnection>>;
    fn update_download_rate(
        &self,
        source_id: &Id,
        bytes: usize,
        total_time: VlcTick,
        latency_or_transfer: VlcTick,
    );
    fn cancel(&self, storage_id: &str);
    fn recycle_source(&self, storage_id: &str);
    fn make_source(
        &self,
        url: &str,
        id: &Id,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> Box<dyn ChunkSource>;
    fn start(&self, source_id: &Id);
}

fn default_clock_now() -> VlcTick {
    let us = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as i64)
        .unwrap_or(0);
    VLC_TICK_0.saturating_add(us)
}

struct HttpSourceState {
    connection: Option<Box<dyn AbstractConnection>>,
    consumed: usize,
    prepared: bool,
    eof: bool,
    request_status: RequestStatus,
    content_length: usize,
    request_start_time: VlcTick,
    response_time: VlcTick,
    download_end_time: VlcTick,
}

/// HTTP-backed chunk source (`adaptive::http::HTTPChunkSource`).
pub struct HttpChunkSource {
    base: AbstractChunkSourceBase,
    conn_manager: Option<Arc<dyn AbstractConnectionManager>>,
    source_id: Id,
    params: ConnectionParams,
    use_access: bool,
    state: Mutex<HttpSourceState>,
    clock_now: Arc<dyn Fn() -> VlcTick + Send + Sync>,
}

impl HttpChunkSource {
    pub const CHUNK_SIZE: usize = HTTP_CHUNK_SIZE;

    pub fn make_storage_id(url: &str, range: &BytesRange) -> StorageId {
        format!("{}{}@{}", range.get_start_byte(), range.get_end_byte(), url)
    }

    pub fn new(
        url: &str,
        conn_manager: Option<Arc<dyn AbstractConnectionManager>>,
        source_id: Id,
        chunk_type: ChunkType,
        range: BytesRange,
        access: bool,
    ) -> Self {
        let mut base = AbstractChunkSourceBase::new(chunk_type, range);
        base.store_id = Self::make_storage_id(url, &range);

        let mut src = Self {
            base,
            conn_manager,
            source_id,
            params: ConnectionParams::default(),
            use_access: access,
            state: Mutex::new(HttpSourceState {
                connection: None,
                consumed: 0,
                prepared: false,
                eof: false,
                request_status: RequestStatus::Success,
                content_length: 0,
                request_start_time: VLC_TICK_INVALID,
                response_time: VLC_TICK_INVALID,
                download_end_time: VLC_TICK_INVALID,
            }),
            clock_now: Arc::new(default_clock_now),
        };
        src.state.get_mut().unwrap().content_length = src.base.content_length;

        if !src.init(url) {
            src.state.get_mut().unwrap().eof = true;
        }
        src
    }

    /// Injects a deterministic microsecond clock (primarily for testing rate tracking).
    pub fn set_clock(&mut self, clock_now: Arc<dyn Fn() -> VlcTick + Send + Sync>) {
        self.clock_now = clock_now;
    }

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    pub fn set_identifier(&mut self, url: &str, range: &BytesRange) {
        self.base.store_id = Self::make_storage_id(url, range);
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

    fn prepare_locked(&self, st: &mut HttpSourceState) -> bool {
        if st.prepared {
            return true;
        }
        let mgr = match self.conn_manager.as_ref() {
            Some(m) => m,
            None => return false,
        };

        let mut conn_params = self.params.clone();
        st.request_start_time = (self.clock_now)();

        for _ in 0..HTTP_MAX_REDIRECTS {
            if st.connection.is_none() {
                st.connection = mgr.get_connection(&conn_params);
                if st.connection.is_none() {
                    break;
                }
            }

            let status = {
                let conn = st.connection.as_mut().expect("connection checked");
                conn.request(conn_params.get_path(), &self.base.bytes_range)
            };
            st.request_status = status;

            if status != RequestStatus::Success {
                if status == RequestStatus::Redirection {
                    let redir = st
                        .connection
                        .as_ref()
                        .expect("connection checked")
                        .get_redirection();
                    if let Some(mut old_conn) = st.connection.take() {
                        old_conn.set_used(false);
                    }
                    conn_params = redir;
                    if !conn_params.get_url().is_empty() {
                        continue;
                    }
                }
                break;
            }

            st.content_length = st
                .connection
                .as_ref()
                .expect("connection checked")
                .get_content_length();
            st.prepared = true;
            st.response_time = (self.clock_now)();
            return true;
        }

        false
    }
}

impl Drop for HttpChunkSource {
    fn drop(&mut self) {
        if let Ok(mut st) = self.state.lock() {
            if let Some(mut conn) = st.connection.take() {
                conn.set_used(false);
            }
        }
    }
}

impl ChunkInterface for HttpChunkSource {
    fn get_content_type(&self) -> String {
        let st = self.state.lock().expect("http source lock poisoned");
        st.connection
            .as_ref()
            .map(|c| c.get_content_type().to_owned())
            .unwrap_or_default()
    }

    fn get_request_status(&self) -> RequestStatus {
        let st = self.state.lock().expect("http source lock poisoned");
        st.request_status
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        self.read(Self::CHUNK_SIZE)
    }

    fn read(&mut self, mut read_size: usize) -> Option<VlcFrame> {
        let mut st = self.state.lock().expect("http source lock poisoned");
        if !self.prepare_locked(&mut st) {
            st.eof = true;
            return None;
        }

        if st.consumed == st.content_length && st.consumed > 0 {
            st.eof = true;
            return None;
        }

        if st.content_length > 0 && read_size > st.content_length.saturating_sub(st.consumed) {
            read_size = st.content_length - st.consumed;
        }

        let mut buf = vec![0u8; read_size];
        let read_res = {
            let conn = st.connection.as_mut()?;
            conn.read(&mut buf)
        };

        match read_res {
            Err(_) => {
                st.eof = true;
                st.download_end_time = (self.clock_now)();
                None
            }
            Ok(n) => {
                buf.truncate(n);
                st.consumed += n;
                if n < read_size || (st.content_length > 0 && st.consumed >= st.content_length) {
                    st.eof = true;
                    st.download_end_time = (self.clock_now)();
                }
                let conn_bytes = st
                    .connection
                    .as_ref()
                    .map(|c| c.get_bytes_read())
                    .unwrap_or(0);
                if n > 0
                    && conn_bytes > 0
                    && st.download_end_time > st.request_start_time
                    && self.base.chunk_type == ChunkType::Segment
                {
                    if let Some(mgr) = self.conn_manager.as_ref() {
                        mgr.update_download_rate(
                            &self.source_id,
                            conn_bytes,
                            st.download_end_time - st.request_start_time,
                            st.download_end_time - st.response_time,
                        );
                    }
                }
                Some(VlcFrame::new(buf))
            }
        }
    }

    fn has_more_data(&self) -> bool {
        let st = self.state.lock().expect("http source lock poisoned");
        if st.eof {
            false
        } else if st.content_length > 0 {
            st.consumed < st.content_length
        } else {
            true
        }
    }

    fn get_bytes_read(&self) -> usize {
        self.state
            .lock()
            .expect("http source lock poisoned")
            .consumed
    }
}

impl ChunkSource for HttpChunkSource {
    fn get_bytes_range(&self) -> &BytesRange {
        self.base.get_bytes_range()
    }

    fn get_chunk_type(&self) -> ChunkType {
        self.base.get_chunk_type()
    }

    fn get_storage_id(&self) -> &StorageId {
        self.base.get_storage_id()
    }

    fn recycle(&mut self) {
        if let Ok(mut st) = self.state.lock() {
            if let Some(mut conn) = st.connection.take() {
                conn.set_used(false);
            }
        }
    }
}

struct BufferedState {
    http: HttpSourceState,
    buffer: VecDeque<VlcFrame>,
    read_index: usize,
    in_block_read_offset: usize,
    buffered: usize,
    done: bool,
    eof: bool,
    held: bool,
}

/// Thread-safe buffered HTTP chunk source (`adaptive::http::HTTPChunkBufferedSource`).
///
/// Mirrors the `p_head` / `p_read` frame chain, `avail` condition variable,
/// `hold` / `release` lifecycle, and `bufferize` downloader integration.
pub struct HttpChunkBufferedSource {
    base: AbstractChunkSourceBase,
    conn_manager: Option<Arc<dyn AbstractConnectionManager>>,
    source_id: Id,
    params: ConnectionParams,
    use_access: bool,
    shared: Arc<(Mutex<BufferedState>, Condvar)>,
    clock_now: Arc<dyn Fn() -> VlcTick + Send + Sync>,
}

impl HttpChunkBufferedSource {
    pub fn new(
        url: &str,
        conn_manager: Option<Arc<dyn AbstractConnectionManager>>,
        source_id: Id,
        chunk_type: ChunkType,
        range: BytesRange,
        access: bool,
    ) -> Self {
        let mut base = AbstractChunkSourceBase::new(chunk_type, range);
        base.store_id = HttpChunkSource::make_storage_id(url, &range);

        let mut params = ConnectionParams::new(url);
        params.set_use_access(access);
        let valid_url = (params.get_scheme() == "http" || params.get_scheme() == "https")
            && !params.get_path().is_empty()
            && !params.get_hostname().is_empty();

        let state = BufferedState {
            http: HttpSourceState {
                connection: None,
                consumed: 0,
                prepared: false,
                eof: !valid_url,
                request_status: RequestStatus::Success,
                content_length: base.content_length,
                request_start_time: VLC_TICK_INVALID,
                response_time: VLC_TICK_INVALID,
                download_end_time: VLC_TICK_INVALID,
            },
            buffer: VecDeque::new(),
            read_index: 0,
            in_block_read_offset: 0,
            buffered: 0,
            done: !valid_url,
            eof: !valid_url,
            held: false,
        };

        Self {
            base,
            conn_manager,
            source_id,
            params,
            use_access: access,
            shared: Arc::new((Mutex::new(state), Condvar::new())),
            clock_now: Arc::new(default_clock_now),
        }
    }

    pub fn set_clock(&mut self, clock_now: Arc<dyn Fn() -> VlcTick + Send + Sync>) {
        self.clock_now = clock_now;
    }

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    /// Returns a clone of the shared handle so a background downloader can call
    /// `bufferize` / `hold` / `release` concurrently.
    pub fn clone_handle(&self) -> Self {
        Self {
            base: self.base.clone(),
            conn_manager: self.conn_manager.clone(),
            source_id: self.source_id.clone(),
            params: self.params.clone(),
            use_access: self.use_access,
            shared: Arc::clone(&self.shared),
            clock_now: Arc::clone(&self.clock_now),
        }
    }

    pub fn is_done(&self) -> bool {
        let (lock, _) = &*self.shared;
        lock.lock().expect("buffered source lock poisoned").done
    }

    pub fn hold(&self) {
        let (lock, _) = &*self.shared;
        lock.lock().expect("buffered source lock poisoned").held = true;
    }

    pub fn release(&self) {
        let (lock, avail) = &*self.shared;
        let mut st = lock.lock().expect("buffered source lock poisoned");
        st.held = false;
        avail.notify_all();
    }

    fn prepare_locked(&self, st: &mut BufferedState) -> bool {
        if st.http.prepared {
            return true;
        }
        let mgr = match self.conn_manager.as_ref() {
            Some(m) => m,
            None => return false,
        };

        let mut conn_params = self.params.clone();
        st.http.request_start_time = (self.clock_now)();

        for _ in 0..HTTP_MAX_REDIRECTS {
            if st.http.connection.is_none() {
                st.http.connection = mgr.get_connection(&conn_params);
                if st.http.connection.is_none() {
                    break;
                }
            }

            let status = {
                let conn = st.http.connection.as_mut().expect("connection checked");
                conn.request(conn_params.get_path(), &self.base.bytes_range)
            };
            st.http.request_status = status;

            if status != RequestStatus::Success {
                if status == RequestStatus::Redirection {
                    let redir = st
                        .http
                        .connection
                        .as_ref()
                        .expect("connection checked")
                        .get_redirection();
                    if let Some(mut old_conn) = st.http.connection.take() {
                        old_conn.set_used(false);
                    }
                    conn_params = redir;
                    if !conn_params.get_url().is_empty() {
                        continue;
                    }
                }
                break;
            }

            st.http.content_length = st
                .http
                .connection
                .as_ref()
                .expect("connection checked")
                .get_content_length();
            st.http.prepared = true;
            st.http.response_time = (self.clock_now)();
            return true;
        }

        false
    }

    pub fn bufferize(&self, mut read_size: usize) {
        let (lock, avail) = &*self.shared;
        let mut conn = {
            let mut st = lock.lock().expect("buffered source lock poisoned");
            if !self.prepare_locked(&mut st) {
                st.done = true;
                st.eof = true;
                avail.notify_all();
                return;
            }

            if read_size < HttpChunkSource::CHUNK_SIZE {
                read_size = HttpChunkSource::CHUNK_SIZE;
            }
            if st.http.content_length > 0
                && read_size > st.http.content_length.saturating_sub(st.buffered)
            {
                read_size = st.http.content_length.saturating_sub(st.buffered);
            }

            match st.http.connection.take() {
                Some(c) => c,
                None => {
                    st.done = true;
                    st.eof = true;
                    avail.notify_all();
                    return;
                }
            }
        };

        let mut buf = vec![0u8; read_size];
        let read_res = conn.read(&mut buf);

        let mut rate: Option<(usize, VlcTick, VlcTick)> = None;
        {
            let mut st = lock.lock().expect("buffered source lock poisoned");
            st.http.connection = Some(conn);

            match read_res {
                Ok(n) if n > 0 => {
                    buf.truncate(n);
                    st.buffered += n;
                    st.buffer.push_back(VlcFrame::new(buf));
                    let reached_end = n < read_size
                        || (st.http.content_length > 0 && st.buffered >= st.http.content_length);
                    if reached_end {
                        st.done = true;
                        st.http.download_end_time = (self.clock_now)();
                        rate = Some((
                            st.buffered,
                            st.http.download_end_time - st.http.request_start_time,
                            st.http.response_time - st.http.request_start_time,
                        ));
                    }
                    avail.notify_all();
                }
                _ => {
                    st.done = true;
                    st.http.download_end_time = (self.clock_now)();
                    rate = Some((
                        st.buffered,
                        st.http.download_end_time - st.http.request_start_time,
                        st.http.response_time - st.http.request_start_time,
                    ));
                    avail.notify_all();
                }
            }
        }

        if let Some((size, time, latency)) = rate {
            if size > 0 && time > 0 && self.base.chunk_type == ChunkType::Segment {
                if let Some(mgr) = self.conn_manager.as_ref() {
                    mgr.update_download_rate(&self.source_id, size, time, latency);
                }
            }
        }
    }
}

impl Drop for HttpChunkBufferedSource {
    fn drop(&mut self) {
        // Only run teardown when the last handle to the shared buffered state drops.
        if Arc::strong_count(&self.shared) > 1 {
            return;
        }
        if let Some(mgr) = self.conn_manager.as_ref() {
            mgr.cancel(&self.base.store_id);
        }
        let (lock, avail) = &*self.shared;
        if let Ok(mut st) = lock.lock() {
            st.done = true;
            while st.held {
                st = match avail.wait(st) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
            st.buffer.clear();
            st.read_index = 0;
            st.buffered = 0;
            if let Some(mut conn) = st.http.connection.take() {
                conn.set_used(false);
            }
        }
    }
}

impl ChunkInterface for HttpChunkBufferedSource {
    fn get_content_type(&self) -> String {
        let (lock, _) = &*self.shared;
        let st = lock.lock().expect("buffered source lock poisoned");
        st.http
            .connection
            .as_ref()
            .map(|c| c.get_content_type().to_owned())
            .unwrap_or_default()
    }

    fn get_request_status(&self) -> RequestStatus {
        let (lock, _) = &*self.shared;
        lock.lock()
            .expect("buffered source lock poisoned")
            .http
            .request_status
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        let (lock, avail) = &*self.shared;
        let mut st = lock.lock().expect("buffered source lock poisoned");

        while st.read_index >= st.buffer.len() && !st.done {
            st = avail.wait(st).expect("buffered source lock poisoned");
        }

        if st.read_index >= st.buffer.len() && st.done {
            let empty_frame = if !st.eof {
                Some(VlcFrame::new(Vec::new()))
            } else {
                None
            };
            st.eof = true;
            return empty_frame;
        }

        let frame = st.buffer[st.read_index].clone();
        st.http.consumed += frame.data.len();
        st.read_index += 1;
        st.in_block_read_offset = 0;
        if st.read_index >= st.buffer.len() && st.done {
            st.eof = true;
        }
        Some(frame)
    }

    fn read(&mut self, read_size: usize) -> Option<VlcFrame> {
        let (lock, avail) = &*self.shared;
        let mut st = lock.lock().expect("buffered source lock poisoned");

        while read_size > st.buffered.saturating_sub(st.http.consumed) && !st.done {
            st = avail.wait(st).expect("buffered source lock poisoned");
        }

        if read_size == 0 || st.buffered == st.http.consumed {
            st.eof = true;
            return None;
        }

        let mut out = Vec::with_capacity(read_size);
        let mut remaining = read_size;
        while st.buffered > 0 && remaining > 0 && st.read_index < st.buffer.len() {
            let cur_len = st.buffer[st.read_index].data.len();
            let avail_in_block = cur_len.saturating_sub(st.in_block_read_offset);
            let to_consume = avail_in_block.min(remaining);
            let start = st.in_block_read_offset;
            out.extend_from_slice(&st.buffer[st.read_index].data[start..start + to_consume]);
            remaining -= to_consume;
            st.in_block_read_offset += to_consume;
            if st.in_block_read_offset >= cur_len {
                st.read_index += 1;
                st.in_block_read_offset = 0;
            }
        }

        let copied = out.len();
        st.http.consumed += copied;
        if copied < read_size {
            st.eof = true;
        }
        Some(VlcFrame::new(out))
    }

    fn has_more_data(&self) -> bool {
        let (lock, _) = &*self.shared;
        !lock.lock().expect("buffered source lock poisoned").eof
    }

    fn get_bytes_read(&self) -> usize {
        let (lock, _) = &*self.shared;
        lock.lock()
            .expect("buffered source lock poisoned")
            .http
            .consumed
    }
}

impl ChunkSource for HttpChunkBufferedSource {
    fn get_bytes_range(&self) -> &BytesRange {
        self.base.get_bytes_range()
    }

    fn get_chunk_type(&self) -> ChunkType {
        self.base.get_chunk_type()
    }

    fn get_storage_id(&self) -> &StorageId {
        self.base.get_storage_id()
    }

    fn recycle(&mut self) {
        {
            let (lock, _) = &*self.shared;
            let mut st = lock.lock().expect("buffered source lock poisoned");
            st.read_index = 0;
            st.in_block_read_offset = 0;
            st.http.consumed = 0;
            st.http.content_length = st.buffered;
            if st.buffered > 0 {
                st.eof = false;
            }
        }
        if let Some(mgr) = self.conn_manager.as_ref() {
            mgr.recycle_source(&self.base.store_id);
        }
    }
}

/// Concrete HTTP chunk (`adaptive::http::HTTPChunk`).
pub struct HttpChunk {
    inner: AbstractChunk,
}

impl HttpChunk {
    pub fn new(
        url: &str,
        manager: &dyn AbstractConnectionManager,
        id: &Id,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> Self {
        let source = manager.make_source(url, id, chunk_type, range);
        manager.start(id);
        Self {
            inner: AbstractChunk::new(source, Box::new(NoopDownloadCallback)),
        }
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

/// Chunk decorator supporting non-destructive initial byte probing
/// (`adaptive::http::ProbeableChunk`).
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

    /// Peeks at the next available buffered block without consuming it from
    /// subsequent `read` / `read_block` calls.
    pub fn peek(&mut self) -> &[u8] {
        if self.peek_block.is_none() {
            self.peek_block = self.source.read_block();
        }
        self.peek_block
            .as_ref()
            .map(|b| b.data.as_slice())
            .unwrap_or(&[])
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
        if let Some(b) = self.peek_block.take() {
            return Some(b);
        }
        self.source.read_block()
    }

    fn read(&mut self, sz: usize) -> Option<VlcFrame> {
        let peek = match self.peek_block.as_mut() {
            Some(p) => p,
            None => return self.source.read(sz),
        };

        if sz < peek.data.len() {
            let chunk: Vec<u8> = peek.data.drain(..sz).collect();
            let mut out = VlcFrame::new(chunk);
            out.flags = peek.flags;
            peek.flags = 0;
            Some(out)
        } else {
            let mut block = self.peek_block.take().expect("checked");
            if sz > block.data.len() {
                if let Some(append) = self.source.read(sz - block.data.len()) {
                    block.data.extend_from_slice(&append.data);
                }
            }
            Some(block)
        }
    }

    fn has_more_data(&self) -> bool {
        self.peek_block.is_some() || self.source.has_more_data()
    }

    fn get_bytes_read(&self) -> usize {
        let peek_len = self.peek_block.as_ref().map(|b| b.data.len()).unwrap_or(0);
        self.source.get_bytes_read().saturating_sub(peek_len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct MockConnection {
        payload: Vec<u8>,
        cursor: usize,
        content_type: String,
        status: RequestStatus,
        redirection: Option<ConnectionParams>,
        used: Arc<AtomicBool>,
    }

    impl AbstractConnection for MockConnection {
        fn request(&mut self, _path: &str, _range: &BytesRange) -> RequestStatus {
            self.status
        }

        fn get_redirection(&self) -> ConnectionParams {
            self.redirection.clone().unwrap_or_default()
        }

        fn read(&mut self, dst: &mut [u8]) -> VlcResult<usize> {
            let avail = self.payload.len().saturating_sub(self.cursor);
            let n = avail.min(dst.len());
            dst[..n].copy_from_slice(&self.payload[self.cursor..self.cursor + n]);
            self.cursor += n;
            Ok(n)
        }

        fn get_content_length(&self) -> usize {
            self.payload.len()
        }

        fn get_content_type(&self) -> &str {
            &self.content_type
        }

        fn get_bytes_read(&self) -> usize {
            self.cursor
        }

        fn set_used(&mut self, used: bool) {
            self.used.store(used, Ordering::SeqCst);
        }
    }

    struct MockManager {
        payload: Vec<u8>,
        conn_used: Arc<AtomicBool>,
        rate_updates: AtomicUsize,
        recycled_count: AtomicUsize,
        started_count: AtomicUsize,
    }

    impl MockManager {
        fn new(payload: Vec<u8>) -> Self {
            Self {
                payload,
                conn_used: Arc::new(AtomicBool::new(true)),
                rate_updates: AtomicUsize::new(0),
                recycled_count: AtomicUsize::new(0),
                started_count: AtomicUsize::new(0),
            }
        }
    }

    impl AbstractConnectionManager for MockManager {
        fn get_connection(&self, _params: &ConnectionParams) -> Option<Box<dyn AbstractConnection>> {
            self.conn_used.store(true, Ordering::SeqCst);
            Some(Box::new(MockConnection {
                payload: self.payload.clone(),
                cursor: 0,
                content_type: "video/mp4".to_owned(),
                status: RequestStatus::Success,
                redirection: None,
                used: Arc::clone(&self.conn_used),
            }))
        }

        fn update_download_rate(
            &self,
            _source_id: &Id,
            _bytes: usize,
            _total_time: VlcTick,
            _latency_or_transfer: VlcTick,
        ) {
            self.rate_updates.fetch_add(1, Ordering::SeqCst);
        }

        fn cancel(&self, _storage_id: &str) {}

        fn recycle_source(&self, _storage_id: &str) {
            self.recycled_count.fetch_add(1, Ordering::SeqCst);
        }

        fn make_source(
            &self,
            url: &str,
            id: &Id,
            chunk_type: ChunkType,
            range: &BytesRange,
        ) -> Box<dyn ChunkSource> {
            Box::new(HttpChunkSource::new(
                url,
                Some(Arc::new(MockManager::new(self.payload.clone()))),
                id.clone(),
                chunk_type,
                *range,
                false,
            ))
        }

        fn start(&self, _source_id: &Id) {
            self.started_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn bytes_range_and_storage_id_and_connection_params() {
        let invalid = BytesRange::default();
        assert!(!invalid.is_valid());
        assert_eq!(invalid.get_start_byte(), 2);
        assert_eq!(invalid.get_end_byte(), 1);

        let open_ended = BytesRange::new(1024, 0);
        assert!(open_ended.is_valid());

        let bounded = BytesRange::new(100, 355);
        assert!(bounded.is_valid());
        assert_eq!(
            HttpChunkSource::make_storage_id("https://cdn.example.com/seg.m4s", &bounded),
            "100355@https://cdn.example.com/seg.m4s"
        );

        let mut cp = ConnectionParams::new("HTTPS://media.example.com:8443/dash/init.mp4?v=1");
        assert_eq!(cp.get_scheme(), "https");
        assert_eq!(cp.get_hostname(), "media.example.com");
        assert_eq!(cp.get_port(), 8443);
        assert_eq!(cp.get_path(), "/dash/init.mp4?v=1");
        assert!(!cp.is_local());

        cp.set_path("/dash/seg1.m4s");
        assert_eq!(cp.get_url(), "https://media.example.com:8443/dash/seg1.m4s");

        let id = Id::from_str_id("track-0");
        assert!(id.is_valid());
        assert_eq!(id.as_str(), "track-0");
    }

    #[test]
    fn http_chunk_source_read_and_rate_update() {
        let data = b"0123456789abcdef".to_vec();
        let mgr = Arc::new(MockManager::new(data.clone()));
        let tick = Arc::new(AtomicUsize::new(1000));
        let tick_c = Arc::clone(&tick);

        let mut src = HttpChunkSource::new(
            "https://example.com/seg.m4s",
            Some(mgr.clone()),
            Id::from_u64(7),
            ChunkType::Segment,
            BytesRange::new(64, 80),
            false,
        );
        src.set_clock(Arc::new(move || {
            (tick_c.fetch_add(500, Ordering::SeqCst)) as VlcTick
        }));

        assert!(src.has_more_data());
        let first = src.read(6).expect("first read");
        assert_eq!(first.data, b"012345");
        assert_eq!(src.get_content_type(), "video/mp4");
        assert_eq!(src.get_request_status(), RequestStatus::Success);
        assert_eq!(src.get_bytes_read(), 6);

        let rest = src.read(32).expect("rest read");
        assert_eq!(rest.data, b"6789abcdef");
        assert!(!src.has_more_data());
        assert_eq!(src.get_bytes_read(), data.len());
        assert_eq!(mgr.rate_updates.load(Ordering::SeqCst), 1);

        src.recycle();
        assert!(!mgr.conn_used.load(Ordering::SeqCst));
    }

    #[test]
    fn probeable_chunk_peek_split_and_join() {
        let data = b"AABBCCDDEEFF".to_vec();
        let mgr = Arc::new(MockManager::new(data));
        let src = HttpChunkSource::new(
            "http://example.com/stream.ts",
            Some(mgr),
            Id::from_u64(1),
            ChunkType::Segment,
            BytesRange::default(),
            false,
        );
        let mut probe = ProbeableChunk::new(Box::new(src));
        assert_eq!(probe.peek(), b"AABBCCDDEEFF");
        assert_eq!(probe.get_bytes_read(), 0);
        assert!(probe.has_more_data());

        let head = probe.read(4).expect("split read");
        assert_eq!(head.data, b"AABB");
        assert_eq!(probe.get_bytes_read(), 4);

        let tail = probe.read(8).expect("remaining peek");
        assert_eq!(tail.data, b"CCDDEEFF");
        assert_eq!(probe.get_bytes_read(), 12);
        assert!(!probe.has_more_data());
    }

    #[test]
    fn buffered_source_and_http_chunk_header_flag() {
        struct FlagCheckHook(Arc<Mutex<Vec<u32>>>);
        impl DownloadCallback for FlagCheckHook {
            fn on_download(&mut self, frame: &mut VlcFrame) {
                self.0.lock().unwrap().push(frame.flags);
            }
        }

        let mgr = Arc::new(MockManager::new(b"HEADER_PAYLOAD".to_vec()));
        let buffered = HttpChunkBufferedSource::new(
            "http://example.com/init.mp4",
            Some(mgr.clone()),
            Id::from_u64(2),
            ChunkType::Init,
            BytesRange::new(512, 0),
            false,
        );
        buffered.hold();
        buffered.bufferize(4096);
        buffered.release();
        assert!(buffered.is_done());

        let observed = Arc::new(Mutex::new(Vec::new()));
        let mut chunk = AbstractChunk::new(
            Box::new(buffered),
            Box::new(FlagCheckHook(Arc::clone(&observed))),
        );
        assert_eq!(chunk.get_start_byte_in_file(), 512);
        let frame = chunk.read_block().expect("buffered block");
        assert_eq!(frame.data, b"HEADER_PAYLOAD");
        assert_eq!(observed.lock().unwrap().as_slice(), &[VLC_FRAME_FLAG_HEADER]);
        assert_eq!(frame.flags & VLC_FRAME_FLAG_HEADER, 0);
        assert_eq!(chunk.get_bytes_read(), 14);
        assert!(!chunk.has_more_data());

        drop(chunk);
        assert_eq!(mgr.recycled_count.load(Ordering::SeqCst), 1);

        let mut http_chunk = HttpChunk::new(
            "https://example.com/seg2.m4s",
            mgr.as_ref(),
            &Id::from_u64(9),
            ChunkType::Segment,
            &BytesRange::new(256, 0),
        );
        assert_eq!(mgr.started_count.load(Ordering::SeqCst), 1);
        assert_eq!(http_chunk.get_start_byte_in_file(), 256);
        let blk = http_chunk.read_block().expect("http chunk block");
        assert_eq!(blk.data, b"HEADER_PAYLOAD");
    }
}
