//! Pure-Rust port of `videolan/vlc` `modules/access/linsys/linsys_hdsdi.c`.
//!
//! Upstream source: `modules/access/linsys/linsys_hdsdi.c` (and associated kernel API constants
//! from `modules/access/linsys/linsys_sdivideo.h` and `modules/access/linsys/linsys_sdiaudio.h`).
//!
//! Copyright (C) 2010-2011 VideoLAN (upstream C authors: Christophe Massiot)
//!
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//! GNU General Public License (GPL-2.0-or-later) in accordance with upstream VideoLAN
//! licensing terms.

use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Device & sysfs paths
// ---------------------------------------------------------------------------

pub const SDIVIDEO_DEVICE_FMT: &str = "/dev/sdivideorx{}";
pub const SDIVIDEO_BUFFERS_FILE_FMT: &str = "/sys/class/sdivideo/sdivideorx{}/buffers";
pub const SDIVIDEO_BUFSIZE_FILE_FMT: &str = "/sys/class/sdivideo/sdivideorx{}/bufsize";
pub const SDIVIDEO_MODE_FILE_FMT: &str = "/sys/class/sdivideo/sdivideorx{}/mode";

pub const SDIAUDIO_DEVICE_FMT: &str = "/dev/sdiaudiorx{}";
pub const SDIAUDIO_BUFFERS_FILE_FMT: &str = "/sys/class/sdiaudio/sdiaudiorx{}/buffers";
pub const SDIAUDIO_BUFSIZE_FILE_FMT: &str = "/sys/class/sdiaudio/sdiaudiorx{}/bufsize";
pub const SDIAUDIO_SAMPLESIZE_FILE_FMT: &str = "/sys/class/sdiaudio/sdiaudiorx{}/sample_size";
pub const SDIAUDIO_CHANNELS_FILE_FMT: &str = "/sys/class/sdiaudio/sdiaudiorx{}/channels";

// ---------------------------------------------------------------------------
// Module constants & VLC FOURCC / aspect / channel masks
// ---------------------------------------------------------------------------

pub const NB_VBUFFERS: u32 = 2;
pub const CLOCK_GAP: VlcTick = vlc_tick_from_ms(500);
pub const START_DATE: VlcTick = 0x1_0000_0000;
pub const MAX_AUDIOS: usize = 4;

/// Upstream `VOUT_ASPECT_FACTOR` (`432000`).
pub const VOUT_ASPECT_FACTOR: u32 = 432_000;

/// Upstream `VLC_CODEC_I420`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Upstream `VLC_CODEC_S16L`.
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Upstream `AOUT_CHANS_STEREO` (`AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT`).
pub const AOUT_CHANS_STEREO: u32 = 0x0002 | 0x0004;

// ---------------------------------------------------------------------------
// Module descriptor option names & defaults
// ---------------------------------------------------------------------------

pub const MODULE_NAME: &str = "linsys-hdsdi";
pub const MODULE_SHORTNAME: &str = "HD-SDI";
pub const MODULE_DESCRIPTION: &str = "HD-SDI Input";

pub const OPT_LINK: &str = "linsys-hdsdi-link";
pub const OPT_ID_VIDEO: &str = "linsys-hdsdi-id-video";
pub const OPT_ASPECT_RATIO: &str = "linsys-hdsdi-aspect-ratio";
pub const OPT_AUDIO: &str = "linsys-hdsdi-audio";
pub const OPT_LIVE_CACHING: &str = "live-caching";

pub const DEFAULT_LINK: u32 = 0;
pub const DEFAULT_ID_VIDEO: i32 = 0;
pub const DEFAULT_ASPECT_RATIO: &str = "";
pub const DEFAULT_AUDIO: &str = "0=1,1";
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

// ---------------------------------------------------------------------------
// Kernel API constants (linsys_sdivideo.h / linsys_sdiaudio.h)
// ---------------------------------------------------------------------------

pub const SDIVIDEO_EVENT_RX_BUFFER: u32 = 1 << 0;
pub const SDIVIDEO_EVENT_RX_FIFO: u32 = 1 << 1;
pub const SDIVIDEO_EVENT_RX_CARRIER: u32 = 1 << 2;
pub const SDIVIDEO_EVENT_RX_DATA: u32 = 1 << 3;
pub const SDIVIDEO_EVENT_RX_STD: u32 = 1 << 4;

pub const SDIVIDEO_CTL_MODE_UYVY: u32 = 0;
pub const SDIVIDEO_CTL_MODE_V210: u32 = 1;
pub const SDIVIDEO_CTL_MODE_V210_DEINTERLACE: u32 = 2;
pub const SDIVIDEO_CTL_MODE_RAW: u32 = 3;

pub const SDIVIDEO_CTL_UNLOCKED: u32 = 0;
pub const SDIVIDEO_CTL_SMPTE_125M_486I_59_94HZ: u32 = 1;
pub const SDIVIDEO_CTL_BT_601_576I_50HZ: u32 = 2;
pub const SDIVIDEO_CTL_SMPTE_260M_1035I_60HZ: u32 = 5;
pub const SDIVIDEO_CTL_SMPTE_260M_1035I_59_94HZ: u32 = 6;
pub const SDIVIDEO_CTL_SMPTE_295M_1080I_50HZ: u32 = 7;
pub const SDIVIDEO_CTL_SMPTE_274M_1080I_60HZ: u32 = 8;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_30HZ: u32 = 9;
pub const SDIVIDEO_CTL_SMPTE_274M_1080I_59_94HZ: u32 = 10;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_29_97HZ: u32 = 11;
pub const SDIVIDEO_CTL_SMPTE_274M_1080I_50HZ: u32 = 12;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_25HZ: u32 = 13;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_24HZ: u32 = 14;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_23_98HZ: u32 = 15;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_30HZ: u32 = 16;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_29_97HZ: u32 = 17;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_25HZ: u32 = 18;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_24HZ: u32 = 19;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_23_98HZ: u32 = 20;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_60HZ: u32 = 21;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_59_94HZ: u32 = 22;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_50HZ: u32 = 23;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_30HZ: u32 = 24;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_29_97HZ: u32 = 25;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_25HZ: u32 = 26;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_24HZ: u32 = 27;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_23_98HZ: u32 = 28;

pub const SDIAUDIO_EVENT_RX_BUFFER: u32 = 1 << 0;
pub const SDIAUDIO_EVENT_RX_FIFO: u32 = 1 << 1;
pub const SDIAUDIO_EVENT_RX_CARRIER: u32 = 1 << 2;
pub const SDIAUDIO_EVENT_RX_DATA: u32 = 1 << 3;

pub const SDIAUDIO_CTL_AUDSAMP_SZ_16: u32 = 16;
pub const SDIAUDIO_CTL_AUDSAMP_SZ_24: u32 = 24;
pub const SDIAUDIO_CTL_AUDSAMP_SZ_32: u32 = 32;

pub const SDIAUDIO_CTL_SYNC_48_KHZ: u32 = 0;
pub const SDIAUDIO_CTL_ASYNC_48_KHZ: u32 = 1;
pub const SDIAUDIO_CTL_SYNC_44_1_KHZ: u32 = 2;
pub const SDIAUDIO_CTL_ASYNC_44_1_KHZ: u32 = 3;
pub const SDIAUDIO_CTL_SYNC_32_KHZ: u32 = 4;
pub const SDIAUDIO_CTL_ASYNC_32_KHZ: u32 = 5;
pub const SDIAUDIO_CTL_SYNC_96_KHZ: u32 = 8;
pub const SDIAUDIO_CTL_ASYNC_96_KHZ: u32 = 9;
pub const SDIAUDIO_CTL_SYNC_FREE_RUNNING: u32 = 14;
pub const SDIAUDIO_CTL_ASYNC_FREE_RUNNING: u32 = 15;

// ---------------------------------------------------------------------------
// Core structures & formats
// ---------------------------------------------------------------------------

/// Port of upstream `hdsdi_audio_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HdsdiAudio {
    /// `i_group * 2 + i_pair` (0-based), or `-1` when unused.
    pub channel: i32,
    /// Sample delay from the HDSDI parser (`i_delay`).
    pub delay: i32,
    /// Configured elementary stream ID (`i_id`).
    pub id: i32,
    /// Elementary stream handle allocated by `es_out_Add` (`p_es`).
    pub es_id: Option<u32>,
}

impl Default for HdsdiAudio {
    fn default() -> Self {
        Self {
            channel: -1,
            delay: 0,
            id: 0,
            es_id: None,
        }
    }
}

/// Port of upstream `struct block_extension_t` appended to each decoded video frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockExtension {
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
    pub aspect: u32,
}

impl BlockExtension {
    /// Encoded size matching the C `struct block_extension_t` layout (2 bools + 2 pad + 2 u32).
    pub const ENCODED_SIZE: usize = 12;

    pub fn to_bytes(self) -> [u8; Self::ENCODED_SIZE] {
        let mut buf = [0u8; Self::ENCODED_SIZE];
        buf[0] = u8::from(self.progressive);
        buf[1] = u8::from(self.top_field_first);
        buf[4..8].copy_from_slice(&self.nb_fields.to_le_bytes());
        buf[8..12].copy_from_slice(&self.aspect.to_le_bytes());
        buf
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < Self::ENCODED_SIZE {
            return None;
        }
        Some(Self {
            progressive: bytes[0] != 0,
            top_field_first: bytes[1] != 0,
            nb_fields: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            aspect: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
        })
    }
}

/// Video ES format subset used by `InitVideo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoEsFormat {
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Audio ES format subset used by `InitAudio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AudioEsFormat {
    pub channels: u16,
    pub physical_channels: u32,
    pub rate: u32,
    pub bits_per_sample: u16,
    pub block_align: u16,
}

/// Elementary stream descriptor passed to `EsOutput::add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub video: Option<VideoEsFormat>,
    pub audio: Option<AudioEsFormat>,
}

impl EsFormat {
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            id: 0,
            bitrate: 0,
            video: Some(VideoEsFormat::default()),
            audio: None,
        }
    }

    pub fn new_audio(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            id: 0,
            bitrate: 0,
            video: None,
            audio: Some(AudioEsFormat::default()),
        }
    }
}

/// Timing and geometry parameters resolved for a supported SDI video standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoStandardSpec {
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub width: u32,
    pub height: u32,
    pub aspect: u32,
}

/// Configuration options read in `Open()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdsdiConfig {
    pub link: u32,
    pub id_video: i32,
    pub aspect_ratio: String,
    pub audio: String,
    pub live_caching_ms: i64,
}

impl Default for HdsdiConfig {
    fn default() -> Self {
        Self {
            link: DEFAULT_LINK,
            id_video: DEFAULT_ID_VIDEO,
            aspect_ratio: DEFAULT_ASPECT_RATIO.to_string(),
            audio: DEFAULT_AUDIO.to_string(),
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
        }
    }
}

/// Demux control queries handled by `Control()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemuxQuery {
    CanPause,
    CanControlPace,
    GetPtsDelay,
    Other(i32),
}

/// Result returned by `Control()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
}

/// Log severity levels emitted by the demuxer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Debug,
    Warn,
    Err,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

// ---------------------------------------------------------------------------
// ES output and hardware device abstractions
// ---------------------------------------------------------------------------

/// Abstraction over VLC `es_out_t` (`es_out_Add`, `es_out_Del`, `es_out_Send`, `es_out_SetPCR`).
pub trait EsOutput {
    fn add(&mut self, fmt: &EsFormat) -> u32;
    fn del(&mut self, es_id: u32);
    fn send(&mut self, es_id: u32, frame: VlcFrame) -> VlcResult<()>;
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// In-memory `EsOutput` implementation useful for deterministic testing and offline pipelines.
#[derive(Debug, Default)]
pub struct RecordingEsOutput {
    next_id: u32,
    pub added: Vec<(u32, EsFormat)>,
    pub deleted: Vec<u32>,
    pub sent: Vec<(u32, VlcFrame)>,
    pub pcrs: Vec<VlcTick>,
}

impl EsOutput for RecordingEsOutput {
    fn add(&mut self, fmt: &EsFormat) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.added.push((id, fmt.clone()));
        id
    }

    fn del(&mut self, es_id: u32) {
        self.deleted.push(es_id);
    }

    fn send(&mut self, es_id: u32, frame: VlcFrame) -> VlcResult<()> {
        self.sent.push((es_id, frame));
        Ok(())
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }
}

/// Bitmask of ready/priority events returned by `SdiDeviceBackend::poll`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PollRevents {
    pub stop_event: bool,
    pub video_in: bool,
    pub video_pri: bool,
    pub audio_in: bool,
    pub audio_pri: bool,
}

/// Abstraction over the Linux Linear Systems `/dev/sdivideorx*`, `/dev/sdiaudiorx*`,
/// and `/sys/class/sdi*` device & sysfs interfaces.
pub trait SdiDeviceBackend {
    fn open_video(&mut self, path: &str) -> VlcResult<()>;
    fn close_video(&mut self);
    fn open_audio(&mut self, path: &str) -> VlcResult<()>;
    fn close_audio(&mut self);

    fn write_sysfs_u32(&mut self, path: &str, value: u32) -> VlcResult<()>;

    fn poll(&mut self, watch_audio: bool) -> VlcResult<PollRevents>;

    fn ioctl_video_rx_get_events(&mut self) -> VlcResult<u32>;
    fn ioctl_video_rx_get_vid_status(&mut self) -> VlcResult<u32>;
    fn ioctl_audio_rx_get_events(&mut self) -> VlcResult<u32>;
    fn ioctl_audio_rx_get_aud_rate(&mut self) -> VlcResult<u32>;

    fn read_video(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn read_audio(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

// ---------------------------------------------------------------------------
// Utility math & parsing helpers
// ---------------------------------------------------------------------------

/// Equivalent to VLC `vlc_tick_from_samples(samples, rate)`.
pub const fn vlc_tick_from_samples(samples: i64, rate: i64) -> VlcTick {
    if rate <= 0 {
        return VLC_TICK_INVALID;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Formats a sysfs or device path template (`{}` placeholder) with `link`.
pub fn format_link_path(template: &str, link: u32) -> String {
    template.replacen("{}", &link.to_string(), 1)
}

/// Equivalent to `WriteULSysfs` in `linsys_hdsdi.c`.
pub fn write_ul_sysfs(
    backend: &mut dyn SdiDeviceBackend,
    template: &str,
    link: u32,
    value: u32,
) -> VlcResult<()> {
    let path = format_link_path(template, link);
    backend.write_sysfs_u32(&path, value)
}

/// Parses a C `strtol(..., NULL, 0)`-style signed integer supporting `0x` hex and `0` octal.
fn parse_c_int(s: &str) -> Option<i32> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (neg, digits) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };
    let val = if let Some(hex) = digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).ok()?
    } else if digits.starts_with('0') && digits.len() > 1 {
        i64::from_str_radix(&digits[1..], 8).ok()?
    } else {
        digits.parse::<i64>().ok()?
    };
    let signed = if neg { -val } else { val };
    i32::try_from(signed).ok()
}

/// Parses `linsys-hdsdi-aspect-ratio` (`"num:den"`, `"num/den"`, or integer) and
/// scales by `VOUT_ASPECT_FACTOR`. Returns `None` if empty, invalid, or `den == 0`.
pub fn parse_aspect_ratio(spec: &str) -> Option<u32> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (num, den) = if let Some((l, r)) = trimmed.split_once(':').or_else(|| trimmed.split_once('/'))
    {
        let n = l.trim().parse::<u64>().ok()?;
        let d = r.trim().parse::<u64>().ok()?;
        (n, d)
    } else if let Ok(n) = trimmed.parse::<u64>() {
        (n, 1)
    } else {
        return None;
    };

    if den == 0 {
        return None;
    }
    let scaled = num.saturating_mul(u64::from(VOUT_ASPECT_FACTOR)) / den;
    u32::try_from(scaled).ok()
}

/// Parses `linsys-hdsdi-audio` (`"id=group,pair:id=group,pair..."`).
/// Returns `(audios, max_channel, warnings)`.
pub fn parse_audio_config(spec: &str) -> ([HdsdiAudio; MAX_AUDIOS], i32, Vec<String>) {
    let mut audios = [HdsdiAudio::default(); MAX_AUDIOS];
    let mut max_channel: i32 = -1;
    let mut warnings = Vec::new();
    let mut idx = 0usize;

    if spec.is_empty() {
        return (audios, max_channel, warnings);
    }

    for raw_entry in spec.split(':') {
        if raw_entry.is_empty() {
            continue;
        }
        if idx >= MAX_AUDIOS {
            warnings.push(format!("ignoring extra audio entry ({raw_entry}): max {MAX_AUDIOS}"));
            continue;
        }

        let (id, pair_part) = match raw_entry.split_once('=') {
            Some((id_str, rest)) => (parse_c_int(id_str).unwrap_or(0), rest),
            None => (0, raw_entry),
        };

        let parsed_pair = pair_part.split_once(',').and_then(|(g_str, p_str)| {
            let group = g_str.trim().parse::<i32>().ok()?;
            let pair = p_str.trim().parse::<i32>().ok()?;
            Some((group, pair))
        });

        if let Some((group, pair)) = parsed_pair {
            let channel = (group - 1) * 2 + (pair - 1);
            if channel > max_channel {
                max_channel = channel;
            }
            audios[idx].channel = channel;
            audios[idx].id = id;
            idx += 1;
        } else {
            warnings.push(format!("malformed audio configuration ({pair_part})"));
        }
    }

    (audios, max_channel, warnings)
}

/// Maps `SDIVIDEO_CTL_*` standard IDs to frame rate, resolution, and aspect ratio.
pub fn video_standard_spec(standard: u32) -> VlcResult<VideoStandardSpec> {
    match standard {
        SDIVIDEO_CTL_BT_601_576I_50HZ => Ok(VideoStandardSpec {
            frame_rate: 25,
            frame_rate_base: 1,
            width: 720,
            height: 576,
            aspect: 4 * VOUT_ASPECT_FACTOR / 3,
        }),
        SDIVIDEO_CTL_SMPTE_296M_720P_50HZ => Ok(VideoStandardSpec {
            frame_rate: 50,
            frame_rate_base: 1,
            width: 1280,
            height: 720,
            aspect: 16 * VOUT_ASPECT_FACTOR / 9,
        }),
        SDIVIDEO_CTL_SMPTE_296M_720P_60HZ => Ok(VideoStandardSpec {
            frame_rate: 60,
            frame_rate_base: 1,
            width: 1280,
            height: 720,
            aspect: 16 * VOUT_ASPECT_FACTOR / 9,
        }),
        SDIVIDEO_CTL_SMPTE_295M_1080I_50HZ
        | SDIVIDEO_CTL_SMPTE_274M_1080I_50HZ
        | SDIVIDEO_CTL_SMPTE_274M_1080PSF_25HZ => Ok(VideoStandardSpec {
            frame_rate: 25,
            frame_rate_base: 1,
            width: 1920,
            height: 1080,
            aspect: 16 * VOUT_ASPECT_FACTOR / 9,
        }),
        SDIVIDEO_CTL_SMPTE_274M_1080I_59_94HZ => Ok(VideoStandardSpec {
            frame_rate: 30_000,
            frame_rate_base: 1001,
            width: 1920,
            height: 1080,
            aspect: 16 * VOUT_ASPECT_FACTOR / 9,
        }),
        SDIVIDEO_CTL_SMPTE_274M_1080I_60HZ => Ok(VideoStandardSpec {
            frame_rate: 30,
            frame_rate_base: 1,
            width: 1920,
            height: 1080,
            aspect: 16 * VOUT_ASPECT_FACTOR / 9,
        }),
        _ => Err(VlcError::Unsupported(format!("unsupported standard {standard}"))),
    }
}

/// Maps `SDIAUDIO_CTL_*` rate codes to sample rate in Hz.
pub fn audio_sample_rate_from_ctl(rate_ctl: u32) -> VlcResult<u32> {
    match rate_ctl {
        SDIAUDIO_CTL_ASYNC_48_KHZ | SDIAUDIO_CTL_SYNC_48_KHZ => Ok(48_000),
        SDIAUDIO_CTL_ASYNC_44_1_KHZ | SDIAUDIO_CTL_SYNC_44_1_KHZ => Ok(44_100),
        SDIAUDIO_CTL_ASYNC_32_KHZ | SDIAUDIO_CTL_SYNC_32_KHZ => Ok(32_000),
        SDIAUDIO_CTL_ASYNC_96_KHZ | SDIAUDIO_CTL_SYNC_96_KHZ => Ok(96_000),
        SDIAUDIO_CTL_ASYNC_FREE_RUNNING | SDIAUDIO_CTL_SYNC_FREE_RUNNING => {
            Err(VlcError::Unsupported(format!("unknown sample rate {rate_ctl}")))
        }
        _ => Err(VlcError::Unsupported(format!("unknown sample rate {rate_ctl}"))),
    }
}

// ---------------------------------------------------------------------------
// HDSDI video chroma unpacking & audio deinterleaving DSP
// ---------------------------------------------------------------------------

/// Unpacks UYVY line for lines `0 [4]` or `1 [4]` into planar I420 `y`, `u`, `v`.
/// Port of upstream `Unpack01`.
pub fn unpack01(line: &[u8], y: &mut [u8], u: &mut [u8], v: &mut [u8]) {
    let pairs = (line.len() / 4).min(y.len() / 2).min(u.len()).min(v.len());
    for i in 0..pairs {
        let base = i * 4;
        u[i] = line[base];
        y[i * 2] = line[base + 1];
        v[i] = line[base + 2];
        y[i * 2 + 1] = line[base + 3];
    }
}

/// Unpacks and vertically filters (3:1 blend with existing chroma) UYVY line for lines `2 [4]`.
/// Port of upstream `Unpack2`.
pub fn unpack2(line: &[u8], y: &mut [u8], u: &mut [u8], v: &mut [u8]) {
    let pairs = (line.len() / 4).min(y.len() / 2).min(u.len()).min(v.len());
    for i in 0..pairs {
        let base = i * 4;
        let tmp_u = 3u16 * u16::from(u[i]) + u16::from(line[base]);
        u[i] = (tmp_u / 4) as u8;
        y[i * 2] = line[base + 1];
        let tmp_v = 3u16 * u16::from(v[i]) + u16::from(line[base + 2]);
        v[i] = (tmp_v / 4) as u8;
        y[i * 2 + 1] = line[base + 3];
    }
}

/// Unpacks and vertically filters (1:3 blend with existing chroma) UYVY line for lines `3 [4]`.
/// Port of upstream `Unpack3`.
pub fn unpack3(line: &[u8], y: &mut [u8], u: &mut [u8], v: &mut [u8]) {
    let pairs = (line.len() / 4).min(y.len() / 2).min(u.len()).min(v.len());
    for i in 0..pairs {
        let base = i * 4;
        let tmp_u = u16::from(u[i]) + 3u16 * u16::from(line[base]);
        u[i] = (tmp_u / 4) as u8;
        y[i * 2] = line[base + 1];
        let tmp_v = u16::from(v[i]) + 3u16 * u16::from(line[base + 2]);
        v[i] = (tmp_v / 4) as u8;
        y[i * 2 + 1] = line[base + 3];
    }
}

/// Extracts stereo S16 samples for one channel pair from an interleaved multi-pair buffer.
/// Port of upstream `SparseCopy`.
pub fn sparse_copy(
    dest: &mut [i16],
    src: &[i16],
    nb_samples: usize,
    offset: usize,
    stride: usize,
) {
    let mut off = offset;
    for i in 0..nb_samples {
        if 2 * i + 1 >= dest.len() || off + 1 >= src.len() {
            break;
        }
        dest[2 * i] = src[off];
        dest[2 * i + 1] = src[off + 1];
        off = off.saturating_add(2 * stride);
    }
}

// ---------------------------------------------------------------------------
// Demuxer state machine (`demux_sys_t`)
// ---------------------------------------------------------------------------

/// Port of `demux_sys_t` and its lifecycle (`Open`, `Close`, `Control`, `InitCapture`,
/// `Capture`, `CloseCapture`, `InitVideo`, `InitAudio`, `HandleVideo`, `HandleAudio`, `StopDecode`).
#[derive(Debug)]
pub struct LinsysHdsdiDemux {
    pub config: HdsdiConfig,

    // Video device reader
    pub link: u32,
    pub standard: u32,
    pub vbuffer_size: usize,

    // Audio device reader
    pub max_channel: i32,
    pub sample_rate: u32,
    pub abuffer_size: usize,

    // Picture & audio timing / geometry
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub width: u32,
    pub height: u32,
    pub aspect: u32,
    pub forced_aspect: u32,
    pub vblock_size: usize,
    pub ablock_size: usize,
    pub next_vdate: VlcTick,
    pub next_adate: VlcTick,
    pub incr: VlcTick,
    pub aincr: VlcTick,

    // ES state
    pub id_video: i32,
    pub es_video: Option<u32>,
    pub audios: [HdsdiAudio; MAX_AUDIOS],

    // Lifecycle & diagnostics
    pub capture_initialized: bool,
    pub stop_requested: bool,
    pub logs: Vec<LogEntry>,
}

impl fmt::Display for LinsysHdsdiDemux {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "LinsysHdsdiDemux(link={}, {}x{}@{}/{}, max_ch={})",
            self.link,
            self.width,
            self.height,
            self.frame_rate,
            self.frame_rate_base,
            self.max_channel
        )
    }
}

impl LinsysHdsdiDemux {
    /// Port of upstream `Open()`.
    pub fn open(config: HdsdiConfig) -> VlcResult<Self> {
        let mut logs = Vec::new();
        let (forced_aspect, aspect) = match parse_aspect_ratio(&config.aspect_ratio) {
            Some(a) => (a, a),
            None => (0, 0),
        };

        let (audios, max_channel, warnings) = parse_audio_config(&config.audio);
        for w in warnings {
            logs.push(LogEntry {
                level: LogLevel::Warn,
                message: w,
            });
        }

        Ok(Self {
            link: config.link,
            id_video: config.id_video,
            config,
            standard: SDIVIDEO_CTL_UNLOCKED,
            vbuffer_size: 0,
            max_channel,
            sample_rate: 0,
            abuffer_size: 0,
            frame_rate: 0,
            frame_rate_base: 0,
            width: 0,
            height: 0,
            aspect,
            forced_aspect,
            vblock_size: 0,
            ablock_size: 0,
            next_vdate: VLC_TICK_INVALID,
            next_adate: VLC_TICK_INVALID,
            incr: 0,
            aincr: 0,
            es_video: None,
            audios,
            capture_initialized: false,
            stop_requested: false,
            logs,
        })
    }

    /// Port of upstream `Close()`.
    pub fn close(
        &mut self,
        backend: &mut dyn SdiDeviceBackend,
        es_out: &mut dyn EsOutput,
    ) {
        self.stop_requested = true;
        if self.capture_initialized {
            self.close_capture(backend, es_out);
        }
    }

    /// Port of upstream `Control()`.
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanPause | DemuxQuery::CanControlPace => Ok(DemuxControlValue::Bool(false)),
            DemuxQuery::GetPtsDelay => {
                Ok(DemuxControlValue::Tick(vlc_tick_from_ms(self.config.live_caching_ms)))
            }
            DemuxQuery::Other(_) => Err(VlcError::Generic("unsupported demux query".to_string())),
        }
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }

    /// Port of upstream `StopDecode()`.
    pub fn stop_decode(&mut self, es_out: &mut dyn EsOutput) {
        if let Some(es_id) = self.es_video.take() {
            es_out.del(es_id);
        }
        for audio in &mut self.audios {
            if audio.channel != -1 {
                if let Some(es_id) = audio.es_id.take() {
                    es_out.del(es_id);
                }
            }
        }
    }

    /// Port of upstream `InitVideo()`.
    pub fn init_video(&mut self, es_out: &mut dyn EsOutput) -> VlcResult<()> {
        self.log(LogLevel::Debug, format!("found standard {}", self.standard));
        let spec = match video_standard_spec(self.standard) {
            Ok(s) => s,
            Err(err) => {
                self.log(LogLevel::Err, format!("unsupported standard {}", self.standard));
                return Err(err);
            }
        };

        self.frame_rate = spec.frame_rate;
        self.frame_rate_base = spec.frame_rate_base;
        self.width = spec.width;
        self.height = spec.height;
        self.aspect = spec.aspect;

        self.next_vdate = START_DATE;
        self.incr = vlc_tick_from_samples(i64::from(self.frame_rate_base), i64::from(self.frame_rate));
        self.vblock_size =
            (self.width as usize) * (self.height as usize) * 3 / 2 + BlockExtension::ENCODED_SIZE;

        let mut fmt = EsFormat::new_video(VLC_CODEC_I420);
        fmt.id = self.id_video;
        if let Some(v) = &mut fmt.video {
            v.frame_rate = self.frame_rate;
            v.frame_rate_base = self.frame_rate_base;
            v.width = self.width;
            v.visible_width = self.width;
            v.height = self.height;
            v.visible_height = self.height;
            let sar_num =
                u64::from(self.aspect) * u64::from(v.height) / u64::from(v.width.max(1));
            v.sar_num = sar_num as u32;
            v.sar_den = VOUT_ASPECT_FACTOR;
        }
        self.es_video = Some(es_out.add(&fmt));
        Ok(())
    }

    /// Port of upstream `InitAudio()`.
    pub fn init_audio(&mut self, es_out: &mut dyn EsOutput) -> VlcResult<()> {
        for i in 0..MAX_AUDIOS {
            let audio = self.audios[i];
            if audio.channel == -1 {
                continue;
            }
            self.log(
                LogLevel::Debug,
                format!(
                    "starting audio {}/{} rate:{} delay:{}",
                    1 + audio.channel / 2,
                    1 + (audio.channel % 2),
                    self.sample_rate,
                    audio.delay
                ),
            );

            let mut fmt = EsFormat::new_audio(VLC_CODEC_S16L);
            fmt.id = audio.id;
            let channels: u16 = 2;
            let bits_per_sample: u16 = 16;
            fmt.audio = Some(AudioEsFormat {
                channels,
                physical_channels: AOUT_CHANS_STEREO,
                rate: self.sample_rate,
                bits_per_sample,
                block_align: channels * bits_per_sample / 8,
            });
            fmt.bitrate = u32::from(channels) * self.sample_rate * u32::from(bits_per_sample);
            self.audios[i].es_id = Some(es_out.add(&fmt));
        }

        self.next_adate = START_DATE;
        self.ablock_size = (self.sample_rate as usize) * 4 * (self.frame_rate_base as usize)
            / (self.frame_rate as usize).max(1);
        self.aincr =
            vlc_tick_from_samples(self.ablock_size as i64, i64::from(self.sample_rate) * 4);
        Ok(())
    }

    /// Port of upstream `HandleVideo()`.
    pub fn handle_video(&mut self, es_out: &mut dyn EsOutput, buffer: &[u8]) -> VlcResult<()> {
        let width = self.width as usize;
        let height = self.height as usize;
        let expected_in = width * height * 2;
        if buffer.len() < expected_in || width % 2 != 0 || height % 4 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid UYVY frame size {} for {}x{}",
                buffer.len(),
                width,
                height
            )));
        }

        let y_plane_size = width * height;
        let uv_plane_size = y_plane_size / 4;
        let total_block_size = y_plane_size + 2 * uv_plane_size + BlockExtension::ENCODED_SIZE;
        let mut out = vec![0u8; total_block_size];

        {
            let (y_plane, rest) = out.split_at_mut(y_plane_size);
            let (u_plane, rest) = rest.split_at_mut(uv_plane_size);
            let (v_plane, _) = rest.split_at_mut(uv_plane_size);
            let line_bytes = width * 2;
            let uv_stride = width / 2;

            for current_line in 0..height {
                let b_field = current_line >= height / 2;
                let field_line = if b_field {
                    current_line - (height + 1) / 2
                } else {
                    current_line
                };
                let real_line = usize::from(b_field) + field_line * 2;
                let line = &buffer[current_line * line_bytes..(current_line + 1) * line_bytes];
                let y_dst = &mut y_plane[width * real_line..width * (real_line + 1)];

                let uv_row = if field_line % 2 == 0 && !b_field {
                    real_line / 2
                } else if field_line % 2 == 0 {
                    real_line / 2 + 1
                } else if !b_field {
                    real_line / 2 - 1
                } else {
                    real_line / 2
                };

                let u_dst = &mut u_plane[uv_stride * uv_row..uv_stride * (uv_row + 1)];
                let v_dst = &mut v_plane[uv_stride * uv_row..uv_stride * (uv_row + 1)];

                if field_line % 2 == 0 {
                    unpack01(line, y_dst, u_dst, v_dst);
                } else if !b_field {
                    unpack2(line, y_dst, u_dst, v_dst);
                } else {
                    unpack3(line, y_dst, u_dst, v_dst);
                }
            }
        }

        let ext = BlockExtension {
            progressive: false,
            nb_fields: 2,
            top_field_first: true,
            aspect: if self.forced_aspect != 0 {
                self.forced_aspect
            } else {
                self.aspect
            },
        };
        let ext_offset = total_block_size - BlockExtension::ENCODED_SIZE;
        out[ext_offset..].copy_from_slice(&ext.to_bytes());

        let mut frame = VlcFrame::new(out);
        frame.dts = self.next_vdate;
        frame.pts = self.next_vdate;
        if let Some(es_id) = self.es_video {
            es_out.send(es_id, frame)?;
        }
        es_out.set_pcr(self.next_vdate);
        self.next_vdate += self.incr;
        Ok(())
    }

    /// Port of upstream `HandleAudio()`.
    pub fn handle_audio(&mut self, es_out: &mut dyn EsOutput, buffer: &[u8]) -> VlcResult<()> {
        let nb_samples = self.ablock_size / 4;
        let stride = usize::try_from(self.max_channel + 1).unwrap_or(1).max(1);
        let src_i16: Vec<i16> = buffer
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();

        for i in 0..MAX_AUDIOS {
            let audio = self.audios[i];
            if audio.channel != -1 {
                if let Some(es_id) = audio.es_id {
                    let mut dest_i16 = vec![0i16; nb_samples * 2];
                    sparse_copy(
                        &mut dest_i16,
                        &src_i16,
                        nb_samples,
                        (audio.channel as usize) * 2,
                        stride,
                    );
                    let mut bytes = Vec::with_capacity(self.ablock_size);
                    for sample in dest_i16 {
                        bytes.extend_from_slice(&sample.to_le_bytes());
                    }

                    let mut frame = VlcFrame::new(bytes);
                    let pts = self.next_adate
                        + vlc_tick_from_samples(i64::from(audio.delay), i64::from(self.sample_rate));
                    frame.dts = pts;
                    frame.pts = pts;
                    frame.length = self.aincr;
                    es_out.send(es_id, frame)?;
                }
            }
        }
        self.next_adate += self.aincr;
        Ok(())
    }

    fn log_video_rx_events(&mut self, events: u32) {
        if events & SDIVIDEO_EVENT_RX_BUFFER != 0 {
            self.log(LogLevel::Warn, "driver receive buffer queue overrun");
        }
        if events & SDIVIDEO_EVENT_RX_FIFO != 0 {
            self.log(LogLevel::Warn, "onboard receive FIFO overrun");
        }
        if events & SDIVIDEO_EVENT_RX_CARRIER != 0 {
            self.log(LogLevel::Warn, "carrier status change");
        }
        if events & SDIVIDEO_EVENT_RX_DATA != 0 {
            self.log(LogLevel::Warn, "data status change");
        }
        if events & SDIVIDEO_EVENT_RX_STD != 0 {
            self.log(LogLevel::Warn, "standard status change");
        }
    }

    fn log_audio_rx_events(&mut self, events: u32) {
        if events & SDIAUDIO_EVENT_RX_BUFFER != 0 {
            self.log(LogLevel::Warn, "driver receive buffer queue overrun");
        }
        if events & SDIAUDIO_EVENT_RX_FIFO != 0 {
            self.log(LogLevel::Warn, "onboard receive FIFO overrun");
        }
        if events & SDIAUDIO_EVENT_RX_CARRIER != 0 {
            self.log(LogLevel::Warn, "carrier status change");
        }
        if events & SDIAUDIO_EVENT_RX_DATA != 0 {
            self.log(LogLevel::Warn, "data status change");
        }
    }

    /// Port of upstream `InitCapture()`.
    pub fn init_capture(
        &mut self,
        backend: &mut dyn SdiDeviceBackend,
        es_out: &mut dyn EsOutput,
    ) -> VlcResult<()> {
        let vdev = format_link_path(SDIVIDEO_DEVICE_FMT, self.link);
        if let Err(err) = backend.open_video(&vdev) {
            self.log(LogLevel::Err, format!("couldn't open device {vdev}"));
            return Err(err);
        }

        // Wait for standard to settle down
        loop {
            let revents = match backend.poll(false) {
                Ok(r) => r,
                Err(_) => continue,
            };

            if revents.video_pri {
                match backend.ioctl_video_rx_get_events() {
                    Err(e) => {
                        self.log(LogLevel::Warn, format!("couldn't SDIVIDEO_IOC_RXGETEVENTS: {e}"));
                    }
                    Ok(val) => {
                        self.log_video_rx_events(val);
                        if val & SDIVIDEO_EVENT_RX_STD != 0 {
                            break;
                        }
                    }
                }
            }

            if revents.stop_event {
                backend.close_video();
                return Err(VlcError::Generic("capture stopped before standard lock".to_string()));
            }
        }

        match backend.ioctl_video_rx_get_vid_status() {
            Ok(std) => self.standard = std,
            Err(e) => {
                self.log(LogLevel::Warn, format!("couldn't SDIVIDEO_IOC_RXGETVIDSTATUS: {e}"));
                backend.close_video();
                return Err(e);
            }
        }
        backend.close_video();

        self.init_video(es_out)?;
        self.vbuffer_size = (self.height as usize) * (self.width as usize) * 2;

        // First open the audio for synchronization reasons
        if self.max_channel != -1 {
            let adev = format_link_path(SDIAUDIO_DEVICE_FMT, self.link);
            if let Err(err) = backend.open_audio(&adev) {
                self.log(LogLevel::Err, format!("couldn't open device {adev}"));
                return Err(err);
            }

            let rate_ctl = match backend.ioctl_audio_rx_get_aud_rate() {
                Ok(r) => r,
                Err(e) => {
                    self.log(LogLevel::Warn, format!("couldn't SDIAUDIO_IOC_RXGETAUDRATE: {e}"));
                    return Err(e);
                }
            };
            self.sample_rate = match audio_sample_rate_from_ctl(rate_ctl) {
                Ok(r) => r,
                Err(e) => {
                    self.log(LogLevel::Err, format!("unknown sample rate {rate_ctl}"));
                    return Err(e);
                }
            };
            backend.close_audio();

            self.init_audio(es_out)?;
            self.abuffer_size = self.ablock_size * usize::try_from(1 + self.max_channel).unwrap_or(1);

            write_ul_sysfs(
                backend,
                SDIAUDIO_SAMPLESIZE_FILE_FMT,
                self.link,
                SDIAUDIO_CTL_AUDSAMP_SZ_16,
            )?;
            write_ul_sysfs(
                backend,
                SDIAUDIO_CHANNELS_FILE_FMT,
                self.link,
                ((self.max_channel + 1) * 2) as u32,
            )?;
            write_ul_sysfs(
                backend,
                SDIAUDIO_BUFSIZE_FILE_FMT,
                self.link,
                self.abuffer_size as u32,
            )?;

            if let Err(err) = backend.open_audio(&adev) {
                self.log(LogLevel::Err, format!("couldn't open device {adev}"));
                return Err(err);
            }
        }

        write_ul_sysfs(backend, SDIVIDEO_MODE_FILE_FMT, self.link, SDIVIDEO_CTL_MODE_UYVY)?;
        write_ul_sysfs(backend, SDIVIDEO_BUFFERS_FILE_FMT, self.link, NB_VBUFFERS)?;
        write_ul_sysfs(
            backend,
            SDIVIDEO_BUFSIZE_FILE_FMT,
            self.link,
            self.vbuffer_size as u32,
        )?;

        if let Err(err) = backend.open_video(&vdev) {
            self.log(LogLevel::Err, format!("couldn't open device {vdev}"));
            return Err(err);
        }

        self.capture_initialized = true;
        Ok(())
    }

    /// Port of upstream `CloseCapture()`.
    pub fn close_capture(
        &mut self,
        backend: &mut dyn SdiDeviceBackend,
        es_out: &mut dyn EsOutput,
    ) {
        self.stop_decode(es_out);
        backend.close_video();
        if self.max_channel != -1 {
            backend.close_audio();
        }
        self.capture_initialized = false;
    }

    /// Port of upstream `Capture()` (single poll/read iteration).
    /// Returns `Ok(true)` to continue capturing, `Ok(false)` when stopped cleanly, or `Err` on failure.
    pub fn capture_step(
        &mut self,
        backend: &mut dyn SdiDeviceBackend,
        es_out: &mut dyn EsOutput,
    ) -> VlcResult<bool> {
        let watch_audio = self.max_channel != -1;
        let revents = match backend.poll(watch_audio) {
            Ok(r) => r,
            Err(_) => return Ok(true),
        };

        if revents.stop_event || self.stop_requested {
            return Ok(false);
        }

        if revents.video_pri {
            match backend.ioctl_video_rx_get_events() {
                Err(e) => {
                    self.log(LogLevel::Warn, format!("couldn't SDIVIDEO_IOC_RXGETEVENTS: {e}"));
                }
                Ok(val) => self.log_video_rx_events(val),
            }
            self.next_adate += CLOCK_GAP;
            self.next_vdate += CLOCK_GAP;
        }

        if watch_audio && revents.audio_pri {
            match backend.ioctl_audio_rx_get_events() {
                Err(e) => {
                    self.log(LogLevel::Warn, format!("couldn't SDIAUDIO_IOC_RXGETEVENTS: {e}"));
                }
                Ok(val) => self.log_audio_rx_events(val),
            }
            self.next_adate += CLOCK_GAP;
            self.next_vdate += CLOCK_GAP;
        }

        if revents.video_in {
            let mut buffer = vec![0u8; self.vbuffer_size];
            if let Err(e) = backend.read_video(&mut buffer) {
                self.log(LogLevel::Warn, format!("couldn't read: {e}"));
                return Err(e);
            }
            self.handle_video(es_out, &buffer)?;
        }

        if watch_audio && revents.audio_in {
            let mut buffer = vec![0u8; self.abuffer_size];
            if let Err(e) = backend.read_audio(&mut buffer) {
                self.log(LogLevel::Warn, format!("couldn't read: {e}"));
                return Err(e);
            }
            self.handle_audio(es_out, &buffer)?;
        }

        Ok(true)
    }

    /// Port of upstream `Demux()` thread loop.
    pub fn run_demux(
        &mut self,
        backend: &mut dyn SdiDeviceBackend,
        es_out: &mut dyn EsOutput,
    ) -> VlcResult<()> {
        self.init_capture(backend, es_out)?;
        loop {
            match self.capture_step(backend, es_out) {
                Ok(true) => continue,
                Ok(false) => break,
                Err(e) => {
                    self.close_capture(backend, es_out);
                    return Err(e);
                }
            }
        }
        self.close_capture(backend, es_out);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Deterministic unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockSdiBackend {
        polls: VecDeque<PollRevents>,
        video_events: VecDeque<u32>,
        video_standard: u32,
        audio_rate_ctl: u32,
        video_frames: VecDeque<Vec<u8>>,
        audio_frames: VecDeque<Vec<u8>>,
        sysfs_writes: Vec<(String, u32)>,
        video_open: bool,
        audio_open: bool,
    }

    impl SdiDeviceBackend for MockSdiBackend {
        fn open_video(&mut self, _path: &str) -> VlcResult<()> {
            self.video_open = true;
            Ok(())
        }
        fn close_video(&mut self) {
            self.video_open = false;
        }
        fn open_audio(&mut self, _path: &str) -> VlcResult<()> {
            self.audio_open = true;
            Ok(())
        }
        fn close_audio(&mut self) {
            self.audio_open = false;
        }
        fn write_sysfs_u32(&mut self, path: &str, value: u32) -> VlcResult<()> {
            self.sysfs_writes.push((path.to_string(), value));
            Ok(())
        }
        fn poll(&mut self, _watch_audio: bool) -> VlcResult<PollRevents> {
            Ok(self.polls.pop_front().unwrap_or(PollRevents {
                stop_event: true,
                ..PollRevents::default()
            }))
        }
        fn ioctl_video_rx_get_events(&mut self) -> VlcResult<u32> {
            Ok(self.video_events.pop_front().unwrap_or(SDIVIDEO_EVENT_RX_STD))
        }
        fn ioctl_video_rx_get_vid_status(&mut self) -> VlcResult<u32> {
            Ok(self.video_standard)
        }
        fn ioctl_audio_rx_get_events(&mut self) -> VlcResult<u32> {
            Ok(0)
        }
        fn ioctl_audio_rx_get_aud_rate(&mut self) -> VlcResult<u32> {
            Ok(self.audio_rate_ctl)
        }
        fn read_video(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let src = self.video_frames.pop_front().ok_or(VlcError::Eof)?;
            let n = buf.len().min(src.len());
            buf[..n].copy_from_slice(&src[..n]);
            Ok(n)
        }
        fn read_audio(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let src = self.audio_frames.pop_front().ok_or(VlcError::Eof)?;
            let n = buf.len().min(src.len());
            buf[..n].copy_from_slice(&src[..n]);
            Ok(n)
        }
    }

    #[test]
    fn parses_audio_config_and_aspect_ratio() {
        let (audios, max_ch, warns) = parse_audio_config("10=1,1:0x14=2,2:bad");
        assert_eq!(max_ch, 3);
        assert_eq!(audios[0].id, 10);
        assert_eq!(audios[0].channel, 0);
        assert_eq!(audios[1].id, 20);
        assert_eq!(audios[1].channel, 3);
        assert_eq!(audios[2].channel, -1);
        assert_eq!(warns.len(), 1);

        assert_eq!(parse_aspect_ratio("16:9"), Some(16 * VOUT_ASPECT_FACTOR / 9));
        assert_eq!(parse_aspect_ratio("4/3"), Some(4 * VOUT_ASPECT_FACTOR / 3));
        assert_eq!(parse_aspect_ratio("16:0"), None);
        assert_eq!(parse_aspect_ratio(""), None);
    }

    #[test]
    fn unpacks_uyvy_lines_and_sparse_copies_audio() {
        let line = [10u8, 20, 30, 40, 50, 60, 70, 80];
        let mut y = [0u8; 4];
        let mut u = [0u8; 2];
        let mut v = [0u8; 2];

        unpack01(&line, &mut y, &mut u, &mut v);
        assert_eq!(y, [20, 40, 60, 80]);
        assert_eq!(u, [10, 50]);
        assert_eq!(v, [30, 70]);

        let line2 = [90u8, 21, 110, 41, 130, 61, 150, 81];
        unpack2(&line2, &mut y, &mut u, &mut v);
        assert_eq!(u, [((3u16 * 10 + 90) / 4) as u8, ((3u16 * 50 + 130) / 4) as u8]);
        assert_eq!(v, [((3u16 * 30 + 110) / 4) as u8, ((3u16 * 70 + 150) / 4) as u8]);

        unpack3(&line2, &mut y, &mut u, &mut v);
        assert_eq!(u, [((30u16 + 3 * 90) / 4) as u8, ((70u16 + 3 * 130) / 4) as u8]);
        assert_eq!(v, [((50u16 + 3 * 110) / 4) as u8, ((90u16 + 3 * 150) / 4) as u8]);

        // 2 stereo pairs interleaved (stride = 2), extracting pair 1 (offset = 2)
        let src: [i16; 8] = [1, 2, 100, -100, 3, 4, 200, -200];
        let mut dst = [0i16; 4];
        sparse_copy(&mut dst, &src, 2, 2, 2);
        assert_eq!(dst, [100, -100, 200, -200]);
    }

    #[test]
    fn handle_video_produces_i420_with_block_extension() {
        let mut demux = LinsysHdsdiDemux::open(HdsdiConfig::default()).unwrap();
        let mut es_out = RecordingEsOutput::default();
        demux.standard = SDIVIDEO_CTL_BT_601_576I_50HZ;
        demux.init_video(&mut es_out).unwrap();

        assert_eq!(demux.width, 720);
        assert_eq!(demux.height, 576);
        assert_eq!(demux.incr, vlc_tick_from_ms(40));

        // Override to a tiny 4x4 frame to verify interlaced line routing cleanly
        demux.width = 4;
        demux.height = 4;
        let uyvy = vec![0x80u8; 4 * 4 * 2];
        demux.handle_video(&mut es_out, &uyvy).unwrap();

        assert_eq!(es_out.sent.len(), 1);
        assert_eq!(es_out.pcrs, vec![START_DATE]);
        let (_, frame) = &es_out.sent[0];
        assert_eq!(frame.pts, START_DATE);
        assert_eq!(frame.data.len(), 4 * 4 * 3 / 2 + BlockExtension::ENCODED_SIZE);
        let ext = BlockExtension::from_bytes(
            &frame.data[frame.data.len() - BlockExtension::ENCODED_SIZE..],
        )
        .unwrap();
        assert!(!ext.progressive);
        assert!(ext.top_field_first);
        assert_eq!(ext.nb_fields, 2);
        assert_eq!(ext.aspect, 4 * VOUT_ASPECT_FACTOR / 3);
    }

    #[test]
    fn run_demux_lifecycle_and_control_queries() {
        let cfg = HdsdiConfig {
            link: 1,
            id_video: 7,
            aspect_ratio: "16:9".to_string(),
            audio: "11=1,1".to_string(),
            live_caching_ms: 250,
        };
        let mut demux = LinsysHdsdiDemux::open(cfg).unwrap();

        assert_eq!(demux.control(DemuxQuery::CanPause).unwrap(), DemuxControlValue::Bool(false));
        assert_eq!(
            demux.control(DemuxQuery::CanControlPace).unwrap(),
            DemuxControlValue::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlValue::Tick(vlc_tick_from_ms(250))
        );
        assert!(demux.control(DemuxQuery::Other(999)).is_err());

        let mut backend = MockSdiBackend {
            polls: VecDeque::from([
                PollRevents {
                    video_pri: true,
                    ..PollRevents::default()
                },
                PollRevents {
                    video_pri: true,
                    audio_in: true,
                    ..PollRevents::default()
                },
                PollRevents {
                    stop_event: true,
                    ..PollRevents::default()
                },
            ]),
            video_events: VecDeque::from([SDIVIDEO_EVENT_RX_STD, SDIVIDEO_EVENT_RX_FIFO]),
            video_standard: SDIVIDEO_CTL_SMPTE_274M_1080I_59_94HZ,
            audio_rate_ctl: SDIAUDIO_CTL_SYNC_48_KHZ,
            video_frames: VecDeque::new(),
            // 48000 * 4 * 1001 / 30000 = 6406 bytes
            audio_frames: VecDeque::from([vec![0x11u8; 6406]]),
            sysfs_writes: Vec::new(),
            video_open: false,
            audio_open: false,
        };
        let mut es_out = RecordingEsOutput::default();

        demux.run_demux(&mut backend, &mut es_out).unwrap();
        assert!(!backend.video_open);
        assert!(!backend.audio_open);
        assert_eq!(es_out.added.len(), 2);
        assert_eq!(es_out.deleted.len(), 2);
        assert_eq!(es_out.sent.len(), 1);
        // Video PRI during capture bumped next_adate by CLOCK_GAP before reading audio
        assert_eq!(es_out.sent[0].1.pts, START_DATE + CLOCK_GAP);
        assert_eq!(
            backend.sysfs_writes,
            vec![
                ("/sys/class/sdiaudio/sdiaudiorx1/sample_size".to_string(), 16),
                ("/sys/class/sdiaudio/sdiaudiorx1/channels".to_string(), 2),
                ("/sys/class/sdiaudio/sdiaudiorx1/bufsize".to_string(), 6406),
                ("/sys/class/sdivideo/sdivideorx1/mode".to_string(), 0),
                ("/sys/class/sdivideo/sdivideorx1/buffers".to_string(), 2),
                (
                    "/sys/class/sdivideo/sdivideorx1/bufsize".to_string(),
                    1920 * 1080 * 2
                ),
            ]
        );
    }
}
