//! Pure-Rust port of `videolan/vlc` `modules/access/decklink.cpp`
//! (Blackmagic DeckLink SDI input module).
//!
//! Upstream provenance:
//! - Source file: `modules/access/decklink.cpp` (with inline SDI/VANC helpers from
//!   `modules/access/sdi.h` / `modules/access/sdi.c` and `modules/access/vlc_decklink.h`).
//! - Copyright (C) 2010 Steinar H. Gunderson
//! - Copyright (C) 2012-2014 Rafaël Carré
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Module metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "DeckLink";
pub const MODULE_DESCRIPTION: &str = "Blackmagic DeckLink SDI input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SHORTCUT: &str = "decklink";
pub const MODULE_PRIORITY: i32 = 0;

/// Module option keys.
pub const OPT_CARD_INDEX: &str = "decklink-card-index";
pub const OPT_MODE: &str = "decklink-mode";
pub const OPT_AUDIO_CONNECTION: &str = "decklink-audio-connection";
pub const OPT_AUDIO_RATE: &str = "decklink-audio-rate";
pub const OPT_AUDIO_CHANNELS: &str = "decklink-audio-channels";
pub const OPT_VIDEO_CONNECTION: &str = "decklink-video-connection";
pub const OPT_ASPECT_RATIO: &str = "decklink-aspect-ratio";
pub const OPT_TENBITS: &str = "decklink-tenbits";
pub const OPT_LIVE_CACHING: &str = "live-caching";

/// Default module option values.
pub const DEFAULT_CARD_INDEX: i32 = 0;
pub const DEFAULT_AUDIO_RATE: u32 = 48_000;
pub const DEFAULT_AUDIO_CHANNELS: u32 = 2;
pub const DEFAULT_TENBITS: bool = false;
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Valid video connection option strings and human-readable labels.
pub const VIDEO_CONNECTIONS: &[&str] = &[
    "sdi",
    "hdmi",
    "opticalsdi",
    "component",
    "composite",
    "svideo",
];
pub const VIDEO_CONNECTIONS_TEXT: &[&str] = &[
    "SDI",
    "HDMI",
    "Optical SDI",
    "Component",
    "Composite",
    "S-Video",
];

/// Valid audio connection option strings and human-readable labels.
pub const AUDIO_CONNECTIONS: &[&str] = &["embedded", "aesebu", "analog"];
pub const AUDIO_CONNECTIONS_TEXT: &[&str] = &["Embedded", "AES/EBU", "Analog"];

/// VLC FourCC codecs used by the DeckLink access demuxer.
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");

/// VLC block/frame flags used by DeckLink frame emission.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x0400;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x0800;

/// VLC audio physical channel bitmasks matching `AOUT_CHANS_STEREO` / `AOUT_CHANS_7_1`.
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0010;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0020;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0040;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0080;
pub const AOUT_CHAN_CENTER: u32 = 0x0100;
pub const AOUT_CHAN_LFE: u32 = 0x1000;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_STEREO
    | AOUT_CHAN_MIDDLELEFT
    | AOUT_CHAN_MIDDLERIGHT
    | AOUT_CHAN_REARLEFT
    | AOUT_CHAN_REARRIGHT
    | AOUT_CHAN_CENTER
    | AOUT_CHAN_LFE;

/// Blackmagic DeckLink audio connection (`BMDAudioConnection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum BmdAudioConnection {
    Embedded = 1 << 0,
    AesEbu = 1 << 1,
    Analog = 1 << 2,
}

impl BmdAudioConnection {
    /// Parses `"embedded"`, `"aesebu"`, or `"analog"`.
    pub fn from_opt(s: &str) -> VlcResult<Self> {
        match s {
            "embedded" => Ok(Self::Embedded),
            "aesebu" => Ok(Self::AesEbu),
            "analog" => Ok(Self::Analog),
            _ => Err(VlcError::InvalidArg(format!(
                "Invalid audio-connection: `{s}' specified"
            ))),
        }
    }
}

/// Blackmagic DeckLink video connection (`BMDVideoConnection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum BmdVideoConnection {
    Sdi = 1 << 0,
    Hdmi = 1 << 1,
    OpticalSdi = 1 << 2,
    Component = 1 << 3,
    Composite = 1 << 4,
    SVideo = 1 << 5,
}

impl BmdVideoConnection {
    /// Parses `"sdi"`, `"hdmi"`, `"opticalsdi"`, `"component"`, `"composite"`, or `"svideo"`.
    pub fn from_opt(s: &str) -> VlcResult<Self> {
        match s {
            "sdi" => Ok(Self::Sdi),
            "hdmi" => Ok(Self::Hdmi),
            "opticalsdi" => Ok(Self::OpticalSdi),
            "component" => Ok(Self::Component),
            "composite" => Ok(Self::Composite),
            "svideo" => Ok(Self::SVideo),
            _ => Err(VlcError::InvalidArg(format!(
                "Invalid video-connection: `{s}' specified"
            ))),
        }
    }
}

/// Blackmagic DeckLink field dominance (`BMDFieldDominance`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BmdFieldDominance {
    #[default]
    UnknownFieldDominance,
    LowerFieldFirst,
    UpperFieldFirst,
    ProgressiveFrame,
    ProgressiveSegmentedFrame,
}

/// Maps `BMDFieldDominance` to the human-readable log suffix (`FieldDominanceStr`).
pub const fn field_dominance_str(dom: BmdFieldDominance) -> &'static str {
    match dom {
        BmdFieldDominance::ProgressiveFrame => "",
        BmdFieldDominance::ProgressiveSegmentedFrame => ", segmented",
        BmdFieldDominance::LowerFieldFirst => ", interlaced [BFF]",
        BmdFieldDominance::UpperFieldFirst => ", interlaced [TFF]",
        BmdFieldDominance::UnknownFieldDominance => ", unknown field dominance",
    }
}

/// Maps `BMDFieldDominance` to VLC `block_t` field flags (`FieldDominanceBlockFlag`).
pub const fn field_dominance_block_flag(dom: BmdFieldDominance) -> u32 {
    match dom {
        BmdFieldDominance::LowerFieldFirst => BLOCK_FLAG_BOTTOM_FIELD_FIRST,
        BmdFieldDominance::UpperFieldFirst => BLOCK_FLAG_TOP_FIELD_FIRST,
        BmdFieldDominance::ProgressiveFrame
        | BmdFieldDominance::ProgressiveSegmentedFrame
        | BmdFieldDominance::UnknownFieldDominance => 0,
    }
}

/// Blackmagic DeckLink detected input format flags (`BMDDetectedVideoInputFormatFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdDetectedVideoInputFormatFlags {
    YCbCr422,
    Rgb444,
    Unsupported(u32),
}

/// Blackmagic DeckLink pixel format (`BMDPixelFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdPixelFormat {
    Format8BitYuv,
    Format10BitYuv,
    Format8BitArgb,
}

/// Blackmagic DeckLink video input flags (`BMDVideoInputFlags`).
pub type BmdVideoInputFlags = u32;
pub const BMD_VIDEO_INPUT_FLAG_DEFAULT: BmdVideoInputFlags = 0;
pub const BMD_VIDEO_INPUT_ENABLE_FORMAT_DETECTION: BmdVideoInputFlags = 1 << 0;

/// Blackmagic DeckLink format changed events (`BMDVideoInputFormatChangedEvents`).
pub type BmdVideoInputFormatChangedEvents = u32;
pub const BMD_VIDEO_INPUT_DISPLAY_MODE_CHANGED: BmdVideoInputFormatChangedEvents = 1 << 0;

/// Blackmagic DeckLink frame flags (`BMDFrameFlags`).
pub const BMD_FRAME_HAS_NO_INPUT_SOURCE: u32 = 1 << 31;

/// Blackmagic DeckLink audio sample type (`BMDAudioSampleType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdAudioSampleType {
    Bit16Integer = 16,
    Bit32Integer = 32,
}

/// Blackmagic DeckLink display mode FourCC identifier (`BMDDisplayMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BmdDisplayMode(pub u32);

impl BmdDisplayMode {
    /// Default fallback mode enabled when autodetection is active (`bmdModeHD1080p2997`).
    pub const HD_1080P_2997: Self = Self::from_fourcc_bytes(*b"Hp29");
    pub const NTSC: Self = Self::from_fourcc_bytes(*b"ntsc");
    pub const PAL: Self = Self::from_fourcc_bytes(*b"pal ");

    /// Builds a big-endian DeckLink mode ID matching `GetDWBE(mode)`.
    pub const fn from_fourcc_bytes(bytes: [u8; 4]) -> Self {
        Self(u32::from_be_bytes(bytes))
    }

    /// Returns the 4-byte representation matching the DeckLink mode tag.
    pub const fn to_fourcc_bytes(self) -> [u8; 4] {
        self.0.to_be_bytes()
    }

    /// Parses a 3- or 4-character mode string (`"pal"` -> `"pal "`, `"ntsc"` -> `"ntsc"`).
    pub fn parse_mode_str(mode: &str) -> VlcResult<Self> {
        let bytes = mode.as_bytes();
        if bytes.len() < 3 || bytes.len() > 4 {
            return Err(VlcError::InvalidArg(format!("Invalid mode: '{mode}'")));
        }
        let mut buf = [b' '; 4];
        buf[..bytes.len()].copy_from_slice(bytes);
        Ok(Self::from_fourcc_bytes(buf))
    }
}

impl std::fmt::Display for BmdDisplayMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for b in self.to_fourcc_bytes() {
            let ch = if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '?'
            };
            write!(f, "{ch}")?;
        }
        Ok(())
    }
}

/// Metadata describing an available `IDeckLinkDisplayMode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BmdDisplayModeInfo {
    pub display_mode: BmdDisplayMode,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub frame_duration: i64,
    pub time_scale: i64,
    pub field_dominance: BmdFieldDominance,
}

impl BmdDisplayModeInfo {
    /// Returns the mode's nominal frame rate in frames per second.
    pub fn fps(&self) -> f64 {
        if self.frame_duration <= 0 {
            0.0
        } else {
            self.time_scale as f64 / self.frame_duration as f64
        }
    }
}

/// Video format description matching VLC's `video_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Audio format description matching VLC's `audio_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub channels: u32,
    pub physical_channels: u32,
    pub rate: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
}

/// Elementary stream format matching VLC's `es_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u64,
    pub description: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl EsFormat {
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }
}

/// Opaque handle to a registered elementary stream (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsId(pub usize);

/// Abstract elementary stream output and diagnostic logger (`demux_t::out` + `msg_*`).
pub trait DeckLinkEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> EsId;
    fn del_es(&mut self, id: EsId);
    fn send_frame(&mut self, id: EsId, frame: VlcFrame);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn log_debug(&mut self, msg: &str);
    fn log_warn(&mut self, msg: &str);
    fn log_error(&mut self, msg: &str);
}

/// In-memory `DeckLinkEsOut` recorder useful for headless pipelines and testing.
#[derive(Debug, Default)]
pub struct RecordingEsOut {
    next_id: usize,
    pub streams: Vec<(EsId, EsFormat)>,
    pub deleted_streams: Vec<EsId>,
    pub sent_frames: Vec<(EsId, VlcFrame)>,
    pub pcrs: Vec<VlcTick>,
    pub logs: Vec<(LogLevel, String)>,
}

/// Log severity levels for `RecordingEsOut`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

impl DeckLinkEsOut for RecordingEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> EsId {
        let id = EsId(self.next_id);
        self.next_id += 1;
        self.streams.push((id, fmt.clone()));
        id
    }

    fn del_es(&mut self, id: EsId) {
        self.deleted_streams.push(id);
    }

    fn send_frame(&mut self, id: EsId, frame: VlcFrame) {
        self.sent_frames.push((id, frame));
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn log_debug(&mut self, msg: &str) {
        self.logs.push((LogLevel::Debug, msg.to_string()));
    }

    fn log_warn(&mut self, msg: &str) {
        self.logs.push((LogLevel::Warn, msg.to_string()));
    }

    fn log_error(&mut self, msg: &str) {
        self.logs.push((LogLevel::Error, msg.to_string()));
    }
}

/// Captured video frame passed into `VideoInputFrameArrived`.
#[derive(Debug, Clone)]
pub struct DeckLinkVideoFrame<'a> {
    pub width: u32,
    pub height: u32,
    pub row_bytes: usize,
    pub flags: u32,
    pub stream_time: VlcTick,
    pub frame_duration: VlcTick,
    pub bytes: &'a [u8],
    /// Vertical blanking lines indexed by line number (1..=20) in raw v210 bytes.
    pub vanc_lines: &'a [(usize, &'a [u8])],
}

/// Captured audio packet passed into `VideoInputFrameArrived`.
#[derive(Debug, Clone)]
pub struct DeckLinkAudioPacket<'a> {
    pub sample_frame_count: usize,
    pub packet_time: VlcTick,
    pub bytes: &'a [u8],
}

/// Hardware abstraction for a DeckLink card (`IDeckLink` + `IDeckLinkInput` +
/// `IDeckLinkConfiguration` + `IDeckLinkProfileAttributes`).
pub trait DeckLinkCard {
    fn model_name(&self) -> VlcResult<String>;
    fn supports_input_format_detection(&self) -> VlcResult<bool>;
    fn display_modes(&self) -> VlcResult<Vec<BmdDisplayModeInfo>>;
    fn set_video_input_connection(&mut self, conn: BmdVideoConnection) -> VlcResult<()>;
    fn set_audio_input_connection(&mut self, conn: BmdAudioConnection) -> VlcResult<()>;
    fn enable_video_input(
        &mut self,
        mode: BmdDisplayMode,
        pixel_format: BmdPixelFormat,
        flags: BmdVideoInputFlags,
    ) -> VlcResult<()>;
    fn enable_audio_input(
        &mut self,
        sample_rate: u32,
        sample_type: BmdAudioSampleType,
        channels: u32,
    ) -> VlcResult<()>;
    fn start_streams(&mut self) -> VlcResult<()>;
    fn pause_streams(&mut self) -> VlcResult<()>;
    fn flush_streams(&mut self) -> VlcResult<()>;
    fn stop_streams(&mut self) -> VlcResult<()>;
}

/// User configuration options for opening a DeckLink access demuxer.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DeckLinkConfig {
    pub card_index: i32,
    pub mode: Option<String>,
    pub audio_connection: Option<String>,
    pub audio_rate: u32,
    pub audio_channels: u32,
    pub video_connection: Option<String>,
    pub aspect_ratio: Option<VlcRational>,
    pub tenbits: bool,
    pub live_caching_ms: i64,
}

impl Default for DeckLinkConfig {
    fn default() -> Self {
        Self {
            card_index: DEFAULT_CARD_INDEX,
            mode: None,
            audio_connection: None,
            audio_rate: DEFAULT_AUDIO_RATE,
            audio_channels: DEFAULT_AUDIO_CHANNELS,
            video_connection: None,
            aspect_ratio: None,
            tenbits: DEFAULT_TENBITS,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
        }
    }
}

/// Parses an aspect ratio string like `"16:9"` or `"4:3"` into `VlcRational`.
pub fn parse_aspect_ratio(s: &str) -> VlcResult<VlcRational> {
    let trimmed = s.trim();
    let (num_str, den_str) = trimmed
        .split_once(':')
        .or_else(|| trimmed.split_once('/'))
        .ok_or_else(|| VlcError::InvalidArg(format!("Invalid aspect ratio: '{s}'")))?;
    let num: u32 = num_str
        .trim()
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("Invalid aspect ratio numerator: '{s}'")))?;
    let den: u32 = den_str
        .trim()
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("Invalid aspect ratio denominator: '{s}'")))?;
    if num == 0 || den == 0 {
        return Err(VlcError::InvalidArg(format!(
            "Aspect ratio numerator and denominator must be non-zero: '{s}'"
        )));
    }
    Ok(VlcRational::new(num, den))
}

/// Demux control queries handled by `Control()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    CanPause,
    CanSeek,
    CanControlPace,
    GetPtsDelay,
    GetTime,
}

/// Result of a `Control()` query.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlResponse {
    Bool(bool),
    Tick(VlcTick),
}

/// Reference-counted capture callback delegate mirroring `DeckLinkCaptureDelegate`.
#[derive(Debug, Clone)]
pub struct DeckLinkCaptureDelegate {
    ref_count: Arc<AtomicUsize>,
}

impl DeckLinkCaptureDelegate {
    pub fn new() -> Self {
        Self {
            ref_count: Arc::new(AtomicUsize::new(1)),
        }
    }

    pub fn add_ref(&self) -> usize {
        self.ref_count.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn release(&self) -> usize {
        self.ref_count
            .fetch_update(Ordering::Release, Ordering::Relaxed, |c| Some(c.saturating_sub(1)))
            .map(|prev| prev.saturating_sub(1))
            .unwrap_or(0)
    }

    pub fn ref_count(&self) -> usize {
        self.ref_count.load(Ordering::Acquire)
    }
}

impl Default for DeckLinkCaptureDelegate {
    fn default() -> Self {
        Self::new()
    }
}

/// Internal state corresponding to `struct demux_sys_t`.
#[derive(Debug)]
pub struct DeckLinkSys {
    pub autodetect: bool,
    pub video_es: Option<EsId>,
    pub video_fmt: EsFormat,
    pub audio_es: [Option<EsId>; 8],
    pub cc_es: Option<EsId>,
    pub pts_lock: Mutex<VlcTick>,
    pub dominance_flags: u32,
    pub channels: u32,
    pub audio_streams: usize,
    pub tenbits: bool,
    pub live_caching_ms: i64,
    pub aspect_ratio: Option<VlcRational>,
    pub delegate: DeckLinkCaptureDelegate,
    pub streaming: bool,
}

impl DeckLinkSys {
    fn new(config: &DeckLinkConfig) -> Self {
        Self {
            autodetect: false,
            video_es: None,
            video_fmt: EsFormat::default(),
            audio_es: [None; 8],
            cc_es: None,
            pts_lock: Mutex::new(VLC_TICK_INVALID),
            dominance_flags: 0,
            channels: 0,
            audio_streams: 0,
            tenbits: config.tenbits,
            live_caching_ms: config.live_caching_ms,
            aspect_ratio: config.aspect_ratio,
            delegate: DeckLinkCaptureDelegate::new(),
            streaming: false,
        }
    }

    fn update_last_pts(&self, pts: VlcTick) {
        if let Ok(mut guard) = self.pts_lock.lock() {
            if pts > *guard {
                *guard = pts;
            }
        }
    }

    fn last_pts(&self) -> VlcTick {
        self.pts_lock.lock().map(|g| *g).unwrap_or(VLC_TICK_INVALID)
    }
}

/// Populates `sys.video_fmt` and `sys.dominance_flags` from a DeckLink display mode
/// (`GetModeSettings`).
pub fn get_mode_settings(
    sys: &mut DeckLinkSys,
    mode: &BmdDisplayModeInfo,
    fmt_flags: BmdDetectedVideoInputFormatFlags,
    sink: &mut impl DeckLinkEsOut,
) -> VlcResult<()> {
    let (frame_duration, time_scale) = if mode.frame_duration > 0 && mode.time_scale > 0 {
        (mode.frame_duration as u32, mode.time_scale as u32)
    } else {
        (1, 0)
    };

    let chroma = match fmt_flags {
        BmdDetectedVideoInputFormatFlags::YCbCr422 => {
            if sys.tenbits {
                VLC_CODEC_I422_10L
            } else {
                VLC_CODEC_UYVY
            }
        }
        BmdDetectedVideoInputFormatFlags::Rgb444 => VLC_CODEC_ARGB,
        BmdDetectedVideoInputFormatFlags::Unsupported(_) => {
            sink.log_error("Unsupported input format");
            return Err(VlcError::Unsupported(
                "Unsupported input format".to_string(),
            ));
        }
    };

    let mut fmt = EsFormat::init(EsCategory::Video, chroma);
    fmt.video.chroma = chroma;
    fmt.video.width = mode.width;
    fmt.video.height = mode.height;
    fmt.video.sar_num = 1;
    fmt.video.sar_den = 1;
    fmt.video.frame_rate = time_scale;
    fmt.video.frame_rate_base = frame_duration;
    fmt.bitrate = (mode.width as u64)
        .saturating_mul(mode.height as u64)
        .saturating_mul(time_scale as u64)
        .saturating_mul(2 * 8);

    if let Some(ar) = sys.aspect_ratio {
        if ar.num > 0 && ar.den > 0 {
            fmt.video.sar_num = ar.num.saturating_mul(fmt.video.height);
            fmt.video.sar_den = ar.den.saturating_mul(fmt.video.width);
        }
    }

    sys.video_fmt = fmt;
    sys.dominance_flags = field_dominance_block_flag(mode.field_dominance);
    Ok(())
}

/// Active Blackmagic DeckLink capture demuxer wrapping `DeckLinkCard` and `DeckLinkSys`.
pub struct DeckLinkDemux<C: DeckLinkCard> {
    pub card: C,
    pub sys: DeckLinkSys,
}

impl<C: DeckLinkCard> DeckLinkDemux<C> {
    /// Opens and configures a DeckLink capture card (`Open()`).
    pub fn open(
        cards: Vec<C>,
        config: &DeckLinkConfig,
        sink: &mut impl DeckLinkEsOut,
    ) -> VlcResult<Self> {
        if config.card_index < 0 {
            let msg = format!("Invalid card index {}", config.card_index);
            sink.log_error(&msg);
            return Err(VlcError::InvalidArg(msg));
        }

        let card_idx = config.card_index as usize;
        let mut card = cards.into_iter().nth(card_idx).ok_or_else(|| {
            let msg = format!("DeckLink PCI card {} not found", config.card_index);
            sink.log_error(&msg);
            VlcError::NotFound(msg)
        })?;

        let model_name = card.model_name().unwrap_or_else(|_| "unknown".to_string());
        sink.log_debug(&format!(
            "Opened DeckLink PCI card {} ({model_name})",
            config.card_index
        ));

        if let Some(ref vconn) = config.video_connection {
            if !vconn.is_empty() {
                match BmdVideoConnection::from_opt(vconn) {
                    Ok(c) => {
                        if let Err(e) = card.set_video_input_connection(c) {
                            sink.log_error("Failed to set video input connection");
                            return Err(e);
                        }
                    }
                    Err(e) => {
                        sink.log_error(&e.to_string());
                        return Err(e);
                    }
                }
            }
        }

        if let Some(ref aconn) = config.audio_connection {
            if !aconn.is_empty() {
                match BmdAudioConnection::from_opt(aconn) {
                    Ok(c) => {
                        if let Err(e) = card.set_audio_input_connection(c) {
                            sink.log_error("Failed to set audio input connection");
                            return Err(e);
                        }
                    }
                    Err(e) => {
                        sink.log_error(&e.to_string());
                        return Err(e);
                    }
                }
            }
        }

        let mut sys = DeckLinkSys::new(config);
        let pixel_fmt = if sys.tenbits {
            BmdPixelFormat::Format10BitYuv
        } else {
            BmdPixelFormat::Format8BitYuv
        };

        sys.autodetect = card.supports_input_format_detection().map_err(|e| {
            sink.log_error("Failed to query card attribute");
            e
        })?;

        let modes = card.display_modes().map_err(|e| {
            sink.log_error("Failed to enumerate display modes");
            e
        })?;

        let mut flags = BMD_VIDEO_INPUT_FLAG_DEFAULT;
        if let Some(ref m) = config.mode {
            if !m.is_empty() {
                sys.autodetect = false;
            }
        }

        let requested_mode_id = if sys.autodetect {
            sink.log_debug("Card supports input format detection");
            flags |= BMD_VIDEO_INPUT_ENABLE_FORMAT_DETECTION;
            BmdDisplayMode::HD_1080P_2997
        } else {
            let mode_str = config.mode.as_deref().unwrap_or("");
            let parsed = BmdDisplayMode::parse_mode_str(mode_str).map_err(|e| {
                sink.log_error(&format!("Invalid mode: '{mode_str}'"));
                e
            })?;
            sink.log_debug(&format!("Looking for mode '{mode_str}'"));
            parsed
        };

        sys.video_fmt.video.width = 0;

        for m in &modes {
            sink.log_debug(&format!(
                "Found mode '{}': {} ({}x{}, {:.3} fps{})",
                m.display_mode,
                m.name,
                m.width,
                m.height,
                m.fps(),
                field_dominance_str(m.field_dominance)
            ));
            if m.display_mode == requested_mode_id {
                get_mode_settings(
                    &mut sys,
                    m,
                    BmdDetectedVideoInputFormatFlags::YCbCr422,
                    sink,
                )?;
                sink.log_debug("Using that mode");
            }
        }

        if sys.video_fmt.video.width == 0 {
            let msg = format!("Unknown video mode '{requested_mode_id}' specified.");
            sink.log_error(&msg);
            return Err(VlcError::NotFound(msg));
        }

        if let Err(e) = card.enable_video_input(requested_mode_id, pixel_fmt, flags) {
            sink.log_error("Failed to enable video input");
            return Err(e);
        }

        let physical_channels = match config.audio_channels {
            0 => {
                sys.channels = 0;
                sys.audio_streams = 0;
                0
            }
            2 => {
                sys.channels = 2;
                sys.audio_streams = 1;
                AOUT_CHANS_STEREO
            }
            8 => {
                sys.channels = 8;
                sys.audio_streams = 1;
                AOUT_CHANS_7_1
            }
            16 => {
                sys.channels = 16;
                sys.audio_streams = 8;
                AOUT_CHANS_STEREO
            }
            other => {
                sink.log_error(&format!(
                    "Invalid number of channels ({other}), disabling audio"
                ));
                sys.channels = 0;
                sys.audio_streams = 0;
                0
            }
        };

        if config.audio_rate > 0 && sys.channels > 0 {
            if let Err(e) = card.enable_audio_input(
                config.audio_rate,
                BmdAudioSampleType::Bit16Integer,
                sys.channels,
            ) {
                sink.log_error("Failed to enable audio input");
                return Err(e);
            }
        }

        if let Err(e) = card.start_streams() {
            sink.log_error(
                "Could not start streaming from SDI card. This could be caused by invalid video \
                 mode or flags, access denied, or card already in use.",
            );
            return Err(e);
        }
        sys.streaming = true;

        sink.log_debug(&format!(
            "added new video es {} {}x{}",
            sys.video_fmt.codec, sys.video_fmt.video.width, sys.video_fmt.video.height
        ));
        sys.video_es = Some(sink.add_es(&sys.video_fmt));

        if sys.audio_streams > 0 {
            let mut audio_fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16N);
            audio_fmt.audio.channels = sys.channels / sys.audio_streams as u32;
            audio_fmt.audio.physical_channels = physical_channels;
            audio_fmt.audio.rate = config.audio_rate;
            audio_fmt.audio.bits_per_sample = 16;
            audio_fmt.audio.block_align =
                audio_fmt.audio.channels * audio_fmt.audio.bits_per_sample / 8;
            audio_fmt.bitrate = (audio_fmt.audio.channels as u64)
                * (audio_fmt.audio.rate as u64)
                * (audio_fmt.audio.bits_per_sample as u64);

            for i in 0..sys.audio_streams {
                sink.log_debug(&format!(
                    "added new audio es [{i}] {} {}Hz {}bpp {}ch",
                    audio_fmt.codec,
                    audio_fmt.audio.rate,
                    audio_fmt.audio.bits_per_sample,
                    audio_fmt.audio.channels
                ));
                sys.audio_es[i] = Some(sink.add_es(&audio_fmt));
            }
        }

        Ok(Self { card, sys })
    }

    /// Handles `IDeckLinkInputCallback::VideoInputFormatChanged`.
    pub fn video_input_format_changed(
        &mut self,
        events: BmdVideoInputFormatChangedEvents,
        mode: &BmdDisplayModeInfo,
        flags: BmdDetectedVideoInputFormatFlags,
        sink: &mut impl DeckLinkEsOut,
    ) -> VlcResult<()> {
        if (events & BMD_VIDEO_INPUT_DISPLAY_MODE_CHANGED) == 0 {
            return Ok(());
        }

        let mode_name = if mode.name.is_empty() {
            "unknown"
        } else {
            mode.name.as_str()
        };
        sink.log_debug(&format!("Video input format changed to {mode_name}"));

        if !self.sys.autodetect {
            sink.log_error("Video format detection disabled");
            return Ok(());
        }

        let pixel_fmt = match flags {
            BmdDetectedVideoInputFormatFlags::YCbCr422 => {
                if self.sys.tenbits {
                    BmdPixelFormat::Format10BitYuv
                } else {
                    BmdPixelFormat::Format8BitYuv
                }
            }
            BmdDetectedVideoInputFormatFlags::Rgb444 => BmdPixelFormat::Format8BitArgb,
            BmdDetectedVideoInputFormatFlags::Unsupported(_) => {
                sink.log_error("Unsupported input format");
                return Ok(());
            }
        };

        if let Some(old_es) = self.sys.video_es.take() {
            sink.del_es(old_es);
        }

        get_mode_settings(&mut self.sys, mode, flags, sink)?;
        self.sys.video_es = Some(sink.add_es(&self.sys.video_fmt));

        self.card.pause_streams()?;
        self.card.enable_video_input(
            mode.display_mode,
            pixel_fmt,
            BMD_VIDEO_INPUT_ENABLE_FORMAT_DETECTION,
        )?;
        self.card.flush_streams()?;
        self.card.start_streams()?;

        Ok(())
    }

    /// Handles `IDeckLinkInputCallback::VideoInputFrameArrived`.
    pub fn video_input_frame_arrived(
        &mut self,
        video_frame: Option<&DeckLinkVideoFrame<'_>>,
        audio_frame: Option<&DeckLinkAudioPacket<'_>>,
        sink: &mut impl DeckLinkEsOut,
    ) -> VlcResult<()> {
        if let Some(vf) = video_frame {
            if (vf.flags & BMD_FRAME_HAS_NO_INPUT_SOURCE) != 0 {
                sink.log_warn(&format!(
                    "No input signal detected ({}x{})",
                    vf.width, vf.height
                ));
                return Ok(());
            }

            let width = vf.width as usize;
            let height = vf.height as usize;
            let stride = vf.row_bytes;

            let bpp = match self.sys.video_fmt.codec {
                c if c == VLC_CODEC_I422_10L || c == VLC_CODEC_ARGB => 4usize,
                c if c == VLC_CODEC_UYVY => 2usize,
                _ => 0usize,
            };

            let out_len = width.saturating_mul(height).saturating_mul(bpp);
            let mut out_buf = vec![0u8; out_len];

            let pts = VLC_TICK_0 + vf.stream_time;
            let frame_flags = BLOCK_FLAG_TYPE_I | self.sys.dominance_flags;

            if self.sys.video_fmt.codec == VLC_CODEC_I422_10L {
                let mut u16_planes = vec![0u16; width.saturating_mul(height).saturating_mul(2)];
                v210_convert(&mut u16_planes, vf.bytes, width, height);
                for (idx, &sample) in u16_planes.iter().enumerate() {
                    let le = sample.to_le_bytes();
                    let off = idx * 2;
                    if off + 1 < out_buf.len() {
                        out_buf[off] = le[0];
                        out_buf[off + 1] = le[1];
                    }
                }

                for &(line_no, line_bytes) in vf.vanc_lines {
                    if !(1..21).contains(&line_no) {
                        continue;
                    }
                    let mut dec = vec![0u16; width.saturating_mul(2)];
                    v210_convert(&mut dec, line_bytes, width, 1);
                    if let Some(mut cc) = vanc_to_cc(&dec, width * 2, sink) {
                        cc.pts = pts;
                        cc.dts = pts;
                        if self.sys.cc_es.is_none() {
                            let mut cc_fmt = EsFormat::init(EsCategory::Spu, VLC_CODEC_CEA608);
                            cc_fmt.description = Some("Closed captions 1".to_string());
                            self.sys.cc_es = Some(sink.add_es(&cc_fmt));
                            sink.log_debug("Adding Closed captions stream");
                        }
                        if let Some(cc_es) = self.sys.cc_es {
                            sink.send_frame(cc_es, cc);
                        }
                        break;
                    }
                }
            } else if self.sys.video_fmt.codec == VLC_CODEC_UYVY {
                let row_len = width * 2;
                for y in 0..height {
                    let src_start = stride.saturating_mul(y);
                    let src_end = src_start.saturating_add(row_len);
                    let dst_start = row_len.saturating_mul(y);
                    let dst_end = dst_start.saturating_add(row_len);
                    if src_end <= vf.bytes.len() && dst_end <= out_buf.len() {
                        out_buf[dst_start..dst_end]
                            .copy_from_slice(&vf.bytes[src_start..src_end]);
                    }
                }
            } else {
                let copy_len = out_len.min(vf.bytes.len());
                out_buf[..copy_len].copy_from_slice(&vf.bytes[..copy_len]);
            }

            let mut frame = VlcFrame::new(out_buf);
            frame.flags = frame_flags;
            frame.pts = pts;
            frame.dts = pts;

            self.sys.update_last_pts(pts);
            sink.set_pcr(pts);
            if let Some(video_es) = self.sys.video_es {
                sink.send_frame(video_es, frame);
            }
        }

        if let Some(af) = audio_frame {
            if af.sample_frame_count > 0 && self.sys.channels > 0 && self.sys.audio_streams > 0 {
                let bytes = af
                    .sample_frame_count
                    .saturating_mul(std::mem::size_of::<i16>())
                    .saturating_mul(self.sys.channels as usize);
                let pts = VLC_TICK_0 + af.packet_time;

                if self.sys.audio_streams > 1 {
                    let stream_count = self.sys.audio_streams;
                    let i_samples = bytes / (stream_count * 4);
                    for i in 0..stream_count {
                        let mut buf = vec![0u8; i_samples * 4];
                        for j in 0..i_samples {
                            let src_off = (j * stream_count + i) * 4;
                            let dst_off = j * 4;
                            if src_off + 4 <= af.bytes.len() {
                                buf[dst_off..dst_off + 4]
                                    .copy_from_slice(&af.bytes[src_off..src_off + 4]);
                            }
                        }
                        let mut frame = VlcFrame::new(buf);
                        frame.pts = pts;
                        frame.dts = pts;
                        if let Some(audio_es) = self.sys.audio_es[i] {
                            sink.send_frame(audio_es, frame);
                        }
                    }
                } else {
                    let copy_len = bytes.min(af.bytes.len());
                    let mut buf = vec![0u8; bytes];
                    buf[..copy_len].copy_from_slice(&af.bytes[..copy_len]);
                    let mut frame = VlcFrame::new(buf);
                    frame.pts = pts;
                    frame.dts = pts;
                    if let Some(audio_es) = self.sys.audio_es[0] {
                        sink.send_frame(audio_es, frame);
                    }
                }

                self.sys.update_last_pts(pts);
                sink.set_pcr(pts);
            }
        }

        Ok(())
    }

    /// Queries demux capabilities and timestamps (`Control()`).
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlResponse> {
        match query {
            DemuxQuery::CanPause | DemuxQuery::CanSeek | DemuxQuery::CanControlPace => {
                Ok(DemuxControlResponse::Bool(false))
            }
            DemuxQuery::GetPtsDelay => {
                Ok(DemuxControlResponse::Tick(vlc_tick_from_ms(
                    self.sys.live_caching_ms,
                )))
            }
            DemuxQuery::GetTime => Ok(DemuxControlResponse::Tick(self.sys.last_pts())),
        }
    }

    /// Stops streams and releases resources (`Close()`).
    pub fn close(mut self) -> VlcResult<()> {
        if self.sys.streaming {
            self.card.stop_streams()?;
            self.sys.streaming = false;
        }
        self.sys.delegate.release();
        Ok(())
    }
}

/// Converts v210 10-bit packed YUV422 words (`bytes`) into planar 10-bit 4:2:2 `dst`
/// (`Y`, then `U`, then `V`), matching `v210_convert` in `modules/access/sdi.c`.
pub fn v210_convert(dst: &mut [u16], bytes: &[u8], width: usize, height: usize) {
    if width == 0 || height == 0 {
        return;
    }
    let needed = width.saturating_mul(height).saturating_mul(2);
    if dst.len() < needed {
        return;
    }

    let stride_words = ((width + 47) / 48) * 48 * 8 / 3 / 4;
    let y_base = 0usize;
    let u_base = width * height;
    let v_base = width * height * 3 / 2;

    let mut y_idx = y_base;
    let mut u_idx = u_base;
    let mut v_idx = v_base;

    let read_word = |word_idx: usize| -> u32 {
        let byte_off = word_idx * 4;
        if byte_off + 4 <= bytes.len() {
            u32::from_le_bytes([
                bytes[byte_off],
                bytes[byte_off + 1],
                bytes[byte_off + 2],
                bytes[byte_off + 3],
            ])
        } else {
            0
        }
    };

    for h in 0..height {
        let mut src_word = h * stride_words;
        let mut w = 0usize;

        while w + 5 < width {
            let v0 = read_word(src_word);
            src_word += 1;
            dst[u_idx] = (v0 & 0x3ff) as u16;
            u_idx += 1;
            dst[y_idx] = ((v0 >> 10) & 0x3ff) as u16;
            y_idx += 1;
            dst[v_idx] = ((v0 >> 20) & 0x3ff) as u16;
            v_idx += 1;

            let v1 = read_word(src_word);
            src_word += 1;
            dst[y_idx] = (v1 & 0x3ff) as u16;
            y_idx += 1;
            dst[u_idx] = ((v1 >> 10) & 0x3ff) as u16;
            u_idx += 1;
            dst[y_idx] = ((v1 >> 20) & 0x3ff) as u16;
            y_idx += 1;

            let v2 = read_word(src_word);
            src_word += 1;
            dst[v_idx] = (v2 & 0x3ff) as u16;
            v_idx += 1;
            dst[y_idx] = ((v2 >> 10) & 0x3ff) as u16;
            y_idx += 1;
            dst[u_idx] = ((v2 >> 20) & 0x3ff) as u16;
            u_idx += 1;

            let v3 = read_word(src_word);
            src_word += 1;
            dst[y_idx] = (v3 & 0x3ff) as u16;
            y_idx += 1;
            dst[v_idx] = ((v3 >> 10) & 0x3ff) as u16;
            v_idx += 1;
            dst[y_idx] = ((v3 >> 20) & 0x3ff) as u16;
            y_idx += 1;

            w += 6;
        }

        let mut val = 0u32;
        if w + 1 < width {
            val = read_word(src_word);
            src_word += 1;
            dst[u_idx] = (val & 0x3ff) as u16;
            u_idx += 1;
            dst[y_idx] = ((val >> 10) & 0x3ff) as u16;
            y_idx += 1;
            dst[v_idx] = ((val >> 20) & 0x3ff) as u16;
            v_idx += 1;

            val = read_word(src_word);
            src_word += 1;
            dst[y_idx] = (val & 0x3ff) as u16;
            y_idx += 1;
        }

        if w + 3 < width {
            dst[u_idx] = ((val >> 10) & 0x3ff) as u16;
            u_idx += 1;
            dst[y_idx] = ((val >> 20) & 0x3ff) as u16;
            y_idx += 1;

            val = read_word(src_word);
            dst[v_idx] = (val & 0x3ff) as u16;
            v_idx += 1;
            dst[y_idx] = ((val >> 10) & 0x3ff) as u16;
            y_idx += 1;
        }
    }
}

/// Extracts CEA-608/708 closed-caption packets from a decoded VANC line (`vanc_to_cc`).
pub fn vanc_to_cc(
    raw_line: &[u16],
    words: usize,
    sink: &mut impl DeckLinkEsOut,
) -> Option<VlcFrame> {
    let words = words.min(raw_line.len());
    if words < 3 {
        sink.log_error(&format!("VANC line too small ({words} words)"));
        return None;
    }

    if raw_line[0] != 0x0000 || raw_line[1] != 0x03ff || raw_line[2] != 0x03ff {
        return None;
    }

    let len = (raw_line[5] & 0xff) as usize + 6 + 1;
    if len > words {
        sink.log_error(&format!("Data Count ({len}) > line length ({words})"));
        return None;
    }

    let mut buf = raw_line[..len].to_vec();
    let mut vanc_sum: u16 = 0;
    for i in 3..(len - 1) {
        let v = buf[i];
        let np = v >> 8;
        let p = (v & 0xff).count_ones() & 1;
        if ((p != 0) ^ ((v & 0x100) != 0)) || (np != 1 && np != 2) {
            sink.log_error(&format!("Parity incorrect for word {i}"));
            return None;
        }
        vanc_sum = (vanc_sum + v) & 0x1ff;
        buf[i] &= 0xff;
    }

    vanc_sum |= (!vanc_sum & 0x100) << 1;
    if buf[len - 1] != vanc_sum {
        sink.log_error(&format!(
            "VANC checksum incorrect: 0x{vanc_sum:04x} != 0x{:04x}",
            buf[len - 1]
        ));
        return None;
    }

    if buf[3] != 0x61 || buf[4] != 0x01 {
        return None;
    }

    let cdp = &buf[6..];
    if cdp.len() < 2 || cdp[0] != 0x96 || cdp[1] != 0x69 {
        sink.log_error(&format!(
            "Invalid CDP header 0x{:02x} 0x{:02x}",
            cdp.first().copied().unwrap_or(0),
            cdp.get(1).copied().unwrap_or(0)
        ));
        return None;
    }

    let cdp_len = len - 7;
    if cdp_len < 13 || cdp[2] as usize != cdp_len {
        sink.log_error(&format!("CDP len {} != {cdp_len}", cdp[2]));
        return None;
    }

    let mut cdp_sum: u8 = 0;
    for &word in &cdp[..(cdp_len - 1)] {
        cdp_sum = cdp_sum.wrapping_add(word as u8);
    }
    let expected_cdp_sum = if cdp_sum != 0 {
        0u8.wrapping_sub(cdp_sum)
    } else {
        0
    };
    if cdp[cdp_len - 1] as u8 != expected_cdp_sum {
        sink.log_error(&format!(
            "CDP checksum invalid 0x{expected_cdp_sum:04x} != 0x{:04x}",
            cdp[cdp_len - 1]
        ));
        return None;
    }

    let rate = cdp[3] as u8;
    if (rate & 0x0f) == 0 || (rate >> 4) > 8 {
        sink.log_error(&format!("CDP frame rate invalid (0x{rate:02x})"));
        return None;
    }

    if (cdp[4] & 0x43) == 0 {
        sink.log_error(&format!("CDP flags invalid (0x{:02x})", cdp[4]));
        return None;
    }

    let hdr = ((cdp[5] as u16) << 8) | (cdp[6] as u16);
    if cdp[7] != 0x72 {
        sink.log_error(&format!("Invalid ccdata_id 0x{:02x}", cdp[7]));
        return None;
    }

    let cc_count_raw = cdp[8];
    if (cc_count_raw & 0xe0) == 0 {
        sink.log_error(&format!("Invalid cc_count 0x{cc_count_raw:02x}"));
        return None;
    }

    let cc_count = (cc_count_raw & 0x1f) as usize;
    if (cdp_len - 13) < cc_count * 3 {
        sink.log_error(&format!(
            "Invalid cc_count {} (> {})",
            cc_count * 3,
            cdp_len - 13
        ));
        return None;
    }

    if cdp[cdp_len - 4] != 0x74 {
        sink.log_error(&format!("Invalid footer id 0x{:02x}", cdp[cdp_len - 4]));
        return None;
    }

    let ftr = ((cdp[cdp_len - 3] as u16) << 8) | (cdp[cdp_len - 2] as u16);
    if ftr != hdr {
        sink.log_error(&format!("Header 0x{hdr:04x} != Footer 0x{ftr:04x}"));
        return None;
    }

    let mut data = vec![0u8; cc_count * 3];
    for i in 0..cc_count {
        data[3 * i] = cdp[9 + 3 * i] as u8;
        data[3 * i + 1] = cdp[9 + 3 * i + 1] as u8;
        data[3 * i + 2] = cdp[9 + 3 * i + 2] as u8;
    }

    Some(VlcFrame::new(data))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDeckLinkCard {
        model: String,
        autodetect: bool,
        modes: Vec<BmdDisplayModeInfo>,
        enabled_video: Option<(BmdDisplayMode, BmdPixelFormat, BmdVideoInputFlags)>,
        enabled_audio: Option<(u32, BmdAudioSampleType, u32)>,
        video_conn: Option<BmdVideoConnection>,
        audio_conn: Option<BmdAudioConnection>,
        started: bool,
        paused: bool,
        flushed: bool,
        stopped: bool,
    }

    impl MockDeckLinkCard {
        fn new_1080p() -> Self {
            Self {
                model: "DeckLink SDI 4K".to_string(),
                autodetect: true,
                modes: vec![
                    BmdDisplayModeInfo {
                        display_mode: BmdDisplayMode::PAL,
                        name: "PAL".to_string(),
                        width: 720,
                        height: 576,
                        frame_duration: 1,
                        time_scale: 25,
                        field_dominance: BmdFieldDominance::UpperFieldFirst,
                    },
                    BmdDisplayModeInfo {
                        display_mode: BmdDisplayMode::HD_1080P_2997,
                        name: "1080p29.97".to_string(),
                        width: 1920,
                        height: 1080,
                        frame_duration: 1001,
                        time_scale: 30_000,
                        field_dominance: BmdFieldDominance::ProgressiveFrame,
                    },
                ],
                enabled_video: None,
                enabled_audio: None,
                video_conn: None,
                audio_conn: None,
                started: false,
                paused: false,
                flushed: false,
                stopped: false,
            }
        }
    }

    impl DeckLinkCard for MockDeckLinkCard {
        fn model_name(&self) -> VlcResult<String> {
            Ok(self.model.clone())
        }
        fn supports_input_format_detection(&self) -> VlcResult<bool> {
            Ok(self.autodetect)
        }
        fn display_modes(&self) -> VlcResult<Vec<BmdDisplayModeInfo>> {
            Ok(self.modes.clone())
        }
        fn set_video_input_connection(&mut self, conn: BmdVideoConnection) -> VlcResult<()> {
            self.video_conn = Some(conn);
            Ok(())
        }
        fn set_audio_input_connection(&mut self, conn: BmdAudioConnection) -> VlcResult<()> {
            self.audio_conn = Some(conn);
            Ok(())
        }
        fn enable_video_input(
            &mut self,
            mode: BmdDisplayMode,
            pixel_format: BmdPixelFormat,
            flags: BmdVideoInputFlags,
        ) -> VlcResult<()> {
            self.enabled_video = Some((mode, pixel_format, flags));
            Ok(())
        }
        fn enable_audio_input(
            &mut self,
            sample_rate: u32,
            sample_type: BmdAudioSampleType,
            channels: u32,
        ) -> VlcResult<()> {
            self.enabled_audio = Some((sample_rate, sample_type, channels));
            Ok(())
        }
        fn start_streams(&mut self) -> VlcResult<()> {
            self.started = true;
            Ok(())
        }
        fn pause_streams(&mut self) -> VlcResult<()> {
            self.paused = true;
            Ok(())
        }
        fn flush_streams(&mut self) -> VlcResult<()> {
            self.flushed = true;
            Ok(())
        }
        fn stop_streams(&mut self) -> VlcResult<()> {
            self.stopped = true;
            self.started = false;
            Ok(())
        }
    }

    #[test]
    fn test_mode_and_connection_parsing() {
        assert_eq!(
            BmdDisplayMode::parse_mode_str("pal").unwrap(),
            BmdDisplayMode::PAL
        );
        assert_eq!(
            BmdDisplayMode::parse_mode_str("ntsc").unwrap(),
            BmdDisplayMode::NTSC
        );
        assert!(BmdDisplayMode::parse_mode_str("ab").is_err());
        assert!(BmdDisplayMode::parse_mode_str("abcde").is_err());

        assert_eq!(
            BmdVideoConnection::from_opt("opticalsdi").unwrap(),
            BmdVideoConnection::OpticalSdi
        );
        assert_eq!(
            BmdAudioConnection::from_opt("aesebu").unwrap(),
            BmdAudioConnection::AesEbu
        );
        assert!(BmdVideoConnection::from_opt("vga").is_err());

        assert_eq!(
            field_dominance_block_flag(BmdFieldDominance::LowerFieldFirst),
            BLOCK_FLAG_BOTTOM_FIELD_FIRST
        );
        assert_eq!(field_dominance_str(BmdFieldDominance::UpperFieldFirst), ", interlaced [TFF]");
    }

    #[test]
    fn test_open_frame_arrival_and_control() {
        let mut sink = RecordingEsOut::default();
        let config = DeckLinkConfig {
            mode: Some("pal".to_string()),
            video_connection: Some("sdi".to_string()),
            audio_connection: Some("embedded".to_string()),
            audio_channels: 16,
            aspect_ratio: Some(parse_aspect_ratio("16:9").unwrap()),
            ..DeckLinkConfig::default()
        };

        let mut demux = DeckLinkDemux::open(vec![MockDeckLinkCard::new_1080p()], &config, &mut sink)
            .expect("DeckLink open should succeed");

        assert!(!demux.sys.autodetect);
        assert_eq!(demux.sys.audio_streams, 8);
        assert_eq!(demux.sys.video_fmt.video.sar_num, 16 * 576);
        assert_eq!(demux.sys.video_fmt.video.sar_den, 9 * 720);
        assert_eq!(
            demux.control(DemuxQuery::CanSeek).unwrap(),
            DemuxControlResponse::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlResponse::Tick(vlc_tick_from_ms(300))
        );

        let raw_video = vec![0x80u8; 720 * 2 * 576];
        let raw_audio = vec![0x11u8; 4 * 16 * 2]; // 4 sample frames * 16 ch * 2 bytes
        let vf = DeckLinkVideoFrame {
            width: 720,
            height: 576,
            row_bytes: 720 * 2,
            flags: 0,
            stream_time: 10_000,
            frame_duration: 40_000,
            bytes: &raw_video,
            vanc_lines: &[],
        };
        let af = DeckLinkAudioPacket {
            sample_frame_count: 4,
            packet_time: 12_000,
            bytes: &raw_audio,
        };

        demux
            .video_input_frame_arrived(Some(&vf), Some(&af), &mut sink)
            .unwrap();

        assert_eq!(
            demux.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlResponse::Tick(VLC_TICK_0 + 12_000)
        );
        // 1 video frame + 8 de-interleaved stereo audio frames.
        assert_eq!(sink.sent_frames.len(), 9);
        assert_eq!(demux.card.video_conn, Some(BmdVideoConnection::Sdi));
        assert_eq!(demux.card.audio_conn, Some(BmdAudioConnection::Embedded));
        assert_eq!(
            demux.card.enabled_video,
            Some((
                BmdDisplayMode::PAL,
                BmdPixelFormat::Format8BitYuv,
                BMD_VIDEO_INPUT_FLAG_DEFAULT
            ))
        );
        assert_eq!(
            demux.card.enabled_audio,
            Some((48_000, BmdAudioSampleType::Bit16Integer, 16))
        );
        assert!(!demux.card.stopped);

        demux.close().unwrap();
    }

    #[test]
    fn test_autodetect_format_change_and_vanc_cc() {
        let mut sink = RecordingEsOut::default();
        let mut config = DeckLinkConfig::default();
        config.tenbits = true;
        config.audio_channels = 0;

        let mut demux = DeckLinkDemux::open(vec![MockDeckLinkCard::new_1080p()], &config, &mut sink)
            .expect("DeckLink autodetect open should succeed");
        assert!(demux.sys.autodetect);
        assert_eq!(demux.sys.video_fmt.codec, VLC_CODEC_I422_10L);

        let pal_mode = demux.card.modes[0].clone();
        demux
            .video_input_format_changed(
                BMD_VIDEO_INPUT_DISPLAY_MODE_CHANGED,
                &pal_mode,
                BmdDetectedVideoInputFormatFlags::Rgb444,
                &mut sink,
            )
            .unwrap();
        assert_eq!(demux.sys.video_fmt.codec, VLC_CODEC_ARGB);
        assert!(demux.card.paused && demux.card.flushed && demux.card.started);

        // Verify vanc_to_cc parity/checksum validation rejects malformed header safely.
        assert!(vanc_to_cc(&[0, 0], 2, &mut sink).is_none());

        // Construct a valid minimal CEA-708 CDP packet inside VANC words.
        let encode_parity = |byte: u8| -> u16 {
            let p = (byte.count_ones() & 1) as u16;
            let b8 = p << 8;
            let b9 = (1 - p) << 9;
            (byte as u16) | b8 | b9
        };
        let mut cdp = vec![
            0x96u8, 0x69, 16, 0x11, 0x43, 0x00, 0x01, 0x72, 0xe1, 0xfc, 0x20, 0x21, 0x74, 0x00,
            0x01,
        ];
        let cdp_sum: u8 = cdp.iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        let cdp_chk = 0u8.wrapping_sub(cdp_sum);
        cdp.push(cdp_chk);

        let mut words = vec![0x0000u16, 0x03ff, 0x03ff];
        words.push(encode_parity(0x61));
        words.push(encode_parity(0x01));
        words.push(encode_parity(cdp.len() as u8));
        for b in cdp {
            words.push(encode_parity(b));
        }
        let vanc_sum: u16 = words[3..]
            .iter()
            .fold(0u16, |acc, &w| (acc + w) & 0x1ff);
        let vanc_chk = vanc_sum | ((!vanc_sum & 0x100) << 1);
        words.push(vanc_chk);

        let cc = vanc_to_cc(&words, words.len(), &mut sink)
            .expect("Valid VANC CEA-708 packet should decode");
        assert_eq!(cc.data, vec![0xfc, 0x20, 0x21]);
    }

    #[test]
    fn test_v210_convert_six_pixels() {
        let pack = |a: u32, b: u32, c: u32| -> [u8; 4] {
            ((a & 0x3ff) | ((b & 0x3ff) << 10) | ((c & 0x3ff) << 20)).to_le_bytes()
        };
        let mut src = Vec::new();
        src.extend_from_slice(&pack(10, 100, 20)); // U0, Y0, V0
        src.extend_from_slice(&pack(101, 11, 102)); // Y1, U1, Y2
        src.extend_from_slice(&pack(21, 103, 12)); // V1, Y3, U2
        src.extend_from_slice(&pack(104, 22, 105)); // Y4, V2, Y5

        let mut dst = vec![0u16; 6 * 2];
        v210_convert(&mut dst, &src, 6, 1);

        assert_eq!(&dst[0..6], &[100, 101, 102, 103, 104, 105]);
        assert_eq!(&dst[6..9], &[10, 11, 12]);
        assert_eq!(&dst[9..12], &[20, 21, 22]);
    }
}
