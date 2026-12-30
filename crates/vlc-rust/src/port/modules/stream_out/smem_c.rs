//! Pure-Rust port of `videolan/vlc` `modules/stream_out/smem.c`.
//!
//! Stream output to memory buffer module (`smem`), allowing callers to supply
//! prerender buffer allocators and postrender consumers for video and audio
//! elementary streams.
//!
//! # Provenance
//! - Upstream file: `modules/stream_out/smem.c`
//! - Copyright (C) 2009 VLC authors and VideoLAN
//! - Author: Christophe Courtaut <christophe.courtaut@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module descriptor & configuration constants
// ---------------------------------------------------------------------------

pub const MODULE_SHORTNAME: &str = "Smem";
pub const MODULE_DESCRIPTION: &str = "Stream output to memory buffer";
pub const MODULE_CAPABILITY: &str = "sout output";
pub const MODULE_SHORTCUT: &str = "smem";

pub const SOUT_CFG_PREFIX: &str = "sout-smem-";
pub const SOUT_PREFIX_VIDEO: &str = "sout-smem-video-";
pub const SOUT_PREFIX_AUDIO: &str = "sout-smem-audio-";

pub const T_VIDEO_PRERENDER_CALLBACK: &str = "Video prerender callback";
pub const LT_VIDEO_PRERENDER_CALLBACK: &str = "Address of the video prerender callback function. This function will set the buffer where render will be done.";

pub const T_AUDIO_PRERENDER_CALLBACK: &str = "Audio prerender callback";
pub const LT_AUDIO_PRERENDER_CALLBACK: &str = "Address of the audio prerender callback function. This function will set the buffer where render will be done.";

pub const T_VIDEO_POSTRENDER_CALLBACK: &str = "Video postrender callback";
pub const LT_VIDEO_POSTRENDER_CALLBACK: &str = "Address of the video postrender callback function. This function will be called when the render is into the buffer.";

pub const T_AUDIO_POSTRENDER_CALLBACK: &str = "Audio postrender callback";
pub const LT_AUDIO_POSTRENDER_CALLBACK: &str = "Address of the audio postrender callback function. This function will be called when the render is into the buffer.";

pub const T_VIDEO_DATA: &str = "Video Callback data";
pub const LT_VIDEO_DATA: &str = "Data for the video callback function.";

pub const T_AUDIO_DATA: &str = "Audio callback data";
pub const LT_AUDIO_DATA: &str = "Data for the audio callback function.";

pub const T_TIME_SYNC: &str = "Time Synchronized output";
pub const LT_TIME_SYNC: &str = "Time Synchronisation option for output. If true, stream will render as usual, else it will be rendered as fast as possible.";

/// Supported `sout-smem-*` option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "video-prerender-callback",
    "audio-prerender-callback",
    "video-postrender-callback",
    "audio-postrender-callback",
    "video-data",
    "audio-data",
    "time-sync",
];

// ---------------------------------------------------------------------------
// FourCC / Format bit-depth helpers (self-contained)
// ---------------------------------------------------------------------------

/// Equivalent of `vlc_fourcc_GetChromaBPP` for raw video chromas.
///
/// Returns `0` for compressed or unknown formats.
pub fn vlc_fourcc_get_chroma_bpp(chroma: VlcFourcc) -> u32 {
    match &chroma.to_bytes() {
        b"GREY" | b"Y800" | b"Y8  " | b"RGB8" | b"RG8 " => 8,
        b"I420" | b"IYUV" | b"YV12" | b"NV12" | b"NV21" | b"J420" | b"IMC1" | b"IMC2"
        | b"IMC3" | b"IMC4" | b"YV9 " | b"I410" | b"I411" => 12,
        b"RV12" | b"RV15" | b"RGB5" => 15,
        b"RV16" | b"RGB6" | b"I422" | b"J422" | b"NV16" | b"NV61" | b"YUY2" | b"YUYV"
        | b"UYVY" | b"YVYU" | b"VYUY" | b"CYUV" => 16,
        b"RV24" | b"RGB2" | b"BGR3" | b"I444" | b"J444" | b"NV24" | b"NV42" => 24,
        b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" | b"ABGR" | b"RGBX" | b"BGRX" | b"XRGB"
        | b"XBGR" | b"AYUV" | b"VUYA" | b"I42A" | b"I40A" => 32,
        _ => 0,
    }
}

/// Equivalent of `aout_BitsPerSample` for raw PCM audio formats.
///
/// Returns `0` for compressed or unknown audio codecs.
pub fn aout_bits_per_sample(codec: VlcFourcc) -> u32 {
    match &codec.to_bytes() {
        b"u8  " | b"s8  " | b"alaw" | b"ulaw" => 8,
        b"u16l" | b"u16b" | b"s16l" | b"s16b" | b"twos" | b"sowt" => 16,
        b"u24l" | b"u24b" | b"s24l" | b"s24b" => 24,
        b"u32l" | b"u32b" | b"s32l" | b"s32b" | b"fl32" | b"f32l" | b"f32b" => 32,
        b"fl64" | b"f64l" | b"f64b" => 64,
        _ => 0,
    }
}

/// Parses an integer prefix with C `atoll` semantics, returning `0` on invalid input.
pub fn parse_c_atoll(s: &str) -> i64 {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return 0;
    }
    let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };
    let digits_len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits_len == 0 {
        return 0;
    }
    let val = rest[..digits_len].parse::<i64>().unwrap_or(0);
    if neg { val.wrapping_neg() } else { val }
}

// ---------------------------------------------------------------------------
// Diagnostic log & control types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmemLogLevel {
    Debug,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmemLogMessage {
    pub level: SmemLogLevel,
    pub message: String,
}

/// Control queries handled by `Control()` in `smem.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoutStreamControl {
    /// `SOUT_STREAM_IS_SYNCHRONOUS`
    IsSynchronous,
    /// Unhandled control query code.
    Other(i32),
}

/// Result returned by `SmemStream::control`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoutStreamControlResult {
    IsSynchronous(bool),
}

// ---------------------------------------------------------------------------
// Elementary stream format & per-ES state (`sout_stream_id_sys_t`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SmemVideoFormat {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SmemAudioFormat {
    pub channels: u8,
    pub rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmemEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub video: SmemVideoFormat,
    pub audio: SmemAudioFormat,
}

impl SmemEsFormat {
    pub fn video(codec: VlcFourcc, chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            cat: EsCategory::Video,
            codec,
            video: SmemVideoFormat {
                width,
                height,
                chroma,
            },
            audio: SmemAudioFormat::default(),
        }
    }

    pub fn audio(codec: VlcFourcc, channels: u8, rate: u32) -> Self {
        Self {
            cat: EsCategory::Audio,
            codec,
            video: SmemVideoFormat::default(),
            audio: SmemAudioFormat { channels, rate },
        }
    }
}

/// Safe equivalent of `void *p_data` (`video-data` / `audio-data`).
#[derive(Clone, Default)]
pub struct SmemUserData {
    /// Numeric identifier parsed from `sout-smem-video-data` / `sout-smem-audio-data`.
    pub raw_id: i64,
    /// Optional safe typed user context shared with callbacks.
    pub custom: Option<Arc<dyn Any + Send + Sync>>,
}

impl fmt::Debug for SmemUserData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmemUserData")
            .field("raw_id", &self.raw_id)
            .field("has_custom", &self.custom.is_some())
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmemStreamMedia {
    Audio { channels: u8, rate: u32 },
    Video { width: u32, height: u32 },
}

/// Port of `sout_stream_id_sys_t`.
#[derive(Debug, Clone)]
pub struct SmemStreamId {
    pub cat: EsCategory,
    pub media: SmemStreamMedia,
    pub bits_per_sample: u32,
    pub data: SmemUserData,
}

/// Opaque safe handle returned by `SmemStream::add` and passed to `send`/`del`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SmemStreamHandle(pub u64);

// ---------------------------------------------------------------------------
// Callbacks & configuration (`sout_stream_sys_t`)
// ---------------------------------------------------------------------------

pub type VideoPrerenderCallback = Box<dyn FnMut(&SmemUserData, usize) -> Option<Vec<u8>> + Send>;
pub type AudioPrerenderCallback = Box<dyn FnMut(&SmemUserData, usize) -> Option<Vec<u8>> + Send>;
pub type VideoPostrenderCallback =
    Box<dyn FnMut(&SmemUserData, Vec<u8>, u32, u32, u32, usize, VlcTick) + Send>;
pub type AudioPostrenderCallback =
    Box<dyn FnMut(&SmemUserData, Vec<u8>, u32, u32, u32, u32, usize, VlcTick) + Send>;

/// Default empty video prerender callback (`VideoPrerenderDefaultCallback`).
pub fn video_prerender_default_callback(_data: &SmemUserData, _size: usize) -> Option<Vec<u8>> {
    None
}

/// Default empty audio prerender callback (`AudioPrerenderDefaultCallback`).
pub fn audio_prerender_default_callback(_data: &SmemUserData, _size: usize) -> Option<Vec<u8>> {
    None
}

/// Default empty video postrender callback (`VideoPostrenderDefaultCallback`).
pub fn video_postrender_default_callback(
    _data: &SmemUserData,
    _pixel_buffer: Vec<u8>,
    _width: u32,
    _height: u32,
    _pixel_pitch: u32,
    _size: usize,
    _pts: VlcTick,
) {
}

/// Default empty audio postrender callback (`AudioPostrenderDefaultCallback`).
pub fn audio_postrender_default_callback(
    _data: &SmemUserData,
    _pcm_buffer: Vec<u8>,
    _channels: u32,
    _rate: u32,
    _nb_samples: u32,
    _bits_per_sample: u32,
    _size: usize,
    _pts: VlcTick,
) {
}

/// Parsed configuration mirroring `config_ChainParse` + `var_Get*` in `smem.c`.
#[derive(Clone)]
pub struct SmemConfig {
    pub time_sync: bool,
    pub video_prerender_id: i64,
    pub audio_prerender_id: i64,
    pub video_postrender_id: i64,
    pub audio_postrender_id: i64,
    pub video_data: SmemUserData,
    pub audio_data: SmemUserData,
}

impl Default for SmemConfig {
    fn default() -> Self {
        Self {
            time_sync: true,
            video_prerender_id: 0,
            audio_prerender_id: 0,
            video_postrender_id: 0,
            audio_postrender_id: 0,
            video_data: SmemUserData::default(),
            audio_data: SmemUserData::default(),
        }
    }
}

impl fmt::Debug for SmemConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmemConfig")
            .field("time_sync", &self.time_sync)
            .field("video_prerender_id", &self.video_prerender_id)
            .field("audio_prerender_id", &self.audio_prerender_id)
            .field("video_postrender_id", &self.video_postrender_id)
            .field("audio_postrender_id", &self.audio_postrender_id)
            .field("video_data", &self.video_data)
            .field("audio_data", &self.audio_data)
            .finish()
    }
}

impl SmemConfig {
    /// Parses `sout-smem-*` (or unprefixed option names from `SOUT_OPTIONS`).
    pub fn from_options(options: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(val) = lookup_option(options, "time-sync") {
            match val {
                VlcValue::Bool(b) => cfg.time_sync = *b,
                VlcValue::Int(i) => cfg.time_sync = *i != 0,
                VlcValue::String(s) => {
                    let lower = s.trim().to_ascii_lowercase();
                    cfg.time_sync = matches!(lower.as_str(), "1" | "true" | "yes" | "on");
                }
                _ => {}
            }
        }
        if let Some(s) = lookup_string_option(options, "video-prerender-callback") {
            cfg.video_prerender_id = parse_c_atoll(s);
        }
        if let Some(s) = lookup_string_option(options, "audio-prerender-callback") {
            cfg.audio_prerender_id = parse_c_atoll(s);
        }
        if let Some(s) = lookup_string_option(options, "video-postrender-callback") {
            cfg.video_postrender_id = parse_c_atoll(s);
        }
        if let Some(s) = lookup_string_option(options, "audio-postrender-callback") {
            cfg.audio_postrender_id = parse_c_atoll(s);
        }
        if let Some(s) = lookup_string_option(options, "video-data") {
            cfg.video_data.raw_id = parse_c_atoll(s);
        }
        if let Some(s) = lookup_string_option(options, "audio-data") {
            cfg.audio_data.raw_id = parse_c_atoll(s);
        }
        cfg
    }
}

fn lookup_option<'a>(
    options: &'a HashMap<String, VlcValue>,
    short_name: &str,
) -> Option<&'a VlcValue> {
    let prefixed = format!("{SOUT_CFG_PREFIX}{short_name}");
    options.get(&prefixed).or_else(|| options.get(short_name))
}

fn lookup_string_option<'a>(
    options: &'a HashMap<String, VlcValue>,
    short_name: &str,
) -> Option<&'a str> {
    match lookup_option(options, short_name)? {
        VlcValue::String(s) => Some(s.as_str()),
        _ => None,
    }
}

/// Safe callback bundle registered with `SmemStream`.
pub struct SmemCallbacks {
    pub video_prerender: VideoPrerenderCallback,
    pub audio_prerender: AudioPrerenderCallback,
    pub video_postrender: VideoPostrenderCallback,
    pub audio_postrender: AudioPostrenderCallback,
}

impl Default for SmemCallbacks {
    fn default() -> Self {
        Self {
            video_prerender: Box::new(video_prerender_default_callback),
            audio_prerender: Box::new(audio_prerender_default_callback),
            video_postrender: Box::new(video_postrender_default_callback),
            audio_postrender: Box::new(audio_postrender_default_callback),
        }
    }
}

/// Port of `sout_stream_sys_t`.
pub struct SmemSys {
    pub pf_video_prerender_callback: VideoPrerenderCallback,
    pub pf_audio_prerender_callback: AudioPrerenderCallback,
    pub pf_video_postrender_callback: VideoPostrenderCallback,
    pub pf_audio_postrender_callback: AudioPostrenderCallback,
    pub time_sync: bool,
}

/// Stream output to memory buffer instance (`sout_stream_t` + `sout_stream_sys_t`).
pub struct SmemStream {
    sys: SmemSys,
    config: SmemConfig,
    streams: HashMap<u64, SmemStreamId>,
    next_id: u64,
    logs: Vec<SmemLogMessage>,
}

impl SmemStream {
    /// Port of `Open()`: allocates and configures `SmemStream` with callbacks.
    pub fn open(config: SmemConfig, callbacks: SmemCallbacks) -> VlcResult<Self> {
        let sys = SmemSys {
            pf_video_prerender_callback: callbacks.video_prerender,
            pf_audio_prerender_callback: callbacks.audio_prerender,
            pf_video_postrender_callback: callbacks.video_postrender,
            pf_audio_postrender_callback: callbacks.audio_postrender,
            time_sync: config.time_sync,
        };
        Ok(Self {
            sys,
            config,
            streams: HashMap::new(),
            next_id: 1,
            logs: Vec::new(),
        })
    }

    /// Port of `Close()`: releases active stream handles and resets state.
    pub fn close(mut self) {
        self.streams.clear();
    }

    /// Port of `Control()`.
    pub fn control(&self, query: SoutStreamControl) -> VlcResult<SoutStreamControlResult> {
        match query {
            SoutStreamControl::IsSynchronous => {
                Ok(SoutStreamControlResult::IsSynchronous(self.sys.time_sync))
            }
            SoutStreamControl::Other(_) => {
                Err(VlcError::Generic("unsupported control query".to_string()))
            }
        }
    }

    /// Port of `Add()`.
    pub fn add(&mut self, fmt: &SmemEsFormat, _es_id: Option<&str>) -> Option<SmemStreamHandle> {
        match fmt.cat {
            EsCategory::Video => self.add_video(fmt),
            EsCategory::Audio => self.add_audio(fmt),
            _ => None,
        }
    }

    fn add_video(&mut self, fmt: &SmemEsFormat) -> Option<SmemStreamHandle> {
        let bits_per_sample = vlc_fourcc_get_chroma_bpp(fmt.video.chroma);
        if bits_per_sample == 0 {
            self.push_log(
                SmemLogLevel::Debug,
                format!(
                    "non raw video format detected ({}), buffers will contain compressed video",
                    fmt.codec
                ),
            );
        }
        let id = SmemStreamId {
            cat: EsCategory::Video,
            media: SmemStreamMedia::Video {
                width: fmt.video.width,
                height: fmt.video.height,
            },
            bits_per_sample,
            data: self.config.video_data.clone(),
        };
        Some(self.insert_stream(id))
    }

    fn add_audio(&mut self, fmt: &SmemEsFormat) -> Option<SmemStreamHandle> {
        let bits_per_sample = aout_bits_per_sample(fmt.codec);
        if bits_per_sample == 0 {
            self.push_log(
                SmemLogLevel::Error,
                "Smem does only support raw audio format".to_string(),
            );
            return None;
        }
        let id = SmemStreamId {
            cat: EsCategory::Audio,
            media: SmemStreamMedia::Audio {
                channels: fmt.audio.channels,
                rate: fmt.audio.rate,
            },
            bits_per_sample,
            data: self.config.audio_data.clone(),
        };
        Some(self.insert_stream(id))
    }

    fn insert_stream(&mut self, id: SmemStreamId) -> SmemStreamHandle {
        let handle = SmemStreamHandle(self.next_id);
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.streams.insert(handle.0, id);
        handle
    }

    /// Port of `Del()`.
    pub fn del(&mut self, handle: SmemStreamHandle) -> bool {
        self.streams.remove(&handle.0).is_some()
    }

    /// Port of `Send()`.
    pub fn send(&mut self, handle: SmemStreamHandle, frame: &VlcFrame) -> VlcResult<()> {
        let id = self
            .streams
            .get(&handle.0)
            .cloned()
            .ok_or_else(|| VlcError::InvalidArg("unknown smem stream handle".to_string()))?;

        match id.cat {
            EsCategory::Video => self.send_video(&id, frame),
            EsCategory::Audio => self.send_audio(&id, frame),
            _ => Ok(()),
        }
    }

    fn send_video(&mut self, id: &SmemStreamId, frame: &VlcFrame) -> VlcResult<()> {
        let (width, height) = match id.media {
            SmemStreamMedia::Video { width, height } => (width, height),
            _ => return Err(VlcError::InvalidArg("not a video stream".to_string())),
        };
        let size = frame.data.len();

        let Some(mut pixels) = (self.sys.pf_video_prerender_callback)(&id.data, size) else {
            self.push_log(SmemLogLevel::Error, "No buffer given!".to_string());
            return Err(VlcError::Generic("No buffer given!".to_string()));
        };

        if pixels.len() < size {
            self.push_log(
                SmemLogLevel::Error,
                "Video buffer smaller than frame size!".to_string(),
            );
            return Err(VlcError::Generic(
                "Video buffer smaller than frame size!".to_string(),
            ));
        }

        pixels[..size].copy_from_slice(&frame.data);

        (self.sys.pf_video_postrender_callback)(
            &id.data,
            pixels,
            width,
            height,
            id.bits_per_sample,
            size,
            frame.pts,
        );
        Ok(())
    }

    fn send_audio(&mut self, id: &SmemStreamId, frame: &VlcFrame) -> VlcResult<()> {
        let (channels, rate) = match id.media {
            SmemStreamMedia::Audio { channels, rate } => (channels, rate),
            _ => return Err(VlcError::InvalidArg("not an audio stream".to_string())),
        };
        let size = frame.data.len();

        if channels == 0 {
            self.push_log(SmemLogLevel::Warn, "No buffer given!".to_string());
            return Err(VlcError::Generic("No buffer given!".to_string()));
        }

        let bytes_per_sample = id.bits_per_sample / 8;
        let frame_stride = bytes_per_sample.saturating_mul(u32::from(channels));
        if frame_stride == 0 {
            return Err(VlcError::InvalidArg(
                "invalid audio bits_per_sample".to_string(),
            ));
        }
        let samples = (size / frame_stride as usize) as u32;

        let Some(mut pcm_buffer) = (self.sys.pf_audio_prerender_callback)(&id.data, size) else {
            self.push_log(SmemLogLevel::Error, "No buffer given!".to_string());
            return Err(VlcError::Generic("No buffer given!".to_string()));
        };

        if pcm_buffer.len() < size {
            self.push_log(
                SmemLogLevel::Error,
                "Audio buffer smaller than frame size!".to_string(),
            );
            return Err(VlcError::Generic(
                "Audio buffer smaller than frame size!".to_string(),
            ));
        }

        pcm_buffer[..size].copy_from_slice(&frame.data);

        (self.sys.pf_audio_postrender_callback)(
            &id.data,
            pcm_buffer,
            u32::from(channels),
            rate,
            samples,
            id.bits_per_sample,
            size,
            frame.pts,
        );
        Ok(())
    }

    pub fn stream(&self, handle: SmemStreamHandle) -> Option<&SmemStreamId> {
        self.streams.get(&handle.0)
    }

    pub fn active_stream_count(&self) -> usize {
        self.streams.len()
    }

    pub fn config(&self) -> &SmemConfig {
        &self.config
    }

    pub fn logs(&self) -> &[SmemLogMessage] {
        &self.logs
    }

    fn push_log(&mut self, level: SmemLogLevel, message: String) {
        self.logs.push(SmemLogMessage { level, message });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[test]
    fn test_config_parsing_and_control() {
        let mut opts = HashMap::new();
        opts.insert("sout-smem-time-sync".to_string(), VlcValue::Bool(false));
        opts.insert(
            "sout-smem-video-data".to_string(),
            VlcValue::String("42".to_string()),
        );
        opts.insert(
            "audio-data".to_string(),
            VlcValue::String("  -7abc".to_string()),
        );

        let cfg = SmemConfig::from_options(&opts);
        assert!(!cfg.time_sync);
        assert_eq!(cfg.video_data.raw_id, 42);
        assert_eq!(cfg.audio_data.raw_id, -7);
        assert_eq!(SOUT_OPTIONS.len(), 7);

        let stream = SmemStream::open(cfg, SmemCallbacks::default()).unwrap();
        assert_eq!(
            stream.control(SoutStreamControl::IsSynchronous),
            Ok(SoutStreamControlResult::IsSynchronous(false))
        );
        assert!(stream.control(SoutStreamControl::Other(999)).is_err());
    }

    #[test]
    fn test_add_and_send_video() {
        #[derive(Default)]
        struct Capture {
            data_id: i64,
            bytes: Vec<u8>,
            width: u32,
            height: u32,
            pitch: u32,
            size: usize,
            pts: VlcTick,
        }

        let captured = Arc::new(Mutex::new(Capture::default()));
        let cap_clone = Arc::clone(&captured);

        let mut cfg = SmemConfig::default();
        cfg.video_data.raw_id = 101;

        let callbacks = SmemCallbacks {
            video_prerender: Box::new(|_data, size| Some(vec![0u8; size])),
            video_postrender: Box::new(move |data, buf, width, height, pitch, size, pts| {
                let mut guard = cap_clone.lock().unwrap();
                guard.data_id = data.raw_id;
                guard.bytes = buf;
                guard.width = width;
                guard.height = height;
                guard.pitch = pitch;
                guard.size = size;
                guard.pts = pts;
            }),
            ..SmemCallbacks::default()
        };

        let mut stream = SmemStream::open(cfg, callbacks).unwrap();

        let rv24 = VlcFourcc::from_bytes(*b"RV24");
        let vid_fmt = SmemEsFormat::video(rv24, rv24, 2, 2);
        let vid_handle = stream.add(&vid_fmt, None).unwrap();

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        frame.pts = vlc_tick_from_ms(33);
        stream.send(vid_handle, &frame).unwrap();

        let guard = captured.lock().unwrap();
        assert_eq!(guard.data_id, 101);
        assert_eq!(guard.bytes, frame.data);
        assert_eq!(guard.width, 2);
        assert_eq!(guard.height, 2);
        assert_eq!(guard.pitch, 24);
        assert_eq!(guard.size, 12);
        assert_eq!(guard.pts, vlc_tick_from_ms(33));

        // Compressed video sets bits_per_sample = 0 and logs a debug note.
        let h264 = VlcFourcc::from_bytes(*b"h264");
        let comp_handle = stream
            .add(&SmemEsFormat::video(h264, h264, 1920, 1080), None)
            .unwrap();
        assert_eq!(stream.stream(comp_handle).unwrap().bits_per_sample, 0);
        assert!(
            stream
                .logs()
                .iter()
                .any(|l| l.level == SmemLogLevel::Debug && l.message.contains("compressed video"))
        );
    }

    #[test]
    fn test_add_and_send_audio_and_errors() {
        let captured_samples = Arc::new(Mutex::new((0u32, 0u32, 0u32, 0u32, Vec::<u8>::new())));
        let cap_clone = Arc::clone(&captured_samples);

        let callbacks = SmemCallbacks {
            audio_prerender: Box::new(|_data, size| Some(vec![0u8; size])),
            audio_postrender: Box::new(
                move |_data, buf, ch, rate, nb_samples, bps, _size, _pts| {
                    *cap_clone.lock().unwrap() = (ch, rate, nb_samples, bps, buf);
                },
            ),
            ..SmemCallbacks::default()
        };

        let mut stream = SmemStream::open(SmemConfig::default(), callbacks).unwrap();

        // Non-raw audio must be rejected.
        let mp4a = VlcFourcc::from_bytes(*b"mp4a");
        assert!(stream.add(&SmemEsFormat::audio(mp4a, 2, 48_000), None).is_none());
        assert!(
            stream
                .logs()
                .iter()
                .any(|l| l.level == SmemLogLevel::Error && l.message.contains("raw audio"))
        );

        // Raw s16l stereo 48kHz audio: 16 bytes -> 4 samples.
        let s16l = VlcFourcc::from_bytes(*b"s16l");
        let aud_handle = stream.add(&SmemEsFormat::audio(s16l, 2, 48_000), None).unwrap();
        let frame = VlcFrame::new(vec![0xAA; 16]);
        stream.send(aud_handle, &frame).unwrap();

        let guard = captured_samples.lock().unwrap();
        assert_eq!(guard.0, 2);
        assert_eq!(guard.1, 48_000);
        assert_eq!(guard.2, 4);
        assert_eq!(guard.3, 16);
        assert_eq!(guard.4, frame.data);
        drop(guard);

        // Removing stream handle causes subsequent send to error.
        assert!(stream.del(aud_handle));
        assert!(stream.send(aud_handle, &frame).is_err());

        // Zero channels audio fails cleanly.
        let zero_ch = stream.add(&SmemEsFormat::audio(s16l, 0, 48_000), None).unwrap();
        assert!(stream.send(zero_ch, &frame).is_err());
    }

    #[test]
    fn test_default_prerender_returns_no_buffer_error() {
        let mut stream = SmemStream::open(SmemConfig::default(), SmemCallbacks::default()).unwrap();
        let rv32 = VlcFourcc::from_bytes(*b"RV32");
        let handle = stream.add(&SmemEsFormat::video(rv32, rv32, 4, 4), None).unwrap();
        let frame = VlcFrame::new(vec![1; 64]);
        let res = stream.send(handle, &frame);
        assert_eq!(res, Err(VlcError::Generic("No buffer given!".to_string())));
        assert_eq!(stream.active_stream_count(), 1);
        stream.close();
    }
}
