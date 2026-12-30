//! DirectShow access and access_demux module port.
//!
//! Ported from `videolan/vlc`: `modules/access/dshow/dshow.cpp`.
//!
//! Copyright (C) 2002-2004, 2006, 2008, 2010 the VideoLAN team
//! Authors: Gildas Bazin <gbazin@videolan.org>, Damien Fouilleul <damienf@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Maximum number of media types probed per pin (`MAX_MEDIA_TYPES`).
pub const MAX_MEDIA_TYPES: usize = 32;

/// Maximum crossbar route depth (`MAX_CROSSBAR_DEPTH`).
pub const MAX_CROSSBAR_DEPTH: usize = 10;

/// DirectShow reference time ticks per second (100-nanosecond units).
pub const MSFTIME_PER_SEC: i64 = 10_000_000;

/// VLC ES priority constants mirrored from `vlc_es.h`.
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -2;
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

/// Standard Windows `WAVE_FORMAT_PCM` tag.
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
/// Standard Windows `WAVE_FORMAT_IEEE_FLOAT` tag.
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;

/// Default live caching delay in milliseconds.
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Common VLC FourCC constants referenced by `dshow.cpp`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");
pub const VLC_CODEC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
pub const VLC_CODEC_DV: VlcFourcc = VlcFourcc::from_bytes(*b"dvsd");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_FOURCC_HCW2: VlcFourcc = VlcFourcc::from_bytes(*b"HCW2");

/// Module option descriptions and defaults from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "DirectShow";
pub const MODULE_DESCRIPTION: &str = "DirectShow input";

/// Tuner input type options (`pi_tuner_input` / `ppsz_tuner_input_text`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum TunerInputType {
    #[default]
    Default = 0,
    Cable = 1,
    Antenna = 2,
}

impl TunerInputType {
    pub const ALL: [Self; 3] = [Self::Default, Self::Cable, Self::Antenna];

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Default),
            1 => Some(Self::Cable),
            2 => Some(Self::Antenna),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Cable => "Cable",
            Self::Antenna => "Antenna",
        }
    }
}

/// AM Tuner mode options (`pi_amtuner_mode` / `ppsz_amtuner_mode_text`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AmTunerMode {
    Default = 0x0000,
    #[default]
    Tv = 0x0001,
    FmRadio = 0x0002,
    AmRadio = 0x0004,
    Dss = 0x0008,
}

impl AmTunerMode {
    pub const ALL: [Self; 5] = [
        Self::Default,
        Self::Tv,
        Self::FmRadio,
        Self::AmRadio,
        Self::Dss,
    ];

    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0x0000 => Some(Self::Default),
            0x0001 => Some(Self::Tv),
            0x0002 => Some(Self::FmRadio),
            0x0004 => Some(Self::AmRadio),
            0x0008 => Some(Self::Dss),
            _ => None,
        }
    }

    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Tv => "TV",
            Self::FmRadio => "FM radio",
            Self::AmRadio => "AM radio",
            Self::Dss => "DSS",
        }
    }
}

/// Standard named video capture dimensions (`size_table[]`).
pub const VIDEO_SIZE_TABLE: &[(&str, i32, i32)] = &[
    ("subqcif", 128, 96),
    ("qsif", 160, 120),
    ("qcif", 176, 144),
    ("sif", 320, 240),
    ("cif", 352, 288),
    ("d1", 640, 480),
];

/// Parses `dshow-size` values (either a named preset from `VIDEO_SIZE_TABLE` or `<width>x<height>`).
pub fn parse_video_size(spec: &str) -> Option<(i32, i32)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }

    for &(name, w, h) in VIDEO_SIZE_TABLE {
        if trimmed == name {
            return Some((w, h));
        }
    }

    let (w, rest) = parse_c_strtol_prefix(trimmed)?;
    let rest = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X'))?;
    let (h, _) = parse_c_strtol_prefix(rest)?;
    Some((w, h))
}

fn parse_c_strtol_prefix(input: &str) -> Option<(i32, &str)> {
    let s = input.trim_start();
    if s.is_empty() {
        return None;
    }
    let (sign, digits_start) = if let Some(rest) = s.strip_prefix('-') {
        (-1i64, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (1i64, rest)
    } else {
        (1i64, s)
    };

    let (radix, body) = if let Some(hex) = digits_start
        .strip_prefix("0x")
        .or_else(|| digits_start.strip_prefix("0X"))
    {
        (16, hex)
    } else if digits_start.starts_with('0') && digits_start.len() > 1 {
        (8, &digits_start[1..])
    } else {
        (10, digits_start)
    };

    let count = body
        .bytes()
        .take_while(|b| (*b as char).is_digit(radix))
        .count();
    if count == 0 {
        if radix == 8 && digits_start.starts_with('0') {
            return Some((0, &digits_start[1..]));
        }
        return None;
    }

    let parsed = i64::from_str_radix(&body[..count], radix).ok()?;
    let val = (sign * parsed).clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    Some((val, &body[count..]))
}

/// Parses `dshow-chroma` string (4-character codec name, matching `vlc_fourcc_GetCodecFromString`).
pub fn parse_chroma_fourcc(spec: Option<&str>) -> Option<VlcFourcc> {
    let s = spec?.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes.len() == 4 {
        let fcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        return Some(match &fcc.to_bytes() {
            b"I420" | b"IYUV" => VLC_CODEC_I420,
            b"YV12" => VLC_CODEC_YV12,
            b"YUY2" | b"YUYV" => VLC_CODEC_YUYV,
            b"RV24" => VLC_CODEC_BGR24,
            b"RV32" => VLC_CODEC_BGRX,
            b"RGBA" => VLC_CODEC_RGBA,
            _ => fcc,
        });
    }
    match s.to_ascii_lowercase().as_str() {
        "i420" | "iyuv" => Some(VLC_CODEC_I420),
        "yv12" => Some(VLC_CODEC_YV12),
        "yuy2" | "yuyv" => Some(VLC_CODEC_YUYV),
        "rv24" | "bgr24" => Some(VLC_CODEC_BGR24),
        "rv32" | "bgrx" => Some(VLC_CODEC_BGRX),
        "rgba" => Some(VLC_CODEC_RGBA),
        _ => None,
    }
}

/// DirectShow / VLC module configuration options (`dshow-*`).
#[derive(Debug, Clone, PartialEq)]
pub struct DshowOptions {
    pub vdev: Option<String>,
    pub adev: Option<String>,
    pub size: Option<String>,
    pub aspect_ratio: String,
    pub chroma: Option<String>,
    pub fps: f32,
    pub config: bool,
    pub tuner: bool,
    pub tuner_channel: i32,
    pub tuner_country: i32,
    pub tuner_input: i32,
    pub video_input: i32,
    pub video_output: i32,
    pub audio_input: i32,
    pub audio_output: i32,
    pub amtuner_mode: i32,
    pub audio_channels: i32,
    pub audio_samplerate: i32,
    pub audio_bitspersample: i32,
    pub live_caching_ms: i64,
}

impl Default for DshowOptions {
    fn default() -> Self {
        Self {
            vdev: None,
            adev: None,
            size: None,
            aspect_ratio: "4:3".to_string(),
            chroma: None,
            fps: 0.0,
            config: false,
            tuner: false,
            tuner_channel: 0,
            tuner_country: 0,
            tuner_input: 0,
            video_input: -1,
            video_output: -1,
            audio_input: -1,
            audio_output: -1,
            amtuner_mode: AmTunerMode::Tv.as_i32(),
            audio_channels: 0,
            audio_samplerate: 0,
            audio_bitspersample: 0,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
        }
    }
}

/// DirectShow GUID representation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid(pub [u8; 16]);

impl Guid {
    pub const fn from_fourcc_prefix(fourcc: VlcFourcc) -> Self {
        let b = fourcc.to_bytes();
        Self([
            b[0], b[1], b[2], b[3], 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38,
            0x9B, 0x71,
        ])
    }

    pub const fn fourcc_prefix(self) -> VlcFourcc {
        VlcFourcc::from_bytes([self.0[0], self.0[1], self.0[2], self.0[3]])
    }
}

pub const MEDIATYPE_VIDEO: Guid = Guid([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
pub const MEDIATYPE_AUDIO: Guid = Guid([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
pub const MEDIATYPE_STREAM: Guid = Guid([3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
pub const MEDIATYPE_INTERLEAVED: Guid = Guid([4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);

pub const FORMAT_VIDEO_INFO: Guid = Guid([0x10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]);
pub const FORMAT_WAVE_FORMAT_EX: Guid = Guid([0x11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]);
pub const FORMAT_NONE: Guid = Guid([0; 16]);

pub const MEDIASUBTYPE_I420: Guid = Guid::from_fourcc_prefix(VLC_CODEC_I420);
pub const MEDIASUBTYPE_YV12: Guid = Guid::from_fourcc_prefix(VLC_CODEC_YV12);
pub const MEDIASUBTYPE_YUY2: Guid = Guid::from_fourcc_prefix(VLC_CODEC_YUYV);
pub const MEDIASUBTYPE_RGB24: Guid = Guid::from_fourcc_prefix(VLC_CODEC_BGR24);
pub const MEDIASUBTYPE_RGB32: Guid = Guid::from_fourcc_prefix(VLC_CODEC_BGRX);
pub const MEDIASUBTYPE_ARGB32: Guid = Guid::from_fourcc_prefix(VLC_CODEC_RGBA);
pub const MEDIASUBTYPE_PCM: Guid = Guid::from_fourcc_prefix(VLC_CODEC_ARAW);
pub const MEDIASUBTYPE_IEEE_FLOAT: Guid = Guid::from_fourcc_prefix(VLC_CODEC_FL32);
pub const MEDIASUBTYPE_DVSD: Guid = Guid::from_fourcc_prefix(VLC_CODEC_DV);
pub const MEDIASUBTYPE_MPEG2_PROGRAM: Guid = Guid::from_fourcc_prefix(VLC_CODEC_MPGV);
pub const MEDIASUBTYPE_HCW2: Guid = Guid::from_fourcc_prefix(VLC_FOURCC_HCW2);

pub const PIN_CATEGORY_CAPTURE: Guid = Guid([0xC0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3]);
pub const PIN_CATEGORY_ANALOGVIDEOIN: Guid =
    Guid([0xC1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3]);

/// Pin direction (`PIN_DIRECTION`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PinDirection {
    Input,
    Output,
}

/// Pin descriptor (`PIN_INFO` + category).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PinInfo {
    pub id: usize,
    pub name: String,
    pub direction: PinDirection,
    pub category: Option<Guid>,
}

/// Windows `RECT` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Windows `SIZE` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Size2D {
    pub cx: i32,
    pub cy: i32,
}

/// Windows `BITMAPINFOHEADER` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BitmapInfoHeader {
    pub bi_size: u32,
    pub bi_width: i32,
    pub bi_height: i32,
    pub bi_planes: u16,
    pub bi_bit_count: u16,
    pub bi_compression: u32,
    pub bi_size_image: u32,
    pub bi_x_pels_per_meter: i32,
    pub bi_y_pels_per_meter: i32,
    pub bi_clr_used: u32,
    pub bi_clr_important: u32,
}

/// Windows `VIDEOINFOHEADER` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoInfoHeader {
    pub rc_source: Rect,
    pub rc_target: Rect,
    pub dw_bit_rate: u32,
    pub dw_bit_error_rate: u32,
    pub avg_time_per_frame: i64,
    pub bmi_header: BitmapInfoHeader,
}

/// Windows `WAVEFORMATEX` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

/// Windows `VIDEO_STREAM_CONFIG_CAPS` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoStreamConfigCaps {
    pub min_output_size: Size2D,
    pub max_output_size: Size2D,
    pub output_granularity_x: i32,
    pub output_granularity_y: i32,
    pub min_frame_interval: i64,
    pub max_frame_interval: i64,
}

/// Windows `AUDIO_STREAM_CONFIG_CAPS` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioStreamConfigCaps {
    pub minimum_channels: u32,
    pub maximum_channels: u32,
    pub channels_granularity: u32,
    pub minimum_bits_per_sample: u32,
    pub maximum_bits_per_sample: u32,
    pub bits_per_sample_granularity: u32,
    pub minimum_sample_frequency: u32,
    pub maximum_sample_frequency: u32,
    pub sample_frequency_granularity: u32,
}

/// Stream capability union for `IAMStreamConfig::GetStreamCaps`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamConfigCaps {
    Video(VideoStreamConfigCaps),
    Audio(AudioStreamConfigCaps),
    None,
}

/// Typed payload of `AM_MEDIA_TYPE::pbFormat`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum MediaFormat {
    #[default]
    None,
    Video(VideoInfoHeader),
    Audio(WaveFormatEx),
    Raw(Vec<u8>),
}

/// DirectShow `AM_MEDIA_TYPE`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AmMediaType {
    pub majortype: Guid,
    pub subtype: Guid,
    pub fixed_size_samples: bool,
    pub temporal_compression: bool,
    pub sample_size: u32,
    pub formattype: Guid,
    pub format: MediaFormat,
}

/// DirectShow `ALLOCATOR_PROPERTIES`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AllocatorProperties {
    pub c_buffers: i32,
    pub cb_buffer: i32,
    pub cb_align: i32,
    pub cb_prefix: i32,
}

/// DirectShow media sample captured by `CapturePin` (`VLCMediaSample`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaSample {
    pub data: Vec<u8>,
    pub timestamp: VlcTick,
    pub pts_msftime: Option<i64>,
    pub end_msftime: Option<i64>,
    pub no_stop_time: bool,
}

/// Crossbar route entry (`CrossbarRoute`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CrossbarRoute {
    pub crossbar_id: usize,
    pub video_input_index: i32,
    pub video_output_index: i32,
    pub audio_input_index: i32,
    pub audio_output_index: i32,
}

/// Video frame orientation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    BottomLeft,
}

/// Elementary stream format descriptor produced by `DemuxOpen`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub video_width: i32,
    pub video_height: i32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub audio_channels: u16,
    pub audio_rate: u32,
    pub audio_bits_per_sample: u16,
    pub audio_block_align: u16,
}

impl EsFormat {
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            bitrate: 0,
            video_width: 0,
            video_height: 0,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::TopLeft,
            frame_rate: 0,
            frame_rate_base: 0,
            audio_channels: 0,
            audio_rate: 0,
            audio_bits_per_sample: 0,
            audio_block_align: 0,
        }
    }
}

/// DirectShow elementary stream descriptor (`dshow_stream_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DshowStream {
    pub device_name: String,
    pub device_filter_id: usize,
    pub capture_filter_id: usize,
    pub mt: AmMediaType,
    pub video_header: Option<VideoInfoHeader>,
    pub audio_header: Option<WaveFormatEx>,
    pub fourcc: VlcFourcc,
    pub es_id: Option<usize>,
    pub has_pts: bool,
    pub samples_queue: VecDeque<VlcMediaSample>,
}

/// Converts VLC ticks (microseconds) to DirectShow 100ns `REFERENCE_TIME`.
pub const fn msftime_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(10)
}

/// Converts DirectShow 100ns `REFERENCE_TIME` to VLC ticks (microseconds).
pub const fn vlc_tick_from_msftime(msftime: i64) -> VlcTick {
    msftime / 10
}

/// Maps an `AmMediaType` to a VLC FourCC code (`GetFourCCFromMediaType`).
pub fn get_fourcc_from_media_type(mt: &AmMediaType) -> Option<VlcFourcc> {
    if mt.majortype == MEDIATYPE_VIDEO {
        let fcc = mt.subtype.fourcc_prefix();
        if fcc.0 != 0 {
            if fcc == VLC_FOURCC_HCW2 {
                return None;
            }
            return Some(fcc);
        }
        return None;
    }

    if mt.majortype == MEDIATYPE_AUDIO {
        if mt.subtype == MEDIASUBTYPE_IEEE_FLOAT {
            return Some(VLC_CODEC_FL32);
        }
        if mt.subtype == MEDIASUBTYPE_PCM {
            return Some(VLC_CODEC_ARAW);
        }
        if let MediaFormat::Audio(wfx) = mt.format {
            return match wfx.w_format_tag {
                WAVE_FORMAT_IEEE_FLOAT => Some(VLC_CODEC_FL32),
                WAVE_FORMAT_PCM => Some(VLC_CODEC_ARAW),
                _ => None,
            };
        }
        return None;
    }

    if mt.majortype == MEDIATYPE_STREAM {
        let fcc = mt.subtype.fourcc_prefix();
        if fcc.0 != 0 {
            return Some(fcc);
        }
    }

    None
}

/// Returns FourCC preference priority, higher is better (`GetFourCCPriority`).
pub fn get_fourcc_priority(fourcc: Option<VlcFourcc>) -> i32 {
    let Some(fcc) = fourcc else {
        return 0;
    };
    if fcc == VLC_CODEC_I420 || fcc == VLC_CODEC_FL32 {
        9
    } else if fcc == VLC_CODEC_YV12 || fcc == VLC_CODEC_ARAW {
        8
    } else if fcc == VLC_CODEC_BGR24 {
        7
    } else if fcc == VLC_CODEC_YUYV || fcc == VLC_CODEC_BGRX || fcc == VLC_CODEC_RGBA {
        6
    } else {
        0
    }
}

/// Orders media types in-place by `get_fourcc_priority` descending, preserving
/// the exact selection-swap behavior of `OpenDevice`.
pub fn sort_media_types_by_priority(media_types: &mut [AmMediaType]) {
    let count = media_types.len();
    for c in 0..count {
        let mut slot_priority = get_fourcc_priority(get_fourcc_from_media_type(&media_types[c]));
        let mut slot_copy = c;
        for d in (c + 1)..count {
            let priority = get_fourcc_priority(get_fourcc_from_media_type(&media_types[d]));
            if priority > slot_priority {
                slot_priority = priority;
                slot_copy = d;
            }
        }
        if slot_copy != c {
            media_types.swap(c, slot_copy);
        }
    }
}

/// Deduplicates capture device friendly names by appending `" #1"`, `" #2"`, ...
/// identically to `FindCaptureDevice`.
pub fn deduplicate_device_names(raw_names: &[String]) -> Vec<String> {
    let mut devicelist: Vec<String> = Vec::with_capacity(raw_names.len());
    for raw in raw_names {
        let mut devname = raw.clone();
        let mut dup = 0usize;
        while devicelist.iter().any(|existing| existing == &devname) {
            dup += 1;
            devname = format!("{raw} #{dup}");
        }
        devicelist.push(devname);
    }
    devicelist
}

/// Access/Demux control queries (`AccessControl` / `DemuxControl`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
    GetContentType,
    GetTime,
}

/// Response returned from `AccessControl` / `DemuxControl`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ControlReply {
    Bool(bool),
    Tick(VlcTick),
    ContentType(String),
    Ack,
}

/// Abstraction over platform DirectShow COM graph, filter, pin, crossbar, and tuner operations.
pub trait DshowBackend {
    /// Enumerates raw friendly names for video (`audio = false`) or audio (`audio = true`) devices.
    fn list_raw_device_names(&mut self, audio: bool) -> VlcResult<Vec<String>>;

    /// Binds a capture device by deduplicated name and returns its filter ID.
    fn bind_device_filter(&mut self, device_name: &str, audio: bool) -> VlcResult<usize>;

    /// Returns whether a video capture filter exposes an audio output pin (`AppendAudioEnabledVDevs`).
    fn video_device_has_audio_pin(&mut self, device_name: &str) -> bool {
        let _ = device_name;
        false
    }

    /// Adds a filter to the DirectShow filter graph.
    fn add_filter_to_graph(&mut self, filter_id: usize, name: Option<&str>) -> VlcResult<()>;

    /// Removes a filter from the DirectShow filter graph.
    fn remove_filter_from_graph(&mut self, filter_id: usize);

    /// Creates a new VLC `CaptureFilter` instance for the given prioritized media types.
    fn create_capture_filter(&mut self, media_types: Vec<AmMediaType>) -> VlcResult<usize>;

    /// Returns pins exposed by a filter.
    fn enum_pins(&self, filter_id: usize) -> VlcResult<Vec<PinInfo>>;

    /// Returns `IAMStreamConfig::GetStreamCaps` entries for a pin.
    fn get_stream_caps(&self, pin_id: usize) -> VlcResult<Vec<(AmMediaType, StreamConfigCaps)>>;

    /// Applies `IAMStreamConfig::SetFormat` on a pin.
    fn set_pin_format(&mut self, pin_id: usize, mt: &AmMediaType) -> VlcResult<()>;

    /// Enumerates media types supported by a pin (`IEnumMediaTypes`).
    fn enum_pin_media_types(&self, pin_id: usize) -> VlcResult<Vec<AmMediaType>>;

    /// Suggests allocator properties on a pin (`IAMBufferNegotiation::SuggestAllocatorProperties`).
    fn suggest_allocator_properties(
        &mut self,
        pin_id: usize,
        props: AllocatorProperties,
    ) -> VlcResult<()>;

    /// Connects device filter to capture filter (via `ICaptureGraphBuilder2::RenderStream` or `ConnectDirect`).
    fn connect_filters(
        &mut self,
        device_filter_id: usize,
        capture_filter_id: usize,
        media_type: &AmMediaType,
    ) -> VlcResult<Vec<CrossbarRoute>>;

    /// Returns the negotiated media type of the capture filter's input pin.
    fn capture_pin_media_type(&self, capture_filter_id: usize) -> VlcResult<AmMediaType>;

    /// Routes an input pin to an output pin on a crossbar (`IAMCrossbar::Route`).
    fn route_crossbar(
        &mut self,
        crossbar_id: usize,
        output_index: i32,
        input_index: i32,
    ) -> VlcResult<()>;

    /// Shows device/tuner/crossbar property dialogs if supported (`dshow-config` / `dshow-tuner`).
    fn show_properties(&mut self, _filter_id: usize, _audio: bool, _tuner_only: bool) {}

    /// Configures TV tuner (`ConfigTuner`).
    fn configure_tuner(
        &mut self,
        _filter_id: usize,
        _channel: i32,
        _country: i32,
        _input: i32,
        _amtuner_mode: i32,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Starts the DirectShow filter graph (`IMediaControl::Run`).
    fn run_graph(&mut self) -> VlcResult<()>;

    /// Stops the DirectShow filter graph (`IMediaControl::Stop`).
    fn stop_graph(&mut self) -> VlcResult<()>;

    /// Drains queued samples for a capture filter.
    fn take_samples(&mut self, capture_filter_id: usize) -> Vec<VlcMediaSample>;

    /// Registers an elementary stream in demux mode and returns its ES ID.
    fn add_es(&mut self, fmt: EsFormat) -> usize;

    /// Reports PCR timestamp to ES output (`es_out_SetPCR`).
    fn set_pcr(&mut self, pts: VlcTick);

    /// Sends a demuxed frame to ES output (`es_out_Send`).
    fn send_es_frame(&mut self, es_id: usize, frame: VlcFrame);

    /// Returns current monotonic VLC tick (`vlc_tick_now`).
    fn tick_now(&self) -> VlcTick;
}

/// Validates and configures a video `AM_MEDIA_TYPE` candidate against `VIDEO_STREAM_CONFIG_CAPS`
/// as performed in `EnumDeviceCaps`.
pub fn configure_video_cap(
    mt: &mut AmMediaType,
    vscc: &VideoStreamConfigCaps,
    req_width: i32,
    req_height: i32,
    avg_time_per_frame: i64,
) -> bool {
    if mt.majortype != MEDIATYPE_VIDEO || mt.formattype != FORMAT_VIDEO_INFO {
        return false;
    }
    let MediaFormat::Video(ref mut vih) = mt.format else {
        return false;
    };

    if avg_time_per_frame != 0 {
        if vscc.min_frame_interval > avg_time_per_frame
            || avg_time_per_frame > vscc.max_frame_interval
        {
            return false;
        }
        vih.avg_time_per_frame = avg_time_per_frame;
    }

    if req_width != 0 {
        let valid = if vscc.output_granularity_x == 0 {
            req_width == vscc.min_output_size.cx || req_width == vscc.max_output_size.cx
        } else {
            (req_width % vscc.output_granularity_x) == 0
                && vscc.min_output_size.cx <= req_width
                && req_width <= vscc.max_output_size.cx
        };
        if !valid {
            return false;
        }
        vih.bmi_header.bi_width = req_width;
    }

    if req_height != 0 {
        let valid = if vscc.output_granularity_y == 0 {
            req_height == vscc.min_output_size.cy || req_height == vscc.max_output_size.cy
        } else {
            (req_height % vscc.output_granularity_y) == 0
                && vscc.min_output_size.cy <= req_height
                && req_height <= vscc.max_output_size.cy
        };
        if !valid {
            return false;
        }
        vih.bmi_header.bi_height = req_height;
    }

    // Round image width up to a DWORD boundary and clear cropping rectangles.
    let aligned_width = (vih.bmi_header.bi_width + 3) & !3;
    let bytes_per_pixel = (vih.bmi_header.bi_bit_count >> 3) as i32;
    let size_image = aligned_width
        .saturating_mul(vih.bmi_header.bi_height.abs())
        .saturating_mul(bytes_per_pixel)
        .max(0) as u32;
    vih.bmi_header.bi_size_image = size_image;
    mt.sample_size = size_image;
    vih.rc_source = Rect::default();
    vih.rc_target = Rect::default();
    true
}

/// Validates and configures an audio `AM_MEDIA_TYPE` candidate against `AUDIO_STREAM_CONFIG_CAPS`
/// as performed in `EnumDeviceCaps`.
pub fn configure_audio_cap(
    mt: &mut AmMediaType,
    ascc: &AudioStreamConfigCaps,
    current_fourcc: VlcFourcc,
    req_channels: i32,
    req_samplerate: i32,
    req_bitspersample: i32,
) -> bool {
    if mt.majortype != MEDIATYPE_AUDIO || mt.formattype != FORMAT_WAVE_FORMAT_EX {
        return false;
    }
    let MediaFormat::Audio(ref mut wfx) = mt.format else {
        return false;
    };
    if wfx.w_format_tag != WAVE_FORMAT_PCM {
        return false;
    }

    let channels = if req_channels != 0 { req_channels } else { 2 } as u32;
    let ch_valid = if ascc.channels_granularity == 0 {
        channels == ascc.minimum_channels || channels == ascc.maximum_channels
    } else {
        (channels % ascc.channels_granularity) == 0
            && channels >= ascc.minimum_channels
            && channels <= ascc.maximum_channels
    };
    if !ch_valid {
        return false;
    }
    wfx.n_channels = channels as u16;

    let sample_rate = if req_samplerate != 0 {
        req_samplerate
    } else {
        44100
    } as u32;
    let sr_valid = if ascc.sample_frequency_granularity == 0 {
        sample_rate == ascc.minimum_sample_frequency || sample_rate == ascc.maximum_sample_frequency
    } else {
        (sample_rate % ascc.sample_frequency_granularity) == 0
            && sample_rate >= ascc.minimum_sample_frequency
            && sample_rate <= ascc.maximum_sample_frequency
    };
    if !sr_valid {
        return false;
    }
    wfx.n_samples_per_sec = sample_rate;

    let bps = if req_bitspersample != 0 {
        req_bitspersample as u32
    } else if current_fourcc == VLC_CODEC_FL32 {
        32
    } else {
        16
    };
    let bps_valid = if ascc.bits_per_sample_granularity == 0 {
        bps == ascc.minimum_bits_per_sample || bps == ascc.maximum_bits_per_sample
    } else {
        (bps % ascc.bits_per_sample_granularity) == 0
            && bps >= ascc.minimum_bits_per_sample
            && bps <= ascc.maximum_bits_per_sample
    };
    if !bps_valid {
        return false;
    }

    wfx.w_bits_per_sample = bps as u16;
    wfx.n_block_align = (wfx.w_bits_per_sample * wfx.n_channels) / 8;
    wfx.n_avg_bytes_per_sec = wfx.n_samples_per_sec * wfx.n_block_align as u32;
    true
}

/// Probes and configures capture device pin capabilities (`EnumDeviceCaps`).
#[allow(clippy::too_many_arguments)]
pub fn enum_device_caps<B: DshowBackend>(
    backend: &mut B,
    filter_id: usize,
    req_fourcc: Option<VlcFourcc>,
    req_width: i32,
    req_height: i32,
    req_channels: i32,
    req_samples_per_sec: i32,
    req_bits_per_sample: i32,
    fps: f32,
    mt_max: usize,
    audio: bool,
) -> Vec<AmMediaType> {
    let avg_time_per_frame = if fps > 0.0 {
        (10_000_000_000.0f64 / (fps as f64 * 1000.0)) as i64
    } else {
        0
    };

    let Ok(pins) = backend.enum_pins(filter_id) else {
        return Vec::new();
    };

    let mut matched = Vec::new();
    let mut target_fourcc = req_fourcc;

    for pin in pins {
        if !matched.is_empty() {
            break;
        }
        if pin.direction == PinDirection::Input {
            continue;
        }

        // Phase 1: Configure pin default format via IAMStreamConfig.
        if let Ok(caps) = backend.get_stream_caps(pin.id) {
            let mut i_priority = ES_PRIORITY_NOT_DEFAULTABLE;
            for (mut candidate, cap) in caps {
                let current_fourcc = get_fourcc_from_media_type(&candidate);
                let current_priority = get_fourcc_priority(current_fourcc);

                if target_fourcc.is_some_and(|req| current_fourcc != Some(req))
                    || i_priority > current_priority
                {
                    continue;
                }

                if !audio {
                    if let StreamConfigCaps::Video(ref vscc) = cap {
                        if configure_video_cap(
                            &mut candidate,
                            vscc,
                            req_width,
                            req_height,
                            avg_time_per_frame,
                        ) && backend.set_pin_format(pin.id, &candidate).is_ok()
                        {
                            i_priority = current_priority;
                            if target_fourcc.is_some() {
                                break;
                            }
                        }
                    }
                } else if let (Some(fcc), StreamConfigCaps::Audio(ascc)) =
                    (current_fourcc, &cap)
                {
                    if configure_audio_cap(
                        &mut candidate,
                        ascc,
                        fcc,
                        req_channels,
                        req_samples_per_sec,
                        req_bits_per_sample,
                    ) && backend.set_pin_format(pin.id, &candidate).is_ok()
                    {
                        i_priority = current_priority;
                    }
                }
            }
            let _ = i_priority >= ES_PRIORITY_SELECTABLE_MIN;
        }

        // Phase 2: Probe pin media types via IEnumMediaTypes.
        let Ok(media_types) = backend.enum_pin_media_types(pin.id) else {
            continue;
        };

        for mt in &media_types {
            if matched.len() >= mt_max {
                break;
            }
            let current_fourcc = get_fourcc_from_media_type(mt);
            if !audio && mt.majortype == MEDIATYPE_VIDEO && mt.formattype == FORMAT_VIDEO_INFO {
                if let (Some(cur_fcc), MediaFormat::Video(vih)) = (current_fourcc, &mt.format) {
                    let cur_w = vih.bmi_header.bi_width;
                    let cur_h = vih.bmi_header.bi_height.abs();
                    let cur_atpf = vih.avg_time_per_frame;

                    if target_fourcc.is_none_or(|f| f == cur_fcc)
                        && (req_width == 0 || req_width == cur_w)
                        && (req_height == 0 || req_height == cur_h)
                        && (avg_time_per_frame == 0 || avg_time_per_frame == cur_atpf)
                    {
                        matched.push(mt.clone());
                    }
                }
            } else if audio
                && mt.majortype == MEDIATYPE_AUDIO
                && mt.formattype == FORMAT_WAVE_FORMAT_EX
            {
                if let (Some(_), MediaFormat::Audio(wfx)) = (current_fourcc, &mt.format) {
                    let cur_ch = wfx.n_channels as i32;
                    let cur_sr = wfx.n_samples_per_sec as i32;
                    let cur_bps = wfx.w_bits_per_sample as i32;

                    if (req_channels == 0 || req_channels == cur_ch)
                        && (req_samples_per_sec == 0 || req_samples_per_sec == cur_sr)
                        && (req_bits_per_sample == 0 || req_bits_per_sample == cur_bps)
                    {
                        matched.push(mt.clone());
                        // 100 ms of audio buffer latency.
                        let props = AllocatorProperties {
                            cb_align: -1,
                            cb_buffer: (cur_ch * cur_sr * cur_bps) / 8 / 10,
                            cb_prefix: -1,
                            c_buffers: -1,
                        };
                        let _ = backend.suggest_allocator_properties(pin.id, props);
                    }
                }
            } else if mt.majortype == MEDIATYPE_STREAM {
                if let Some(cur_fcc) = current_fourcc {
                    if target_fourcc.is_none_or(|f| f == cur_fcc) {
                        matched.push(mt.clone());
                        target_fourcc = Some(cur_fcc);
                    }
                }
            }
        }

        // Phase 3: Hauppauge HCW2 -> I420 converter fallback when no supported MEDIATYPE was found.
        if matched.is_empty() && !audio {
            for mt in &media_types {
                if matched.len() >= mt_max {
                    break;
                }
                if mt.subtype.fourcc_prefix() == VLC_FOURCC_HCW2
                    && mt.majortype == MEDIATYPE_VIDEO
                    && target_fourcc.is_none_or(|f| f == VLC_CODEC_I420)
                {
                    if let MediaFormat::Video(src_vih) = &mt.format {
                        let w = if req_width > 0 {
                            req_width
                        } else {
                            src_vih.bmi_header.bi_width
                        };
                        let h = if req_height > 0 {
                            req_height
                        } else {
                            src_vih.bmi_header.bi_height
                        };
                        let size_image = (w * 12 * h / 8).max(0) as u32;
                        let vh = VideoInfoHeader {
                            bmi_header: BitmapInfoHeader {
                                bi_size: 40,
                                bi_width: w,
                                bi_height: h,
                                bi_planes: 3,
                                bi_bit_count: 12,
                                bi_compression: VLC_CODEC_I420.0,
                                bi_size_image: size_image,
                                ..BitmapInfoHeader::default()
                            },
                            ..VideoInfoHeader::default()
                        };
                        matched.push(AmMediaType {
                            majortype: MEDIATYPE_VIDEO,
                            subtype: MEDIASUBTYPE_I420,
                            fixed_size_samples: true,
                            temporal_compression: false,
                            sample_size: size_image,
                            formattype: FORMAT_VIDEO_INFO,
                            format: MediaFormat::Video(vh),
                        });
                        break;
                    }
                }
            }
        }
    }

    matched
}

/// Enumerates devices for VLC configuration dropdown (`FindDevices`).
/// Returns `(values, texts)` starting with `("", "Default")` and `("none", "None")`.
pub fn find_config_devices<B: DshowBackend>(
    backend: &mut B,
    option_name: &str,
) -> (Vec<String>, Vec<String>) {
    let audio = option_name == "dshow-adev";
    let mut list_devices = backend
        .list_raw_device_names(audio)
        .map(|raw| deduplicate_device_names(&raw))
        .unwrap_or_default();

    if audio {
        if let Ok(raw_vdevs) = backend.list_raw_device_names(false) {
            let vdevs = deduplicate_device_names(&raw_vdevs);
            for vdev in vdevs {
                if backend.video_device_has_audio_pin(&vdev) {
                    list_devices.push(vdev);
                }
            }
        }
    }

    list_devices.sort();

    let mut values = Vec::with_capacity(2 + list_devices.len());
    let mut texts = Vec::with_capacity(2 + list_devices.len());
    values.push(String::new());
    texts.push("Default".to_string());
    values.push("none".to_string());
    texts.push("None".to_string());

    for dev in list_devices {
        values.push(dev.clone());
        texts.push(dev);
    }
    (values, texts)
}

/// Computes `i_sar_num` and `i_sar_den` from `dshow-aspect-ratio` and dimensions.
pub fn compute_sar(aspect_ratio: &str, width: i32, height: i32) -> (u32, u32) {
    let w = width.max(1) as u32;
    let h = height.max(1) as u32;
    if let Some((num_s, den_s)) = aspect_ratio.split_once(':') {
        if let (Ok(num), Ok(den)) = (num_s.trim().parse::<u32>(), den_s.trim().parse::<u32>()) {
            return (num.saturating_mul(h), den.saturating_mul(w));
        }
    }
    (4u32.saturating_mul(h), 3u32.saturating_mul(w))
}

/// Shared DirectShow access state (`access_sys_t`).
#[derive(Debug)]
pub struct AccessSys {
    pub sync: Arc<(Mutex<()>, Condvar)>,
    pub crossbar_routes: Vec<CrossbarRoute>,
    pub streams: Vec<DshowStream>,
    pub current_stream: usize,
    pub width: i32,
    pub height: i32,
    pub chroma: Option<VlcFourcc>,
    pub start_tick: VlcTick,
    pub options: DshowOptions,
    pub running: bool,
}

impl AccessSys {
    pub fn new(options: DshowOptions) -> Self {
        Self {
            sync: Arc::new((Mutex::new(()), Condvar::new())),
            crossbar_routes: Vec::new(),
            streams: Vec::new(),
            current_stream: 0,
            width: 0,
            height: 0,
            chroma: None,
            start_tick: VLC_TICK_INVALID,
            options,
            running: false,
        }
    }

    /// Signals waiting readers when new samples arrive on a capture pin.
    pub fn notify_samples_available(&self) {
        let (_guard, cvar) = &*self.sync;
        cvar.notify_all();
    }
}

/// DirectShow `access` and `access_demux` session state machine.
pub struct DshowModule<B: DshowBackend> {
    pub backend: B,
    pub sys: AccessSys,
    pub is_demux: bool,
}

impl<B: DshowBackend> DshowModule<B> {
    /// Opens DirectShow as an `access_demux` (`DemuxOpen`).
    pub fn open_demux(backend: B, options: DshowOptions) -> VlcResult<Self> {
        let mut module = Self {
            backend,
            sys: AccessSys::new(options),
            is_demux: true,
        };
        if let Err(err) = module.common_open(true) {
            module.common_close();
            return Err(err);
        }
        if let Err(err) = module.backend.run_graph() {
            module.common_close();
            return Err(err);
        }
        module.sys.running = true;

        let aspect = module.sys.options.aspect_ratio.clone();
        for stream in &mut module.sys.streams {
            if stream.mt.majortype == MEDIATYPE_VIDEO {
                if let Some(vih) = stream.video_header {
                    let mut fmt = EsFormat::new(EsCategory::Video, stream.fourcc);
                    fmt.video_width = vih.bmi_header.bi_width;
                    fmt.video_height = vih.bmi_header.bi_height;
                    let (sar_num, sar_den) =
                        compute_sar(&aspect, fmt.video_width, fmt.video_height);
                    fmt.sar_num = sar_num;
                    fmt.sar_den = sar_den;
                    if vih.bmi_header.bi_compression == 0 {
                        fmt.orientation = VideoOrientation::BottomLeft;
                    }
                    if vih.avg_time_per_frame != 0 {
                        fmt.frame_rate = MSFTIME_PER_SEC as u32;
                        fmt.frame_rate_base = vih.avg_time_per_frame as u32;
                    }
                    stream.es_id = Some(module.backend.add_es(fmt));
                }
            } else if stream.mt.majortype == MEDIATYPE_AUDIO {
                if let Some(wfx) = stream.audio_header {
                    let mut fmt = EsFormat::new(EsCategory::Audio, stream.fourcc);
                    fmt.audio_channels = wfx.n_channels;
                    fmt.audio_rate = wfx.n_samples_per_sec;
                    fmt.audio_bits_per_sample = wfx.w_bits_per_sample;
                    fmt.audio_block_align = wfx.n_channels * wfx.w_bits_per_sample / 8;
                    fmt.bitrate = (wfx.n_channels as u32)
                        .saturating_mul(wfx.n_samples_per_sec)
                        .saturating_mul(wfx.w_bits_per_sample as u32);
                    stream.es_id = Some(module.backend.add_es(fmt));
                }
            }
        }

        module.sys.start_tick = module.backend.tick_now();
        Ok(module)
    }

    /// Opens DirectShow as a compressed `access` stream (`AccessOpen`).
    pub fn open_access(backend: B, options: DshowOptions) -> VlcResult<Self> {
        let mut module = Self {
            backend,
            sys: AccessSys::new(options),
            is_demux: false,
        };
        if let Err(err) = module.common_open(false) {
            module.common_close();
            return Err(err);
        }
        if let Err(err) = module.backend.run_graph() {
            module.common_close();
            return Err(err);
        }
        module.sys.running = true;
        Ok(module)
    }

    /// Shared initialization (`CommonOpen`).
    fn common_open(&mut self, access_demux: bool) -> VlcResult<()> {
        let mut use_video = true;
        let mut vdevname = String::new();
        if let Some(ref vdev) = self.sys.options.vdev {
            if vdev.len() >= 4 && vdev[..4].eq_ignore_ascii_case("none") {
                use_video = false;
            } else {
                vdevname = vdev.clone();
            }
        }

        let mut use_audio = true;
        let mut adevname = String::new();
        if let Some(ref adev) = self.sys.options.adev {
            if adev.len() >= 4 && adev[..4].eq_ignore_ascii_case("none") {
                use_audio = false;
            } else {
                adevname = adev.clone();
            }
        }

        if let Some(ref size_spec) = self.sys.options.size {
            if let Some((w, h)) = parse_video_size(size_spec) {
                self.sys.width = w;
                self.sys.height = h;
            }
        }
        self.sys.chroma = parse_chroma_fourcc(self.sys.options.chroma.as_deref());

        if !use_video && !use_audio {
            return Err(VlcError::Generic(
                "No video or audio device selected.".to_string(),
            ));
        }

        let mut err_video = false;
        if use_video && self.open_device(vdevname, false).is_err() {
            err_video = true;
        }

        if use_video && !err_video {
            if let Some(stream) = self.sys.streams.last() {
                if stream.mt.majortype == MEDIATYPE_VIDEO
                    && (stream.fourcc == VLC_CODEC_DV || stream.fourcc == VLC_CODEC_MPGV)
                {
                    use_audio = false;
                    if access_demux {
                        return Err(VlcError::Generic(
                            "Raw DV/MPEG stream handled by access module".to_string(),
                        ));
                    }
                }
                if stream.mt.majortype == MEDIATYPE_STREAM {
                    use_audio = false;
                    if access_demux {
                        return Err(VlcError::Generic(
                            "Stream majortype handled by access module".to_string(),
                        ));
                    }
                    if self.sys.options.tuner {
                        self.backend
                            .show_properties(stream.device_filter_id, false, true);
                    }
                }
            }
        }

        let mut err_audio = false;
        if use_audio && self.open_device(adevname, true).is_err() {
            err_audio = true;
        }

        if (use_video && err_video && use_audio && err_audio)
            || (!use_video && use_audio && err_audio)
            || (use_video && !use_audio && err_video)
        {
            return Err(VlcError::Generic(
                "FATAL: could not open ANY capture device".to_string(),
            ));
        }

        // Apply crossbar routes from deepest upstream node back to capture filter.
        for route in self.sys.crossbar_routes.iter_mut().rev() {
            if self.sys.options.video_input >= 0 {
                route.video_input_index = self.sys.options.video_input;
            }
            if self.sys.options.video_output >= 0 {
                route.video_output_index = self.sys.options.video_output;
            }
            if self.sys.options.audio_input >= 0 {
                route.audio_input_index = self.sys.options.audio_input;
            }
            if self.sys.options.audio_output >= 0 {
                route.audio_output_index = self.sys.options.audio_output;
            }

            if self
                .backend
                .route_crossbar(
                    route.crossbar_id,
                    route.video_output_index,
                    route.video_input_index,
                )
                .is_ok()
                && route.audio_output_index != -1
                && route.audio_input_index != -1
            {
                let _ = self.backend.route_crossbar(
                    route.crossbar_id,
                    route.audio_output_index,
                    route.audio_input_index,
                );
            }
        }

        if self.sys.options.config {
            for route in self.sys.crossbar_routes.iter().rev() {
                self.backend.show_properties(route.crossbar_id, false, false);
            }
        }

        self.sys.current_stream = 0;
        if self.sys.streams.is_empty() {
            return Err(VlcError::Generic("No active DirectShow streams".to_string()));
        }

        Ok(())
    }

    /// Opens a single audio or video capture device (`OpenDevice`).
    fn open_device(&mut self, mut device_name: String, audio: bool) -> VlcResult<()> {
        let existing_filter = if !device_name.is_empty() {
            self.sys
                .streams
                .iter()
                .find(|s| s.device_name == device_name)
                .map(|s| s.device_filter_id)
        } else {
            None
        };

        let device_filter_id = if let Some(id) = existing_filter {
            id
        } else {
            let raw_devices = self.backend.list_raw_device_names(audio)?;
            let devices = deduplicate_device_names(&raw_devices);
            if devices.is_empty() {
                return Err(VlcError::NotFound(format!(
                    "No {} capture device detected",
                    if audio { "audio" } else { "video" }
                )));
            }
            if device_name.is_empty() {
                device_name = devices[0].clone();
            }
            let filter_id = self.backend.bind_device_filter(&device_name, audio)?;
            self.backend
                .add_filter_to_graph(filter_id, Some(&device_name))?;
            filter_id
        };

        let mut media_types = enum_device_caps(
            &mut self.backend,
            device_filter_id,
            if audio { None } else { self.sys.chroma },
            self.sys.width,
            self.sys.height,
            if audio {
                self.sys.options.audio_channels
            } else {
                0
            },
            if audio {
                self.sys.options.audio_samplerate
            } else {
                0
            },
            if audio {
                self.sys.options.audio_bitspersample
            } else {
                0
            },
            self.sys.options.fps,
            MAX_MEDIA_TYPES,
            audio,
        );

        if media_types.is_empty() {
            return Err(VlcError::Unsupported(format!(
                "capture device '{device_name}' does not support required parameters"
            )));
        }

        sort_media_types_by_priority(&mut media_types);

        let primary_mt = media_types[0].clone();
        let capture_filter_id = self.backend.create_capture_filter(media_types)?;
        self.backend.add_filter_to_graph(capture_filter_id, None)?;

        let Ok(routes) =
            self.backend
                .connect_filters(device_filter_id, capture_filter_id, &primary_mt)
        else {
            self.backend.remove_filter_from_graph(device_filter_id);
            self.backend.remove_filter_from_graph(capture_filter_id);
            return Err(VlcError::Generic("Failed to connect DirectShow filters".to_string()));
        };

        for route in routes {
            if self.sys.crossbar_routes.len() < MAX_CROSSBAR_DEPTH {
                self.sys.crossbar_routes.push(route);
            }
        }

        if self.sys.options.config {
            self.backend.show_properties(device_filter_id, audio, false);
        }

        if self.sys.options.tuner_channel != 0
            || self.sys.options.tuner_country != 0
            || self.sys.options.tuner_input != 0
        {
            let _ = self.backend.configure_tuner(
                device_filter_id,
                self.sys.options.tuner_channel,
                self.sys.options.tuner_country,
                self.sys.options.tuner_input,
                self.sys.options.amtuner_mode,
            );
        }

        let negotiated_mt = self
            .backend
            .capture_pin_media_type(capture_filter_id)?;

        if self.sys.options.tuner && negotiated_mt.majortype != MEDIATYPE_STREAM {
            self.backend.show_properties(device_filter_id, audio, true);
        }

        let Some(fourcc) = get_fourcc_from_media_type(&negotiated_mt) else {
            self.backend.remove_filter_from_graph(device_filter_id);
            self.backend.remove_filter_from_graph(capture_filter_id);
            return Err(VlcError::Unsupported(
                "Unsupported DirectShow media type FourCC".to_string(),
            ));
        };

        let (video_header, audio_header) = if negotiated_mt.majortype == MEDIATYPE_VIDEO {
            let MediaFormat::Video(vih) = negotiated_mt.format else {
                self.backend.remove_filter_from_graph(device_filter_id);
                self.backend.remove_filter_from_graph(capture_filter_id);
                return Err(VlcError::Generic("Missing VIDEOINFOHEADER".to_string()));
            };
            (Some(vih), None)
        } else if negotiated_mt.majortype == MEDIATYPE_AUDIO {
            let MediaFormat::Audio(wfx) = negotiated_mt.format else {
                self.backend.remove_filter_from_graph(device_filter_id);
                self.backend.remove_filter_from_graph(capture_filter_id);
                return Err(VlcError::Generic("Missing WAVEFORMATEX".to_string()));
            };
            (None, Some(wfx))
        } else if negotiated_mt.majortype == MEDIATYPE_STREAM {
            (None, None)
        } else {
            self.backend.remove_filter_from_graph(device_filter_id);
            self.backend.remove_filter_from_graph(capture_filter_id);
            return Err(VlcError::Unsupported("Unknown stream majortype".to_string()));
        };

        self.sys.streams.push(DshowStream {
            device_name,
            device_filter_id,
            capture_filter_id,
            mt: negotiated_mt,
            video_header,
            audio_header,
            fourcc,
            es_id: None,
            has_pts: false,
            samples_queue: VecDeque::new(),
        });

        Ok(())
    }

    /// Reads one compressed DV/MPEG frame (`ReadCompressed`).
    /// Waits up to `wait_timeout` if no sample is immediately queued (`None` means wait once without busy-spinning).
    pub fn read_compressed(&mut self, wait_timeout: Option<Duration>) -> VlcResult<Option<VlcFrame>> {
        if self.sys.streams.is_empty() {
            return Err(VlcError::Generic("No stream opened".to_string()));
        }

        if self.sys.streams[0].samples_queue.is_empty() {
            let cap_id = self.sys.streams[0].capture_filter_id;
            let mut drained = self.backend.take_samples(cap_id);
            if drained.is_empty() {
                if let Some(timeout) = wait_timeout {
                    let (lock, cvar) = &*self.sys.sync;
                    let guard = lock.lock().map_err(|_| VlcError::Generic("lock poisoned".into()))?;
                    let _ = cvar.wait_timeout(guard, timeout);
                }
                drained = self.backend.take_samples(cap_id);
            }
            self.sys.streams[0].samples_queue.extend(drained);
        }

        let Some(sample) = self.sys.streams[0].samples_queue.pop_front() else {
            return Ok(None);
        };

        if sample.data.is_empty() {
            return Ok(None);
        }

        Ok(Some(VlcFrame::new(sample.data)))
    }

    /// Demuxes pending audio and video samples (`Demux`).
    /// Returns the number of frames dispatched to ES output (`Ok(0)` if `wait_timeout` expired with no samples).
    pub fn demux(&mut self, wait_timeout: Option<Duration>) -> VlcResult<usize> {
        let mut found_samples = false;
        for stream in &mut self.sys.streams {
            let samples = self.backend.take_samples(stream.capture_filter_id);
            if !samples.is_empty() {
                stream.samples_queue.extend(samples);
                found_samples = true;
            }
        }

        if !found_samples {
            if let Some(timeout) = wait_timeout {
                let (lock, cvar) = &*self.sys.sync;
                let guard = lock.lock().map_err(|_| VlcError::Generic("lock poisoned".into()))?;
                let _ = cvar.wait_timeout(guard, timeout);
            }
            for stream in &mut self.sys.streams {
                let samples = self.backend.take_samples(stream.capture_filter_id);
                if !samples.is_empty() {
                    stream.samples_queue.extend(samples);
                    found_samples = true;
                }
            }
            if !found_samples {
                return Ok(0);
            }
        }

        let mut dispatched = 0usize;
        for stream in &mut self.sys.streams {
            while let Some(sample) = stream.samples_queue.pop_front() {
                let mut i_pts = if let Some(pts) = sample.pts_msftime {
                    Some(pts)
                } else if stream.mt.majortype == MEDIATYPE_VIDEO || !stream.has_pts {
                    stream.has_pts = true;
                    Some(msftime_from_vlc_tick(sample.timestamp))
                } else {
                    None
                };

                if let Some(ref mut pts_val) = i_pts {
                    *pts_val = pts_val.saturating_add(5);
                }

                let vlc_pts = match i_pts {
                    Some(pts_val) => vlc_tick_from_msftime(pts_val) + VLC_TICK_0,
                    None => VLC_TICK_INVALID,
                };

                let mut frame = VlcFrame::new(sample.data);
                frame.pts = vlc_pts;
                frame.dts = vlc_pts;

                if frame.pts != VLC_TICK_INVALID {
                    self.backend.set_pcr(frame.pts);
                }
                if let Some(es_id) = stream.es_id {
                    self.backend.send_es_frame(es_id, frame);
                }
                dispatched += 1;
            }
        }

        Ok(dispatched)
    }

    /// Handles `AccessControl` queries.
    pub fn access_control(&self, query: ControlQuery) -> VlcResult<ControlReply> {
        match query {
            ControlQuery::CanSeek
            | ControlQuery::CanFastSeek
            | ControlQuery::CanPause
            | ControlQuery::CanControlPace => Ok(ControlReply::Bool(false)),
            ControlQuery::GetPtsDelay => {
                Ok(ControlReply::Tick(vlc_tick_from_ms(self.sys.options.live_caching_ms)))
            }
            ControlQuery::GetContentType => {
                let Some(stream) = self.sys.streams.first() else {
                    return Err(VlcError::Generic("No stream".to_string()));
                };
                if stream.fourcc == VLC_CODEC_DV {
                    Ok(ControlReply::ContentType("video/dv".to_string()))
                } else if stream.fourcc == VLC_CODEC_MPGV {
                    Ok(ControlReply::ContentType("video/MP2P".to_string()))
                } else {
                    Err(VlcError::Unsupported("No forced demuxer content type".to_string()))
                }
            }
            _ => Err(VlcError::Unsupported("Unsupported access control query".to_string())),
        }
    }

    /// Handles `DemuxControl` queries.
    pub fn demux_control(&self, query: ControlQuery) -> VlcResult<ControlReply> {
        match query {
            ControlQuery::CanPause
            | ControlQuery::CanSeek
            | ControlQuery::SetPauseState(_)
            | ControlQuery::CanControlPace => Ok(ControlReply::Bool(false)),
            ControlQuery::GetPtsDelay => {
                Ok(ControlReply::Tick(vlc_tick_from_ms(self.sys.options.live_caching_ms)))
            }
            ControlQuery::GetTime => {
                Ok(ControlReply::Tick(self.backend.tick_now() - self.sys.start_tick))
            }
            _ => Err(VlcError::Unsupported("Unsupported demux control query".to_string())),
        }
    }

    /// Stops capture graph and releases DirectShow resources (`AccessClose` / `DemuxClose` / `CommonClose`).
    pub fn close(&mut self) {
        if self.sys.running {
            let _ = self.backend.stop_graph();
            self.sys.running = false;
        }
        self.common_close();
    }

    fn common_close(&mut self) {
        self.sys.crossbar_routes.clear();
        for stream in self.sys.streams.drain(..) {
            self.backend.remove_filter_from_graph(stream.capture_filter_id);
            self.backend.remove_filter_from_graph(stream.device_filter_id);
        }
    }
}

impl<B: DshowBackend> Drop for DshowModule<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        video_devices: Vec<String>,
        audio_devices: Vec<String>,
        caps: Vec<(AmMediaType, StreamConfigCaps)>,
        pin_mts: Vec<AmMediaType>,
        negotiated: Option<AmMediaType>,
        samples: Vec<VlcMediaSample>,
        sent_frames: Vec<(usize, VlcFrame)>,
        pcrs: Vec<VlcTick>,
        es_list: Vec<EsFormat>,
        crossbar_actions: Vec<(usize, i32, i32)>,
        tuner_calls: Vec<(usize, i32, i32, i32, i32)>,
        now: VlcTick,
        next_id: usize,
        running: bool,
    }

    impl Default for MockBackend {
        fn default() -> Self {
            Self {
                video_devices: vec!["USB Camera".into()],
                audio_devices: vec![],
                caps: vec![],
                pin_mts: vec![],
                negotiated: None,
                samples: vec![],
                sent_frames: vec![],
                pcrs: vec![],
                es_list: vec![],
                crossbar_actions: vec![],
                tuner_calls: vec![],
                now: 5_000_000,
                next_id: 1,
                running: false,
            }
        }
    }

    impl DshowBackend for MockBackend {
        fn list_raw_device_names(&mut self, audio: bool) -> VlcResult<Vec<String>> {
            Ok(if audio {
                self.audio_devices.clone()
            } else {
                self.video_devices.clone()
            })
        }

        fn bind_device_filter(&mut self, _device_name: &str, _audio: bool) -> VlcResult<usize> {
            let id = self.next_id;
            self.next_id += 1;
            Ok(id)
        }

        fn add_filter_to_graph(&mut self, _filter_id: usize, _name: Option<&str>) -> VlcResult<()> {
            Ok(())
        }

        fn remove_filter_from_graph(&mut self, _filter_id: usize) {}

        fn create_capture_filter(&mut self, media_types: Vec<AmMediaType>) -> VlcResult<usize> {
            if self.negotiated.is_none() {
                self.negotiated = media_types.into_iter().next();
            }
            let id = self.next_id;
            self.next_id += 1;
            Ok(id)
        }

        fn enum_pins(&self, _filter_id: usize) -> VlcResult<Vec<PinInfo>> {
            Ok(vec![PinInfo {
                id: 100,
                name: "Capture".into(),
                direction: PinDirection::Output,
                category: Some(PIN_CATEGORY_CAPTURE),
            }])
        }

        fn get_stream_caps(&self, _pin_id: usize) -> VlcResult<Vec<(AmMediaType, StreamConfigCaps)>> {
            Ok(self.caps.clone())
        }

        fn set_pin_format(&mut self, _pin_id: usize, mt: &AmMediaType) -> VlcResult<()> {
            self.negotiated = Some(mt.clone());
            Ok(())
        }

        fn enum_pin_media_types(&self, _pin_id: usize) -> VlcResult<Vec<AmMediaType>> {
            Ok(self.pin_mts.clone())
        }

        fn suggest_allocator_properties(
            &mut self,
            _pin_id: usize,
            _props: AllocatorProperties,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn connect_filters(
            &mut self,
            _device_filter_id: usize,
            _capture_filter_id: usize,
            _media_type: &AmMediaType,
        ) -> VlcResult<Vec<CrossbarRoute>> {
            Ok(vec![CrossbarRoute {
                crossbar_id: 900,
                video_input_index: 0,
                video_output_index: 0,
                audio_input_index: 1,
                audio_output_index: 0,
            }])
        }

        fn capture_pin_media_type(&self, _capture_filter_id: usize) -> VlcResult<AmMediaType> {
            self.negotiated
                .clone()
                .ok_or_else(|| VlcError::Generic("missing media type".into()))
        }

        fn route_crossbar(
            &mut self,
            crossbar_id: usize,
            output_index: i32,
            input_index: i32,
        ) -> VlcResult<()> {
            self.crossbar_actions
                .push((crossbar_id, output_index, input_index));
            Ok(())
        }

        fn configure_tuner(
            &mut self,
            filter_id: usize,
            channel: i32,
            country: i32,
            input: i32,
            amtuner_mode: i32,
        ) -> VlcResult<()> {
            self.tuner_calls
                .push((filter_id, channel, country, input, amtuner_mode));
            Ok(())
        }

        fn run_graph(&mut self) -> VlcResult<()> {
            self.running = true;
            Ok(())
        }

        fn stop_graph(&mut self) -> VlcResult<()> {
            self.running = false;
            Ok(())
        }

        fn take_samples(&mut self, _capture_filter_id: usize) -> Vec<VlcMediaSample> {
            std::mem::take(&mut self.samples)
        }

        fn add_es(&mut self, fmt: EsFormat) -> usize {
            let id = self.es_list.len();
            self.es_list.push(fmt);
            id
        }

        fn set_pcr(&mut self, pts: VlcTick) {
            self.pcrs.push(pts);
        }

        fn send_es_frame(&mut self, es_id: usize, frame: VlcFrame) {
            self.sent_frames.push((es_id, frame));
        }

        fn tick_now(&self) -> VlcTick {
            self.now
        }
    }

    fn make_video_mt(subtype: Guid, width: i32, height: i32, bpp: u16, atpf: i64) -> AmMediaType {
        AmMediaType {
            majortype: MEDIATYPE_VIDEO,
            subtype,
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size: 0,
            formattype: FORMAT_VIDEO_INFO,
            format: MediaFormat::Video(VideoInfoHeader {
                avg_time_per_frame: atpf,
                bmi_header: BitmapInfoHeader {
                    bi_size: 40,
                    bi_width: width,
                    bi_height: height,
                    bi_planes: 1,
                    bi_bit_count: bpp,
                    bi_compression: 0,
                    ..BitmapInfoHeader::default()
                },
                ..VideoInfoHeader::default()
            }),
        }
    }

    #[test]
    fn size_and_device_dedup_match_upstream() {
        assert_eq!(parse_video_size("subqcif"), Some((128, 96)));
        assert_eq!(parse_video_size("d1"), Some((640, 480)));
        assert_eq!(parse_video_size("1280x720"), Some((1280, 720)));
        assert_eq!(parse_video_size("1920X1080"), Some((1920, 1080)));
        assert_eq!(parse_video_size("invalid"), None);

        let names = vec![
            "Logitech Webcam".into(),
            "Logitech Webcam".into(),
            "Logitech Webcam".into(),
        ];
        assert_eq!(
            deduplicate_device_names(&names),
            vec!["Logitech Webcam", "Logitech Webcam #1", "Logitech Webcam #2"]
        );
    }

    #[test]
    fn fourcc_priority_sorting_and_hcw2_fallback() {
        let mut mts = vec![
            make_video_mt(MEDIASUBTYPE_YUY2, 640, 480, 16, 333_333),
            make_video_mt(MEDIASUBTYPE_RGB24, 640, 480, 24, 333_333),
            make_video_mt(MEDIASUBTYPE_I420, 640, 480, 12, 333_333),
        ];
        sort_media_types_by_priority(&mut mts);
        assert_eq!(get_fourcc_from_media_type(&mts[0]), Some(VLC_CODEC_I420));
        assert_eq!(get_fourcc_from_media_type(&mts[1]), Some(VLC_CODEC_BGR24));
        assert_eq!(get_fourcc_from_media_type(&mts[2]), Some(VLC_CODEC_YUYV));

        let mut backend = MockBackend {
            pin_mts: vec![make_video_mt(MEDIASUBTYPE_HCW2, 720, 576, 12, 400_000)],
            ..MockBackend::default()
        };
        let resolved = enum_device_caps(&mut backend, 1, None, 0, 0, 0, 0, 0, 0.0, MAX_MEDIA_TYPES, false);
        assert_eq!(resolved.len(), 1);
        assert_eq!(get_fourcc_from_media_type(&resolved[0]), Some(VLC_CODEC_I420));
    }

    #[test]
    fn demux_open_dispatches_samples_and_controls() {
        let mut backend = MockBackend {
            pin_mts: vec![make_video_mt(MEDIASUBTYPE_I420, 640, 480, 12, 333_333)],
            samples: vec![VlcMediaSample {
                data: vec![1, 2, 3, 4],
                timestamp: 10_000,
                pts_msftime: None,
                end_msftime: None,
                no_stop_time: true,
            }],
            ..MockBackend::default()
        };
        backend.now = 5_000_000;

        let options = DshowOptions {
            adev: Some("none".into()),
            video_input: 3,
            tuner_channel: 7,
            tuner_input: 1,
            ..DshowOptions::default()
        };

        let mut demux = DshowModule::open_demux(backend, options).expect("demux opens");
        assert_eq!(demux.backend.es_list.len(), 1);
        assert_eq!(demux.backend.es_list[0].sar_num, 4 * 480);
        assert_eq!(demux.backend.es_list[0].sar_den, 3 * 640);
        assert_eq!(
            demux.backend.es_list[0].orientation,
            VideoOrientation::BottomLeft
        );
        assert_eq!(
            demux.backend.crossbar_actions,
            vec![(900, 0, 3), (900, 0, 1)]
        );
        assert_eq!(demux.backend.tuner_calls.len(), 1);

        let count = demux.demux(None).expect("demux runs");
        assert_eq!(count, 1);
        assert_eq!(demux.backend.sent_frames.len(), 1);
        assert_eq!(demux.backend.sent_frames[0].1.pts, 10_001);

        demux.backend.now = 5_250_000;
        assert_eq!(
            demux.demux_control(ControlQuery::GetTime),
            Ok(ControlReply::Tick(250_000))
        );
        assert_eq!(
            demux.demux_control(ControlQuery::GetPtsDelay),
            Ok(ControlReply::Tick(vlc_tick_from_ms(DEFAULT_LIVE_CACHING_MS)))
        );
    }

    #[test]
    fn access_mode_handles_compressed_dv_stream() {
        let dv_mt = AmMediaType {
            majortype: MEDIATYPE_VIDEO,
            subtype: MEDIASUBTYPE_DVSD,
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size: 120_000,
            formattype: FORMAT_VIDEO_INFO,
            format: MediaFormat::Video(VideoInfoHeader {
                bmi_header: BitmapInfoHeader {
                    bi_width: 720,
                    bi_height: 480,
                    bi_compression: VLC_CODEC_DV.0,
                    ..BitmapInfoHeader::default()
                },
                ..VideoInfoHeader::default()
            }),
        };

        let backend = MockBackend {
            pin_mts: vec![dv_mt],
            samples: vec![VlcMediaSample {
                data: vec![0xAA, 0xBB],
                timestamp: 1_000,
                pts_msftime: Some(10_000),
                end_msftime: None,
                no_stop_time: true,
            }],
            ..MockBackend::default()
        };

        let mut access =
            DshowModule::open_access(backend, DshowOptions::default()).expect("access opens");
        assert_eq!(
            access.access_control(ControlQuery::GetContentType),
            Ok(ControlReply::ContentType("video/dv".into()))
        );
        let frame = access
            .read_compressed(None)
            .expect("read succeeds")
            .expect("frame present");
        assert_eq!(frame.data, vec![0xAA, 0xBB]);
    }

    #[test]
    fn audio_and_video_cap_config_and_device_enum() {
        let mut video_mt = make_video_mt(MEDIASUBTYPE_I420, 320, 240, 12, 333_333);
        let vscc = VideoStreamConfigCaps {
            min_output_size: Size2D { cx: 160, cy: 120 },
            max_output_size: Size2D { cx: 1280, cy: 720 },
            output_granularity_x: 16,
            output_granularity_y: 16,
            min_frame_interval: 166_666,
            max_frame_interval: 1_000_000,
        };
        assert!(configure_video_cap(&mut video_mt, &vscc, 640, 480, 333_333));
        assert_eq!(video_mt.sample_size, 640 * 480);
        assert!(!configure_video_cap(&mut video_mt, &vscc, 641, 480, 333_333));

        let mut audio_mt = AmMediaType {
            majortype: MEDIATYPE_AUDIO,
            subtype: MEDIASUBTYPE_PCM,
            fixed_size_samples: true,
            temporal_compression: false,
            sample_size: 4,
            formattype: FORMAT_WAVE_FORMAT_EX,
            format: MediaFormat::Audio(WaveFormatEx {
                w_format_tag: WAVE_FORMAT_PCM,
                n_channels: 2,
                n_samples_per_sec: 44100,
                n_avg_bytes_per_sec: 176_400,
                n_block_align: 4,
                w_bits_per_sample: 16,
                cb_size: 0,
            }),
        };
        let ascc = AudioStreamConfigCaps {
            minimum_channels: 1,
            maximum_channels: 2,
            channels_granularity: 1,
            minimum_bits_per_sample: 16,
            maximum_bits_per_sample: 16,
            bits_per_sample_granularity: 0,
            minimum_sample_frequency: 44100,
            maximum_sample_frequency: 48000,
            sample_frequency_granularity: 100,
        };
        assert!(configure_audio_cap(
            &mut audio_mt,
            &ascc,
            VLC_CODEC_ARAW,
            2,
            48000,
            16
        ));
        if let MediaFormat::Audio(wfx) = audio_mt.format {
            assert_eq!(wfx.n_block_align, 4);
            assert_eq!(wfx.n_avg_bytes_per_sec, 192_000);
        } else {
            panic!("expected audio format");
        }

        let mut backend = MockBackend {
            audio_devices: vec!["Mic B".into(), "Mic A".into(), "Mic A".into()],
            ..MockBackend::default()
        };
        let (values, texts) = find_config_devices(&mut backend, "dshow-adev");
        assert_eq!(values, vec!["", "none", "Mic A", "Mic A #1", "Mic B"]);
        assert_eq!(texts, vec!["Default", "None", "Mic A", "Mic A #1", "Mic B"]);
    }
}
