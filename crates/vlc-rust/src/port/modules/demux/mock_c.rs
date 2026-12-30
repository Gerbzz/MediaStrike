//! Pure-Rust port of `videolan/vlc` `modules/demux/mock.c` (mock access demux).
//!
//! Upstream source: `modules/demux/mock.c`
//! Copyright (C) 2018 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//! GNU General Public License (GPL-2.0-or-later).

use std::f64::consts::TAU;
use std::fmt;

use crate::prelude::*;

/// Default PTS delay matching VLC `DEFAULT_PTS_DELAY` (300 ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Maximum number of picture planes (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Palette indices for `RGBP` / `YUVP` mock video frames.
pub const PALETTE_RED: usize = 0;
pub const PALETTE_GREEN: usize = 1;
pub const PALETTE_BLUE: usize = 2;
pub const PALETTE_BLACK: usize = 3;

/// Packed RGBA palette entries in memory order.
pub const RGB_PALETTE: [[u8; 4]; 4] = [
    [0xFF, 0x00, 0x00, 0xFF], // PALETTE_RED
    [0x00, 0xFF, 0x00, 0xFF], // PALETTE_GREEN
    [0x00, 0x00, 0xFF, 0xFF], // PALETTE_BLUE
    [0x00, 0x00, 0x00, 0xFF], // PALETTE_BLACK
];

/// Packed YUVA palette entries in memory order.
pub const YUV_PALETTE: [[u8; 4]; 4] = [
    [0x4C, 0x54, 0xFF, 0xFF], // PALETTE_RED
    [0x95, 0x2B, 0x15, 0xFF], // PALETTE_GREEN
    [0x1D, 0xFF, 0x6B, 0xFF], // PALETTE_BLUE
    [0x00, 0x80, 0x80, 0xFF], // PALETTE_BLACK
];

pub const GLYPH_COLS: usize = 6;
pub const GLYPH_ROWS: usize = 10;

/// 6x10 glyph bitmaps indexed by `PALETTE_RED` (0 -> 'R'), `PALETTE_GREEN` (1 -> 'G'),
/// and `PALETTE_BLUE` (2 -> 'B').
pub const GLYPH10_BITMAP: [[u8; GLYPH_ROWS]; 3] = [
    // [PALETTE_RED] = 'R' (U+0052)
    [0xfc, 0xfc, 0xcc, 0xcc, 0xf0, 0xf0, 0xcc, 0xcc, 0xcc, 0xcc],
    // [PALETTE_GREEN] = 'G' (U+0047)
    [0xfc, 0xfc, 0xc0, 0xc0, 0xcc, 0xcc, 0xcc, 0xcc, 0xfc, 0xfc],
    // [PALETTE_BLUE] = 'B' (U+0042)
    [0xfc, 0xfc, 0xcc, 0xcc, 0xf0, 0xf0, 0xcc, 0xcc, 0xfc, 0xfc],
];

// Codec / Chroma FourCC constants used by `mock.c`.
pub const CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const CODEC_YUY2: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const CODEC_J420: VlcFourcc = VlcFourcc::from_bytes(*b"J420");
pub const CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const CODEC_RGB15: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const CODEC_RGB16: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const CODEC_BMP: VlcFourcc = VlcFourcc::from_bytes(*b"bmp ");

/// Video orientation values matching `video_orientation_t`.
pub const ORIENT_TOP_LEFT: u32 = 0;
pub const ORIENT_TOP_RIGHT: u32 = 1;
pub const ORIENT_BOTTOM_LEFT: u32 = 2;
pub const ORIENT_BOTTOM_RIGHT: u32 = 3;
pub const ORIENT_LEFT_TOP: u32 = 4;
pub const ORIENT_LEFT_BOTTOM: u32 = 5;
pub const ORIENT_RIGHT_TOP: u32 = 6;
pub const ORIENT_RIGHT_BOTTOM: u32 = 7;
pub const ORIENT_NORMAL: u32 = ORIENT_TOP_LEFT;

/// Input update flags (`INPUT_UPDATE_TITLE`, `INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// Channel map masks indexed by channel count (`vlc_chan_maps`).
pub const VLC_CHAN_MAPS: [u32; 10] = [
    0,
    0x0004,                                                         // 1: Center
    0x0003,                                                         // 2: Left | Right
    0x0007,                                                         // 3: L | R | C
    0x0033,                                                         // 4: L | R | RL | RR
    0x0037,                                                         // 5: L | R | C | RL | RR
    0x003F,                                                         // 6: 5.1
    0x033F,                                                         // 7: 6.1
    0x063F,                                                         // 8: 7.1
    0x06FF,                                                         // 9: 8.1
];

/// Chroma plane layout descriptor matching `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub pixel_size: usize,
    pub pixel_bits: u32,
    pub is_yuv: bool,
    pub plane_den: [(u32, u32); 4],
}

/// Returns chroma plane and pixel geometry for common VLC chromas.
pub fn get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    if chroma == CODEC_I420 || chroma == CODEC_YV12 || chroma == CODEC_J420 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 12,
            is_yuv: true,
            plane_den: [(1, 1), (2, 2), (2, 2), (1, 1)],
        })
    } else if chroma == CODEC_I422 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 16,
            is_yuv: true,
            plane_den: [(1, 1), (2, 1), (2, 1), (1, 1)],
        })
    } else if chroma == CODEC_I444 {
        Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            pixel_bits: 24,
            is_yuv: true,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_NV12 || chroma == CODEC_NV21 {
        Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            pixel_bits: 12,
            is_yuv: true,
            plane_den: [(1, 1), (1, 2), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_YUY2 || chroma == CODEC_UYVY {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            pixel_bits: 16,
            is_yuv: true,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_RGBP {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: false,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_YUVP {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_GREY {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: true,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_RGB15 {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            pixel_bits: 15,
            is_yuv: false,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_RGB16 {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            pixel_bits: 16,
            is_yuv: false,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_RGB24 {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            pixel_bits: 24,
            is_yuv: false,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else if chroma == CODEC_RGB32
        || chroma == CODEC_RGBA
        || chroma == CODEC_BGRA
        || chroma == CODEC_ARGB
        || chroma == CODEC_ABGR
    {
        Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            pixel_bits: 32,
            is_yuv: false,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        })
    } else {
        None
    }
}

/// Returns bits per sample for linear PCM audio codecs (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format == CODEC_U8 || format == CODEC_S8 {
        8
    } else if format == CODEC_S16L || format == CODEC_S16B {
        16
    } else if format == CODEC_S24L || format == CODEC_S24B {
        24
    } else if format == CODEC_S32L || format == CODEC_S32B || format == CODEC_FL32 {
        32
    } else if format == CODEC_FL64 {
        64
    } else {
        0
    }
}

/// Converts a tick duration to audio sample count (`samples_from_vlc_tick`).
pub const fn samples_from_vlc_tick(t: VlcTick, rate: u32) -> i64 {
    t.saturating_mul(rate as i64) / CLOCK_FREQ
}

/// Converts a frame rate (frames per second) to tick duration (`vlc_tick_rate_duration`).
pub fn vlc_tick_rate_duration(frame_rate: f32) -> VlcTick {
    if frame_rate <= 0.0 {
        0
    } else {
        (CLOCK_FREQ as f64 / frame_rate as f64) as VlcTick
    }
}

/// Exact rational frame-date accumulator matching VLC `date_t`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct VlcDate {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl VlcDate {
    /// Initializes a `VlcDate` (`date_Init`).
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.i_divider_num = num;
        self.i_divider_den = den;
        self.i_remainder = 0;
    }

    /// Sets the current timestamp (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.i_remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances by `count` frame intervals (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.i_divider_num == 0 {
            return self.date;
        }
        let mut dividend = (count as u64)
            .saturating_mul(self.i_divider_den as u64)
            .saturating_mul(CLOCK_FREQ as u64);
        dividend = dividend.saturating_add(self.i_remainder as u64);
        let num = self.i_divider_num as u64;
        self.date = self.date.saturating_add((dividend / num) as VlcTick);
        self.i_remainder = (dividend % num) as u32;
        self.date
    }
}

/// Parses an integer string using C `strtoll(..., 0)` base semantics (`0x` hex, `0` octal, decimal).
fn parse_c_i64(s: &str) -> Option<(i64, &str)> {
    let trimmed = s.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut idx = 0;
    let neg = match bytes[0] {
        b'-' => {
            idx += 1;
            true
        }
        b'+' => {
            idx += 1;
            false
        }
        _ => false,
    };
    if idx >= bytes.len() {
        return None;
    }

    let (radix, start) = if idx + 1 < bytes.len()
        && bytes[idx] == b'0'
        && (bytes[idx + 1] == b'x' || bytes[idx + 1] == b'X')
    {
        (16u32, idx + 2)
    } else if bytes[idx] == b'0' && idx + 1 < bytes.len() && bytes[idx + 1].is_ascii_digit() {
        (8u32, idx + 1)
    } else {
        (10u32, idx)
    };

    let mut end = start;
    while end < bytes.len() {
        let c = bytes[end] as char;
        if c.to_digit(radix).is_some() {
            end += 1;
        } else {
            break;
        }
    }

    if end == start {
        if radix == 8 {
            // Single "0"
            return Some((0, &trimmed[idx + 1..]));
        }
        return None;
    }

    let digits = &trimmed[start..end];
    let mag = i128::from_str_radix(digits, radix).ok()?;
    let signed = if neg { -mag } else { mag };
    let val = i64::try_from(signed).ok()?;
    Some((val, &trimmed[end..]))
}

/// Port of `var_InheritFourcc` space-padding behavior.
pub fn parse_inherited_fourcc(val: Option<&str>) -> VlcFourcc {
    let Some(s) = val else {
        return VlcFourcc(0);
    };
    if s.len() > 4 {
        return VlcFourcc(0);
    }
    let mut buf = [b' '; 4];
    for (dst, &src) in buf.iter_mut().zip(s.as_bytes().iter()) {
        *dst = src;
    }
    VlcFourcc::from_bytes(buf)
}

/// Port of `var_Read_vlc_fourcc_t`.
pub fn var_read_fourcc(val: Option<&str>) -> VlcFourcc {
    let Some(s) = val else {
        return VlcFourcc(0);
    };
    let mut buf = [0u8; 4];
    for (dst, &src) in buf.iter_mut().zip(s.as_bytes().iter().take(4)) {
        *dst = src;
    }
    VlcFourcc::from_bytes(buf)
}

/// Port of `var_Read_bool`.
pub fn var_read_bool(val: Option<&str>) -> bool {
    let Some(s) = val else {
        return false;
    };
    if let Some((v, _)) = parse_c_i64(s) {
        return v != 0;
    }
    s.eq_ignore_ascii_case("true") || s.eq_ignore_ascii_case("yes")
}

/// Port of `var_Read_integer` / `var_Read_vlc_tick_t`.
pub fn var_read_integer(val: Option<&str>) -> i64 {
    val.and_then(|s| parse_c_i64(s).map(|(v, _)| v)).unwrap_or(0)
}

/// Port of `var_Read_unsigned`.
pub fn var_read_unsigned(val: Option<&str>) -> u32 {
    let v = var_read_integer(val);
    if v >= 0 && v < u32::MAX as i64 {
        v as u32
    } else {
        u32::MAX
    }
}

/// Port of `var_Read_ssize`.
pub fn var_read_ssize(val: Option<&str>) -> isize {
    let v = var_read_integer(val);
    if v >= 0 { v as isize } else { -1 }
}

/// Port of `var_Read_float`.
pub fn var_read_float(val: Option<&str>) -> f32 {
    val.and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0)
}

/// Audio track mock options (`OPTIONS_AUDIO`).
#[derive(Debug, Clone, PartialEq)]
pub struct MockAudioOptions {
    pub packetized: bool,
    pub add_track_at: VlcTick,
    pub channels: u32,
    pub format: VlcFourcc,
    pub rate: u32,
    pub sample_length: VlcTick,
    pub sinewave: bool,
    pub sinewave_frequency: u32,
    pub sinewave_amplitude: f32,
}

impl Default for MockAudioOptions {
    fn default() -> Self {
        Self {
            packetized: true,
            add_track_at: VLC_TICK_INVALID,
            channels: 2,
            format: CODEC_FL32,
            rate: 48_000,
            sample_length: vlc_tick_from_ms(40),
            sinewave: true,
            sinewave_frequency: 500,
            sinewave_amplitude: 0.2,
        }
    }
}

/// Video track mock options (`OPTIONS_VIDEO`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockVideoOptions {
    pub packetized: bool,
    pub add_track_at: VlcTick,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub colorbar: bool,
    pub orientation: u32,
    pub image_count: u32,
}

impl Default for MockVideoOptions {
    fn default() -> Self {
        Self {
            packetized: true,
            add_track_at: VLC_TICK_INVALID,
            chroma: CODEC_I420,
            width: 640,
            height: 480,
            frame_rate: 25,
            frame_rate_base: 1,
            colorbar: false,
            orientation: ORIENT_NORMAL,
            image_count: 0,
        }
    }
}

/// Subtitle track mock options (`OPTIONS_SUB`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MockSubOptions {
    pub packetized: bool,
    pub add_track_at: VlcTick,
    pub format: VlcFourcc,
    pub page: u32,
}

impl Default for MockSubOptions {
    fn default() -> Self {
        Self {
            packetized: true,
            add_track_at: VLC_TICK_INVALID,
            format: CODEC_SUBT,
            page: 0,
        }
    }
}

/// Global mock demuxer options (`OPTIONS_GLOBAL`).
#[derive(Debug, Clone, PartialEq)]
pub struct MockGlobalOptions {
    pub node_count: isize,
    pub length: VlcTick,
    pub report_length: bool,
    pub audio_track_count: isize,
    pub video_track_count: isize,
    pub sub_track_count: isize,
    pub input_sample_length: VlcTick,
    pub title_count: isize,
    pub chapter_count: isize,
    pub null_names: bool,
    pub program_count: isize,
    pub attachment_count: isize,
    pub can_seek: bool,
    pub can_pause: bool,
    pub can_control_pace: bool,
    pub can_control_rate: bool,
    pub can_record: bool,
    pub error: bool,
    pub pts_delay: VlcTick,
    pub pts_offset: VlcTick,
    pub time_offset: VlcTick,
    pub discontinuities: Option<String>,
    pub config: Option<String>,
}

impl Default for MockGlobalOptions {
    fn default() -> Self {
        Self {
            node_count: 0,
            length: vlc_tick_from_ms(5000),
            report_length: true,
            audio_track_count: 0,
            video_track_count: 0,
            sub_track_count: 0,
            input_sample_length: vlc_tick_from_ms(40),
            title_count: 0,
            chapter_count: 0,
            null_names: false,
            program_count: 0,
            attachment_count: 0,
            can_seek: true,
            can_pause: true,
            can_control_pace: true,
            can_control_rate: true,
            can_record: true,
            error: false,
            pts_delay: DEFAULT_PTS_DELAY,
            pts_offset: 0,
            time_offset: 0,
            discontinuities: None,
            config: None,
        }
    }
}

/// Complete configuration bundle for `MockDemuxer`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MockOptions {
    pub global: MockGlobalOptions,
    pub audio: MockAudioOptions,
    pub video: MockVideoOptions,
    pub sub: MockSubOptions,
}

/// Video format subset (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub orientation: u32,
    pub palette: Option<[[u8; 4]; 4]>,
}

/// Audio format subset (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl AudioFormat {
    /// Port of `aout_FormatPrepare`.
    pub fn prepare(&mut self) {
        self.bits_per_sample = aout_bits_per_sample(self.format);
        self.channels = self.physical_channels.count_ones();
        self.frame_length = 1;
        self.bytes_per_frame = (self.bits_per_sample / 8) * self.channels;
    }
}

/// Teletext subtitle parameters (`es_format_t.subs.teletext`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TeletextFormat {
    pub magazine: u8,
    pub page: u8,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub packetized: bool,
    pub audio: AudioFormat,
    pub video: VideoFormat,
    pub teletext: TeletextFormat,
}

/// Track-specific option variant.
#[derive(Debug, Clone, PartialEq)]
pub enum TrackOptions {
    Audio(MockAudioOptions),
    Video(MockVideoOptions),
    Sub(MockSubOptions),
}

impl TrackOptions {
    pub fn add_track_at(&self) -> VlcTick {
        match self {
            Self::Audio(o) => o.add_track_at,
            Self::Video(o) => o.add_track_at,
            Self::Sub(o) => o.add_track_at,
        }
    }
}

/// A mock elementary stream track (`struct mock_track`).
#[derive(Debug, Clone, PartialEq)]
pub struct MockTrack {
    pub fmt: EsFormat,
    pub es_id: Option<usize>,
    pub options: TrackOptions,
}

/// A PCR discontinuity trigger (`struct pcr_point`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PcrPoint {
    pub oldpcr: VlcTick,
    pub newpcr: VlcTick,
}

/// Seekpoint / chapter entry (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Seekpoint {
    pub name: Option<String>,
    pub time_offset: VlcTick,
}

/// Input title entry (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub seekpoints: Vec<Seekpoint>,
}

/// Input attachment entry (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Directory sub-item created by `Readdir`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MockSubItem {
    pub url: String,
    pub name: String,
}

/// Demuxer step status (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
    Error,
}

/// Control queries corresponding to `DEMUX_*` in `Control()` and `ReaddirControl()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    GetMeta,
    GetSignal,
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    TestAndClearFlags(u32),
    GetTitle,
    GetSeekpoint,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetNormalTime,
    GetTime,
    SetTime(VlcTick),
    GetTitleInfo,
    SetGroupDefault,
    SetGroupAll,
    SetGroupList,
    SetEs,
    SetEsList,
    SetNextDemuxTime,
    GetFps,
    HasUnsupportedMeta,
    GetAttachments,
    CanRecord,
    SetRecordState(bool),
    CanControlRate,
    SetRate(f32),
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    GetType,
}

/// Control responses returned by `MockDemuxer::control`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlResponse {
    Ack,
    Bool(bool),
    Int(i32),
    Flags(u32),
    Tick(VlcTick),
    Position(f64),
    Meta(VlcMeta),
    TitleInfo {
        titles: Vec<InputTitle>,
        title_offset: i32,
        seekpoint_offset: i32,
    },
    Attachments(Vec<InputAttachment>),
}

/// Output sink trait abstracting `es_out_t` (`es_out_Add`, `es_out_Send`, `es_out_SetPCR`, `es_out_Del`).
pub trait MockEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> VlcResult<usize>;
    fn del_es(&mut self, id: usize);
    fn send_es(&mut self, id: usize, frame: VlcFrame) -> VlcResult<()>;
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// In-memory ES output sink useful for deterministic testing and inspection.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOut {
    pub tracks: Vec<EsFormat>,
    pub deleted_tracks: Vec<usize>,
    pub packets: Vec<(usize, VlcFrame)>,
    pub pcrs: Vec<VlcTick>,
    pub fail_on_add: bool,
}

impl MockEsOut for RecordingEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> VlcResult<usize> {
        if self.fail_on_add {
            return Err(VlcError::Generic("es_out_Add failed".into()));
        }
        let id = self.tracks.len();
        self.tracks.push(fmt.clone());
        Ok(id)
    }

    fn del_es(&mut self, id: usize) {
        self.deleted_tracks.push(id);
    }

    fn send_es(&mut self, id: usize, frame: VlcFrame) -> VlcResult<()> {
        self.packets.push((id, frame));
        Ok(())
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }
}

/// Picture plane layout used during video frame generation.
#[derive(Debug, Clone, Eq, PartialEq)]
struct PicturePlane {
    lines: usize,
    pitch: usize,
    visible_lines: usize,
    visible_pitch: usize,
    pixel_pitch: usize,
}

/// Parses `;`-separated `mock-` location parameters while respecting `{...}` braces.
pub fn parse_location_params(location: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let bytes = location.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b';' if depth == 0 => {
                if let Some(pair) = split_kv(&location[start..i]) {
                    out.push(pair);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < location.len() {
        if let Some(pair) = split_kv(&location[start..]) {
            out.push(pair);
        }
    }
    out
}

fn split_kv(segment: &str) -> Option<(String, String)> {
    let seg = segment.trim();
    if seg.is_empty() {
        return None;
    }
    let eq = seg.find('=')?;
    let key = seg[..eq].trim().to_string();
    let val = seg[eq + 1..].trim().to_string();
    Some((key, val))
}

/// Applies parsed `key=value` location parameters onto `MockOptions`.
pub fn apply_location_params(opts: &mut MockOptions, params: &[(String, String)]) {
    for (k, v) in params {
        let key = k.strip_prefix("mock-").unwrap_or(k.as_str());
        match key {
            // Global options
            "node_count" => opts.global.node_count = var_read_ssize(Some(v)),
            "length" => opts.global.length = var_read_integer(Some(v)),
            "report_length" => opts.global.report_length = var_read_bool(Some(v)),
            "audio_track_count" => opts.global.audio_track_count = var_read_ssize(Some(v)),
            "video_track_count" => opts.global.video_track_count = var_read_ssize(Some(v)),
            "sub_track_count" => opts.global.sub_track_count = var_read_ssize(Some(v)),
            "input_sample_length" => opts.global.input_sample_length = var_read_integer(Some(v)),
            "title_count" => opts.global.title_count = var_read_ssize(Some(v)),
            "chapter_count" => opts.global.chapter_count = var_read_ssize(Some(v)),
            "null_names" => opts.global.null_names = var_read_bool(Some(v)),
            "program_count" => opts.global.program_count = var_read_ssize(Some(v)),
            "attachment_count" => opts.global.attachment_count = var_read_ssize(Some(v)),
            "can_seek" => opts.global.can_seek = var_read_bool(Some(v)),
            "can_pause" => opts.global.can_pause = var_read_bool(Some(v)),
            "can_control_pace" => opts.global.can_control_pace = var_read_bool(Some(v)),
            "can_control_rate" => opts.global.can_control_rate = var_read_bool(Some(v)),
            "can_record" => opts.global.can_record = var_read_bool(Some(v)),
            "error" => opts.global.error = var_read_bool(Some(v)),
            "pts_delay" => opts.global.pts_delay = var_read_unsigned(Some(v)) as VlcTick,
            "pts_offset" => opts.global.pts_offset = var_read_unsigned(Some(v)) as VlcTick,
            "time_offset" => opts.global.time_offset = var_read_ssize(Some(v)) as VlcTick,
            "discontinuities" => opts.global.discontinuities = Some(v.clone()),
            "config" => opts.global.config = Some(v.clone()),
            // Audio suboptions
            "audio_packetized" => opts.audio.packetized = var_read_bool(Some(v)),
            "audio_add_track_at" => opts.audio.add_track_at = var_read_integer(Some(v)),
            "audio_channels" => opts.audio.channels = var_read_unsigned(Some(v)),
            "audio_format" => opts.audio.format = parse_inherited_fourcc(Some(v)),
            "audio_rate" => opts.audio.rate = var_read_unsigned(Some(v)),
            "audio_sample_length" => opts.audio.sample_length = var_read_integer(Some(v)),
            "audio_sinewave" => opts.audio.sinewave = var_read_bool(Some(v)),
            "audio_sinewave_frequency" => {
                opts.audio.sinewave_frequency = var_read_integer(Some(v)) as u32;
            }
            "audio_sinewave_amplitude" => opts.audio.sinewave_amplitude = var_read_float(Some(v)),
            // Video suboptions
            "video_packetized" => opts.video.packetized = var_read_bool(Some(v)),
            "video_add_track_at" => opts.video.add_track_at = var_read_integer(Some(v)),
            "video_chroma" => opts.video.chroma = parse_inherited_fourcc(Some(v)),
            "video_width" => opts.video.width = var_read_unsigned(Some(v)),
            "video_height" => opts.video.height = var_read_unsigned(Some(v)),
            "video_frame_rate" => opts.video.frame_rate = var_read_unsigned(Some(v)),
            "video_frame_rate_base" => opts.video.frame_rate_base = var_read_unsigned(Some(v)),
            "video_colorbar" => opts.video.colorbar = var_read_bool(Some(v)),
            "video_orientation" => opts.video.orientation = var_read_unsigned(Some(v)),
            "video_image_count" => opts.video.image_count = var_read_unsigned(Some(v)),
            // Sub suboptions
            "sub_packetized" => opts.sub.packetized = var_read_bool(Some(v)),
            "sub_add_track_at" => opts.sub.add_track_at = var_read_integer(Some(v)),
            "sub_format" => opts.sub.format = parse_inherited_fourcc(Some(v)),
            "sub_page" => opts.sub.page = var_read_integer(Some(v)) as u32,
            _ => {}
        }
    }
}

/// Parses `discontinuities` string (`"(old1,new1)(old2,new2)..."`).
pub fn parse_discontinuities(input: &str) -> VlcResult<Vec<PcrPoint>> {
    let pcr_count = input.bytes().filter(|&b| b == b',').count();
    if pcr_count == 0 {
        return Err(VlcError::InvalidArg(
            "ParseDiscontinuities: 0 points parsed".into(),
        ));
    }

    let mut points = Vec::with_capacity(pcr_count);
    for chunk in input.split('(') {
        if chunk.is_empty() {
            continue;
        }
        let Some((oldpcrval, rest)) = parse_c_i64(chunk) else {
            return Err(VlcError::InvalidArg(format!(
                "ParseDiscontinuities: invalid first value: '{chunk}'"
            )));
        };
        if !rest.starts_with(',') {
            return Err(VlcError::InvalidArg(format!(
                "ParseDiscontinuities: invalid first value: '{chunk}'"
            )));
        }
        let rest_after_comma = &rest[1..];
        let Some((newpcrval, after_new)) = parse_c_i64(rest_after_comma) else {
            return Err(VlcError::InvalidArg(format!(
                "ParseDiscontinuities: invalid second value: '{rest_after_comma}'"
            )));
        };
        if !after_new.starts_with(')') {
            return Err(VlcError::InvalidArg(format!(
                "ParseDiscontinuities: invalid second value: '{rest_after_comma}'"
            )));
        }

        points.push(PcrPoint {
            oldpcr: VLC_TICK_0 + oldpcrval,
            newpcr: VLC_TICK_0 + newpcrval,
        });
    }

    if points.is_empty() {
        return Err(VlcError::InvalidArg(
            "ParseDiscontinuities: 0 points parsed".into(),
        ));
    }

    Ok(points)
}

/// Strips `node_count=...` and `node[...]{...}` from a `mock://` URL (`StripNodeParams`).
pub fn strip_node_params(original_url: &str) -> Option<String> {
    let mut url = original_url.to_string();

    // Strip "node_count=xxx" case-insensitively
    let lower = url.to_ascii_lowercase();
    if let Some(start) = lower.find("node_count=") {
        let rest = &url[start..];
        let end_rel = match rest.find(';') {
            Some(semi) => semi + 1,
            None => rest.len(),
        };
        url.replace_range(start..start + end_rel, "");
    }

    // Strip "node[xxx]{xxx}"
    loop {
        let lower_loop = url.to_ascii_lowercase();
        let Some(start) = lower_loop.find("node[") else {
            break;
        };
        let rest = &url[start..];
        let open_brace = rest.find('{')?;
        let close_rel = rest[open_brace..].find('}')?;
        let mut end_rel = open_brace + close_rel + 1;
        if rest.as_bytes().get(end_rel) == Some(&b';') {
            end_rel += 1;
        }
        url.replace_range(start..start + end_rel, "");
    }

    Some(url)
}

/// Parses a `config_chain` entry list from `mock-config`, converting `+` to `:` first.
pub fn parse_config_chains(raw_config: &str) -> Vec<(String, Vec<(String, String)>)> {
    let normalized: String = raw_config
        .chars()
        .map(|c| if c == '+' { ':' } else { c })
        .collect();
    let mut result = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;

    for (i, b) in normalized.bytes().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b':' if depth == 0 => {
                if let Some(entry) = parse_single_chain_entry(&normalized[start..i]) {
                    result.push(entry);
                }
                start = i + 1;
            }
            _ => {}
        }
    }
    if start < normalized.len() {
        if let Some(entry) = parse_single_chain_entry(&normalized[start..]) {
            result.push(entry);
        }
    }
    result
}

fn parse_single_chain_entry(entry: &str) -> Option<(String, Vec<(String, String)>)> {
    let trimmed = entry.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(open) = trimmed.find('{') {
        let name = trimmed[..open].trim().to_string();
        let close = trimmed[open + 1..].rfind('}')?;
        let inner = &trimmed[open + 1..open + 1 + close];
        let mut kvs = Vec::new();
        for part in inner.split(',') {
            if let Some(kv) = split_kv(part) {
                kvs.push(kv);
            }
        }
        Some((name, kvs))
    } else {
        Some((trimmed.to_string(), Vec::new()))
    }
}

fn parse_indexed_track_target(config_name: &str) -> Option<(EsCategory, u32)> {
    for (prefix, cat) in [
        ("audio[", EsCategory::Audio),
        ("video[", EsCategory::Video),
        ("sub[", EsCategory::Spu),
    ] {
        if let Some(rest) = config_name.strip_prefix(prefix) {
            if let Some(close) = rest.find(']') {
                if close + 1 == rest.len() {
                    if let Ok(idx) = rest[..close].parse::<u32>() {
                        return Some((cat, idx));
                    }
                }
            }
        }
    }
    None
}

/// Builds a minimal uncompressed 24-bit BMP buffer (`CreateAttachment`).
fn encode_bmp_rgb24(width: u32, height: u32, fill: u8) -> Vec<u8> {
    let row_unpadded = width as usize * 3;
    let row_stride = (row_unpadded + 3) & !3;
    let pixel_bytes = row_stride * height as usize;
    let file_size = 54 + pixel_bytes;
    let mut buf = Vec::with_capacity(file_size);
    // BITMAPFILEHEADER (14 bytes)
    buf.extend_from_slice(b"BM");
    buf.extend_from_slice(&(file_size as u32).to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes());
    buf.extend_from_slice(&(width as i32).to_le_bytes());
    buf.extend_from_slice(&(height as i32).to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&24u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.resize(file_size, fill);
    buf
}

/// Stateful pure-Rust port of VLC's `mock` demuxer (`struct demux_sys`).
#[derive(Debug, Clone)]
pub struct MockDemuxer {
    pub tracks: Vec<MockTrack>,
    pub clock: VlcTick,
    pub audio_pts: VlcTick,
    pub video_date: VlcDate,
    pub current_title: i32,
    pub chapter_gap: VlcTick,
    pub current_chapter: i32,
    pub bar_colors: [[u8; PICTURE_PLANE_MAX]; PICTURE_PLANE_MAX],
    pub b_colors: bool,
    pub updates: u32,
    pub options: MockOptions,
    pub url: String,
    pub art_url: Option<String>,
    pub pcr_points: Vec<PcrPoint>,
    pub next_pcr_index: usize,
    pub eof_requested: bool,
    pub is_readdir_mode: bool,
    /// Last pace delay simulated when `can_control_pace == false`.
    pub last_pace_delay: VlcTick,
}

impl MockDemuxer {
    /// Opens a `MockDemuxer` from a VLC `mock://` location/URL string.
    ///
    /// Mirrors `Open()` in `modules/demux/mock.c`.
    pub fn open(location: &str, full_url: Option<&str>) -> VlcResult<Self> {
        let mut opts = MockOptions::default();
        let params = parse_location_params(location);
        apply_location_params(&mut opts, &params);
        let url_str = full_url
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("mock://{location}"));
        Self::open_with_options(opts, url_str)
    }

    /// Opens a `MockDemuxer` using explicit `MockOptions`.
    pub fn open_with_options(mut options: MockOptions, url: impl Into<String>) -> VlcResult<Self> {
        let url = url.into();

        if options.global.node_count > 0 {
            return Ok(Self {
                tracks: Vec::new(),
                clock: VLC_TICK_INVALID,
                audio_pts: VLC_TICK_INVALID,
                video_date: VlcDate::default(),
                current_title: 0,
                chapter_gap: VLC_TICK_INVALID,
                current_chapter: 0,
                bar_colors: [[0; PICTURE_PLANE_MAX]; PICTURE_PLANE_MAX],
                b_colors: false,
                updates: 0,
                options,
                url,
                art_url: None,
                pcr_points: Vec::new(),
                next_pcr_index: 0,
                eof_requested: false,
                is_readdir_mode: true,
                last_pace_delay: 0,
            });
        }

        if options.global.chapter_count > 0 && options.global.title_count == 0 {
            options.global.title_count += 1;
        }

        let length_ok = options.global.length >= 0;
        let tracks_ok = options.global.video_track_count >= 0
            && options.global.audio_track_count >= 0
            && options.global.sub_track_count >= 0;
        let titles_ok = options.global.title_count >= 0;
        let chapters_ok = options.global.chapter_count >= 0;
        let programs_ok = options.global.program_count >= 0;

        if !length_ok {
            return Err(VlcError::Generic("Invalid length".into()));
        }
        if !tracks_ok {
            return Err(VlcError::Generic("Invalid track count".into()));
        }
        if !titles_ok {
            return Err(VlcError::Generic("Invalid title count".into()));
        }
        if !chapters_ok {
            return Err(VlcError::Generic("Invalid chapter count".into()));
        }
        if !programs_ok {
            return Err(VlcError::Generic("Invalid program count".into()));
        }

        if options.global.program_count == 0 {
            options.global.program_count = 1;
        }

        let track_count = (options.global.video_track_count
            + options.global.audio_track_count
            + options.global.sub_track_count)
            * options.global.program_count;

        let mut tracks = Vec::with_capacity(track_count as usize);
        let tracks_count_map = [
            (EsCategory::Audio, options.global.audio_track_count),
            (EsCategory::Video, options.global.video_track_count),
            (EsCategory::Spu, options.global.sub_track_count),
        ];

        for i in 0..options.global.program_count {
            for &(cat, count) in &tracks_count_map {
                for k in 0..count {
                    let id = ((i as i32) << 10) + (k as i32);
                    let group = i as i32;
                    let track_opts = match cat {
                        EsCategory::Audio => TrackOptions::Audio(options.audio.clone()),
                        EsCategory::Video => TrackOptions::Video(options.video.clone()),
                        EsCategory::Spu => TrackOptions::Sub(options.sub.clone()),
                        _ => unreachable!(),
                    };
                    tracks.push(MockTrack {
                        fmt: EsFormat {
                            cat,
                            id,
                            group,
                            ..Default::default()
                        },
                        es_id: None,
                        options: track_opts,
                    });
                }
            }
        }

        let pcr_points = match options.global.discontinuities.as_deref() {
            Some(disc) => parse_discontinuities(disc)?,
            None => Vec::new(),
        };

        let mut demuxer = Self {
            tracks,
            clock: VLC_TICK_0 + options.global.pts_offset,
            audio_pts: VLC_TICK_INVALID,
            video_date: VlcDate::default(),
            current_title: 0,
            chapter_gap: if options.global.chapter_count > 0 {
                options.global.length / options.global.chapter_count as VlcTick
            } else {
                VLC_TICK_INVALID
            },
            current_chapter: 0,
            bar_colors: [[0; PICTURE_PLANE_MAX]; PICTURE_PLANE_MAX],
            b_colors: false,
            updates: 0,
            options,
            url,
            art_url: None,
            pcr_points,
            next_pcr_index: 0,
            eof_requested: false,
            is_readdir_mode: false,
            last_pace_delay: 0,
        };

        if let Some(cfg) = demuxer.options.global.config.clone() {
            for (name, kvs) in parse_config_chains(&cfg) {
                demuxer.update_track_configuration(&name, &kvs)?;
            }
        }

        for idx in 0..demuxer.tracks.len() {
            demuxer.configure_track(idx)?;
        }

        demuxer.set_audio_pts(demuxer.clock);
        if demuxer.options.global.video_track_count > 0
            || demuxer.options.global.sub_track_count > 0
        {
            demuxer.video_date.init(
                demuxer.options.video.frame_rate,
                demuxer.options.video.frame_rate_base,
            );
            demuxer.set_video_pts(VLC_TICK_0 + demuxer.options.global.pts_offset);
        }

        Ok(demuxer)
    }

    /// Initializes initial ES tracks into `es_out` (`CheckAndCreateTracksEs` at `VLC_TICK_0`).
    pub fn init_es(&mut self, es_out: &mut dyn MockEsOut) -> VlcResult<bool> {
        self.check_and_create_tracks_es(VLC_TICK_0, es_out)
    }

    /// Releases active ES tracks from `es_out` (`Close()`).
    pub fn close(&mut self, es_out: &mut dyn MockEsOut) {
        for track in &mut self.tracks {
            if let Some(id) = track.es_id.take() {
                es_out.del_es(id);
            }
        }
    }

    fn get_mock_track_by_id_mut(
        &mut self,
        cat: EsCategory,
        id: u32,
    ) -> Option<&mut MockTrack> {
        let mut current = 0u32;
        for track in &mut self.tracks {
            if track.fmt.cat != cat {
                continue;
            }
            if id == current {
                return Some(track);
            }
            current += 1;
        }
        None
    }

    fn override_track_options(track: &mut MockTrack, kvs: &[(String, String)]) {
        for (name, value) in kvs {
            match &mut track.options {
                TrackOptions::Video(v) => match name.as_str() {
                    "packetized" => v.packetized = var_read_bool(Some(value)),
                    "add_track_at" => v.add_track_at = var_read_integer(Some(value)),
                    "chroma" => v.chroma = var_read_fourcc(Some(value)),
                    "width" => v.width = var_read_unsigned(Some(value)),
                    "height" => v.height = var_read_unsigned(Some(value)),
                    "frame_rate" => v.frame_rate = var_read_unsigned(Some(value)),
                    "frame_rate_base" => v.frame_rate_base = var_read_unsigned(Some(value)),
                    "colorbar" => v.colorbar = var_read_bool(Some(value)),
                    "orientation" => v.orientation = var_read_unsigned(Some(value)),
                    "image_count" => v.image_count = var_read_unsigned(Some(value)),
                    _ => {}
                },
                TrackOptions::Audio(a) => match name.as_str() {
                    "packetized" => a.packetized = var_read_bool(Some(value)),
                    "add_track_at" => a.add_track_at = var_read_integer(Some(value)),
                    "channels" => a.channels = var_read_unsigned(Some(value)),
                    "format" => a.format = var_read_fourcc(Some(value)),
                    "rate" => a.rate = var_read_unsigned(Some(value)),
                    "sample_length" => a.sample_length = var_read_integer(Some(value)),
                    "sinewave" => a.sinewave = var_read_bool(Some(value)),
                    "sinewave_frequency" => {
                        a.sinewave_frequency = var_read_integer(Some(value)) as u32;
                    }
                    "sinewave_amplitude" => a.sinewave_amplitude = var_read_float(Some(value)),
                    _ => {}
                },
                TrackOptions::Sub(s) => match name.as_str() {
                    "packetized" => s.packetized = var_read_bool(Some(value)),
                    "add_track_at" => s.add_track_at = var_read_integer(Some(value)),
                    "format" => s.format = var_read_fourcc(Some(value)),
                    "page" => s.page = var_read_integer(Some(value)) as u32,
                    _ => {}
                },
            }
        }
    }

    fn update_track_configuration(
        &mut self,
        config_name: &str,
        kvs: &[(String, String)],
    ) -> VlcResult<()> {
        if let Some((cat, track_id)) = parse_indexed_track_target(config_name) {
            let Some(track) = self.get_mock_track_by_id_mut(cat, track_id) else {
                return Err(VlcError::Generic(format!(
                    "mock track {config_name} not found"
                )));
            };
            Self::override_track_options(track, kvs);
        }
        Ok(())
    }

    fn configure_track(&mut self, idx: usize) -> VlcResult<()> {
        let track_options = self.tracks[idx].options.clone();
        match track_options {
            TrackOptions::Audio(opts) => Self::configure_audio_track(&opts, &mut self.tracks[idx].fmt),
            TrackOptions::Video(opts) => {
                let mut bar_colors = self.bar_colors;
                let mut b_colors = self.b_colors;
                Self::configure_video_track(
                    &opts,
                    &mut self.tracks[idx].fmt,
                    &mut bar_colors,
                    &mut b_colors,
                )?;
                self.bar_colors = bar_colors;
                self.b_colors = b_colors;
                Ok(())
            }
            TrackOptions::Sub(opts) => Self::configure_sub_track(&opts, &mut self.tracks[idx].fmt),
        }
    }

    fn configure_video_track(
        options: &MockVideoOptions,
        fmt: &mut EsFormat,
        bar_colors: &mut [[u8; PICTURE_PLANE_MAX]; PICTURE_PLANE_MAX],
        b_colors: &mut bool,
    ) -> VlcResult<()> {
        let desc = get_chroma_description(options.chroma);
        let chroma = match desc {
            Some(d) if d.plane_count > 0 => options.chroma,
            _ => VlcFourcc(0),
        };

        let frame_rate_ok = options.frame_rate != 0
            && options.frame_rate != u32::MAX
            && options.frame_rate_base != 0
            && options.frame_rate_base != u32::MAX;
        let chroma_ok = chroma.0 != 0;
        let size_ok = options.width != u32::MAX && options.height != u32::MAX;

        if !frame_rate_ok {
            return Err(VlcError::Generic("Invalid video frame rate".into()));
        }
        if !chroma_ok {
            return Err(VlcError::Generic("Invalid video chroma".into()));
        }
        if !size_ok {
            return Err(VlcError::Generic("Invalid video size".into()));
        }
        if options.orientation > ORIENT_RIGHT_BOTTOM {
            return Err(VlcError::Generic(format!(
                "Invalid orientation value {}",
                options.orientation
            )));
        }

        if chroma == CODEC_RGBP {
            fmt.video.palette = Some(RGB_PALETTE);
        } else if chroma == CODEC_YUVP {
            fmt.video.palette = Some(YUV_PALETTE);
        }

        fmt.codec = chroma;
        fmt.video.chroma = chroma;
        fmt.video.width = options.width;
        fmt.video.visible_width = options.width;
        fmt.video.height = options.height;
        fmt.video.visible_height = options.height;
        fmt.video.frame_rate = options.frame_rate;
        fmt.video.frame_rate_base = options.frame_rate_base;
        fmt.video.orientation = options.orientation;
        fmt.packetized = options.packetized;

        if let Some(d) = desc {
            if options.colorbar && !d.is_yuv && d.plane_count == 1 {
                *b_colors = true;
                let bars = d.pixel_size.max(3).min(PICTURE_PLANE_MAX);
                for (bar, slot) in bar_colors.iter_mut().enumerate().take(bars) {
                    *slot = [0; PICTURE_PLANE_MAX];
                    if d.pixel_bits == 15 {
                        let val: u16 = match bar {
                            0 => 0x1F << 10,
                            1 => 0x1F << 5,
                            2 => 0x1F,
                            _ => 0,
                        };
                        let le = val.to_le_bytes();
                        slot[0] = le[0];
                        slot[1] = le[1];
                    } else if d.pixel_bits == 16 {
                        let val: u16 = match bar {
                            0 => 0x1F << 11,
                            1 => 0x3F << 5,
                            2 => 0x1F,
                            _ => 0,
                        };
                        let le = val.to_le_bytes();
                        slot[0] = le[0];
                        slot[1] = le[1];
                    } else if d.pixel_bits == 32 || d.pixel_bits == 24 {
                        slot[bar] = 0xFF;
                    } else {
                        *b_colors = false;
                    }
                }
            }
        }

        Ok(())
    }

    fn configure_audio_track(options: &MockAudioOptions, fmt: &mut EsFormat) -> VlcResult<()> {
        let rate_ok = options.rate > 0 && options.rate != u32::MAX;
        let format_ok = aout_bits_per_sample(options.format) != 0;
        let channels_ok =
            options.channels > 0 && (options.channels as usize) < VLC_CHAN_MAPS.len();

        if !rate_ok {
            return Err(VlcError::Generic("Invalid audio rate".into()));
        }
        if !format_ok {
            return Err(VlcError::Generic("Invalid audio format".into()));
        }
        if !channels_ok {
            return Err(VlcError::Generic("Invalid audio channels".into()));
        }
        if options.sinewave && options.format != CODEC_FL32 {
            return Err(VlcError::Generic(
                "audio sinewave works only with fl32 format".into(),
            ));
        }

        fmt.codec = options.format;
        fmt.audio.format = options.format;
        fmt.audio.rate = options.rate;
        fmt.audio.physical_channels = VLC_CHAN_MAPS[options.channels as usize];
        fmt.audio.prepare();
        fmt.packetized = options.packetized;
        Ok(())
    }

    fn configure_sub_track(options: &MockSubOptions, fmt: &mut EsFormat) -> VlcResult<()> {
        fmt.codec = options.format;
        fmt.teletext.magazine = ((options.page / 100) % 10) as u8;
        fmt.teletext.page = ((((options.page / 10) % 10) << 4) + (options.page % 10)) as u8;
        fmt.packetized = options.packetized;
        Ok(())
    }

    fn set_audio_pts(&mut self, pts: VlcTick) {
        if self.options.global.audio_track_count == 0 {
            return;
        }
        let sample_len = self.options.audio.sample_length.max(1);
        let rel = (pts - VLC_TICK_0).max(0);
        let rounded = ((rel + sample_len - 1) / sample_len) * sample_len;
        self.audio_pts = rounded + VLC_TICK_0;
    }

    fn set_video_pts(&mut self, pts: VlcTick) {
        if self.options.global.video_track_count == 0
            && self.options.global.sub_track_count == 0
        {
            return;
        }
        let rate = self.options.video.frame_rate as f32 / self.options.video.frame_rate_base as f32;
        let frame_duration = vlc_tick_rate_duration(rate).max(1);
        let rel = (pts - VLC_TICK_0).max(0);
        let nb_frames = ((rel + frame_duration - 1) / frame_duration) as u32;
        self.video_date.set(VLC_TICK_0);
        self.video_date.increment(nb_frames);
    }

    fn update_clock(&mut self) {
        let has_audio = self.options.global.audio_track_count > 0;
        let has_video_or_sub =
            self.options.global.video_track_count > 0 || self.options.global.sub_track_count > 0;

        if has_audio && has_video_or_sub {
            self.clock = self.audio_pts.min(self.video_date.get());
        } else if has_audio {
            self.clock = self.audio_pts;
        } else if has_video_or_sub {
            self.clock = self.video_date.get();
        }

        let max_clock = VLC_TICK_0 + self.options.global.pts_offset + self.options.global.length;
        if self.clock > max_clock {
            self.clock = max_clock;
        }
    }

    fn set_time(&mut self, time: VlcTick) {
        let clamped = time.max(VLC_TICK_0);
        self.set_video_pts(clamped);
        self.set_audio_pts(clamped);
        self.update_clock();
    }

    fn check_and_create_tracks_es(
        &mut self,
        pts: VlcTick,
        es_out: &mut dyn MockEsOut,
    ) -> VlcResult<bool> {
        let mut created = false;
        let pts_offset = self.options.global.pts_offset;
        for track in &mut self.tracks {
            let add_at = track.options.add_track_at();
            if track.es_id.is_some()
                || (add_at != VLC_TICK_INVALID && (pts - VLC_TICK_0 - pts_offset) < add_at)
            {
                continue;
            }
            let id = es_out.add_es(&track.fmt)?;
            track.es_id = Some(id);
            created = true;
        }
        Ok(created)
    }

    fn generate_audio_sinewave(
        audio_pts: VlcTick,
        track: &MockTrack,
        audio_opts: &MockAudioOptions,
        nb_samples: u32,
        out_bytes: &mut [u8],
    ) {
        let rate = track.fmt.audio.rate as f64;
        let channels = track.fmt.audio.channels as usize;
        let delta = 1.0 / rate;
        let mut audio_pts_sec = audio_pts as f64 / CLOCK_FREQ as f64;
        let amp = audio_opts.sinewave_amplitude as f64;
        let freq = audio_opts.sinewave_frequency as f64;

        let mut offset = 0usize;
        for _ in 0..nb_samples {
            let sample = (amp * (TAU * freq * audio_pts_sec).sin()) as f32;
            audio_pts_sec += delta;
            let sample_bytes = sample.to_ne_bytes();
            for _ in 0..channels {
                if offset + 4 <= out_bytes.len() {
                    out_bytes[offset..offset + 4].copy_from_slice(&sample_bytes);
                    offset += 4;
                }
            }
        }
    }

    fn create_audio_block(
        audio_pts: VlcTick,
        track: &MockTrack,
        audio_opts: &MockAudioOptions,
        length: VlcTick,
    ) -> VlcFrame {
        let samples = samples_from_vlc_tick(length, track.fmt.audio.rate).max(0);
        let frame_len = track.fmt.audio.frame_length.max(1) as i64;
        let bytes = (samples / frame_len) * track.fmt.audio.bytes_per_frame as i64;
        let mut data = vec![0u8; bytes.max(0) as usize];

        if audio_opts.sinewave && track.fmt.audio.format == CODEC_FL32 {
            Self::generate_audio_sinewave(
                audio_pts,
                track,
                audio_opts,
                samples as u32,
                &mut data,
            );
        }

        let mut frame = VlcFrame::new(data);
        frame.nb_samples = samples as u32;
        frame
    }

    fn create_video_block(
        b_colors: bool,
        bar_colors: &[[u8; PICTURE_PLANE_MAX]; PICTURE_PLANE_MAX],
        track: &MockTrack,
        pts: VlcTick,
    ) -> VlcFrame {
        let vfmt = &track.fmt.video;
        let desc = get_chroma_description(vfmt.chroma).unwrap_or(ChromaDescription {
            plane_count: 1,
            pixel_size: 1,
            pixel_bits: 8,
            is_yuv: false,
            plane_den: [(1, 1), (1, 1), (1, 1), (1, 1)],
        });

        let mut planes = Vec::with_capacity(desc.plane_count);
        let mut total_len = 0usize;
        for i in 0..desc.plane_count {
            let (den_x, den_y) = desc.plane_den[i];
            let visible_lines = (vfmt.visible_height as usize).div_ceil(den_y as usize);
            let lines = (vfmt.height as usize).div_ceil(den_y as usize);
            let visible_pitch =
                (vfmt.visible_width as usize).div_ceil(den_x as usize) * desc.pixel_size;
            let pitch = (vfmt.width as usize).div_ceil(den_x as usize) * desc.pixel_size;
            total_len += lines * pitch;
            planes.push(PicturePlane {
                lines,
                pitch,
                visible_lines,
                visible_pitch,
                pixel_pitch: desc.pixel_size,
            });
        }

        let range: i64 = if vfmt.palette.is_some() { 3 } else { 255 };
        let delay_ms = 2550 / range;
        let pixel = ((pts / vlc_tick_from_ms(delay_ms)) % range) as u8;

        let mut data = vec![if b_colors { 0u8 } else { pixel }; total_len];

        if b_colors && !planes.is_empty() {
            let p0 = &planes[0];
            let bars = p0.pixel_pitch.max(3);
            let lines_per_color = p0.visible_lines / bars;
            for bar in 0..bars {
                for y in (bar * lines_per_color)..((bar + 1) * lines_per_color) {
                    if y >= p0.lines {
                        break;
                    }
                    let mut x = 0usize;
                    while x < p0.visible_pitch {
                        let dst = y * p0.pitch + x;
                        let copy_len = p0.pixel_pitch.min(data.len().saturating_sub(dst));
                        data[dst..dst + copy_len].copy_from_slice(&bar_colors[bar][..copy_len]);
                        x += p0.pixel_pitch;
                    }
                }
            }
        }

        if vfmt.palette.is_some()
            && (pixel as usize) < PALETTE_BLACK
            && !planes.is_empty()
            && !data.is_empty()
        {
            let p0 = &planes[0];
            let incx = p0.pitch / GLYPH_COLS / 2;
            let incy = p0.lines / GLYPH_ROWS / 2;
            let mut row_offset = 0usize;
            for y in 0..GLYPH_ROWS {
                let row_bits = GLYPH10_BITMAP[pixel as usize][y];
                for _ in 0..incy {
                    let mut q = row_offset;
                    for x in 0..GLYPH_COLS {
                        let mask = 0x80u8 >> x;
                        let fill = if (row_bits & mask) != 0 {
                            PALETTE_BLACK as u8
                        } else {
                            pixel
                        };
                        let end = (q + incx).min(data.len());
                        if q < end {
                            data[q..end].fill(fill);
                        }
                        q += incx;
                    }
                    row_offset += p0.visible_pitch;
                }
            }
        }

        VlcFrame::new(data)
    }

    fn create_sub_block(pts: VlcTick) -> VlcFrame {
        let mut bytes = format!("subtitle @ {pts}").into_bytes();
        bytes.push(0); // NUL terminator as in C `strlen(text) + 1`
        VlcFrame::new(bytes)
    }

    fn demux_audio(
        &mut self,
        step_length: VlcTick,
        end_pts: VlcTick,
        es_out: &mut dyn MockEsOut,
    ) -> VlcResult<()> {
        while self.audio_pts < end_pts {
            for idx in 0..self.tracks.len() {
                let Some(es_id) = self.tracks[idx].es_id else {
                    continue;
                };
                if self.tracks[idx].fmt.cat != EsCategory::Audio {
                    continue;
                }
                let audio_opts = match &self.tracks[idx].options {
                    TrackOptions::Audio(a) => a.clone(),
                    _ => continue,
                };
                let mut frame =
                    Self::create_audio_block(self.audio_pts, &self.tracks[idx], &audio_opts, step_length);
                frame.length = step_length;
                frame.pts = self.audio_pts;
                frame.dts = self.audio_pts;
                es_out.send_es(es_id, frame)?;
            }
            self.audio_pts += step_length;
        }
        Ok(())
    }

    fn demux_video(&mut self, end_pts: VlcTick, es_out: &mut dyn MockEsOut) -> VlcResult<()> {
        loop {
            let current_pts = self.video_date.get();
            if current_pts >= end_pts {
                break;
            }
            let next_pts = self.video_date.increment(1);
            let frame_duration = next_pts - current_pts;

            for idx in 0..self.tracks.len() {
                let Some(es_id) = self.tracks[idx].es_id else {
                    continue;
                };
                let mut frame = match self.tracks[idx].fmt.cat {
                    EsCategory::Video => {
                        if let TrackOptions::Video(ref mut vopts) = self.tracks[idx].options {
                            if vopts.image_count >= 1 {
                                vopts.image_count -= 1;
                                if vopts.image_count == 0 {
                                    self.eof_requested = true;
                                }
                            }
                        }
                        Self::create_video_block(
                            self.b_colors,
                            &self.bar_colors,
                            &self.tracks[idx],
                            current_pts,
                        )
                    }
                    EsCategory::Spu => Self::create_sub_block(current_pts),
                    _ => continue,
                };
                frame.length = frame_duration;
                frame.pts = current_pts;
                frame.dts = current_pts;
                es_out.send_es(es_id, frame)?;
            }
        }
        Ok(())
    }

    /// Executes one demux step (`Demux()` in `modules/demux/mock.c`).
    pub fn demux(&mut self, es_out: &mut dyn MockEsOut) -> DemuxStatus {
        if self.options.global.error {
            return DemuxStatus::Error;
        }

        let created = match self.check_and_create_tracks_es(self.clock, es_out) {
            Ok(c) => c,
            Err(_) => return DemuxStatus::Error,
        };

        if self.pcr_points.len() > self.next_pcr_index {
            let pt = self.pcr_points[self.next_pcr_index];
            if self.clock >= pt.oldpcr {
                self.audio_pts = pt.newpcr;
                self.clock = pt.newpcr;
                if self.options.global.video_track_count > 0
                    || self.options.global.sub_track_count > 0
                {
                    self.video_date.set(pt.newpcr);
                }
                self.next_pcr_index += 1;
            }
        }

        let prev_pts = self.clock;
        self.update_clock();

        if self.chapter_gap > 0 {
            let chapter_index = ((self.clock - VLC_TICK_0 - self.options.global.pts_offset)
                / self.chapter_gap) as i32;
            if chapter_index != self.current_chapter {
                self.updates |= INPUT_UPDATE_SEEKPOINT;
                self.current_chapter = chapter_index;
            }
        }

        if !self.options.global.can_control_pace {
            let delay = self.clock - prev_pts;
            self.last_pace_delay = delay - delay / 1000;
        } else {
            self.last_pace_delay = 0;
        }

        es_out.set_pcr(self.clock);

        let video_step_length = if self.options.global.video_track_count == 0
            && self.options.global.sub_track_count == 0
        {
            0
        } else {
            let rate = self.options.video.frame_rate as f32
                / self.options.video.frame_rate_base as f32;
            vlc_tick_rate_duration(rate)
        };

        let audio_step_length = if self.options.global.audio_track_count > 0 {
            self.options.audio.sample_length
        } else {
            0
        };

        let step_length = audio_step_length.max(video_step_length);

        let mut eof = !created;
        if self.options.global.audio_track_count > 0 {
            let end_pts =
                (step_length + self.clock - VLC_TICK_0).min(self.options.global.length);
            if self.demux_audio(audio_step_length, end_pts, es_out).is_err() {
                return DemuxStatus::Error;
            }
            if self.audio_pts - VLC_TICK_0 + audio_step_length <= self.options.global.length {
                eof = false;
            }
        }

        if self.options.global.video_track_count > 0 || self.options.global.sub_track_count > 0 {
            let end_pts = (step_length + self.clock - VLC_TICK_0 - self.options.global.pts_offset)
                .min(self.options.global.length);
            if self.demux_video(end_pts, es_out).is_err() {
                return DemuxStatus::Error;
            }
            if self.video_date.get() - VLC_TICK_0 - self.options.global.pts_offset + video_step_length
                <= self.options.global.length
            {
                eof = false;
            }
        }

        if step_length == 0 {
            self.clock += self.options.global.input_sample_length;
            if self.clock - VLC_TICK_0 - self.options.global.pts_offset
                + self.options.global.input_sample_length
                <= self.options.global.length
            {
                eof = false;
            }
        }

        if self.eof_requested {
            return DemuxStatus::Eof;
        }

        if eof {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Generates sub-items when `node_count > 0` (`Readdir()`).
    pub fn readdir(&self) -> VlcResult<Vec<MockSubItem>> {
        let default_url = strip_node_params(&self.url)
            .ok_or_else(|| VlcError::Generic("Failed to strip node params".into()))?;
        let mut items = Vec::with_capacity(self.options.global.node_count.max(0) as usize);

        for i in 0..self.options.global.node_count {
            let needle = format!("node[{i}]{{");
            let item_url = if let Some(pos) = self.url.find(&needle) {
                let start = pos + needle.len();
                let close = self.url[start..]
                    .find('}')
                    .ok_or_else(|| VlcError::InvalidArg("Unterminated node block".into()))?;
                format!("mock://{}", &self.url[start..start + close])
            } else {
                default_url.clone()
            };
            items.push(MockSubItem {
                url: item_url,
                name: format!("submock[{i}]"),
            });
        }
        Ok(items)
    }

    fn create_title(&self, idx: usize) -> InputTitle {
        let name = if self.options.global.null_names {
            None
        } else {
            Some(format!("Mock Title {idx}"))
        };
        let mut seekpoints = Vec::with_capacity(self.options.global.chapter_count.max(0) as usize);
        for i in 0..self.options.global.chapter_count {
            let sp_name = if self.options.global.null_names {
                None
            } else {
                Some(format!("Mock Chapter {idx}-{i}"))
            };
            seekpoints.push(Seekpoint {
                name: sp_name,
                time_offset: i as VlcTick * self.chapter_gap,
            });
        }
        InputTitle {
            name,
            length: self.options.global.length,
            seekpoints,
        }
    }

    fn create_attachment(prefix_name: &str, index: usize) -> InputAttachment {
        let name = format!("{prefix_name} {index}");
        let data = encode_bmp_rgb24(100, 100, 0x80);
        InputAttachment {
            name,
            mime: "image/bmp".into(),
            description: "Mock Attach Desc".into(),
            data,
        }
    }

    fn get_attachments(&mut self) -> VlcResult<Vec<InputAttachment>> {
        let count = self.options.global.attachment_count;
        if count <= 0 {
            return Err(VlcError::Generic("No attachments".into()));
        }
        let mut attachments = Vec::with_capacity(count as usize);
        for i in 0..count as usize {
            let attach = Self::create_attachment("Mock Attach", i);
            if self.art_url.is_none() {
                self.art_url = Some(format!("attachment://{}", attach.name));
            }
            attachments.push(attach);
        }
        Ok(attachments)
    }

    fn create_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        meta.set("artist", "VideoLAN");
        meta.set("genre", "Best Media Player");
        if let Some(ref art) = self.art_url {
            meta.set("art_url", art);
        }
        meta
    }

    /// Handles demuxer control queries (`Control()` and `ReaddirControl()`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlResponse> {
        if self.is_readdir_mode {
            return match query {
                DemuxQuery::HasUnsupportedMeta => Ok(DemuxControlResponse::Bool(false)),
                _ => Err(VlcError::Generic("unsupported in readdir mode".into())),
            };
        }

        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlResponse::Bool(self.options.global.can_seek)),
            DemuxQuery::CanPause => Ok(DemuxControlResponse::Bool(self.options.global.can_pause)),
            DemuxQuery::CanControlPace => Ok(DemuxControlResponse::Bool(
                self.options.global.can_control_pace,
            )),
            DemuxQuery::GetPtsDelay => {
                Ok(DemuxControlResponse::Tick(self.options.global.pts_delay))
            }
            DemuxQuery::GetMeta => Ok(DemuxControlResponse::Meta(self.create_meta())),
            DemuxQuery::SetPauseState(_) => {
                if self.options.global.can_pause {
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("cannot pause".into()))
                }
            }
            DemuxQuery::SetTitle(new_title) => {
                if self.options.global.title_count > 0 {
                    if (new_title as isize) >= self.options.global.title_count || new_title < 0 {
                        return Err(VlcError::Generic("invalid title".into()));
                    }
                    self.current_title = new_title;
                    self.set_time(VLC_TICK_0);
                    self.updates |= INPUT_UPDATE_TITLE;
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("no titles".into()))
                }
            }
            DemuxQuery::SetSeekpoint(seekpoint_idx) => {
                if self.chapter_gap != VLC_TICK_INVALID
                    && (seekpoint_idx as isize) < self.options.global.chapter_count
                    && seekpoint_idx >= 0
                {
                    let target = seekpoint_idx as VlcTick * self.chapter_gap + VLC_TICK_0;
                    self.set_time(target);
                    self.current_chapter = seekpoint_idx;
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("invalid seekpoint".into()))
                }
            }
            DemuxQuery::TestAndClearFlags(mask) => {
                let matched = mask & self.updates;
                self.updates &= !matched;
                Ok(DemuxControlResponse::Flags(matched))
            }
            DemuxQuery::GetTitle => {
                if self.options.global.title_count > 0 {
                    Ok(DemuxControlResponse::Int(self.current_title))
                } else {
                    Err(VlcError::Generic("no titles".into()))
                }
            }
            DemuxQuery::GetSeekpoint => {
                if self.chapter_gap != VLC_TICK_INVALID {
                    Ok(DemuxControlResponse::Int(self.current_chapter))
                } else {
                    Err(VlcError::Generic("no chapters".into()))
                }
            }
            DemuxQuery::GetPosition => {
                let pos = (self.clock - VLC_TICK_0 - self.options.global.pts_offset) as f64
                    / self.options.global.length as f64;
                Ok(DemuxControlResponse::Position(pos))
            }
            DemuxQuery::SetPosition(pos) => {
                if !self.options.global.can_seek {
                    return Err(VlcError::Generic("cannot seek".into()));
                }
                let time = (pos * self.options.global.length as f64) as VlcTick + VLC_TICK_0;
                self.set_time(time);
                Ok(DemuxControlResponse::Ack)
            }
            DemuxQuery::GetLength => {
                if !self.options.global.report_length {
                    return Err(VlcError::Generic("length not reported".into()));
                }
                Ok(DemuxControlResponse::Tick(self.options.global.length))
            }
            DemuxQuery::GetNormalTime => Ok(DemuxControlResponse::Tick(
                VLC_TICK_0 + self.options.global.pts_offset,
            )),
            DemuxQuery::GetTime => Ok(DemuxControlResponse::Tick(
                self.options.global.time_offset + self.clock
                    - VLC_TICK_0
                    - self.options.global.pts_offset,
            )),
            DemuxQuery::SetTime(time) => {
                if !self.options.global.can_seek {
                    return Err(VlcError::Generic("cannot seek".into()));
                }
                self.set_time(time);
                Ok(DemuxControlResponse::Ack)
            }
            DemuxQuery::GetTitleInfo => {
                if self.options.global.title_count > 0 {
                    let titles = (0..self.options.global.title_count as usize)
                        .map(|i| self.create_title(i))
                        .collect();
                    Ok(DemuxControlResponse::TitleInfo {
                        titles,
                        title_offset: 0,
                        seekpoint_offset: 0,
                    })
                } else {
                    Err(VlcError::Generic("no titles".into()))
                }
            }
            DemuxQuery::GetAttachments => {
                let attachments = self.get_attachments()?;
                Ok(DemuxControlResponse::Attachments(attachments))
            }
            DemuxQuery::CanRecord => {
                Ok(DemuxControlResponse::Bool(self.options.global.can_record))
            }
            DemuxQuery::SetRecordState(_) => {
                if self.options.global.can_record {
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("cannot record".into()))
                }
            }
            DemuxQuery::CanControlRate => Ok(DemuxControlResponse::Bool(
                self.options.global.can_control_rate,
            )),
            DemuxQuery::SetRate(_) => {
                if self.options.global.can_control_rate {
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("cannot control rate".into()))
                }
            }
            _ => Err(VlcError::Generic("unsupported control query".into())),
        }
    }
}

impl fmt::Display for DemuxStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Success => f.write_str("success"),
            Self::Eof => f.write_str("eof"),
            Self::Error => f.write_str("error"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_var_readers_and_discontinuities() {
        assert!(var_read_bool(Some("true")));
        assert!(var_read_bool(Some("YES")));
        assert!(var_read_bool(Some("0x1")));
        assert!(!var_read_bool(Some("0")));
        assert!(!var_read_bool(None));

        assert_eq!(parse_inherited_fourcc(Some("u8")), CODEC_U8);
        assert_eq!(parse_inherited_fourcc(Some("I420")), CODEC_I420);
        assert_eq!(parse_inherited_fourcc(Some("toolong")), VlcFourcc(0));

        let pts = parse_discontinuities("(1000000,5000000)(7000000,1000000)").unwrap();
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0].oldpcr, VLC_TICK_0 + 1_000_000);
        assert_eq!(pts[0].newpcr, VLC_TICK_0 + 5_000_000);
        assert_eq!(pts[1].oldpcr, VLC_TICK_0 + 7_000_000);
        assert_eq!(pts[1].newpcr, VLC_TICK_0 + 1_000_000);

        assert!(parse_discontinuities("invalid").is_err());
    }

    #[test]
    fn test_readdir_and_strip_node_params() {
        let url = "mock://node[2]{video_track_count=1};node_count=4;length=1000000;node[1]{length=2000000}";
        let stripped = strip_node_params(url).unwrap();
        assert_eq!(stripped, "mock://length=1000000;");

        let loc = "node[2]{video_track_count=1};node_count=4;length=1000000;node[1]{length=2000000}";
        let demux = MockDemuxer::open(loc, Some(url)).unwrap();
        assert!(demux.is_readdir_mode);
        let items = demux.readdir().unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].name, "submock[0]");
        assert_eq!(items[0].url, "mock://length=1000000;");
        assert_eq!(items[1].url, "mock://length=2000000");
        assert_eq!(items[2].url, "mock://video_track_count=1");
        assert_eq!(items[3].url, "mock://length=1000000;");
    }

    #[test]
    fn test_demux_audio_video_config_and_control() {
        let loc = "audio_track_count=1;video_track_count=1;length=100000;chapter_count=2;config=audio[0]{sinewave=true,channels=1}+video[0]{width=32,height=24,chroma=RGBP,image_count=2}";
        let mut demux = MockDemuxer::open(loc, None).unwrap();
        let mut sink = RecordingEsOut::default();

        assert!(demux.init_es(&mut sink).unwrap());
        assert_eq!(sink.tracks.len(), 2);
        assert_eq!(sink.tracks[0].audio.channels, 1);
        assert_eq!(sink.tracks[1].video.width, 32);
        assert_eq!(sink.tracks[1].video.height, 24);
        assert_eq!(sink.tracks[1].video.palette, Some(RGB_PALETTE));

        let status1 = demux.demux(&mut sink);
        assert_eq!(status1, DemuxStatus::Success);
        assert!(!sink.pcrs.is_empty());
        assert!(!sink.packets.is_empty());

        let status2 = demux.demux(&mut sink);
        assert_eq!(status2, DemuxStatus::Eof);

        assert_eq!(
            demux.control(DemuxQuery::GetLength).unwrap(),
            DemuxControlResponse::Tick(100_000)
        );
        assert!(matches!(
            demux.control(DemuxQuery::GetTitleInfo).unwrap(),
            DemuxControlResponse::TitleInfo { titles, .. } if titles.len() == 1 && titles[0].seekpoints.len() == 2
        ));

        demux.close(&mut sink);
        assert_eq!(sink.deleted_tracks.len(), 2);
    }

    #[test]
    fn test_sub_teletext_and_attachments() {
        let loc = "sub_track_count=1;sub_page=888;attachment_count=2;length=80000";
        let mut demux = MockDemuxer::open(loc, None).unwrap();
        let mut sink = RecordingEsOut::default();
        demux.init_es(&mut sink).unwrap();
        assert_eq!(sink.tracks[0].teletext.magazine, 8);
        assert_eq!(sink.tracks[0].teletext.page, 0x88);

        let status = demux.demux(&mut sink);
        assert_eq!(status, DemuxStatus::Success);
        assert_eq!(sink.packets[0].1.data, b"subtitle @ 1\0");

        let resp = demux.control(DemuxQuery::GetAttachments).unwrap();
        match resp {
            DemuxControlResponse::Attachments(list) => {
                assert_eq!(list.len(), 2);
                assert_eq!(list[0].name, "Mock Attach 0");
                assert_eq!(&list[0].data[..2], b"BM");
            }
            _ => panic!("expected attachments"),
        }
        if let DemuxControlResponse::Meta(meta) = demux.control(DemuxQuery::GetMeta).unwrap() {
            assert_eq!(meta.get("artist"), Some("VideoLAN"));
            assert_eq!(meta.get("art_url"), Some("attachment://Mock Attach 0"));
        } else {
            panic!("expected meta");
        }
    }
}
