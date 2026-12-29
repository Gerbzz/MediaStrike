//! Pure-Rust port of `videolan/vlc` `modules/demux/avformat/demux.c` (demuxer using libavformat).
//!
//! Upstream provenance:
//! - File: `modules/demux/avformat/demux.c`
//! - Copyright (C) 2004-2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the avformat demuxer state machine, stream/track mapping,
//! metadata and attachment extraction, chapter/seekpoint handling, display-matrix
//! rotation & DoVi/palette side-data extraction, SSA/DVB/AV1/Xiph framing helpers,
//! and libavformat AVIO read/seek bridge in 100% safe pure Rust.

use std::f64::consts::PI;

use crate::prelude::*;

/// Internal AVIO I/O wrapper buffer size (`AVFORMAT_IOBUFFER_SIZE`).
pub const AVFORMAT_IOBUFFER_SIZE: usize = 32768;

/// Minimum bytes peeked during format probing (`2048 + 213`).
pub const AVPROBE_MIN_PEEK: usize = 2048 + 213;

/// Zero-padding bytes appended to `AVProbeData::buf` (`AVPROBE_PADDING_SIZE`).
pub const AVPROBE_PADDING_SIZE: usize = 32;

/// Sentinel timestamp value matching FFmpeg `AV_NOPTS_VALUE`.
pub const AV_NOPTS_VALUE: i64 = i64::MIN;

/// FFmpeg internal time base (`AV_TIME_BASE`).
pub const AV_TIME_BASE: i64 = 1_000_000;

/// Minimum tick (`VLC_TICK_MIN`).
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// Maximum tick (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// AVSeek flag: seek backward (`AVSEEK_FLAG_BACKWARD`).
pub const AVSEEK_FLAG_BACKWARD: i32 = 1;

/// AVSeek flag: seek by byte offset (`AVSEEK_FLAG_BYTE`).
pub const AVSEEK_FLAG_BYTE: i32 = 2;

/// AVSeek `whence` value requesting total stream size (`AVSEEK_SIZE`).
pub const AVSEEK_SIZE: i32 = 0x10000;

/// AVIO seekable flag (`AVIO_SEEKABLE_NORMAL`).
pub const AVIO_SEEKABLE_NORMAL: i32 = 0x0001;

/// Stream disposition: default stream (`AV_DISPOSITION_DEFAULT`).
pub const AV_DISPOSITION_DEFAULT: u32 = 0x0001;

/// Stream disposition: attached cover art picture (`AV_DISPOSITION_ATTACHED_PIC`).
pub const AV_DISPOSITION_ATTACHED_PIC: u32 = 0x0400;

/// Packet flag: keyframe (`AV_PKT_FLAG_KEY`).
pub const AV_PKT_FLAG_KEY: u32 = 0x0001;

/// Block flag: intra/key frame (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// Input update flag: seekpoint changed (`INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;

/// Minimum selectable ES priority (`ES_PRIORITY_SELECTABLE_MIN`).
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

/// `AVERROR(EAGAIN)` sentinel.
pub const AVERROR_EAGAIN: i32 = -11;

/// `AVERROR_EOF` sentinel.
pub const AVERROR_EOF: i32 = -0x20464f45;

/// `SEEK_SET`, `SEEK_CUR`, `SEEK_END` constants matching POSIX `whence`.
pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

/// Maximum Xiph header count (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// VobSub CLUT entry count (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Video palette entry count (`256` RGBA entries).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Opus dummy comment packet appended to extradata (`16` bytes).
pub const OPUS_DUMMY_COMMENT: [u8; 16] = [
    b'O', b'p', b'u', b's', b'T', b'a', b'g', b's', 0, 0, 0, 0, 0, 0, 0, 0,
];

/// Speex dummy comment packet appended to extradata (`8` zero bytes).
pub const SPEEX_DUMMY_COMMENT: [u8; 8] = [0; 8];

/// Formats excluded from auto-probing unless `force` is enabled.
pub const PROBE_BLACKLIST: &[&str] = &[
    "mpeg", "vcd", "vob", "mpegts", "redir", "sdp", "ass", "srt", "microdvd", "hevc", "h264",
];

/// Allowed file extensions for `psxstr` when not forced.
pub const PSXSTR_EXTENSIONS: &[&str] = &[".str", ".xai", ".xa"];

/// Metadata keys mapped in `DEMUX_GET_META`.
pub const META_FIELD_MAP: &[(&str, &str)] = &[
    ("Title", "title"),
    ("Artist", "artist"),
    ("Genre", "genre"),
    ("Copyright", "copyright"),
    ("Album", "album"),
    ("Description", "comment"),
    ("Date", "date"),
    ("Setting", "encoder"),
    ("Language", "language"),
    ("Publisher", "publisher"),
    ("EncodedBy", "encoded_by"),
];

/// Demux step return value (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success = 1,
    Eof = 0,
}

/// Signed rational matching FFmpeg `AVRational`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AvRational {
    pub num: i32,
    pub den: i32,
}

impl Default for AvRational {
    fn default() -> Self {
        Self { num: 0, den: 1 }
    }
}

impl AvRational {
    pub const fn new(num: i32, den: i32) -> Self {
        Self { num, den }
    }

    pub const fn vlc_time_base() -> Self {
        Self {
            num: 1,
            den: CLOCK_FREQ as i32,
        }
    }

    pub const fn av_time_base() -> Self {
        Self {
            num: 1,
            den: AV_TIME_BASE as i32,
        }
    }
}

/// Media stream type (`enum AVMediaType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Data,
    Subtitle,
    Attachment,
}

/// Codec IDs explicitly handled by `demux.c`, plus `Other(u32)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    None,
    Aac,
    AacLatm,
    RawVideo,
    H264,
    DvdSubtitle,
    DvbSubtitle,
    MovText,
    Ttf,
    Theora,
    Speex,
    Opus,
    Av1,
    Ssa,
    Other(u32),
}

impl AvCodecId {
    pub const fn as_u32(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Aac => 86018,
            Self::AacLatm => 86066,
            Self::RawVideo => 14,
            Self::H264 => 27,
            Self::DvdSubtitle => 94208,
            Self::DvbSubtitle => 94209,
            Self::MovText => 94213,
            Self::Ttf => 98304,
            Self::Theora => 30,
            Self::Speex => 86052,
            Self::Opus => 86076,
            Self::Av1 => 226,
            Self::Ssa => 94212,
            Self::Other(id) => id,
        }
    }
}

/// Packet/stream side-data kinds used in `demux.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AvPacketSideDataType {
    Palette,
    NewExtradata,
    DisplayMatrix,
    DoviConf,
    Other(u32),
}

/// Stream or packet side data entry (`AVPacketSideData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvPacketSideData {
    pub kind: AvPacketSideDataType,
    pub data: Vec<u8>,
}

/// Dolby Vision configuration record (`AVDOVIDecoderConfigurationRecord`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AvDoviDecoderConfigurationRecord {
    pub dv_version_major: u8,
    pub dv_version_minor: u8,
    pub dv_profile: u8,
    pub dv_level: u8,
    pub rpu_present_flag: bool,
    pub el_present_flag: bool,
    pub bl_present_flag: bool,
    pub dv_bl_signal_compatibility_id: u8,
    pub dv_md_compression: u8,
}

impl AvDoviDecoderConfigurationRecord {
    /// Parses a binary `AVDOVIDecoderConfigurationRecord` side-data buffer (at least 5 bytes).
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 5 {
            return None;
        }
        let b2 = bytes[2];
        let b3 = bytes[3];
        let b4 = bytes[4];
        Some(Self {
            dv_version_major: bytes[0],
            dv_version_minor: bytes[1],
            dv_profile: (b2 >> 1) & 0x7F,
            dv_level: ((b2 & 0x01) << 5) | ((b3 >> 3) & 0x1F),
            rpu_present_flag: ((b3 >> 2) & 0x01) != 0,
            el_present_flag: ((b3 >> 1) & 0x01) != 0,
            bl_present_flag: (b3 & 0x01) != 0,
            dv_bl_signal_compatibility_id: (b4 >> 4) & 0x0F,
            dv_md_compression: (b4 >> 2) & 0x03,
        })
    }
}

/// Key-value dictionary mirroring `AVDictionary`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvDictionary {
    entries: Vec<(String, String)>,
}

impl AvDictionary {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(entry) = self.entries.iter_mut().find(|(k, _)| k == &key) {
            entry.1 = value;
        } else {
            self.entries.push((key, value));
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        if let Some(idx) = self.entries.iter().position(|(k, _)| k == key) {
            Some(self.entries.remove(idx).1)
        } else {
            None
        }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Video orientation (`video_orientation_t` / `video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    Normal = 0, // ORIENT_TOP_LEFT
    HFlipped = 1,       // ORIENT_TOP_RIGHT
    VFlipped = 2,       // ORIENT_BOTTOM_LEFT
    Rotated180 = 3,     // ORIENT_BOTTOM_RIGHT
    Transposed = 4,     // ORIENT_LEFT_TOP
    Rotated270 = 5,     // ORIENT_RIGHT_TOP
    Rotated90 = 6,      // ORIENT_LEFT_BOTTOM
    AntiTransposed = 7, // ORIENT_RIGHT_BOTTOM
}

impl VideoOrientation {
    const fn from_bits(bits: u8) -> Self {
        match bits & 7 {
            0 => Self::Normal,
            1 => Self::HFlipped,
            2 => Self::VFlipped,
            3 => Self::Rotated180,
            4 => Self::Transposed,
            5 => Self::Rotated270,
            6 => Self::Rotated90,
            _ => Self::AntiTransposed,
        }
    }

    /// Applies `transform` after `self` (`video_format_TransformBy` semantics in the D4 group).
    ///
    /// In VLC's orientation representation:
    /// - bit 0 (1): horizontal flip
    /// - bit 1 (2): vertical flip
    /// - bit 2 (4): transpose (swap X and Y)
    pub fn transform_by(self, transform: VideoOrientation) -> VideoOrientation {
        let a = self as u8;
        let b = transform as u8;
        let a_hv = a & 3;
        let b_hv = b & 3;
        let a_t = (a >> 2) & 1;
        let b_t = (b >> 2) & 1;

        // If the second operation transposes, it swaps the H/V flip bits of the first operation.
        let shifted_a_hv = if b_t != 0 {
            ((a_hv & 1) << 1) | ((a_hv >> 1) & 1)
        } else {
            a_hv
        };
        Self::from_bits(((a_t ^ b_t) << 2) | (shifted_a_hv ^ b_hv))
    }
}

/// Dolby Vision stream format metadata (`vlc_video_dovi_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VideoDoviConfig {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: bool,
    pub el_present: bool,
    pub bl_present: bool,
    pub bl_signal_compatibility_id: u8,
    pub md_compression: u8,
}

/// 256-entry RGBA palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
    pub entries: usize,
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
            entries: 0,
        }
    }
}

/// Video format subset used by `demux.c` (`video_format_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
    pub dovi: Option<VideoDoviConfig>,
    pub palette: Option<VideoPalette>,
}

/// Audio format subset used by `demux.c` (`audio_format_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AudioFormat {
    pub channels: u16,
    pub rate: u32,
    pub bits_per_sample: u16,
    pub block_align: u32,
}

/// Subtitle format subset used by `demux.c` (`subs_format_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SubtitleFormat {
    pub dvb_id: u32,
    pub spu_original_frame_width: u32,
    pub spu_original_frame_height: u32,
    pub spu_palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub has_spu_palette: bool,
}

/// Elementary stream descriptor (`es_format_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsFormat {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: i32,
    pub level: i32,
    pub packetized: bool,
    pub priority: i32,
    pub language: Option<String>,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubtitleFormat,
}

impl EsFormat {
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            id: -1,
            category,
            codec,
            packetized: true,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            ..Self::default()
        }
    }
}

/// Codec parameters mirroring `AVCodecParameters`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvCodecParameters {
    pub codec_type: AvMediaType,
    pub codec_id: AvCodecId,
    pub codec_tag: u32,
    pub bit_rate: i64,
    pub channels: u16,
    pub sample_rate: i32,
    pub bits_per_coded_sample: i32,
    pub block_align: i32,
    pub format: i32,
    pub width: i32,
    pub height: i32,
    pub extradata: Vec<u8>,
    pub coded_side_data: Vec<AvPacketSideData>,
}

/// Stream descriptor mirroring `AVStream`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvStream {
    pub codecpar: AvCodecParameters,
    pub time_base: AvRational,
    pub disposition: u32,
    pub metadata: AvDictionary,
    pub guessed_frame_rate: Option<AvRational>,
    pub guessed_sar: Option<AvRational>,
}

/// Chapter entry mirroring `AVChapter`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvChapter {
    pub start: i64,
    pub time_base: AvRational,
    pub metadata: AvDictionary,
}

/// Demuxer input format descriptor mirroring `AVInputFormat`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvInputFormat {
    pub name: String,
    pub long_name: Option<String>,
}

/// Demuxed packet mirroring `AVPacket`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvPacket {
    pub stream_index: i32,
    pub data: Vec<u8>,
    pub dts: i64,
    pub pts: i64,
    pub duration: i64,
    pub flags: u32,
    pub side_data: Vec<AvPacketSideData>,
}

impl Default for AvPacket {
    fn default() -> Self {
        Self {
            stream_index: -1,
            data: Vec::new(),
            dts: AV_NOPTS_VALUE,
            pts: AV_NOPTS_VALUE,
            duration: 0,
            flags: 0,
            side_data: Vec::new(),
        }
    }
}

/// Probe buffer descriptor mirroring `AVProbeData`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AvProbeData {
    pub buf: Vec<u8>,
    pub buf_size: usize,
    pub filename: Option<String>,
}

/// Stream attachment mirroring `input_attachment_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

/// Chapter/seekpoint mirroring `seekpoint_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SeekPoint {
    pub name: Option<String>,
    pub time_offset: VlcTick,
}

/// Title descriptor mirroring `input_title_t`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputTitle {
    pub length: VlcTick,
    pub seekpoints: Vec<SeekPoint>,
}

/// Per-stream state (`struct avformat_track_s`).
#[derive(Debug, Clone, Default)]
pub struct AvformatTrack {
    pub es_id: Option<usize>,
    pub pcr: VlcTick,
    pub es_format: EsFormat,
}

/// Control queries handled by `Control()` in `demux.c`.
#[derive(Debug)]
pub enum DemuxQuery<'a> {
    CanSeek(&'a mut bool),
    GetPosition(&'a mut f64),
    SetPosition {
        position: f64,
        precise: bool,
    },
    GetLength(&'a mut VlcTick),
    GetTime(&'a mut VlcTick),
    SetTime {
        time: VlcTick,
        precise: bool,
    },
    HasUnsupportedMeta(&'a mut bool),
    GetMeta(&'a mut VlcMeta),
    GetAttachments(&'a mut Vec<InputAttachment>),
    GetTitleInfo {
        titles: &'a mut Vec<InputTitle>,
        title_offset: &'a mut i32,
        seekpoint_offset: &'a mut i32,
    },
    SetTitle(i32),
    SetSeekpoint(usize),
    TestAndClearFlags(&'a mut u32),
    GetTitle(&'a mut i32),
    GetSeekpoint(&'a mut usize),
    CanPause(&'a mut bool),
    SetPauseState(bool),
    CanControlPace(&'a mut bool),
    GetPtsDelay(&'a mut VlcTick),
}

/// Abstraction over VLC's `stream_t` I/O operations.
pub trait DemuxStream {
    fn can_seek(&self) -> bool;
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
    fn tell(&self) -> u64;
    fn get_size(&self) -> VlcResult<u64>;
}

/// Abstraction over VLC's `es_out_t` elementary stream output sink.
pub trait EsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<usize>;
    fn set_es_default(&mut self, es_id: usize) -> VlcResult<()>;
    fn set_es_fmt(&mut self, es_id: usize, fmt: &EsFormat) -> VlcResult<()>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn set_next_display_time(&mut self, time: VlcTick);
    fn send(&mut self, es_id: usize, frame: VlcFrame);
}

/// Abstraction over libavformat container & codec mapping calls used by `demux.c`.
pub trait AvformatBackend {
    fn find_input_format(&self, name: &str) -> Option<AvInputFormat>;
    fn probe_input_format(&self, probe: &AvProbeData) -> Option<AvInputFormat>;
    fn open_input(
        &mut self,
        url: &str,
        fmt: Option<&AvInputFormat>,
        options: &mut AvDictionary,
        seekable: bool,
    ) -> VlcResult<()>;
    fn find_stream_info(&mut self, stream_options: &mut [AvDictionary]) -> VlcResult<()>;
    fn format_info(&self) -> &AvInputFormat;
    fn streams(&self) -> &[AvStream];
    fn chapters(&self) -> &[AvChapter];
    fn metadata(&self) -> &AvDictionary;
    fn start_time(&self) -> i64;
    fn duration(&self) -> i64;
    fn read_frame(&mut self) -> Result<AvPacket, i32>;
    fn seek_frame(&mut self, stream_index: i32, timestamp: i64, flags: i32) -> Result<(), i32>;
    fn get_vlc_fourcc(&self, codec_id: AvCodecId) -> VlcFourcc;
    fn get_vlc_chroma(&self, pix_fmt: i32) -> Option<VlcFourcc>;
    fn close_input(&mut self);
}

/// Configuration options read from VLC variables (`avformat-format`, `avformat-options`).
#[derive(Debug, Clone, Default)]
pub struct DemuxConfig {
    pub filepath: Option<String>,
    pub url: String,
    pub force: bool,
    pub forced_format: Option<String>,
    pub avformat_options: Option<String>,
    pub pts_delay: VlcTick,
}

/// Core demuxer state (`demux_sys_t` + lifecycle) ported from `modules/demux/avformat/demux.c`.
#[derive(Debug, Clone)]
pub struct AvformatDemuxer {
    pub fmt: AvInputFormat,
    pub tracks: Vec<AvformatTrack>,
    pub i_pcr: VlcTick,
    pub i_ssa_order: u32,
    pub attachments: Vec<InputAttachment>,
    pub title: Option<InputTitle>,
    pub i_seekpoint: usize,
    pub i_update: u32,
    pub start_time_av: i64,
    pub duration_av: i64,
    pub metadata: AvDictionary,
    pub pts_delay: VlcTick,
    pub paused: bool,
}

/// Converts a little-endian libavcodec `codec_tag` to a VLC `VlcFourcc` (`CodecTagToFourcc`).
#[inline]
pub const fn codec_tag_to_fourcc(codec_tag: u32) -> VlcFourcc {
    #[cfg(target_endian = "big")]
    {
        VlcFourcc(codec_tag.swap_bytes())
    }
    #[cfg(not(target_endian = "big"))]
    {
        VlcFourcc(codec_tag)
    }
}

/// Exact rational rescaling (`av_rescale_q`) using `i128` intermediate math.
pub fn av_rescale_q(a: i64, bq: AvRational, cq: AvRational) -> i64 {
    if a == AV_NOPTS_VALUE {
        return AV_NOPTS_VALUE;
    }
    let b = (bq.num as i128) * (cq.den as i128);
    let c = (cq.num as i128) * (bq.den as i128);
    if c == 0 {
        return 0;
    }
    let num = (a as i128) * b;
    // Round half away from zero, matching AV_ROUND_NEAR_INF.
    let abs_num = num.abs();
    let abs_c = c.abs();
    let rounded = (abs_num + abs_c / 2) / abs_c;
    let signed = if (num < 0) ^ (c < 0) {
        -rounded
    } else {
        rounded
    };
    signed.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Converts a timestamp from `scale` timebase to VLC ticks (`FROM_AVSCALE`).
#[inline]
pub fn from_avscale(x: i64, scale: AvRational) -> VlcTick {
    av_rescale_q(x, scale, AvRational::vlc_time_base())
}

/// Converts VLC ticks to `scale` timebase (`TO_AVSCALE`).
#[inline]
pub fn to_avscale(x: VlcTick, scale: AvRational) -> i64 {
    av_rescale_q(x, AvRational::vlc_time_base(), scale)
}

/// Converts an `AV_TIME_BASE` duration/offset to VLC ticks without `VLC_TICK_0` bias (`FROM_AV_TS_NZ`).
#[inline]
pub fn from_av_ts_nz(x: i64) -> VlcTick {
    if CLOCK_FREQ == AV_TIME_BASE {
        x
    } else {
        from_avscale(x, AvRational::av_time_base())
    }
}

/// Converts an `AV_TIME_BASE` timestamp to VLC ticks (`FROM_AV_TS`).
#[inline]
pub fn from_av_ts(x: i64) -> VlcTick {
    from_av_ts_nz(x).saturating_add(VLC_TICK_0)
}

/// Converts a VLC tick timestamp to `AV_TIME_BASE` (`TO_AV_TS`).
#[inline]
pub fn to_av_ts(x: VlcTick) -> i64 {
    let nz = x.saturating_sub(VLC_TICK_0);
    if CLOCK_FREQ == AV_TIME_BASE {
        nz
    } else {
        to_avscale(nz, AvRational::av_time_base())
    }
}

/// Retrieves stream side data by kind (`GetStreamSideData`).
pub fn get_stream_side_data(stream: &AvStream, kind: AvPacketSideDataType) -> Option<&[u8]> {
    stream
        .codecpar
        .coded_side_data
        .iter()
        .find(|sd| sd.kind == kind)
        .map(|sd| sd.data.as_slice())
}

/// Flips a 3x3 fixed-point display matrix horizontally and/or vertically (`av_display_matrix_flip`).
pub fn av_display_matrix_flip(matrix: &mut [i32; 9], hflip: bool, vflip: bool) {
    let flip = [
        if hflip { -1i32 } else { 1 },
        if vflip { -1i32 } else { 1 },
        1,
    ];
    for i in 0..9 {
        matrix[i] = matrix[i].wrapping_mul(flip[i % 3]);
    }
}

/// Computes counter-clockwise rotation in degrees from a 3x3 16.16 fixed-point display matrix (`av_display_rotation_get`).
pub fn av_display_rotation_get(matrix: &[i32; 9]) -> f64 {
    let conv_fp = |v: i32| (v as f64) / 65536.0;
    let scale0 = conv_fp(matrix[0]).hypot(conv_fp(matrix[3]));
    let scale1 = conv_fp(matrix[1]).hypot(conv_fp(matrix[4]));
    if scale0 == 0.0 || scale1 == 0.0 {
        return f64::NAN;
    }
    let rotation =
        (conv_fp(matrix[1]) / scale1).atan2(conv_fp(matrix[0]) / scale0) * 180.0 / PI;
    -rotation
}

/// Decodes a 36-byte `AV_PKT_DATA_DISPLAYMATRIX` buffer into `[i32; 9]`.
pub fn parse_display_matrix(bytes: &[u8]) -> Option<[i32; 9]> {
    if bytes.len() < 36 {
        return None;
    }
    let mut matrix = [0i32; 9];
    for (i, chunk) in bytes[..36].chunks_exact(4).enumerate() {
        matrix[i] = i32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Some(matrix)
}

/// Extracts video orientation from display matrix side data or `"rotate"` stream metadata (`get_rotation`).
pub fn get_rotation(fmt: &mut EsFormat, stream: &AvStream) {
    if let Some(bytes) = get_stream_side_data(stream, AvPacketSideDataType::DisplayMatrix) {
        if let Some(mut matrix) = parse_display_matrix(bytes) {
            let flipped =
                (matrix[0] as i64) * (matrix[4] as i64) < (matrix[1] as i64) * (matrix[3] as i64);
            if flipped {
                // Flip horizontally to decouple flip and rotation operations.
                av_display_matrix_flip(&mut matrix, true, false);
            }
            let rot = av_display_rotation_get(&matrix);
            let angle = if rot.is_nan() {
                0i64
            } else {
                rot.round() as i64
            };

            if angle > 45 && angle < 135 {
                fmt.video.orientation = VideoOrientation::Rotated270;
            } else if !(-135..=135).contains(&angle) {
                if flipped {
                    fmt.video.orientation = VideoOrientation::VFlipped;
                } else {
                    fmt.video.orientation = VideoOrientation::Rotated180;
                }
            } else if angle < -45 && angle > -135 {
                fmt.video.orientation = VideoOrientation::Rotated90;
            } else {
                fmt.video.orientation = VideoOrientation::Normal;
            }

            if flipped && (-135..=135).contains(&angle) {
                let transform = fmt.video.orientation;
                fmt.video.orientation = VideoOrientation::HFlipped.transform_by(transform);
            }
            return;
        }
    }

    if let Some(rot_str) = stream.metadata.get("rotate") {
        let angle = rot_str.trim().parse::<i64>().unwrap_or(0);
        if angle > 45 && angle < 135 {
            fmt.video.orientation = VideoOrientation::Rotated90;
        } else if angle > 135 && angle < 225 {
            fmt.video.orientation = VideoOrientation::Rotated180;
        } else if angle > 225 && angle < 315 {
            fmt.video.orientation = VideoOrientation::Rotated270;
        } else {
            fmt.video.orientation = VideoOrientation::Normal;
        }
    }
}

/// Extracts Dolby Vision configuration from `AV_PKT_DATA_DOVI_CONF` side data (`get_dovi_config`).
pub fn get_dovi_config(fmt: &mut EsFormat, stream: &AvStream) {
    if let Some(bytes) = get_stream_side_data(stream, AvPacketSideDataType::DoviConf) {
        if let Some(cfg) = AvDoviDecoderConfigurationRecord::from_bytes(bytes) {
            fmt.video.dovi = Some(VideoDoviConfig {
                version_major: cfg.dv_version_major,
                version_minor: cfg.dv_version_minor,
                profile: cfg.dv_profile,
                level: cfg.dv_level,
                rpu_present: cfg.rpu_present_flag,
                el_present: cfg.el_present_flag,
                bl_present: cfg.bl_present_flag,
                bl_signal_compatibility_id: cfg.dv_bl_signal_compatibility_id,
                md_compression: cfg.dv_md_compression,
            });
        }
    }
}

/// Extracts a 256-entry palette from `AV_PKT_DATA_PALETTE` side data (`get_palette`).
pub fn get_palette(fmt: &mut EsFormat, stream: &AvStream) {
    if let Some(pal) = get_stream_side_data(stream, AvPacketSideDataType::Palette) {
        let mut out = VideoPalette::default();
        let count = (pal.len() / 4).min(VIDEO_PALETTE_COLORS_MAX);
        for (i, chunk) in pal[..count * 4].chunks_exact(4).enumerate() {
            out.palette[i] = [chunk[0], chunk[1], chunk[2], chunk[3]];
        }
        out.entries = count;
        fmt.video.palette = Some(out);
    }
}

/// Parses `"opt=val,opt2=val2"` or `"{opt=val,opt2=val2}"` into an `AvDictionary` (`BuildAVOptions`).
pub fn parse_av_options(opts: &str) -> AvDictionary {
    let mut dict = AvDictionary::new();
    let trimmed = opts.trim();
    let inner = trimmed
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(trimmed);
    for pair in inner.split(',') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                dict.set(key, v.trim());
            }
        } else {
            dict.set(pair, "");
        }
    }
    dict
}

/// Checks if a demuxer format name is excluded from non-forced auto-probing.
#[inline]
pub fn is_blacklisted_format(name: &str) -> bool {
    PROBE_BLACKLIST.contains(&name)
}

/// Validates file path extension for `psxstr` false-positive avoidance.
pub fn is_allowed_psxstr_path(filepath: Option<&str>) -> bool {
    let Some(path) = filepath else {
        return false;
    };
    if path.len() < 4 {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    PSXSTR_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
}

/// Packs Xiph codec initialization headers using Ogg/Xiph lacing (`xiph_PackHeaders`).
pub fn xiph_pack_headers(headers: &[&[u8]]) -> Option<Vec<u8>> {
    if headers.is_empty() || headers.len() > XIPH_MAX_HEADER_COUNT {
        return None;
    }
    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (i, hdr) in headers.iter().enumerate() {
        payload_size = payload_size.checked_add(hdr.len())?;
        if i + 1 < headers.len() {
            header_size = header_size.checked_add(1 + hdr.len() / 255)?;
        }
    }

    let mut out = Vec::with_capacity(header_size + payload_size);
    out.push((headers.len() - 1) as u8);
    for hdr in &headers[..headers.len() - 1] {
        let mut rem = hdr.len();
        loop {
            if rem >= 255 {
                out.push(255);
                rem -= 255;
            } else {
                out.push(rem as u8);
                break;
            }
        }
    }
    for hdr in headers {
        out.extend_from_slice(hdr);
    }
    Some(out)
}

/// Converts 16 ARGB CLUT colors into AYVU colors (`vobsub_palette_argb2ayvu`).
pub fn vobsub_palette_argb2ayvu(src: &[u32; VIDEO_PALETTE_CLUT_COUNT]) -> [u32; VIDEO_PALETTE_CLUT_COUNT] {
    let mut dst = [0u32; VIDEO_PALETTE_CLUT_COUNT];
    for (i, &c) in src.iter().enumerate() {
        let r = ((c >> 16) & 0xff) as i32;
        let g = ((c >> 8) & 0xff) as i32;
        let b = (c & 0xff) as i32;
        let y = (((r * 2104 + g * 4130 + b * 802 + 4096 + 131072).abs() >> 13).min(235)) as u32;
        let u = (((r * -1214 + g * -2384 + b * 3598 + 4096 + 1048576).abs() >> 13).min(240)) as u32;
        let v = (((r * 3598 + g * -3013 + b * -585 + 4096 + 1048576).abs() >> 13).min(240)) as u32;
        dst[i] = ((y & 0xff) << 16) | ((v & 0xff) << 8) | (u & 0xff);
    }
    dst
}

/// Parses VobSub `size: WxH` and `palette: ...` extradata (`vobsub_extra_parse`).
pub fn vobsub_extra_parse(subs: &mut SubtitleFormat, buf: &[u8]) {
    let text = String::from_utf8_lossy(buf);
    if let Some(pos) = text.find("size:") {
        let rest = text[pos + 5..].trim_start();
        let token = rest.split_whitespace().next().unwrap_or("");
        if let Some((w_str, h_str)) = token.split_once('x') {
            if let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), h_str.parse::<u32>()) {
                subs.spu_original_frame_width = w;
                subs.spu_original_frame_height = h;
            }
        }
    }

    if let Some(pos) = text.find("palette:") {
        let rest = &text[pos + 8..];
        let mut parsed = [0u32; VIDEO_PALETTE_CLUT_COUNT];
        let mut count = 0usize;
        for part in rest.split(',') {
            let hex = part.split_whitespace().next().unwrap_or("");
            let hex = hex.trim_start_matches("0x").trim_start_matches("0X");
            if let Ok(val) = u32::from_str_radix(hex, 16) {
                parsed[count] = val;
                count += 1;
                if count == VIDEO_PALETTE_CLUT_COUNT {
                    break;
                }
            } else {
                break;
            }
        }
        if count == VIDEO_PALETTE_CLUT_COUNT {
            subs.spu_palette = vobsub_palette_argb2ayvu(&parsed);
            subs.has_spu_palette = true;
        }
    }
}

fn leb128_encode(mut v: usize) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let mut byte = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if v == 0 {
            break;
        }
    }
    out
}

fn leb128_decode(buf: &[u8]) -> Option<(usize, usize)> {
    let mut val = 0usize;
    for (i, &b) in buf.iter().take(8).enumerate() {
        val |= ((b & 0x7F) as usize) << (i * 7);
        if (b & 0x80) == 0 {
            return Some((val, i + 1));
        }
    }
    None
}

/// Restores missing OBU size field and Temporal Delimiter OBU for AV1 samples (`AV1_Unpack_Sample`).
pub fn av1_unpack_sample(mut data: Vec<u8>) -> Option<Vec<u8>> {
    if data.is_empty() {
        return None;
    }

    let mut pos = 0usize;
    while pos < data.len() {
        let hdr = data[pos];
        let has_extension = (hdr & 0x04) != 0;
        let has_size = (hdr & 0x02) != 0;
        let hdr_len = 1 + usize::from(has_extension);
        if pos + hdr_len > data.len() {
            break;
        }
        if has_size {
            let Some((obu_size, leb_len)) = leb128_decode(&data[pos + hdr_len..]) else {
                break;
            };
            let next = pos + hdr_len + leb_len + obu_size;
            if next > data.len() {
                break;
            }
            pos = next;
        } else {
            let payload_len = data.len() - (pos + hdr_len);
            let encoded = leb128_encode(payload_len);
            let insert_at = pos + hdr_len;
            data[pos] |= 0x02;
            data.splice(insert_at..insert_at, encoded);
            break;
        }
    }

    // Reinsert removed Temporal Delimiter OBU (`[0x12, 0x00]`) when absent.
    if (data[0] & 0x81) == 0 && (data[0] & 0x7A) != 0x12 {
        let mut with_td = Vec::with_capacity(data.len() + 2);
        with_td.push(0x12);
        with_td.push(0x00);
        with_td.extend_from_slice(&data);
        data = with_td;
    }

    Some(data)
}

/// Parses an SSA/ASS `Dialogue:` packet into a VLC subtitle frame (`BuildSsaFrame`).
pub fn build_ssa_frame(pkt: &AvPacket, order: u32) -> Option<VlcFrame> {
    if pkt.data.is_empty() {
        return None;
    }

    let prefix_len = pkt.data.len().min(255);
    let prefix = std::str::from_utf8(&pkt.data[..prefix_len]).ok()?;
    let after_dialogue = prefix.strip_prefix("Dialogue: ")?;

    // Expected format: "<layer>,<h0>:<m0>:<s0>.<c0>,<h1>:<m1>:<s1>.<c1>,<rest>"
    let mut parts = after_dialogue.splitn(4, ',');
    let layer_str = parts.next()?;
    let start_str = parts.next()?;
    let end_str = parts.next()?;
    let rest = parts.next()?;

    let layer: i32 = layer_str.trim().parse().ok()?;
    let (h0, m0, s0, c0) = parse_ssa_timestamp(start_str)?;
    let (h1, m1, s1, c1) = parse_ssa_timestamp(end_str)?;

    // Offset in `pkt.data` where the rest of the dialogue line begins.
    let consumed_in_prefix = rest.as_ptr() as usize - prefix.as_ptr() as usize;
    if consumed_in_prefix == 0 || consumed_in_prefix >= prefix_len {
        return None;
    }

    let tail = &pkt.data[consumed_in_prefix..];
    let header = format!("{order},{layer},");
    let mut frame_bytes = Vec::with_capacity(header.len() + tail.len() + 1);
    frame_bytes.extend_from_slice(header.as_bytes());
    frame_bytes.extend_from_slice(tail);
    frame_bytes.push(0);

    let mut frame = VlcFrame::new(frame_bytes);
    // Matches `demux.c`: vlc_tick_from_sec((h1-h0)*3600 + (m1-m0)*60 + (s1-s0)) + VLC_TICK_FROM_MS(c1-c0) / 100
    let secs = (h1 - h0) * 3600 + (m1 - m0) * 60 + (s1 - s0);
    frame.length = vlc_tick_from_sec(secs) + vlc_tick_from_ms(c1 - c0) / 100;
    Some(frame)
}

fn parse_ssa_timestamp(s: &str) -> Option<(i64, i64, i64, i64)> {
    let mut hms = s.trim().split(':');
    let h: i64 = hms.next()?.parse().ok()?;
    let m: i64 = hms.next()?.parse().ok()?;
    let sc = hms.next()?;
    let (s_part, c_part) = sc.split_once('.')?;
    let sec: i64 = s_part.parse().ok()?;
    let cs: i64 = c_part.parse().ok()?;
    Some((h, m, sec, cs))
}

/// Wraps a DVB subtitle packet with VLC's PES framing bytes (`0x20, 0x00, ..., 0x3f`).
pub fn build_dvb_subtitle_frame(pkt: &AvPacket) -> VlcFrame {
    let mut buf = Vec::with_capacity(pkt.data.len() + 3);
    buf.push(0x20);
    buf.push(0x00);
    buf.extend_from_slice(&pkt.data);
    buf.push(0x3f);
    VlcFrame::new(buf)
}

/// Checks if raw bytes form valid UTF-8 (`IsUTF8`).
#[inline]
pub fn is_utf8(s: &str) -> bool {
    // Rust `&str` is guaranteed UTF-8; this helper also handles raw bytes via `is_utf8_bytes`.
    let _ = s;
    true
}

/// Lossy UTF-8 normalization matching VLC's `EnsureUTF8`.
#[inline]
pub fn ensure_utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// AVIO read callback (`IORead`).
pub fn io_read(stream: &mut dyn DemuxStream, buf: &mut [u8]) -> Result<usize, i32> {
    if buf.is_empty() {
        return Err(AVERROR_EOF);
    }
    match stream.read(buf) {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(AVERROR_EOF),
    }
}

/// AVIO seek callback (`IOSeek`).
pub fn io_seek(stream: &mut dyn DemuxStream, offset: i64, whence: i32) -> i64 {
    let size = stream.get_size().ok().and_then(|s| i64::try_from(s).ok()).unwrap_or(-1);

    if whence == AVSEEK_SIZE {
        return size;
    }

    let absolute = match whence {
        SEEK_SET => offset,
        SEEK_CUR => (stream.tell() as i64).saturating_add(offset),
        SEEK_END => size.saturating_add(offset),
        _ => return -1,
    };

    if absolute < 0 {
        return -1;
    }
    if size > 0 && absolute >= size {
        return -1;
    }
    if stream.seek(absolute as u64).is_err() {
        return -1;
    }
    stream.tell() as i64
}

impl AvformatDemuxer {
    /// Probes stream bytes and resolves an `AvInputFormat` (`avformat_ProbeDemux`).
    pub fn probe_demux(
        stream: &mut dyn DemuxStream,
        backend: &dyn AvformatBackend,
        config: &DemuxConfig,
        url: Option<&str>,
    ) -> VlcResult<AvInputFormat> {
        let peek = stream.peek(AVPROBE_MIN_PEEK)?;
        if peek.is_empty() {
            return Err(VlcError::Generic("empty stream during probe".into()));
        }

        let mut buf = Vec::with_capacity(peek.len() + AVPROBE_PADDING_SIZE);
        buf.extend_from_slice(&peek);
        buf.resize(peek.len() + AVPROBE_PADDING_SIZE, 0);

        let probe_data = AvProbeData {
            buf,
            buf_size: peek.len(),
            filename: url.map(str::to_owned),
        };

        let mut fmt = None;
        if let Some(ref forced) = config.forced_format {
            fmt = backend.find_input_format(forced);
        }
        if fmt.is_none() {
            fmt = backend.probe_input_format(&probe_data);
        }

        let Some(fmt) = fmt else {
            return Err(VlcError::Generic("couldn't guess format".into()));
        };

        if !config.force && is_blacklisted_format(&fmt.name) {
            return Err(VlcError::Generic(format!(
                "format {} is blacklisted unless forced",
                fmt.name
            )));
        }

        if !config.force
            && fmt.name == "psxstr"
            && !is_allowed_psxstr_path(config.filepath.as_deref())
        {
            return Err(VlcError::Generic(
                "psxstr rejected for non-.str/.xai/.xa filepath".into(),
            ));
        }

        Ok(fmt)
    }

    /// Opens the avformat demuxer and registers all tracks, attachments, and chapters (`avformat_OpenDemux`).
    pub fn open_demux(
        stream: &mut dyn DemuxStream,
        es_out: &mut dyn EsOut,
        backend: &mut dyn AvformatBackend,
        config: &DemuxConfig,
    ) -> VlcResult<Self> {
        let url = config
            .filepath
            .as_deref()
            .unwrap_or(config.url.as_str());

        let probed_fmt = Self::probe_demux(stream, backend, config, Some(url))?;
        let can_seek = stream.can_seek();

        let mut options = config
            .avformat_options
            .as_deref()
            .map(parse_av_options)
            .unwrap_or_default();

        if let Err(err) = backend.open_input(url, Some(&probed_fmt), &mut options, can_seek) {
            backend.close_input();
            return Err(err);
        }

        // Pass remaining options as per-stream options (`FindStreamInfo`).
        let nb_streams = backend.streams().len();
        let mut stream_options = vec![AvDictionary::new(); nb_streams.max(1)];
        stream_options[0] = options;
        for i in 1..nb_streams {
            stream_options[i] = stream_options[0].clone();
        }
        let _ = backend.find_stream_info(&mut stream_options);

        let nb_streams = backend.streams().len();
        if nb_streams == 0 {
            backend.close_input();
            return Err(VlcError::Generic("No streams found".into()));
        }

        let fmt = backend.format_info().clone();
        let mut demuxer = Self {
            fmt: fmt.clone(),
            tracks: vec![AvformatTrack::default(); nb_streams],
            i_pcr: VLC_TICK_INVALID,
            i_ssa_order: 0,
            attachments: Vec::new(),
            title: None,
            i_seekpoint: 0,
            i_update: 0,
            start_time_av: backend.start_time(),
            duration_av: backend.duration(),
            metadata: backend.metadata().clone(),
            pts_delay: config.pts_delay,
            paused: false,
        };

        let streams = backend.streams().to_vec();
        for (i, s) in streams.iter().enumerate() {
            if s.disposition == AV_DISPOSITION_ATTACHED_PIC {
                continue;
            }

            let cp = &s.codecpar;
            let fcc = backend.get_vlc_fourcc(cp.codec_id);
            let mut es_fmt;

            match cp.codec_type {
                AvMediaType::Audio => {
                    es_fmt = EsFormat::init(EsCategory::Audio, fcc);
                    es_fmt.original_fourcc = codec_tag_to_fourcc(cp.codec_tag);
                    es_fmt.bitrate = cp.bit_rate as i32;
                    es_fmt.audio.channels = cp.channels;
                    es_fmt.audio.rate = cp.sample_rate.max(0) as u32;
                    es_fmt.audio.bits_per_sample = cp.bits_per_coded_sample.max(0) as u16;
                    es_fmt.audio.block_align = cp.block_align.max(0) as u32;

                    if cp.codec_id == AvCodecId::AacLatm {
                        es_fmt.original_fourcc = VlcFourcc::from_bytes(*b"LATM");
                        es_fmt.packetized = false;
                    } else if cp.codec_id == AvCodecId::Aac
                        && fmt
                            .long_name
                            .as_deref()
                            .is_some_and(|ln| ln.contains("raw ADTS AAC"))
                    {
                        es_fmt.original_fourcc = VlcFourcc::from_bytes(*b"ADTS");
                        es_fmt.packetized = false;
                    }
                }
                AvMediaType::Video => {
                    es_fmt = EsFormat::init(EsCategory::Video, fcc);
                    es_fmt.original_fourcc = codec_tag_to_fourcc(cp.codec_tag);
                    es_fmt.level = cp.bits_per_coded_sample;

                    if cp.codec_id == AvCodecId::RawVideo {
                        if let Some(chroma) = backend.get_vlc_chroma(cp.format) {
                            es_fmt.video.chroma = chroma;
                            es_fmt.codec = chroma;
                        }
                    } else if cp.codec_id == AvCodecId::H264
                        && matches!(fmt.name.as_str(), "flv" | "matroska" | "mp4")
                    {
                        es_fmt.original_fourcc = VlcFourcc::from_bytes(*b"avc1");
                    }

                    es_fmt.video.width = cp.width.max(0) as u32;
                    es_fmt.video.height = cp.height.max(0) as u32;
                    es_fmt.video.visible_width = es_fmt.video.width;
                    es_fmt.video.visible_height = es_fmt.video.height;

                    get_rotation(&mut es_fmt, s);
                    get_dovi_config(&mut es_fmt, s);
                    get_palette(&mut es_fmt, s);

                    if let Some(rate) = s.guessed_frame_rate {
                        if rate.num != 0 && rate.den != 0 {
                            es_fmt.video.frame_rate = rate.num.max(0) as u32;
                            es_fmt.video.frame_rate_base = rate.den.max(0) as u32;
                        }
                    }
                    if let Some(ar) = s.guessed_sar {
                        if ar.num != 0 && ar.den != 0 {
                            es_fmt.video.sar_num = ar.num.max(0) as u32;
                            es_fmt.video.sar_den = ar.den.max(0) as u32;
                        }
                    }
                }
                AvMediaType::Subtitle => {
                    es_fmt = EsFormat::init(EsCategory::Spu, fcc);
                    es_fmt.original_fourcc = codec_tag_to_fourcc(cp.codec_tag);

                    if fmt.name.starts_with("matroska")
                        && cp.codec_id == AvCodecId::DvdSubtitle
                        && !cp.extradata.is_empty()
                    {
                        vobsub_extra_parse(&mut es_fmt.subs, &cp.extradata);
                    } else if cp.codec_id == AvCodecId::DvbSubtitle && cp.extradata.len() > 3 {
                        let w0 = u16::from_be_bytes([cp.extradata[0], cp.extradata[1]]) as u32;
                        let w1 = u16::from_be_bytes([cp.extradata[2], cp.extradata[3]]) as u32;
                        es_fmt.subs.dvb_id = w0 | (w1 << 16);
                    } else if cp.codec_id == AvCodecId::MovText && !cp.extradata.is_empty() {
                        es_fmt.extra = cp.extradata.clone();
                    }
                }
                AvMediaType::Attachment => {
                    es_fmt = EsFormat::init(EsCategory::Unknown, VlcFourcc::default());
                    es_fmt.original_fourcc = codec_tag_to_fourcc(cp.codec_tag);
                    if cp.codec_id == AvCodecId::Ttf {
                        if let Some(filename) = s.metadata.get("filename") {
                            demuxer.attachments.push(InputAttachment {
                                name: filename.to_owned(),
                                mime: "application/x-truetype-font".to_owned(),
                                description: None,
                                data: cp.extradata.clone(),
                            });
                        }
                    }
                }
                AvMediaType::Data | AvMediaType::Unknown => {
                    es_fmt = EsFormat::init(EsCategory::Unknown, VlcFourcc::default());
                    es_fmt.original_fourcc = codec_tag_to_fourcc(cp.codec_tag);
                }
            }

            if let Some(lang) = s.metadata.get("language") {
                es_fmt.language = Some(lang.to_owned());
            }
            if (s.disposition & AV_DISPOSITION_DEFAULT) != 0 {
                es_fmt.priority = ES_PRIORITY_SELECTABLE_MIN + 1000;
            }

            if cp.codec_type != AvMediaType::Attachment && cp.codec_type != AvMediaType::Data {
                let b_ogg = fmt.name == "ogg";
                let mut extra = cp.extradata.as_slice();

                if cp.codec_id == AvCodecId::Theora && b_ogg {
                    let mut headers: Vec<&[u8]> = Vec::with_capacity(3);
                    for _ in 0..3 {
                        if extra.len() < 2 {
                            break;
                        }
                        let sz = u16::from_be_bytes([extra[0], extra[1]]) as usize;
                        if extra.len() < 2 + sz {
                            break;
                        }
                        headers.push(&extra[2..2 + sz]);
                        extra = &extra[2 + sz..];
                    }
                    if !headers.is_empty() {
                        if let Some(packed) = xiph_pack_headers(&headers) {
                            es_fmt.extra = packed;
                        }
                    }
                } else if cp.codec_id == AvCodecId::Speex && b_ogg {
                    if !extra.is_empty() {
                        if let Some(packed) = xiph_pack_headers(&[extra, &SPEEX_DUMMY_COMMENT]) {
                            es_fmt.extra = packed;
                        }
                    }
                } else if cp.codec_id == AvCodecId::Opus {
                    if !extra.is_empty() {
                        if let Some(packed) = xiph_pack_headers(&[extra, &OPUS_DUMMY_COMMENT]) {
                            es_fmt.extra = packed;
                        }
                    }
                } else if !cp.extradata.is_empty() && es_fmt.extra.is_empty() {
                    es_fmt.extra = extra.to_vec();
                } else if cp.codec_id == AvCodecId::Av1 {
                    es_fmt.packetized = false;
                }

                es_fmt.id = i as i32;
                let es_id = es_out.add_es(&es_fmt);
                demuxer.tracks[i].es_id = es_id;
                if let Some(id) = es_id {
                    demuxer.tracks[i].es_format = es_fmt;
                    if (s.disposition & AV_DISPOSITION_DEFAULT) != 0 {
                        let _ = es_out.set_es_default(id);
                    }
                }
            }
        }

        let i_start_time = if demuxer.start_time_av != AV_NOPTS_VALUE {
            from_av_ts_nz(demuxer.start_time_av)
        } else {
            VLC_TICK_INVALID
        };

        let chapters = backend.chapters();
        if !chapters.is_empty() {
            let mut title = InputTitle {
                length: if demuxer.duration_av != AV_NOPTS_VALUE {
                    from_av_ts_nz(demuxer.duration_av)
                } else {
                    0
                },
                seekpoints: Vec::with_capacity(chapters.len()),
            };
            let base_offset = if i_start_time != VLC_TICK_INVALID {
                i_start_time
            } else {
                0
            };
            for ch in chapters {
                let ch_name = ch
                    .metadata
                    .get("title")
                    .or_else(|| demuxer.metadata.get("title"))
                    .map(|t| ensure_utf8(t.as_bytes()));
                let time_offset = from_avscale(ch.start, ch.time_base)
                    .saturating_sub(base_offset)
                    .saturating_add(VLC_TICK_0);
                title.seekpoints.push(SeekPoint {
                    name: ch_name,
                    time_offset,
                });
            }
            demuxer.title = Some(title);
        }

        demuxer.reset_time(es_out, 0);
        Ok(demuxer)
    }

    /// Reads and dispatches a single demuxed packet (`Demux`).
    pub fn demux(&mut self, es_out: &mut dyn EsOut, backend: &mut dyn AvformatBackend) -> DemuxStatus {
        let pkt = match backend.read_frame() {
            Ok(pkt) => pkt,
            Err(AVERROR_EAGAIN) => return DemuxStatus::Success,
            Err(_) => return DemuxStatus::Eof,
        };

        if pkt.stream_index < 0 || (pkt.stream_index as usize) >= self.tracks.len() {
            return DemuxStatus::Success;
        }
        let track_idx = pkt.stream_index as usize;
        let streams = backend.streams();
        if track_idx >= streams.len() {
            return DemuxStatus::Success;
        }

        let stream = &streams[track_idx];
        if stream.time_base.den <= 0 {
            return DemuxStatus::Success;
        }

        // Handle dynamic extradata updates (e.g. FLV).
        if let Some(new_extra) = pkt
            .side_data
            .iter()
            .find(|sd| sd.kind == AvPacketSideDataType::NewExtradata)
            .map(|sd| &sd.data)
        {
            if !new_extra.is_empty() && *new_extra != self.tracks[track_idx].es_format.extra {
                self.tracks[track_idx].es_format.extra = new_extra.clone();
                let ok = self.tracks[track_idx]
                    .es_id
                    .is_some_and(|id| es_out.set_es_fmt(id, &self.tracks[track_idx].es_format).is_ok());
                if !ok {
                    self.tracks[track_idx].es_format.extra.clear();
                    return DemuxStatus::Eof;
                }
            }
        }

        let codec_id = stream.codecpar.codec_id;
        let codec_type = stream.codecpar.codec_type;
        let time_base = stream.time_base;

        let mut frame = if codec_id == AvCodecId::Ssa {
            let order = self.i_ssa_order;
            self.i_ssa_order = self.i_ssa_order.wrapping_add(1);
            match build_ssa_frame(&pkt, order) {
                Some(f) => f,
                None => return DemuxStatus::Success,
            }
        } else if codec_id == AvCodecId::DvbSubtitle {
            build_dvb_subtitle_frame(&pkt)
        } else {
            VlcFrame::new(pkt.data.clone())
        };

        if (pkt.flags & AV_PKT_FLAG_KEY) != 0 {
            frame.flags |= BLOCK_FLAG_TYPE_I;
        }

        if codec_id == AvCodecId::Av1 {
            match av1_unpack_sample(frame.data) {
                Some(unpacked) => frame.data = unpacked,
                None => return DemuxStatus::Eof,
            }
        }

        let i_start_time = if self.start_time_av != AV_NOPTS_VALUE {
            from_av_ts_nz(self.start_time_av)
        } else {
            0
        };

        frame.dts = if pkt.dts == AV_NOPTS_VALUE {
            VLC_TICK_INVALID
        } else {
            from_avscale(pkt.dts, time_base)
                .saturating_sub(i_start_time)
                .saturating_add(VLC_TICK_0)
        };

        frame.pts = if pkt.pts == AV_NOPTS_VALUE {
            VLC_TICK_INVALID
        } else {
            from_avscale(pkt.pts, time_base)
                .saturating_sub(i_start_time)
                .saturating_add(VLC_TICK_0)
        };

        if pkt.duration > 0 && frame.length <= 0 {
            frame.length = from_avscale(pkt.duration, time_base);
        }

        // Format-specific workarounds (FLV).
        if self.fmt.name == "flv" {
            if codec_type == AvMediaType::Video && pkt.dts != AV_NOPTS_VALUE && pkt.dts == pkt.pts {
                frame.pts = VLC_TICK_INVALID;
            }
            if codec_type == AvMediaType::Audio && codec_id == AvCodecId::Aac {
                let track_pcr = self.tracks[track_idx].pcr;
                if track_pcr != VLC_TICK_INVALID
                    && track_pcr.saturating_add(frame.length) > frame.dts
                {
                    let corrected = track_pcr.saturating_add(frame.length);
                    frame.dts = corrected;
                    frame.pts = corrected;
                }
            }
        }

        if frame.dts != VLC_TICK_INVALID && self.tracks[track_idx].es_id.is_some() {
            self.tracks[track_idx].pcr = frame.dts;
        }

        let mut i_ts_max = VLC_TICK_MIN;
        for tr in &self.tracks {
            if tr.es_id.is_some() {
                i_ts_max = i_ts_max.max(tr.pcr);
            }
        }

        let mut i_ts_min = VLC_TICK_MAX;
        let window = vlc_tick_from_sec(10);
        for tr in &self.tracks {
            if tr.es_id.is_some()
                && tr.pcr != VLC_TICK_INVALID
                && tr.pcr.saturating_add(window) >= i_ts_max
            {
                i_ts_min = i_ts_min.min(tr.pcr);
            }
        }

        if i_ts_min >= self.i_pcr && i_ts_min != VLC_TICK_MAX {
            self.i_pcr = i_ts_min;
            es_out.set_pcr(self.i_pcr);
            self.update_seek_point(self.i_pcr);
        }

        if let Some(es_id) = self.tracks[track_idx].es_id {
            es_out.send(es_id, frame);
        }

        DemuxStatus::Success
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control(
        &mut self,
        stream: &dyn DemuxStream,
        es_out: &mut dyn EsOut,
        backend: &mut dyn AvformatBackend,
        query: DemuxQuery<'_>,
    ) -> VlcResult<()> {
        let i_start_time = if self.start_time_av != AV_NOPTS_VALUE {
            self.start_time_av
        } else {
            0
        };

        match query {
            DemuxQuery::CanSeek(can_seek) => {
                *can_seek = true;
                Ok(())
            }
            DemuxQuery::GetPosition(pos) => {
                *pos = match stream.get_size() {
                    Ok(size) if size > 0 => (stream.tell() as f64) / (size as f64),
                    _ => 0.0,
                };
                if self.duration_av != AV_NOPTS_VALUE && self.duration_av > 0 && self.i_pcr > 0 {
                    *pos = (self.i_pcr as f64) / (self.duration_av as f64);
                }
                Ok(())
            }
            DemuxQuery::SetPosition { position, precise } => {
                let target_ts = if self.duration_av != AV_NOPTS_VALUE {
                    ((self.duration_av as f64) * position) as i64 + i_start_time
                } else {
                    0
                };

                let time_seek_ok = self.duration_av != AV_NOPTS_VALUE
                    && backend
                        .seek_frame(-1, target_ts, AVSEEK_FLAG_BACKWARD)
                        .is_ok();

                if !time_seek_ok {
                    let size = stream
                        .get_size()
                        .map_err(|_| VlcError::Generic("cannot get stream size for SET_POSITION".into()))?;
                    if size > i64::MAX as u64 {
                        return Err(VlcError::Generic("stream size exceeds i64::MAX".into()));
                    }
                    let byte_pos = ((size as f64) * position) as i64;
                    backend
                        .seek_frame(-1, byte_pos, AVSEEK_FLAG_BYTE)
                        .map_err(|_| VlcError::Generic("byte seek failed".into()))?;
                    self.reset_time(es_out, -1);
                } else if precise {
                    self.reset_time(es_out, target_ts - i_start_time);
                } else {
                    self.reset_time(es_out, -1);
                }
                Ok(())
            }
            DemuxQuery::GetLength(len) => {
                *len = if self.duration_av != AV_NOPTS_VALUE {
                    from_av_ts_nz(self.duration_av)
                } else {
                    0
                };
                Ok(())
            }
            DemuxQuery::GetTime(time) => {
                *time = self.i_pcr;
                Ok(())
            }
            DemuxQuery::SetTime { time, precise } => {
                let av_ts = to_av_ts(time);
                backend
                    .seek_frame(-1, av_ts + i_start_time, AVSEEK_FLAG_BACKWARD)
                    .map_err(|_| VlcError::Generic("time seek failed".into()))?;
                if precise {
                    self.reset_time(es_out, av_ts - i_start_time);
                } else {
                    self.reset_time(es_out, -1);
                }
                Ok(())
            }
            DemuxQuery::HasUnsupportedMeta(flag) => {
                *flag = true;
                Ok(())
            }
            DemuxQuery::GetMeta(meta) => {
                for &(vlc_key, av_key) in META_FIELD_MAP {
                    if let Some(val) = self.metadata.get(av_key) {
                        if is_utf8(val) {
                            meta.set(vlc_key, val);
                        }
                    }
                }
                Ok(())
            }
            DemuxQuery::GetAttachments(out) => {
                if self.attachments.is_empty() {
                    return Err(VlcError::Generic("no attachments".into()));
                }
                *out = self.attachments.clone();
                Ok(())
            }
            DemuxQuery::GetTitleInfo {
                titles,
                title_offset,
                seekpoint_offset,
            } => {
                let Some(ref title) = self.title else {
                    return Err(VlcError::Generic("no title info".into()));
                };
                titles.clear();
                titles.push(title.clone());
                *title_offset = 0;
                *seekpoint_offset = 0;
                Ok(())
            }
            DemuxQuery::SetTitle(idx) => {
                if self.title.is_none() || idx != 0 {
                    return Err(VlcError::Generic("invalid title".into()));
                }
                Ok(())
            }
            DemuxQuery::SetSeekpoint(idx) => {
                let Some(ref title) = self.title else {
                    return Err(VlcError::Generic("no title for seekpoint".into()));
                };
                let Some(sp) = title.seekpoints.get(idx) else {
                    return Err(VlcError::Generic("seekpoint index out of range".into()));
                };
                let seek_ts = to_av_ts(sp.time_offset) + i_start_time;
                backend
                    .seek_frame(-1, seek_ts, AVSEEK_FLAG_BACKWARD)
                    .map_err(|_| VlcError::Generic("seekpoint seek failed".into()))?;
                self.reset_time(es_out, seek_ts - i_start_time);
                Ok(())
            }
            DemuxQuery::TestAndClearFlags(flags) => {
                *flags &= self.i_update;
                self.i_update &= !*flags;
                Ok(())
            }
            DemuxQuery::GetTitle(title_idx) => {
                if self.title.is_none() {
                    return Err(VlcError::Generic("no title".into()));
                }
                *title_idx = 0;
                Ok(())
            }
            DemuxQuery::GetSeekpoint(sp_idx) => {
                if self.title.is_none() {
                    return Err(VlcError::Generic("no title".into()));
                }
                *sp_idx = self.i_seekpoint;
                Ok(())
            }
            DemuxQuery::CanPause(can_pause) => {
                *can_pause = stream.can_seek();
                Ok(())
            }
            DemuxQuery::SetPauseState(paused) => {
                self.paused = paused;
                Ok(())
            }
            DemuxQuery::CanControlPace(can_pace) => {
                *can_pace = true;
                Ok(())
            }
            DemuxQuery::GetPtsDelay(delay) => {
                *delay = self.pts_delay;
                Ok(())
            }
        }
    }

    /// Updates `i_seekpoint` and sets `INPUT_UPDATE_SEEKPOINT` when crossing a chapter boundary (`UpdateSeekPoint`).
    pub fn update_seek_point(&mut self, i_time: VlcTick) {
        let Some(ref title) = self.title else {
            return;
        };
        let mut idx: isize = 0;
        for sp in &title.seekpoints {
            if i_time < sp.time_offset {
                break;
            }
            idx += 1;
        }
        idx -= 1;
        if idx >= 0 && (idx as usize) != self.i_seekpoint {
            self.i_seekpoint = idx as usize;
            self.i_update |= INPUT_UPDATE_SEEKPOINT;
        }
    }

    /// Resets demuxer PCR and track PCRs after open or seek (`ResetTime`).
    pub fn reset_time(&mut self, es_out: &mut dyn EsOut, i_time: i64) {
        let t = if self.start_time_av == AV_NOPTS_VALUE || i_time < 0 {
            VLC_TICK_INVALID
        } else {
            from_av_ts(i_time)
        };

        self.i_pcr = t;
        for tr in &mut self.tracks {
            tr.pcr = VLC_TICK_INVALID;
        }

        if t != VLC_TICK_INVALID {
            es_out.set_next_display_time(t);
            self.update_seek_point(t);
        }
    }

    /// Releases backend resources (`avformat_CloseDemux`).
    pub fn close_demux(mut self, backend: &mut dyn AvformatBackend) {
        self.tracks.clear();
        self.attachments.clear();
        self.title = None;
        backend.close_input();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MemStream {
        data: Vec<u8>,
        pos: usize,
        seekable: bool,
    }

    impl MemStream {
        fn new(data: Vec<u8>, seekable: bool) -> Self {
            Self {
                data,
                pos: 0,
                seekable,
            }
        }
    }

    impl DemuxStream for MemStream {
        fn can_seek(&self) -> bool {
            self.seekable
        }

        fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
            let end = self.pos.saturating_add(len).min(self.data.len());
            Ok(self.data[self.pos..end].to_vec())
        }

        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            let avail = self.data.len().saturating_sub(self.pos);
            let n = avail.min(buf.len());
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            if !self.seekable {
                return Err(VlcError::Unsupported("not seekable".into()));
            }
            let off = offset as usize;
            if off > self.data.len() {
                return Err(VlcError::Eof);
            }
            self.pos = off;
            Ok(())
        }

        fn tell(&self) -> u64 {
            self.pos as u64
        }

        fn get_size(&self) -> VlcResult<u64> {
            Ok(self.data.len() as u64)
        }
    }

    #[derive(Default)]
    struct MockEsOut {
        formats: Vec<EsFormat>,
        default_es: Option<usize>,
        pcrs: Vec<VlcTick>,
        next_display: Vec<VlcTick>,
        sent: Vec<(usize, VlcFrame)>,
    }

    impl EsOut for MockEsOut {
        fn add_es(&mut self, fmt: &EsFormat) -> Option<usize> {
            let id = self.formats.len();
            self.formats.push(fmt.clone());
            Some(id)
        }

        fn set_es_default(&mut self, es_id: usize) -> VlcResult<()> {
            self.default_es = Some(es_id);
            Ok(())
        }

        fn set_es_fmt(&mut self, es_id: usize, fmt: &EsFormat) -> VlcResult<()> {
            self.formats[es_id] = fmt.clone();
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn set_next_display_time(&mut self, time: VlcTick) {
            self.next_display.push(time);
        }

        fn send(&mut self, es_id: usize, frame: VlcFrame) {
            self.sent.push((es_id, frame));
        }
    }

    struct MockBackend {
        fmt: AvInputFormat,
        streams: Vec<AvStream>,
        chapters: Vec<AvChapter>,
        metadata: AvDictionary,
        packets: Vec<AvPacket>,
        pkt_idx: usize,
        start_time: i64,
        duration: i64,
        last_seek: Option<(i32, i64, i32)>,
        closed: bool,
    }

    impl AvformatBackend for MockBackend {
        fn find_input_format(&self, name: &str) -> Option<AvInputFormat> {
            if name == self.fmt.name {
                Some(self.fmt.clone())
            } else {
                None
            }
        }

        fn probe_input_format(&self, _probe: &AvProbeData) -> Option<AvInputFormat> {
            Some(self.fmt.clone())
        }

        fn open_input(
            &mut self,
            _url: &str,
            _fmt: Option<&AvInputFormat>,
            options: &mut AvDictionary,
            _seekable: bool,
        ) -> VlcResult<()> {
            options.remove("probesize");
            Ok(())
        }

        fn find_stream_info(&mut self, _stream_options: &mut [AvDictionary]) -> VlcResult<()> {
            Ok(())
        }

        fn format_info(&self) -> &AvInputFormat {
            &self.fmt
        }

        fn streams(&self) -> &[AvStream] {
            &self.streams
        }

        fn chapters(&self) -> &[AvChapter] {
            &self.chapters
        }

        fn metadata(&self) -> &AvDictionary {
            &self.metadata
        }

        fn start_time(&self) -> i64 {
            self.start_time
        }

        fn duration(&self) -> i64 {
            self.duration
        }

        fn read_frame(&mut self) -> Result<AvPacket, i32> {
            if self.pkt_idx < self.packets.len() {
                let p = self.packets[self.pkt_idx].clone();
                self.pkt_idx += 1;
                Ok(p)
            } else {
                Err(AVERROR_EOF)
            }
        }

        fn seek_frame(&mut self, stream_index: i32, timestamp: i64, flags: i32) -> Result<(), i32> {
            self.last_seek = Some((stream_index, timestamp, flags));
            Ok(())
        }

        fn get_vlc_fourcc(&self, codec_id: AvCodecId) -> VlcFourcc {
            match codec_id {
                AvCodecId::H264 => VlcFourcc::from_bytes(*b"h264"),
                AvCodecId::Aac => VlcFourcc::from_bytes(*b"mp4a"),
                AvCodecId::Av1 => VlcFourcc::from_bytes(*b"av01"),
                _ => VlcFourcc::default(),
            }
        }

        fn get_vlc_chroma(&self, _pix_fmt: i32) -> Option<VlcFourcc> {
            Some(VlcFourcc::from_bytes(*b"I420"))
        }

        fn close_input(&mut self) {
            self.closed = true;
        }
    }

    #[test]
    fn test_rotation_and_orientation_transform() {
        // 90 deg CCW matrix in 16.16 fixed point -> ORIENT_ROTATED_270
        let matrix: [i32; 9] = [0, -65536, 0, 65536, 0, 0, 0, 0, 1 << 30];
        let mut matrix_bytes = Vec::with_capacity(36);
        for v in matrix {
            matrix_bytes.extend_from_slice(&v.to_ne_bytes());
        }
        let mut stream = AvStream::default();
        stream.codecpar.coded_side_data.push(AvPacketSideData {
            kind: AvPacketSideDataType::DisplayMatrix,
            data: matrix_bytes,
        });
        let mut fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        get_rotation(&mut fmt, &stream);
        assert_eq!(fmt.video.orientation, VideoOrientation::Rotated270);

        // Metadata fallback rotation
        let mut stream_meta = AvStream::default();
        stream_meta.metadata.set("rotate", "90");
        let mut fmt_meta = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        get_rotation(&mut fmt_meta, &stream_meta);
        assert_eq!(fmt_meta.video.orientation, VideoOrientation::Rotated90);
    }

    #[test]
    fn test_ssa_and_dvb_framing() {
        let pkt = AvPacket {
            stream_index: 0,
            data: b"Dialogue: 2,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello".to_vec(),
            ..AvPacket::default()
        };
        let frame = build_ssa_frame(&pkt, 7).expect("valid SSA dialogue");
        assert_eq!(frame.data, b"7,2,Default,,0,0,0,,Hello\0");
        assert_eq!(frame.length, vlc_tick_from_sec(2) + vlc_tick_from_ms(50) / 100);

        let dvb_pkt = AvPacket {
            stream_index: 0,
            data: vec![0xAA, 0xBB],
            ..AvPacket::default()
        };
        let dvb = build_dvb_subtitle_frame(&dvb_pkt);
        assert_eq!(dvb.data, vec![0x20, 0x00, 0xAA, 0xBB, 0x3f]);
    }

    #[test]
    fn test_probe_blacklist_psxstr_xiph_and_av1() {
        assert!(is_blacklisted_format("mpegts"));
        assert!(!is_blacklisted_format("matroska"));
        assert!(is_allowed_psxstr_path(Some("MOVIE.STR")));
        assert!(!is_allowed_psxstr_path(Some("image.bin")));

        let packed = xiph_pack_headers(&[b"head", &SPEEX_DUMMY_COMMENT]).unwrap();
        assert_eq!(packed[0], 1); // 2 headers => count - 1 = 1
        assert_eq!(packed[1], 4);
        assert_eq!(&packed[2..6], b"head");
        assert_eq!(&packed[6..], &SPEEX_DUMMY_COMMENT);

        // Single AV1 sequence header OBU without size field or TD OBU
        let unpacked = av1_unpack_sample(vec![0x08, 0xAA, 0xBB]).unwrap();
        assert_eq!(unpacked, vec![0x12, 0x00, 0x0A, 0x02, 0xAA, 0xBB]);
    }

    #[test]
    fn test_demux_lifecycle_and_control() {
        let mut stream = MemStream::new([0x1Au8, 0x45, 0xDF, 0xA3].repeat(1024), true);
        let mut es_out = MockEsOut::default();

        let mut meta = AvDictionary::new();
        meta.set("title", "Test Clip");
        let mut vstream = AvStream {
            time_base: AvRational::new(1, 1000),
            disposition: AV_DISPOSITION_DEFAULT,
            ..AvStream::default()
        };
        vstream.codecpar.codec_type = AvMediaType::Video;
        vstream.codecpar.codec_id = AvCodecId::H264;
        vstream.codecpar.width = 1920;
        vstream.codecpar.height = 1080;

        let mut backend = MockBackend {
            fmt: AvInputFormat {
                name: "matroska".into(),
                long_name: Some("Matroska / WebM".into()),
            },
            streams: vec![vstream],
            chapters: vec![
                AvChapter {
                    start: 0,
                    time_base: AvRational::new(1, 1000),
                    metadata: AvDictionary::new(),
                },
                AvChapter {
                    start: 2000,
                    time_base: AvRational::new(1, 1000),
                    metadata: AvDictionary::new(),
                },
            ],
            metadata: meta,
            packets: vec![AvPacket {
                stream_index: 0,
                data: vec![1, 2, 3, 4],
                dts: 2500,
                pts: 2500,
                duration: 33,
                flags: AV_PKT_FLAG_KEY,
                side_data: Vec::new(),
            }],
            pkt_idx: 0,
            start_time: 0,
            duration: 5_000_000,
            last_seek: None,
            closed: false,
        };

        let config = DemuxConfig {
            url: "memory://test.mkv".into(),
            pts_delay: vlc_tick_from_ms(300),
            ..DemuxConfig::default()
        };

        let mut demuxer =
            AvformatDemuxer::open_demux(&mut stream, &mut es_out, &mut backend, &config)
                .expect("open_demux succeeds");
        assert_eq!(es_out.default_es, Some(0));
        assert_eq!(es_out.formats[0].original_fourcc, VlcFourcc::from_bytes(*b"avc1"));

        assert_eq!(demuxer.demux(&mut es_out, &mut backend), DemuxStatus::Success);
        assert_eq!(es_out.sent.len(), 1);
        assert_eq!(es_out.sent[0].1.flags & BLOCK_FLAG_TYPE_I, BLOCK_FLAG_TYPE_I);
        assert_eq!(demuxer.i_seekpoint, 1);

        let mut flags = INPUT_UPDATE_SEEKPOINT;
        demuxer
            .control(&stream, &mut es_out, &mut backend, DemuxQuery::TestAndClearFlags(&mut flags))
            .unwrap();
        assert_eq!(flags, INPUT_UPDATE_SEEKPOINT);

        let mut vlc_meta = VlcMeta::new();
        demuxer
            .control(&stream, &mut es_out, &mut backend, DemuxQuery::GetMeta(&mut vlc_meta))
            .unwrap();
        assert_eq!(vlc_meta.get("Title"), Some("Test Clip"));

        assert_eq!(demuxer.demux(&mut es_out, &mut backend), DemuxStatus::Eof);
        demuxer.close_demux(&mut backend);
        assert!(backend.closed);
    }

    #[test]
    fn test_io_read_and_seek() {
        let mut stream = MemStream::new(b"abcdef".to_vec(), true);
        assert_eq!(io_seek(&mut stream, 0, AVSEEK_SIZE), 6);
        assert_eq!(io_seek(&mut stream, -1, SEEK_SET), -1);
        assert_eq!(io_seek(&mut stream, 6, SEEK_SET), -1);
        assert_eq!(io_seek(&mut stream, 2, SEEK_SET), 2);
        assert_eq!(io_seek(&mut stream, 1, SEEK_CUR), 3);

        let mut buf = [0u8; 3];
        assert_eq!(io_read(&mut stream, &mut buf), Ok(3));
        assert_eq!(&buf, b"def");
        assert_eq!(io_read(&mut stream, &mut buf), Err(AVERROR_EOF));
    }
}
