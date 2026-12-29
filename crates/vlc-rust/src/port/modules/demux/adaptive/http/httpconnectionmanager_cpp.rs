//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/HTTPConnectionManager.cpp`.
//!
//! Upstream source: `modules/demux/adaptive/http/HTTPConnectionManager.cpp`
//! (and accompanying declarations from `HTTPConnectionManager.h`).
//!
//! Copyright (C) 2010 - 2011 Klagenfurt University
//! Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!          Christian Timmerer  <christian.timmerer@itec.uni-klu.ac.at>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default maximum in-memory cache capacity for init/index chunks (`1 << 19` = 512 KiB).
pub const DEFAULT_CACHE_MAX: usize = 1 << 19;

/// Default read chunk size for HTTP chunk sources (`HTTPChunkSource::CHUNK_SIZE`).
pub const DEFAULT_HTTP_CHUNK_SIZE: usize = 32768;

/// HTTP request outcome status (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RequestStatus {
    #[default]
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    GenericError,
}

/// Adaptive chunk classification (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Segment,
    Init,
    Index,
    Playlist,
    Key,
}

/// Adaptive stream / source identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId {
    id: String,
}

impl AdaptiveId {
    pub fn from_str_id(id: impl Into<String>) -> Self {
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

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.id)
    }
}

/// Byte-range descriptor (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
    /// Matches upstream `BytesRange::BytesRange()` where `bytesStart = 2, bytesEnd = 1`
    /// so `is_valid()` is `false`.
    fn default() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }
}

impl BytesRange {
    pub const fn new() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }

    pub const fn with_bounds(start: usize, end: usize) -> Self {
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

    pub const fn start_byte(&self) -> usize {
        self.bytes_start
    }

    pub const fn end_byte(&self) -> usize {
        self.bytes_end
    }
}

/// Storage cache key (`adaptive::http::StorageID`).
pub type StorageId = String;

/// Parsed connection parameters (`adaptive::http::ConnectionParams`).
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

    pub fn url(&self) -> &str {
        &self.uri
    }

    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    pub fn hostname(&self) -> &str {
        &self.hostname
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    pub fn set_path(&mut self, new_path: impl Into<String>) {
        let new_path = new_path.into();
        let mut composed = String::new();
        if !self.scheme.is_empty() {
            composed.push_str(&self.scheme);
            composed.push_str("://");
        }
        if !self.hostname.is_empty() {
            composed.push_str(&self.hostname);
            let default_port = if self.scheme == "https" { 443 } else { 80 };
            if self.port != 0 && self.port != default_port {
                composed.push(':');
                composed.push_str(&self.port.to_string());
            }
        }
        composed.push_str(&new_path);
        self.path = new_path;
        self.uri = composed;
    }

    /// Returns `true` if the URI scheme is neither `"http"` nor `"https"`.
    pub fn is_local(&self) -> bool {
        self.scheme != "http" && self.scheme != "https"
    }

    fn parse(&mut self) {
        self.scheme.clear();
        self.hostname.clear();
        self.path.clear();

        let rest = if let Some((scheme_part, after)) = self.uri.split_once("://") {
            self.scheme = scheme_part.to_ascii_lowercase();
            after
        } else {
            self.uri.as_str()
        };

        let default_port = if self.scheme == "https" { 443 } else { 80 };
        self.port = default_port;

        if self.scheme == "file" {
            self.path = rest.to_string();
            return;
        }

        let split_idx = rest
            .find(['/', '?'])
            .unwrap_or(rest.len());
        let authority = &rest[..split_idx];
        let tail = &rest[split_idx..];

        if !tail.is_empty() {
            self.path = tail.to_string();
        }

        let host_port = authority
            .rsplit_once('@')
            .map_or(authority, |(_, hp)| hp);

        if let Some(bracket_end) = host_port.strip_prefix('[').and_then(|s| s.find(']')) {
            let host_slice = &host_port[1..1 + bracket_end];
            self.hostname = host_slice.to_string();
            let after_bracket = &host_port[1 + bracket_end + 1..];
            if let Some(port_str) = after_bracket.strip_prefix(':') {
                if let Ok(parsed_port) = port_str.parse::<u16>() {
                    if parsed_port != 0 {
                        self.port = parsed_port;
                    }
                }
            }
        } else if let Some((host_part, port_str)) = host_port.rsplit_once(':') {
            self.hostname = host_part.to_string();
            if let Ok(parsed_port) = port_str.parse::<u16>() {
                if parsed_port != 0 {
                    self.port = parsed_port;
                }
            }
        } else {
            self.hostname = host_port.to_string();
        }
    }
}

/// Download rate observer interface (`adaptive::IDownloadRateObserver`).
pub trait DownloadRateObserver: Send + Sync {
    fn update_download_rate(
        &self,
        source_id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    );
}

/// Abstract HTTP connection interface (`adaptive::http::AbstractConnection`).
pub trait AbstractConnection: Send {
    fn prepare(&mut self, params: &ConnectionParams) -> bool;
    fn can_reuse(&self, params: &ConnectionParams) -> bool;
    fn request(&mut self, path: &str, range: &BytesRange) -> RequestStatus;
    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize>;
    fn content_length(&self) -> usize;
    fn bytes_read(&self) -> usize;
    fn content_type(&self) -> &str;
    fn redirection(&self) -> &ConnectionParams;
    fn set_used(&mut self, used: bool);
    fn is_used(&self) -> bool;
}

/// Shared handle to a pooled connection.
pub type ConnectionHandle = Arc<Mutex<dyn AbstractConnection>>;

/// Factory for creating HTTP connections (`adaptive::http::AbstractConnectionFactory`).
pub trait AbstractConnectionFactory: Send + Sync {
    fn create_connection(&mut self, params: &ConnectionParams) -> Option<ConnectionHandle>;
}

/// Abstract chunk source interface (`adaptive::http::AbstractChunkSource`).
pub trait AbstractChunkSource: Send {
    fn bytes_range(&self) -> &BytesRange;
    fn chunk_type(&self) -> ChunkType;
    fn storage_id(&self) -> &str;
    fn content_type(&self) -> &str;
    fn request_status(&self) -> RequestStatus;
    fn content_length(&self) -> usize;
    fn has_more_data(&self) -> bool;
    fn bytes_read(&self) -> usize;
}

/// Buffered HTTP chunk source (`adaptive::http::HTTPChunkBufferedSource`).
#[derive(Debug, Clone)]
pub struct HttpChunkBufferedSource {
    url: String,
    source_id: AdaptiveId,
    chunk_type: ChunkType,
    bytes_range: BytesRange,
    storage_id: StorageId,
    request_status: RequestStatus,
    content_type: String,
    pub content_length: usize,
    consumed: usize,
    done: bool,
    eof: bool,
    use_access: bool,
    buffer: Vec<u8>,
}

impl HttpChunkBufferedSource {
    pub fn new(
        url: impl Into<String>,
        source_id: AdaptiveId,
        chunk_type: ChunkType,
        bytes_range: BytesRange,
    ) -> Self {
        let url = url.into();
        let storage_id = Self::make_storage_id(&url, &bytes_range);
        let content_length = if bytes_range.is_valid() && bytes_range.end_byte() > 0 {
            bytes_range.end_byte() - bytes_range.start_byte()
        } else {
            0
        };
        Self {
            url,
            source_id,
            chunk_type,
            bytes_range,
            storage_id,
            request_status: RequestStatus::Success,
            content_type: String::new(),
            content_length,
            consumed: 0,
            done: false,
            eof: false,
            use_access: false,
            buffer: Vec::new(),
        }
    }

    /// Mirrors `HTTPChunkSource::makeStorageID(const std::string &, const BytesRange &)`.
    pub fn make_storage_id(url: &str, range: &BytesRange) -> StorageId {
        format!("{}{}@{}", range.start_byte(), range.end_byte(), url)
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn source_id(&self) -> &AdaptiveId {
        &self.source_id
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn set_done(&mut self, done: bool) {
        self.done = done;
    }

    pub fn set_content_length(&mut self, len: usize) {
        self.content_length = len;
    }

    pub fn set_content_type(&mut self, content_type: impl Into<String>) {
        self.content_type = content_type.into();
    }

    pub fn set_request_status(&mut self, status: RequestStatus) {
        self.request_status = status;
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn append_buffered(&mut self, data: &[u8]) {
        self.buffer.extend_from_slice(data);
    }

    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }
}

impl AbstractChunkSource for HttpChunkBufferedSource {
    fn bytes_range(&self) -> &BytesRange {
        &self.bytes_range
    }

    fn chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    fn storage_id(&self) -> &str {
        &self.storage_id
    }

    fn content_type(&self) -> &str {
        &self.content_type
    }

    fn request_status(&self) -> RequestStatus {
        self.request_status
    }

    fn content_length(&self) -> usize {
        self.content_length
    }

    fn has_more_data(&self) -> bool {
        if self.eof {
            false
        } else if self.content_length > 0 {
            self.consumed < self.content_length
        } else {
            true
        }
    }

    fn bytes_read(&self) -> usize {
        self.consumed
    }
}

/// Handle returned by `make_source` and accepted by `recycle_source`, `start`, and `cancel`.
#[derive(Clone)]
pub enum ChunkSourceHandle {
    Buffered(Arc<Mutex<HttpChunkBufferedSource>>),
    Custom(Arc<Mutex<dyn AbstractChunkSource>>),
}

impl ChunkSourceHandle {
    pub fn chunk_type(&self) -> ChunkType {
        match self {
            Self::Buffered(src) => src.lock().expect("chunk source lock poisoned").chunk_type(),
            Self::Custom(src) => src.lock().expect("chunk source lock poisoned").chunk_type(),
        }
    }

    pub fn storage_id(&self) -> String {
        match self {
            Self::Buffered(src) => src
                .lock()
                .expect("chunk source lock poisoned")
                .storage_id()
                .to_string(),
            Self::Custom(src) => src
                .lock()
                .expect("chunk source lock poisoned")
                .storage_id()
                .to_string(),
        }
    }

    pub fn content_length(&self) -> usize {
        match self {
            Self::Buffered(src) => src.lock().expect("chunk source lock poisoned").content_length(),
            Self::Custom(src) => src.lock().expect("chunk source lock poisoned").content_length(),
        }
    }

    pub fn as_buffered(&self) -> Option<&Arc<Mutex<HttpChunkBufferedSource>>> {
        match self {
            Self::Buffered(src) => Some(src),
            Self::Custom(_) => None,
        }
    }
}

/// Download queue abstraction (`adaptive::http::Downloader`).
#[derive(Default)]
pub struct Downloader {
    started: Mutex<bool>,
    chunks: Mutex<VecDeque<Arc<Mutex<HttpChunkBufferedSource>>>>,
}

impl Downloader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&self) -> bool {
        let mut started = self.started.lock().expect("downloader started lock poisoned");
        *started = true;
        true
    }

    pub fn is_started(&self) -> bool {
        *self.started.lock().expect("downloader started lock poisoned")
    }

    pub fn schedule(&self, source: Arc<Mutex<HttpChunkBufferedSource>>) {
        let mut chunks = self.chunks.lock().expect("downloader queue lock poisoned");
        if !chunks.iter().any(|existing| Arc::ptr_eq(existing, &source)) {
            chunks.push_back(source);
        }
    }

    pub fn cancel(&self, source: &Arc<Mutex<HttpChunkBufferedSource>>) {
        let mut chunks = self.chunks.lock().expect("downloader queue lock poisoned");
        chunks.retain(|existing| !Arc::ptr_eq(existing, source));
    }

    pub fn queued_count(&self) -> usize {
        self.chunks.lock().expect("downloader queue lock poisoned").len()
    }

    pub fn contains(&self, source: &Arc<Mutex<HttpChunkBufferedSource>>) -> bool {
        self.chunks
            .lock()
            .expect("downloader queue lock poisoned")
            .iter()
            .any(|existing| Arc::ptr_eq(existing, source))
    }

    pub fn pop_next(&self) -> Option<Arc<Mutex<HttpChunkBufferedSource>>> {
        self.chunks
            .lock()
            .expect("downloader queue lock poisoned")
            .pop_front()
    }
}

/// Base connection-manager state and rate-observer forwarding
/// (`adaptive::http::AbstractConnectionManager`).
pub struct AbstractConnectionManager {
    object_name: String,
    rate_observer: Option<Arc<dyn DownloadRateObserver>>,
    debug_log: Mutex<Vec<String>>,
}

impl Default for AbstractConnectionManager {
    fn default() -> Self {
        Self::new("adaptive-http")
    }
}

impl AbstractConnectionManager {
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            rate_observer: None,
            debug_log: Mutex::new(Vec::new()),
        }
    }

    pub fn object_name(&self) -> &str {
        &self.object_name
    }

    pub fn set_download_rate_observer(&mut self, observer: Option<Arc<dyn DownloadRateObserver>>) {
        self.rate_observer = observer;
    }

    pub fn update_download_rate(
        &self,
        source_id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    ) {
        if let Some(observer) = &self.rate_observer {
            let denom = if time != 0 { time } else { 1 };
            let kbps = 1000i64
                .saturating_mul(size as i64)
                .saturating_mul(8)
                / denom;
            let msg = format!(
                "{kbps}Kbps downloaded {}KBytes in {}ms latency {}ms [{}]",
                size / 1024,
                ms_from_vlc_tick(time),
                latency / 1000,
                source_id.as_str()
            );
            self.record_debug(msg);
            observer.update_download_rate(source_id, size, time, latency);
        }
    }

    pub fn delete_source(&self, _source: ChunkSourceHandle) {
        // Ownership is dropped here, mirroring `delete source;`.
    }

    pub fn debug_logs(&self) -> Vec<String> {
        self.debug_log
            .lock()
            .expect("debug log lock poisoned")
            .clone()
    }

    fn record_debug(&self, message: String) {
        self.debug_log
            .lock()
            .expect("debug log lock poisoned")
            .push(message);
    }
}

impl DownloadRateObserver for AbstractConnectionManager {
    fn update_download_rate(
        &self,
        source_id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    ) {
        AbstractConnectionManager::update_download_rate(self, source_id, size, time, latency);
    }
}

/// Abstract connection manager contract (`adaptive::http::AbstractConnectionManager` virtuals).
pub trait ConnectionManager: DownloadRateObserver {
    fn close_all_connections(&mut self);
    fn get_connection(&mut self, params: &ConnectionParams) -> Option<ConnectionHandle>;
    fn make_source(
        &mut self,
        url: &str,
        id: &AdaptiveId,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> ChunkSourceHandle;
    fn recycle_source(&mut self, source: ChunkSourceHandle);
    fn start(&mut self, source: &ChunkSourceHandle);
    fn cancel(&mut self, source: &ChunkSourceHandle);
}

/// Concrete HTTP connection pool, chunk cache, and download queue manager
/// (`adaptive::http::HTTPConnectionManager`).
pub struct HttpConnectionManager {
    base: AbstractConnectionManager,
    downloader: Option<Downloader>,
    downloader_hp: Option<Downloader>,
    lock: Mutex<()>,
    connection_pool: Vec<ConnectionHandle>,
    factories: VecDeque<Box<dyn AbstractConnectionFactory>>,
    local_allowed: bool,
    cache: VecDeque<Arc<Mutex<HttpChunkBufferedSource>>>,
    cache_total: usize,
    cache_max: usize,
}

impl Default for HttpConnectionManager {
    fn default() -> Self {
        Self::new("http-connection-manager")
    }
}

impl HttpConnectionManager {
    pub fn new(object_name: impl Into<String>) -> Self {
        let downloader = Downloader::new();
        let downloader_hp = Downloader::new();
        downloader.start();
        downloader_hp.start();

        Self {
            base: AbstractConnectionManager::new(object_name),
            downloader: Some(downloader),
            downloader_hp: Some(downloader_hp),
            lock: Mutex::new(()),
            connection_pool: Vec::new(),
            factories: VecDeque::new(),
            local_allowed: false,
            cache: VecDeque::new(),
            cache_total: 0,
            cache_max: DEFAULT_CACHE_MAX,
        }
    }

    pub fn base(&self) -> &AbstractConnectionManager {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut AbstractConnectionManager {
        &mut self.base
    }

    pub fn set_download_rate_observer(&mut self, observer: Option<Arc<dyn DownloadRateObserver>>) {
        self.base.set_download_rate_observer(observer);
    }

    pub fn set_local_connections_allowed(&mut self) {
        self.local_allowed = true;
    }

    pub fn is_local_connections_allowed(&self) -> bool {
        self.local_allowed
    }

    pub fn add_factory(&mut self, factory: Box<dyn AbstractConnectionFactory>) {
        self.factories.push_back(factory);
    }

    pub fn cache_total(&self) -> usize {
        self.cache_total
    }

    pub fn cache_max(&self) -> usize {
        self.cache_max
    }

    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    pub fn pool_len(&self) -> usize {
        self.connection_pool.len()
    }

    pub fn factory_count(&self) -> usize {
        self.factories.len()
    }

    pub fn downloader(&self) -> Option<&Downloader> {
        self.downloader.as_ref()
    }

    pub fn downloader_hp(&self) -> Option<&Downloader> {
        self.downloader_hp.as_ref()
    }

    pub fn close_all_connections(&mut self) {
        let _guard = self.lock.lock().expect("connection manager lock poisoned");
        Self::release_all_connections_locked(&self.connection_pool);
        self.connection_pool.clear();
    }

    fn release_all_connections_locked(pool: &[ConnectionHandle]) {
        for conn in pool {
            conn.lock().expect("connection lock poisoned").set_used(false);
        }
    }

    fn reuse_connection_locked(
        pool: &[ConnectionHandle],
        params: &ConnectionParams,
    ) -> Option<ConnectionHandle> {
        for conn in pool {
            let can_reuse = conn
                .lock()
                .expect("connection lock poisoned")
                .can_reuse(params);
            if can_reuse {
                return Some(Arc::clone(conn));
            }
        }
        None
    }

    pub fn get_connection(&mut self, params: &ConnectionParams) -> Option<ConnectionHandle> {
        if self.factories.is_empty() || self.downloader.is_none() || self.downloader_hp.is_none() {
            return None;
        }

        if params.is_local() && !self.local_allowed {
            return None;
        }

        let _guard = self.lock.lock().expect("connection manager lock poisoned");
        let conn = match Self::reuse_connection_locked(&self.connection_pool, params) {
            Some(existing) => existing,
            None => {
                let mut created = None;
                for factory in &mut self.factories {
                    created = factory.create_connection(params);
                    if created.is_some() {
                        break;
                    }
                }
                let new_conn = created?;
                self.connection_pool.push(Arc::clone(&new_conn));

                let prepared = new_conn
                    .lock()
                    .expect("connection lock poisoned")
                    .prepare(params);
                if !prepared {
                    return None;
                }
                new_conn
            }
        };

        conn.lock().expect("connection lock poisoned").set_used(true);
        Some(conn)
    }

    pub fn make_source(
        &mut self,
        url: &str,
        id: &AdaptiveId,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> ChunkSourceHandle {
        let storage_id = HttpChunkBufferedSource::make_storage_id(url, range);
        match chunk_type {
            ChunkType::Init | ChunkType::Index => {
                if let Some(pos) = self.cache.iter().position(|entry| {
                    entry
                        .lock()
                        .expect("cached source lock poisoned")
                        .storage_id()
                        == storage_id
                }) {
                    let cached = self
                        .cache
                        .remove(pos)
                        .expect("validated cache position must exist");
                    let content_len = cached
                        .lock()
                        .expect("cached source lock poisoned")
                        .content_length;
                    assert!(self.cache_total >= content_len);
                    self.cache_total -= content_len;
                    self.base.record_debug(format!(
                        "Cache GET '{}' usage {} bytes",
                        storage_id, self.cache_total
                    ));
                    return ChunkSourceHandle::Buffered(cached);
                }
                ChunkSourceHandle::Buffered(Arc::new(Mutex::new(HttpChunkBufferedSource::new(
                    url,
                    id.clone(),
                    chunk_type,
                    *range,
                ))))
            }
            ChunkType::Segment | ChunkType::Key | ChunkType::Playlist => ChunkSourceHandle::Buffered(
                Arc::new(Mutex::new(HttpChunkBufferedSource::new(
                    url,
                    id.clone(),
                    chunk_type,
                    *range,
                ))),
            ),
        }
    }

    pub fn recycle_source(&mut self, source: ChunkSourceHandle) {
        let cacheable = match source.chunk_type() {
            ChunkType::Index | ChunkType::Init => true,
            ChunkType::Key | ChunkType::Playlist | ChunkType::Segment => false,
        };

        if let ChunkSourceHandle::Buffered(buf) = source {
            let (storage_id, content_len) = {
                let guard = buf.lock().expect("buffered source lock poisoned");
                (guard.storage_id().to_string(), guard.content_length)
            };

            if cacheable && !storage_id.is_empty() && content_len > 0 && content_len < self.cache_max
            {
                while self.cache_max < self.cache_total + content_len {
                    let purged = self
                        .cache
                        .pop_back()
                        .expect("cache_total > 0 implies non-empty cache");
                    let (purged_id, purged_len) = {
                        let guard = purged.lock().expect("purged source lock poisoned");
                        (guard.storage_id().to_string(), guard.content_length)
                    };
                    assert!(self.cache_total >= purged_len);
                    self.cache_total -= purged_len;
                    self.base.record_debug(format!(
                        "Cache DEL '{}' usage {} bytes",
                        purged_id, self.cache_total
                    ));
                    self.base
                        .delete_source(ChunkSourceHandle::Buffered(purged));
                }
                self.cache.push_front(buf);
                self.cache_total += content_len;
                self.base.record_debug(format!(
                    "Cache PUT '{}' usage {} bytes",
                    storage_id, self.cache_total
                ));
            } else {
                self.base.delete_source(ChunkSourceHandle::Buffered(buf));
            }
        } else {
            self.base.delete_source(source);
        }
    }

    fn get_download_queue(&self, chunk_type: ChunkType) -> Option<&Downloader> {
        match chunk_type {
            ChunkType::Init | ChunkType::Index | ChunkType::Segment => self.downloader.as_ref(),
            ChunkType::Key | ChunkType::Playlist => self.downloader_hp.as_ref(),
        }
    }

    pub fn start(&self, source: &ChunkSourceHandle) {
        if let Some(src) = source.as_buffered() {
            let (is_done, chunk_type) = {
                let guard = src.lock().expect("buffered source lock poisoned");
                (guard.is_done(), guard.chunk_type())
            };
            if !is_done {
                if let Some(queue) = self.get_download_queue(chunk_type) {
                    queue.schedule(Arc::clone(src));
                }
            }
        }
    }

    pub fn cancel(&self, source: &ChunkSourceHandle) {
        if let Some(src) = source.as_buffered() {
            let chunk_type = src.lock().expect("buffered source lock poisoned").chunk_type();
            if let Some(queue) = self.get_download_queue(chunk_type) {
                queue.cancel(src);
            }
        }
    }
}

impl DownloadRateObserver for HttpConnectionManager {
    fn update_download_rate(
        &self,
        source_id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    ) {
        self.base
            .update_download_rate(source_id, size, time, latency);
    }
}

impl ConnectionManager for HttpConnectionManager {
    fn close_all_connections(&mut self) {
        HttpConnectionManager::close_all_connections(self);
    }

    fn get_connection(&mut self, params: &ConnectionParams) -> Option<ConnectionHandle> {
        HttpConnectionManager::get_connection(self, params)
    }

    fn make_source(
        &mut self,
        url: &str,
        id: &AdaptiveId,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> ChunkSourceHandle {
        HttpConnectionManager::make_source(self, url, id, chunk_type, range)
    }

    fn recycle_source(&mut self, source: ChunkSourceHandle) {
        HttpConnectionManager::recycle_source(self, source);
    }

    fn start(&mut self, source: &ChunkSourceHandle) {
        HttpConnectionManager::start(self, source);
    }

    fn cancel(&mut self, source: &ChunkSourceHandle) {
        HttpConnectionManager::cancel(self, source);
    }
}

impl Drop for HttpConnectionManager {
    fn drop(&mut self) {
        while let Some(purged) = self.cache.pop_back() {
            let (purged_id, purged_len) = {
                let guard = purged.lock().expect("purged source lock poisoned");
                (guard.storage_id().to_string(), guard.content_length)
            };
            assert!(self.cache_total >= purged_len);
            self.cache_total -= purged_len;
            self.base.record_debug(format!(
                "Cache DEL '{}' usage {} bytes",
                purged_id, self.cache_total
            ));
            self.base
                .delete_source(ChunkSourceHandle::Buffered(purged));
        }
        self.downloader.take();
        self.downloader_hp.take();
        self.close_all_connections();
        self.factories.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockConnection {
        used: bool,
        prepare_ok: bool,
        host: String,
        redirection: ConnectionParams,
    }

    impl AbstractConnection for MockConnection {
        fn prepare(&mut self, params: &ConnectionParams) -> bool {
            self.host = params.hostname().to_string();
            self.prepare_ok
        }

        fn can_reuse(&self, params: &ConnectionParams) -> bool {
            !self.used && self.host == params.hostname()
        }

        fn request(&mut self, _path: &str, _range: &BytesRange) -> RequestStatus {
            RequestStatus::Success
        }

        fn read(&mut self, _buffer: &mut [u8]) -> VlcResult<usize> {
            Ok(0)
        }

        fn content_length(&self) -> usize {
            0
        }

        fn bytes_read(&self) -> usize {
            0
        }

        fn content_type(&self) -> &str {
            "video/mp4"
        }

        fn redirection(&self) -> &ConnectionParams {
            &self.redirection
        }

        fn set_used(&mut self, used: bool) {
            self.used = used;
        }

        fn is_used(&self) -> bool {
            self.used
        }
    }

    struct MockFactory {
        prepare_ok: bool,
        created_count: Arc<Mutex<usize>>,
    }

    impl AbstractConnectionFactory for MockFactory {
        fn create_connection(&mut self, _params: &ConnectionParams) -> Option<ConnectionHandle> {
            *self.created_count.lock().unwrap() += 1;
            Some(Arc::new(Mutex::new(MockConnection {
                used: false,
                prepare_ok: self.prepare_ok,
                host: String::new(),
                redirection: ConnectionParams::default(),
            })))
        }
    }

    struct MockRateObserver {
        reports: Mutex<Vec<(String, usize, VlcTick, VlcTick)>>,
    }

    impl DownloadRateObserver for MockRateObserver {
        fn update_download_rate(
            &self,
            source_id: &AdaptiveId,
            size: usize,
            time: VlcTick,
            latency: VlcTick,
        ) {
            self.reports
                .lock()
                .unwrap()
                .push((source_id.as_str().to_string(), size, time, latency));
        }
    }

    #[test]
    fn test_connection_manager_defaults_local_gating_and_pool_reuse() {
        let mut mgr = HttpConnectionManager::new("test-mgr");
        assert_eq!(mgr.cache_max(), 1 << 19);
        assert_eq!(mgr.cache_total(), 0);
        assert!(!mgr.is_local_connections_allowed());
        assert!(mgr.downloader().unwrap().is_started());
        assert!(mgr.downloader_hp().unwrap().is_started());

        let http_params = ConnectionParams::new("https://cdn.example.com:8443/seg1.m4s");
        assert!(!http_params.is_local());
        assert_eq!(http_params.port(), 8443);
        assert!(mgr.get_connection(&http_params).is_none());

        let created = Arc::new(Mutex::new(0usize));
        mgr.add_factory(Box::new(MockFactory {
            prepare_ok: true,
            created_count: Arc::clone(&created),
        }));

        let local_params = ConnectionParams::new("file:///tmp/local.mp4");
        assert!(local_params.is_local());
        assert!(mgr.get_connection(&local_params).is_none());

        mgr.set_local_connections_allowed();
        let local_conn = mgr.get_connection(&local_params).unwrap();
        assert!(local_conn.lock().unwrap().is_used());

        let c1 = mgr.get_connection(&http_params).unwrap();
        assert_eq!(*created.lock().unwrap(), 2);
        c1.lock().unwrap().set_used(false);

        let c2 = mgr.get_connection(&http_params).unwrap();
        assert!(Arc::ptr_eq(&c1, &c2));
        assert_eq!(*created.lock().unwrap(), 2);

        mgr.close_all_connections();
        assert_eq!(mgr.pool_len(), 0);
        assert!(!c1.lock().unwrap().is_used());
    }

    #[test]
    fn test_chunk_cache_put_get_and_lru_eviction() {
        let mut mgr = HttpConnectionManager::new("cache-test");
        let id = AdaptiveId::from_u64(1);
        let init_range = BytesRange::with_bounds(0, 300_000);
        assert!(init_range.is_valid());
        assert!(!BytesRange::default().is_valid());

        // Non-cacheable segment source is not stored in cache.
        let seg = mgr.make_source("https://example.com/seg1.m4s", &id, ChunkType::Segment, &init_range);
        mgr.recycle_source(seg);
        assert_eq!(mgr.cache_len(), 0);
        assert_eq!(mgr.cache_total(), 0);

        // Cacheable init source (300_000 < 524_288) is cached and retrieved on hit.
        let init1 = mgr.make_source("https://example.com/init1.mp4", &id, ChunkType::Init, &init_range);
        mgr.recycle_source(init1);
        assert_eq!(mgr.cache_len(), 1);
        assert_eq!(mgr.cache_total(), 300_000);

        let hit = mgr.make_source("https://example.com/init1.mp4", &id, ChunkType::Init, &init_range);
        assert_eq!(mgr.cache_len(), 0);
        assert_eq!(mgr.cache_total(), 0);
        mgr.recycle_source(hit);
        assert_eq!(mgr.cache_len(), 1);
        assert_eq!(mgr.cache_total(), 300_000);

        // Recycling a second 300_000-byte Index source exceeds cache_max (524_288), evicting init1.
        let index_range = BytesRange::with_bounds(0, 300_000);
        let idx = mgr.make_source("https://example.com/idx.mp4", &id, ChunkType::Index, &index_range);
        mgr.recycle_source(idx);
        assert_eq!(mgr.cache_len(), 1);
        assert_eq!(mgr.cache_total(), 300_000);
    }

    #[test]
    fn test_download_queue_routing_start_and_cancel() {
        let mut mgr = HttpConnectionManager::new("queue-test");
        let id = AdaptiveId::from_str_id("rep-1080p");
        let range = BytesRange::new();

        let seg = mgr.make_source("https://example.com/s1.m4s", &id, ChunkType::Segment, &range);
        let key = mgr.make_source("https://example.com/k.key", &id, ChunkType::Key, &range);
        let pl = mgr.make_source("https://example.com/p.m3u8", &id, ChunkType::Playlist, &range);

        mgr.start(&seg);
        mgr.start(&key);
        mgr.start(&pl);
        assert_eq!(mgr.downloader().unwrap().queued_count(), 1);
        assert_eq!(mgr.downloader_hp().unwrap().queued_count(), 2);

        mgr.cancel(&key);
        assert_eq!(mgr.downloader_hp().unwrap().queued_count(), 1);

        // Done sources are not scheduled.
        let done_src = mgr.make_source("https://example.com/s2.m4s", &id, ChunkType::Segment, &range);
        done_src.as_buffered().unwrap().lock().unwrap().set_done(true);
        mgr.start(&done_src);
        assert_eq!(mgr.downloader().unwrap().queued_count(), 1);
    }

    #[test]
    fn test_download_rate_observer_forwarding_and_bw_debug() {
        let mut mgr = HttpConnectionManager::new("rate-test");
        let obs = Arc::new(MockRateObserver {
            reports: Mutex::new(Vec::new()),
        });
        mgr.set_download_rate_observer(Some(Arc::clone(&obs) as Arc<dyn DownloadRateObserver>));

        let id = AdaptiveId::from_str_id("stream-0");
        mgr.update_download_rate(&id, 128 * 1024, vlc_tick_from_ms(500), 25_000);
        mgr.update_download_rate(&id, 1024, 0, 1_000);

        let reports = obs.reports.lock().unwrap();
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0], ("stream-0".to_string(), 131_072, 500_000, 25_000));
        assert_eq!(reports[1], ("stream-0".to_string(), 1024, 0, 1_000));

        let logs = mgr.base().debug_logs();
        assert_eq!(logs.len(), 2);
        assert!(logs[0].contains("2097Kbps downloaded 128KBytes in 500ms latency 25ms [stream-0]"));
        assert!(logs[1].contains("downloaded 1KBytes in 0ms latency 1ms [stream-0]"));
    }
}
