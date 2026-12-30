//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromecast/cast.cpp`.
//!
//! Copyright © 2014-2015 VideoLAN
//!
//! Authors: Adrien Maglo <magsoft@videolan.org>
//!          Jean-Baptiste Kempf <jb@videolan.org>
//!          Steve Lhomme <robux4@videolabs.io>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

// ============================================================================
// Constants & Configuration Keys
// ============================================================================

/// Transcoding bitmask: no transcoding active.
pub const TRANSCODING_NONE: u32 = 0x0;
/// Transcoding bitmask: video transcoding active.
pub const TRANSCODING_VIDEO: u32 = 0x1;
/// Transcoding bitmask: audio transcoding active.
pub const TRANSCODING_AUDIO: u32 = 0x2;

/// Timeout while waiting for a Chromecast HTTP client to attach on teardown.
pub const CHROMECAST_HANDOFF_ATTACH_TIMEOUT: VlcTick = vlc_tick_from_sec(5);

/// Default Chromecast control port (`CHROMECAST_CONTROL_PORT`).
pub const CHROMECAST_CONTROL_PORT: u16 = 8009;
/// Default local HTTP streaming port (`HTTP_PORT`).
pub const HTTP_PORT: u16 = 8010;

/// Configuration prefix for Chromecast stream output options.
pub const SOUT_CFG_PREFIX: &str = "sout-chromecast-";
/// Configuration prefix for shared renderer options.
pub const RENDERER_CFG_PREFIX: &str = "sout-renderer-";

/// Default Matroska live muxer specification.
pub const DEFAULT_MUXER: &str = "avformat{mux=matroska,options={live=1},reset-ts}";
/// Default WebM live muxer specification.
pub const DEFAULT_MUXER_WEBM: &str = "avformat{mux=webm,options={live=1},reset-ts}";

/// Sout option names accepted by the Chromecast module.
pub const SOUT_OPTIONS: &[&str] = &["ip", "port", "http-port", "video", "device-name"];

/// FIFO size threshold (2 MB) after which the demuxer is asked to pace.
pub const HTTPD_BUFFER_PACE: usize = 2 * 1024 * 1024;
/// Maximum FIFO size (32 MB) before dropping oldest queued packets.
pub const HTTPD_BUFFER_MAX: usize = 32 * 1024 * 1024;
/// Maximum retained replay copy buffer size (10 MB) for client reconnects.
pub const HTTPD_BUFFER_COPY_MAX: usize = 10 * 1024 * 1024;
/// Minimum buffered payload size (512 KiB) served per HTTP response chunk.
pub const HTTPD_MIN_BUFFER: usize = 524_288;

/// Frame flag indicating an intra/keyframe (`BLOCK_FLAG_TYPE_I` / `VLC_FRAME_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// Frame flag indicating a stream header block (`BLOCK_FLAG_HEADER` / `VLC_FRAME_FLAG_HEADER`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Conversion quality levels from `renderer_common.hpp`.
pub const CONVERSION_QUALITY_HIGH: i32 = 0;
pub const CONVERSION_QUALITY_MEDIUM: i32 = 1;
pub const CONVERSION_QUALITY_LOW: i32 = 2;
pub const CONVERSION_QUALITY_LOWCPU: i32 = 3;

/// Level bit indicating VPX alpha extradata (`es_format_HasVpxAlpha`).
pub const VPX_ALPHA_LEVEL_FLAG: i32 = 0x1000;

/// Codec FourCCs referenced by Chromecast format negotiation.
pub const CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const CODEC_HAAC: VlcFourcc = VlcFourcc::from_bytes(*b"haac");
pub const CODEC_LAAC: VlcFourcc = VlcFourcc::from_bytes(*b"laac");
pub const CODEC_SAAC: VlcFourcc = VlcFourcc::from_bytes(*b"saac");
pub const CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

// ============================================================================
// Stream Format & Event Types
// ============================================================================

/// Audio elementary stream parameters (`audio_format_t` subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub channels: u8,
    pub rate: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            channels: 2,
            rate: 48_000,
        }
    }
}

/// Video elementary stream parameters (`video_format_t` subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub chroma: VlcFourcc,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            frame_rate: 0,
            frame_rate_base: 1,
            chroma: VlcFourcc::default(),
        }
    }
}

/// Elementary stream format descriptor (`es_format_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub level: i32,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            id: -1,
            level: -1,
            audio: AudioFormat::default(),
            video: VideoFormat::default(),
        }
    }
}

impl EsFormat {
    /// Mirrors `es_format_HasVpxAlpha`.
    pub fn has_vpx_alpha(&self) -> bool {
        self.level != -1 && (self.level & VPX_ALPHA_LEVEL_FLAG) == VPX_ALPHA_LEVEL_FLAG
    }
}

/// Input events delivered by the Chromecast controller (`enum cc_input_event`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcInputEvent {
    Eof(bool),
    Retry,
}

/// Access-out control queries (`ACCESS_OUT_CONTROLS_PACE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessControlQuery {
    ControlsPace,
    Other(i32),
}

/// Opaque stream handle returned by `SoutStreamSys::add`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StreamId(pub u64);

/// Opaque downstream stream ID returned by `SoutBackend::stream_id_add`.
pub type SubStreamId = u64;

/// Opaque downstream sout chain handle returned by `SoutBackend::stream_chain_new`.
pub type SoutChainHandle = u64;

/// Configuration parsed during `Open`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromecastOpenConfig {
    pub ip: Option<String>,
    pub device_port: u16,
    pub http_port: u16,
    pub supports_video: bool,
    pub handoff_attach_timeout: VlcTick,
}

impl Default for ChromecastOpenConfig {
    fn default() -> Self {
        Self {
            ip: None,
            device_port: CHROMECAST_CONTROL_PORT,
            http_port: HTTP_PORT,
            supports_video: true,
            handoff_attach_timeout: CHROMECAST_HANDOFF_ATTACH_TIMEOUT,
        }
    }
}

// ============================================================================
// Traits for Chromecast Controller & Sout Host Abstraction
// ============================================================================

/// Abstract interface to the Chromecast control thread (`intf_sys_t` operations used by `cast.cpp`).
pub trait ChromecastIntf: Send + Sync {
    fn get_device_name(&self) -> String;
    fn get_http_stream_path(&self) -> String;
    fn set_pacing(&self, do_pace: bool);
    fn set_has_input(&self, mime_type: &str);
    fn set_retry_on_fail(&self, retry: bool);
    fn request_player_stop(&self);
    fn preserve_playback_on_teardown(&self);
}

/// Host callbacks required by `SoutStreamSys` (sout chain lifecycle, variables, dialogs, encoder lookup).
pub trait SoutBackend {
    fn stream_chain_new(&mut self, sout: &str) -> Option<SoutChainHandle>;
    fn stream_chain_delete(&mut self, chain: SoutChainHandle);
    fn stream_id_add(
        &mut self,
        chain: SoutChainHandle,
        fmt: &EsFormat,
        es_id: &str,
    ) -> Option<SubStreamId>;
    fn stream_id_del(&mut self, chain: SoutChainHandle, sub_id: SubStreamId);
    fn stream_id_send(
        &mut self,
        chain: SoutChainHandle,
        sub_id: SubStreamId,
        frame: VlcFrame,
    ) -> VlcResult<()>;
    fn stream_flush(&mut self, chain: SoutChainHandle, sub_id: SubStreamId);

    fn module_exists(&self, name: &str) -> bool;
    fn var_inherit_bool(&self, name: &str) -> bool;
    fn var_inherit_integer(&self, name: &str) -> i64;
    fn var_set_integer(&mut self, name: &str, value: i64);
    fn var_set_string(&mut self, name: &str, value: &str);
    fn config_put_int(&mut self, name: &str, value: i64);

    /// Mirrors `vlc_dialog_wait_question` for the transcode performance warning.
    /// Returns `<= 0` for Cancel, `1` for OK, `2` for OK + don't warn again.
    fn show_perf_warning_dialog(&mut self) -> i32;

    /// Mirrors `vlc_sout_renderer_GetVcodecOption`, returning `(selected_codec, transcode_options)`.
    fn get_vcodec_option(
        &mut self,
        codecs: &[VlcFourcc],
        vid: &VideoFormat,
        quality: i32,
    ) -> VlcResult<(VlcFourcc, String)>;
}

// ============================================================================
// HTTP Access-Out Subsystem (`sout_access_out_sys_t`)
// ============================================================================

/// HTTP response constructed by `SoutAccessOutSys::url_cb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpdMessage {
    pub proto: &'static str,
    pub version: u8,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub body_offset: usize,
}

impl HttpdMessage {
    fn new_http_200(body_offset: usize) -> Self {
        Self {
            proto: "HTTP",
            version: 0,
            status: 200,
            headers: Vec::new(),
            body: Vec::new(),
            body_offset,
        }
    }

    fn add_header(&mut self, name: &str, value: &str) {
        self.headers.push((name.to_string(), value.to_string()));
    }
}

#[derive(Debug)]
struct AccessOutInner {
    client_id: Option<u64>,
    fifo: VecDeque<VlcFrame>,
    fifo_bytes: usize,
    header: Option<VlcFrame>,
    copy_chain: VecDeque<VlcFrame>,
    copy_size: usize,
    eof: bool,
    mime: String,
    http_stream_path: String,
}

/// Pure-Rust port of `sout_access_out_sys_t` (`chromecast-http` access_out module).
pub struct SoutAccessOutSys {
    intf: Arc<dyn ChromecastIntf>,
    inner: Mutex<AccessOutInner>,
    cond: Condvar,
}

impl SoutAccessOutSys {
    /// Creates a new `SoutAccessOutSys` bound to the Chromecast interface.
    pub fn new(intf: Arc<dyn ChromecastIntf>) -> Self {
        let http_stream_path = intf.get_http_stream_path();
        Self {
            intf,
            inner: Mutex::new(AccessOutInner {
                client_id: None,
                fifo: VecDeque::new(),
                fifo_bytes: 0,
                header: None,
                copy_chain: VecDeque::new(),
                copy_size: 0,
                eof: true,
                mime: String::new(),
                http_stream_path,
            }),
            cond: Condvar::new(),
        }
    }

    /// Returns the HTTP path registered for this Chromecast stream.
    pub fn stream_path(&self) -> String {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.http_stream_path.clone()
    }

    fn init_copy_locked(inner: &mut AccessOutInner) {
        inner.copy_chain.clear();
        inner.copy_size = 0;
    }

    fn clear_unlocked(inner: &mut AccessOutInner) {
        inner.fifo.clear();
        inner.fifo_bytes = 0;
        inner.header = None;
        inner.eof = true;
        Self::init_copy_locked(inner);
    }

    fn put_copy_locked(inner: &mut AccessOutInner, frame: VlcFrame) {
        while inner.copy_size >= HTTPD_BUFFER_COPY_MAX {
            if let Some(evicted) = inner.copy_chain.pop_front() {
                inner.copy_size = inner.copy_size.saturating_sub(evicted.data.len());
            } else {
                inner.copy_size = 0;
                break;
            }
        }
        inner.copy_size += frame.data.len();
        inner.copy_chain.push_back(frame);
    }

    fn fifo_put_back_locked(inner: &mut AccessOutInner, mut blocks: VecDeque<VlcFrame>) {
        let added_bytes: usize = blocks.iter().map(|b| b.data.len()).sum();
        while let Some(b) = blocks.pop_back() {
            inner.fifo.push_front(b);
        }
        inner.fifo_bytes += added_bytes;
    }

    fn restore_copy_locked(inner: &mut AccessOutInner) {
        if !inner.copy_chain.is_empty() {
            let copy = std::mem::take(&mut inner.copy_chain);
            inner.copy_size = 0;
            Self::fifo_put_back_locked(inner, copy);
        }
    }

    /// Clears all buffered data, header, and replay copy buffer, and signals waiters.
    pub fn clear(&self) {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            Self::clear_unlocked(&mut inner);
        }
        self.cond.notify_all();
    }

    /// Stops serving any active HTTP client, clears buffers, and disables pacing.
    pub fn stop(&self) {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            Self::clear_unlocked(&mut inner);
            self.intf.set_pacing(false);
            inner.client_id = None;
        }
        self.cond.notify_all();
    }

    /// Prepares the HTTP access-out for a new stream with the given MIME type.
    pub fn prepare(&self, mime: &str) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        Self::clear_unlocked(&mut inner);
        self.intf.set_pacing(false);
        inner.mime = mime.to_string();
        inner.eof = false;
    }

    /// Handles an incoming HTTP GET request chunk (`sout_access_out_sys_t::url_cb`).
    ///
    /// When `wait_timeout` is `Some`, waiting for `HTTPD_MIN_BUFFER` or `eof`
    /// is bounded by that duration (preventing indefinite hangs in tests).
    pub fn url_cb(
        &self,
        client_id: u64,
        body_offset: usize,
        wait_timeout: Option<Duration>,
    ) -> HttpdMessage {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());

        if body_offset == 0 {
            // Re-serve buffered copy data if a previous client closed mid-load.
            Self::restore_copy_locked(&mut inner);
            inner.client_id = Some(client_id);
            self.cond.notify_all();
        }

        let mut min_buffer = HTTPD_MIN_BUFFER;
        let deadline = wait_timeout.map(|d| Instant::now() + d);

        while inner.client_id.is_some() && inner.fifo_bytes < min_buffer && !inner.eof {
            if let Some(dl) = deadline {
                let now = Instant::now();
                if now >= dl {
                    break;
                }
                let (guard, wait_res) = self
                    .cond
                    .wait_timeout(inner, dl - now)
                    .unwrap_or_else(|e| e.into_inner());
                inner = guard;
                if wait_res.timed_out() {
                    break;
                }
            } else {
                inner = self.cond.wait(inner).unwrap_or_else(|e| e.into_inner());
            }
        }

        let mut payload_frame: Option<VlcFrame> = None;
        if inner.client_id.is_some() && inner.fifo_bytes > 0 {
            if inner.fifo_bytes < min_buffer {
                min_buffer = inner.fifo_bytes;
            }

            let mut total_size = 0usize;
            let mut dequeued = VecDeque::new();
            while total_size < min_buffer {
                if let Some(frame) = inner.fifo.pop_front() {
                    let len = frame.data.len();
                    inner.fifo_bytes = inner.fifo_bytes.saturating_sub(len);
                    total_size += len;
                    dequeued.push_back(frame);
                } else {
                    break;
                }
            }

            if dequeued.len() == 1 {
                payload_frame = dequeued.pop_front();
            } else if !dequeued.is_empty() {
                let mut merged = Vec::with_capacity(total_size);
                for frame in dequeued {
                    merged.extend_from_slice(&frame.data);
                }
                payload_frame = Some(VlcFrame::new(merged));
            }

            if inner.fifo_bytes < HTTPD_BUFFER_PACE {
                self.intf.set_pacing(false);
            }
        }

        let mut answer = HttpdMessage::new_http_200(body_offset);
        if let Some(frame) = payload_frame {
            if body_offset == 0 {
                let mime = inner.mime.clone();
                answer.add_header("Content-type", &mime);
                answer.add_header("Cache-Control", "no-cache");
                answer.add_header("Connection", "close");
            }

            let send_header = body_offset == 0 && inner.header.is_some();
            let header_len = if send_header {
                inner.header.as_ref().map_or(0, |h| h.data.len())
            } else {
                0
            };

            answer.body.reserve(header_len + frame.data.len());
            if send_header {
                if let Some(ref hdr) = inner.header {
                    answer.body.extend_from_slice(&hdr.data);
                }
            }
            answer.body.extend_from_slice(&frame.data);
            answer.body_offset = answer.body_offset.saturating_add(answer.body.len());

            Self::put_copy_locked(&mut inner, frame);
        }

        if answer.body.is_empty() {
            answer.add_header("Connection", "close");
        }

        answer
    }

    /// Waits up to `timeout` until a client is connected (and optionally the FIFO is drained).
    pub fn wait_for_client(&self, timeout: VlcTick, drained: bool) -> bool {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let is_ready = |st: &AccessOutInner| {
            st.client_id.is_some() && (!drained || st.fifo_bytes == 0)
        };
        if is_ready(&inner) {
            return true;
        }
        if timeout <= 0 {
            return false;
        }

        let deadline = Instant::now() + Duration::from_micros(timeout as u64);
        loop {
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let wait_dur = (deadline - now).min(Duration::from_millis(100));
            let (guard, _) = self
                .cond
                .wait_timeout(inner, wait_dur)
                .unwrap_or_else(|e| e.into_inner());
            inner = guard;
            if is_ready(&inner) {
                return true;
            }
        }
    }

    /// Writes a muxed frame (or stream header) into the HTTP FIFO (`AccessWrite`).
    pub fn write(&self, frame: VlcFrame) -> usize {
        let len = frame.data.len();
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());

            if (frame.flags & BLOCK_FLAG_HEADER) != 0 {
                inner.header = Some(frame);
            } else {
                if inner.fifo_bytes >= HTTPD_BUFFER_PACE {
                    self.intf.set_pacing(true);
                    while inner.fifo_bytes >= HTTPD_BUFFER_MAX {
                        if let Some(dropped) = inner.fifo.pop_front() {
                            inner.fifo_bytes = inner.fifo_bytes.saturating_sub(dropped.data.len());
                        } else {
                            inner.fifo_bytes = 0;
                            break;
                        }
                    }
                }
                inner.fifo_bytes += len;
                inner.fifo.push_back(frame);
            }

            inner.eof = false;
        }
        self.cond.notify_all();
        len
    }

    /// Marks end-of-stream on the HTTP access-out (`AccessClose`).
    pub fn close(&self) {
        {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.eof = true;
            self.intf.set_pacing(false);
        }
        self.cond.notify_all();
    }

    /// Handles `sout_access_out_t` control queries (`AccessControl`).
    pub fn control(&self, query: AccessControlQuery) -> VlcResult<bool> {
        match query {
            AccessControlQuery::ControlsPace => Ok(true),
            AccessControlQuery::Other(_) => Err(VlcError::Generic(
                "unsupported access_out control query".to_string(),
            )),
        }
    }
}

// ============================================================================
// Chromecast Proxy Sout Filter (`chromecast-proxy`)
// ============================================================================

/// Shared proxy state synchronized independently of `SoutStreamInner` so that
/// synchronous `send -> downstream chain -> ProxySend` calls never self-deadlock.
#[derive(Debug, Default)]
pub struct ProxySharedState {
    pub video_proxy_id: Option<SubStreamId>,
    pub first_video_keyframe_pts: Option<VlcTick>,
    pub cc_has_input: bool,
    pub has_video: bool,
    pub out_streams_len: usize,
    pub out_streams_added: usize,
    pub spu_streams_count: usize,
    pub mime: String,
}

/// Pure-Rust port of the `chromecast-proxy` sout filter callbacks (`ProxyOpen`, `ProxyAdd`,
/// `ProxyDel`, `ProxySend`, `ProxyFlush`).
pub struct ChromecastProxy {
    intf: Arc<dyn ChromecastIntf>,
    shared: Arc<Mutex<ProxySharedState>>,
    next_chain: SoutChainHandle,
}

impl ChromecastProxy {
    /// Opens a proxy filter bound to `shared` and forwarding to `next_chain` (`ProxyOpen`).
    pub fn open(
        intf: Arc<dyn ChromecastIntf>,
        shared: Arc<Mutex<ProxySharedState>>,
        next_chain: SoutChainHandle,
    ) -> Self {
        {
            let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
            guard.out_streams_added = 0;
        }
        Self {
            intf,
            shared,
            next_chain,
        }
    }

    /// Registers a downstream elementary stream (`ProxyAdd`).
    pub fn add(
        &self,
        backend: &mut dyn SoutBackend,
        fmt: &EsFormat,
        es_id: &str,
    ) -> Option<SubStreamId> {
        let id = backend.stream_id_add(self.next_chain, fmt, es_id)?;
        let mut guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        if fmt.cat == EsCategory::Video {
            guard.video_proxy_id = Some(id);
        }
        guard.out_streams_added += 1;
        Some(id)
    }

    /// Removes a downstream elementary stream (`ProxyDel`).
    pub fn del(&self, backend: &mut dyn SoutBackend, id: SubStreamId) {
        {
            let mut guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            guard.out_streams_added = guard.out_streams_added.saturating_sub(1);
            if guard.video_proxy_id == Some(id) {
                guard.video_proxy_id = None;
            }
        }
        backend.stream_id_del(self.next_chain, id);
    }

    /// Gates and forwards packets to the final HTTP muxer, ensuring video starts on a keyframe
    /// and launching Chromecast input once all non-SPU streams are attached (`ProxySend`).
    pub fn send(
        &self,
        backend: &mut dyn SoutBackend,
        id: SubStreamId,
        mut frame: VlcFrame,
    ) -> VlcResult<()> {
        let (should_forward, mime_to_start) = {
            let mut guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            let expected_streams = guard.out_streams_len.saturating_sub(guard.spu_streams_count);
            if !(guard.cc_has_input || guard.out_streams_added >= expected_streams) {
                return Ok(());
            }

            if guard.has_video {
                if guard.video_proxy_id == Some(id) {
                    if guard.first_video_keyframe_pts.is_none()
                        && (frame.flags & BLOCK_FLAG_TYPE_I) != 0
                    {
                        guard.first_video_keyframe_pts = Some(frame.pts);
                    }
                } else {
                    // No keyframe flag for non-video tracks.
                    frame.flags &= !BLOCK_FLAG_TYPE_I;
                }

                match guard.first_video_keyframe_pts {
                    None => return Ok(()),
                    Some(kf_pts) if frame.pts < kf_pts => return Ok(()),
                    Some(_) => {}
                }
            }

            let mime = if !guard.cc_has_input {
                Some(guard.mime.clone())
            } else {
                None
            };
            (true, mime)
        };

        if !should_forward {
            return Ok(());
        }

        backend.stream_id_send(self.next_chain, id, frame)?;

        if let Some(mime) = mime_to_start {
            let mut guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            if !guard.cc_has_input {
                self.intf.set_has_input(&mime);
                guard.cc_has_input = true;
            }
        }

        Ok(())
    }

    /// Flushes a downstream stream (`ProxyFlush`).
    pub fn flush(&self, backend: &mut dyn SoutBackend, id: SubStreamId) {
        backend.stream_flush(self.next_chain, id);
    }
}

// ============================================================================
// Chromecast Sout Stream (`sout_stream_sys_t` & `sout_stream_id_sys_t`)
// ============================================================================

/// Per-track state (`sout_stream_id_sys_t`).
#[derive(Debug, Clone)]
pub struct SoutStreamIdSys {
    pub id: StreamId,
    pub fmt: EsFormat,
    pub es_id: String,
    pub sub_id: Option<SubStreamId>,
    pub flushed: bool,
}

#[derive(Debug)]
struct SoutStreamInner {
    p_out: Option<SoutChainHandle>,
    mime: String,
    supports_video: bool,
    local_port: u16,
    handoff_attach_timeout: VlcTick,
    es_changed: bool,
    cc_flushing: bool,
    cc_eof: bool,
    has_video: bool,
    out_force_reload: bool,
    perf_warning_shown: bool,
    transcoding_state: u32,
    next_stream_id: u64,
    streams: Vec<SoutStreamIdSys>,
    out_streams: Vec<StreamId>,
    spu_streams_count: usize,
}

/// Pure-Rust port of `sout_stream_sys_t` and the Chromecast `sout output` module.
pub struct SoutStreamSys {
    intf: Arc<dyn ChromecastIntf>,
    access_out_live: Arc<SoutAccessOutSys>,
    proxy_shared: Arc<Mutex<ProxySharedState>>,
    inner: Mutex<SoutStreamInner>,
}

impl SoutStreamSys {
    /// Initializes the Chromecast sout stream (`Open`).
    pub fn open(
        config: &ChromecastOpenConfig,
        intf: Arc<dyn ChromecastIntf>,
        backend: &mut dyn SoutBackend,
    ) -> VlcResult<Self> {
        let ip = config
            .ip
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::InvalidArg("missing Chromecast IP address".to_string()))?;
        let _ = ip;

        backend.var_set_integer("http-port", i64::from(config.http_port));
        backend.var_set_string("http-host", "");
        // Prevent sout-mux-caching since chromecast-proxy already paces/buffers.
        backend.var_set_integer("sout-mux-caching", 0);

        let access_out_live = Arc::new(SoutAccessOutSys::new(Arc::clone(&intf)));
        let proxy_shared = Arc::new(Mutex::new(ProxySharedState::default()));

        Ok(Self {
            intf,
            access_out_live,
            proxy_shared,
            inner: Mutex::new(SoutStreamInner {
                p_out: None,
                mime: String::new(),
                supports_video: config.supports_video,
                local_port: config.http_port,
                handoff_attach_timeout: config.handoff_attach_timeout,
                es_changed: true,
                cc_flushing: false,
                cc_eof: false,
                has_video: false,
                out_force_reload: false,
                perf_warning_shown: false,
                transcoding_state: TRANSCODING_NONE,
                next_stream_id: 1,
                streams: Vec::new(),
                out_streams: Vec::new(),
                spu_streams_count: 0,
            }),
        })
    }

    /// Returns a handle to the HTTP access-out FIFO server.
    pub fn access_out(&self) -> Arc<SoutAccessOutSys> {
        Arc::clone(&self.access_out_live)
    }

    /// Returns a handle to the shared proxy filter state.
    pub fn proxy_shared(&self) -> Arc<Mutex<ProxySharedState>> {
        Arc::clone(&self.proxy_shared)
    }

    /// Returns the configured local HTTP port.
    pub fn local_port(&self) -> u16 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .local_port
    }

    /// Returns the current transcoding bitmask (`TRANSCODING_*`).
    pub fn transcoding_state(&self) -> u32 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .transcoding_state
    }

    /// Returns the current negotiated MIME type.
    pub fn mime(&self) -> String {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .mime
            .clone()
    }

    /// Returns `true` if `es` can be directly decoded by the target Chromecast without video transcoding.
    pub fn can_decode_video(&self, es: &EsFormat) -> bool {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.can_decode_video_locked(&inner, es)
    }

    fn can_decode_video_locked(&self, inner: &SoutStreamInner, es: &EsFormat) -> bool {
        if (inner.transcoding_state & TRANSCODING_VIDEO) != 0 {
            return false;
        }

        let name = self.intf.get_device_name();
        let original_chromecast = name.ends_with("(Chromecast)");

        if es.codec == CODEC_HEVC {
            if original_chromecast {
                // Original Chromecasts do not support HEVC.
                return false;
            }
            return true;
        }
        if es.codec == CODEC_H264 {
            return true;
        }
        if es.codec == CODEC_VP8 || es.codec == CODEC_VP9 {
            return !es.has_vpx_alpha();
        }
        false
    }

    /// Returns `true` if the audio codec/format can be remuxed directly without transcoding.
    pub fn can_decode_audio(
        &self,
        backend: &dyn SoutBackend,
        codec: VlcFourcc,
        fmt: &AudioFormat,
    ) -> bool {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.can_decode_audio_locked(&inner, backend, codec, fmt)
    }

    fn can_decode_audio_locked(
        &self,
        inner: &SoutStreamInner,
        backend: &dyn SoutBackend,
        codec: VlcFourcc,
        fmt: &AudioFormat,
    ) -> bool {
        if (inner.transcoding_state & TRANSCODING_AUDIO) != 0 {
            return false;
        }

        if codec == CODEC_A52 || codec == CODEC_EAC3 {
            return backend.var_inherit_bool(&format!("{SOUT_CFG_PREFIX}audio-passthrough"));
        }
        if codec == CODEC_HAAC
            || codec == CODEC_LAAC
            || codec == CODEC_SAAC
            || codec == CODEC_MP4A
        {
            return fmt.channels <= 2;
        }
        codec == CODEC_VORBIS
            || codec == CODEC_OPUS
            || codec == CODEC_MP3
            || codec == CODEC_MP2
            || codec == CODEC_MPGA
    }

    fn get_acodec_option_locked(
        inner: &SoutStreamInner,
        backend: &dyn SoutBackend,
        aud: &AudioFormat,
        quality: i32,
    ) -> (VlcFourcc, String) {
        let b_audio_mp3 = if (inner.transcoding_state & TRANSCODING_AUDIO) != 0 {
            // Force MP3 if we were already transcoding (e.g. Vorbis rejected).
            true
        } else {
            !matches!(quality, CONVERSION_QUALITY_HIGH | CONVERSION_QUALITY_MEDIUM)
        };

        let codec_audio =
            if !b_audio_mp3 && aud.channels > 2 && backend.module_exists("vorbis") {
                CODEC_VORBIS
            } else {
                CODEC_MP3
            };

        let bytes = codec_audio.to_bytes();
        let fourcc = String::from_utf8_lossy(&bytes);
        let mut out = String::new();
        let _ = write!(out, "acodec={fourcc},");

        // Higher Vorbis qualities can cause glitches on Chromecast 1 & 2.
        if codec_audio == CODEC_VORBIS {
            out.push_str("aenc=vorbis{quality=4},");
        } else if codec_audio == CODEC_MP3 {
            out.push_str("ab=320,");
        }

        (codec_audio, out)
    }

    fn set_next_transcoding_state_locked(inner: &mut SoutStreamInner) {
        if (inner.transcoding_state & TRANSCODING_VIDEO) == 0 {
            inner.transcoding_state |= TRANSCODING_VIDEO;
        } else if (inner.transcoding_state & TRANSCODING_AUDIO) == 0 {
            inner.transcoding_state = TRANSCODING_AUDIO;
        }
    }

    fn transcoding_can_fallback_locked(inner: &SoutStreamInner) -> bool {
        inner.transcoding_state != (TRANSCODING_VIDEO | TRANSCODING_AUDIO)
    }

    fn stop_sout_chain_locked(&self, inner: &mut SoutStreamInner, backend: &mut dyn SoutBackend) {
        if let Some(chain) = inner.p_out.take() {
            for id in inner.out_streams.drain(..) {
                if let Some(entry) = inner.streams.iter_mut().find(|s| s.id == id) {
                    if let Some(sub_id) = entry.sub_id.take() {
                        backend.stream_id_del(chain, sub_id);
                    }
                }
            }
            backend.stream_chain_delete(chain);
        }
    }

    fn start_sout_chain_locked(
        &self,
        inner: &mut SoutStreamInner,
        backend: &mut dyn SoutBackend,
        new_streams: Vec<StreamId>,
        sout: &str,
        new_transcoding_state: u32,
    ) -> bool {
        self.stop_sout_chain_locked(inner, backend);

        inner.has_video = false;
        inner.out_streams = new_streams;
        inner.spu_streams_count = 0;
        inner.transcoding_state = new_transcoding_state;

        {
            let mut proxy = self.proxy_shared.lock().unwrap_or_else(|e| e.into_inner());
            proxy.cc_has_input = false;
            proxy.first_video_keyframe_pts = None;
            proxy.video_proxy_id = None;
            proxy.has_video = false;
            proxy.out_streams_len = inner.out_streams.len();
            proxy.spu_streams_count = 0;
            proxy.mime = inner.mime.clone();
        }

        self.access_out_live.prepare(&inner.mime);

        let Some(chain) = backend.stream_chain_new(sout) else {
            inner.out_streams.clear();
            self.access_out_live.clear();
            return false;
        };
        inner.p_out = Some(chain);

        let mut kept_streams = Vec::with_capacity(inner.out_streams.len());
        for stream_id in inner.out_streams.drain(..) {
            if let Some(entry) = inner.streams.iter_mut().find(|s| s.id == stream_id) {
                let sub_id = backend.stream_id_add(chain, &entry.fmt, &entry.es_id);
                if let Some(sub) = sub_id {
                    entry.sub_id = Some(sub);
                    if entry.fmt.cat == EsCategory::Video {
                        inner.has_video = true;
                    } else if entry.fmt.cat == EsCategory::Spu {
                        inner.spu_streams_count += 1;
                    }
                    kept_streams.push(stream_id);
                } else {
                    entry.sub_id = None;
                }
            }
        }
        inner.out_streams = kept_streams;

        {
            let mut proxy = self.proxy_shared.lock().unwrap_or_else(|e| e.into_inner());
            proxy.has_video = inner.has_video;
            proxy.out_streams_len = inner.out_streams.len();
            proxy.spu_streams_count = inner.spu_streams_count;
        }

        if inner.out_streams.is_empty() {
            self.stop_sout_chain_locked(inner, backend);
            self.access_out_live.clear();
            return false;
        }

        // Ask to retry if we are not already transcoding both audio and video.
        self.intf
            .set_retry_on_fail(Self::transcoding_can_fallback_locked(inner));
        true
    }

    fn update_output_locked(
        &self,
        inner: &mut SoutStreamInner,
        backend: &mut dyn SoutBackend,
    ) -> bool {
        if !inner.es_changed {
            return true;
        }
        inner.es_changed = false;

        let mut can_remux = true;
        let mut codec_video: Option<VlcFourcc> = None;
        let mut codec_audio: Option<VlcFourcc> = None;
        let mut original_audio: Option<EsFormat> = None;
        let mut original_video: Option<EsFormat> = None;
        let original_spu: Option<EsFormat> = None;
        let mut out_streams_changed = false;
        let mut new_streams = Vec::new();

        for entry in &inner.streams {
            let es = &entry.fmt;
            if es.cat == EsCategory::Audio && original_audio.is_none() {
                if !self.can_decode_audio_locked(inner, backend, es.codec, &es.audio) {
                    can_remux = false;
                } else if codec_audio.is_none() {
                    codec_audio = Some(es.codec);
                }
                original_audio = Some(es.clone());
                new_streams.push(entry.id);
            } else if inner.supports_video && es.cat == EsCategory::Video && original_video.is_none()
            {
                if !self.can_decode_video_locked(inner, es) {
                    can_remux = false;
                } else if codec_video.is_none() && original_spu.is_none() {
                    codec_video = Some(es.codec);
                }
                original_video = Some(es.clone());
                new_streams.push(entry.id);
            } else {
                continue;
            }

            let found = inner.out_force_reload || inner.out_streams.contains(&entry.id);
            if !found {
                out_streams_changed = true;
            }
        }

        if new_streams.is_empty() {
            self.intf.request_player_stop();
            return true;
        }

        if !inner.out_force_reload
            && new_streams.len() == inner.out_streams.len()
            && !out_streams_changed
        {
            return true;
        }

        inner.out_force_reload = false;

        let mut ssout = String::new();
        let mut new_transcoding_state = TRANSCODING_NONE;

        if !can_remux {
            if !inner.perf_warning_shown
                && codec_video.is_none()
                && original_video.is_some()
                && backend.var_inherit_integer(&format!("{RENDERER_CFG_PREFIX}show-perf-warning"))
                    != 0
            {
                let res = backend.show_perf_warning_dialog();
                inner.perf_warning_shown = true;
                if res <= 0 {
                    return false;
                }
                if res == 2 {
                    backend.config_put_int(&format!("{RENDERER_CFG_PREFIX}show-perf-warning"), 0);
                }
            }

            let quality =
                backend.var_inherit_integer(&format!("{SOUT_CFG_PREFIX}conversion-quality")) as i32;

            ssout.push_str("transcode{");
            if codec_audio.is_none() {
                if let Some(ref aud_es) = original_audio {
                    let (selected_audio, opt) =
                        Self::get_acodec_option_locked(inner, backend, &aud_es.audio, quality);
                    codec_audio = Some(selected_audio);
                    ssout.push_str(&opt);
                    new_transcoding_state |= TRANSCODING_AUDIO;
                }
            }
            if codec_video.is_none() {
                if let Some(ref vid_es) = original_video {
                    let Ok((selected_video, opt)) = backend.get_vcodec_option(
                        &[CODEC_H264, CODEC_VP8],
                        &vid_es.video,
                        quality,
                    ) else {
                        return false;
                    };
                    codec_video = Some(selected_video);
                    ssout.push_str(&opt);
                    new_transcoding_state |= TRANSCODING_VIDEO;
                }
            }
            if original_spu.is_some() {
                ssout.push_str("soverlay,");
            }
            ssout.push_str("}:");
        }

        let is_webm = (codec_audio == Some(CODEC_VORBIS) || codec_audio == Some(CODEC_OPUS))
            && (codec_video == Some(CODEC_VP8) || codec_video == Some(CODEC_VP9));

        inner.mime = if original_video.is_none() {
            if is_webm {
                "audio/webm".to_string()
            } else {
                "audio/x-matroska".to_string()
            }
        } else if is_webm {
            "video/webm".to_string()
        } else {
            "video/x-matroska".to_string()
        };

        let muxer = if is_webm {
            DEFAULT_MUXER_WEBM
        } else {
            DEFAULT_MUXER
        };
        let _ = write!(
            ssout,
            "chromecast-proxy:std{{mux={muxer},access=chromecast-http}}"
        );

        if !self.start_sout_chain_locked(
            inner,
            backend,
            new_streams,
            &ssout,
            new_transcoding_state,
        ) {
            self.intf.request_player_stop();
        }
        true
    }

    fn get_sub_id_locked(
        &self,
        inner: &mut SoutStreamInner,
        backend: &mut dyn SoutBackend,
        id: StreamId,
        update: bool,
    ) -> Option<(SoutChainHandle, SubStreamId)> {
        if update && !self.update_output_locked(inner, backend) {
            return None;
        }
        let chain = inner.p_out?;
        if !inner.out_streams.contains(&id) {
            return None;
        }
        let sub_id = inner.streams.iter().find(|s| s.id == id)?.sub_id?;
        Some((chain, sub_id))
    }

    fn is_flushing_locked(inner: &mut SoutStreamInner) -> bool {
        if !inner.cc_flushing {
            return false;
        }
        for id in &inner.out_streams {
            if let Some(entry) = inner.streams.iter().find(|s| s.id == *id) {
                if !entry.flushed {
                    return true;
                }
            }
        }
        inner.cc_flushing = false;
        for id in &inner.out_streams {
            if let Some(entry) = inner.streams.iter_mut().find(|s| s.id == *id) {
                entry.flushed = false;
            }
        }
        false
    }

    /// Adds a new elementary stream track (`Add`).
    pub fn add(&self, fmt: &EsFormat, es_id: &str) -> Option<StreamId> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !inner.supports_video && fmt.cat != EsCategory::Audio {
            return None;
        }

        let id = StreamId(inner.next_stream_id);
        inner.next_stream_id += 1;
        inner.streams.push(SoutStreamIdSys {
            id,
            fmt: fmt.clone(),
            es_id: es_id.to_string(),
            sub_id: None,
            flushed: false,
        });
        inner.es_changed = true;
        Some(id)
    }

    fn del_internal_locked(
        &self,
        inner: &mut SoutStreamInner,
        backend: &mut dyn SoutBackend,
        id: StreamId,
        reset_config: bool,
    ) {
        if let Some(pos) = inner.streams.iter().position(|s| s.id == id) {
            let removed = inner.streams.remove(pos);
            if let Some(sub_id) = removed.sub_id {
                if let Some(chain) = inner.p_out {
                    backend.stream_id_del(chain, sub_id);
                }
                if let Some(out_pos) = inner.out_streams.iter().position(|&oid| oid == id) {
                    inner.out_streams.remove(out_pos);
                    inner.es_changed = reset_config;
                    inner.out_force_reload = reset_config;
                    if removed.fmt.cat == EsCategory::Video {
                        inner.has_video = false;
                    } else if removed.fmt.cat == EsCategory::Spu {
                        inner.spu_streams_count = inner.spu_streams_count.saturating_sub(1);
                    }
                }
            }
        }

        if inner.out_streams.is_empty() {
            let timeout = inner.handoff_attach_timeout;
            if self.access_out_live.wait_for_client(timeout, false) {
                self.access_out_live.wait_for_client(timeout, true);
                self.intf.preserve_playback_on_teardown();
            }
            self.stop_sout_chain_locked(inner, backend);
            self.intf.request_player_stop();
            self.access_out_live.clear();
            inner.transcoding_state = TRANSCODING_NONE;
        }
    }

    /// Removes an elementary stream track (`Del`).
    pub fn del(&self, backend: &mut dyn SoutBackend, id: StreamId) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        self.del_internal_locked(&mut inner, backend, id, true);
    }

    /// Sends an elementary stream packet into the Chromecast sout pipeline (`Send`).
    pub fn send(
        &self,
        backend: &mut dyn SoutBackend,
        id: StreamId,
        frame: VlcFrame,
    ) -> VlcResult<()> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());

        if Self::is_flushing_locked(&mut inner) || inner.cc_eof {
            return Ok(());
        }

        let Some((chain, next_id)) = self.get_sub_id_locked(&mut inner, backend, id, true) else {
            return Err(VlcError::Generic("missing downstream stream id".to_string()));
        };

        let res = backend.stream_id_send(chain, next_id, frame);
        if res.is_err() {
            self.del_internal_locked(&mut inner, backend, id, false);
        }
        res
    }

    /// Flushes a track and tears down the active HTTP chain (`Flush`).
    pub fn flush(&self, backend: &mut dyn SoutBackend, id: StreamId) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());

        if self.get_sub_id_locked(&mut inner, backend, id, false).is_none() {
            return;
        }
        if let Some(entry) = inner.streams.iter_mut().find(|s| s.id == id) {
            entry.flushed = true;
        }

        if !inner.cc_flushing {
            inner.cc_flushing = true;
            self.stop_sout_chain_locked(&mut inner, backend);
            self.access_out_live.stop();

            let had_input = {
                let mut proxy = self.proxy_shared.lock().unwrap_or_else(|e| e.into_inner());
                let prev = proxy.cc_has_input;
                proxy.cc_has_input = false;
                prev
            };
            if had_input {
                self.intf.request_player_stop();
            }

            inner.out_force_reload = true;
            inner.es_changed = true;
        }
    }

    /// Processes asynchronous events from the Chromecast input/control thread (`on_input_event_cb`).
    pub fn on_input_event(&self, backend: &mut dyn SoutBackend, event: CcInputEvent) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match event {
            CcInputEvent::Eof(eof) => {
                inner.cc_eof = eof;
                if inner.cc_eof {
                    self.stop_sout_chain_locked(&mut inner, backend);
                } else {
                    inner.out_force_reload = true;
                    inner.es_changed = true;
                }
            }
            CcInputEvent::Retry => {
                self.stop_sout_chain_locked(&mut inner, backend);
                if Self::transcoding_can_fallback_locked(&inner) {
                    Self::set_next_transcoding_state_locked(&mut inner);
                    inner.out_force_reload = true;
                    inner.es_changed = true;
                }
            }
        }
    }

    /// Closes the Chromecast sout stream (`Close`).
    pub fn close(self, backend: &mut dyn SoutBackend) -> VlcResult<()> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !inner.out_streams.is_empty() || !inner.streams.is_empty() {
            return Err(VlcError::Generic(
                "cannot close Chromecast sout while streams remain active".to_string(),
            ));
        }
        let _ = backend;
        Ok(())
    }
}

/// Convenience helper parsing a key-value map using `SOUT_CFG_PREFIX` option defaults.
pub fn parse_open_config(vars: &HashMap<String, VlcValue>) -> ChromecastOpenConfig {
    let mut cfg = ChromecastOpenConfig::default();
    if let Some(VlcValue::String(ip)) = vars.get(&format!("{SOUT_CFG_PREFIX}ip")) {
        cfg.ip = Some(ip.clone());
    }
    if let Some(VlcValue::Int(port)) = vars.get(&format!("{SOUT_CFG_PREFIX}port")) {
        if (0..=i64::from(u16::MAX)).contains(port) {
            cfg.device_port = *port as u16;
        }
    }
    if let Some(VlcValue::Int(http_port)) = vars.get(&format!("{SOUT_CFG_PREFIX}http-port")) {
        if (0..=i64::from(u16::MAX)).contains(http_port) {
            cfg.http_port = *http_port as u16;
        }
    }
    if let Some(VlcValue::Bool(video)) = vars.get(&format!("{SOUT_CFG_PREFIX}video")) {
        cfg.supports_video = *video;
    }
    cfg
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    struct MockIntf {
        device_name: String,
        http_path: String,
        pacing: AtomicBool,
        has_input_count: AtomicUsize,
        last_mime: Mutex<String>,
        retry_on_fail: AtomicBool,
        stop_count: AtomicUsize,
        preserved: AtomicBool,
    }

    impl MockIntf {
        fn new(device_name: &str) -> Self {
            Self {
                device_name: device_name.to_string(),
                http_path: "/stream".to_string(),
                pacing: AtomicBool::new(false),
                has_input_count: AtomicUsize::new(0),
                last_mime: Mutex::new(String::new()),
                retry_on_fail: AtomicBool::new(false),
                stop_count: AtomicUsize::new(0),
                preserved: AtomicBool::new(false),
            }
        }
    }

    impl ChromecastIntf for MockIntf {
        fn get_device_name(&self) -> String {
            self.device_name.clone()
        }
        fn get_http_stream_path(&self) -> String {
            self.http_path.clone()
        }
        fn set_pacing(&self, do_pace: bool) {
            self.pacing.store(do_pace, Ordering::SeqCst);
        }
        fn set_has_input(&self, mime_type: &str) {
            self.has_input_count.fetch_add(1, Ordering::SeqCst);
            *self.last_mime.lock().unwrap() = mime_type.to_string();
        }
        fn set_retry_on_fail(&self, retry: bool) {
            self.retry_on_fail.store(retry, Ordering::SeqCst);
        }
        fn request_player_stop(&self) {
            self.stop_count.fetch_add(1, Ordering::SeqCst);
        }
        fn preserve_playback_on_teardown(&self) {
            self.preserved.store(true, Ordering::SeqCst);
        }
    }

    struct MockBackend {
        chains_created: Vec<String>,
        next_chain: SoutChainHandle,
        next_sub_id: SubStreamId,
        sent_frames: Vec<(SoutChainHandle, SubStreamId, VlcFrame)>,
        vorbis_exists: bool,
        audio_passthrough: bool,
        quality: i32,
        perf_warning: i64,
        perf_dialog_result: i32,
        ints: HashMap<String, i64>,
        strings: HashMap<String, String>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                chains_created: Vec::new(),
                next_chain: 1,
                next_sub_id: 1,
                sent_frames: Vec::new(),
                vorbis_exists: true,
                audio_passthrough: false,
                quality: CONVERSION_QUALITY_MEDIUM,
                perf_warning: 0,
                perf_dialog_result: 1,
                ints: HashMap::new(),
                strings: HashMap::new(),
            }
        }
    }

    impl SoutBackend for MockBackend {
        fn stream_chain_new(&mut self, sout: &str) -> Option<SoutChainHandle> {
            self.chains_created.push(sout.to_string());
            let h = self.next_chain;
            self.next_chain += 1;
            Some(h)
        }
        fn stream_chain_delete(&mut self, _chain: SoutChainHandle) {}
        fn stream_id_add(
            &mut self,
            _chain: SoutChainHandle,
            _fmt: &EsFormat,
            _es_id: &str,
        ) -> Option<SubStreamId> {
            let id = self.next_sub_id;
            self.next_sub_id += 1;
            Some(id)
        }
        fn stream_id_del(&mut self, _chain: SoutChainHandle, _sub_id: SubStreamId) {}
        fn stream_id_send(
            &mut self,
            chain: SoutChainHandle,
            sub_id: SubStreamId,
            frame: VlcFrame,
        ) -> VlcResult<()> {
            self.sent_frames.push((chain, sub_id, frame));
            Ok(())
        }
        fn stream_flush(&mut self, _chain: SoutChainHandle, _sub_id: SubStreamId) {}
        fn module_exists(&self, name: &str) -> bool {
            name == "vorbis" && self.vorbis_exists
        }
        fn var_inherit_bool(&self, name: &str) -> bool {
            if name == format!("{SOUT_CFG_PREFIX}audio-passthrough") {
                self.audio_passthrough
            } else {
                false
            }
        }
        fn var_inherit_integer(&self, name: &str) -> i64 {
            if name == format!("{RENDERER_CFG_PREFIX}show-perf-warning") {
                self.perf_warning
            } else if name == format!("{SOUT_CFG_PREFIX}conversion-quality") {
                i64::from(self.quality)
            } else {
                0
            }
        }
        fn var_set_integer(&mut self, name: &str, value: i64) {
            self.ints.insert(name.to_string(), value);
        }
        fn var_set_string(&mut self, name: &str, value: &str) {
            self.strings.insert(name.to_string(), value.to_string());
        }
        fn config_put_int(&mut self, name: &str, value: i64) {
            self.ints.insert(name.to_string(), value);
        }
        fn show_perf_warning_dialog(&mut self) -> i32 {
            self.perf_dialog_result
        }
        fn get_vcodec_option(
            &mut self,
            codecs: &[VlcFourcc],
            _vid: &VideoFormat,
            _quality: i32,
        ) -> VlcResult<(VlcFourcc, String)> {
            let codec = codecs.first().copied().unwrap_or(CODEC_H264);
            let bytes = codec.to_bytes();
            let s = String::from_utf8_lossy(&bytes);
            Ok((codec, format!("vcodec={s},maxwidth=1920,maxheight=1080,")))
        }
    }

    fn open_cfg() -> ChromecastOpenConfig {
        ChromecastOpenConfig {
            ip: Some("192.168.1.50".to_string()),
            handoff_attach_timeout: 0,
            ..ChromecastOpenConfig::default()
        }
    }

    #[test]
    fn test_codec_capability_checks() {
        let mut backend = MockBackend::new();
        let orig_intf = Arc::new(MockIntf::new("Bedroom (Chromecast)"));
        let orig_sys = SoutStreamSys::open(&open_cfg(), orig_intf, &mut backend).unwrap();

        let hevc = EsFormat {
            cat: EsCategory::Video,
            codec: CODEC_HEVC,
            ..EsFormat::default()
        };
        let vp9_alpha = EsFormat {
            cat: EsCategory::Video,
            codec: CODEC_VP9,
            level: VPX_ALPHA_LEVEL_FLAG,
            ..EsFormat::default()
        };
        let h264 = EsFormat {
            cat: EsCategory::Video,
            codec: CODEC_H264,
            ..EsFormat::default()
        };

        assert!(!orig_sys.can_decode_video(&hevc));
        assert!(!orig_sys.can_decode_video(&vp9_alpha));
        assert!(orig_sys.can_decode_video(&h264));

        let ultra_intf = Arc::new(MockIntf::new("Living Room Ultra"));
        let ultra_sys = SoutStreamSys::open(&open_cfg(), ultra_intf, &mut backend).unwrap();
        assert!(ultra_sys.can_decode_video(&hevc));

        assert!(!ultra_sys.can_decode_audio(
            &backend,
            CODEC_A52,
            &AudioFormat {
                channels: 6,
                rate: 48_000,
            },
        ));
        backend.audio_passthrough = true;
        assert!(ultra_sys.can_decode_audio(
            &backend,
            CODEC_EAC3,
            &AudioFormat {
                channels: 6,
                rate: 48_000,
            },
        ));
        assert!(ultra_sys.can_decode_audio(
            &backend,
            CODEC_MP4A,
            &AudioFormat {
                channels: 2,
                rate: 48_000,
            },
        ));
        assert!(!ultra_sys.can_decode_audio(
            &backend,
            CODEC_MP4A,
            &AudioFormat {
                channels: 6,
                rate: 48_000,
            },
        ));
    }

    #[test]
    fn test_update_output_remux_webm_and_transcode_chains() {
        let mut backend = MockBackend::new();
        let intf = Arc::new(MockIntf::new("Living Room TV"));
        let sys =
            SoutStreamSys::open(&open_cfg(), Arc::<MockIntf>::clone(&intf), &mut backend).unwrap();

        assert_eq!(backend.ints.get("http-port"), Some(&i64::from(HTTP_PORT)));
        assert_eq!(backend.ints.get("sout-mux-caching"), Some(&0));
        assert_eq!(backend.strings.get("http-host").map(String::as_str), Some(""));

        let vid_id = sys
            .add(
                &EsFormat {
                    cat: EsCategory::Video,
                    codec: CODEC_VP8,
                    ..EsFormat::default()
                },
                "video/0",
            )
            .unwrap();
        let aud_id = sys
            .add(
                &EsFormat {
                    cat: EsCategory::Audio,
                    codec: CODEC_OPUS,
                    ..EsFormat::default()
                },
                "audio/1",
            )
            .unwrap();

        sys.send(&mut backend, vid_id, VlcFrame::new(vec![1, 2, 3]))
            .unwrap();
        assert_eq!(sys.mime(), "video/webm");
        assert!(backend.chains_created[0].contains(DEFAULT_MUXER_WEBM));

        sys.del(&mut backend, vid_id);
        sys.del(&mut backend, aud_id);

        // Now add unsupported video + 6-channel AAC -> triggers transcode{acodec=vorb,...,vcodec=h264,...}
        let mpeg2_id = sys
            .add(
                &EsFormat {
                    cat: EsCategory::Video,
                    codec: VlcFourcc::from_bytes(*b"mp2v"),
                    ..EsFormat::default()
                },
                "video/0",
            )
            .unwrap();
        let aac6_id = sys
            .add(
                &EsFormat {
                    cat: EsCategory::Audio,
                    codec: CODEC_MP4A,
                    audio: AudioFormat {
                        channels: 6,
                        rate: 48_000,
                    },
                    ..EsFormat::default()
                },
                "audio/1",
            )
            .unwrap();

        sys.send(&mut backend, mpeg2_id, VlcFrame::new(vec![4, 5]))
            .unwrap();
        assert_eq!(sys.mime(), "video/x-matroska");
        assert_eq!(sys.transcoding_state(), TRANSCODING_VIDEO | TRANSCODING_AUDIO);
        assert!(!intf.retry_on_fail.load(Ordering::SeqCst));
        let chain = backend.chains_created.last().unwrap();
        assert!(chain.starts_with("transcode{"));
        assert!(chain.contains("acodec=vorb,aenc=vorbis{quality=4},"));
        assert!(chain.contains("vcodec=h264,"));
        assert!(chain.contains(DEFAULT_MUXER));

        sys.del(&mut backend, mpeg2_id);
        sys.del(&mut backend, aac6_id);
        assert!(intf.stop_count.load(Ordering::SeqCst) >= 1);
        assert!(!intf.preserved.load(Ordering::SeqCst));
        sys.close(&mut backend).unwrap();
    }

    #[test]
    fn test_retry_fallback_and_eof_state_transitions() {
        let mut backend = MockBackend::new();
        let intf = Arc::new(MockIntf::new("Living Room TV"));
        let sys =
            SoutStreamSys::open(&open_cfg(), Arc::<MockIntf>::clone(&intf), &mut backend).unwrap();

        assert_eq!(backend.ints.get("http-port"), Some(&i64::from(HTTP_PORT)));
        assert_eq!(backend.ints.get("sout-mux-caching"), Some(&0));
        assert_eq!(backend.strings.get("http-host").map(String::as_str), Some(""));

        assert_eq!(sys.transcoding_state(), TRANSCODING_NONE);
        sys.on_input_event(&mut backend, CcInputEvent::Retry);
        assert_eq!(sys.transcoding_state(), TRANSCODING_VIDEO);

        sys.on_input_event(&mut backend, CcInputEvent::Retry);
        assert_eq!(sys.transcoding_state(), TRANSCODING_AUDIO);

        sys.on_input_event(&mut backend, CcInputEvent::Retry);
        assert_eq!(sys.transcoding_state(), TRANSCODING_VIDEO | TRANSCODING_AUDIO);

        // Once both video and audio transcoding are set, Retry stops falling back.
        sys.on_input_event(&mut backend, CcInputEvent::Retry);
        assert_eq!(sys.transcoding_state(), TRANSCODING_VIDEO | TRANSCODING_AUDIO);

        let aud_id = sys
            .add(
                &EsFormat {
                    cat: EsCategory::Audio,
                    codec: CODEC_MP3,
                    ..EsFormat::default()
                },
                "audio/0",
            )
            .unwrap();

        sys.on_input_event(&mut backend, CcInputEvent::Eof(true));
        // Frames sent during EOF are silently dropped without creating a chain.
        sys.send(&mut backend, aud_id, VlcFrame::new(vec![9, 9]))
            .unwrap();
        assert!(backend.chains_created.is_empty());

        sys.on_input_event(&mut backend, CcInputEvent::Eof(false));
        sys.send(&mut backend, aud_id, VlcFrame::new(vec![7, 8]))
            .unwrap();
        assert_eq!(backend.chains_created.len(), 1);
    }

    #[test]
    fn test_access_out_header_fifo_and_copy_restore() {
        let intf = Arc::new(MockIntf::new("Chromecast"));
        let access = SoutAccessOutSys::new(Arc::<MockIntf>::clone(&intf));
        access.prepare("video/x-matroska");

        let mut hdr = VlcFrame::new(b"HDR".to_vec());
        hdr.flags = BLOCK_FLAG_HEADER;
        access.write(hdr);

        access.write(VlcFrame::new(b"PAYLOAD".to_vec()));
        access.close();

        // First client receives header + payload.
        let resp1 = access.url_cb(1, 0, Some(Duration::from_millis(1)));
        assert_eq!(resp1.status, 200);
        assert_eq!(resp1.body, b"HDRPAYLOAD");
        assert!(
            resp1
                .headers
                .iter()
                .any(|(k, v)| k == "Content-type" && v == "video/x-matroska")
        );

        // Second client starting at body_offset=0 re-receives header + restored payload copy.
        let resp2 = access.url_cb(2, 0, Some(Duration::from_millis(1)));
        assert_eq!(resp2.status, 200);
        assert_eq!(resp2.body, b"HDRPAYLOAD");
        assert!(access.wait_for_client(0, false));
        assert_eq!(access.control(AccessControlQuery::ControlsPace), Ok(true));
        assert!(!intf.pacing.load(Ordering::SeqCst));
    }

    #[test]
    fn test_proxy_keyframe_gating_and_flush() {
        let mut backend = MockBackend::new();
        let intf = Arc::new(MockIntf::new("Living Room TV"));
        let shared = Arc::new(Mutex::new(ProxySharedState {
            has_video: true,
            out_streams_len: 2,
            spu_streams_count: 0,
            mime: "video/x-matroska".to_string(),
            ..ProxySharedState::default()
        }));

        let chain = backend.stream_chain_new("std{mux=matroska}").unwrap();
        let proxy =
            ChromecastProxy::open(Arc::<MockIntf>::clone(&intf), Arc::clone(&shared), chain);

        let vid_sub = proxy
            .add(
                &mut backend,
                &EsFormat {
                    cat: EsCategory::Video,
                    codec: CODEC_H264,
                    ..EsFormat::default()
                },
                "video/0",
            )
            .unwrap();
        let aud_sub = proxy
            .add(
                &mut backend,
                &EsFormat {
                    cat: EsCategory::Audio,
                    codec: CODEC_MP3,
                    ..EsFormat::default()
                },
                "audio/1",
            )
            .unwrap();

        // Pre-keyframe P-frame and early audio are dropped.
        let mut p_frame = VlcFrame::new(vec![1]);
        p_frame.pts = vlc_tick_from_ms(100);
        proxy.send(&mut backend, vid_sub, p_frame).unwrap();
        assert!(backend.sent_frames.is_empty());

        let mut early_audio = VlcFrame::new(vec![2]);
        early_audio.pts = vlc_tick_from_ms(150);
        early_audio.flags = BLOCK_FLAG_TYPE_I;
        proxy.send(&mut backend, aud_sub, early_audio).unwrap();
        assert!(backend.sent_frames.is_empty());

        // Keyframe latches PTS=200ms and starts Chromecast input.
        let mut keyframe = VlcFrame::new(vec![3]);
        keyframe.pts = vlc_tick_from_ms(200);
        keyframe.flags = BLOCK_FLAG_TYPE_I;
        proxy.send(&mut backend, vid_sub, keyframe).unwrap();
        assert_eq!(backend.sent_frames.len(), 1);
        assert_eq!(intf.has_input_count.load(Ordering::SeqCst), 1);
        assert_eq!(*intf.last_mime.lock().unwrap(), "video/x-matroska");

        // Subsequent audio at PTS=250ms passes with BLOCK_FLAG_TYPE_I stripped.
        let mut late_audio = VlcFrame::new(vec![4]);
        late_audio.pts = vlc_tick_from_ms(250);
        late_audio.flags = BLOCK_FLAG_TYPE_I;
        proxy.send(&mut backend, aud_sub, late_audio).unwrap();
        assert_eq!(backend.sent_frames.len(), 2);
        assert_eq!(backend.sent_frames[1].2.flags & BLOCK_FLAG_TYPE_I, 0);
    }
}
