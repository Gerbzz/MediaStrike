//! Pure-Rust port of `videolan/vlc` `modules/access/rdp.c`
//! (libfreeRDP based Remote Desktop access).
//!
//! Copyright (C) 2013 VideoLAN and VLC Authors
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

use std::collections::VecDeque;

use crate::prelude::*;

/// Configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "rdp-";

/// Module metadata constants mirroring `vlc_module_begin()`.
pub const RDP_SHORTNAME: &str = "RDP";
pub const RDP_SHORTCUT: &str = "rdp";
pub const RDP_DESCRIPTION: &str = "RDP Remote Desktop";
pub const RDP_CAPABILITY: &str = "access";
pub const RDP_CAPABILITY_SCORE: i32 = 0;

/// Option labels and help text from `modules/access/rdp.c`.
pub const USER_TEXT: &str = "Username";
pub const USER_LONGTEXT: &str =
    "Username that will be used for the connection, if no username is set in the URL.";
pub const PASS_TEXT: &str = "Password";
pub const PASS_LONGTEXT: &str =
    "Password that will be used for the connection, if no username or password are set in URL.";
pub const RDP_ENCRYPT_TEXT: &str = "Encrypted connection";
pub const RDP_FPS_TEXT: &str = "Frame rate";
pub const RDP_FPS_LONGTEXT: &str = "Acquisition rate (in fps)";

/// Default configuration values.
pub const RDP_DEFAULT_FPS: f32 = 5.0;
pub const RDP_DEFAULT_ENCRYPT: bool = false;
pub const RDP_DEFAULT_PORT: u16 = 3389;
pub const RDP_DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Maximum number of file descriptors monitored in a single poll cycle (`RDP_MAX_FD`).
pub const RDP_MAX_FD: usize = 32;

/// Poll event bitmasks matching POSIX `POLLIN` / `POLLOUT`.
pub const RDP_POLLIN: u16 = 0x0001;
pub const RDP_POLLOUT: u16 = 0x0004;

/// VLC video chroma FourCC codes used by `desktopResizeHandler`.
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");

/// Extracts bits-per-pixel from a FreeRDP pixel format identifier (`FREERDP_PIXEL_BPP`).
pub const fn freerdp_pixel_bpp(format: u32) -> u32 {
    format >> 24
}

/// FreeRDP pixel formats handled in `desktopResizeHandler` and `postConnectHandler`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RdpPixelFormat {
    Rgb16,
    Bgr16,
    Rgb15,
    Bgr15,
    Rgb24,
    Bgr24,
    Argb32,
    Xrgb32,
    Abgr32,
    Xbgr32,
    Bgra32,
    Bgrx32,
    Rgba32,
    Rgbx32,
    Unknown(u32),
}

impl RdpPixelFormat {
    /// Encodes a synthetic FreeRDP-style format code whose top byte carries BPP.
    pub const fn pixel_format_code(self) -> u32 {
        match self {
            Self::Rgb16 => (16 << 24) | 0x0001,
            Self::Bgr16 => (16 << 24) | 0x0002,
            Self::Rgb15 => (16 << 24) | 0x0003,
            Self::Bgr15 => (16 << 24) | 0x0004,
            Self::Rgb24 => (24 << 24) | 0x0005,
            Self::Bgr24 => (24 << 24) | 0x0006,
            Self::Argb32 => (32 << 24) | 0x0007,
            Self::Xrgb32 => (32 << 24) | 0x0008,
            Self::Abgr32 => (32 << 24) | 0x0009,
            Self::Xbgr32 => (32 << 24) | 0x000A,
            Self::Bgra32 => (32 << 24) | 0x000B,
            Self::Bgrx32 => (32 << 24) | 0x000C,
            Self::Rgba32 => (32 << 24) | 0x000D,
            Self::Rgbx32 => (32 << 24) | 0x000E,
            Self::Unknown(raw) => raw,
        }
    }

    /// Returns bits-per-pixel via `freerdp_pixel_bpp`.
    pub const fn bpp(self) -> u32 {
        freerdp_pixel_bpp(self.pixel_format_code())
    }

    /// Maps the FreeRDP pixel format to the corresponding VLC chroma FourCC.
    ///
    /// Mirrors the `switch (p_gdi->dstFormat)` in `desktopResizeHandler`,
    /// falling back to `VLC_CODEC_RGB565LE` on unknown formats.
    pub const fn to_vlc_chroma(self) -> VlcFourcc {
        match self {
            Self::Rgb16 | Self::Unknown(_) => VLC_CODEC_RGB565LE,
            Self::Bgr16 => VLC_CODEC_BGR565LE,
            Self::Rgb15 => VLC_CODEC_RGB555LE,
            Self::Bgr15 => VLC_CODEC_BGR555LE,
            Self::Rgb24 => VLC_CODEC_RGB24,
            Self::Bgr24 => VLC_CODEC_BGR24,
            Self::Argb32 => VLC_CODEC_ARGB,
            Self::Xrgb32 => VLC_CODEC_XRGB,
            Self::Abgr32 => VLC_CODEC_ABGR,
            Self::Xbgr32 => VLC_CODEC_XBGR,
            Self::Bgra32 => VLC_CODEC_BGRA,
            Self::Bgrx32 => VLC_CODEC_BGRX,
            Self::Rgba32 => VLC_CODEC_RGBA,
            Self::Rgbx32 => VLC_CODEC_RGBX,
        }
    }

    /// Maps negotiated RDP `ColorDepth` (16, 24, 32) to a FreeRDP GDI format.
    ///
    /// Returns `(format, is_exact_match)` mirroring `postConnectHandler`.
    pub const fn from_color_depth(color_depth: u32) -> (Self, bool) {
        match color_depth {
            16 => (Self::Rgb16, true),
            24 => (Self::Rgb24, true),
            32 => (Self::Argb32, true),
            _ => (Self::Rgb16, false),
        }
    }
}

/// Computes the framebuffer byte size with overflow checking, mirroring `ckd_mul`
/// in `desktopResizeHandler`.
pub fn compute_framebuffer_size(width: u32, height: u32, bpp: u32) -> VlcResult<usize> {
    let bytes_per_pixel = bpp >> 3;
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| VlcError::InvalidArg("framebuffer size overflow".to_string()))?;
    let total = pixels
        .checked_mul(bytes_per_pixel)
        .ok_or_else(|| VlcError::InvalidArg("framebuffer size overflow".to_string()))?;
    usize::try_from(total)
        .map_err(|_| VlcError::InvalidArg("framebuffer size overflow".to_string()))
}

/// Module configuration parameters (`rdp-user`, `rdp-password`, `rdp-fps`, `rdp-encrypt`).
#[derive(Debug, Clone, PartialEq)]
pub struct RdpModuleConfig {
    pub user: Option<String>,
    pub password: Option<String>,
    pub fps: f32,
    pub encrypt: bool,
    pub live_caching_ms: i64,
}

impl Default for RdpModuleConfig {
    fn default() -> Self {
        Self {
            user: None,
            password: None,
            fps: RDP_DEFAULT_FPS,
            encrypt: RDP_DEFAULT_ENCRYPT,
            live_caching_ms: RDP_DEFAULT_LIVE_CACHING_MS,
        }
    }
}

/// Parsed RDP URL components (`vlc_UrlParse` equivalent in `Open`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RdpUrl {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
}

/// Parses an `rdp://[user[:pass]@]host[:port][/...]` URL into host and port.
///
/// Mirrors `Open()` behavior: empty host falls back to `"localhost"`, and
/// non-positive or absent port falls back to `3389` (`RDP_DEFAULT_PORT`).
pub fn parse_rdp_url(url: &str) -> RdpUrl {
    let trimmed = url.trim();
    let without_scheme = if let Some(idx) = trimmed.find("://") {
        &trimmed[idx + 3..]
    } else {
        trimmed
    };

    let authority_end = without_scheme
        .find(['/', '?', '#'])
        .unwrap_or(without_scheme.len());
    let authority = &without_scheme[..authority_end];

    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((u, h)) => (Some(u), h),
        None => (None, authority),
    };

    let (username, password) = match userinfo {
        Some(info) if !info.is_empty() => match info.split_once(':') {
            Some((u, p)) => (
                (!u.is_empty()).then(|| u.to_string()),
                (!p.is_empty()).then(|| p.to_string()),
            ),
            None => (Some(info.to_string()), None),
        },
        _ => (None, None),
    };

    let (raw_host, port) = if let Some(rest) = hostport.strip_prefix('[') {
        if let Some(end_bracket) = rest.find(']') {
            let h = &rest[..end_bracket];
            let after = &rest[end_bracket + 1..];
            let p = after
                .strip_prefix(':')
                .and_then(|ps| ps.parse::<u16>().ok())
                .filter(|&p| p > 0)
                .unwrap_or(RDP_DEFAULT_PORT);
            (h, p)
        } else {
            (hostport, RDP_DEFAULT_PORT)
        }
    } else if let Some((h, ps)) = hostport.rsplit_once(':') {
        let p = ps
            .parse::<u16>()
            .ok()
            .filter(|&p| p > 0)
            .unwrap_or(RDP_DEFAULT_PORT);
        (h, p)
    } else {
        (hostport, RDP_DEFAULT_PORT)
    };

    let host = if raw_host.is_empty() {
        "localhost".to_string()
    } else {
        raw_host.to_string()
    };

    RdpUrl {
        host,
        port,
        username,
        password,
    }
}

/// Video elementary stream format configured in `desktopResizeHandler`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RdpVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RdpEsFormat {
    pub category: EsCategory,
    pub video: RdpVideoFormat,
}

/// Opaque elementary stream handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RdpEsId(pub u64);

/// Elementary stream output sink corresponding to `es_out_t`.
pub trait RdpEsOut {
    fn add_es(&mut self, fmt: &RdpEsFormat) -> RdpEsId;
    fn del_es(&mut self, id: RdpEsId);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, id: RdpEsId, frame: VlcFrame) -> VlcResult<()>;
}

/// In-memory `RdpEsOut` implementation recording emitted streams, PCRs, and frames.
#[derive(Debug, Default)]
pub struct MemoryEsOut {
    next_id: u64,
    pub active_streams: Vec<(RdpEsId, RdpEsFormat)>,
    pub pcr_history: Vec<VlcTick>,
    pub sent_frames: VecDeque<(RdpEsId, VlcFrame)>,
}

impl MemoryEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl RdpEsOut for MemoryEsOut {
    fn add_es(&mut self, fmt: &RdpEsFormat) -> RdpEsId {
        self.next_id += 1;
        let id = RdpEsId(self.next_id);
        self.active_streams.push((id, fmt.clone()));
        id
    }

    fn del_es(&mut self, id: RdpEsId) {
        self.active_streams.retain(|(existing, _)| *existing != id);
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcr_history.push(pcr);
    }

    fn send(&mut self, id: RdpEsId, frame: VlcFrame) -> VlcResult<()> {
        if !self.active_streams.iter().any(|(existing, _)| *existing == id) {
            return Err(VlcError::NoObj);
        }
        self.sent_frames.push_back((id, frame));
        Ok(())
    }
}

/// FreeRDP GDI framebuffer state (`rdpGdi`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RdpGdiState {
    pub width: u32,
    pub height: u32,
    pub dst_format: RdpPixelFormat,
    pub invalid_null: bool,
    pub primary_buffer: Vec<u8>,
}

impl RdpGdiState {
    pub fn new(width: u32, height: u32, dst_format: RdpPixelFormat) -> VlcResult<Self> {
        let size = compute_framebuffer_size(width, height, dst_format.bpp())?;
        Ok(Self {
            width,
            height,
            dst_format,
            invalid_null: false,
            primary_buffer: vec![0u8; size],
        })
    }
}

/// FreeRDP instance connection settings (`rdpSettings`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RdpConnectionSettings {
    pub software_gdi: bool,
    pub fullscreen: bool,
    pub server_hostname: String,
    pub server_port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub encryption_methods: bool,
    pub desktop_width: u32,
    pub desktop_height: u32,
    pub color_depth: u32,
}

impl Default for RdpConnectionSettings {
    fn default() -> Self {
        Self {
            software_gdi: false,
            fullscreen: false,
            server_hostname: String::new(),
            server_port: RDP_DEFAULT_PORT,
            username: None,
            password: None,
            encryption_methods: false,
            desktop_width: 1024,
            desktop_height: 768,
            color_depth: 16,
        }
    }
}

/// Credentials returned by `authenticateHandler`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RdpCredentials {
    pub username: Option<String>,
    pub password: Option<String>,
    pub domain: Option<String>,
}

/// Poll descriptor mirroring `struct pollfd` used in `DemuxThread`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RdpPollFd {
    pub fd: i64,
    pub events: u16,
    pub revents: u16,
}

/// Pure-Rust backend interface abstracting `libfreerdp` instance calls.
pub trait RdpBackend {
    fn connect(&mut self, settings: &RdpConnectionSettings) -> VlcResult<()>;
    fn disconnect(&mut self);
    fn shall_disconnect(&self) -> bool;
    fn get_fds(&self, rfds: &mut Vec<i64>, wfds: &mut Vec<i64>) -> VlcResult<()>;
    fn poll_fds(&mut self, ufds: &mut [RdpPollFd], timeout_ms: i32) -> VlcResult<i32>;
    fn check_fds(&mut self) -> VlcResult<()>;
    fn settings(&self) -> &RdpConnectionSettings;
    fn settings_mut(&mut self) -> &mut RdpConnectionSettings;
    fn init_gdi(&mut self, format: RdpPixelFormat) -> VlcResult<()>;
    fn gdi(&self) -> Option<&RdpGdiState>;
    fn gdi_mut(&mut self) -> Option<&mut RdpGdiState>;
}

/// Demux control queries (`enum demux_query_e` subset handled in `Control`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RdpDemuxQuery {
    CanPause,
    CanSeek,
    CanControlPace,
    CanControlRate,
    HasUnsupportedMeta,
    CanRecord,
    GetPtsDelay,
    GetTime,
    GetLength,
    GetFps,
    GetMeta,
    Unsupported(i32),
}

/// Response produced by `RdpDemux::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum RdpControlResponse {
    Bool(bool),
    Tick(VlcTick),
    Fps(f64),
    Meta(VlcMeta),
}

/// Outcome of a single `DemuxThread` step.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RdpStepOutcome {
    FrameSent,
    SkippedPollError,
    NoBlockReady,
    Disconnected,
}

/// Pure-Rust state machine porting `demux_sys_t` and `vlcrdp_context_t` from `rdp.c`.
#[derive(Debug)]
pub struct RdpDemux<B: RdpBackend, O: RdpEsOut> {
    pub backend: B,
    pub es_out: O,
    pub config: RdpModuleConfig,
    pub location: String,
    pub url: String,
    pub block: Option<Vec<u8>>,
    pub framebuffer_size: usize,
    pub fps: f32,
    pub frame_interval: VlcTick,
    pub start_time: VlcTick,
    pub next_frame_date: VlcTick,
    pub es: Option<RdpEsId>,
    pub hostname: String,
    pub port: u16,
    pub connected: bool,
}

impl<B: RdpBackend, O: RdpEsOut> RdpDemux<B, O> {
    /// Opens and connects an RDP demuxer session (`Open` in `rdp.c`).
    pub fn open(
        backend: B,
        es_out: O,
        url: impl Into<String>,
        location: impl Into<String>,
        config: RdpModuleConfig,
        now: VlcTick,
    ) -> VlcResult<Self> {
        let url_str = url.into();
        let location_str = location.into();

        let fps = if config.fps <= 0.0 { 1.0 } else { config.fps };
        let frame_interval = ((CLOCK_FREQ as f64) / (fps as f64)) as VlcTick;
        let parsed = parse_rdp_url(&url_str);

        let mut effective_config = config;
        if effective_config.user.is_none() {
            effective_config.user = parsed.username;
        }
        if effective_config.password.is_none() {
            effective_config.password = parsed.password;
        }

        let mut demux = Self {
            backend,
            es_out,
            config: effective_config,
            location: location_str,
            url: url_str,
            block: None,
            framebuffer_size: 0,
            fps,
            frame_interval,
            start_time: now,
            next_frame_date: now.saturating_add(frame_interval),
            es: None,
            hostname: parsed.host,
            port: parsed.port,
            connected: false,
        };

        demux.pre_connect_handler();
        let settings = demux.backend.settings().clone();
        if let Err(err) = demux.backend.connect(&settings) {
            return Err(err);
        }
        demux.connected = true;
        if let Err(err) = demux.post_connect_handler() {
            demux.backend.disconnect();
            demux.connected = false;
            return Err(err);
        }

        Ok(demux)
    }

    /// Populates `rdpSettings` prior to connecting (`preConnectHandler`).
    pub fn pre_connect_handler(&mut self) {
        let hostname = self.hostname.clone();
        let port = self.port;
        let user = self.config.user.clone();
        let password = self.config.password.clone();
        let encrypt = self.config.encrypt;

        let settings = self.backend.settings_mut();
        settings.software_gdi = true;
        settings.fullscreen = true;
        settings.server_hostname = hostname;
        settings.server_port = port;
        settings.username = user;
        settings.password = password;
        settings.encryption_methods = encrypt;
    }

    /// Initializes GDI and elementary stream after connection (`postConnectHandler`).
    pub fn post_connect_handler(&mut self) -> VlcResult<()> {
        let color_depth = self.backend.settings().color_depth;
        let (format, _) = RdpPixelFormat::from_color_depth(color_depth);
        self.backend.init_gdi(format)?;
        self.desktop_resize_handler()
    }

    /// Provides authentication credentials (`authenticateHandler`).
    pub fn authenticate_handler(&self) -> RdpCredentials {
        RdpCredentials {
            username: self.config.user.clone(),
            password: self.config.password.clone(),
            domain: None,
        }
    }

    /// Reconfigures ES format and framebuffer allocation on desktop resize (`desktopResizeHandler`).
    pub fn desktop_resize_handler(&mut self) -> VlcResult<()> {
        if let Some(es_id) = self.es.take() {
            self.es_out.del_es(es_id);
        }

        let (width, height, dst_format) = {
            let gdi = self
                .backend
                .gdi()
                .ok_or_else(|| VlcError::Generic("GDI not initialized".to_string()))?;
            (gdi.width, gdi.height, gdi.dst_format)
        };

        let color_depth = dst_format.bpp();
        let chroma = dst_format.to_vlc_chroma();
        let framebuffer_size = compute_framebuffer_size(width, height, color_depth)?;
        self.framebuffer_size = framebuffer_size;

        let fmt = RdpEsFormat {
            category: EsCategory::Video,
            video: RdpVideoFormat {
                chroma,
                width,
                height,
                visible_width: width,
                visible_height: height,
                sar: VlcRational::new(1, 1),
                frame_rate: (1000.0 * self.fps) as u32,
                frame_rate_base: 1000,
            },
        };

        match &mut self.block {
            Some(buf) => buf.resize(framebuffer_size, 0),
            None => self.block = Some(vec![0u8; framebuffer_size]),
        }

        self.es = Some(self.es_out.add_es(&fmt));
        Ok(())
    }

    /// Prepares the framebuffer before FreeRDP GDI paints an update (`beginPaintHandler`).
    pub fn begin_paint_handler(&mut self) {
        if let Some(gdi) = self.backend.gdi_mut() {
            gdi.invalid_null = true;
        }
        if self.block.is_none() && self.framebuffer_size > 0 {
            self.block = Some(vec![0u8; self.framebuffer_size]);
        }
    }

    /// Copies the rendered GDI primary buffer into the pending VLC block (`endPaintHandler`).
    pub fn end_paint_handler(&mut self) {
        let fb_size = self.framebuffer_size;
        if let (Some(buf), Some(gdi)) = (&mut self.block, self.backend.gdi()) {
            let copy_len = fb_size.min(gdi.primary_buffer.len());
            buf.resize(copy_len, 0);
            buf.copy_from_slice(&gdi.primary_buffer[..copy_len]);
        }
    }

    /// Executes one frame acquisition cycle (`DemuxThread` loop body).
    pub fn step_demux(&mut self, now: VlcTick) -> VlcResult<RdpStepOutcome> {
        if self.backend.shall_disconnect() {
            if let Some(es_id) = self.es.take() {
                self.es_out.del_es(es_id);
            }
            self.connected = false;
            return Ok(RdpStepOutcome::Disconnected);
        }

        let mut rfds = Vec::new();
        let mut wfds = Vec::new();
        let mut poll_ret: i32 = 0;

        if self.backend.get_fds(&mut rfds, &mut wfds).is_ok()
            && !(rfds.is_empty() && wfds.is_empty())
            && self.es.is_some()
        {
            let mut ufds = Vec::with_capacity(RDP_MAX_FD);
            for fd in rfds.into_iter().take(RDP_MAX_FD) {
                ufds.push(RdpPollFd {
                    fd,
                    events: RDP_POLLIN,
                    revents: 0,
                });
            }
            for fd in wfds {
                if ufds.len() >= RDP_MAX_FD {
                    break;
                }
                ufds.push(RdpPollFd {
                    fd,
                    events: RDP_POLLOUT,
                    revents: 0,
                });
            }
            let timeout_ms = ((self.frame_interval.saturating_mul(1000)) / 2)
                .clamp(0, i32::MAX as i64) as i32;
            poll_ret = self.backend.poll_fds(&mut ufds, timeout_ms).unwrap_or(-1);
        }

        self.next_frame_date = self.next_frame_date.saturating_add(self.frame_interval);

        if poll_ret < 0 {
            return Ok(RdpStepOutcome::SkippedPollError);
        }

        self.backend.check_fds()?;

        let (Some(es_id), Some(current_buf)) = (self.es, self.block.take()) else {
            return Ok(RdpStepOutcome::NoBlockReady);
        };

        let next_buf = current_buf.clone();
        let pts = now.saturating_sub(self.start_time);
        let mut frame = VlcFrame::new(current_buf);
        frame.dts = pts;
        frame.pts = pts;

        self.es_out.set_pcr(pts);
        self.es_out.send(es_id, frame)?;
        self.block = Some(next_buf);

        Ok(RdpStepOutcome::FrameSent)
    }

    /// Handles demuxer control queries (`Control` in `rdp.c`).
    pub fn control(&self, query: RdpDemuxQuery, now: VlcTick) -> VlcResult<RdpControlResponse> {
        match query {
            RdpDemuxQuery::CanPause
            | RdpDemuxQuery::CanSeek
            | RdpDemuxQuery::CanControlPace
            | RdpDemuxQuery::CanControlRate
            | RdpDemuxQuery::HasUnsupportedMeta => Ok(RdpControlResponse::Bool(false)),
            RdpDemuxQuery::CanRecord => Ok(RdpControlResponse::Bool(true)),
            RdpDemuxQuery::GetPtsDelay => Ok(RdpControlResponse::Tick(vlc_tick_from_ms(
                self.config.live_caching_ms,
            ))),
            RdpDemuxQuery::GetTime => {
                Ok(RdpControlResponse::Tick(now.saturating_sub(self.start_time)))
            }
            RdpDemuxQuery::GetLength => Ok(RdpControlResponse::Tick(0)),
            RdpDemuxQuery::GetFps => Ok(RdpControlResponse::Fps(self.fps as f64)),
            RdpDemuxQuery::GetMeta => {
                let mut meta = VlcMeta::new();
                meta.set("Title", self.location.clone());
                Ok(RdpControlResponse::Meta(meta))
            }
            RdpDemuxQuery::Unsupported(_) => Err(VlcError::Generic("unsupported query".to_string())),
        }
    }

    /// Tears down the ES, disconnects FreeRDP, and releases buffers (`Close` in `rdp.c`).
    pub fn close(&mut self) {
        if let Some(es_id) = self.es.take() {
            self.es_out.del_es(es_id);
        }
        if self.connected {
            self.backend.disconnect();
            self.connected = false;
        }
        self.block = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        settings: RdpConnectionSettings,
        gdi: Option<RdpGdiState>,
        connected: bool,
        shall_disconnect_flag: bool,
        rfds: Vec<i64>,
        wfds: Vec<i64>,
        next_frame_pattern: u8,
    }

    impl MockBackend {
        fn new(width: u32, height: u32, color_depth: u32) -> Self {
            Self {
                settings: RdpConnectionSettings {
                    desktop_width: width,
                    desktop_height: height,
                    color_depth,
                    ..Default::default()
                },
                gdi: None,
                connected: false,
                shall_disconnect_flag: false,
                rfds: vec![10],
                wfds: vec![],
                next_frame_pattern: 0xAA,
            }
        }
    }

    impl RdpBackend for MockBackend {
        fn connect(&mut self, settings: &RdpConnectionSettings) -> VlcResult<()> {
            self.settings = settings.clone();
            self.connected = true;
            Ok(())
        }

        fn disconnect(&mut self) {
            self.connected = false;
        }

        fn shall_disconnect(&self) -> bool {
            self.shall_disconnect_flag
        }

        fn get_fds(&self, rfds: &mut Vec<i64>, wfds: &mut Vec<i64>) -> VlcResult<()> {
            rfds.extend_from_slice(&self.rfds);
            wfds.extend_from_slice(&self.wfds);
            Ok(())
        }

        fn poll_fds(&mut self, ufds: &mut [RdpPollFd], _timeout_ms: i32) -> VlcResult<i32> {
            for fd in ufds.iter_mut() {
                fd.revents = fd.events;
            }
            Ok(ufds.len() as i32)
        }

        fn check_fds(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn settings(&self) -> &RdpConnectionSettings {
            &self.settings
        }

        fn settings_mut(&mut self) -> &mut RdpConnectionSettings {
            &mut self.settings
        }

        fn init_gdi(&mut self, format: RdpPixelFormat) -> VlcResult<()> {
            let mut gdi = RdpGdiState::new(
                self.settings.desktop_width,
                self.settings.desktop_height,
                format,
            )?;
            gdi.primary_buffer.fill(self.next_frame_pattern);
            self.gdi = Some(gdi);
            Ok(())
        }

        fn gdi(&self) -> Option<&RdpGdiState> {
            self.gdi.as_ref()
        }

        fn gdi_mut(&mut self) -> Option<&mut RdpGdiState> {
            self.gdi.as_mut()
        }
    }

    #[test]
    fn pixel_format_mapping_and_bpp() {
        assert_eq!(RdpPixelFormat::Rgb16.bpp(), 16);
        assert_eq!(RdpPixelFormat::Rgb24.bpp(), 24);
        assert_eq!(RdpPixelFormat::Argb32.bpp(), 32);
        assert_eq!(RdpPixelFormat::Rgb16.to_vlc_chroma(), VLC_CODEC_RGB565LE);
        assert_eq!(RdpPixelFormat::Bgr24.to_vlc_chroma(), VLC_CODEC_BGR24);
        assert_eq!(RdpPixelFormat::Bgra32.to_vlc_chroma(), VLC_CODEC_BGRA);
        assert_eq!(
            RdpPixelFormat::Unknown(0x10_00_0000).to_vlc_chroma(),
            VLC_CODEC_RGB565LE
        );
        assert_eq!(
            compute_framebuffer_size(u32::MAX, 2, 32),
            Err(VlcError::InvalidArg("framebuffer size overflow".to_string()))
        );
    }

    #[test]
    fn parse_rdp_url_defaults_and_custom_ports() {
        let u1 = parse_rdp_url("rdp://");
        assert_eq!(u1.host, "localhost");
        assert_eq!(u1.port, 3389);

        let u2 = parse_rdp_url("rdp://alice:secret@192.168.1.50:13389/session");
        assert_eq!(u2.host, "192.168.1.50");
        assert_eq!(u2.port, 13389);
        assert_eq!(u2.username.as_deref(), Some("alice"));
        assert_eq!(u2.password.as_deref(), Some("secret"));

        let u3 = parse_rdp_url("rdp://[::1]:4000");
        assert_eq!(u3.host, "::1");
        assert_eq!(u3.port, 4000);
    }

    #[test]
    fn open_paint_step_control_and_close_lifecycle() {
        let backend = MockBackend::new(4, 2, 32);
        let es_out = MemoryEsOut::new();
        let config = RdpModuleConfig {
            user: Some("neil".to_string()),
            password: Some("pw".to_string()),
            fps: 10.0,
            encrypt: true,
            live_caching_ms: 250,
        };

        let mut demux = RdpDemux::open(
            backend,
            es_out,
            "rdp://desk.local:3390",
            "desk.local:3390",
            config,
            VLC_TICK_0,
        )
        .expect("open should succeed");

        assert_eq!(demux.framebuffer_size, 4 * 2 * 4);
        assert!(demux.es.is_some());
        assert_eq!(demux.es_out.active_streams[0].1.video.chroma, VLC_CODEC_ARGB);

        demux.begin_paint_handler();
        assert!(demux.backend.gdi().unwrap().invalid_null);
        demux.end_paint_handler();

        let step = demux.step_demux(VLC_TICK_0 + 100_000).unwrap();
        assert_eq!(step, RdpStepOutcome::FrameSent);
        assert_eq!(demux.es_out.pcr_history, vec![100_000]);
        assert_eq!(demux.es_out.sent_frames.len(), 1);
        assert_eq!(demux.es_out.sent_frames[0].1.data.len(), 32);
        assert!(demux.es_out.sent_frames[0].1.data.iter().all(|&b| b == 0xAA));

        assert_eq!(
            demux.control(RdpDemuxQuery::CanRecord, VLC_TICK_0).unwrap(),
            RdpControlResponse::Bool(true)
        );
        assert_eq!(
            demux.control(RdpDemuxQuery::CanPause, VLC_TICK_0).unwrap(),
            RdpControlResponse::Bool(false)
        );
        assert_eq!(
            demux.control(RdpDemuxQuery::GetPtsDelay, VLC_TICK_0).unwrap(),
            RdpControlResponse::Tick(vlc_tick_from_ms(250))
        );

        demux.backend.shall_disconnect_flag = true;
        assert_eq!(
            demux.step_demux(VLC_TICK_0 + 200_000).unwrap(),
            RdpStepOutcome::Disconnected
        );
        assert!(demux.es.is_none());

        demux.close();
        assert!(!demux.connected);
    }
}
