//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/http/HTTPConnectionManager.h`
//! (and corresponding lifecycle logic from `HTTPConnectionManager.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/http/HTTPConnectionManager.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Default upper bound on cached `Init`/`Index` chunk bytes (`1 << 19` = 512 KiB).
pub const DEFAULT_HTTP_CACHE_MAX_BYTES: usize = 1 << 19;

/// Adaptive stream/source identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId {
    id: String,
}

impl AdaptiveId {
    pub fn new(id: impl Into<String>) -> Self {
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

/// Inclusive byte-range descriptor (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl BytesRange {
    pub const fn empty() -> Self {
        Self {
            bytes_start: 0,
            bytes_end: 0,
        }
    }

    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.bytes_end > self.bytes_start || (self.bytes_start == 0 && self.bytes_end == 0)
    }

    pub const fn is_bounded(&self) -> bool {
        self.bytes_end > self.bytes_start
    }

    pub const fn start_byte(&self) -> usize {
        self.bytes_start
    }

    pub const fn end_byte(&self) -> usize {
        self.bytes_end
    }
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

impl ChunkType {
    /// Returns `true` when this chunk type is eligible for the init/index source cache.
    pub const fn is_cacheable(self) -> bool {
        matches!(self, Self::Init | Self::Index)
    }

    /// Returns `true` when this chunk type is routed to the high-priority downloader.
    pub const fn is_high_priority(self) -> bool {
        matches!(self, Self::Key | Self::Playlist)
    }
}

/// Storage cache key type (`adaptive::http::StorageID`).
pub type StorageId = String;

/// HTTP/transport connection parameters (`adaptive::http::ConnectionParams`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ConnectionParams {
    uri: String,
    scheme: String,
    hostname: String,
    path: String,
    port: u16,
    use_access: bool,
}

impl ConnectionParams {
    pub fn new(uri: impl Into<String>) -> Self {
        let mut params = Self {
            uri: uri.into(),
            scheme: String::new(),
            hostname: String::new(),
            path: String::new(),
            port: 0,
            use_access: false,
        };
        params.parse();
        params
    }

    fn parse(&mut self) {
        self.scheme.clear();
        self.hostname.clear();
        self.path.clear();
        self.port = 0;

        let trimmed = self.uri.trim();
        if trimmed.is_empty() {
            return;
        }

        let rest = if let Some((scheme, after)) = trimmed.split_once("://") {
            self.scheme = scheme.to_ascii_lowercase();
            after
        } else {
            self.path = trimmed.to_string();
            return;
        };

        if self.scheme == "file" {
            self.path = rest.to_string();
            return;
        }

        let (authority, path_part) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };
        self.path = path_part.to_string();

        let host_port = authority
            .rsplit_once('@')
            .map(|(_, hp)| hp)
            .unwrap_or(authority);

        if let Some(stripped) = host_port.strip_prefix('[') {
            if let Some((ipv6, after_bracket)) = stripped.split_once(']') {
                self.hostname = ipv6.to_string();
                if let Some(port_str) = after_bracket.strip_prefix(':') {
                    self.port = port_str.parse::<u16>().unwrap_or(0);
                }
            } else {
                self.hostname = host_port.to_string();
            }
        } else if let Some((host, port_str)) = host_port.split_once(':') {
            self.hostname = host.to_string();
            self.port = port_str.parse::<u16>().unwrap_or(0);
        } else {
            self.hostname = host_port.to_string();
        }

        if self.port == 0 {
            self.port = match self.scheme.as_str() {
                "http" => 80,
                "https" => 443,
                _ => 0,
            };
        }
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

    pub fn is_local(&self) -> bool {
        self.scheme == "file" || (self.scheme.is_empty() && !self.path.is_empty())
    }

    pub fn set_path(&mut self, path: impl Into<String>) {
        self.path = path.into();
    }

    pub fn uses_access(&self) -> bool {
        self.use_access
    }

    pub fn set_use_access(&mut self, use_access: bool) {
        self.use_access = use_access;
    }
}

/// Download rate observation callback (`adaptive::IDownloadRateObserver`).
pub trait DownloadRateObserver {
    fn update_download_rate(
        &mut self,
        source_id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    );
}

/// Abstract connection contract (`adaptive::http::AbstractConnection`).
pub trait HttpConnection {
    fn prepare(&mut self, params: &ConnectionParams) -> bool;
    fn can_reuse(&self, params: &ConnectionParams) -> bool;
    fn set_used(&mut self, used: bool);
    fn is_used(&self) -> bool;
}

/// Shared handle to a pooled connection.
pub type SharedConnection = Arc<Mutex<Box<dyn HttpConnection + Send>>>;

/// Factory interface creating connections for a set of parameters
/// (`adaptive::http::AbstractConnectionFactory`).
pub trait ConnectionFactory {
    fn create_connection(
        &mut self,
        object_name: Option<&str>,
        params: &ConnectionParams,
    ) -> Option<Box<dyn HttpConnection + Send>>;
}

/// Abstract chunk source contract (`adaptive::http::AbstractChunkSource`).
pub trait ChunkSource {
    fn chunk_type(&self) -> ChunkType;
    fn storage_id(&self) -> &str;
    fn content_length(&self) -> usize;
    fn is_done(&self) -> bool;
}

/// Buffered HTTP chunk source managed by `HttpConnectionManager`
/// (`adaptive::http::HTTPChunkBufferedSource`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpChunkBufferedSource {
    pub seq_id: u64,
    pub url: String,
    pub source_id: AdaptiveId,
    pub chunk_type: ChunkType,
    pub bytes_range: BytesRange,
    pub storage_id: StorageId,
    pub content_length: usize,
    pub done: bool,
    pub buffer: Vec<u8>,
}

impl HttpChunkBufferedSource {
    /// Builds a canonical storage identifier matching `HTTPChunkSource::makeStorageID`.
    pub fn make_storage_id(url: &str, range: &BytesRange) -> StorageId {
        format!("{}{}@{}", range.start_byte(), range.end_byte(), url)
    }

    pub fn new(
        seq_id: u64,
        url: impl Into<String>,
        source_id: AdaptiveId,
        chunk_type: ChunkType,
        bytes_range: BytesRange,
    ) -> Self {
        let url_str = url.into();
        let storage_id = Self::make_storage_id(&url_str, &bytes_range);
        Self {
            seq_id,
            url: url_str,
            source_id,
            chunk_type,
            bytes_range,
            storage_id,
            content_length: 0,
            done: false,
            buffer: Vec::new(),
        }
    }
}

impl ChunkSource for HttpChunkBufferedSource {
    fn chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    fn storage_id(&self) -> &str {
        &self.storage_id
    }

    fn content_length(&self) -> usize {
        self.content_length
    }

    fn is_done(&self) -> bool {
        self.done
    }
}

/// Identifies which downloader queue handles a chunk.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DownloadQueueKind {
    Standard,
    HighPriority,
}

/// Asynchronous chunk downloader queue (`adaptive::http::Downloader`).
#[derive(Debug, Default)]
pub struct Downloader {
    started: bool,
    scheduled: VecDeque<u64>,
}

impl Downloader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn start(&mut self) -> bool {
        self.started = true;
        true
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn schedule(&mut self, source_seq_id: u64) {
        if !self.scheduled.contains(&source_seq_id) {
            self.scheduled.push_back(source_seq_id);
        }
    }

    pub fn cancel(&mut self, source_seq_id: u64) -> bool {
        if let Some(pos) = self.scheduled.iter().position(|&id| id == source_seq_id) {
            self.scheduled.remove(pos);
            true
        } else {
            false
        }
    }

    pub fn contains(&self, source_seq_id: u64) -> bool {
        self.scheduled.contains(&source_seq_id)
    }

    pub fn pending_count(&self) -> usize {
        self.scheduled.len()
    }
}

/// Abstract connection manager contract (`adaptive::http::AbstractConnectionManager`).
pub trait ConnectionManager: DownloadRateObserver {
    fn close_all_connections(&mut self);
    fn get_connection(&mut self, params: &ConnectionParams) -> Option<SharedConnection>;
    fn make_source(
        &mut self,
        url: &str,
        id: &AdaptiveId,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> HttpChunkBufferedSource;
    fn recycle_source(&mut self, source: HttpChunkBufferedSource);
    fn start(&mut self, source: &HttpChunkBufferedSource);
    fn cancel(&mut self, source: &HttpChunkBufferedSource);
    fn set_download_rate_observer(&mut self, observer: Option<Box<dyn DownloadRateObserver + Send>>);
}

/// Shared base state for `AbstractConnectionManager`.
pub struct AbstractConnectionManagerState {
    object_name: Option<String>,
    rate_observer: Option<Box<dyn DownloadRateObserver + Send>>,
    last_bitrate_kbps: i64,
}

impl AbstractConnectionManagerState {
    pub fn new(object_name: Option<String>) -> Self {
        Self {
            object_name,
            rate_observer: None,
            last_bitrate_kbps: 0,
        }
    }

    pub fn object_name(&self) -> Option<&str> {
        self.object_name.as_deref()
    }

    pub fn last_bitrate_kbps(&self) -> i64 {
        self.last_bitrate_kbps
    }

    /// Computes download throughput in kbps using VLC's exact formula:
    /// `1000 * size * 8 / (time != 0 ? time : 1)`.
    pub fn compute_bitrate_kbps(size: usize, time: VlcTick) -> i64 {
        let denom = if time != 0 { time } else { 1 };
        let bits_kilo = (size as i128).saturating_mul(1000).saturating_mul(8);
        (bits_kilo / (denom as i128)) as i64
    }

    pub fn set_download_rate_observer(
        &mut self,
        observer: Option<Box<dyn DownloadRateObserver + Send>>,
    ) {
        self.rate_observer = observer;
    }

    pub fn update_download_rate(
        &mut self,
        source_id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    ) {
        if let Some(observer) = self.rate_observer.as_mut() {
            self.last_bitrate_kbps = Self::compute_bitrate_kbps(size, time);
            observer.update_download_rate(source_id, size, time, latency);
        }
    }
}

/// Concrete HTTP connection pool, downloader scheduler, and init/index cache
/// (`adaptive::http::HTTPConnectionManager`).
pub struct HttpConnectionManager {
    base: AbstractConnectionManagerState,
    downloader: Downloader,
    downloader_hp: Downloader,
    connection_pool: Mutex<Vec<SharedConnection>>,
    factories: Vec<Box<dyn ConnectionFactory + Send>>,
    local_allowed: bool,
    cache: VecDeque<HttpChunkBufferedSource>,
    cache_total: usize,
    cache_max: usize,
    next_source_seq: u64,
}

impl HttpConnectionManager {
    pub fn new(object_name: Option<String>) -> Self {
        let mut downloader = Downloader::new();
        let mut downloader_hp = Downloader::new();
        downloader.start();
        downloader_hp.start();

        Self {
            base: AbstractConnectionManagerState::new(object_name),
            downloader,
            downloader_hp,
            connection_pool: Mutex::new(Vec::new()),
            factories: Vec::new(),
            local_allowed: false,
            cache: VecDeque::new(),
            cache_total: 0,
            cache_max: DEFAULT_HTTP_CACHE_MAX_BYTES,
            next_source_seq: 1,
        }
    }

    pub fn set_local_connections_allowed(&mut self) {
        self.local_allowed = true;
    }

    pub fn is_local_connections_allowed(&self) -> bool {
        self.local_allowed
    }

    pub fn add_factory(&mut self, factory: Box<dyn ConnectionFactory + Send>) {
        self.factories.push(factory);
    }

    pub fn cache_total(&self) -> usize {
        self.cache_total
    }

    pub fn cache_max(&self) -> usize {
        self.cache_max
    }

    pub fn set_cache_max(&mut self, max_bytes: usize) {
        self.cache_max = max_bytes;
    }

    pub fn cache_len(&self) -> usize {
        self.cache.len()
    }

    pub fn pool_len(&self) -> usize {
        self.connection_pool
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    pub fn last_bitrate_kbps(&self) -> i64 {
        self.base.last_bitrate_kbps()
    }

    pub fn standard_downloader(&self) -> &Downloader {
        &self.downloader
    }

    pub fn high_priority_downloader(&self) -> &Downloader {
        &self.downloader_hp
    }

    pub fn download_queue_kind(&self, source: &dyn ChunkSource) -> DownloadQueueKind {
        if source.chunk_type().is_high_priority() {
            DownloadQueueKind::HighPriority
        } else {
            DownloadQueueKind::Standard
        }
    }

    fn get_download_queue_mut(&mut self, chunk_type: ChunkType) -> &mut Downloader {
        match chunk_type {
            ChunkType::Init | ChunkType::Index | ChunkType::Segment => &mut self.downloader,
            ChunkType::Key | ChunkType::Playlist => &mut self.downloader_hp,
        }
    }

    fn release_all_connections(pool: &[SharedConnection]) {
        for conn in pool {
            let mut guard = conn.lock().unwrap_or_else(|e| e.into_inner());
            guard.set_used(false);
        }
    }

    fn reuse_connection(
        pool: &[SharedConnection],
        params: &ConnectionParams,
    ) -> Option<SharedConnection> {
        for conn in pool {
            let guard = conn.lock().unwrap_or_else(|e| e.into_inner());
            if guard.can_reuse(params) {
                return Some(Arc::clone(conn));
            }
        }
        None
    }

    fn alloc_seq_id(&mut self) -> u64 {
        let id = self.next_source_seq;
        self.next_source_seq = self.next_source_seq.saturating_add(1);
        id
    }
}

impl DownloadRateObserver for HttpConnectionManager {
    fn update_download_rate(
        &mut self,
        source_id: &AdaptiveId,
        size: usize,
        time: VlcTick,
        latency: VlcTick,
    ) {
        self.base.update_download_rate(source_id, size, time, latency);
    }
}

impl ConnectionManager for HttpConnectionManager {
    fn close_all_connections(&mut self) {
        let mut pool = self
            .connection_pool
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        Self::release_all_connections(&pool);
        pool.clear();
    }

    fn get_connection(&mut self, params: &ConnectionParams) -> Option<SharedConnection> {
        if self.factories.is_empty()
            || !self.downloader.is_started()
            || !self.downloader_hp.is_started()
        {
            return None;
        }

        if params.is_local() && !self.local_allowed {
            return None;
        }

        let mut pool = self
            .connection_pool
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        if let Some(reused) = Self::reuse_connection(&pool, params) {
            reused
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .set_used(true);
            return Some(reused);
        }

        let object_name = self.base.object_name().map(str::to_owned);
        let mut created: Option<Box<dyn HttpConnection + Send>> = None;
        for factory in &mut self.factories {
            created = factory.create_connection(object_name.as_deref(), params);
            if created.is_some() {
                break;
            }
        }

        let conn_box = created?;
        let shared = Arc::new(Mutex::new(conn_box));
        pool.push(Arc::clone(&shared));

        let prepared = {
            let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
            guard.prepare(params)
        };
        if !prepared {
            return None;
        }

        shared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .set_used(true);
        Some(shared)
    }

    fn make_source(
        &mut self,
        url: &str,
        id: &AdaptiveId,
        chunk_type: ChunkType,
        range: &BytesRange,
    ) -> HttpChunkBufferedSource {
        let storage_id = HttpChunkBufferedSource::make_storage_id(url, range);
        if chunk_type.is_cacheable() {
            if let Some(pos) = self
                .cache
                .iter()
                .position(|entry| entry.storage_id == storage_id)
            {
                if let Some(hit) = self.cache.remove(pos) {
                    debug_assert!(self.cache_total >= hit.content_length);
                    self.cache_total = self.cache_total.saturating_sub(hit.content_length);
                    return hit;
                }
            }
        }

        let seq_id = self.alloc_seq_id();
        HttpChunkBufferedSource::new(seq_id, url, id.clone(), chunk_type, *range)
    }

    fn recycle_source(&mut self, source: HttpChunkBufferedSource) {
        let cacheable = source.chunk_type().is_cacheable();
        if cacheable
            && !source.storage_id.is_empty()
            && source.content_length > 0
            && source.content_length < self.cache_max
        {
            while self.cache_max < self.cache_total.saturating_add(source.content_length) {
                let Some(purged) = self.cache.pop_back() else {
                    break;
                };
                debug_assert!(self.cache_total >= purged.content_length);
                self.cache_total = self.cache_total.saturating_sub(purged.content_length);
            }
            self.cache_total = self.cache_total.saturating_add(source.content_length);
            self.cache.push_front(source);
        }
    }

    fn start(&mut self, source: &HttpChunkBufferedSource) {
        if !source.is_done() {
            let seq_id = source.seq_id;
            let chunk_type = source.chunk_type();
            self.get_download_queue_mut(chunk_type).schedule(seq_id);
        }
    }

    fn cancel(&mut self, source: &HttpChunkBufferedSource) {
        let seq_id = source.seq_id;
        let chunk_type = source.chunk_type();
        self.get_download_queue_mut(chunk_type).cancel(seq_id);
    }

    fn set_download_rate_observer(
        &mut self,
        observer: Option<Box<dyn DownloadRateObserver + Send>>,
    ) {
        self.base.set_download_rate_observer(observer);
    }
}

impl Drop for HttpConnectionManager {
    fn drop(&mut self) {
        while let Some(purged) = self.cache.pop_back() {
            debug_assert!(self.cache_total >= purged.content_length);
            self.cache_total = self.cache_total.saturating_sub(purged.content_length);
        }
        self.close_all_connections();
        self.factories.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockConnection {
        host: String,
        used: bool,
        prepare_ok: bool,
    }

    impl HttpConnection for MockConnection {
        fn prepare(&mut self, params: &ConnectionParams) -> bool {
            self.host = params.hostname().to_string();
            self.prepare_ok
        }

        fn can_reuse(&self, params: &ConnectionParams) -> bool {
            !self.used && self.host == params.hostname()
        }

        fn set_used(&mut self, used: bool) {
            self.used = used;
        }

        fn is_used(&self) -> bool {
            self.used
        }
    }

    struct MockFactory {
        created: Arc<AtomicUsize>,
        prepare_ok: bool,
    }

    impl ConnectionFactory for MockFactory {
        fn create_connection(
            &mut self,
            _object_name: Option<&str>,
            _params: &ConnectionParams,
        ) -> Option<Box<dyn HttpConnection + Send>> {
            self.created.fetch_add(1, Ordering::SeqCst);
            Some(Box::new(MockConnection {
                host: String::new(),
                used: false,
                prepare_ok: self.prepare_ok,
            }))
        }
    }

    struct MockRateObserver {
        records: Arc<Mutex<Vec<(String, usize, VlcTick, VlcTick)>>>,
    }

    impl DownloadRateObserver for MockRateObserver {
        fn update_download_rate(
            &mut self,
            source_id: &AdaptiveId,
            size: usize,
            time: VlcTick,
            latency: VlcTick,
        ) {
            self.records.lock().unwrap().push((
                source_id.as_str().to_string(),
                size,
                time,
                latency,
            ));
        }
    }

    #[test]
    fn connection_reuse_and_local_gate() {
        let mut mgr = HttpConnectionManager::new(Some("adaptive-test".into()));
        let created = Arc::new(AtomicUsize::new(0));
        mgr.add_factory(Box::new(MockFactory {
            created: Arc::clone(&created),
            prepare_ok: true,
        }));

        let local_params = ConnectionParams::new("file:///tmp/segment.ts");
        assert!(local_params.is_local());
        assert!(mgr.get_connection(&local_params).is_none());

        mgr.set_local_connections_allowed();
        assert!(mgr.is_local_connections_allowed());

        let http_params = ConnectionParams::new("https://cdn.example.com/live/init.mp4");
        assert_eq!(http_params.hostname(), "cdn.example.com");
        assert_eq!(http_params.port(), 443);

        let conn1 = mgr.get_connection(&http_params).expect("first connection");
        assert_eq!(created.load(Ordering::SeqCst), 1);
        assert_eq!(mgr.pool_len(), 1);
        assert!(conn1.lock().unwrap().is_used());

        // While conn1 is still in use, a second request allocates a new pooled connection.
        let conn2 = mgr.get_connection(&http_params).expect("second connection");
        assert_eq!(created.load(Ordering::SeqCst), 2);
        assert_eq!(mgr.pool_len(), 2);

        // Release conn1 and verify it is reused without invoking the factory again.
        conn1.lock().unwrap().set_used(false);
        let conn3 = mgr.get_connection(&http_params).expect("reused connection");
        assert_eq!(created.load(Ordering::SeqCst), 2);
        assert!(Arc::ptr_eq(&conn1, &conn3));
        assert!(conn2.lock().unwrap().is_used());

        mgr.close_all_connections();
        assert_eq!(mgr.pool_len(), 0);
        assert!(!conn1.lock().unwrap().is_used());
        assert!(!conn2.lock().unwrap().is_used());
    }

    #[test]
    fn init_index_cache_lru_eviction_and_hit() {
        let mut mgr = HttpConnectionManager::new(None);
        assert_eq!(mgr.cache_max(), DEFAULT_HTTP_CACHE_MAX_BYTES);
        mgr.set_cache_max(100);

        let id = AdaptiveId::from_u64(42);
        let range = BytesRange::new(0, 49);

        let mut init1 = mgr.make_source("https://cdn.example.com/init1.mp4", &id, ChunkType::Init, &range);
        init1.content_length = 60;
        mgr.recycle_source(init1);
        assert_eq!(mgr.cache_len(), 1);
        assert_eq!(mgr.cache_total(), 60);

        let mut index2 = mgr.make_source("https://cdn.example.com/idx2.mp4", &id, ChunkType::Index, &range);
        index2.content_length = 60;
        mgr.recycle_source(index2);
        // Evicts init1 so cache_total stays within cache_max (100).
        assert_eq!(mgr.cache_len(), 1);
        assert_eq!(mgr.cache_total(), 60);

        // Cache hit for idx2 pops it from cache and resets cache_total to 0.
        let hit = mgr.make_source("https://cdn.example.com/idx2.mp4", &id, ChunkType::Index, &range);
        assert_eq!(hit.content_length, 60);
        assert_eq!(mgr.cache_len(), 0);
        assert_eq!(mgr.cache_total(), 0);

        // Segment chunks must never be cached.
        let mut seg = mgr.make_source("https://cdn.example.com/seg1.m4s", &id, ChunkType::Segment, &range);
        seg.content_length = 50;
        mgr.recycle_source(seg);
        assert_eq!(mgr.cache_len(), 0);
        assert_eq!(mgr.cache_total(), 0);
    }

    #[test]
    fn downloader_priority_routing_and_rate_observer() {
        let mut mgr = HttpConnectionManager::new(None);
        let records = Arc::new(Mutex::new(Vec::new()));
        mgr.set_download_rate_observer(Some(Box::new(MockRateObserver {
            records: Arc::clone(&records),
        })));

        let id = AdaptiveId::new("stream-0");
        let range = BytesRange::empty();

        let seg = mgr.make_source("https://cdn.example.com/seg.m4s", &id, ChunkType::Segment, &range);
        let key = mgr.make_source("https://cdn.example.com/key.bin", &id, ChunkType::Key, &range);
        let mut done_pl = mgr.make_source("https://cdn.example.com/pl.m3u8", &id, ChunkType::Playlist, &range);
        done_pl.done = true;

        assert_eq!(mgr.download_queue_kind(&seg), DownloadQueueKind::Standard);
        assert_eq!(mgr.download_queue_kind(&key), DownloadQueueKind::HighPriority);

        mgr.start(&seg);
        mgr.start(&key);
        mgr.start(&done_pl);

        assert!(mgr.standard_downloader().contains(seg.seq_id));
        assert!(mgr.high_priority_downloader().contains(key.seq_id));
        assert!(!mgr.high_priority_downloader().contains(done_pl.seq_id));

        mgr.cancel(&seg);
        assert!(!mgr.standard_downloader().contains(seg.seq_id));
        assert_eq!(mgr.standard_downloader().pending_count(), 0);

        mgr.update_download_rate(&id, 128 * 1024, vlc_tick_from_ms(500), vlc_tick_from_ms(20));
        assert!(mgr.last_bitrate_kbps() > 0);
        assert_eq!(records.lock().unwrap().len(), 1);
    }
}
