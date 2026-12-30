//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/segments.c`.
//!
//! Upstream source: `modules/stream_out/hls/segments.c` (and accompanying declarations
//! in `modules/stream_out/hls/segments.h`, `hls.h`, and `storage.h`).
//! Copyright (C) 2023 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::prelude::*;

/// HTTP method constant matching VLC `HTTPD_MSG_GET` for segment URL registration.
pub const HTTPD_MSG_GET: u32 = 1;

/// HLS playlist container/format type (`enum hls_playlist_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum HlsPlaylistType {
    /// MPEG-2 Transport Stream (`.ts`, `video/MP2T`).
    #[default]
    Ts = 0,
    /// Fragmented MP4 (`.m4s`, `video/mp4`).
    Mp4 = 1,
    /// WebVTT subtitles (`.vtt`, `text/vtt`).
    WebVtt = 2,
}

/// String identifiers matching `HLS_PLAYLIST_TYPE_STRINGS` in `hls.h`.
pub const HLS_PLAYLIST_TYPE_STRINGS: [&str; 3] = ["ts", "fmp4", "webvtt"];

impl HlsPlaylistType {
    /// Parses a playlist type name (`"ts"`, `"fmp4"`, `"webvtt"`), matching
    /// `hls_playlist_type_FromString`.
    pub fn from_str_name(s: &str) -> VlcResult<Self> {
        match s {
            "ts" => Ok(Self::Ts),
            "fmp4" => Ok(Self::Mp4),
            "webvtt" => Ok(Self::WebVtt),
            _ => Err(VlcError::NotFound(format!("unknown HLS playlist type: {s}"))),
        }
    }

    /// Returns the segment file extension (`"ts"`, `"m4s"`, or `"vtt"`).
    pub const fn file_extension(self) -> &'static str {
        hls_segment_queue_get_file_extension(self)
    }

    /// Returns the MIME content type (`"video/MP2T"`, `"video/mp4"`, or `"text/vtt"`).
    pub const fn mime_type(self) -> &'static str {
        hls_segment_queue_get_mime(self)
    }
}

/// Global HLS module configuration (`struct hls_config` from `hls.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsConfig {
    pub base_url: String,
    pub outdir: Option<String>,
    pub max_segments: u32,
    pub pace: bool,
    pub segment_length: VlcTick,
    pub max_segment_length: VlcTick,
    pub max_memory: usize,
    pub preferred_type: HlsPlaylistType,
    pub legacy_codecs: bool,
}

impl Default for HlsConfig {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            outdir: None,
            max_segments: 0,
            pace: false,
            segment_length: vlc_tick_from_sec(4),
            max_segment_length: vlc_tick_from_sec(4),
            max_memory: 0,
            preferred_type: HlsPlaylistType::Ts,
            legacy_codecs: false,
        }
    }
}

impl HlsConfig {
    /// Returns `true` when in-memory segment storage is enabled (`outdir == NULL`).
    pub fn is_mem_storage_enabled(&self) -> bool {
        self.outdir.is_none()
    }
}

/// Storage creation parameters (`struct hls_storage_config` from `storage.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsStorageConfig<'a> {
    pub name: &'a str,
    pub mime: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum HlsStorageBackend {
    Memory(Vec<u8>),
    File(PathBuf),
}

/// Backing storage for an HLS segment or manifest (`hls_storage_t` from `storage.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsStorage {
    mime: &'static str,
    size: usize,
    backend: HlsStorageBackend,
}

impl HlsStorage {
    /// Creates an `HlsStorage` from a chain of `VlcFrame` blocks (`hls_storage_FromBlocks`).
    ///
    /// Consumes `content`, concatenating frame payloads in memory when
    /// `hls_config.is_mem_storage_enabled()` is true, or writing them to
    /// `<outdir>/<config.name>` otherwise.
    pub fn from_blocks(
        content: Vec<VlcFrame>,
        config: &HlsStorageConfig<'_>,
        hls_config: &HlsConfig,
    ) -> VlcResult<Self> {
        let total_size: usize = content.iter().map(|frame| frame.data.len()).sum();

        if hls_config.is_mem_storage_enabled() {
            let mut buffer = Vec::with_capacity(total_size);
            for frame in content {
                buffer.extend_from_slice(&frame.data);
            }
            return Ok(Self {
                mime: config.mime,
                size: total_size,
                backend: HlsStorageBackend::Memory(buffer),
            });
        }

        let outdir = hls_config
            .outdir
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("missing outdir for fs storage".into()))?;
        let path = Path::new(outdir).join(config.name);
        let mut file = fs::File::create(&path)
            .map_err(|e| VlcError::Io(format!("failed to create {}: {e}", path.display())))?;
        for frame in &content {
            file.write_all(&frame.data)
                .map_err(|e| VlcError::Io(format!("failed to write {}: {e}", path.display())))?;
        }

        Ok(Self {
            mime: config.mime,
            size: total_size,
            backend: HlsStorageBackend::File(path),
        })
    }

    /// Returns the MIME type associated with this storage.
    pub const fn mime(&self) -> &'static str {
        self.mime
    }

    /// Returns the byte length of the stored segment (`hls_storage_GetSize`).
    pub const fn size(&self) -> usize {
        self.size
    }

    /// Reads and returns a copy of the stored segment bytes (`hls_storage_t::get_content`).
    pub fn get_content(&self) -> VlcResult<Vec<u8>> {
        match &self.backend {
            HlsStorageBackend::Memory(bytes) => Ok(bytes.clone()),
            HlsStorageBackend::File(path) => fs::read(path)
                .map_err(|e| VlcError::Io(format!("failed to read {}: {e}", path.display()))),
        }
    }
}

/// Callback invoked when an HTTP request matches a registered segment URL (`httpd_callback_t`).
pub type HttpdCallback = Arc<dyn Fn(u32, &Arc<HlsStorage>) -> VlcResult<Vec<u8>> + Send + Sync>;

/// Registered HTTP URL handle (`httpd_url_t *`). Dropping deletes the registration
/// (`httpd_UrlDelete`).
pub trait HlsHttpdUrl: std::fmt::Debug + Send + Sync {
    /// Registers a request handler (`httpd_UrlCatch`) for `msg` with `storage` context.
    fn catch(
        &mut self,
        msg: u32,
        callback: Option<HttpdCallback>,
        storage: Arc<HlsStorage>,
    );

    /// Returns the registered URL string.
    fn url(&self) -> &str;
}

/// Abstract HTTP server host (`httpd_host_t *`) capable of registering segment URLs.
pub trait HlsHttpdHost: std::fmt::Debug + Send + Sync {
    /// Creates and registers a new URL endpoint (`httpd_UrlNew`).
    fn url_new(&self, url: &str) -> VlcResult<Box<dyn HlsHttpdUrl>>;
}

/// A single HLS media or subtitle segment (`hls_segment_t` in `segments.h`).
#[derive(Debug)]
pub struct HlsSegment {
    pub url: String,
    pub id: u32,
    pub length: VlcTick,
    pub storage: Arc<HlsStorage>,
    pub http_url: Option<Box<dyn HlsHttpdUrl>>,
}

/// Configuration for initializing an `HlsSegmentQueue` (`struct hls_segment_queue_config`).
#[derive(Clone, Default)]
pub struct HlsSegmentQueueConfig {
    pub playlist_id: u32,
    pub playlist_type: HlsPlaylistType,
    pub httpd_ref: Option<Arc<dyn HlsHttpdHost>>,
    pub httpd_callback: Option<HttpdCallback>,
}

impl std::fmt::Debug for HlsSegmentQueueConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HlsSegmentQueueConfig")
            .field("playlist_id", &self.playlist_id)
            .field("playlist_type", &self.playlist_type)
            .field("httpd_ref", &self.httpd_ref)
            .field("has_httpd_callback", &self.httpd_callback.is_some())
            .finish()
    }
}

/// Bounded/unbounded FIFO queue of HLS segments (`hls_segment_queue_t`).
pub struct HlsSegmentQueue {
    playlist_id: u32,
    total_segments: u32,
    httpd_ref: Option<Arc<dyn HlsHttpdHost>>,
    httpd_callback: Option<HttpdCallback>,
    file_extension: &'static str,
    mime: &'static str,
    hls_config: Arc<HlsConfig>,
    segments: VecDeque<HlsSegment>,
}

impl std::fmt::Debug for HlsSegmentQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HlsSegmentQueue")
            .field("playlist_id", &self.playlist_id)
            .field("total_segments", &self.total_segments)
            .field("file_extension", &self.file_extension)
            .field("mime", &self.mime)
            .field("hls_config", &self.hls_config)
            .field("active_segments", &self.segments.len())
            .finish()
    }
}

/// Maps an `HlsPlaylistType` to its segment filename extension
/// (`hls_segment_queue_GetFileExtension` in `segments.c`).
pub const fn hls_segment_queue_get_file_extension(playlist_type: HlsPlaylistType) -> &'static str {
    match playlist_type {
        HlsPlaylistType::Ts => "ts",
        HlsPlaylistType::Mp4 => "m4s",
        HlsPlaylistType::WebVtt => "vtt",
    }
}

/// Maps an `HlsPlaylistType` to its MIME content type
/// (`hls_segment_queue_GetMIME` in `segments.c`).
pub const fn hls_segment_queue_get_mime(playlist_type: HlsPlaylistType) -> &'static str {
    match playlist_type {
        HlsPlaylistType::Ts => "video/MP2T",
        HlsPlaylistType::Mp4 => "video/mp4",
        HlsPlaylistType::WebVtt => "text/vtt",
    }
}

impl HlsSegmentQueue {
    /// Initializes a new segment queue (`hls_segment_queue_Init`).
    pub fn new(config: HlsSegmentQueueConfig, hls_config: impl Into<Arc<HlsConfig>>) -> Self {
        Self {
            playlist_id: config.playlist_id,
            total_segments: 0,
            httpd_ref: config.httpd_ref,
            httpd_callback: config.httpd_callback,
            file_extension: hls_segment_queue_get_file_extension(config.playlist_type),
            mime: hls_segment_queue_get_mime(config.playlist_type),
            hls_config: hls_config.into(),
            segments: VecDeque::new(),
        }
    }

    /// Re-initializes this queue in place (`hls_segment_queue_Init`).
    pub fn init(&mut self, config: HlsSegmentQueueConfig, hls_config: impl Into<Arc<HlsConfig>>) {
        *self = Self::new(config, hls_config);
    }

    /// Destroys and removes all active segments in the queue (`hls_segment_queue_Clear`).
    ///
    /// Note: Preserves `total_segments`, matching upstream `hls_segment_queue_Clear`.
    pub fn clear(&mut self) {
        self.segments.clear();
    }

    /// Adds a new segment to the queue (`hls_segment_queue_NewSegment`).
    ///
    /// If the queue has reached `hls_config.max_segments`, the oldest segment
    /// is popped and destroyed before appending the new segment.
    pub fn new_segment(&mut self, content: Vec<VlcFrame>, length: VlcTick) -> VlcResult<()> {
        let id = self.total_segments;
        let url = format!(
            "{}/playlist-{}-{}.{}",
            self.hls_config.base_url, self.playlist_id, id, self.file_extension
        );

        let storage_name = &url[self.hls_config.base_url.len() + 1..];
        let storage_conf = HlsStorageConfig {
            name: storage_name,
            mime: self.mime,
        };
        let storage = Arc::new(HlsStorage::from_blocks(
            content,
            &storage_conf,
            &self.hls_config,
        )?);

        let http_url = if let Some(httpd) = &self.httpd_ref {
            let mut handle = httpd.url_new(&url)?;
            handle.catch(HTTPD_MSG_GET, self.httpd_callback.clone(), Arc::clone(&storage));
            Some(handle)
        } else {
            None
        };

        if self.is_at_max_capacity() {
            let old = self.segments.pop_front();
            drop(old);
        }

        self.total_segments = self.total_segments.wrapping_add(1);
        self.segments.push_back(HlsSegment {
            url,
            id,
            length,
            storage,
            http_url,
        });
        Ok(())
    }

    /// Returns `true` when `max_segments != 0 && max_segments <= total_segments`
    /// (`hls_segment_queue_IsAtMaxCapacity`).
    pub fn is_at_max_capacity(&self) -> bool {
        self.hls_config.max_segments != 0
            && self.hls_config.max_segments <= self.total_segments
    }

    /// Returns the oldest segment in the queue, if any (`hls_segment_GetFirst`).
    pub fn first(&self) -> Option<&HlsSegment> {
        self.segments.front()
    }

    /// Iterates over active segments from oldest to newest (`hls_segment_queue_Foreach`).
    pub fn segments(&self) -> impl Iterator<Item = &HlsSegment> {
        self.segments.iter()
    }

    /// Iterates mutably over active segments from oldest to newest.
    pub fn segments_mut(&mut self) -> impl Iterator<Item = &mut HlsSegment> {
        self.segments.iter_mut()
    }

    /// Returns the number of currently retained segments in the queue.
    pub fn len(&self) -> usize {
        self.segments.len()
    }

    /// Returns `true` if no segments are currently retained.
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// Returns the playlist ID associated with this queue.
    pub const fn playlist_id(&self) -> u32 {
        self.playlist_id
    }

    /// Returns the monotonically incremented count of segments ever added.
    pub const fn total_segments(&self) -> u32 {
        self.total_segments
    }

    /// Returns the file extension configured for this queue's segments.
    pub const fn file_extension(&self) -> &'static str {
        self.file_extension
    }

    /// Returns the MIME type configured for this queue's segments.
    pub const fn mime(&self) -> &'static str {
        self.mime
    }

    /// Returns the shared HLS configuration.
    pub fn hls_config(&self) -> &HlsConfig {
        &self.hls_config
    }
}

/// C-style wrapper for `hls_segment_queue_Init`.
pub fn hls_segment_queue_init(
    queue: &mut HlsSegmentQueue,
    config: HlsSegmentQueueConfig,
    hls_config: impl Into<Arc<HlsConfig>>,
) {
    queue.init(config, hls_config);
}

/// C-style wrapper for `hls_segment_queue_Clear`.
pub fn hls_segment_queue_clear(queue: &mut HlsSegmentQueue) {
    queue.clear();
}

/// C-style wrapper for `hls_segment_queue_NewSegment`.
pub fn hls_segment_queue_new_segment(
    queue: &mut HlsSegmentQueue,
    content: Vec<VlcFrame>,
    length: VlcTick,
) -> VlcResult<()> {
    queue.new_segment(content, length)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Debug, Default)]
    struct MockHttpdState {
        registered: Vec<String>,
        deleted: Vec<String>,
        fail_alloc: bool,
    }

    #[derive(Debug)]
    struct MockHttpdHost {
        state: Arc<Mutex<MockHttpdState>>,
    }

    struct MockHttpdUrl {
        url: String,
        caught: Option<(u32, Option<HttpdCallback>, Arc<HlsStorage>)>,
        state: Arc<Mutex<MockHttpdState>>,
    }

    impl std::fmt::Debug for MockHttpdUrl {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("MockHttpdUrl")
                .field("url", &self.url)
                .field(
                    "caught",
                    &self
                        .caught
                        .as_ref()
                        .map(|(msg, cb, storage)| (*msg, cb.is_some(), storage)),
                )
                .field("state", &self.state)
                .finish()
        }
    }

    impl HlsHttpdUrl for MockHttpdUrl {
        fn catch(
            &mut self,
            msg: u32,
            callback: Option<HttpdCallback>,
            storage: Arc<HlsStorage>,
        ) {
            self.caught = Some((msg, callback, storage));
        }

        fn url(&self) -> &str {
            &self.url
        }
    }

    impl Drop for MockHttpdUrl {
        fn drop(&mut self) {
            if let Ok(mut guard) = self.state.lock() {
                guard.deleted.push(self.url.clone());
            }
        }
    }

    impl HlsHttpdHost for MockHttpdHost {
        fn url_new(&self, url: &str) -> VlcResult<Box<dyn HlsHttpdUrl>> {
            let mut guard = self.state.lock().map_err(|_| VlcError::Generic("lock".into()))?;
            if guard.fail_alloc {
                return Err(VlcError::NoMem);
            }
            guard.registered.push(url.to_string());
            Ok(Box::new(MockHttpdUrl {
                url: url.to_string(),
                caught: None,
                state: Arc::clone(&self.state),
            }))
        }
    }

    #[test]
    fn playlist_type_extension_and_mime_mapping() {
        assert_eq!(hls_segment_queue_get_file_extension(HlsPlaylistType::Ts), "ts");
        assert_eq!(hls_segment_queue_get_file_extension(HlsPlaylistType::Mp4), "m4s");
        assert_eq!(hls_segment_queue_get_file_extension(HlsPlaylistType::WebVtt), "vtt");

        assert_eq!(hls_segment_queue_get_mime(HlsPlaylistType::Ts), "video/MP2T");
        assert_eq!(hls_segment_queue_get_mime(HlsPlaylistType::Mp4), "video/mp4");
        assert_eq!(hls_segment_queue_get_mime(HlsPlaylistType::WebVtt), "text/vtt");

        assert_eq!(HlsPlaylistType::from_str_name("ts"), Ok(HlsPlaylistType::Ts));
        assert_eq!(HlsPlaylistType::from_str_name("fmp4"), Ok(HlsPlaylistType::Mp4));
        assert_eq!(HlsPlaylistType::from_str_name("webvtt"), Ok(HlsPlaylistType::WebVtt));
        assert!(matches!(
            HlsPlaylistType::from_str_name("invalid"),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn new_segment_builds_urls_and_concatenates_blocks() {
        let hls_cfg = HlsConfig {
            base_url: "http://127.0.0.1:8080/live".to_string(),
            max_segments: 0,
            ..HlsConfig::default()
        };
        let queue_cfg = HlsSegmentQueueConfig {
            playlist_id: 7,
            playlist_type: HlsPlaylistType::Mp4,
            httpd_ref: None,
            httpd_callback: None,
        };
        let mut queue = HlsSegmentQueue::new(queue_cfg, hls_cfg);

        let frames = vec![
            VlcFrame::new(vec![0x00, 0x01]),
            VlcFrame::new(vec![0x02, 0x03, 0x04]),
        ];
        queue
            .new_segment(frames, vlc_tick_from_sec(4))
            .expect("segment creation must succeed");

        assert_eq!(queue.total_segments(), 1);
        assert_eq!(queue.len(), 1);
        assert!(!queue.is_at_max_capacity());

        let seg = queue.first().expect("first segment present");
        assert_eq!(seg.id, 0);
        assert_eq!(seg.length, vlc_tick_from_sec(4));
        assert_eq!(seg.url, "http://127.0.0.1:8080/live/playlist-7-0.m4s");
        assert_eq!(seg.storage.mime(), "video/mp4");
        assert_eq!(seg.storage.size(), 5);
        assert_eq!(
            seg.storage.get_content().expect("mem content"),
            vec![0x00, 0x01, 0x02, 0x03, 0x04]
        );
    }

    #[test]
    fn max_capacity_evicts_oldest_and_deletes_http_urls() {
        let state = Arc::new(Mutex::new(MockHttpdState::default()));
        let host: Arc<dyn HlsHttpdHost> = Arc::new(MockHttpdHost {
            state: Arc::clone(&state),
        });
        let cb: HttpdCallback = Arc::new(|msg, storage| {
            assert_eq!(msg, HTTPD_MSG_GET);
            storage.get_content()
        });

        let hls_cfg = HlsConfig {
            base_url: "/hls".to_string(),
            max_segments: 2,
            ..HlsConfig::default()
        };
        let queue_cfg = HlsSegmentQueueConfig {
            playlist_id: 1,
            playlist_type: HlsPlaylistType::Ts,
            httpd_ref: Some(host),
            httpd_callback: Some(cb),
        };
        let mut queue = HlsSegmentQueue::new(queue_cfg, hls_cfg);

        for i in 0u8..4 {
            hls_segment_queue_new_segment(
                &mut queue,
                vec![VlcFrame::new(vec![i])],
                vlc_tick_from_ms(2000),
            )
            .expect("enqueue segment");
        }

        assert!(queue.is_at_max_capacity());
        assert_eq!(queue.total_segments(), 4);
        assert_eq!(queue.len(), 2);

        let ids: Vec<u32> = queue.segments().map(|s| s.id).collect();
        assert_eq!(ids, vec![2, 3]);
        assert_eq!(queue.first().map(|s| s.id), Some(2));

        {
            let guard = state.lock().expect("lock state");
            assert_eq!(guard.registered.len(), 4);
            assert_eq!(
                guard.deleted,
                vec![
                    "/hls/playlist-1-0.ts".to_string(),
                    "/hls/playlist-1-1.ts".to_string(),
                ]
            );
        }

        hls_segment_queue_clear(&mut queue);
        assert!(queue.is_empty());
        assert_eq!(queue.total_segments(), 4);
        let guard = state.lock().expect("lock state");
        assert_eq!(guard.deleted.len(), 4);
    }

    #[test]
    fn failed_httpd_url_new_leaves_queue_unchanged() {
        let state = Arc::new(Mutex::new(MockHttpdState::default()));
        let host: Arc<dyn HlsHttpdHost> = Arc::new(MockHttpdHost {
            state: Arc::clone(&state),
        });
        let hls_cfg = HlsConfig {
            base_url: "/hls".to_string(),
            max_segments: 1,
            ..HlsConfig::default()
        };
        let mut queue = HlsSegmentQueue::new(
            HlsSegmentQueueConfig {
                playlist_id: 0,
                playlist_type: HlsPlaylistType::WebVtt,
                httpd_ref: Some(host),
                httpd_callback: None,
            },
            hls_cfg,
        );

        queue
            .new_segment(vec![VlcFrame::new(b"WEBVTT\n".to_vec())], vlc_tick_from_sec(2))
            .expect("initial segment succeeds");

        state.lock().expect("lock").fail_alloc = true;
        let err = queue.new_segment(vec![VlcFrame::new(b"cue".to_vec())], vlc_tick_from_sec(2));
        assert_eq!(err, Err(VlcError::NoMem));
        assert_eq!(queue.total_segments(), 1);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.first().map(|s| s.id), Some(0));
    }
}
