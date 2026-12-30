//! Pure-Rust port of `videolan/vlc` `modules/demux/ogg.c` (Ogg stream demuxer).
//!
//! Original C module:
//! - Upstream path: `modules/demux/ogg.c` (alongside declarations and inline helpers
//!   from `modules/demux/ogg.h`, `modules/demux/ogg_granule.c`, `modules/demux/oggseek.h`,
//!   `modules/demux/xiph.h`, `modules/demux/xiph_metadata.h`, and `modules/demux/opus.h`)
//! - Copyright (C) 2001-2007 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@netcourrier.com>,
//!            Andre Pang <Andre.Pang@csiro.au> (Annodex support)
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later, per upstream VLC headers)

use std::collections::{HashMap, VecDeque};
use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/ogg.c`.
pub const MODULE_SHORTNAME: &str = "OGG";
pub const MODULE_DESCRIPTION: &str = "OGG demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 50;
pub const MODULE_SHORTCUT: &str = "ogg";
pub const MODULE_FILE_EXTENSIONS: &[&str] = &["oga", "ogg", "ogm", "ogv", "ogx", "opus", "spx"];
pub const OGG_MIME_TYPES: &[&str] = &["application/ogg", "video/ogg", "audio/ogg"];

/// Codec FourCC constants referenced by `modules/demux/ogg.c`.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_DAALA: VlcFourcc = VlcFourcc::from_bytes(*b"daal");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_KATE: VlcFourcc = VlcFourcc::from_bytes(*b"kate");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_OGGSPOTS: VlcFourcc = VlcFourcc::from_bytes(*b"spot");

/// OggDS constants from `modules/demux/ogg.h`.
pub const PACKET_TYPE_HEADER: u8 = 0x01;
pub const PACKET_TYPE_BITS: u8 = 0x07;
pub const PACKET_LEN_BITS01: u8 = 0xc0;
pub const PACKET_LEN_BITS2: u8 = 0x02;
pub const PACKET_IS_SYNCPOINT: u8 = 0x08;
pub const OGGDS_RESOLUTION: u64 = 10_000_000;

/// Vorbis header identification constants from `modules/demux/ogg.c`.
pub const VORBIS_HEADER_IDENTIFICATION: i32 = 1;
pub const VORBIS_HEADER_COMMENT: i32 = 2;
pub const VORBIS_HEADER_SETUP: i32 = 3;

#[inline]
pub const fn vorbis_header_to_flag(i: i32) -> i32 {
    1 << (i - 1)
}

#[inline]
pub const fn vorbis_headers_valid(headers_flags: i32) -> bool {
    (headers_flags & 0x07) == 0x07
}

/// Seeking and page constants from `modules/demux/oggseek.h`.
pub const PAGE_HEADER_BYTES: usize = 27;
pub const OGGSEEK_BYTES_TO_READ: usize = 8500;
pub const OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES: usize = OGGSEEK_BYTES_TO_READ * 25;

/// Xiph header count limit from `modules/demux/xiph.h`.
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Theora frame type bits from `modules/demux/ogg_granule.c`.
pub const THEORA_FTYPE_NOTDATA: u8 = 0x80;
pub const THEORA_FTYPE_INTERFRAME: u8 = 0x40;

/// `VlcFrame::flags` bit constants matching `vlc_frame.h` / `vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
pub const BLOCK_FLAG_TYPE_I: u32 = 1 << 1;
pub const BLOCK_FLAG_HEADER: u32 = 1 << 7;
pub const BLOCK_FLAG_PREROLL: u32 = 1 << 9;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 1 << 11;

/// Input update flags (`INPUT_UPDATE_*`).
pub const INPUT_UPDATE_TITLE_LIST: u32 = 1 << 0;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 1 << 1;
pub const INPUT_UPDATE_META: u32 = 1 << 2;

/// Metadata key constants matching `vlc_meta.h`.
pub const VLC_META_TITLE: &str = "title";
pub const VLC_META_ARTIST: &str = "artist";
pub const VLC_META_GENRE: &str = "genre";
pub const VLC_META_COPYRIGHT: &str = "copyright";
pub const VLC_META_ALBUM: &str = "album";
pub const VLC_META_TRACK_NUMBER: &str = "track_number";
pub const VLC_META_DESCRIPTION: &str = "description";
pub const VLC_META_DATE: &str = "date";
pub const VLC_META_PUBLISHER: &str = "publisher";
pub const VLC_META_ENCODED_BY: &str = "encoded_by";
pub const VLC_META_ARTWORK_URL: &str = "artwork_url";
pub const VLC_META_TRACK_TOTAL: &str = "track_total";
pub const VLC_META_ALBUM_ARTIST: &str = "album_artist";
pub const VLC_META_DISC_NUMBER: &str = "disc_number";
pub const VLC_META_DISC_TOTAL: &str = "disc_total";

/// Audio channel bitmask constants matching `vlc_es.h`.
pub const AOUT_CHAN_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_LFE: u32 = 1 << 12;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: u32 = AOUT_CHANS_2_0
    | AOUT_CHAN_MIDDLELEFT
    | AOUT_CHAN_MIDDLERIGHT
    | AOUT_CHAN_CENTER
    | AOUT_CHAN_REARCENTER
    | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

const PI_CHANNELS_MAP: [u32; 9] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_6_1_MIDDLE,
    AOUT_CHANS_7_1,
];

/// Kate category lookup table from `modules/demux/xiph_metadata.h`.
pub const KATE_I18N_CATEGORIES: &[(&str, &str)] = &[
    ("CC", "Closed captions"),
    ("SUB", "Subtitles"),
    ("TAD", "Textual audio descriptions"),
    ("KTV", "Karaoke"),
    ("TIK", "Ticker text"),
    ("AR", "Active regions"),
    ("NB", "Semantic annotations"),
    ("META", "Metadata"),
    ("TRX", "Transcript"),
    ("LRC", "Lyrics"),
    ("LIN", "Linguistic markup"),
    ("CUE", "Cue points"),
    ("subtitles", "Subtitles"),
    ("spu-subtitles", "Subtitles (images)"),
    ("lyrics", "Lyrics"),
    ("K-SPU", "Subtitles (images)"),
    ("K-SLD-T", "Slides (text)"),
    ("K-SLD-I", "Slides (images)"),
];

/// Finds a localized human-readable description for a Kate category tag (`FindKateCategoryName`).
pub fn find_kate_category_name(tag: &str) -> &str {
    for &(k, v) in KATE_I18N_CATEGORIES {
        if k == tag {
            return v;
        }
    }
    tag
}

/// Demux step outcome matching VLC's `VLC_DEMUXER_*` return values.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success = 1,
    Eof = 0,
    Error = -1,
}

/// OggDS video header extension (`stream_header_video_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamHeaderVideo {
    pub width: i32,
    pub height: i32,
}

/// OggDS audio header extension (`stream_header_audio_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamHeaderAudio {
    pub channels: i16,
    pub padding: i16,
    pub blockalign: i16,
    pub avgbytespersec: i32,
}

/// OggDS stream header variant (`sh` union in `stream_header_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamHeaderSpecific {
    None,
    Video(StreamHeaderVideo),
    Audio(StreamHeaderAudio),
}

impl Default for StreamHeaderSpecific {
    fn default() -> Self {
        Self::None
    }
}

/// OggDS stream header (`stream_header_t` in `modules/demux/ogg.c`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamHeader {
    pub streamtype: [u8; 8],
    pub subtype: [u8; 4],
    pub size: i32,
    pub time_unit: i64,
    pub samples_per_unit: i64,
    pub default_len: i32,
    pub buffersize: i32,
    pub bits_per_sample: i16,
    pub padding: i16,
    pub sh: StreamHeaderSpecific,
}

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Replay gain descriptor (`audio_replay_gain_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AudioReplayGain {
    pub has_track_gain: bool,
    pub track_gain: f32,
    pub has_album_gain: bool,
    pub album_gain: f32,
    pub has_track_peak: bool,
    pub track_peak: f32,
    pub has_album_peak: bool,
    pub album_peak: f32,
    pub has_reference_loudness: bool,
    pub reference_loudness: f32,
}

impl AudioReplayGain {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Audio format parameters (`audio_format_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u32,
    pub blockalign: u32,
    pub bitspersample: u32,
    pub channel_type: AudioChannelType,
}

/// Video format parameters (`video_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EsFormat {
    pub id: i32,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub bitrate: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
    pub audio: AudioFormat,
    pub video: VideoFormat,
    pub audio_replay_gain: AudioReplayGain,
}

impl EsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            id: -1,
            cat,
            codec,
            profile: -1,
            level: -1,
            bitrate: 0,
            packetized: true,
            extra: Vec::new(),
            language: None,
            description: None,
            audio: AudioFormat::default(),
            video: VideoFormat::default(),
            audio_replay_gain: AudioReplayGain::default(),
        }
    }

    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
    }
}

/// Seekpoint / chapter entry (`seekpoint_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: String,
}

/// Title entry (`input_title_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputTitle {
    pub seekpoints: Vec<Seekpoint>,
}

/// Embedded attachment (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Keyframe seek index entry (`oggseek_index_entry` / `demux_index_entry_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggSeekIndexEntry {
    pub value: VlcTick,
    pub pagepos: i64,
}

/// Precision timestamp accumulator (`date_t` from `vlc_tick.h`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl VlcDate {
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = self.divider_num as u128;
        let den = self.divider_den as u128;
        let total = (count as u128) * (CLOCK_FREQ as u128) * den + (self.remainder as u128);
        let inc = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(inc);
        self.date
    }

    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = self.divider_num as u128;
        let den = self.divider_den as u128;
        let total = (count as u128) * (CLOCK_FREQ as u128) * den;
        let mut dec = (total / num) as i64;
        let rem = (total % num) as u32;
        if rem > self.remainder {
            dec += 1;
            self.remainder = self.divider_num - (rem - self.remainder);
        } else {
            self.remainder -= rem;
        }
        self.date = self.date.saturating_sub(dec);
        self.date
    }
}

/// Computes `vlc_tick_from_samples(samples, rate)` matching `vlc_tick.h`.
#[inline]
pub const fn vlc_tick_from_samples(samples: i64, rate: i64) -> VlcTick {
    if rate <= 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Greatest common divisor (`GCD` in `vlc_common.h`).
#[inline]
pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Reduces a fraction `(num, den)` so both fit within `max` (0 means `u32::MAX`) (`vlc_ureduce`).
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32) {
    let limit = if max == 0 { u32::MAX as u64 } else { max };
    if den == 0 {
        return (1, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let g = gcd_u64(num, den);
    let mut a0 = num / g;
    let mut a1 = den / g;
    if a0 <= limit && a1 <= limit {
        return (a0 as u32, a1 as u32);
    }

    let mut p0: u128 = 0;
    let mut p1: u128 = 1;
    let mut q0: u128 = 1;
    let mut q1: u128 = 0;
    let mut x = a0 as u128;
    let mut y = a1 as u128;
    let lim = limit as u128;

    loop {
        let q = x / y;
        let r = x % y;
        let p2 = q * p1 + p0;
        let q2 = q * q1 + q0;
        if p2 > lim || q2 > lim {
            break;
        }
        p0 = p1;
        p1 = p2;
        q0 = q1;
        q1 = q2;
        if r == 0 {
            break;
        }
        x = y;
        y = r;
    }

    if q1 == 0 {
        a0 = a0.min(limit);
        a1 = a1.min(limit).max(1);
        (a0 as u32, a1 as u32)
    } else {
        (p1 as u32, q1 as u32)
    }
}

/// MSB-first bitstream reader (`bs_t` from `vlc_bits.h`).
#[derive(Debug, Clone)]
pub struct BsReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BsReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    #[inline]
    pub fn eof(&self) -> bool {
        self.bit_pos >= self.data.len() * 8
    }

    #[inline]
    pub fn skip(&mut self, bits: usize) {
        self.bit_pos = self.bit_pos.saturating_add(bits);
    }

    pub fn read(&mut self, bits: usize) -> u32 {
        if bits == 0 || bits > 32 {
            return 0;
        }
        let mut val = 0u32;
        for _ in 0..bits {
            let byte_idx = self.bit_pos / 8;
            let bit_in_byte = 7 - (self.bit_pos % 8);
            let bit = if byte_idx < self.data.len() {
                ((self.data[byte_idx] >> bit_in_byte) & 1) as u32
            } else {
                0
            };
            val = (val << 1) | bit;
            self.bit_pos += 1;
        }
        val
    }
}

/// LSB-first Ogg bit reader (`oggpack_buffer` from libogg).
#[derive(Debug, Clone)]
pub struct OggPackBuffer<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> OggPackBuffer<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    #[inline]
    pub fn adv(&mut self, bits: usize) {
        self.bit_pos = self.bit_pos.saturating_add(bits);
    }

    pub fn read(&mut self, bits: usize) -> i64 {
        if bits == 0 || bits > 32 {
            return -1;
        }
        let total_bits = self.data.len() * 8;
        if self.bit_pos.saturating_add(bits) > total_bits {
            self.bit_pos = total_bits;
            return -1;
        }
        let mut val: u64 = 0;
        for i in 0..bits {
            let idx = self.bit_pos + i;
            let bit = ((self.data[idx / 8] >> (idx % 8)) & 1) as u64;
            val |= bit << i;
        }
        self.bit_pos += bits;
        val as i64
    }
}

#[inline]
fn get_wle(p: &[u8]) -> u16 {
    u16::from_le_bytes([p[0], p[1]])
}

#[inline]
fn get_dwle(p: &[u8]) -> u32 {
    u32::from_le_bytes([p[0], p[1], p[2], p[3]])
}

#[inline]
fn get_qwle(p: &[u8]) -> u64 {
    u64::from_le_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]])
}

#[inline]
fn get_wbe(p: &[u8]) -> u16 {
    u16::from_be_bytes([p[0], p[1]])
}

#[inline]
fn get_dwbe(p: &[u8]) -> u32 {
    u32::from_be_bytes([p[0], p[1], p[2], p[3]])
}

#[inline]
fn get_dw24be(p: &[u8]) -> u32 {
    ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | (p[2] as u32)
}

/// Fills physical channel layout mask from channel count (`fill_channels_info`).
pub fn fill_channels_info(audio: &mut AudioFormat) {
    let chans = audio.channels as usize;
    if chans < PI_CHANNELS_MAP.len() {
        audio.physical_channels = PI_CHANNELS_MAP[chans];
    }
}

/// Computes Ogg CRC-32 (polynomial `0x04c11db7`, non-reflected) used by `ogg_sync_state`.
fn ogg_crc32(data: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &b in data {
        crc ^= (b as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04c1_1db7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Physical Ogg page (`ogg_page`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggPage {
    pub header: Vec<u8>,
    pub body: Vec<u8>,
}

impl OggPage {
    #[inline]
    pub fn version(&self) -> u8 {
        self.header.get(4).copied().unwrap_or(0)
    }

    #[inline]
    pub fn continued(&self) -> bool {
        (self.header.get(5).copied().unwrap_or(0) & 0x01) != 0
    }

    #[inline]
    pub fn bos(&self) -> bool {
        (self.header.get(5).copied().unwrap_or(0) & 0x02) != 0
    }

    #[inline]
    pub fn eos(&self) -> bool {
        (self.header.get(5).copied().unwrap_or(0) & 0x04) != 0
    }

    #[inline]
    pub fn granulepos(&self) -> i64 {
        if self.header.len() < 14 {
            return -1;
        }
        i64::from_le_bytes(self.header[6..14].try_into().unwrap_or([0; 8]))
    }

    #[inline]
    pub fn serialno(&self) -> i32 {
        if self.header.len() < 18 {
            return 0;
        }
        i32::from_le_bytes(self.header[14..18].try_into().unwrap_or([0; 4]))
    }

    #[inline]
    pub fn pageno(&self) -> u32 {
        if self.header.len() < 22 {
            return 0;
        }
        u32::from_le_bytes(self.header[18..22].try_into().unwrap_or([0; 4]))
    }

    #[inline]
    pub fn packets(&self) -> usize {
        if self.header.len() < PAGE_HEADER_BYTES {
            return 0;
        }
        let n = self.header[26] as usize;
        self.header[PAGE_HEADER_BYTES..]
            .iter()
            .take(n)
            .filter(|&&seg| seg < 255)
            .count()
    }
}

/// Logical Ogg packet (`ogg_packet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggPacket {
    pub packet: Vec<u8>,
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub granulepos: i64,
    pub packetno: i64,
}

impl OggPacket {
    #[inline]
    pub fn bytes(&self) -> usize {
        self.packet.len()
    }
}

/// Physical Ogg bitstream page framer (`ogg_sync_state`).
#[derive(Debug, Clone, Default)]
pub struct OggSyncState {
    buf: Vec<u8>,
    cursor: usize,
}

impl OggSyncState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.buf.clear();
        self.cursor = 0;
    }

    pub fn clear(&mut self) {
        self.reset();
    }

    pub fn wrote(&mut self, bytes: &[u8]) {
        if self.cursor > 0 {
            self.buf.drain(..self.cursor);
            self.cursor = 0;
        }
        self.buf.extend_from_slice(bytes);
    }

    /// Extracts the next valid Ogg page (`ogg_sync_pageout` == 1), returning `None` if more bytes are needed.
    pub fn pageout(&mut self) -> Option<OggPage> {
        loop {
            let avail = &self.buf[self.cursor..];
            if avail.len() < PAGE_HEADER_BYTES {
                return None;
            }
            if &avail[0..4] != b"OggS" {
                if let Some(pos) = avail[1..].windows(4).position(|w| w == b"OggS") {
                    self.cursor += pos + 1;
                    continue;
                }
                self.cursor = self.buf.len().saturating_sub(3);
                return None;
            }

            if avail[4] != 0 {
                self.cursor += 1;
                continue;
            }

            let segs = avail[26] as usize;
            let header_len = PAGE_HEADER_BYTES + segs;
            if avail.len() < header_len {
                return None;
            }

            let body_len: usize = avail[PAGE_HEADER_BYTES..header_len]
                .iter()
                .map(|&s| s as usize)
                .sum();
            let page_len = header_len + body_len;
            if avail.len() < page_len {
                return None;
            }

            let expected_crc = get_dwle(&avail[22..26]);
            let mut crc_page = avail[..page_len].to_vec();
            crc_page[22..26].fill(0);
            if ogg_crc32(&crc_page) != expected_crc {
                self.cursor += 1;
                continue;
            }

            let header = avail[..header_len].to_vec();
            let body = avail[header_len..page_len].to_vec();
            self.cursor += page_len;
            if self.cursor > 65536 {
                self.buf.drain(..self.cursor);
                self.cursor = 0;
            }
            return Some(OggPage { header, body });
        }
    }
}

/// Logical Ogg stream packetizer (`ogg_stream_state`).
#[derive(Debug, Clone, Default)]
pub struct OggStreamState {
    pub serialno: i32,
    pub pageno: i64,
    pub packetno: i64,
    pub e_o_s: bool,
    pub b_o_s_seen: bool,
    lacing: Vec<u8>,
    body: Vec<u8>,
    packets: VecDeque<OggPacket>,
    partial: Vec<u8>,
    partial_bos: bool,
}

impl OggStreamState {
    pub fn init(serialno: i32) -> Self {
        Self {
            serialno,
            pageno: -1,
            packetno: 0,
            e_o_s: false,
            b_o_s_seen: false,
            lacing: Vec::new(),
            body: Vec::new(),
            packets: VecDeque::new(),
            partial: Vec::new(),
            partial_bos: false,
        }
    }

    pub fn reset(&mut self) {
        self.pageno = -1;
        self.packetno = 0;
        self.e_o_s = false;
        self.b_o_s_seen = false;
        self.lacing.clear();
        self.body.clear();
        self.packets.clear();
        self.partial.clear();
        self.partial_bos = false;
    }

    pub fn reset_serialno(&mut self, serialno: i32) {
        self.reset();
        self.serialno = serialno;
    }

    pub fn clear(&mut self) {
        self.reset();
    }

    /// Submits a physical Ogg page into this logical stream (`ogg_stream_pagein`).
    /// Returns `Ok(())` on success or `Err(())` if the serial number or version mismatches.
    pub fn pagein(&mut self, page: &OggPage) -> Result<(), ()> {
        if page.serialno() != self.serialno || page.version() != 0 {
            return Err(());
        }
        if page.header.len() < PAGE_HEADER_BYTES {
            return Err(());
        }
        let seg_count = page.header[26] as usize;
        if page.header.len() < PAGE_HEADER_BYTES + seg_count {
            return Err(());
        }

        let continued = page.continued();
        let bos = page.bos();
        let eos = page.eos();
        let granulepos = page.granulepos();
        let segs = &page.header[PAGE_HEADER_BYTES..PAGE_HEADER_BYTES + seg_count];

        let mut offset = 0usize;
        if !continued && !self.partial.is_empty() {
            self.partial.clear();
        }
        if continued && self.partial.is_empty() {
            // Skip orphan continuation packet up to the first terminating segment.
            let mut skipped = 0usize;
            while skipped < segs.len() {
                let len = segs[skipped] as usize;
                offset = offset.saturating_add(len);
                skipped += 1;
                if len < 255 {
                    break;
                }
            }
            self.lacing.clear();
            self.body.clear();
            self.process_segments(&segs[skipped..], &page.body[offset.min(page.body.len())..], bos, eos, granulepos);
            return Ok(());
        }

        self.process_segments(segs, &page.body, bos, eos, granulepos);
        self.pageno = page.pageno() as i64;
        Ok(())
    }

    fn process_segments(
        &mut self,
        segs: &[u8],
        body: &[u8],
        bos: bool,
        eos: bool,
        granulepos: i64,
    ) {
        let completed_count = segs.iter().filter(|&&s| s < 255).count();
        let mut completed_seen = 0usize;
        let mut offset = 0usize;

        for &seg_len in segs {
            let len = seg_len as usize;
            let end = offset.saturating_add(len).min(body.len());
            if self.partial.is_empty() && completed_seen == 0 && !self.b_o_s_seen {
                self.partial_bos = bos;
            }
            if offset < end {
                self.partial.extend_from_slice(&body[offset..end]);
            }
            offset = end;

            if seg_len < 255 {
                completed_seen += 1;
                let is_last_on_page = completed_seen == completed_count;
                let pkt_data = std::mem::take(&mut self.partial);
                let pkt_bos = self.partial_bos;
                self.partial_bos = false;
                if pkt_bos {
                    self.b_o_s_seen = true;
                }
                let pkt_eos = eos && is_last_on_page;
                let pkt_granule = if is_last_on_page { granulepos } else { -1 };
                let packetno = self.packetno;
                self.packetno += 1;
                if pkt_eos {
                    self.e_o_s = true;
                }
                self.packets.push_back(OggPacket {
                    packet: pkt_data,
                    b_o_s: pkt_bos,
                    e_o_s: pkt_eos,
                    granulepos: pkt_granule,
                    packetno,
                });
            }
        }
    }

    pub fn packetout(&mut self) -> Option<OggPacket> {
        self.packets.pop_front()
    }

    pub fn packetpeek(&self) -> Option<&OggPacket> {
        self.packets.front()
    }
}

/// Computes Opus packet duration in 48 kHz samples (`opus_frame_duration` from `opus.h`).
pub fn opus_frame_duration(data: &[u8]) -> u32 {
    const SILK_FS_DIV: [u32; 4] = [6000, 3000, 1500, 1000];
    if data.is_empty() {
        return 0;
    }
    let toc = data[0];
    let nframes = match toc & 3 {
        0 => 1u32,
        1 | 2 => 2u32,
        _ => {
            if data.len() < 2 {
                return 0;
            }
            (data[1] & 0x3F) as u32
        }
    };
    let i_rate = 48000u32;
    let frame_size = if (toc & 0x80) != 0 {
        (i_rate << ((toc >> 3) & 3)) / 400
    } else if (toc & 0x60) == 0x60 {
        i_rate / (100 >> ((toc >> 3) & 1))
    } else {
        i_rate * 60 / SILK_FS_DIV[((toc >> 3) & 3) as usize]
    };
    let nsamples = nframes.saturating_mul(frame_size);
    if nsamples.saturating_mul(25) > i_rate * 3 {
        return 0;
    }
    nsamples
}

/// Splits Xiph-laced extradata into individual header packets (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty xiph extradata".into()));
    }
    let count = (extra[0] as usize) + 1;
    if count > XIPH_MAX_HEADER_COUNT || extra.len() < count {
        return Err(VlcError::Generic("invalid xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut sz = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated xiph header sizes".into()));
            }
            let b = extra[pos];
            pos += 1;
            sz = sz.saturating_add(b as usize);
            if b != 255 {
                break;
            }
        }
        total_minus_last = total_minus_last
            .checked_add(sz)
            .ok_or_else(|| VlcError::Generic("xiph size overflow".into()))?;
        sizes.push(sz);
    }

    if pos.saturating_add(total_minus_last) > extra.len() {
        return Err(VlcError::Generic("xiph payload exceeds buffer".into()));
    }

    let mut out = Vec::with_capacity(count);
    for sz in sizes {
        out.push(&extra[pos..pos + sz]);
        pos += sz;
    }
    out.push(&extra[pos..]);
    Ok(out)
}

/// Packs header packets using Xiph lacing (`xiph_PackHeaders`).
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    if packets.is_empty() || packets.len() > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid xiph packet count".into()));
    }
    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (i, p) in packets.iter().enumerate() {
        payload_size = payload_size.saturating_add(p.len());
        if i < packets.len() - 1 {
            header_size = header_size.saturating_add(1 + p.len() / 255);
        }
    }

    let mut out = Vec::with_capacity(header_size + payload_size);
    out.push((packets.len() - 1) as u8);
    for p in &packets[..packets.len() - 1] {
        let mut rem = p.len();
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
    for p in packets {
        out.extend_from_slice(p);
    }
    Ok(out)
}

/// Appends one packet to Xiph-laced header storage (`xiph_AppendHeaders`).
pub fn xiph_append_headers(headers: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let existing = if !headers.is_empty() {
        xiph_split_headers(headers)?
    } else {
        Vec::new()
    };
    if existing.len() >= XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("too many xiph headers".into()));
    }
    let mut packets = existing;
    packets.push(data);
    let packed = xiph_pack_headers(&packets)?;
    *headers = packed;
    Ok(())
}

/// Maps Windows WAVEFORMATEXTENSIBLE / TwoCC audio tags to VLC FourCC (`wf_tag_to_fourcc`).
pub fn wf_tag_to_fourcc(tag: u16) -> VlcFourcc {
    match tag {
        0x0001 => VlcFourcc::from_bytes(*b"araw"),
        0x0002 => VlcFourcc::from_bytes(*b"ms\x00\x02"),
        0x0003 => VlcFourcc::from_bytes(*b"f32l"),
        0x0006 => VlcFourcc::from_bytes(*b"alaw"),
        0x0007 => VlcFourcc::from_bytes(*b"ulaw"),
        0x0011 => VlcFourcc::from_bytes(*b"ms\x00\x11"),
        0x0050 => VlcFourcc::from_bytes(*b"mpga"),
        0x0055 => VlcFourcc::from_bytes(*b"mp3 "),
        0x00FF => VlcFourcc::from_bytes(*b"mp4a"),
        0x2000 => VLC_CODEC_A52,
        0x2001 => VlcFourcc::from_bytes(*b"dts "),
        _ => VLC_CODEC_UNKNOWN,
    }
}

/// Ogg page classification inside `LogicalStream`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum OggPageType {
    Header,
    First,
    #[default]
    Other,
}

/// Skeleton metadata and binary keypoint index (`ogg_skeleton_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggSkeleton {
    pub messages: Vec<String>,
    pub index: Vec<u8>,
    pub index_count: u64,
    pub index_stamp_den: i64,
    pub index_first_num: i64,
    pub index_last_num: i64,
}

/// Codec-specific state inside `LogicalStream` (`special` union in `ogg.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecSpecial {
    None,
    Vorbis {
        headers_flags: i32,
        prev_blocksize: i32,
    },
    Kate {
        num_headers: i32,
    },
    Dirac {
        interlaced: bool,
        old: bool,
    },
    Speex {
        framesize: i32,
        framesperpacket: i32,
    },
    Flac {
        old: bool,
    },
}

impl Default for CodecSpecial {
    fn default() -> Self {
        Self::None
    }
}

/// Logical Ogg stream state (`logical_stream_t`).
#[derive(Debug, Clone)]
pub struct LogicalStream {
    pub os: OggStreamState,
    pub fmt: EsFormat,
    pub fmt_old: EsFormat,
    pub es_id: Option<usize>,
    pub es_selected: bool,
    pub dts: VlcDate,
    pub contiguous: bool,
    pub interpolation_failed: bool,
    pub serial_no: i32,

    pub force_backup: bool,
    pub packets_backup: i32,
    pub extra_headers_packets: i32,
    pub headers: Vec<u8>,
    pub granulepos_offset: i64,

    pub pcr: VlcTick,
    pub initializing: bool,
    pub finished: bool,
    pub oggds: bool,
    pub granule_shift: i32,
    pub next_block_flags: u32,

    pub pre_skip: usize,
    pub page_type: OggPageType,
    pub first_frame_index: i8,

    pub idx: Vec<OggSeekIndexEntry>,
    pub skel: Option<OggSkeleton>,
    pub skip_frames: u32,
    pub data_start: u64,
    pub secondary_header_packets: i32,

    pub queue: VecDeque<VlcFrame>,
    pub special: CodecSpecial,
}

impl LogicalStream {
    pub fn new() -> Self {
        let mut s = Self {
            os: OggStreamState::init(0),
            fmt: EsFormat::init(EsCategory::Unknown, VLC_CODEC_UNKNOWN),
            fmt_old: EsFormat::init(EsCategory::Unknown, VLC_CODEC_UNKNOWN),
            es_id: None,
            es_selected: true,
            dts: VlcDate::default(),
            contiguous: true,
            interpolation_failed: false,
            serial_no: 0,
            force_backup: false,
            packets_backup: 0,
            extra_headers_packets: 0,
            headers: Vec::new(),
            granulepos_offset: 0,
            pcr: VLC_TICK_INVALID,
            initializing: true,
            finished: false,
            oggds: false,
            granule_shift: 0,
            next_block_flags: 0,
            pre_skip: 0,
            page_type: OggPageType::Other,
            first_frame_index: 1,
            idx: Vec::new(),
            skel: None,
            skip_frames: 0,
            data_start: 0,
            secondary_header_packets: 0,
            queue: VecDeque::new(),
            special: CodecSpecial::None,
        };
        s.dts.set(VLC_TICK_INVALID);
        s
    }

    #[inline]
    pub fn has_queued_blocks(&self) -> bool {
        !self.queue.is_empty()
    }
}

impl Default for LogicalStream {
    fn default() -> Self {
        Self::new()
    }
}

/// Checks if current packet matches a codec keyframe (`Ogg_IsKeyFrame`).
pub fn ogg_is_keyframe(stream: &LogicalStream, packet: &OggPacket) -> bool {
    if stream.oggds {
        return !packet.packet.is_empty() && (packet.packet[0] & PACKET_IS_SYNCPOINT) != 0;
    }
    match stream.fmt.codec {
        c if c == VLC_CODEC_THEORA || c == VLC_CODEC_DAALA => {
            if packet.packet.is_empty() || (packet.packet[0] & THEORA_FTYPE_NOTDATA) != 0 {
                false
            } else {
                (packet.packet[0] & THEORA_FTYPE_INTERFRAME) == 0
            }
        }
        c if c == VLC_CODEC_VP8 => ((packet.granulepos >> 3) & 0x07FF_FFFF) == 0,
        c if c == VLC_CODEC_DIRAC => match stream.special {
            CodecSpecial::Dirac { old: true, .. } => (packet.granulepos & 0x3FFF_FFFF) == 0,
            _ => (packet.granulepos & 0xFF80_00FF) == 0,
        },
        _ => true,
    }
}

/// Returns keyframe granule for a given granulepos (`Ogg_GetKeyframeGranule`).
pub fn ogg_get_keyframe_granule(stream: &LogicalStream, granule: i64) -> i64 {
    if stream.oggds {
        return -1;
    }
    let shift = stream.granule_shift.clamp(0, 62) as u32;
    match stream.fmt.codec {
        c if c == VLC_CODEC_THEORA || c == VLC_CODEC_DAALA => (granule >> shift) << shift,
        c if c == VLC_CODEC_DIRAC => match stream.special {
            CodecSpecial::Dirac { old: true, .. } => (granule >> 30) << 30,
            _ => (granule >> 31) << 31,
        },
        _ => granule,
    }
}

fn ogg_granule_to_sample_delta(stream: &LogicalStream, granule: i64) -> i64 {
    if stream.fmt.codec == VLC_CODEC_DIRAC {
        if !matches!(stream.special, CodecSpecial::Dirac { old: true, .. }) {
            return (granule >> 9) & 0x1fff;
        }
    }
    -1
}

fn ogg_granule_to_sample(stream: &LogicalStream, mut granule: i64) -> i64 {
    match stream.fmt.codec {
        c if c == VLC_CODEC_THEORA => {
            if stream.first_frame_index == 0 && !stream.oggds {
                granule += 1;
            }
            let shift = stream.granule_shift.clamp(0, 62) as u32;
            let iframe = granule >> shift;
            let pframe = granule - (iframe << shift);
            iframe + pframe
        }
        c if c == VLC_CODEC_DAALA || c == VLC_CODEC_KATE => {
            let shift = stream.granule_shift.clamp(0, 62) as u32;
            let iframe = granule >> shift;
            let pframe = granule - (iframe << shift);
            iframe + pframe
        }
        c if c == VLC_CODEC_VP8 || c == VLC_CODEC_OGGSPOTS => {
            let shift = stream.granule_shift.clamp(0, 62) as u32;
            granule >> shift
        }
        c if c == VLC_CODEC_DIRAC => match stream.special {
            CodecSpecial::Dirac { old: true, .. } => (granule >> 30) + (granule & 0x3FFF_FFFF),
            _ => granule >> 31,
        },
        _ => granule,
    }
}

fn ogg_shift_packet_sample(stream: &LogicalStream, mut sample: i64, start: bool) -> i64 {
    let end_to_start_offset: i64 = if stream.oggds {
        if start { 0 } else { 1 }
    } else if start {
        -1
    } else {
        0
    };

    if stream.fmt.cat == EsCategory::Video {
        if stream.fmt.codec == VLC_CODEC_DIRAC {
            let interlaced = matches!(stream.special, CodecSpecial::Dirac { interlaced: true, .. });
            sample += (if interlaced { 1 } else { 2 }) * (end_to_start_offset + 1);
        } else {
            sample += end_to_start_offset;
        }
    } else if stream.fmt.cat == EsCategory::Audio {
        if stream.fmt.codec == VLC_CODEC_SPEEX {
            if let CodecSpecial::Speex {
                framesize,
                framesperpacket,
            } = stream.special
            {
                sample += end_to_start_offset * (framesize as i64) * (framesperpacket as i64);
            }
        } else if end_to_start_offset != 0 {
            return -1;
        }
    }
    sample
}

/// Converts a sample index to VLC tick timestamp (`Ogg_SampleToTime`).
pub fn ogg_sample_to_time(stream: &LogicalStream, sample: i64, start: bool) -> VlcTick {
    let shifted = ogg_shift_packet_sample(stream, sample, start);
    if shifted < 0 {
        return VLC_TICK_INVALID;
    }
    let mut d = stream.dts;
    if d.divider_num == 0 {
        return VLC_TICK_INVALID;
    }
    d.set(VLC_TICK_0);
    d.increment(shifted.min(u32::MAX as i64) as u32)
}

/// Validates whether a granule position represents a media sample/frame (`Ogg_GranuleIsValid`).
#[inline]
pub fn ogg_granule_is_valid(stream: &LogicalStream, granule: i64) -> bool {
    let min_valid = (stream.first_frame_index as i64) - if stream.oggds { 1 } else { 0 };
    granule >= min_valid
}

/// Converts a codec granulepos to a VLC tick timestamp (`Ogg_GranuleToTime`).
pub fn ogg_granule_to_time(
    stream: &LogicalStream,
    granule: i64,
    packet_start: bool,
    pts: bool,
) -> VlcTick {
    if !ogg_granule_is_valid(stream, granule) {
        return VLC_TICK_INVALID;
    }
    let mut sample = ogg_granule_to_sample(stream, granule);
    if pts {
        let delta = ogg_granule_to_sample_delta(stream, granule);
        if delta != -1 {
            sample += delta;
        }
    }
    ogg_sample_to_time(stream, sample, packet_start)
}

/// Skeleton header version (`skeleton` struct inside `demux_sys_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SkeletonVersion {
    pub major: u16,
    pub minor: u16,
}

/// Elementary stream policy matching `ES_OUT_ES_POLICY_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EsPolicy {
    Auto,
    Exclusive,
}

/// Demux control queries matching `DEMUX_*` cases in `Control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetMeta,
    HasUnsupportedMeta,
    SetNextDemuxTime(VlcTick),
    GetTime,
    SetTime { time: VlcTick, accurate: bool },
    GetAttachments,
    GetPosition,
    SetPosition { position: f64, accurate: bool },
    GetLength,
    GetTitleInfo,
    SetTitle(usize),
    SetSeekpoint(usize),
    TestAndClearFlags(u32),
    GetTitle,
    GetSeekpoint,
}

/// Demux control query results.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxResponse {
    Ack,
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Meta(VlcMeta),
    Attachments(Vec<InputAttachment>),
    Titles(Vec<InputTitle>),
    Index(usize),
    Flags(u32),
}

/// Output sink receiving elementary stream lifecycle and frame events (`es_out_*`).
pub trait OggDemuxSink {
    fn set_es_cat_policy(&mut self, cat: EsCategory, policy: EsPolicy);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn add_es(&mut self, fmt: &EsFormat) -> usize;
    fn del_es(&mut self, es_id: usize);
    fn set_es_fmt(&mut self, es_id: usize, fmt: &EsFormat);
    fn get_es_state(&self, es_id: usize) -> bool;
    fn send_frame(&mut self, es_id: usize, frame: VlcFrame);
    fn set_next_display_time(&mut self, time: VlcTick);
}

/// Default in-memory sink useful for tests and standalone demuxing.
#[derive(Debug, Default)]
pub struct CollectingOggSink {
    pub policies: HashMap<EsCategory, EsPolicy>,
    pub pcrs: Vec<VlcTick>,
    pub streams: Vec<(EsFormat, bool)>,
    pub packets: Vec<(usize, VlcFrame)>,
    pub next_display_time: Option<VlcTick>,
}

impl OggDemuxSink for CollectingOggSink {
    fn set_es_cat_policy(&mut self, cat: EsCategory, policy: EsPolicy) {
        self.policies.insert(cat, policy);
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn add_es(&mut self, fmt: &EsFormat) -> usize {
        let id = self.streams.len();
        self.streams.push((fmt.clone(), true));
        id
    }

    fn del_es(&mut self, es_id: usize) {
        if let Some((_, active)) = self.streams.get_mut(es_id) {
            *active = false;
        }
    }

    fn set_es_fmt(&mut self, es_id: usize, fmt: &EsFormat) {
        if let Some((slot, _)) = self.streams.get_mut(es_id) {
            *slot = fmt.clone();
        }
    }

    fn get_es_state(&self, es_id: usize) -> bool {
        self.streams.get(es_id).map(|(_, selected)| *selected).unwrap_or(false)
    }

    fn send_frame(&mut self, es_id: usize, frame: VlcFrame) {
        self.packets.push((es_id, frame));
    }

    fn set_next_display_time(&mut self, time: VlcTick) {
        self.next_display_time = Some(time);
    }
}

/// Abstract input stream interface mirroring VLC `stream_t`.
pub trait OggStreamInput {
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn tell(&mut self) -> u64;
    fn size(&mut self) -> Option<u64>;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn can_seek(&self) -> bool;
    fn can_fastseek(&self) -> bool;
    fn content_type(&self) -> Option<&str>;
}

/// `Read + Seek` wrapper implementing `OggStreamInput`.
pub struct ReadSeekInput<R: Read + Seek> {
    inner: R,
    seekable: bool,
    fastseek: bool,
    mime: Option<String>,
    total_size: Option<u64>,
}

impl<R: Read + Seek> ReadSeekInput<R> {
    pub fn new(mut inner: R, seekable: bool, fastseek: bool, mime: Option<String>) -> Self {
        let total_size = if seekable {
            let cur = inner.stream_position().ok();
            let end = inner.seek(SeekFrom::End(0)).ok();
            if let Some(pos) = cur {
                let _ = inner.seek(SeekFrom::Start(pos));
            }
            end
        } else {
            None
        };
        Self {
            inner,
            seekable,
            fastseek,
            mime,
            total_size,
        }
    }
}

impl<R: Read + Seek> OggStreamInput for ReadSeekInput<R> {
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let pos = self.inner.stream_position().map_err(|e| VlcError::Io(e.to_string()))?;
        let mut buf = vec![0u8; len];
        let mut filled = 0usize;
        while filled < len {
            let n = self
                .inner
                .read(&mut buf[filled..])
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        buf.truncate(filled);
        self.inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(buf)
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.inner.read(buf).map_err(|e| VlcError::Io(e.to_string()))
    }

    fn tell(&mut self) -> u64 {
        self.inner.stream_position().unwrap_or(0)
    }

    fn size(&mut self) -> Option<u64> {
        self.total_size
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        self.inner
            .seek(SeekFrom::Start(pos))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fastseek(&self) -> bool {
        self.fastseek
    }

    fn content_type(&self) -> Option<&str> {
        self.mime.as_deref()
    }
}

/// Demuxer state (`demux_sys_t` in `modules/demux/ogg.h`).
#[derive(Debug, Default)]
pub struct OggDemuxSys {
    pub oy: OggSyncState,
    pub declared_streams: usize,
    pub streams: Vec<LogicalStream>,
    pub skel_stream_idx: Option<usize>,
    pub old_stream: Option<LogicalStream>,

    pub pcr: VlcTick,
    pub nzpcr_offset: VlcTick,
    pub chained_boundary: bool,

    pub bitrate: i32,
    pub partial_bitrate: bool,
    pub page_waiting: bool,

    pub total_frames: i64,
    pub total_bytes: u64,
    pub input_position: u64,
    pub current_page: OggPage,

    pub meta: Option<VlcMeta>,
    pub cur_seekpoint: usize,
    pub seekpoints: Vec<Seekpoint>,
    pub updates: u32,
    pub skeleton: SkeletonVersion,
    pub attachments: Vec<InputAttachment>,

    pub preparsing_done: bool,
    pub es_created: bool,
    pub length: VlcTick,
    pub slave: bool,
    pub b_preparsing: bool,
}

impl OggDemuxSys {
    pub fn new() -> Self {
        Self {
            pcr: VLC_TICK_INVALID,
            length: 0,
            ..Self::default()
        }
    }
}

/// Top-level Ogg demuxer driver (`demux_t` + `demux_sys_t`).
pub struct OggDemux<I: OggStreamInput, S: OggDemuxSink> {
    pub input: I,
    pub sink: S,
    pub sys: OggDemuxSys,
}

impl<I: OggStreamInput, S: OggDemuxSink> OggDemux<I, S> {
    /// Opens and validates an Ogg stream (`Open()` in `modules/demux/ogg.c`).
    pub fn open(mut input: I, mut sink: S, force: bool, preparsing: bool) -> VlcResult<Self> {
        let peek = input.peek(4)?;
        if peek.len() < 4 {
            return Err(VlcError::Generic("stream too short for Ogg".into()));
        }
        if !force && &peek[..4] != b"OggS" {
            let mime = input
                .content_type()
                .ok_or_else(|| VlcError::Generic("not an Ogg stream".into()))?;
            if !OGG_MIME_TYPES.contains(&mime) {
                return Err(VlcError::Unsupported(format!("unsupported mime: {mime}")));
            }
        }

        let mut sys = OggDemuxSys::new();
        sys.b_preparsing = preparsing;
        sink.set_es_cat_policy(EsCategory::Audio, EsPolicy::Exclusive);

        let mut demux = Self { input, sink, sys };
        while !demux.sys.preparsing_done {
            match demux.demux() {
                Ok(DemuxStatus::Success) => {}
                Ok(DemuxStatus::Eof) => break,
                Ok(DemuxStatus::Error) | Err(_) => break,
            }
        }
        if demux.sys.preparsing_done && demux.sys.b_preparsing {
            demux.create_es(true);
        }
        Ok(demux)
    }

    /// Closes the demuxer and releases all logical streams (`Close()`).
    pub fn close(mut self) {
        self.sys.oy.clear();
        self.end_of_stream();
        if let Some(mut old) = self.sys.old_stream.take() {
            Self::logical_stream_delete(&mut self.sink, &mut self.sys.skel_stream_idx, None, &mut old);
        }
    }

    #[inline]
    pub fn get_decoder_preroll(stream: &LogicalStream) -> VlcTick {
        if stream.fmt.codec == VLC_CODEC_OPUS {
            return vlc_tick_from_samples(80 * 48, 48000);
        }
        0
    }

    fn get_last_dts(&self) -> VlcTick {
        let mut dts = VLC_TICK_INVALID;
        for stream in &self.sys.streams {
            if stream.initializing {
                continue;
            }
            if stream.pcr > dts {
                dts = stream.pcr;
            }
        }
        dts
    }

    fn generate_pcr(&self, drain: bool) -> VlcTick {
        let mut pcr_candidate = VLC_TICK_INVALID;
        for stream in &self.sys.streams {
            if stream.fmt.cat == EsCategory::Spu || stream.fmt.codec == VLC_CODEC_OGGSPOTS {
                continue;
            }
            if stream.pcr == VLC_TICK_INVALID {
                continue;
            }
            if (!drain && stream.finished) || stream.initializing {
                continue;
            }
            if pcr_candidate == VLC_TICK_INVALID || stream.pcr < pcr_candidate {
                pcr_candidate = stream.pcr;
            }
        }
        pcr_candidate
    }

    fn output_queues(&mut self, drain: bool) {
        if self.sys.pcr == VLC_TICK_INVALID {
            let pcr = self.generate_pcr(drain);
            if pcr != VLC_TICK_INVALID && pcr != self.sys.pcr {
                self.sys.pcr = pcr;
                if !self.sys.slave {
                    self.sink.set_pcr(self.sys.pcr);
                }
            }
        }

        if self.sys.pcr != VLC_TICK_INVALID {
            loop {
                let mut any_remaining = false;
                for idx in 0..self.sys.streams.len() {
                    if self.sys.streams[idx].has_queued_blocks() {
                        Self::send_queued_block(&mut self.sink, &mut self.sys.streams[idx], self.sys.nzpcr_offset);
                    }
                    any_remaining |= self.sys.streams[idx].has_queued_blocks();
                }

                let pcr = self.generate_pcr(drain);
                if pcr != VLC_TICK_INVALID && pcr != self.sys.pcr {
                    self.sys.pcr = pcr;
                    if !self.sys.slave {
                        self.sink.set_pcr(self.sys.pcr);
                    }
                }

                if !any_remaining {
                    break;
                }
            }
        }
    }

    /// Reads and demuxes the next Ogg page (`Demux()` in `modules/demux/ogg.c`).
    pub fn demux(&mut self) -> VlcResult<DemuxStatus> {
        let active_streams = self.sys.streams.iter().filter(|s| !s.finished).count();

        if active_streams == 0 {
            if !self.sys.streams.is_empty() {
                self.output_queues(true);
                let last_dts = self.get_last_dts();

                if self.sys.streams.len() == 1
                    && self.sys.declared_streams == 1
                    && self.sys.streams[0].es_id.is_some()
                {
                    if let Some(mut old) = self.sys.old_stream.take() {
                        Self::logical_stream_delete(&mut self.sink, &mut self.sys.skel_stream_idx, None, &mut old);
                    }
                    self.sys.old_stream = Some(self.sys.streams.remove(0));
                }

                self.end_of_stream();
                self.sys.chained_boundary = true;

                if last_dts != VLC_TICK_INVALID {
                    self.sys.nzpcr_offset = last_dts - VLC_TICK_0;
                    if !self.sys.slave {
                        self.sink.set_pcr(last_dts);
                    }
                }
                self.sys.pcr = VLC_TICK_INVALID;
            }

            if self.beginning_of_stream().is_err() {
                return Ok(DemuxStatus::Eof);
            }

            if !self.sys.chained_boundary {
                if self.input.can_seek() {
                    self.probe_end();
                }
            } else {
                self.sys.chained_boundary = false;
            }
        }

        if self.sys.preparsing_done && !self.sys.es_created {
            self.create_es(false);
        }

        if !self.sys.page_waiting {
            let page = match Self::read_page(&mut self.input, &mut self.sys.oy) {
                Ok(p) => p,
                Err(_) => return Ok(DemuxStatus::Eof),
            };
            self.sys.current_page = page;

            if self.sys.current_page.eos() {
                let page_serial = self.sys.current_page.serialno();
                if let Some(skel_idx) = self.sys.skel_stream_idx {
                    if self.sys.streams.get(skel_idx).is_some_and(|s| s.serial_no == page_serial) {
                        self.sys.preparsing_done = true;
                        for stream in &mut self.sys.streams {
                            Self::apply_skeleton(stream);
                        }
                    }
                }

                for stream in &mut self.sys.streams {
                    if stream.serial_no == page_serial {
                        stream.finished = true;
                        break;
                    }
                }
            }
        }

        let stream_count = self.sys.streams.len();
        for i_stream in 0..stream_count {
            if !self.sys.page_waiting {
                if self.sys.streams.len() == 1
                    && self.sys.declared_streams == 1
                    && self.sys.current_page.serialno() != self.sys.streams[i_stream].os.serialno
                {
                    Self::reset_stream(&mut self.sys.streams[i_stream]);
                    if self.sys.streams[i_stream].pcr != VLC_TICK_INVALID {
                        self.sys.nzpcr_offset = self.sys.streams[i_stream].pcr - VLC_TICK_0;
                    }
                    let new_serial = self.sys.current_page.serialno();
                    self.sys.streams[i_stream].os.reset_serialno(new_serial);
                }

                if self.sys.streams[i_stream]
                    .os
                    .pagein(&self.sys.current_page)
                    .is_err()
                {
                    continue;
                }
            }

            if self.sys.current_page.granulepos() == 0 && !self.sys.streams[i_stream].oggds {
                self.sys.streams[i_stream].page_type = OggPageType::Header;
            } else if self.sys.streams[i_stream].page_type == OggPageType::Header {
                self.sys.streams[i_stream].page_type = OggPageType::First;
            } else {
                self.sys.streams[i_stream].page_type = OggPageType::Other;
            }

            if self.sys.streams[i_stream].page_type == OggPageType::First
                && self.sys.streams[i_stream].fmt.codec == VLC_CODEC_OPUS
            {
                self.sys.streams[i_stream].skip_frames = self.sys.streams[i_stream].pre_skip as u32;
            }

            if !self.sys.current_page.eos() && self.sys.skel_stream_idx != Some(i_stream) {
                self.sys.streams[i_stream].finished = false;
            }

            let page_eos = self.sys.current_page.eos();
            while let Some(mut oggpacket) = self.sys.streams[i_stream].os.packetout() {
                if self.sys.streams[i_stream].secondary_header_packets > 0 {
                    let codec = self.sys.streams[i_stream].fmt.codec;
                    if codec == VLC_CODEC_THEORA && oggpacket.packet.starts_with(b"\x80theora") {
                        Self::read_theora_header(&mut self.sys.streams[i_stream], &oggpacket);
                        self.sys.streams[i_stream].secondary_header_packets = 0;
                    } else if codec == VLC_CODEC_DAALA && oggpacket.packet.starts_with(b"\x80daala") {
                        Self::read_daala_header(&mut self.sys.streams[i_stream], &oggpacket);
                        self.sys.streams[i_stream].secondary_header_packets = 0;
                    } else if codec == VLC_CODEC_VORBIS && oggpacket.packet.starts_with(b"\x01vorbis") {
                        self.sys.streams[i_stream].fmt.change(EsCategory::Audio, VLC_CODEC_VORBIS);
                        Self::read_vorbis_header(&mut self.sys.streams[i_stream], &oggpacket);
                        self.sys.streams[i_stream].secondary_header_packets = 0;
                    }
                    self.sys.streams[i_stream].data_start = self.input.tell();
                }

                self.decode_packet(i_stream, &mut oggpacket, page_eos);
            }

            if !self.sys.page_waiting {
                break;
            }
        }

        self.sys.page_waiting = false;

        if let Some(skel_idx) = self.sys.skel_stream_idx {
            self.sys.preparsing_done = self.sys.streams.get(skel_idx).is_some_and(|s| s.finished);
        } else {
            self.sys.preparsing_done = true;
        }

        if self.sys.preparsing_done {
            for stream in &self.sys.streams {
                if stream.initializing {
                    self.sys.preparsing_done = false;
                    break;
                }
            }
        }

        if self.sys.preparsing_done && self.sys.es_created {
            self.output_queues(false);
        }

        Ok(DemuxStatus::Success)
    }

    /// Handles demux control queries (`Control()` in `modules/demux/ogg.c`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxResponse> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxResponse::Bool(self.input.can_seek())),
            DemuxQuery::GetMeta => Ok(DemuxResponse::Meta(self.sys.meta.clone().unwrap_or_default())),
            DemuxQuery::HasUnsupportedMeta => Ok(DemuxResponse::Bool(true)),
            DemuxQuery::SetNextDemuxTime(_) => {
                self.sys.slave = true;
                Err(VlcError::Generic("slave mode enabled".into()))
            }
            DemuxQuery::GetTime => {
                if self.sys.pcr != VLC_TICK_INVALID || self.sys.slave {
                    Ok(DemuxResponse::Tick(self.sys.pcr))
                } else {
                    Err(VlcError::Generic("PCR not yet available".into()))
                }
            }
            DemuxQuery::SetTime { time, accurate } => {
                let stream_idx = self
                    .get_selected_stream()
                    .ok_or_else(|| VlcError::Generic("No selected seekable stream found".into()))?;
                let fastseek = self.input.can_fastseek();
                let mut preroll = Self::get_decoder_preroll(&self.sys.streams[stream_idx]);
                if preroll > time {
                    preroll = time;
                }
                let target = VLC_TICK_0 + time - preroll;
                if self.blind_seek_to_absolute_time(stream_idx, target, fastseek).is_ok() {
                    Self::prepare_post_seek(&mut self.sys);
                    if accurate {
                        self.sink.set_next_display_time(VLC_TICK_0 + time);
                    }
                    Ok(DemuxResponse::Ack)
                } else {
                    Err(VlcError::Generic("seek failed".into()))
                }
            }
            DemuxQuery::GetAttachments => {
                if self.sys.attachments.is_empty() {
                    return Err(VlcError::Generic("no attachments".into()));
                }
                Ok(DemuxResponse::Attachments(self.sys.attachments.clone()))
            }
            DemuxQuery::GetPosition => {
                let pos = if self.sys.length > 0 && self.sys.pcr != VLC_TICK_INVALID {
                    self.sys.pcr as f64 / self.sys.length as f64
                } else if let Some(size) = self.input.size() {
                    if size > 0 {
                        self.input.tell() as f64 / size as f64
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                Ok(DemuxResponse::Position(pos))
            }
            DemuxQuery::SetPosition { position, accurate } => {
                for stream in &self.sys.streams {
                    if stream.initializing {
                        return Err(VlcError::Generic("streams still initializing".into()));
                    }
                }
                let stream_idx = self
                    .get_selected_stream()
                    .ok_or_else(|| VlcError::Generic("No selected seekable stream found".into()))?;
                let fastseek = self.input.can_fastseek();
                if self.sys.length <= 0 || !fastseek {
                    self.blind_seek_to_position(stream_idx, position, fastseek)?;
                    Self::prepare_post_seek(&mut self.sys);
                    return Ok(DemuxResponse::Ack);
                }

                let target_rel = (position * (self.sys.length as f64)) as VlcTick;
                let mut preroll = Self::get_decoder_preroll(&self.sys.streams[stream_idx]);
                if preroll > target_rel {
                    preroll = target_rel;
                }
                let target = VLC_TICK_0 + target_rel - preroll;
                if self.seek_to_absolute_time(stream_idx, target).is_ok() {
                    Self::prepare_post_seek(&mut self.sys);
                    if accurate {
                        self.sink.set_next_display_time(VLC_TICK_0 + target_rel);
                    }
                    Ok(DemuxResponse::Ack)
                } else {
                    Err(VlcError::Generic("seek failed".into()))
                }
            }
            DemuxQuery::GetLength => {
                if self.sys.length < 0 {
                    if let (Some(sz), true) = (self.input.size(), self.sys.bitrate > 0) {
                        let est = ((sz as i128 * 8 * CLOCK_FREQ as i128) / self.sys.bitrate as i128) as VlcTick;
                        return Ok(DemuxResponse::Tick(est));
                    }
                    return Ok(DemuxResponse::Tick(0));
                }
                Ok(DemuxResponse::Tick(self.sys.length))
            }
            DemuxQuery::GetTitleInfo => {
                if self.sys.seekpoints.is_empty() {
                    return Err(VlcError::Generic("no seekpoints".into()));
                }
                Ok(DemuxResponse::Titles(vec![InputTitle {
                    seekpoints: self.sys.seekpoints.clone(),
                }]))
            }
            DemuxQuery::SetTitle(title_idx) => {
                if title_idx > 1 {
                    Err(VlcError::Generic("invalid title index".into()))
                } else {
                    Ok(DemuxResponse::Ack)
                }
            }
            DemuxQuery::SetSeekpoint(seekpoint_idx) => {
                if seekpoint_idx >= self.sys.seekpoints.len() {
                    return Err(VlcError::Generic("invalid seekpoint".into()));
                }
                for stream in &self.sys.streams {
                    if stream.initializing {
                        return Err(VlcError::Generic("streams still initializing".into()));
                    }
                }
                let offset = self.sys.seekpoints[seekpoint_idx].time_offset;
                let stream_idx = self
                    .get_selected_stream()
                    .ok_or_else(|| VlcError::Generic("No selected seekable stream found".into()))?;
                let fastseek = self.input.can_fastseek();
                if self.blind_seek_to_absolute_time(stream_idx, VLC_TICK_0 + offset, fastseek).is_ok() {
                    Self::prepare_post_seek(&mut self.sys);
                    self.sink.set_next_display_time(VLC_TICK_0 + offset);
                    self.sys.updates |= INPUT_UPDATE_SEEKPOINT;
                    self.sys.cur_seekpoint = seekpoint_idx;
                    Ok(DemuxResponse::Ack)
                } else {
                    Err(VlcError::Generic("seekpoint seek failed".into()))
                }
            }
            DemuxQuery::TestAndClearFlags(mask) => {
                let result = self.sys.updates & mask;
                self.sys.updates &= !mask;
                Ok(DemuxResponse::Flags(result))
            }
            DemuxQuery::GetTitle => Ok(DemuxResponse::Index(0)),
            DemuxQuery::GetSeekpoint => Ok(DemuxResponse::Index(self.sys.cur_seekpoint)),
        }
    }

    fn get_selected_stream(&self) -> Option<usize> {
        let mut audio_candidate = None;
        for (i, candidate) in self.sys.streams.iter().enumerate() {
            let Some(es_id) = candidate.es_id else {
                continue;
            };
            if !self.sink.get_es_state(es_id) {
                continue;
            }
            if audio_candidate.is_none() && candidate.fmt.cat == EsCategory::Audio {
                audio_candidate = Some(i);
                continue;
            }
            if candidate.fmt.cat == EsCategory::Video {
                return Some(i);
            }
        }
        audio_candidate
    }

    fn reset_stream(stream: &mut LogicalStream) {
        if let CodecSpecial::Vorbis { ref mut prev_blocksize, .. } = stream.special {
            *prev_blocksize = 0;
        }
        if stream.fmt.codec == VLC_CODEC_OPUS && (stream.skip_frames as usize) < stream.pre_skip {
            stream.skip_frames = (80 * 48).max(stream.pre_skip as u32);
        }
        stream.pcr = VLC_TICK_INVALID;
        stream.next_block_flags = 0;
        stream.interpolation_failed = false;
        stream.dts.set(VLC_TICK_INVALID);
        stream.os.reset();
        stream.queue.clear();
    }

    fn prepare_post_seek(sys: &mut OggDemuxSys) {
        for stream in &mut sys.streams {
            Self::reset_stream(stream);
            stream.next_block_flags = BLOCK_FLAG_DISCONTINUITY;
        }
        sys.oy.reset();
        sys.pcr = VLC_TICK_INVALID;
    }

    fn read_page(input: &mut I, oy: &mut OggSyncState) -> VlcResult<OggPage> {
        let mut buf = vec![0u8; OGGSEEK_BYTES_TO_READ];
        loop {
            if let Some(page) = oy.pageout() {
                return Ok(page);
            }
            let n = input.read(&mut buf)?;
            if n == 0 {
                return Err(VlcError::Eof);
            }
            oy.wrote(&buf[..n]);
        }
    }

    fn set_next_frame(stream: &mut LogicalStream, packet: &OggPacket) {
        let granule = packet.granulepos;
        if ogg_granule_is_valid(stream, granule) {
            let endtime = ogg_granule_to_time(stream, granule, false, false);
            if endtime != VLC_TICK_INVALID {
                stream.dts.set(endtime);
                return;
            }
        }

        if stream.dts.get() != VLC_TICK_INVALID {
            if stream.fmt.cat == EsCategory::Video {
                stream.dts.increment(1);
            } else if stream.fmt.cat == EsCategory::Audio {
                let mut samples: i64 = 0;
                match stream.fmt.codec {
                    c if c == VLC_CODEC_OPUS => {
                        samples = opus_frame_duration(&packet.packet) as i64;
                    }
                    c if c == VLC_CODEC_SPEEX => {
                        if let CodecSpecial::Speex {
                            framesize,
                            framesperpacket,
                        } = stream.special
                        {
                            samples = (framesize as i64) * (framesperpacket as i64);
                        }
                    }
                    _ => {
                        if stream.fmt.bitrate > 0 && stream.dts.divider_den > 0 {
                            let denom = stream.fmt.bitrate as i64 / stream.dts.divider_den as i64;
                            if denom > 0 {
                                samples = (8 * packet.bytes() as i64 * stream.dts.divider_num as i64) / denom;
                            }
                        }
                    }
                }
                if samples <= 0 {
                    stream.interpolation_failed = true;
                } else {
                    stream.dts.increment(samples.min(u32::MAX as i64) as u32);
                }
            }
        }
    }

    fn fixup_output_queue(
        stream: &mut LogicalStream,
        nzpcr_offset: VlcTick,
        mut end_dts: VlcTick,
        eos: bool,
    ) -> VlcTick {
        // PASS 1: set number of samples on queued frames.
        let mut total_samples: u32 = 0;
        for frame in &mut stream.queue {
            if (frame.flags & BLOCK_FLAG_HEADER) != 0 {
                continue;
            }
            match stream.fmt.codec {
                c if c == VLC_CODEC_SPEEX => {
                    if let CodecSpecial::Speex {
                        framesize,
                        framesperpacket,
                    } = stream.special
                    {
                        frame.nb_samples = (framesize.max(0) as u32).saturating_mul(framesperpacket.max(0) as u32);
                    }
                }
                c if c == VLC_CODEC_OPUS => {
                    frame.nb_samples = opus_frame_duration(&frame.data);
                }
                _ => {
                    if stream.fmt.cat == EsCategory::Video {
                        frame.nb_samples = 1;
                    }
                }
            }
            total_samples = total_samples.saturating_add(frame.nb_samples);
        }

        // PASS 2: back-propagate timestamps from end_dts.
        if end_dts != VLC_TICK_INVALID {
            let mut d = stream.dts;
            d.set(end_dts);
            end_dts = d.decrement(total_samples);
            if end_dts < VLC_TICK_0 {
                end_dts = VLC_TICK_0;
            }
            let difftopos = if d.get() < VLC_TICK_0 {
                VLC_TICK_0 - d.get()
            } else {
                0
            };
            d.set(d.get() + difftopos);

            if eos && d.get() < VLC_TICK_0 {
                d.set(VLC_TICK_0);
            }

            let len = stream.queue.len();
            for (idx, frame) in stream.queue.iter_mut().enumerate() {
                if (frame.flags & BLOCK_FLAG_HEADER) != 0 {
                    continue;
                }
                frame.dts = d.get() - difftopos;
                if !eos && frame.dts < VLC_TICK_0 {
                    frame.dts = VLC_TICK_0;
                }
                if eos && idx + 1 == len {
                    frame.dts = frame.dts.min(end_dts);
                }
                if nzpcr_offset != 0 {
                    frame.dts += nzpcr_offset;
                }
                if stream.fmt.cat == EsCategory::Audio {
                    frame.pts = frame.dts;
                }
                d.increment(frame.nb_samples);
            }
        }

        if end_dts != VLC_TICK_INVALID {
            nzpcr_offset + end_dts
        } else {
            end_dts
        }
    }

    fn queue_blocks(
        stream: &mut LogicalStream,
        nzpcr_offset: VlcTick,
        frame: VlcFrame,
        end_dts: VlcTick,
        eos: bool,
    ) {
        let block_dts = frame.dts;
        stream.queue.push_back(frame);
        if stream.pcr == VLC_TICK_INVALID {
            if end_dts != VLC_TICK_INVALID {
                stream.pcr = Self::fixup_output_queue(stream, nzpcr_offset, end_dts, eos);
            } else if block_dts != VLC_TICK_INVALID {
                stream.pcr = block_dts;
            }
        }
    }

    fn send_queued_block(sink: &mut S, stream: &mut LogicalStream, nzpcr_offset: VlcTick) {
        let Some(mut queued) = stream.queue.pop_front() else {
            return;
        };

        if queued.dts == VLC_TICK_INVALID {
            queued.dts = queued.pts;
        }

        if (queued.flags & BLOCK_FLAG_HEADER) != 0 {
            if nzpcr_offset > 0 || !stream.fmt.extra.is_empty() {
                return;
            }
            queued.flags &= !BLOCK_FLAG_HEADER;
        }

        if stream.skip_frames > 0 {
            if nzpcr_offset > 0 {
                stream.skip_frames = 0;
            } else {
                let to_skip = stream.skip_frames.min(queued.nb_samples);
                stream.skip_frames -= to_skip;
                queued.nb_samples -= to_skip;
                if queued.nb_samples == 0 {
                    queued.flags |= BLOCK_FLAG_PREROLL;
                }
            }
        }

        queued.flags |= stream.next_block_flags;
        stream.next_block_flags = 0;
        stream.pcr = queued.dts;

        if let Some(es_id) = stream.es_id {
            sink.send_frame(es_id, queued);
        }
    }

    fn is_header_packet(stream: &LogicalStream, packet: &OggPacket) -> bool {
        if stream.oggds {
            !packet.packet.is_empty() && (packet.packet[0] & PACKET_TYPE_HEADER) != 0
        } else {
            packet.granulepos == 0 && stream.first_frame_index > 0
        }
    }

    fn decode_packet(&mut self, stream_idx: usize, packet: &mut OggPacket, eos: bool) {
        if packet.packet.starts_with(b"Annodex") || packet.packet.starts_with(b"AnxData") {
            return;
        }
        if packet.packet.starts_with(b"fisbone\0") {
            Self::read_skeleton_bones(&mut self.sys, packet);
            return;
        }
        if packet.packet.starts_with(b"index\0") {
            Self::read_skeleton_index(&mut self.sys, packet);
            return;
        }
        if self.sys.skel_stream_idx == Some(stream_idx) {
            return;
        }
        if self.sys.streams[stream_idx].fmt.codec == VLC_CODEC_VP8
            && packet.packet.starts_with(b"OVP80\x02\x20")
        {
            let mut tmp_fmt = self.sys.streams[stream_idx].fmt.clone();
            Self::extract_meta(&mut self.sys, &mut tmp_fmt, &packet.packet[7..]);
            self.sys.streams[stream_idx].fmt = tmp_fmt;
            return;
        }

        {
            let stream = &self.sys.streams[stream_idx];
            if stream.fmt.codec == VLC_CODEC_SUBT
                && !packet.packet.is_empty()
                && (packet.packet[0] & PACKET_TYPE_BITS) != 0
            {
                return;
            }
        }

        let mut selected = match self.sys.streams[stream_idx].es_id {
            None => true,
            Some(es_id) => self.sink.get_es_state(es_id),
        };

        if self.sys.streams[stream_idx].force_backup {
            let b_xiph;
            {
                let stream = &mut self.sys.streams[stream_idx];
                stream.packets_backup += 1;
                match stream.fmt.codec {
                    c if c == VLC_CODEC_VORBIS || c == VLC_CODEC_THEORA || c == VLC_CODEC_DAALA => {
                        if stream.packets_backup == 3 {
                            stream.force_backup = false;
                        }
                        b_xiph = true;
                    }
                    c if c == VLC_CODEC_SPEEX => {
                        if stream.packets_backup == 2 + stream.extra_headers_packets {
                            stream.force_backup = false;
                        }
                        b_xiph = true;
                    }
                    c if c == VLC_CODEC_OPUS => {
                        if stream.packets_backup == 2 {
                            stream.force_backup = false;
                        }
                        b_xiph = true;
                    }
                    c if c == VLC_CODEC_FLAC => {
                        if stream.packets_backup == 1 + stream.extra_headers_packets {
                            stream.force_backup = false;
                        }
                        if matches!(stream.special, CodecSpecial::Flac { old: true }) {
                            Self::read_flac_stream_info(stream, packet);
                        } else if stream.packets_backup == 1 && packet.packet.len() >= 9 {
                            packet.packet.drain(..9);
                        }
                        b_xiph = false;
                    }
                    c if c == VLC_CODEC_KATE => {
                        let num_headers = match stream.special {
                            CodecSpecial::Kate { num_headers } => num_headers,
                            _ => 0,
                        };
                        if stream.packets_backup == num_headers {
                            stream.force_backup = false;
                        }
                        b_xiph = true;
                    }
                    _ => {
                        stream.force_backup = false;
                        b_xiph = false;
                    }
                }

                if !b_xiph && !packet.packet.is_empty() {
                    stream.headers.extend_from_slice(&packet.packet);
                } else if b_xiph {
                    if xiph_append_headers(&mut stream.headers, &packet.packet).is_err() {
                        stream.headers.clear();
                    }
                }

                if !stream.headers.is_empty() && !stream.force_backup {
                    stream.fmt.extra = stream.headers.clone();
                    stream.initializing = false;
                }
            }

            if !self.sys.streams[stream_idx].headers.is_empty()
                && !self.sys.streams[stream_idx].force_backup
            {
                let headers = self.sys.streams[stream_idx].headers.clone();
                let mut fmt = self.sys.streams[stream_idx].fmt.clone();
                Self::extract_meta(&mut self.sys, &mut fmt, &headers);
                self.sys.streams[stream_idx].fmt = fmt;
            }

            selected = false;
        } else {
            self.sys.streams[stream_idx].initializing = false;
        }

        let stream = &mut self.sys.streams[stream_idx];
        let mut dts = ogg_granule_to_time(stream, packet.granulepos, true, false);
        let end_dts = ogg_granule_to_time(stream, packet.granulepos, false, false);
        let expected_dts = if stream.interpolation_failed {
            VLC_TICK_INVALID
        } else {
            stream.dts.get()
        };

        if dts == VLC_TICK_INVALID {
            dts = expected_dts;
        } else {
            stream.dts.set(dts);
        }

        let is_header = Self::is_header_packet(stream, packet);
        if !is_header {
            Self::set_next_frame(stream, packet);
        }

        if !selected {
            if !is_header && !stream.initializing {
                let pcr = stream.dts.get();
                if pcr != VLC_TICK_INVALID {
                    stream.pcr = self.sys.nzpcr_offset + pcr;
                }
            }
            return;
        }

        let mut header_len: usize = 0;
        let mut frame = VlcFrame::new(Vec::new());

        if dts != VLC_TICK_INVALID {
            frame.dts = self.sys.nzpcr_offset + dts;
        }

        if packet.e_o_s {
            let endtime = ogg_granule_to_time(stream, packet.granulepos, false, false);
            if endtime != VLC_TICK_INVALID && expected_dts != VLC_TICK_INVALID {
                frame.length = endtime - expected_dts;
                frame.flags |= BLOCK_FLAG_END_OF_SEQUENCE;
            }
        }

        if stream.fmt.codec == VLC_CODEC_OPUS {
            frame.nb_samples = opus_frame_duration(&packet.packet);
        }

        if stream.fmt.cat == EsCategory::Video {
            if ogg_is_keyframe(stream, packet) {
                frame.flags |= BLOCK_FLAG_TYPE_I;
            }
            if stream.fmt.codec == VLC_CODEC_DIRAC {
                if packet.granulepos > 0 {
                    frame.pts = ogg_granule_to_time(stream, packet.granulepos, true, true);
                }
            } else if stream.fmt.codec == VLC_CODEC_THEORA {
                frame.pts = frame.dts;
            }
        } else if stream.fmt.cat == EsCategory::Audio {
            if stream.interpolation_failed && packet.granulepos < 0 {
                frame.pts = VLC_TICK_INVALID;
            } else {
                frame.pts = frame.dts;
            }
        } else if stream.fmt.cat == EsCategory::Spu {
            frame.length = 0;
            frame.pts = frame.dts;
        }

        stream.interpolation_failed = false;

        if stream.oggds {
            if packet.packet.is_empty() {
                return;
            }
            header_len = ((packet.packet[0] & PACKET_LEN_BITS01) >> 6) as usize;
            header_len |= ((packet.packet[0] & PACKET_LEN_BITS2) << 1) as usize;

            if header_len >= packet.packet.len() {
                return;
            }

            if stream.fmt.codec == VLC_CODEC_SUBT {
                let mut lenbytes: i64 = 0;
                if header_len > 0 && packet.packet.len() > header_len {
                    for i in 0..header_len {
                        lenbytes = (lenbytes << 8) + (packet.packet[header_len - i] as i64);
                    }
                }
                let next_byte = packet.packet.get(header_len + 1).copied().unwrap_or(0);
                if packet.packet.len().saturating_sub(1 + header_len) > 2
                    || (next_byte != b' ' && next_byte != 0 && next_byte != b'\n' && next_byte != b'\r')
                {
                    frame.length = lenbytes * 1000;
                }
            }

            header_len += 1;
        }

        if is_header {
            frame.flags |= BLOCK_FLAG_HEADER;
        }

        if header_len <= packet.packet.len() {
            frame.data = packet.packet[header_len..].to_vec();
        }

        Self::queue_blocks(stream, self.sys.nzpcr_offset, frame, end_dts, eos);
    }

    fn find_logical_stream(&mut self, current_page: &OggPage) -> Option<LogicalStream> {
        let mut stream = LogicalStream::new();
        stream.serial_no = current_page.serialno();
        stream.os = OggStreamState::init(stream.serial_no);

        if current_page.granulepos() == 0 && !stream.oggds {
            stream.page_type = OggPageType::Header;
        } else {
            stream.page_type = OggPageType::Other;
        }

        if stream.os.pagein(current_page).is_err() {
            return None;
        }

        let pkt = stream.os.packetpeek()?.clone();
        if Self::configure_stream(&mut self.sys, pkt, &mut stream).is_err() {
            return None;
        }

        stream.initializing &= stream.force_backup;
        Some(stream)
    }

    fn find_logical_streams(&mut self) -> VlcResult<()> {
        self.sys.total_bytes = self.input.size().unwrap_or(0);

        while let Ok(page) = Self::read_page(&mut self.input, &mut self.sys.oy) {
            self.sys.current_page = page;
            if !self.sys.current_page.bos() {
                for stream in &mut self.sys.streams {
                    if stream.os.pagein(&self.sys.current_page).is_ok() {
                        self.sys.page_waiting = true;
                        break;
                    }
                }
                return if self.sys.streams.is_empty() {
                    Err(VlcError::Generic("no logical streams found".into()))
                } else {
                    Ok(())
                };
            }

            if self.sys.declared_streams == i32::MAX as usize {
                return Err(VlcError::Generic("too many declared streams".into()));
            }
            self.sys.declared_streams += 1;

            let page_clone = self.sys.current_page.clone();
            if let Some(mut stream) = self.find_logical_stream(&page_clone) {
                stream.initializing &= stream.force_backup;
                let is_skel = stream.fmt.description.as_deref().is_some_and(|d| d.starts_with("OGG Skeleton"));
                self.sys.streams.push(stream);
                if is_skel {
                    self.sys.skel_stream_idx = Some(self.sys.streams.len() - 1);
                }
            }
        }

        Err(VlcError::Eof)
    }

    fn configure_stream(
        sys: &mut OggDemuxSys,
        mut packet: OggPacket,
        stream: &mut LogicalStream,
    ) -> VlcResult<()> {
        let p = &packet.packet;
        if p.starts_with(b"\x01vorbis") {
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_VORBIS);
            if !Self::read_vorbis_header(stream, &packet) {
                return Err(VlcError::Generic("invalid vorbis header".into()));
            }
        } else if p.starts_with(b"Speex") {
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_SPEEX);
            if !Self::read_speex_header(stream, &packet) {
                return Err(VlcError::Generic("invalid speex header".into()));
            }
        } else if p.starts_with(b"OpusHead") {
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_OPUS);
            Self::read_opus_header(stream, &packet);
            stream.skip_frames = stream.pre_skip as u32;
        } else if p.starts_with(b"fLaC") {
            stream.force_backup = true;
            stream.extra_headers_packets = 1;
            stream.special = CodecSpecial::Flac { old: true };
            stream.dts.init(48000, 1);
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_FLAC);
        } else if p.len() >= 13 && p[0] == 0x7F && &p[1..5] == b"FLAC" && &p[9..13] == b"fLaC" {
            let i_packets = (((p[7] as i32) << 8) | (p[8] as i32)).max(0);
            stream.force_backup = true;
            stream.extra_headers_packets = i_packets;
            stream.special = CodecSpecial::Flac { old: false };
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_FLAC);
            packet.packet.drain(..13);
            stream.fmt.packetized = false;
            if !Self::read_flac_stream_info(stream, &mut packet) {
                return Err(VlcError::Generic("invalid flac header".into()));
            }
        } else if p.starts_with(b"\x80theora") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_THEORA);
            if !Self::read_theora_header(stream, &packet) {
                return Err(VlcError::Generic("invalid theora header".into()));
            }
        } else if p.starts_with(b"\x80daala") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_DAALA);
            if !Self::read_daala_header(stream, &packet) {
                return Err(VlcError::Generic("invalid daala header".into()));
            }
        } else if p.starts_with(b"BBCD\x00") || p.starts_with(b"KW-DIRAC\x00") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_DIRAC);
            if !Self::read_dirac_header(stream, &packet) {
                return Err(VlcError::Generic("invalid dirac header".into()));
            }
        } else if p.len() >= 26 && p.starts_with(b"OVP80") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_VP8);
            if !Self::read_vp8_header(sys, stream, &packet) {
                return Err(VlcError::Generic("invalid VP8 header".into()));
            }
        } else if p.starts_with(b"Annodex") {
            Self::read_annodex_header(stream, &packet);
            return Err(VlcError::Generic("kill annodex track".into()));
        } else if p.starts_with(b"AnxData") {
            Self::read_annodex_header(stream, &packet);
        } else if p.len() >= 8 && &p[1..8] == b"kate\0\0\0" {
            stream.fmt.change(EsCategory::Spu, VLC_CODEC_KATE);
            if !Self::read_kate_header(stream, &packet) {
                return Err(VlcError::Generic("invalid kate header".into()));
            }
        } else if p.len() >= 142 && &p[1..36] == b"Direct Show Samples embedded in Ogg" {
            stream.oggds = true;
            stream.contiguous = false;
            if get_dwle(&p[96..100]) == 0x0558_9f80 && p.len() >= 184 {
                stream.fmt.change(
                    EsCategory::Video,
                    VlcFourcc::from_bytes([p[68], p[69], p[70], p[71]]),
                );
                let raw_den = get_qwle(&p[164..172]).max(1);
                let (num, den) = vlc_ureduce(OGGDS_RESOLUTION, raw_den, OGGDS_RESOLUTION);
                stream.fmt.video.frame_rate = num;
                stream.fmt.video.frame_rate_base = den;
                stream.dts.init(num, den);
                let bpp = get_wle(&p[182..184]) as i32;
                if stream.fmt.profile == -1 && stream.fmt.level == -1 {
                    stream.fmt.level = bpp;
                }
                stream.fmt.video.width = get_dwle(&p[176..180]);
                stream.fmt.video.height = get_dwle(&p[180..184]);
                stream.fmt.video.visible_width = stream.fmt.video.width;
                stream.fmt.video.visible_height = stream.fmt.video.height;
                if num == 0 || den == 0 {
                    return Err(VlcError::Generic("invalid oggds video rate".into()));
                }
            } else if get_dwle(&p[96..100]) == 0x0558_9F81 {
                stream.fmt.change(EsCategory::Audio, VLC_CODEC_UNKNOWN);
                let extra_size = get_wle(&p[140..142]) as usize;
                if extra_size > 0 && extra_size < p.len() - 142 {
                    stream.fmt.extra = p[142..142 + extra_size].to_vec();
                }
                let format_tag = get_wle(&p[124..126]);
                stream.fmt.audio.channels = get_wle(&p[126..128]).min(u8::MAX as u16) as u8;
                fill_channels_info(&mut stream.fmt.audio);
                stream.fmt.audio.rate = get_dwle(&p[128..132]);
                stream.fmt.bitrate = get_dwle(&p[132..136]).saturating_mul(8) as i32;
                stream.fmt.audio.blockalign = get_wle(&p[136..138]) as u32;
                stream.fmt.audio.bitspersample = get_wle(&p[138..140]) as u32;
                stream.dts.init(stream.fmt.audio.rate, 1);

                let mut codec = wf_tag_to_fourcc(format_tag);
                if codec == VLC_CODEC_UNKNOWN {
                    codec = VlcFourcc::from_bytes([
                        b'm',
                        b's',
                        ((format_tag >> 8) & 0xff) as u8,
                        (format_tag & 0xff) as u8,
                    ]);
                }
                stream.fmt.codec = codec;
                if stream.fmt.audio.rate == 0 {
                    return Err(VlcError::Generic("invalid oggds audio header".into()));
                }
            } else {
                return Err(VlcError::Generic("unknown old OggDS header".into()));
            }
        } else if p.len() >= 45 && (p[0] & PACKET_TYPE_BITS) == PACKET_TYPE_HEADER {
            stream.oggds = true;
            stream.contiguous = false;

            let mut st = StreamHeader::default();
            st.streamtype.copy_from_slice(&p[1..9]);
            st.subtype.copy_from_slice(&p[9..13]);
            st.size = get_dwle(&p[13..17]) as i32;
            st.time_unit = get_qwle(&p[17..25]) as i64;
            st.samples_per_unit = get_qwle(&p[25..33]) as i64;
            st.default_len = get_dwle(&p[33..37]) as i32;
            st.buffersize = get_dwle(&p[37..41]) as i32;
            st.bits_per_sample = get_wle(&p[41..43]) as i16;

            if st.streamtype.starts_with(b"video") && p.len() >= 53 {
                let width = get_dwle(&p[45..49]) as i32;
                let height = get_dwle(&p[49..53]) as i32;
                st.sh = StreamHeaderSpecific::Video(StreamHeaderVideo { width, height });

                stream.fmt.change(
                    EsCategory::Video,
                    VlcFourcc::from_bytes(st.subtype),
                );
                let _ = stream.os.packetout();

                if st.time_unit <= 0 {
                    st.time_unit = 400_000;
                }
                let (num, den) = vlc_ureduce(
                    (st.samples_per_unit.max(0) as u64).saturating_mul(OGGDS_RESOLUTION),
                    st.time_unit as u64,
                    OGGDS_RESOLUTION,
                );
                stream.dts.init(num, den);
                stream.fmt.video.frame_rate = num;
                stream.fmt.video.frame_rate_base = den;
                stream.fmt.video.width = width.max(0) as u32;
                stream.fmt.video.height = height.max(0) as u32;
                stream.fmt.video.visible_width = stream.fmt.video.width;
                stream.fmt.video.visible_height = stream.fmt.video.height;
            } else if st.streamtype.starts_with(b"audio") && p.len() >= 57 {
                let channels = get_wle(&p[45..47]) as i16;
                let blockalign = get_wle(&p[49..51]) as i16;
                let avgbytespersec = get_dwle(&p[53..57]) as i32;
                st.sh = StreamHeaderSpecific::Audio(StreamHeaderAudio {
                    channels,
                    padding: 0,
                    blockalign,
                    avgbytespersec,
                });

                stream.fmt.change(EsCategory::Audio, VLC_CODEC_UNKNOWN);
                let _ = stream.os.packetout();

                let extra_size = st.size - 56;
                if extra_size > 0 && (extra_size as usize) < p.len() - 57 {
                    stream.fmt.extra = p[57..57 + extra_size as usize].to_vec();
                }

                let subtype_str = std::str::from_utf8(&st.subtype).unwrap_or("0");
                let format_tag = u16::from_str_radix(subtype_str.trim_end_matches('\0'), 16).unwrap_or(0);
                stream.fmt.audio.channels = channels.max(0).min(u8::MAX as i16) as u8;
                fill_channels_info(&mut stream.fmt.audio);

                let den_in = if st.time_unit > 0 {
                    st.time_unit as u64
                } else {
                    OGGDS_RESOLUTION
                };
                let (num, den) = vlc_ureduce(
                    (st.samples_per_unit.max(0) as u64).saturating_mul(OGGDS_RESOLUTION),
                    den_in,
                    OGGDS_RESOLUTION,
                );
                stream.dts.init(num, den);
                stream.fmt.audio.rate = if den > 0 { num / den } else { 0 };
                stream.fmt.bitrate = avgbytespersec.saturating_mul(8);
                stream.fmt.audio.blockalign = blockalign.max(0) as u32;
                stream.fmt.audio.bitspersample = st.bits_per_sample.max(0) as u32;

                let mut codec = wf_tag_to_fourcc(format_tag);
                if codec == VLC_CODEC_UNKNOWN {
                    codec = VlcFourcc::from_bytes([
                        b'm',
                        b's',
                        ((format_tag >> 8) & 0xff) as u8,
                        (format_tag & 0xff) as u8,
                    ]);
                }
                stream.fmt.codec = codec;
                if stream.fmt.audio.rate == 0 {
                    return Err(VlcError::Generic("invalid oggds audio header".into()));
                }
            } else if st.streamtype.starts_with(b"text") {
                let _ = stream.os.packetout();
                stream.fmt.change(EsCategory::Spu, VLC_CODEC_SUBT);
                stream.dts.init(1000, 1);
            } else {
                return Err(VlcError::Generic("unknown OggDS stream header".into()));
            }
        } else if p.starts_with(b"fishead\0") {
            Self::read_skeleton_header(sys, stream, &packet);
        } else if p.starts_with(b"SPOTS\0\0\0") {
            if !Self::read_oggspots_header(stream, &packet) {
                return Err(VlcError::Generic("invalid OggSpots header".into()));
            }
        } else {
            return Err(VlcError::Generic("unknown Ogg stream type".into()));
        }

        Ok(())
    }

    fn create_es(&mut self, stable_id: bool) {
        let mut old_stream = self.sys.old_stream.take();

        for (i_stream, stream) in self.sys.streams.iter_mut().enumerate() {
            if stream.es_id.is_none() && !stream.finished {
                if stream.fmt.codec == VLC_CODEC_MPGA || stream.fmt.codec == VLC_CODEC_A52 {
                    stream.fmt.packetized = false;
                }

                if let Some(ref mut old) = old_stream {
                    if old.fmt.cat == stream.fmt.cat
                        && old.fmt.codec == stream.fmt.codec
                        && old.es_id.is_some()
                    {
                        stream.es_id = old.es_id.take();
                        stream.finished = false;
                        stream.initializing = false;
                        stream.pre_skip = 0;
                        stream.fmt_old = old.fmt.clone();
                        let reset_decoder = Self::logical_stream_reset_es_format(stream);
                        if reset_decoder {
                            if let Some(es_id) = stream.es_id {
                                self.sink.set_es_fmt(es_id, &stream.fmt);
                            }
                        }
                        continue;
                    }
                }

                if stable_id {
                    stream.fmt.id = i_stream as i32;
                }
                stream.es_id = Some(self.sink.add_es(&stream.fmt));
            }
        }

        if let Some(mut old) = old_stream {
            Self::logical_stream_delete(&mut self.sink, &mut self.sys.skel_stream_idx, None, &mut old);
        }
        self.sys.es_created = true;
    }

    fn beginning_of_stream(&mut self) -> VlcResult<()> {
        self.find_logical_streams()?;
        self.sys.bitrate = 0;

        for stream in &mut self.sys.streams {
            stream.es_id = None;
            stream.idx.clear();
            if stream.fmt.bitrate == 0
                && (stream.fmt.cat == EsCategory::Video || stream.fmt.cat == EsCategory::Audio)
            {
                self.sys.partial_bitrate = true;
            } else {
                self.sys.bitrate += stream.fmt.bitrate;
            }
            stream.pcr = VLC_TICK_INVALID;
        }

        self.sys.total_frames = 0;
        Ok(())
    }

    fn end_of_stream(&mut self) {
        let mut streams = std::mem::take(&mut self.sys.streams);
        for (idx, stream) in streams.iter_mut().enumerate() {
            Self::logical_stream_delete(&mut self.sink, &mut self.sys.skel_stream_idx, Some(idx), stream);
        }
        self.sys.bitrate = 0;
        self.sys.declared_streams = 0;
        self.sys.skeleton = SkeletonVersion::default();
        self.sys.preparsing_done = false;
        self.sys.es_created = false;
        self.sys.meta = None;
        self.sys.attachments.clear();
        self.sys.seekpoints.clear();
    }

    fn logical_stream_delete(
        sink: &mut S,
        skel_stream_idx: &mut Option<usize>,
        idx: Option<usize>,
        stream: &mut LogicalStream,
    ) {
        if let Some(es_id) = stream.es_id.take() {
            sink.del_es(es_id);
        }
        stream.os.clear();
        stream.headers.clear();
        stream.special = CodecSpecial::None;
        stream.idx.clear();
        stream.skel = None;
        if idx.is_some() && *skel_stream_idx == idx {
            *skel_stream_idx = None;
        }
        stream.queue.clear();
    }

    /// Checks whether a new Vorbis `EsFormat` is decoder-compatible with the previous one (`Ogg_IsVorbisFormatCompatible`).
    pub fn is_vorbis_format_compatible(new_fmt: &EsFormat, old_fmt: &EsFormat) -> bool {
        let new_headers = xiph_split_headers(&new_fmt.extra).unwrap_or_default();
        let old_headers = xiph_split_headers(&old_fmt.extra).unwrap_or_default();
        if new_headers.len() != old_headers.len() {
            return false;
        }
        for (i, (nh, oh)) in new_headers.iter().zip(old_headers.iter()).enumerate() {
            if i == 1 {
                continue; // Ignore Vorbis comments
            }
            if nh != oh {
                return false;
            }
        }
        true
    }

    /// Checks whether a new Opus `EsFormat` is decoder-compatible with the previous one (`Ogg_IsOpusFormatCompatible`).
    pub fn is_opus_format_compatible(new_fmt: &EsFormat, old_fmt: &EsFormat) -> bool {
        const DEFAULT_MAP: [u8; 2] = [0, 1];
        let new_headers = xiph_split_headers(&new_fmt.extra).unwrap_or_default();
        let old_headers = xiph_split_headers(&old_fmt.extra).unwrap_or_default();
        if new_headers.len() != old_headers.len() || new_headers.is_empty() {
            return false;
        }

        fn parse_opus_map(head: &[u8]) -> (u8, u8, i16, &[u8]) {
            let mut ch = 0u8;
            let mut streams = 0u8;
            let mut coupled = 0i16;
            let mut map: &[u8] = &DEFAULT_MAP;
            if head.len() >= 19 && head[8] <= 15 {
                ch = head[9];
                match head[18] {
                    0 => {
                        streams = 1;
                        coupled = (ch as i16) - 1;
                    }
                    1 => {
                        if head.len() >= 21 + (ch as usize) {
                            streams = head[19];
                            coupled = head[20] as i16;
                            map = &head[21..21 + (ch as usize)];
                        }
                    }
                    _ => {}
                }
            }
            (ch, streams, coupled, map)
        }

        let old_parsed = parse_opus_map(old_headers[0]);
        let new_parsed = parse_opus_map(new_headers[0]);
        old_parsed == new_parsed
    }

    fn logical_stream_reset_es_format(stream: &LogicalStream) -> bool {
        if stream.fmt_old.cat == EsCategory::Unknown || stream.fmt_old.codec == VLC_CODEC_UNKNOWN {
            return true;
        }
        let compatible = if stream.fmt.codec == VLC_CODEC_VORBIS {
            Self::is_vorbis_format_compatible(&stream.fmt, &stream.fmt_old)
        } else if stream.fmt.codec == VLC_CODEC_OPUS {
            Self::is_opus_format_compatible(&stream.fmt, &stream.fmt_old)
        } else if stream.fmt.codec == VLC_CODEC_FLAC {
            !stream.fmt.packetized
        } else {
            false
        };
        !compatible
    }

    /// Parses Vorbis Comment block into metadata, ReplayGain, and chapter seekpoints (`Ogg_ExtractComments`).
    pub fn extract_comments(sys: &mut OggDemuxSys, fmt: &mut EsFormat, data: &[u8]) {
        if data.len() < 8 {
            return;
        }
        let mut pos = 0usize;
        let vendor_len = get_dwle(&data[pos..pos + 4]) as usize;
        pos += 4;
        if pos.saturating_add(vendor_len) + 4 > data.len() {
            return;
        }
        pos += vendor_len;
        let count = get_dwle(&data[pos..pos + 4]) as usize;
        pos += 4;

        let meta = sys.meta.get_or_insert_with(VlcMeta::new);
        let mut chapters: HashMap<u32, (Option<VlcTick>, Option<String>)> = HashMap::new();

        for _ in 0..count {
            if pos + 4 > data.len() {
                break;
            }
            let len = get_dwle(&data[pos..pos + 4]) as usize;
            pos += 4;
            if pos.saturating_add(len) > data.len() {
                break;
            }
            let entry = &data[pos..pos + len];
            pos += len;

            let Ok(text) = std::str::from_utf8(entry) else {
                continue;
            };
            let Some((raw_key, val)) = text.split_once('=') else {
                continue;
            };
            let key_upper = raw_key.to_ascii_uppercase();
            match key_upper.as_str() {
                "TITLE" => meta.set(VLC_META_TITLE, val),
                "ARTIST" => meta.set(VLC_META_ARTIST, val),
                "ALBUM" => meta.set(VLC_META_ALBUM, val),
                "GENRE" => meta.set(VLC_META_GENRE, val),
                "COPYRIGHT" => meta.set(VLC_META_COPYRIGHT, val),
                "TRACKNUMBER" => meta.set(VLC_META_TRACK_NUMBER, val),
                "TRACKTOTAL" | "TOTALTRACKS" => meta.set(VLC_META_TRACK_TOTAL, val),
                "DISCNUMBER" => meta.set(VLC_META_DISC_NUMBER, val),
                "DISCTOTAL" | "TOTALDISCS" => meta.set(VLC_META_DISC_TOTAL, val),
                "DATE" => meta.set(VLC_META_DATE, val),
                "DESCRIPTION" => meta.set(VLC_META_DESCRIPTION, val),
                "PUBLISHER" => meta.set(VLC_META_PUBLISHER, val),
                "ENCODER" => meta.set(VLC_META_ENCODED_BY, val),
                "ALBUMARTIST" | "ALBUM ARTIST" => meta.set(VLC_META_ALBUM_ARTIST, val),
                "REPLAYGAIN_TRACK_GAIN" => {
                    if let Ok(db) = val.trim_end_matches(" dB").trim().parse::<f32>() {
                        fmt.audio_replay_gain.has_track_gain = true;
                        fmt.audio_replay_gain.track_gain = db;
                    }
                }
                "REPLAYGAIN_ALBUM_GAIN" => {
                    if let Ok(db) = val.trim_end_matches(" dB").trim().parse::<f32>() {
                        fmt.audio_replay_gain.has_album_gain = true;
                        fmt.audio_replay_gain.album_gain = db;
                    }
                }
                "REPLAYGAIN_TRACK_PEAK" => {
                    if let Ok(pk) = val.trim().parse::<f32>() {
                        fmt.audio_replay_gain.has_track_peak = true;
                        fmt.audio_replay_gain.track_peak = pk;
                    }
                }
                "REPLAYGAIN_ALBUM_PEAK" => {
                    if let Ok(pk) = val.trim().parse::<f32>() {
                        fmt.audio_replay_gain.has_album_peak = true;
                        fmt.audio_replay_gain.album_peak = pk;
                    }
                }
                "R128_TRACK_GAIN" | "R128_ALBUM_GAIN" => {
                    meta.set(key_upper.clone(), val);
                }
                _ => {
                    if let Some(rest) = key_upper.strip_prefix("CHAPTER") {
                        if let Some(idx_str) = rest.strip_suffix("NAME") {
                            if let Ok(idx) = idx_str.parse::<u32>() {
                                chapters.entry(idx).or_default().1 = Some(val.to_string());
                            }
                        } else if let Ok(idx) = rest.parse::<u32>() {
                            if let Some(t) = parse_chapter_timestamp(val) {
                                chapters.entry(idx).or_default().0 = Some(t);
                            }
                        }
                    } else {
                        meta.set(key_upper, val);
                    }
                }
            }
        }

        // RFC 7845 section 5.2.1 fallback for Opus R128 gains.
        if !fmt.audio_replay_gain.has_track_gain && !fmt.audio_replay_gain.has_album_gain {
            if let Some(meta_ref) = sys.meta.as_ref() {
                let track = meta_ref.get("R128_TRACK_GAIN").and_then(|s| s.trim().parse::<f32>().ok());
                let album = meta_ref.get("R128_ALBUM_GAIN").and_then(|s| s.trim().parse::<f32>().ok());
                if track.is_some() || album.is_some() {
                    fmt.audio_replay_gain.reset();
                    if let Some(t) = track {
                        fmt.audio_replay_gain.has_track_gain = true;
                        fmt.audio_replay_gain.track_gain = t / 256.0;
                    }
                    if let Some(a) = album {
                        fmt.audio_replay_gain.has_album_gain = true;
                        fmt.audio_replay_gain.album_gain = a / 256.0;
                    }
                    fmt.audio_replay_gain.has_reference_loudness = true;
                    fmt.audio_replay_gain.reference_loudness = -23.0;
                }
            }
        }

        if !chapters.is_empty() {
            let mut keys: Vec<u32> = chapters.keys().copied().collect();
            keys.sort_unstable();
            for k in keys {
                if let Some((Some(time_offset), name_opt)) = chapters.remove(&k) {
                    sys.seekpoints.push(Seekpoint {
                        time_offset,
                        name: name_opt.unwrap_or_default(),
                    });
                }
            }
            if sys.seekpoints.len() > 1 {
                sys.updates |= INPUT_UPDATE_TITLE_LIST;
            }
        }
    }

    fn extract_flac_comments(sys: &mut OggDemuxSys, fmt: &mut EsFormat, headers: &[u8]) {
        if headers.len() <= 46 {
            return;
        }
        let rest = &headers[42..];
        let blocksize = get_dw24be(&rest[1..4]) as usize;
        if rest[0] == 0x84 && blocksize <= rest.len() - 4 {
            Self::extract_comments(sys, fmt, &rest[4..]);
        }
    }

    fn extract_xiph_meta(sys: &mut OggDemuxSys, fmt: &mut EsFormat, headers: &[u8], skip: usize) {
        let Ok(parts) = xiph_split_headers(headers) else {
            return;
        };
        if parts.len() >= 2 && parts[1].len() > skip {
            Self::extract_comments(sys, fmt, &parts[1][skip..]);
        }
    }

    fn extract_meta(sys: &mut OggDemuxSys, fmt: &mut EsFormat, headers: &[u8]) {
        match fmt.codec {
            c if c == VLC_CODEC_VORBIS || c == VLC_CODEC_THEORA || c == VLC_CODEC_DAALA => {
                Self::extract_xiph_meta(sys, fmt, headers, 1 + 6);
            }
            c if c == VLC_CODEC_OPUS => {
                Self::extract_xiph_meta(sys, fmt, headers, 8);
            }
            c if c == VLC_CODEC_SPEEX => {
                Self::extract_xiph_meta(sys, fmt, headers, 0);
            }
            c if c == VLC_CODEC_VP8 => {
                Self::extract_comments(sys, fmt, headers);
            }
            c if c == VLC_CODEC_KATE => {
                Self::extract_xiph_meta(sys, fmt, headers, 1 + 7 + 1);
            }
            c if c == VLC_CODEC_FLAC => {
                Self::extract_flac_comments(sys, fmt, headers);
            }
            _ => {}
        }
        if sys.meta.is_some() {
            sys.updates |= INPUT_UPDATE_META;
        }
    }

    /// Parses Theora identification header (`Ogg_ReadTheoraHeader`).
    pub fn read_theora_header(stream: &mut LogicalStream, packet: &OggPacket) -> bool {
        if packet.packet.len() < 42 {
            return false;
        }
        stream.force_backup = true;
        let mut bs = BsReader::new(&packet.packet);
        bs.skip(56);

        let major = bs.read(8) as i32;
        let minor = bs.read(8) as i32;
        let subminor = bs.read(8) as i32;

        bs.skip(16);
        bs.skip(16);
        bs.skip(24);
        bs.skip(24);
        bs.skip(8);
        bs.skip(8);

        let fps_num = bs.read(32);
        let fps_den = bs.read(32).max(1);
        bs.skip(24);
        bs.skip(24);

        stream.fmt.video.frame_rate = fps_num;
        stream.fmt.video.frame_rate_base = fps_den;

        bs.skip(8);
        stream.fmt.bitrate = bs.read(24) as i32;
        bs.skip(6);
        stream.granule_shift = bs.read(5) as i32;

        let version = major * 1_000_000 + minor * 1_000 + subminor;
        stream.first_frame_index = if version >= 3_002_001 { 1 } else { 0 };
        if fps_den == 0 || fps_num == 0 {
            return false;
        }
        stream.dts.init(fps_num, fps_den);
        true
    }

    /// Parses Daala identification header (`Ogg_ReadDaalaHeader`).
    pub fn read_daala_header(stream: &mut LogicalStream, packet: &OggPacket) -> bool {
        if packet.packet.len() < 46 {
            return false;
        }
        stream.force_backup = true;
        let mut opb = OggPackBuffer::new(&packet.packet);
        opb.adv(48);

        let _major = opb.read(8);
        let _minor = opb.read(8);
        let _subminor = opb.read(8);

        opb.adv(32);
        opb.adv(32);
        opb.adv(32);
        opb.adv(32);

        let timebase_num = opb.read(32).max(0) as u32;
        let timebase_den = (opb.read(32).max(0) as u32).max(1);
        stream.fmt.video.frame_rate = timebase_num;
        stream.fmt.video.frame_rate_base = timebase_den;

        opb.adv(32);
        let keyframe_granule_shift = opb.read(8);
        if !(0..=31).contains(&keyframe_granule_shift) {
            return false;
        }

        stream.granule_shift = keyframe_granule_shift as i32;
        stream.first_frame_index = 0;
        if timebase_num == 0 || timebase_den == 0 {
            return false;
        }
        stream.dts.init(timebase_num, timebase_den);
        true
    }

    /// Parses Vorbis identification header (`Ogg_ReadVorbisHeader`).
    pub fn read_vorbis_header(stream: &mut LogicalStream, packet: &OggPacket) -> bool {
        if packet.packet.len() < 28 {
            return false;
        }
        stream.force_backup = true;
        let mut opb = OggPackBuffer::new(&packet.packet);
        opb.adv(88);
        let channels = opb.read(8);
        if channels < 0 {
            return false;
        }
        stream.fmt.audio.channels = channels as u8;
        fill_channels_info(&mut stream.fmt.audio);
        let rate = opb.read(32);
        if rate <= 0 {
            return false;
        }
        stream.fmt.audio.rate = rate as u32;
        stream.dts.init(stream.fmt.audio.rate, 1);

        opb.adv(32);
        let bitrate = opb.read(32);
        stream.fmt.bitrate = if bitrate < 0 || bitrate > i32::MAX as i64 {
            0
        } else {
            bitrate as i32
        };
        true
    }

    /// Parses Speex identification header (`Ogg_ReadSpeexHeader`).
    pub fn read_speex_header(stream: &mut LogicalStream, packet: &OggPacket) -> bool {
        if packet.packet.len() < 76 {
            return false;
        }
        stream.force_backup = true;
        let mut opb = OggPackBuffer::new(&packet.packet);
        opb.adv(224);
        opb.adv(32);
        opb.adv(32);
        let rate = opb.read(32);
        if rate <= 0 {
            return false;
        }
        stream.fmt.audio.rate = rate as u32;
        stream.dts.init(stream.fmt.audio.rate, 1);
        opb.adv(32);
        opb.adv(32);
        let channels = opb.read(32);
        if channels < 0 || channels > u8::MAX as i64 {
            return false;
        }
        stream.fmt.audio.channels = channels as u8;
        fill_channels_info(&mut stream.fmt.audio);
        stream.fmt.bitrate = opb.read(32).max(0) as i32;
        let framesize = opb.read(32) as i32;
        opb.adv(32);
        let framesperpacket = opb.read(32) as i32;
        stream.extra_headers_packets = opb.read(32) as i32;
        stream.special = CodecSpecial::Speex {
            framesize,
            framesperpacket,
        };
        true
    }

    /// Parses OpusHead identification header (`Ogg_ReadOpusHeader`).
    pub fn read_opus_header(stream: &mut LogicalStream, packet: &OggPacket) {
        stream.force_backup = true;
        stream.dts.init(48000, 1);
        stream.fmt.bitrate = 0;
        stream.fmt.audio.rate = 48000;
        let mut opb = OggPackBuffer::new(&packet.packet);
        opb.adv(64);
        let version = opb.read(8);
        if (0..=1).contains(&version) {
            let channels = opb.read(8);
            let pre_skip = opb.read(16);
            if channels >= 0 {
                stream.fmt.audio.channels = channels as u8;
            }
            if pre_skip >= 0 {
                stream.pre_skip = pre_skip as usize;
            }
            opb.adv(32 + 16);
            match opb.read(8) {
                0 => {
                    if stream.fmt.audio.channels <= 2 {
                        fill_channels_info(&mut stream.fmt.audio);
                    }
                }
                1 => {
                    if stream.fmt.audio.channels <= 8 {
                        fill_channels_info(&mut stream.fmt.audio);
                    }
                }
                2 | 3 => {
                    stream.fmt.audio.channel_type = AudioChannelType::Ambisonics;
                }
                _ => {}
            }
        }
    }

    /// Parses FLAC STREAMINFO block inside OggFLAC (`Ogg_ReadFlacStreamInfo`).
    pub fn read_flac_stream_info(stream: &mut LogicalStream, packet: &mut OggPacket) -> bool {
        if packet.packet.is_empty() {
            return false;
        }
        let mut s = BsReader::new(&packet.packet);
        s.skip(1);
        if s.read(7) != 0 {
            return false;
        }
        if s.read(24) >= 34 && packet.packet.len() >= 18 {
            s.skip(80);
            stream.fmt.audio.rate = s.read(20);
            stream.fmt.audio.channels = (s.read(3) + 1) as u8;
            fill_channels_info(&mut stream.fmt.audio);
            if stream.fmt.audio.rate == 0 {
                return false;
            }
            stream.dts.init(stream.fmt.audio.rate, 1);
        }
        packet.packet[0] |= 0x80;
        true
    }

    /// Parses Kate identification header (`Ogg_ReadKateHeader`).
    pub fn read_kate_header(stream: &mut LogicalStream, packet: &OggPacket) -> bool {
        if packet.packet.len() < 64 {
            return false;
        }
        stream.force_backup = true;
        let mut opb = OggPackBuffer::new(&packet.packet);
        opb.adv(11 * 8);
        let num_headers = opb.read(8) as i32;
        stream.special = CodecSpecial::Kate { num_headers };
        opb.adv(3 * 8);
        stream.granule_shift = opb.read(8) as i32;
        opb.adv(8 * 8);

        let gnum = opb.read(32).max(0) as u32;
        let gden = (opb.read(32).max(0) as u32).max(1);
        if gnum == 0 || gden == 0 {
            return false;
        }
        stream.dts.init(gnum, gden);

        let mut lang = [0u8; 16];
        for slot in &mut lang {
            *slot = opb.read(8).max(0) as u8;
        }
        lang[15] = 0;
        let lang_len = lang.iter().position(|&b| b == 0).unwrap_or(15);
        stream.fmt.language = Some(String::from_utf8_lossy(&lang[..lang_len]).into_owned());

        let mut desc = [0u8; 16];
        for slot in &mut desc {
            *slot = opb.read(8).max(0) as u8;
        }
        desc[15] = 0;
        let desc_len = desc.iter().position(|&b| b == 0).unwrap_or(15);
        let raw_desc = String::from_utf8_lossy(&desc[..desc_len]).into_owned();
        stream.fmt.description = Some(find_kate_category_name(&raw_desc).to_string());
        true
    }

    fn read_vp8_header(
        sys: &mut OggDemuxSys,
        stream: &mut LogicalStream,
        packet: &OggPacket,
    ) -> bool {
        if packet.packet.len() < 7 {
            return false;
        }
        match packet.packet[5] {
            0x01 => {
                if packet.packet.len() < 26 || packet.packet[6] != 0x01 || packet.packet[7] != 0x00 {
                    return false;
                }
                stream.granule_shift = 32;
                stream.fmt.video.width = get_wbe(&packet.packet[8..10]) as u32;
                stream.fmt.video.height = get_wbe(&packet.packet[10..12]) as u32;
                stream.fmt.video.visible_width = stream.fmt.video.width;
                stream.fmt.video.visible_height = stream.fmt.video.height;
                stream.fmt.video.sar_num = get_dwbe(&packet.packet[11..15]) & 0x0FFF;
                stream.fmt.video.sar_den = get_dwbe(&packet.packet[14..18]) & 0x0FFF;
                stream.fmt.video.frame_rate = get_dwbe(&packet.packet[18..22]);
                stream.fmt.video.frame_rate_base = get_dwbe(&packet.packet[22..26]);
                if stream.fmt.video.frame_rate == 0 || stream.fmt.video.frame_rate_base == 0 {
                    return false;
                }
                stream
                    .dts
                    .init(stream.fmt.video.frame_rate, stream.fmt.video.frame_rate_base);
                true
            }
            0x02 => {
                Self::extract_meta(sys, &mut stream.fmt, &packet.packet[7..]);
                true
            }
            _ => false,
        }
    }

    /// Maps MIME content-types from Annodex/Skeleton to VLC codecs (`Ogg_ApplyContentType`).
    pub fn apply_content_type(stream: &mut LogicalStream, value: &[u8], force_backup: &mut bool) {
        if stream.fmt.cat != EsCategory::Unknown || value.is_empty() {
            return;
        }
        if value.starts_with(b"audio/x-wav") {
            stream.fmt.change(EsCategory::Unknown, VLC_CODEC_UNKNOWN);
            stream.fmt.description = Some("WAV Audio (Unsupported)".to_string());
        } else if value.starts_with(b"audio/x-vorbis") || value.starts_with(b"audio/vorbis") {
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_VORBIS);
            *force_backup = true;
        } else if value.starts_with(b"audio/x-speex") || value.starts_with(b"audio/speex") {
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_SPEEX);
            *force_backup = true;
        } else if value.starts_with(b"audio/flac") {
            stream.fmt.change(EsCategory::Audio, VLC_CODEC_FLAC);
            *force_backup = true;
        } else if value.starts_with(b"video/x-theora") || value.starts_with(b"video/theora") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_THEORA);
            *force_backup = true;
        } else if value.starts_with(b"video/x-daala") || value.starts_with(b"video/daala") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_DAALA);
            *force_backup = true;
        } else if value.starts_with(b"video/x-xvid") {
            stream.fmt.change(EsCategory::Video, VlcFourcc::from_bytes(*b"xvid"));
            *force_backup = true;
        } else if value.starts_with(b"video/mpeg") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_MPGV);
        } else if value.starts_with(b"application/kate") {
            stream.fmt.change(EsCategory::Unknown, VLC_CODEC_UNKNOWN);
            stream.fmt.description = Some("OGG Kate Overlay (Unsupported)".to_string());
        } else if value.starts_with(b"video/x-vp8") {
            stream.fmt.change(EsCategory::Video, VLC_CODEC_VP8);
        }
    }

    fn read_annodex_header(stream: &mut LogicalStream, packet: &OggPacket) {
        if packet.packet.len() >= 28 && packet.packet.starts_with(b"Annodex") {
            Self::read_theora_header(stream, packet);
        } else if packet.packet.len() >= 42 && packet.packet.starts_with(b"AnxData") {
            let granule_num = get_qwle(&packet.packet[8..16]);
            let granule_den = get_qwle(&packet.packet[16..24]);
            stream.secondary_header_packets = get_dwle(&packet.packet[24..28]) as i32;

            let mut value_slice: &[u8] = &[];
            if packet.packet[28..42].eq_ignore_ascii_case(b"Content-Type: ") {
                let tail = &packet.packet[42..];
                let end = tail.iter().position(|&b| b == b'\r').unwrap_or(tail.len());
                value_slice = &tail[..end];
            }

            if granule_num != 0 && granule_den != 0 && granule_num <= u32::MAX as u64 && granule_den <= u32::MAX as u64 {
                stream.dts.init(granule_num as u32, granule_den as u32);
            }

            let mut force_backup = stream.force_backup;
            Self::apply_content_type(stream, value_slice, &mut force_backup);
            stream.force_backup = force_backup;
        }
    }

    fn read_skeleton_header(sys: &mut OggDemuxSys, stream: &mut LogicalStream, packet: &OggPacket) {
        if packet.packet.len() < 28 {
            return;
        }
        sys.skeleton.major = get_wle(&packet.packet[8..10]);
        sys.skeleton.minor = get_wle(&packet.packet[10..12]);
        let mut p_num = get_qwle(&packet.packet[12..20]);
        let mut p_den = get_qwle(&packet.packet[20..28]);
        if p_num != 0 && p_den != 0 {
            let g = gcd_u64(p_num, p_den);
            if g > 1 {
                p_num /= g;
                p_den /= g;
            }
            if p_num <= u32::MAX as u64 && p_den <= u32::MAX as u64 {
                stream.dts.init(p_num as u32, p_den as u32);
            }
        }
        stream.fmt.description = Some(format!(
            "OGG Skeleton version {}.{}",
            sys.skeleton.major, sys.skeleton.minor
        ));
    }

    fn read_skeleton_bones(sys: &mut OggDemuxSys, packet: &OggPacket) {
        if sys.skeleton.major < 3 || packet.packet.len() < 52 {
            return;
        }
        let serialno = get_dwle(&packet.packet[12..16]) as i32;
        let Some(target) = sys.streams.iter_mut().find(|s| s.serial_no == serialno) else {
            return;
        };
        let skel = target.skel.get_or_insert_with(OggSkeleton::default);

        let msg_offset = 8usize.saturating_add(get_dwle(&packet.packet[8..12]) as usize);
        if msg_offset >= packet.packet.len() {
            return;
        }
        let msg_bytes = &packet.packet[msg_offset..];
        let mut start = 0usize;
        let mut idx = 0usize;
        while idx + 1 < msg_bytes.len() {
            if msg_bytes[idx] == 0x0D && msg_bytes[idx + 1] == 0x0A {
                if let Ok(line) = std::str::from_utf8(&msg_bytes[start..idx]) {
                    skel.messages.push(line.to_string());
                }
                start = idx + 2;
                idx += 2;
            } else {
                idx += 1;
            }
        }
    }

    /// Unpacks the 7-bit variable-length integer used in Skeleton index packets (`Read7BitsVariableLE`).
    pub fn read_7bits_variable_le(buf: &[u8]) -> (&[u8], u64) {
        let mut shift = 0u32;
        let mut value: u64 = 0;
        let mut consumed = 0usize;

        while consumed < buf.len() {
            let b = buf[consumed];
            consumed += 1;
            if shift < 64 {
                value |= ((b & 0x7F) as u64) << shift;
            }
            shift = shift.saturating_add(7);
            if (b & 0x80) == 0x80 {
                break;
            }
        }

        (&buf[consumed..], value)
    }

    fn read_skeleton_index(sys: &mut OggDemuxSys, packet: &OggPacket) {
        if sys.skeleton.major < 4 || packet.packet.len() < 44 {
            return;
        }
        let serialno = get_dwle(&packet.packet[6..10]) as i32;
        let Some(stream) = sys.streams.iter_mut().find(|s| s.serial_no == serialno) else {
            return;
        };
        let Some(skel) = stream.skel.as_mut() else {
            return;
        };

        let keypoints = get_qwle(&packet.packet[10..18]);
        if keypoints == 0 {
            return;
        }

        skel.index_stamp_den = get_qwle(&packet.packet[18..26]) as i64;
        skel.index_first_num = get_qwle(&packet.packet[24..32]) as i64;
        skel.index_last_num = get_qwle(&packet.packet[32..40]) as i64;

        let mut cursor = &packet.packet[42..];
        let mut found = 0u64;
        while !cursor.is_empty() && found < keypoints {
            let (next1, _) = Self::read_7bits_variable_le(cursor);
            let (next2, _) = Self::read_7bits_variable_le(next1);
            cursor = next2;
            found += 1;
        }

        if found != keypoints {
            return;
        }

        skel.index = packet.packet[42..].to_vec();
        skel.index_count = found;
    }

    fn apply_skeleton(stream: &mut LogicalStream) {
        let messages = match stream.skel.as_ref() {
            Some(s) => s.messages.clone(),
            None => return,
        };
        for msg in &messages {
            if let Some(name) = msg.strip_prefix("Name: ") {
                stream.fmt.description = Some(name.to_string());
            } else if let Some(ct) = msg.strip_prefix("Content-Type: ") {
                let mut foo = false;
                Self::apply_content_type(stream, ct.as_bytes(), &mut foo);
            }
        }
    }

    /// Queries byte bounds from a stream's Skeleton index (`Ogg_GetBoundsUsingSkeletonIndex`).
    /// Returns `Some((lower_pos, upper_pos, exact_match))` when in range.
    pub fn get_bounds_using_skeleton_index(
        stream: &LogicalStream,
        mut time: VlcTick,
    ) -> Option<(i64, i64, bool)> {
        let skel = stream.skel.as_ref()?;
        if skel.index.is_empty() || time == VLC_TICK_INVALID {
            return None;
        }
        time -= VLC_TICK_0;

        let min_t = skel.index_first_num.saturating_mul(skel.index_stamp_den);
        let max_t = skel.index_last_num.saturating_mul(skel.index_stamp_den);
        if time < min_t || time > max_t {
            return None;
        }

        let mut cursor = skel.index.as_slice();
        let mut cur_pos: i64 = 0;
        let mut cur_time: VlcTick = 0;
        let mut prev_pos: i64 = -1;
        let mut found: u64 = 0;

        while !cursor.is_empty() && found < skel.index_count {
            let (next1, delta_pos) = Self::read_7bits_variable_le(cursor);
            cur_pos = cur_pos.saturating_add(delta_pos as i64);
            let (next2, delta_time) = Self::read_7bits_variable_le(next1);
            cur_time = cur_time.saturating_add((delta_time as i64).saturating_mul(skel.index_stamp_den));
            cursor = next2;

            if cur_pos < 0 || cur_time < 0 {
                break;
            }
            found += 1;

            if time <= cur_time {
                return Some((prev_pos, cur_pos, time == cur_time));
            }
            prev_pos = cur_pos;
        }
        None
    }

    fn dirac_uint(bs: &mut BsReader<'_>) -> u32 {
        let mut count = 0u32;
        let mut value = 0u32;
        while !bs.eof() && bs.read(1) == 0 {
            count += 1;
            value = (value << 1) | bs.read(1);
            if count >= 31 {
                break;
            }
        }
        ((1u32 << count) - 1).wrapping_add(value)
    }

    #[inline]
    fn dirac_bool(bs: &mut BsReader<'_>) -> bool {
        bs.read(1) != 0
    }

    /// Parses Dirac/Schrodinger sequence header (`Ogg_ReadDiracHeader`).
    pub fn read_dirac_header(stream: &mut LogicalStream, packet: &OggPacket) -> bool {
        const DIRAC_FRATE_TBL: [(u32, u32); 11] = [
            (1, 1),
            (24000, 1001),
            (24, 1),
            (25, 1),
            (30000, 1001),
            (30, 1),
            (50, 1),
            (60000, 1001),
            (60, 1),
            (15000, 1001),
            (25, 2),
        ];
        const DIRAC_VIDFMT_FRATE: [usize; 21] = [
            1, 9, 10, 9, 10, 9, 10, 4, 3, 7, 6, 4, 3, 7, 6, 2, 2, 7, 6, 7, 6,
        ];

        if packet.packet.len() < 14 {
            return false;
        }
        let is_old = packet.packet[0] == b'K';
        stream.force_backup = false;

        let mut bs = BsReader::new(&packet.packet);
        bs.skip(13 * 8);
        let _major = Self::dirac_uint(&mut bs);
        let _minor = Self::dirac_uint(&mut bs);
        let _profile = Self::dirac_uint(&mut bs);
        let _level = Self::dirac_uint(&mut bs);

        let video_format = Self::dirac_uint(&mut bs) as usize;
        if video_format >= DIRAC_VIDFMT_FRATE.len() {
            return false;
        }

        if Self::dirac_bool(&mut bs) {
            let _w = Self::dirac_uint(&mut bs);
            let _h = Self::dirac_uint(&mut bs);
        }
        if Self::dirac_bool(&mut bs) {
            let _chroma = Self::dirac_uint(&mut bs);
        }
        let interlaced = if Self::dirac_bool(&mut bs) {
            Self::dirac_uint(&mut bs) != 0
        } else {
            false
        };
        stream.special = CodecSpecial::Dirac {
            interlaced,
            old: is_old,
        };

        let (mut u_n, mut u_d) = DIRAC_FRATE_TBL[DIRAC_VIDFMT_FRATE[video_format]];
        u_d = u_d.max(1);
        if Self::dirac_bool(&mut bs) {
            let idx = Self::dirac_uint(&mut bs) as usize;
            if idx >= DIRAC_FRATE_TBL.len() {
                return false;
            }
            if idx == 0 {
                u_n = Self::dirac_uint(&mut bs);
                u_d = Self::dirac_uint(&mut bs);
            } else {
                u_n = DIRAC_FRATE_TBL[idx].0;
                u_d = DIRAC_FRATE_TBL[idx].1;
            }
        }

        if u_n == 0 || u_d == 0 {
            return false;
        }
        stream.dts.init(2 * u_n, u_d);
        true
    }

    /// Parses OggSpots header (`Ogg_ReadOggSpotsHeader`).
    pub fn read_oggspots_header(stream: &mut LogicalStream, packet: &OggPacket) -> bool {
        stream.fmt.change(EsCategory::Video, VLC_CODEC_OGGSPOTS);
        stream.force_backup = true;

        if packet.packet.len() != 52 {
            return false;
        }
        let major = get_wle(&packet.packet[8..10]);
        let minor = get_wle(&packet.packet[10..12]);
        if major != 0 || minor != 1 {
            return false;
        }

        let mut num = get_qwle(&packet.packet[12..20]);
        let mut den = get_qwle(&packet.packet[20..28]);
        if num == 0 || den == 0 {
            return false;
        }

        // Handle historical OggSpots spec inversion (1/30 -> 30/1).
        if num == 1 && den == 30 {
            num = 30;
            den = 1;
        }

        let (fps_num, fps_den) = vlc_ureduce(num, den, 0);
        stream.fmt.video.frame_rate = fps_num;
        stream.fmt.video.frame_rate_base = fps_den;
        stream.dts.init(fps_num, fps_den);
        stream.granule_shift = packet.packet[28] as i32;
        true
    }

    fn probe_end(&mut self) {
        let Some(size) = self.input.size() else {
            return;
        };
        if size < PAGE_HEADER_BYTES as u64 {
            return;
        }
        let saved_pos = self.input.tell();
        let probe_start = size.saturating_sub(OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES as u64);
        if self.input.seek(probe_start).is_err() {
            return;
        }

        let mut probe_oy = OggSyncState::new();
        let mut max_time: VlcTick = 0;
        let mut buf = vec![0u8; OGGSEEK_BYTES_TO_READ];
        while let Ok(n) = self.input.read(&mut buf) {
            if n == 0 {
                break;
            }
            probe_oy.wrote(&buf[..n]);
            while let Some(page) = probe_oy.pageout() {
                let serial = page.serialno();
                let gran = page.granulepos();
                if let Some(stream) = self.sys.streams.iter().find(|s| s.serial_no == serial) {
                    let t = ogg_granule_to_time(stream, gran, false, false);
                    if t != VLC_TICK_INVALID && t > max_time {
                        max_time = t;
                    }
                }
            }
        }
        if max_time > VLC_TICK_0 {
            self.sys.length = max_time - VLC_TICK_0;
        }
        let _ = self.input.seek(saved_pos);
    }

    fn blind_seek_to_position(&mut self, stream_idx: usize, pos: f64, _fastseek: bool) -> VlcResult<()> {
        let Some(size) = self.input.size() else {
            return Err(VlcError::Unsupported("unknown stream size".into()));
        };
        let target = ((pos.clamp(0.0, 1.0)) * (size as f64)) as u64;
        let data_start = self.sys.streams.get(stream_idx).map(|s| s.data_start).unwrap_or(0);
        self.input.seek(target.max(data_start))
    }

    fn blind_seek_to_absolute_time(
        &mut self,
        stream_idx: usize,
        target_time: VlcTick,
        _fastseek: bool,
    ) -> VlcResult<()> {
        if let Some((lower, _upper, _exact)) =
            Self::get_bounds_using_skeleton_index(&self.sys.streams[stream_idx], target_time)
        {
            if lower >= 0 {
                return self.input.seek(lower as u64);
            }
        }
        if self.sys.length > 0 {
            let ratio = ((target_time - VLC_TICK_0).max(0) as f64 / self.sys.length as f64).clamp(0.0, 1.0);
            return self.blind_seek_to_position(stream_idx, ratio, false);
        }
        Err(VlcError::Generic("cannot seek without duration or index".into()))
    }

    fn seek_to_absolute_time(&mut self, stream_idx: usize, target_time: VlcTick) -> VlcResult<()> {
        self.blind_seek_to_absolute_time(stream_idx, target_time, true)
    }
}

fn parse_chapter_timestamp(s: &str) -> Option<VlcTick> {
    // Format: HH:MM:SS.mmm
    let (hms, ms_str) = match s.trim().split_once('.') {
        Some((a, b)) => (a, b),
        None => (s.trim(), "0"),
    };
    let mut parts = hms.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let sec: i64 = parts.next()?.parse().ok()?;
    let ms_padded = format!("{:0<3}", &ms_str[..ms_str.len().min(3)]);
    let ms: i64 = ms_padded.parse().ok()?;
    Some(vlc_tick_from_sec(h * 3600 + m * 60 + sec) + vlc_tick_from_ms(ms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn build_ogg_page(serialno: i32, pageno: u32, flags: u8, granule: i64, packets: &[&[u8]]) -> Vec<u8> {
        let mut segments = Vec::new();
        let mut body = Vec::new();
        for pkt in packets {
            let mut rem = pkt.len();
            while rem >= 255 {
                segments.push(255u8);
                rem -= 255;
            }
            segments.push(rem as u8);
            body.extend_from_slice(pkt);
        }
        let mut page = Vec::with_capacity(PAGE_HEADER_BYTES + segments.len() + body.len());
        page.extend_from_slice(b"OggS");
        page.push(0); // stream structure version
        page.push(flags);
        page.extend_from_slice(&granule.to_le_bytes());
        page.extend_from_slice(&serialno.to_le_bytes());
        page.extend_from_slice(&pageno.to_le_bytes());
        page.extend_from_slice(&[0u8; 4]); // CRC placeholder
        page.push(segments.len() as u8);
        page.extend_from_slice(&segments);
        page.extend_from_slice(&body);
        let crc = ogg_crc32(&page);
        page[22..26].copy_from_slice(&crc.to_le_bytes());
        page
    }

    fn build_opus_head(channels: u8, pre_skip: u16, mapping_family: u8) -> Vec<u8> {
        let mut head = Vec::with_capacity(19);
        head.extend_from_slice(b"OpusHead");
        head.push(1); // version
        head.push(channels);
        head.extend_from_slice(&pre_skip.to_le_bytes());
        head.extend_from_slice(&48000u32.to_le_bytes()); // input sample rate
        head.extend_from_slice(&0i16.to_le_bytes()); // output gain
        head.push(mapping_family);
        head
    }

    fn build_vorbis_comment(tags: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        let vendor = b"MediaStrike";
        out.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
        out.extend_from_slice(vendor);
        out.extend_from_slice(&(tags.len() as u32).to_le_bytes());
        for (k, v) in tags {
            let line = format!("{k}={v}");
            out.extend_from_slice(&(line.len() as u32).to_le_bytes());
            out.extend_from_slice(line.as_bytes());
        }
        out
    }

    #[test]
    fn test_xiph_pack_append_and_split_roundtrip() {
        let mut headers = Vec::new();
        let h1 = vec![0x01u8; 300]; // spans > 255 bytes
        let h2 = b"\x03vorbiscomment".to_vec();
        let h3 = b"\x05setup".to_vec();

        xiph_append_headers(&mut headers, &h1).expect("append h1");
        xiph_append_headers(&mut headers, &h2).expect("append h2");
        xiph_append_headers(&mut headers, &h3).expect("append h3");

        let split = xiph_split_headers(&headers).expect("split");
        assert_eq!(split.len(), 3);
        assert_eq!(split[0], h1.as_slice());
        assert_eq!(split[1], h2.as_slice());
        assert_eq!(split[2], h3.as_slice());
    }

    #[test]
    fn test_opus_duration_and_compatibility() {
        // TOC = 0xFF (CELT FB 20ms stereo, code 3 arbitrary frames), byte 1 = 2 frames -> 2 * 960 = 1920 samples.
        assert_eq!(opus_frame_duration(&[0xFF, 0x02]), 1920);
        // TOC = 0x78 (Hybrid SWB 20ms, code 0 -> 1 frame = 960 samples).
        assert_eq!(opus_frame_duration(&[0x78]), 960);

        let head_a = build_opus_head(2, 312, 0);
        let head_b = build_opus_head(2, 512, 0);
        let head_c = build_opus_head(1, 312, 0);

        let mut fmt_a = EsFormat::init(EsCategory::Audio, VLC_CODEC_OPUS);
        fmt_a.extra = xiph_pack_headers(&[&head_a, b"OpusTags\x00\x00\x00\x00\x00\x00\x00\x00"]).unwrap();
        let mut fmt_b = EsFormat::init(EsCategory::Audio, VLC_CODEC_OPUS);
        fmt_b.extra = xiph_pack_headers(&[&head_b, b"OpusTags\x00\x00\x00\x00\x00\x00\x00\x00"]).unwrap();
        let mut fmt_c = EsFormat::init(EsCategory::Audio, VLC_CODEC_OPUS);
        fmt_c.extra = xiph_pack_headers(&[&head_c, b"OpusTags\x00\x00\x00\x00\x00\x00\x00\x00"]).unwrap();

        assert!(OggDemux::<ReadSeekInput<Cursor<Vec<u8>>>, CollectingOggSink>::is_opus_format_compatible(&fmt_b, &fmt_a));
        assert!(!OggDemux::<ReadSeekInput<Cursor<Vec<u8>>>, CollectingOggSink>::is_opus_format_compatible(&fmt_c, &fmt_a));
    }

    #[test]
    fn test_demux_ogg_opus_stream_and_metadata() {
        let opus_head = build_opus_head(2, 312, 0);
        let mut opus_tags = b"OpusTags".to_vec();
        opus_tags.extend_from_slice(&build_vorbis_comment(&[
            ("TITLE", "StrikeTone"),
            ("R128_TRACK_GAIN", "-512"),
        ]));

        // Two 20ms Opus audio packets across pages 2 and 3 so back-propagation & PCR fire.
        let audio_pkt1 = [0xF8u8, 0x11, 0x22, 0x33];
        let audio_pkt2 = [0xF8u8, 0x44, 0x55, 0x66];

        let mut stream_bytes = Vec::new();
        stream_bytes.extend_from_slice(&build_ogg_page(42, 0, 0x02, 0, &[&opus_head]));
        stream_bytes.extend_from_slice(&build_ogg_page(42, 1, 0x00, 0, &[&opus_tags]));
        stream_bytes.extend_from_slice(&build_ogg_page(42, 2, 0x00, 960, &[&audio_pkt1]));
        stream_bytes.extend_from_slice(&build_ogg_page(42, 3, 0x04, 1920, &[&audio_pkt2]));

        let input = ReadSeekInput::new(Cursor::new(stream_bytes), true, true, Some("audio/ogg".into()));
        let sink = CollectingOggSink::default();
        let mut demux = OggDemux::open(input, sink, false, true).expect("open ogg opus");

        assert_eq!(demux.demux().expect("demux page 2"), DemuxStatus::Success);
        assert_eq!(demux.demux().expect("demux page 3"), DemuxStatus::Success);

        assert_eq!(demux.sink.streams.len(), 1);
        assert_eq!(demux.sink.streams[0].0.codec, VLC_CODEC_OPUS);
        assert_eq!(demux.sink.streams[0].0.audio.channels, 2);
        assert_eq!(demux.sink.streams[0].0.audio.rate, 48000);
        assert!((demux.sys.streams[0].fmt.audio_replay_gain.track_gain - (-2.0)).abs() < 1e-4);

        let DemuxResponse::Meta(meta) = demux.control(DemuxQuery::GetMeta).expect("meta") else {
            panic!("expected Meta response");
        };
        assert_eq!(meta.get(VLC_META_TITLE), Some("StrikeTone"));
        assert_eq!(demux.sink.packets.len(), 2);
        assert_eq!(demux.sink.packets[0].1.data, audio_pkt1);
        assert_eq!(demux.sink.packets[1].1.data, audio_pkt2);
        assert_eq!(demux.demux().expect("demux eof"), DemuxStatus::Eof);
        demux.close();
    }

    #[test]
    fn test_skeleton_varint_and_oggspots_header() {
        // 7-bit LE varint: 0x01, 0x82 -> (2 << 7) | 1 = 257
        let (rest, val) = OggDemux::<ReadSeekInput<Cursor<Vec<u8>>>, CollectingOggSink>::read_7bits_variable_le(&[0x01, 0x82, 0xAA]);
        assert_eq!(val, 257);
        assert_eq!(rest, &[0xAA]);

        let mut spots_pkt = vec![0u8; 52];
        spots_pkt[0..8].copy_from_slice(b"SPOTS\0\0\0");
        spots_pkt[8..10].copy_from_slice(&0u16.to_le_bytes());
        spots_pkt[10..12].copy_from_slice(&1u16.to_le_bytes());
        spots_pkt[12..20].copy_from_slice(&1u64.to_le_bytes()); // historical inverted 1/30 -> 30/1
        spots_pkt[20..28].copy_from_slice(&30u64.to_le_bytes());
        spots_pkt[28] = 16;

        let mut stream = LogicalStream::new();
        let ok = OggDemux::<ReadSeekInput<Cursor<Vec<u8>>>, CollectingOggSink>::read_oggspots_header(
            &mut stream,
            &OggPacket {
                packet: spots_pkt,
                b_o_s: true,
                e_o_s: false,
                granulepos: 0,
                packetno: 0,
            },
        );
        assert!(ok);
        assert_eq!(stream.fmt.codec, VLC_CODEC_OGGSPOTS);
        assert_eq!(stream.fmt.video.frame_rate, 30);
        assert_eq!(stream.fmt.video.frame_rate_base, 1);
        assert_eq!(stream.granule_shift, 16);
    }
}
