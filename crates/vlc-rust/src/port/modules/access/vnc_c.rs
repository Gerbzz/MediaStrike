//! Pure-Rust port of `videolan/vlc` `modules/access/vnc.c` (libVNC access).
//!
//! Upstream provenance:
//! - Source file: `modules/access/vnc.c`
//! - Copyright (C) 2013 VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later);
//!   note that upstream `vnc.c` links against `libvncclient`, making combined builds
//!   subject to the GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::prelude::*;

/// Module option prefix matching `#define CFG_PREFIX "rfb-"`.
pub const CFG_PREFIX: &str = "rfb-";

pub const RFB_USER_TEXT: &str = "Username";
pub const RFB_PASSWORD_TEXT: &str = "Password";
pub const RFB_CA_TEXT: &str = "X.509 Certificate Authority";
pub const RFB_CA_LONGTEXT: &str = "Certificate of the Authority to verify server's against";
pub const RFB_CRL_TEXT: &str = "X.509 Certificate Revocation List";
pub const RFB_CRL_LONGTEXT: &str = "List of revoked servers certificates";
pub const RFB_CERT_TEXT: &str = "X.509 Client certificate";
pub const RFB_CERT_LONGTEXT: &str = "Certificate for client authentication";
pub const RFB_KEY_TEXT: &str = "X.509 Client private key";
pub const RFB_KEY_LONGTEXT: &str = "Private key for authentication by certificate";

pub const RFB_CHROMA_TEXT: &str = "Frame buffer depth";
pub const RFB_CHROMA_LONGTEXT: &str = "RGB chroma (RV32, RV24, RV16, RGB2)";
pub const RFB_FPS_TEXT: &str = "Frame rate";
pub const RFB_FPS_LONGTEXT: &str = "How many times the screen content should be refreshed per second.";
pub const RFB_COMPRESS_TEXT: &str = "Compression level";
pub const RFB_COMPRESS_LONGTEXT: &str = "Transfer compression level from 0 (none) to 9 (max)";
pub const RFB_QUALITY_TEXT: &str = "Image quality";
pub const RFB_QUALITY_LONGTEXT: &str = "Image quality 1 to 9 (max)";

/// Human-readable RGB chroma labels (`rgb_chromas` in `vnc.c`).
pub const RGB_CHROMAS: [&str; 4] = ["32 bits", "24 bits", "16 bits", "8 bits"];

/// Chroma option values (`rgb_chromas_v` in `vnc.c`).
pub const RGB_CHROMAS_V: [&str; 4] = ["RV32", "RV24", "RV16", "RGB8"];

/// Default RFB TCP port (`5900`).
pub const DEFAULT_VNC_PORT: u16 = 5900;

/// Default RFB host when none is specified in the URL.
pub const DEFAULT_VNC_HOST: &str = "localhost";

/// Default frame refresh rate (`rfb-fps`).
pub const DEFAULT_RFB_FPS: f32 = 5.0;

/// Default transfer compression level (`0..=9`).
pub const DEFAULT_COMPRESS_LEVEL: i32 = 0;

/// Default image quality level (`1..=9`).
pub const DEFAULT_QUALITY_LEVEL: i32 = 9;

/// FourCC codes used by `vnc.c`.
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB16: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB8: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");

/// Minimal chroma geometry descriptor mirroring `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub codec: VlcFourcc,
    pub description: &'static str,
    pub pixel_bits: u8,
    pub pixel_size: u8,
    pub is_yuv: bool,
}

/// Resolves a chroma string (such as `"RV32"`, `"RV24"`, `"RV16"`, `"RGB8"`, `"RGB2"`)
/// into its `VlcFourcc` and `ChromaDescription`, rejecting YUV or unknown formats.
pub fn resolve_rgb_chroma(chroma: &str) -> VlcResult<ChromaDescription> {
    let norm = chroma.trim().to_ascii_uppercase();
    match norm.as_str() {
        "RV32" | "RGB32" | "BGRX" => Ok(ChromaDescription {
            codec: if norm == "BGRX" { VLC_CODEC_BGRX } else { VLC_CODEC_RGB32 },
            description: "32 bits RGB",
            pixel_bits: 24,
            pixel_size: 4,
            is_yuv: false,
        }),
        "RV24" | "RGB24" => Ok(ChromaDescription {
            codec: VLC_CODEC_RGB24,
            description: "24 bits RGB",
            pixel_bits: 24,
            pixel_size: 3,
            is_yuv: false,
        }),
        "RV16" | "RGB16" | "R56L" => Ok(ChromaDescription {
            codec: VLC_CODEC_RGB16,
            description: "16 bits RGB",
            pixel_bits: 16,
            pixel_size: 2,
            is_yuv: false,
        }),
        "RGB8" | "RGB2" | "BGR233" => Ok(ChromaDescription {
            codec: VLC_CODEC_RGB8,
            description: "8 bits RGB",
            pixel_bits: 8,
            pixel_size: 1,
            is_yuv: false,
        }),
        "I420" | "YV12" | "NV12" | "NV21" | "YUY2" | "UYVY" | "I422" | "I444" => {
            Err(VlcError::Generic("Only RGB chroma are supported".to_string()))
        }
        "" => Err(VlcError::Generic("Only RGB chroma are supported".to_string())),
        _ => Err(VlcError::Generic(format!(
            "Unable to get RGB chroma description for '{chroma}'"
        ))),
    }
}

/// Computes `vlc_tick_rate_duration(fps)` in VLC ticks (`CLOCK_FREQ / fps`).
pub fn vlc_tick_rate_duration(fps: f32) -> VlcTick {
    let effective_fps = if fps > 0.0 && fps.is_finite() {
        fps as f64
    } else {
        1.0
    };
    ((CLOCK_FREQ as f64) / effective_fps).round().max(1.0) as VlcTick
}

/// Parsed endpoint extracted from a VNC URL (`vlc_UrlParse` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedVncUrl {
    pub host: String,
    pub port: u16,
    pub location: String,
}

/// Parses a `vnc://` URL or `host[:port]` location string into host, port, and location.
pub fn parse_vnc_url(url: &str, location: Option<&str>) -> ParsedVncUrl {
    let loc = location
        .filter(|s| !s.is_empty())
        .unwrap_or(url)
        .to_string();

    let stripped = url
        .trim()
        .strip_prefix("vnc://")
        .or_else(|| url.trim().strip_prefix("rfb://"))
        .unwrap_or(url.trim());

    // Drop any path/query/fragment after the authority.
    let authority = stripped
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();

    // Strip optional userinfo (`user:pass@host:port`).
    let hostport = authority
        .rsplit_once('@')
        .map(|(_, hp)| hp)
        .unwrap_or(authority);

    let (raw_host, raw_port) = if let Some(rest) = hostport.strip_prefix('[') {
        if let Some((v6_host, after_bracket)) = rest.split_once(']') {
            let port_str = after_bracket.strip_prefix(':');
            (v6_host, port_str)
        } else {
            (hostport, None)
        }
    } else if let Some((h, p)) = hostport.rsplit_once(':') {
        if p.chars().all(|c| c.is_ascii_digit()) {
            (h, Some(p))
        } else {
            (hostport, None)
        }
    } else {
        (hostport, None)
    };

    let host = if raw_host.is_empty() {
        DEFAULT_VNC_HOST.to_string()
    } else {
        raw_host.to_string()
    };

    let port = raw_port
        .and_then(|p| p.parse::<u16>().ok())
        .filter(|&p| p > 0)
        .unwrap_or(DEFAULT_VNC_PORT);

    ParsedVncUrl {
        host,
        port,
        location: loc,
    }
}

/// RFB pixel format (`rfbPixelFormat` in `rfbclient.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RfbPixelFormat {
    pub bits_per_pixel: u8,
    pub depth: u8,
    pub big_endian: bool,
    pub true_colour: bool,
    pub red_max: u16,
    pub green_max: u16,
    pub blue_max: u16,
    pub red_shift: u8,
    pub green_shift: u8,
    pub blue_shift: u8,
}

/// RFB client application parameters (`rfbAppData`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RfbAppData {
    pub encodings_string: String,
    pub compress_level: i32,
    pub quality_level: i32,
    pub view_only: bool,
}

impl Default for RfbAppData {
    fn default() -> Self {
        Self {
            encodings_string: "tight ultra zlib hextile corre rre raw".to_string(),
            compress_level: DEFAULT_COMPRESS_LEVEL,
            quality_level: DEFAULT_QUALITY_LEVEL,
            view_only: true,
        }
    }
}

/// Credential type requested by `GetCredential` (`rfbCredentialType*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RfbCredentialType {
    X509,
    User,
    Unsupported(i32),
}

/// X.509 certificate credential payload.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RfbX509Credential {
    pub x509_ca_cert_file: Option<String>,
    pub x509_ca_crl_file: Option<String>,
    pub x509_client_cert_file: Option<String>,
    pub x509_client_key_file: Option<String>,
}

/// Username/password credential payload.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RfbUserCredential {
    pub username: Option<String>,
    pub password: Option<String>,
}

/// RFB authentication credential (`rfbCredential`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RfbCredential {
    X509(RfbX509Credential),
    User(RfbUserCredential),
}

/// Module configuration variables (`rfb-*` and `network-caching`).
#[derive(Debug, Clone, PartialEq)]
pub struct VncConfig {
    pub user: Option<String>,
    pub password: Option<String>,
    pub x509_ca: Option<String>,
    pub x509_crl: Option<String>,
    pub x509_client_cert: Option<String>,
    pub x509_client_key: Option<String>,
    pub fps: f32,
    pub chroma: String,
    pub compress_level: i32,
    pub quality_level: i32,
    pub network_caching_ms: i64,
    pub enable_client_logging: bool,
}

impl Default for VncConfig {
    fn default() -> Self {
        Self {
            user: None,
            password: None,
            x509_ca: None,
            x509_crl: None,
            x509_client_cert: None,
            x509_client_key: None,
            fps: DEFAULT_RFB_FPS,
            chroma: RGB_CHROMAS_V[0].to_string(),
            compress_level: DEFAULT_COMPRESS_LEVEL,
            quality_level: DEFAULT_QUALITY_LEVEL,
            network_caching_ms: 1000,
            enable_client_logging: true,
        }
    }
}

impl VncConfig {
    /// Clamps integer options to the ranges enforced by `vlc_module_begin()`.
    pub fn sanitized(mut self) -> Self {
        if self.fps <= 0.0 || !self.fps.is_finite() {
            self.fps = 1.0;
        }
        self.compress_level = self.compress_level.clamp(0, 9);
        self.quality_level = self.quality_level.clamp(1, 9);
        if self.network_caching_ms < 0 {
            self.network_caching_ms = 0;
        }
        self
    }
}

/// Elementary stream video format produced by `mallocFrameBufferHandler`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VncEsFormat {
    pub id: u64,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar: VlcRational,
}

/// Pure-Rust representation of `rfbClient` state managed by `vnc.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RfbClientState {
    pub width: u32,
    pub height: u32,
    pub format: RfbPixelFormat,
    pub app_data: RfbAppData,
    pub server_host: String,
    pub server_port: u16,
    pub can_handle_new_fb_size: bool,
    pub enable_logging: bool,
    pub bits_per_sample: u8,
    pub samples_per_pixel: u8,
    pub bytes_per_pixel: u8,
    pub connected: bool,
}

/// Demux control queries handled in `Control()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    CanPause,
    CanSeek,
    CanControlPace,
    CanControlRate,
    HasUnsupportedMeta,
    CanRecord,
    GetPtsDelay,
    GetTime { now: VlcTick },
    GetLength,
    GetFps,
    GetMeta,
}

/// Typed responses returned by `VncDemux::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
    Fps(f64),
    Meta(VlcMeta),
}

/// Frame and PCR emission returned by one demux iteration.
#[derive(Debug, Clone, PartialEq)]
pub struct VncEmittedFrame {
    pub pcr: VlcTick,
    pub es_id: u64,
    pub frame: VlcFrame,
}

/// Lifecycle state of the VNC demuxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxLifecycle {
    Running,
    Eof,
    Closed,
}

/// Outcome of polling the RFB connection for server messages.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WaitMessageStatus {
    TimedOut,
    MessageReady,
    Error,
}

/// Abstraction over `libvncclient` I/O operations (`rfbInitClient`, `WaitForMessage`,
/// `HandleRFBServerMessage`, `SetFormatAndEncodings`, `rfbClientCleanup`).
pub trait RfbTransport {
    fn init_client(&mut self, client: &mut RfbClientState) -> VlcResult<()>;
    fn set_format_and_encodings(&mut self, client: &RfbClientState) -> VlcResult<()>;
    fn wait_for_message(&mut self, client: &RfbClientState, timeout: VlcTick) -> WaitMessageStatus;
    fn handle_server_message(
        &mut self,
        client: &mut RfbClientState,
        framebuffer: &mut [u8],
    ) -> VlcResult<bool>;
    fn cleanup(&mut self, client: &mut RfbClientState);
}

/// Pure-Rust state machine corresponding to `demux_sys_t` + `demux_t` in `modules/access/vnc.c`.
#[derive(Debug, Clone)]
pub struct VncDemux {
    pub config: VncConfig,
    pub location: String,
    pub client: RfbClientState,
    pub framebuffer_size: usize,
    pub current_block: Option<VlcFrame>,
    pub fps: f32,
    pub frame_interval: VlcTick,
    pub start_time: VlcTick,
    pub next_frame_date: VlcTick,
    pub active_es: Option<VncEsFormat>,
    pub deleted_es_ids: Vec<u64>,
    next_es_id: u64,
    closing: Arc<AtomicBool>,
    pub lifecycle: DemuxLifecycle,
}

impl VncDemux {
    /// Ports `Open()` from `modules/access/vnc.c`: validates chroma & FPS,
    /// configures `RfbClientState`, parses URL, connects via `transport`,
    /// and initializes frame timing.
    pub fn open(
        url: &str,
        location: Option<&str>,
        config: VncConfig,
        now: VlcTick,
        transport: &mut impl RfbTransport,
    ) -> VlcResult<Self> {
        let config = config.sanitized();
        let fps = config.fps;
        let frame_interval = vlc_tick_rate_duration(fps);

        let chroma_desc = resolve_rgb_chroma(&config.chroma)?;
        if chroma_desc.is_yuv {
            return Err(VlcError::Generic("Only RGB chroma are supported".to_string()));
        }

        let bits_per_sample = chroma_desc.pixel_bits / 3;
        let samples_per_pixel = 3;
        let bytes_per_pixel = chroma_desc.pixel_size;

        let parsed = parse_vnc_url(url, location);

        let mut client = RfbClientState {
            width: 0,
            height: 0,
            format: RfbPixelFormat {
                bits_per_pixel: chroma_desc.pixel_size.saturating_mul(8),
                depth: chroma_desc.pixel_bits,
                big_endian: false,
                true_colour: true,
                ..RfbPixelFormat::default()
            },
            app_data: RfbAppData {
                encodings_string: "tight ultra zlib hextile corre rre raw".to_string(),
                compress_level: config.compress_level,
                quality_level: config.quality_level,
                view_only: true,
            },
            server_host: parsed.host,
            server_port: parsed.port,
            can_handle_new_fb_size: true,
            enable_logging: config.enable_client_logging,
            bits_per_sample,
            samples_per_pixel,
            bytes_per_pixel,
            connected: false,
        };

        transport.init_client(&mut client).map_err(|err| {
            VlcError::Generic(format!("can't connect to RFB server: {err}"))
        })?;
        client.connected = true;

        let mut demux = Self {
            config,
            location: parsed.location,
            client,
            framebuffer_size: 0,
            current_block: None,
            fps,
            frame_interval,
            start_time: now,
            next_frame_date: now.saturating_add(frame_interval),
            active_es: None,
            deleted_es_ids: Vec::new(),
            next_es_id: 1,
            closing: Arc::new(AtomicBool::new(false)),
            lifecycle: DemuxLifecycle::Running,
        };

        if demux.client.width > 0 && demux.client.height > 0 {
            demux.malloc_frame_buffer(
                demux.client.width,
                demux.client.height,
                transport,
            )?;
        }

        Ok(demux)
    }

    /// Ports `mallocFrameBufferHandler()` from `modules/access/vnc.c`:
    /// handles resolution changes, negotiates LE true-colour RFB pixel format,
    /// checks overflow, allocates/resizes the framebuffer block, pushes encodings,
    /// and declares the new video ES.
    pub fn malloc_frame_buffer(
        &mut self,
        width: u32,
        height: u32,
        transport: &mut impl RfbTransport,
    ) -> VlcResult<VncEsFormat> {
        if let Some(old_es) = self.active_es.take() {
            self.deleted_es_ids.push(old_es.id);
        }

        if width > u16::MAX as u32 || height > u16::MAX as u32 {
            return Err(VlcError::InvalidArg(format!(
                "VNC framebuffer dimensions {width}x{height} exceed 16-bit limit"
            )));
        }

        self.client.width = width;
        self.client.height = height;

        let chroma = if self.client.format.depth <= 8
            && !self.client.app_data.encodings_string.contains("tight")
        {
            VLC_CODEC_BGR233
        } else if self.client.format.depth <= 16 {
            VLC_CODEC_RGB565LE
        } else {
            VLC_CODEC_BGRX
        };

        // Little-endian true-colour pixel layout expected by VLC decoders.
        self.client.format.big_endian = false;
        self.client.format.true_colour = true;

        if chroma == VLC_CODEC_BGR233 {
            self.client.format.depth = 8;
            self.client.format.bits_per_pixel = 8;
            self.client.format.red_shift = 0;
            self.client.format.green_shift = 3;
            self.client.format.blue_shift = 6;
            self.client.format.red_max = 0x7;
            self.client.format.green_max = 0x7;
            self.client.format.blue_max = 0x3;
        } else if chroma == VLC_CODEC_RGB565LE {
            self.client.format.depth = 16;
            self.client.format.bits_per_pixel = 16;
            self.client.format.red_shift = 11;
            self.client.format.green_shift = 5;
            self.client.format.blue_shift = 0;
            self.client.format.red_max = 0x1f;
            self.client.format.green_max = 0x3f;
            self.client.format.blue_max = 0x1f;
        } else {
            self.client.format.depth = 24;
            self.client.format.bits_per_pixel = 32;
            self.client.format.red_shift = 16;
            self.client.format.green_shift = 8;
            self.client.format.blue_shift = 0;
            self.client.format.red_max = 0xff;
            self.client.format.green_max = 0xff;
            self.client.format.blue_max = 0xff;
        }

        let bytes_per_pixel = (self.client.format.bits_per_pixel / 8) as usize;
        let row_bytes = (height as usize)
            .checked_mul(bytes_per_pixel)
            .ok_or_else(|| VlcError::Generic("VNC framebuffersize overflow".to_string()))?;
        let fb_size = (width as usize)
            .checked_mul(row_bytes)
            .ok_or_else(|| VlcError::Generic("VNC framebuffersize overflow".to_string()))?;

        self.framebuffer_size = fb_size;

        match &mut self.current_block {
            Some(block) => {
                block.data.resize(fb_size, 0);
            }
            None => {
                self.current_block = Some(VlcFrame::new(vec![0u8; fb_size]));
            }
        }

        transport.set_format_and_encodings(&self.client)?;

        let es_id = self.next_es_id;
        self.next_es_id = self.next_es_id.saturating_add(1);

        let es_format = VncEsFormat {
            id: es_id,
            category: EsCategory::Video,
            codec: chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            frame_rate_base: 1000,
            frame_rate: (1000.0 * self.fps) as u32,
            sar: VlcRational::new(1, 1),
        };
        self.active_es = Some(es_format.clone());

        Ok(es_format)
    }

    /// Ports `getPasswordHandler()`.
    pub fn get_password(&self) -> Option<String> {
        self.config.password.clone()
    }

    /// Ports `getCredentialHandler()`.
    pub fn get_credential(&self, cred_type: RfbCredentialType) -> VlcResult<RfbCredential> {
        match cred_type {
            RfbCredentialType::X509 => Ok(RfbCredential::X509(RfbX509Credential {
                x509_ca_cert_file: self.config.x509_ca.clone(),
                x509_ca_crl_file: self.config.x509_crl.clone(),
                x509_client_cert_file: self.config.x509_client_cert.clone(),
                x509_client_key_file: self.config.x509_client_key.clone(),
            })),
            RfbCredentialType::User => Ok(RfbCredential::User(RfbUserCredential {
                username: self.config.user.clone(),
                password: self.config.password.clone(),
            })),
            RfbCredentialType::Unsupported(code) => Err(VlcError::Unsupported(format!(
                "Unsupported RFB credential type {code}"
            ))),
        }
    }

    /// Ports `Control()` from `modules/access/vnc.c`.
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanPause
            | DemuxQuery::CanSeek
            | DemuxQuery::CanControlPace
            | DemuxQuery::CanControlRate
            | DemuxQuery::HasUnsupportedMeta => Ok(DemuxControlValue::Bool(false)),
            DemuxQuery::CanRecord => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::GetPtsDelay => Ok(DemuxControlValue::Tick(vlc_tick_from_ms(
                self.config.network_caching_ms,
            ))),
            DemuxQuery::GetTime { now } => {
                Ok(DemuxControlValue::Tick(now.saturating_sub(self.start_time)))
            }
            DemuxQuery::GetLength => Ok(DemuxControlValue::Tick(0)),
            DemuxQuery::GetFps => Ok(DemuxControlValue::Fps(self.fps as f64)),
            DemuxQuery::GetMeta => {
                let mut meta = VlcMeta::new();
                meta.set("Title", self.location.clone());
                Ok(DemuxControlValue::Meta(meta))
            }
        }
    }

    /// Signals the demux loop to stop cleanly (`vlc_sem_post(&p_sys->closing)`).
    pub fn signal_close(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }

    /// Returns true if `signal_close()` has been called.
    pub fn is_closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    /// Executes a single iteration of `DemuxThread()`.
    ///
    /// Returns `Ok(Some(emitted))` when a frame was read and dispatched to the
    /// active elementary stream, `Ok(None)` when no update was ready or the demuxer
    /// is closing/at EOF, or `Err(...)` if transport message handling failed.
    pub fn step_demux(
        &mut self,
        transport: &mut impl RfbTransport,
        now: VlcTick,
    ) -> VlcResult<Option<VncEmittedFrame>> {
        if self.lifecycle != DemuxLifecycle::Running || self.is_closing() {
            return Ok(None);
        }

        let wait_status = transport.wait_for_message(&self.client, self.frame_interval);
        if self.is_closing() {
            self.lifecycle = DemuxLifecycle::Closed;
            return Ok(None);
        }

        self.next_frame_date = self.next_frame_date.saturating_add(self.frame_interval);

        if wait_status != WaitMessageStatus::MessageReady {
            return Ok(None);
        }

        let mut block = match self.current_block.take() {
            Some(b) => b,
            None => VlcFrame::new(vec![0u8; self.framebuffer_size]),
        };

        let ok = transport.handle_server_message(&mut self.client, &mut block.data)?;
        if !ok {
            if let Some(old_es) = self.active_es.take() {
                self.deleted_es_ids.push(old_es.id);
            }
            self.lifecycle = DemuxLifecycle::Eof;
            return Ok(None);
        }

        let next_block = block.clone();
        block.dts = now;
        block.pts = now;

        let emitted = if let Some(es) = &self.active_es {
            Some(VncEmittedFrame {
                pcr: now,
                es_id: es.id,
                frame: block,
            })
        } else {
            None
        };

        self.current_block = Some(next_block);
        Ok(emitted)
    }

    /// Ports `Close()` from `modules/access/vnc.c`.
    pub fn close(&mut self, transport: &mut impl RfbTransport) {
        self.signal_close();
        if let Some(old_es) = self.active_es.take() {
            self.deleted_es_ids.push(old_es.id);
        }
        transport.cleanup(&mut self.client);
        self.client.connected = false;
        self.current_block = None;
        self.lifecycle = DemuxLifecycle::Closed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTransport {
        initial_width: u32,
        initial_height: u32,
        wait_status: WaitMessageStatus,
        handle_result: bool,
        fill_byte: u8,
        encodings_updates: usize,
        cleaned_up: bool,
    }

    impl MockTransport {
        fn new(width: u32, height: u32) -> Self {
            Self {
                initial_width: width,
                initial_height: height,
                wait_status: WaitMessageStatus::MessageReady,
                handle_result: true,
                fill_byte: 0x5A,
                encodings_updates: 0,
                cleaned_up: false,
            }
        }
    }

    impl RfbTransport for MockTransport {
        fn init_client(&mut self, client: &mut RfbClientState) -> VlcResult<()> {
            client.width = self.initial_width;
            client.height = self.initial_height;
            Ok(())
        }

        fn set_format_and_encodings(&mut self, _client: &RfbClientState) -> VlcResult<()> {
            self.encodings_updates += 1;
            Ok(())
        }

        fn wait_for_message(
            &mut self,
            _client: &RfbClientState,
            _timeout: VlcTick,
        ) -> WaitMessageStatus {
            self.wait_status
        }

        fn handle_server_message(
            &mut self,
            _client: &mut RfbClientState,
            framebuffer: &mut [u8],
        ) -> VlcResult<bool> {
            if !self.handle_result {
                return Ok(false);
            }
            framebuffer.fill(self.fill_byte);
            Ok(true)
        }

        fn cleanup(&mut self, client: &mut RfbClientState) {
            client.connected = false;
            self.cleaned_up = true;
        }
    }

    #[test]
    fn url_parsing_handles_defaults_and_ports() {
        let p1 = parse_vnc_url("vnc://192.168.1.10:5901/screen", None);
        assert_eq!(p1.host, "192.168.1.10");
        assert_eq!(p1.port, 5901);
        assert_eq!(p1.location, "vnc://192.168.1.10:5901/screen");

        let p2 = parse_vnc_url("vnc://", Some("vnc://"));
        assert_eq!(p2.host, DEFAULT_VNC_HOST);
        assert_eq!(p2.port, DEFAULT_VNC_PORT);

        let p3 = parse_vnc_url("vnc://[::1]:5905", None);
        assert_eq!(p3.host, "::1");
        assert_eq!(p3.port, 5905);
    }

    #[test]
    fn chroma_resolution_rejects_yuv_and_unknown() {
        let rv32 = resolve_rgb_chroma("RV32").expect("RV32 should resolve");
        assert_eq!(rv32.pixel_size, 4);
        assert!(!rv32.is_yuv);

        let yuv = resolve_rgb_chroma("I420").unwrap_err();
        assert_eq!(
            yuv,
            VlcError::Generic("Only RGB chroma are supported".to_string())
        );
    }

    #[test]
    fn open_control_and_step_demux_lifecycle() {
        let mut transport = MockTransport::new(4, 2);
        let config = VncConfig {
            user: Some("alice".to_string()),
            password: Some("secret".to_string()),
            fps: 10.0,
            chroma: "RV32".to_string(),
            network_caching_ms: 250,
            ..VncConfig::default()
        };

        let mut demux = VncDemux::open(
            "vnc://display.local:5902",
            Some("display.local:5902"),
            config,
            1_000_000,
            &mut transport,
        )
        .expect("open should succeed");

        assert_eq!(demux.framebuffer_size, 4 * 2 * 4);
        assert_eq!(demux.client.format.bits_per_pixel, 32);
        assert_eq!(demux.client.format.red_shift, 16);
        assert_eq!(transport.encodings_updates, 1);

        assert_eq!(
            demux.control(DemuxQuery::CanRecord).unwrap(),
            DemuxControlValue::Bool(true)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanPause).unwrap(),
            DemuxControlValue::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlValue::Tick(vlc_tick_from_ms(250))
        );
        assert_eq!(
            demux.control(DemuxQuery::GetTime { now: 1_500_000 }).unwrap(),
            DemuxControlValue::Tick(500_000)
        );

        let emitted = demux
            .step_demux(&mut transport, 1_100_000)
            .expect("step_demux should succeed")
            .expect("frame should be emitted");
        assert_eq!(emitted.pcr, 1_100_000);
        assert_eq!(emitted.frame.pts, 1_100_000);
        assert_eq!(emitted.frame.data.len(), 32);
        assert!(emitted.frame.data.iter().all(|&b| b == 0x5A));

        transport.handle_result = false;
        let eof_frame = demux.step_demux(&mut transport, 1_200_000).unwrap();
        assert!(eof_frame.is_none());
        assert_eq!(demux.lifecycle, DemuxLifecycle::Eof);
        assert!(demux.active_es.is_none());

        demux.close(&mut transport);
        assert_eq!(demux.lifecycle, DemuxLifecycle::Closed);
        assert!(transport.cleaned_up);
    }

    #[test]
    fn malloc_framebuffer_handles_8bpp_without_tight_and_credentials() {
        let mut transport = MockTransport::new(0, 0);
        let config = VncConfig {
            user: Some("bob".to_string()),
            password: Some("pw".to_string()),
            x509_ca: Some("/ca.pem".to_string()),
            chroma: "RGB8".to_string(),
            ..VncConfig::default()
        };

        let mut demux = VncDemux::open("vnc://localhost", None, config, 100, &mut transport)
            .expect("open should succeed");
        demux.client.app_data.encodings_string = "raw".to_string();

        let es = demux
            .malloc_frame_buffer(16, 8, &mut transport)
            .expect("8bpp framebuffer allocation should succeed");
        assert_eq!(es.codec, VLC_CODEC_BGR233);
        assert_eq!(demux.client.format.bits_per_pixel, 8);
        assert_eq!(demux.framebuffer_size, 16 * 8);

        let cred = demux.get_credential(RfbCredentialType::X509).unwrap();
        match cred {
            RfbCredential::X509(x) => assert_eq!(x.x509_ca_cert_file.as_deref(), Some("/ca.pem")),
            _ => panic!("expected X509 credential"),
        }
        assert!(demux.get_credential(RfbCredentialType::Unsupported(99)).is_err());
    }
}
