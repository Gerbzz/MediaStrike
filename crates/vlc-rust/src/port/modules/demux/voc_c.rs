//! Pure-Rust port of `videolan/vlc` `modules/demux/voc.c` (`VOC demuxer`).
//!
//! Original C module:
//! - Upstream path: `modules/demux/voc.c`
//! - Copyright (C) 2005 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   or GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/voc.c`.
pub const MODULE_DESCRIPTION: &str = "VOC demuxer";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_DEMUX";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 10;
pub const MODULE_FILE_EXTENSION: &str = "voc";

/// Creative Voice File magic header (`ct_header[] = "Creative Voice File\x1a"`).
pub const CT_HEADER: &[u8; 20] = b"Creative Voice File\x1a";

/// Minimum Creative Voice File header size in bytes.
pub const VOC_HEADER_MIN_SIZE: u16 = 26;

/// Supported VOC format version 1.10 (`0x010A`).
pub const VOC_VERSION_1_10: u16 = 0x010A;

/// Supported VOC format version 1.20 (`0x0114`).
pub const VOC_VERSION_1_20: u16 = 0x0114;

/// Maximum frames read per `Demux` iteration (`MAX_READ_FRAME`).
pub const MAX_READ_FRAME: usize = 1000;

/// Maximum supported audio channels (`INPUT_CHAN_MAX` from `include/vlc_es.h`).
pub const INPUT_CHAN_MAX: u8 = 64;

/// FourCC codec constants matching `include/vlc_fourcc.h` and `modules/demux/voc.c`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ADPCM_SBPRO_2: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0xC2]);
pub const VLC_CODEC_ADPCM_SBPRO_3: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0xC3]);
pub const VLC_CODEC_ADPCM_SBPRO_4: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0xC4]);

/// Demuxer return status matching `VLC_DEMUXER_*` constants in `include/vlc_demux.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    /// End of stream (`VLC_DEMUXER_EOF`).
    Eof = 0,
    /// Step succeeded (`VLC_DEMUXER_SUCCESS`).
    Success = 1,
    /// Generic error (`VLC_DEMUXER_EGENERIC`).
    GenericError = -1,
}

/// Creative Voice File (`.VOC`) data block types.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VocBlockType {
    /// Block 0: Terminator.
    Terminator,
    /// Block 1: Sound data.
    SoundData,
    /// Block 2: Sound continuation.
    SoundContinue,
    /// Block 3: Silence.
    Silence,
    /// Block 4: Marker.
    Marker,
    /// Block 5: ASCII text.
    Text,
    /// Block 6: Repeat start.
    RepeatStart,
    /// Block 7: Repeat end.
    RepeatEnd,
    /// Block 8: Extended info (precedes a Block 1).
    ExtraInfo,
    /// Block 9: New sound data (explicit sample rate, bits, channels, format).
    NewSoundData,
    /// Unrecognized block type byte.
    Unknown(u8),
}

impl VocBlockType {
    /// Decodes a raw VOC block type byte.
    pub const fn from_u8(tag: u8) -> Self {
        match tag {
            0 => Self::Terminator,
            1 => Self::SoundData,
            2 => Self::SoundContinue,
            3 => Self::Silence,
            4 => Self::Marker,
            5 => Self::Text,
            6 => Self::RepeatStart,
            7 => Self::RepeatEnd,
            8 => Self::ExtraInfo,
            9 => Self::NewSoundData,
            other => Self::Unknown(other),
        }
    }

    /// Returns the raw VOC block type byte.
    pub const fn to_u8(self) -> u8 {
        match self {
            Self::Terminator => 0,
            Self::SoundData => 1,
            Self::SoundContinue => 2,
            Self::Silence => 3,
            Self::Marker => 4,
            Self::Text => 5,
            Self::RepeatStart => 6,
            Self::RepeatEnd => 7,
            Self::ExtraInfo => 8,
            Self::NewSoundData => 9,
            Self::Unknown(v) => v,
        }
    }
}

/// Parsed 26-byte Creative Voice File header.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VocHeader {
    pub data_offset: u16,
    pub version: u16,
    pub version_checksum: u16,
}

impl VocHeader {
    /// Validates and parses the 26-byte VOC file header (`Open` in `modules/demux/voc.c`).
    pub fn parse(buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < VOC_HEADER_MIN_SIZE as usize {
            return Err(VlcError::Generic("VOC header too short".to_string()));
        }
        if &buf[..20] != CT_HEADER {
            return Err(VlcError::Generic("invalid VOC magic signature".to_string()));
        }

        let data_offset = u16::from_le_bytes([buf[20], buf[21]]);
        if data_offset < VOC_HEADER_MIN_SIZE {
            return Err(VlcError::Generic(
                "not enough room for full VOC header".to_string(),
            ));
        }

        let version = u16::from_le_bytes([buf[22], buf[23]]);
        if version != VOC_VERSION_1_10 && version != VOC_VERSION_1_20 {
            return Err(VlcError::Generic(format!(
                "unknown VOC version 0x{version:04x}"
            )));
        }

        let version_checksum = u16::from_le_bytes([buf[24], buf[25]]);
        let expected_checksum = 0x1234u16.wrapping_add(!version);
        if version_checksum != expected_checksum {
            return Err(VlcError::Generic(format!(
                "invalid VOC version checksum: got 0x{version_checksum:04x}, expected 0x{expected_checksum:04x}"
            )));
        }

        Ok(Self {
            data_offset,
            version,
            version_checksum,
        })
    }

    /// Major version number (e.g. `1`).
    pub const fn major_version(self) -> u8 {
        (self.version >> 8) as u8
    }

    /// Minor version number (e.g. `10` for `0x10A` or `20` for `0x114`).
    pub const fn minor_version(self) -> u8 {
        (self.version & 0xff) as u8
    }
}

/// Elementary stream audio format mirroring `es_format_t` fields used by `voc.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VocAudioFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub rate: u32,
    pub channels: u8,
    pub bits_per_sample: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub block_align: u32,
}

impl Default for VocAudioFormat {
    fn default() -> Self {
        Self::init_audio()
    }
}

impl VocAudioFormat {
    /// Mirrors `es_format_Init(&fmt, AUDIO_ES, 0)`.
    pub const fn init_audio() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc(0),
            bitrate: 0,
            rate: 0,
            channels: 0,
            bits_per_sample: 0,
            bytes_per_frame: 0,
            frame_length: 0,
            block_align: 0,
        }
    }

    /// Mirrors `fmtcmp(es_format_t *ofmt, es_format_t *nfmt)` in `modules/demux/voc.c`.
    /// Returns `true` when bit depth, sample rate, or channel count differs.
    pub const fn fmtcmp(&self, other: &Self) -> bool {
        (self.bits_per_sample != other.bits_per_sample)
            || (self.rate != other.rate)
            || (self.channels != other.channels)
    }
}

/// Bresenham timestamp accumulator mirroring `date_t` in `src/misc/mtime.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VocDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for VocDate {
    fn default() -> Self {
        Self::new(1, 1)
    }
}

impl VocDate {
    /// Mirrors `date_Init`.
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Mirrors `date_Set`.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Mirrors `date_Get`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Change`.
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 {
            self.remainder = ((self.remainder as u64)
                .saturating_mul(divider_num as u64)
                / (self.divider_num as u64)) as u32;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Mirrors `date_Increment`.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.divider_num == 0 {
            return self.date;
        }

        let dividend = (nb_samples as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(self.divider_den as u128);
        let div_num = self.divider_num as u128;
        let quot = (dividend / div_num) as i64;
        let rem = (dividend % div_num) as u32;

        self.date = self.date.saturating_add(quot);
        let new_rem = (self.remainder as u64).saturating_add(rem as u64);
        if new_rem >= self.divider_num as u64 {
            self.date = self.date.saturating_add(1);
            self.remainder = (new_rem - self.divider_num as u64) as u32;
        } else {
            self.remainder = new_rem as u32;
        }

        self.date
    }
}

/// Converts old-style VOC sample rates to commonly used ones (`fix_voc_sr` in `voc.c`).
pub const fn fix_voc_sr(sr: u32) -> u32 {
    match sr {
        11111 => 11025,
        22222 => 22050,
        44444 => 44100,
        _ => sr,
    }
}

/// Events emitted to the downstream `es_out` during `ReadBlockHeader` and `Demux`.
#[derive(Debug, Clone, PartialEq)]
pub enum VocEsEvent {
    EsAdd { id: u32, format: VocAudioFormat },
    EsDel { id: u32 },
    SetPcr(VlcTick),
    SendFrame { es_id: u32, frame: VlcFrame },
}

/// Demuxer control queries handled via `demux_vaControlHelper` in `Control()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum VocDemuxControlQuery {
    CanSeek,
    GetLength,
    GetTime,
    GetPosition,
    SetPosition(f64),
    SetTime(VlcTick),
}

/// Responses from `VocDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum VocDemuxControlValue {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Pure-Rust Creative Voice File (`.VOC`) demuxer mirroring `demux_sys_t` and `voc.c`.
pub struct VocDemuxer<R> {
    reader: R,
    header: VocHeader,
    fmt: VocAudioFormat,
    es_id: Option<u32>,
    next_es_id: u32,
    block_start: i64,
    block_end: i64,
    loop_offset: i64,
    loop_count: u32,
    silence_countdown: u32,
    pts: VocDate,
    events: Vec<VocEsEvent>,
}

impl<R: Read + Seek> VocDemuxer<R> {
    /// Opens and validates a `.VOC` stream (`Open` in `modules/demux/voc.c`).
    pub fn open(mut reader: R) -> VlcResult<Self> {
        let mut hdr_buf = [0u8; VOC_HEADER_MIN_SIZE as usize];
        read_exact_or_err(&mut reader, &mut hdr_buf)?;
        let header = VocHeader::parse(&hdr_buf)?;

        let remaining_header = (header.data_offset - VOC_HEADER_MIN_SIZE) as usize;
        if remaining_header > 0 {
            skip_exact(&mut reader, remaining_header)?;
        }

        let mut pts = VocDate::new(1, 1);
        pts.set(VLC_TICK_0);

        Ok(Self {
            reader,
            header,
            fmt: VocAudioFormat::init_audio(),
            es_id: None,
            next_es_id: 1,
            block_start: 0,
            block_end: 0,
            loop_offset: 0,
            loop_count: 0,
            silence_countdown: 0,
            pts,
            events: Vec::new(),
        })
    }

    /// Returns the parsed VOC header.
    pub const fn header(&self) -> VocHeader {
        self.header
    }

    /// Returns the current elementary stream audio format.
    pub const fn format(&self) -> VocAudioFormat {
        self.fmt
    }

    /// Returns whether an active elementary stream is currently registered.
    pub const fn has_es(&self) -> bool {
        self.es_id.is_some()
    }

    /// Returns the active elementary stream ID, if any.
    pub const fn es_id(&self) -> Option<u32> {
        self.es_id
    }

    /// Returns the byte offset where the current audio data block starts.
    pub const fn block_start(&self) -> i64 {
        self.block_start
    }

    /// Returns the byte offset where the current audio data block ends.
    pub const fn block_end(&self) -> i64 {
        self.block_end
    }

    /// Returns the recorded repeat-loop target offset.
    pub const fn loop_offset(&self) -> i64 {
        self.loop_offset
    }

    /// Returns the remaining repeat-loop count.
    pub const fn loop_count(&self) -> u32 {
        self.loop_count
    }

    /// Returns the remaining silence sample countdown.
    pub const fn silence_countdown(&self) -> u32 {
        self.silence_countdown
    }

    /// Returns the current `VocDate` accumulator.
    pub const fn pts(&self) -> VocDate {
        self.pts
    }

    /// Drains any accumulated `VocEsEvent` items.
    pub fn drain_events(&mut self) -> Vec<VocEsEvent> {
        std::mem::take(&mut self.events)
    }

    /// Returns the current stream byte offset (`vlc_stream_Tell`).
    fn tell(&mut self) -> VlcResult<i64> {
        let pos = self
            .reader
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        i64::try_from(pos).map_err(|_| VlcError::Generic("stream offset overflow".to_string()))
    }

    /// Parses the next VOC block header (`ReadBlockHeader` in `modules/demux/voc.c`).
    pub fn read_block_header(&mut self) -> VlcResult<()> {
        let mut hdr = [0u8; 4];
        if !read_exact_if_available(&mut self.reader, &mut hdr)? {
            return Err(VlcError::Eof);
        }

        let block_type = VocBlockType::from_u8(hdr[0]);
        let mut block_size = (u32::from_le_bytes(hdr) >> 8) as i64;
        let mut new_fmt = VocAudioFormat::init_audio();

        match block_type {
            VocBlockType::Terminator => {
                return Err(VlcError::Generic(
                    "corrupted file - unexpected block 0".to_string(),
                ));
            }
            VocBlockType::SoundData => {
                if block_size < 2 {
                    return Err(VlcError::Generic(
                        "corrupted file - block 1 too small".to_string(),
                    ));
                }
                block_size -= 2;

                let mut params = [0u8; 2];
                if !read_exact_if_available(&mut self.reader, &mut params)? {
                    return Err(VlcError::Generic(
                        "corrupted file - truncated block 1".to_string(),
                    ));
                }

                match params[1] {
                    0x0 => {
                        new_fmt.codec = VLC_CODEC_U8;
                        new_fmt.bytes_per_frame = 1;
                        new_fmt.bits_per_sample = 8;
                    }
                    0x1 => {
                        new_fmt.codec = VLC_CODEC_ADPCM_SBPRO_4;
                        new_fmt.bytes_per_frame = 1;
                        new_fmt.bits_per_sample = 4;
                    }
                    0x2 => {
                        new_fmt.codec = VLC_CODEC_ADPCM_SBPRO_3;
                        new_fmt.bytes_per_frame = 3;
                        new_fmt.bits_per_sample = 3;
                    }
                    0x3 => {
                        new_fmt.codec = VLC_CODEC_ADPCM_SBPRO_2;
                        new_fmt.bytes_per_frame = 1;
                        new_fmt.bits_per_sample = 2;
                    }
                    0x4 => {
                        new_fmt.codec = VLC_CODEC_S16L;
                        new_fmt.bytes_per_frame = 2;
                        new_fmt.bits_per_sample = 16;
                    }
                    0x6 => {
                        new_fmt.codec = VLC_CODEC_ALAW;
                        new_fmt.bytes_per_frame = 1;
                        new_fmt.bits_per_sample = 8;
                    }
                    0x7 => {
                        new_fmt.codec = VLC_CODEC_MULAW;
                        new_fmt.bytes_per_frame = 1;
                        new_fmt.bits_per_sample = 8;
                    }
                    codec_id => {
                        return Err(VlcError::Unsupported(format!(
                            "unsupported compression 0x{codec_id:x}"
                        )));
                    }
                }

                new_fmt.channels = 1;
                new_fmt.block_align = new_fmt.bytes_per_frame;
                new_fmt.frame_length =
                    new_fmt.bytes_per_frame * 8 / (new_fmt.bits_per_sample as u32);
                new_fmt.rate = fix_voc_sr(1_000_000u32 / (256u32 - params[0] as u32));
                new_fmt.bitrate = new_fmt
                    .rate
                    .saturating_mul(new_fmt.bits_per_sample as u32);
            }
            VocBlockType::SoundContinue => {
                if self.es_id.is_none() {
                    return Err(VlcError::Generic(
                        "corrupted file - block 2 without previous block".to_string(),
                    ));
                }
                new_fmt = self.fmt;
            }
            VocBlockType::Silence => {
                let mut params = [0u8; 3];
                if block_size != 3 || !read_exact_if_available(&mut self.reader, &mut params)? {
                    return Err(VlcError::Generic(
                        "corrupted file - invalid block 3".to_string(),
                    ));
                }

                block_size = 0;
                self.silence_countdown = u16::from_le_bytes([params[0], params[1]]) as u32;

                new_fmt.codec = VLC_CODEC_U8;
                // Preserves exact upstream voc.c calculation (`1000000L / (256L - buf[0])`).
                new_fmt.rate = fix_voc_sr(1_000_000u32 / (256u32 - params[0] as u32));
                new_fmt.bytes_per_frame = 1;
                new_fmt.frame_length = 1;
                new_fmt.channels = 1;
                new_fmt.block_align = 1;
                new_fmt.bits_per_sample = 8;
                new_fmt.bitrate = new_fmt.rate.saturating_mul(8);
            }
            VocBlockType::RepeatStart => {
                let mut params = [0u8; 2];
                if block_size != 2 || !read_exact_if_available(&mut self.reader, &mut params)? {
                    return Err(VlcError::Generic(
                        "corrupted file - invalid block 6".to_string(),
                    ));
                }

                block_size = 0;
                self.loop_count = u16::from_le_bytes(params) as u32;
                self.loop_offset = self.tell()?;
            }
            VocBlockType::RepeatEnd => {
                if block_size != 0 {
                    return Err(VlcError::Generic(
                        "corrupted file - invalid block 7".to_string(),
                    ));
                }

                if self.loop_count > 0 {
                    if let Ok(target) = u64::try_from(self.loop_offset) {
                        if self.reader.seek(SeekFrom::Start(target)).is_ok() {
                            self.loop_count -= 1;
                        }
                    }
                }
            }
            VocBlockType::ExtraInfo => {
                let mut params = [0u8; 4];
                if block_size != 4 || !read_exact_if_available(&mut self.reader, &mut params)? {
                    return Err(VlcError::Generic(
                        "corrupted file - invalid block 8".to_string(),
                    ));
                }

                if params[2] != 0 {
                    return Err(VlcError::Unsupported("unsupported compression".to_string()));
                }

                new_fmt.codec = VLC_CODEC_U8;
                if params[3] >= 32 {
                    return Err(VlcError::Generic(
                        "corrupted file - block 8 channels >= 32".to_string(),
                    ));
                }
                new_fmt.channels = params[3] + 1;
                let sr_div = u16::from_le_bytes([params[0], params[1]]) as u64;
                let denom = (65_536u64 - sr_div) * (new_fmt.channels as u64);
                new_fmt.rate = (256_000_000u64 / denom) as u32;
                new_fmt.bytes_per_frame = new_fmt.channels as u32;
                new_fmt.frame_length = 1;
                new_fmt.block_align = new_fmt.bytes_per_frame;
                new_fmt.bits_per_sample = 8 * (new_fmt.bytes_per_frame as u16);
                new_fmt.bitrate = new_fmt.rate.saturating_mul(8);

                // Read subsequent block 1 header
                let mut sub_hdr = [0u8; 4];
                if !read_exact_if_available(&mut self.reader, &mut sub_hdr)? {
                    return Err(VlcError::Eof);
                }

                block_size = (u32::from_le_bytes(sub_hdr) >> 8) as i64;
                if block_size < 2 {
                    return Err(VlcError::Generic(
                        "corrupted file - block 8 sub-block too small".to_string(),
                    ));
                }
                block_size -= 2;

                let mut sub_params = [0u8; 2];
                if !read_exact_if_available(&mut self.reader, &mut sub_params)? {
                    return Err(VlcError::Generic(
                        "corrupted file - truncated block 8 sub-block".to_string(),
                    ));
                }

                if sub_params[1] != 0 {
                    return Err(VlcError::Unsupported("unsupported compression".to_string()));
                }
            }
            VocBlockType::NewSoundData => {
                if block_size < 12 {
                    return Err(VlcError::Generic(
                        "corrupted file - block 9 too small".to_string(),
                    ));
                }
                block_size -= 12;

                let mut params = [0u8; 8];
                if !read_exact_if_available(&mut self.reader, &mut params)? {
                    return Err(VlcError::Generic(
                        "corrupted file - truncated block 9".to_string(),
                    ));
                }
                if skip_exact(&mut self.reader, 4).is_err() {
                    return Err(VlcError::Generic(
                        "corrupted file - truncated block 9 padding".to_string(),
                    ));
                }

                if params[5] == 0 {
                    return Err(VlcError::Generic("0 channels detected".to_string()));
                }
                if params[5] > INPUT_CHAN_MAX {
                    return Err(VlcError::Generic(format!(
                        "too many channels detected {}",
                        params[5]
                    )));
                }

                new_fmt.rate = u32::from_le_bytes([params[0], params[1], params[2], params[3]]);
                if new_fmt.rate == 0 || new_fmt.rate > 768_000 {
                    return Err(VlcError::Generic(
                        "corrupted file - invalid block 9 sample rate".to_string(),
                    ));
                }
                new_fmt.bits_per_sample = params[4] as u16;
                new_fmt.channels = params[5];

                let format_tag = u16::from_le_bytes([params[6], params[7]]);
                match format_tag {
                    0x0000 => match new_fmt.bits_per_sample {
                        8 => new_fmt.codec = VLC_CODEC_U8,
                        16 => new_fmt.codec = VLC_CODEC_U16L,
                        bits => {
                            return Err(VlcError::Unsupported(format!(
                                "unsupported bit res.: {bits} bits"
                            )));
                        }
                    },
                    0x0004 => match new_fmt.bits_per_sample {
                        8 => new_fmt.codec = VLC_CODEC_S8,
                        16 => new_fmt.codec = VLC_CODEC_S16L,
                        bits => {
                            return Err(VlcError::Unsupported(format!(
                                "unsupported bit res.: {bits} bits"
                            )));
                        }
                    },
                    _ => {
                        return Err(VlcError::Unsupported("unsupported compression".to_string()));
                    }
                }

                new_fmt.bytes_per_frame =
                    (new_fmt.channels as u32) * ((new_fmt.bits_per_sample / 8) as u32);
                new_fmt.frame_length = 1;
                new_fmt.block_align = new_fmt.bytes_per_frame;
                new_fmt.bitrate = 8u32
                    .saturating_mul(new_fmt.rate)
                    .saturating_mul(new_fmt.bytes_per_frame);
            }
            VocBlockType::Marker | VocBlockType::Text | VocBlockType::Unknown(_) => {
                let skip_len = usize::try_from(block_size).map_err(|_| {
                    VlcError::Generic("corrupted file - invalid skip size".to_string())
                })?;
                if skip_exact(&mut self.reader, skip_len).is_err() {
                    return Err(VlcError::Generic(
                        "corrupted file - truncated non-audio block".to_string(),
                    ));
                }
                block_size = 0;
            }
        }

        self.block_start = self.tell()?;
        self.block_end = self.block_start + block_size;

        if block_size > 0 || self.silence_countdown > 0 {
            if let Some(old_id) = self.es_id {
                if self.fmt.fmtcmp(&new_fmt) {
                    self.events.push(VocEsEvent::EsDel { id: old_id });
                    self.es_id = None;
                }
            }

            if self.es_id.is_none() {
                self.fmt = new_fmt;
                self.pts.change(self.fmt.rate, 1);
                let new_id = self.next_es_id;
                self.next_es_id = self.next_es_id.saturating_add(1);
                self.es_id = Some(new_id);
                self.events.push(VocEsEvent::EsAdd {
                    id: new_id,
                    format: self.fmt,
                });
            }
        }

        Ok(())
    }

    /// Reads one packet or parses the next block header (`Demux` in `modules/demux/voc.c`).
    pub fn demux(&mut self) -> VlcResult<DemuxStatus> {
        let mut frame_data: Vec<u8>;
        let read_frames: usize;

        if self.silence_countdown == 0 {
            let offset = self.tell()?;
            if offset >= self.block_end {
                if self.read_block_header().is_err() {
                    return Ok(DemuxStatus::Eof);
                }
                return Ok(DemuxStatus::Success);
            }

            let bpf = self.fmt.bytes_per_frame as i64;
            if bpf <= 0 {
                return Ok(DemuxStatus::Eof);
            }

            let remaining_frames = (self.block_end - offset) / bpf;
            if remaining_frames <= 0 {
                return Ok(DemuxStatus::Eof);
            }
            let capped_frames = remaining_frames.min(MAX_READ_FRAME as i64) as usize;
            let byte_len = (bpf as usize).saturating_mul(capped_frames);

            frame_data = read_up_to(&mut self.reader, byte_len)?;
            if frame_data.is_empty() {
                return Ok(DemuxStatus::Eof);
            }
            read_frames = if frame_data.len() == byte_len {
                capped_frames
            } else {
                frame_data.len() / (bpf as usize)
            };
        } else {
            let capped = (self.silence_countdown as usize).min(MAX_READ_FRAME);
            frame_data = vec![0u8; capped];
            self.silence_countdown -= capped as u32;
            read_frames = capped;
        }

        let es_id = self.es_id.ok_or_else(|| {
            VlcError::Generic("no active elementary stream during demux".to_string())
        })?;

        let pts = VLC_TICK_0.saturating_add(self.pts.get());
        let nb_samples = (read_frames as u32).saturating_mul(self.fmt.frame_length);
        self.pts.increment(nb_samples);

        let mut frame = VlcFrame::new(frame_data);
        frame.pts = pts;
        frame.dts = pts;
        frame.nb_samples = nb_samples;

        self.events.push(VocEsEvent::SetPcr(pts));
        self.events.push(VocEsEvent::SendFrame { es_id, frame });

        Ok(DemuxStatus::Success)
    }

    /// Runs a single `demux()` step and immediately drains the events produced by that step.
    pub fn demux_with_events(&mut self) -> VlcResult<(DemuxStatus, Vec<VocEsEvent>)> {
        let status = self.demux()?;
        let events = self.drain_events();
        Ok((status, events))
    }

    /// Handles demux control queries (`Control` / `demux_vaControlHelper` in `modules/demux/voc.c`).
    pub fn control(&mut self, query: VocDemuxControlQuery) -> VlcResult<VocDemuxControlValue> {
        let start = self.block_start.max(0);
        let end = if self.block_end < 0 {
            let cur = self.reader.stream_position().map_err(|e| VlcError::Io(e.to_string()))?;
            let len = self.reader.seek(SeekFrom::End(0)).map_err(|e| VlcError::Io(e.to_string()))?;
            self.reader.seek(SeekFrom::Start(cur)).map_err(|e| VlcError::Io(e.to_string()))?;
            i64::try_from(len).unwrap_or(i64::MAX)
        } else {
            self.block_end
        };
        let bitrate = self.fmt.bitrate as i64;
        let align = (self.fmt.block_align as i64).max(1);
        let tell = self.tell()?;

        match query {
            VocDemuxControlQuery::CanSeek => {
                let can_seek = !(bitrate <= 0 && start >= end);
                Ok(VocDemuxControlValue::Bool(can_seek))
            }
            VocDemuxControlQuery::GetLength => {
                if bitrate > 0 && end > start {
                    let bits = (end - start).saturating_mul(8);
                    let ticks = ticks_from_bits(bits, bitrate);
                    Ok(VocDemuxControlValue::Tick(ticks))
                } else {
                    Err(VlcError::Generic("stream length unavailable".to_string()))
                }
            }
            VocDemuxControlQuery::GetTime => {
                if bitrate > 0 && tell >= start {
                    let bits = (tell - start).saturating_mul(8);
                    let ticks = ticks_from_bits(bits, bitrate);
                    Ok(VocDemuxControlValue::Tick(ticks))
                } else {
                    Err(VlcError::Generic("stream time unavailable".to_string()))
                }
            }
            VocDemuxControlQuery::GetPosition => {
                if start < end {
                    let pos = (tell - start) as f64 / (end - start) as f64;
                    Ok(VocDemuxControlValue::Position(pos))
                } else {
                    Err(VlcError::Generic("stream position unavailable".to_string()))
                }
            }
            VocDemuxControlQuery::SetPosition(f) => {
                if start < end && (0.0..=1.0).contains(&f) {
                    let block = ((f * (end - start) as f64) as i64) / align;
                    let target = start + block * align;
                    let u_target = u64::try_from(target)
                        .map_err(|_| VlcError::InvalidArg("negative seek offset".to_string()))?;
                    self.reader
                        .seek(SeekFrom::Start(u_target))
                        .map_err(|e| VlcError::Io(e.to_string()))?;
                    Ok(VocDemuxControlValue::Ack)
                } else {
                    Err(VlcError::InvalidArg("invalid seek position".to_string()))
                }
            }
            VocDemuxControlQuery::SetTime(time) => {
                if bitrate > 0 && time >= 0 {
                    let bits = bits_from_ticks(time, bitrate);
                    let block = bits / (8 * align);
                    let target = start + block * align;
                    let u_target = u64::try_from(target)
                        .map_err(|_| VlcError::InvalidArg("negative seek offset".to_string()))?;
                    self.reader
                        .seek(SeekFrom::Start(u_target))
                        .map_err(|e| VlcError::Io(e.to_string()))?;
                    Ok(VocDemuxControlValue::Ack)
                } else {
                    Err(VlcError::InvalidArg("invalid seek time".to_string()))
                }
            }
        }
    }
}

fn ticks_from_bits(bits: i64, bitrate: i64) -> VlcTick {
    ((bits as i128).saturating_mul(CLOCK_FREQ as i128) / (bitrate as i128)) as VlcTick
}

fn bits_from_ticks(ticks: VlcTick, bitrate: i64) -> i64 {
    ((ticks as i128).saturating_mul(bitrate as i128) / (CLOCK_FREQ as i128)) as i64
}

fn read_exact_or_err<R: Read>(reader: &mut R, buf: &mut [u8]) -> VlcResult<()> {
    let mut offset = 0;
    while offset < buf.len() {
        match reader.read(&mut buf[offset..]) {
            Ok(0) => return Err(VlcError::Eof),
            Ok(n) => offset += n,
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(VlcError::Io(e.to_string())),
        }
    }
    Ok(())
}

fn read_exact_if_available<R: Read>(reader: &mut R, buf: &mut [u8]) -> VlcResult<bool> {
    let mut offset = 0;
    while offset < buf.len() {
        match reader.read(&mut buf[offset..]) {
            Ok(0) => return Ok(false),
            Ok(n) => offset += n,
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(VlcError::Io(e.to_string())),
        }
    }
    Ok(true)
}

fn read_up_to<R: Read>(reader: &mut R, max_len: usize) -> VlcResult<Vec<u8>> {
    let mut out = vec![0u8; max_len];
    let mut offset = 0;
    while offset < max_len {
        match reader.read(&mut out[offset..]) {
            Ok(0) => break,
            Ok(n) => offset += n,
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(VlcError::Io(e.to_string())),
        }
    }
    out.truncate(offset);
    Ok(out)
}

fn skip_exact<R: Read>(reader: &mut R, mut len: usize) -> VlcResult<()> {
    let mut scratch = [0u8; 256];
    while len > 0 {
        let to_read = len.min(scratch.len());
        match reader.read(&mut scratch[..to_read]) {
            Ok(0) => return Err(VlcError::Eof),
            Ok(n) => len -= n,
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(VlcError::Io(e.to_string())),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_voc_header(data_offset: u16, version: u16) -> Vec<u8> {
        let mut out = Vec::with_capacity(data_offset as usize);
        out.extend_from_slice(CT_HEADER);
        out.extend_from_slice(&data_offset.to_le_bytes());
        out.extend_from_slice(&version.to_le_bytes());
        let checksum = 0x1234u16.wrapping_add(!version);
        out.extend_from_slice(&checksum.to_le_bytes());
        while out.len() < data_offset as usize {
            out.push(0);
        }
        out
    }

    fn push_block(buf: &mut Vec<u8>, block_type: u8, payload: &[u8]) {
        let len = payload.len() as u32;
        let hdr = (len << 8) | (block_type as u32);
        buf.extend_from_slice(&hdr.to_le_bytes());
        buf.extend_from_slice(payload);
    }

    #[test]
    fn test_header_parsing_and_validation() {
        let h110 = make_voc_header(26, VOC_VERSION_1_10);
        let parsed = VocHeader::parse(&h110).expect("v1.10 header must parse");
        assert_eq!(parsed.data_offset, 26);
        assert_eq!(parsed.version, 0x010A);
        assert_eq!(parsed.major_version(), 1);
        assert_eq!(parsed.minor_version(), 10);

        let h120 = make_voc_header(32, VOC_VERSION_1_20);
        let parsed2 = VocHeader::parse(&h120).expect("v1.20 header must parse");
        assert_eq!(parsed2.data_offset, 32);
        assert_eq!(parsed2.minor_version(), 20);

        let mut bad_magic = h110.clone();
        bad_magic[0] = b'X';
        assert!(VocHeader::parse(&bad_magic).is_err());

        let mut bad_offset = h110.clone();
        bad_offset[20..22].copy_from_slice(&20u16.to_le_bytes());
        assert!(VocHeader::parse(&bad_offset).is_err());

        let mut bad_ver = h110.clone();
        bad_ver[22..24].copy_from_slice(&0x0200u16.to_le_bytes());
        assert!(VocHeader::parse(&bad_ver).is_err());

        let mut bad_cksum = h110;
        bad_cksum[24] ^= 0xff;
        assert!(VocHeader::parse(&bad_cksum).is_err());
    }

    #[test]
    fn test_fix_voc_sr_and_date_bresenham() {
        assert_eq!(fix_voc_sr(11111), 11025);
        assert_eq!(fix_voc_sr(22222), 22050);
        assert_eq!(fix_voc_sr(44444), 44100);
        assert_eq!(fix_voc_sr(8000), 8000);

        let mut date = VocDate::new(1, 1);
        date.set(VLC_TICK_0);
        date.change(44100, 1);
        let end = date.increment(44100);
        assert_eq!(end, VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(date.remainder, 0);
    }

    #[test]
    fn test_demux_block1_block2_and_silence_block3() {
        let mut data = make_voc_header(26, VOC_VERSION_1_10);
        // Block 1: sr_div = 166 -> 1_000_000 / (256 - 166) = 11111 -> fix_voc_sr -> 11025 Hz, codec = 0 (U8)
        push_block(&mut data, 1, &[166, 0x00, 0x80, 0x81, 0x82, 0x83]);
        // Block 2: continuation with 2 bytes
        push_block(&mut data, 2, &[0x90, 0x91]);
        // Block 3: silence of 3 samples, sr_div = 166
        let mut sil = Vec::new();
        sil.extend_from_slice(&3u16.to_le_bytes());
        sil.push(166);
        push_block(&mut data, 3, &sil);

        let mut demuxer = VocDemuxer::open(Cursor::new(data)).expect("open VOC");

        // Step 1: reads block 1 header and adds ES
        let (st1, ev1) = demuxer.demux_with_events().unwrap();
        assert_eq!(st1, DemuxStatus::Success);
        assert_eq!(ev1.len(), 1);
        match &ev1[0] {
            VocEsEvent::EsAdd { id, format } => {
                assert_eq!(*id, 1);
                assert_eq!(format.codec, VLC_CODEC_U8);
                assert_eq!(format.rate, 11025);
                assert_eq!(format.channels, 1);
                assert_eq!(format.bits_per_sample, 8);
            }
            other => panic!("unexpected event: {other:?}"),
        }

        // Step 2: emits 4-byte frame from block 1
        let (st2, ev2) = demuxer.demux_with_events().unwrap();
        assert_eq!(st2, DemuxStatus::Success);
        assert_eq!(ev2.len(), 2);
        match &ev2[1] {
            VocEsEvent::SendFrame { es_id, frame } => {
                assert_eq!(*es_id, 1);
                assert_eq!(frame.data, vec![0x80, 0x81, 0x82, 0x83]);
                assert_eq!(frame.nb_samples, 4);
                assert_eq!(frame.pts, VLC_TICK_0 + VLC_TICK_0);
            }
            other => panic!("unexpected event: {other:?}"),
        }

        // Step 3: reads block 2 header (reuses existing ES)
        let (st3, ev3) = demuxer.demux_with_events().unwrap();
        assert_eq!(st3, DemuxStatus::Success);
        assert!(ev3.is_empty());

        // Step 4: emits 2-byte frame from block 2
        let (st4, ev4) = demuxer.demux_with_events().unwrap();
        assert_eq!(st4, DemuxStatus::Success);
        match &ev4[1] {
            VocEsEvent::SendFrame { frame, .. } => {
                assert_eq!(frame.data, vec![0x90, 0x91]);
                assert_eq!(frame.nb_samples, 2);
            }
            other => panic!("unexpected event: {other:?}"),
        }

        // Step 5: reads block 3 header (silence), same format (u8, 1ch, 8-bit)
        let (st5, _) = demuxer.demux_with_events().unwrap();
        assert_eq!(st5, DemuxStatus::Success);

        // Step 6: emits 3 zeroed silence bytes
        let (st6, ev6) = demuxer.demux_with_events().unwrap();
        assert_eq!(st6, DemuxStatus::Success);
        match &ev6[1] {
            VocEsEvent::SendFrame { frame, .. } => {
                assert_eq!(frame.data, vec![0, 0, 0]);
                assert_eq!(frame.nb_samples, 3);
            }
            other => panic!("unexpected event: {other:?}"),
        }

        // Step 7: EOF
        let (st7, ev7) = demuxer.demux_with_events().unwrap();
        assert_eq!(st7, DemuxStatus::Eof);
        assert!(ev7.is_empty());
    }

    #[test]
    fn test_demux_block8_stereo_and_block9_codec_change() {
        let mut data = make_voc_header(26, VOC_VERSION_1_20);
        // Block 8: sr_div = 59734 (65536 - 59734 = 5802; 256e6 / (5802 * 2) = 22061 Hz), compression=0, channels_minus_1=1
        let mut b8 = Vec::new();
        b8.extend_from_slice(&59734u16.to_le_bytes());
        b8.push(0x00);
        b8.push(0x01);
        push_block(&mut data, 8, &b8);
        // Subsequent Block 1 following Block 8: tc=0, compression=0, 4 bytes (2 stereo U8 frames)
        push_block(&mut data, 1, &[0x00, 0x00, 0x10, 0x20, 0x30, 0x40]);

        // Block 9: 44100 Hz, 16-bit, 2 channels, format=0x0004 (signed S16L), 4 reserved bytes, 4 payload bytes (1 frame)
        let mut b9 = Vec::new();
        b9.extend_from_slice(&44100u32.to_le_bytes());
        b9.push(16);
        b9.push(2);
        b9.extend_from_slice(&0x0004u16.to_le_bytes());
        b9.extend_from_slice(&[0u8; 4]);
        b9.extend_from_slice(&[0x01, 0x02, 0x03, 0x04]);
        push_block(&mut data, 9, &b9);

        let mut demuxer = VocDemuxer::open(Cursor::new(data)).unwrap();

        // Block 8 + Block 1 header
        let (st, ev) = demuxer.demux_with_events().unwrap();
        assert_eq!(st, DemuxStatus::Success);
        assert!(matches!(
            ev.as_slice(),
            [VocEsEvent::EsAdd { id: 1, format }]
                if format.codec == VLC_CODEC_U8 && format.channels == 2 && format.bytes_per_frame == 2
        ));

        // Block 8 audio frame
        let (_, ev) = demuxer.demux_with_events().unwrap();
        assert!(matches!(
            &ev[1],
            VocEsEvent::SendFrame { es_id: 1, frame }
                if frame.data == vec![0x10, 0x20, 0x30, 0x40] && frame.nb_samples == 2
        ));

        // Block 9 header triggers EsDel(1) + EsAdd(2) due to bits_per_sample/rate change
        let (_, ev) = demuxer.demux_with_events().unwrap();
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0], VocEsEvent::EsDel { id: 1 });
        match &ev[1] {
            VocEsEvent::EsAdd { id, format } => {
                assert_eq!(*id, 2);
                assert_eq!(format.codec, VLC_CODEC_S16L);
                assert_eq!(format.rate, 44100);
                assert_eq!(format.channels, 2);
                assert_eq!(format.bits_per_sample, 16);
                assert_eq!(format.bytes_per_frame, 4);
            }
            other => panic!("unexpected event: {other:?}"),
        }

        // Block 9 audio frame
        let (_, ev) = demuxer.demux_with_events().unwrap();
        assert!(matches!(
            &ev[1],
            VocEsEvent::SendFrame { es_id: 2, frame }
                if frame.data == vec![0x01, 0x02, 0x03, 0x04] && frame.nb_samples == 1
        ));
    }

    #[test]
    fn test_demux_repeat_loop_and_control() {
        let mut data = make_voc_header(26, VOC_VERSION_1_10);
        // Block 6: loop_count = 1 (plays block 1 twice total)
        push_block(&mut data, 6, &1u16.to_le_bytes());
        // Block 1: 8000 Hz (sr_div = 131 -> 1e6 / 125 = 8000), U8, 2 samples
        push_block(&mut data, 1, &[131, 0x00, 0xaa, 0xbb]);
        // Block 7: repeat end
        push_block(&mut data, 7, &[]);

        let mut demuxer = VocDemuxer::open(Cursor::new(data)).unwrap();

        // Loop header (Block 6)
        assert_eq!(demuxer.demux_with_events().unwrap().0, DemuxStatus::Success);
        assert_eq!(demuxer.loop_count(), 1);

        // First pass: Block 1 header + Control check + frame
        assert_eq!(demuxer.demux_with_events().unwrap().0, DemuxStatus::Success);
        assert_eq!(
            demuxer.control(VocDemuxControlQuery::CanSeek).unwrap(),
            VocDemuxControlValue::Bool(true)
        );
        assert_eq!(
            demuxer.control(VocDemuxControlQuery::GetPosition).unwrap(),
            VocDemuxControlValue::Position(0.0)
        );

        let (_, ev1) = demuxer.demux_with_events().unwrap();
        assert!(matches!(
            &ev1[1],
            VocEsEvent::SendFrame { frame, .. } if frame.data == vec![0xaa, 0xbb]
        ));

        // Block 7 seeks back and decrements loop_count to 0
        assert_eq!(demuxer.demux_with_events().unwrap().0, DemuxStatus::Success);
        assert_eq!(demuxer.loop_count(), 0);

        // Second pass: Block 1 header + frame
        assert_eq!(demuxer.demux_with_events().unwrap().0, DemuxStatus::Success);
        let (_, ev2) = demuxer.demux_with_events().unwrap();
        assert!(matches!(
            &ev2[1],
            VocEsEvent::SendFrame { frame, .. } if frame.data == vec![0xaa, 0xbb]
        ));

        // Block 7 with loop_count == 0 does not loop again, then EOF
        assert_eq!(demuxer.demux_with_events().unwrap().0, DemuxStatus::Success);
        assert_eq!(demuxer.demux_with_events().unwrap().0, DemuxStatus::Eof);
    }
}
