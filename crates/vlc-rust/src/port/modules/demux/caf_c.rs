//! Pure-Rust port of `videolan/vlc` `modules/demux/caf.c` — Core Audio File Format (CAF) demuxer.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/caf.c` (~1103 LOC)
//! - Copyright (C) 2013 VLC authors and VideoLAN (Author: Matthias Keiser)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module capability score matching `set_capability("demux", 140)`.
pub const CAF_DEMUX_CAPABILITY: i32 = 140;

/// CAF file magic signature (`"caff"`).
pub const CAF_MAGIC: [u8; 4] = *b"caff";

/// Supported CAF format version (`1`).
pub const CAF_VERSION: u16 = 1;

/// Supported CAF file flags (`0`).
pub const CAF_FLAGS: u16 = 0;

/// Sentinel value indicating the `'data'` chunk extends until EOF (`UINT64_C(0xffffffffffffffff)`).
pub const KCHUNK_SIZE_EOF: u64 = u64::MAX;

/// Bitflag indicating the `'data'` chunk has been parsed.
pub const KCHUNK_DATA: u32 = 1 << 0;
/// Bitflag indicating the `'pakt'` chunk has been parsed.
pub const KCHUNK_PAKT: u32 = 1 << 1;
/// Bitflag indicating the `'desc'` chunk has been parsed.
pub const KCHUNK_DESC: u32 = 1 << 2;
/// Bitflag indicating the `'kuki'` chunk has been parsed.
pub const KCHUNK_KUKI: u32 = 1 << 3;

/// Maximum mapped audio channels (`AOUT_CHAN_MAX` in `vlc_es.h`).
pub const AOUT_CHAN_MAX: u32 = 15;

/// Default demuxer PTS delay (`DEFAULT_PTS_DELAY` = 300ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

const MP4_AUDIO_AAC_LC_OBJECT_TYPE: u32 = 2;
const ALAC_NEW_KUKI_SIZE: usize = 24;
const ALAC_LIB_REQ_KUKI_SIZE: usize = 36;
const AAC_ES_DESCR_TAG: u8 = 3;
const AAC_DEC_CONFIG_DESCR_TAG: u8 = 4;
const AAC_DEC_SPEC_INFO_TAG: u8 = 5;

pub const FOURCC_DESC: VlcFourcc = VlcFourcc::from_bytes(*b"desc");
pub const FOURCC_DATA: VlcFourcc = VlcFourcc::from_bytes(*b"data");
pub const FOURCC_PAKT: VlcFourcc = VlcFourcc::from_bytes(*b"pakt");
pub const FOURCC_KUKI: VlcFourcc = VlcFourcc::from_bytes(*b"kuki");

pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const FOURCC_AAC: VlcFourcc = VlcFourcc::from_bytes(*b"aac ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");

pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

const FOURCC_AFLT: VlcFourcc = VlcFourcc::from_bytes(*b"aflt");
const FOURCC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
const FOURCC_TWOS: VlcFourcc = VlcFourcc::from_bytes(*b"twos");
const FOURCC_SOWT: VlcFourcc = VlcFourcc::from_bytes(*b"sowt");

/// Relationship between a number of frames, samples, payload bytes, and packet-description bytes
/// (`frame_span_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct FrameSpan {
    pub frames: u64,
    pub samples: u64,
    pub bytes: u64,
    pub desc_bytes: u64,
}

impl FrameSpan {
    /// Adds `other` onto `self` (`FrameSpanAddSpan`).
    #[inline]
    pub fn add_span(&mut self, other: &Self) {
        self.frames = self.frames.saturating_add(other.frames);
        self.samples = self.samples.saturating_add(other.samples);
        self.bytes = self.bytes.saturating_add(other.bytes);
        self.desc_bytes = self.desc_bytes.saturating_add(other.desc_bytes);
    }

    /// Returns the timestamp corresponding to this frame span (`FrameSpanGetTime`).
    #[inline]
    pub fn get_time(&self, sample_rate: u32) -> VlcTick {
        if sample_rate == 0 {
            return VLC_TICK_INVALID;
        }
        vlc_tick_from_samples(self.samples, sample_rate).saturating_add(VLC_TICK_0)
    }
}

/// Packet table metadata from the CAF `'pakt'` chunk (`packet_table_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct PacketTable {
    pub num_packets: u64,
    pub num_valid_frames: u64,
    pub num_priming_frames: u32,
    pub num_remainder_frames: u32,
    pub descriptions_start: u64,
}

/// Audio stream parameters (`audio_format_t` subset used by `caf.c`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

/// Elementary stream format descriptor (`es_format_t` subset used by `caf.c`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub bitrate: u32,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn init(&mut self, cat: EsCategory, codec: VlcFourcc) {
        *self = Self {
            cat,
            codec,
            id: 0,
            bitrate: 0,
            audio: AudioFormat {
                format: codec,
                ..AudioFormat::default()
            },
            extra: Vec::new(),
        };
    }
}

/// Return status for `CafDemuxer::demux`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Control queries handled by `CafDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControl {
    CanSeek,
    GetLength,
    GetTime,
    GetPosition,
    SetPosition(f64),
    SetTime(VlcTick),
    CanPause,
    CanControlPace,
    GetPtsDelay,
}

/// Return values for `CafDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResult {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Unit,
}

/// Converts a sample count and sample rate to `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub fn vlc_tick_from_samples(samples: u64, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        return VLC_TICK_INVALID;
    }
    let ticks = (CLOCK_FREQ as i128 * samples as i128) / (sample_rate as i128);
    ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
}

/// Converts a `VlcTick` and sample rate to sample count (`samples_from_vlc_tick`).
#[inline]
pub fn samples_from_vlc_tick(tick: VlcTick, sample_rate: u32) -> u64 {
    if tick <= 0 || sample_rate == 0 {
        return 0;
    }
    let samples = (tick as i128 * sample_rate as i128) / (CLOCK_FREQ as i128);
    samples.max(0) as u64
}

/// Parses a CAF variable-length integer (`ParseVarLenInteger`).
///
/// Returns `(value, bytes_consumed)`. Rejects truncated buffers and >57-bit values
/// that would overflow `u64` on the next 7-bit shift.
pub fn parse_var_len_integer(buff: &[u8]) -> VlcResult<(u64, u32)> {
    let mut value: u64 = 0;
    let mut len: u32 = 0;

    for &byte in buff {
        if ((value >> 32) << 7) > u32::MAX as u64 {
            return Err(VlcError::Generic("variable-length integer overflow".into()));
        }
        value = (value << 7) | u64::from(byte & 0x7f);
        len += 1;

        if (byte & 0x80) == 0 {
            return Ok((value, len));
        }
    }

    Err(VlcError::Generic(
        "unterminated variable-length integer".into(),
    ))
}

/// Reads a big-endian IEEE 754 `f64` from an 8-byte slice (`GetDBLBE`).
#[inline]
pub fn get_dbl_be(p: &[u8]) -> VlcResult<f64> {
    let bytes: [u8; 8] = p
        .get(..8)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer too short for f64".into()))?;
    Ok(f64::from_be_bytes(bytes))
}

/// Reads a big-endian signed 32-bit integer into `u32`, rejecting negative values
/// (`ReadBEInt32ToUInt32`).
#[inline]
pub fn read_be_int32_to_u32(p: &[u8]) -> VlcResult<u32> {
    let bytes: [u8; 4] = p
        .get(..4)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer too short for i32".into()))?;
    let val = u32::from_be_bytes(bytes);
    if val > i32::MAX as u32 {
        return Err(VlcError::Generic("negative big-endian int32".into()));
    }
    Ok(val)
}

/// Reads a big-endian signed 64-bit integer into `u64`, rejecting negative values
/// (`ReadBEInt64ToUInt64`).
#[inline]
pub fn read_be_int64_to_u64(p: &[u8]) -> VlcResult<u64> {
    let bytes: [u8; 8] = p
        .get(..8)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer too short for i64".into()))?;
    let val = u64::from_be_bytes(bytes);
    if val > i64::MAX as u64 {
        return Err(VlcError::Generic("negative big-endian int64".into()));
    }
    Ok(val)
}

/// Reads a 4-byte FourCC (`ReadFOURCC`).
#[inline]
pub fn read_fourcc(p: &[u8]) -> VlcResult<VlcFourcc> {
    let bytes: [u8; 4] = p
        .get(..4)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| VlcError::InvalidArg("buffer too short for fourcc".into()))?;
    Ok(VlcFourcc::from_bytes(bytes))
}

/// Resolves an audio FourCC and bit depth to a VLC codec (`vlc_fourcc_GetCodecAudio`).
pub fn vlc_fourcc_get_codec_audio(fourcc: VlcFourcc, bits: i32) -> VlcFourcc {
    if fourcc == FOURCC_AFLT {
        return match bits {
            25..=32 => VLC_CODEC_F32L,
            57..=64 => VLC_CODEC_F64L,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == FOURCC_ARAW {
        return match bits {
            1..=8 => VLC_CODEC_U8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == FOURCC_TWOS {
        return match bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16B,
            17..=24 => VLC_CODEC_S24B,
            25..=32 => VLC_CODEC_S32B,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == FOURCC_SOWT {
        return match bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }

    match &fourcc.to_bytes() {
        b"ulaw" => VLC_CODEC_MULAW,
        b"ALAW" => VLC_CODEC_ALAW,
        b".mp1" | b".mp2" | b".mp3" => VLC_CODEC_MPGA,
        b"MP4A" => VLC_CODEC_MP4A,
        b"ALAC" => VLC_CODEC_ALAC,
        b"opus" => VLC_CODEC_OPUS,
        _ => fourcc,
    }
}

#[inline]
fn aac_cookie_get_tag(p: &[u8], offset: &mut usize) -> Option<u8> {
    let &tag = p.get(*offset)?;
    *offset += 1;
    Some(tag)
}

#[inline]
fn aac_cookie_tag_len(p: &[u8], offset: &mut usize) -> Option<u64> {
    let slice = p.get(*offset..)?;
    let (tag_len, int_size) = parse_var_len_integer(slice).ok()?;
    *offset = offset.checked_add(int_size as usize)?;
    Some(tag_len)
}

#[inline]
fn aac_cookie_chk_len(length: usize, total_size: usize, offset: usize) -> bool {
    offset.checked_add(length).is_some_and(|end| end <= total_size)
}

/// Extracts AAC `DecoderSpecificInfo` from an ESDS magic cookie (`ProcessAACCookie`).
///
/// Falls back to returning the full input cookie if parsing fails.
pub fn extract_aac_cookie(p: &[u8]) -> (Vec<u8>, bool) {
    let size = p.len();
    let mut offset: usize = 0;

    let mut parse_dsi = || -> Option<&[u8]> {
        let mut tag = aac_cookie_get_tag(p, &mut offset)?;
        if tag == AAC_ES_DESCR_TAG {
            let _ = aac_cookie_tag_len(p, &mut offset)?;
            if !aac_cookie_chk_len(3, size, offset) {
                return None;
            }
            offset += 2; // ES ID
            let flags = p[offset];
            offset += 1;

            if (flags & 0x80) != 0 {
                if !aac_cookie_chk_len(2, size, offset) {
                    return None;
                }
                offset += 2; // dependence
            }
            if (flags & 0x40) != 0 {
                if !aac_cookie_chk_len(1, size, offset) {
                    return None;
                }
                let url_len = usize::from(p[offset]);
                offset += 1;
                if !aac_cookie_chk_len(url_len, size, offset) {
                    return None;
                }
                offset += url_len;
            }
            if (flags & 0x20) != 0 {
                if !aac_cookie_chk_len(2, size, offset) {
                    return None;
                }
                offset += 2; // OCR
            }

            tag = aac_cookie_get_tag(p, &mut offset)?;
        }

        if tag != AAC_DEC_CONFIG_DESCR_TAG {
            return None;
        }
        let _ = aac_cookie_tag_len(p, &mut offset)?;

        if !aac_cookie_chk_len(1 + 1 + 3 + 4 + 4, size, offset) {
            return None;
        }
        offset += 1 + 1 + 3 + 4 + 4;

        tag = aac_cookie_get_tag(p, &mut offset)?;
        if tag != AAC_DEC_SPEC_INFO_TAG {
            return None;
        }

        let tag_len = aac_cookie_tag_len(p, &mut offset)?;
        let kuki_len = usize::try_from(tag_len).ok()?;
        if kuki_len == 0 || !aac_cookie_chk_len(kuki_len, size, offset) {
            return None;
        }

        Some(&p[offset..offset + kuki_len])
    };

    if let Some(dsi) = parse_dsi() {
        (dsi.to_vec(), false)
    } else {
        (p.to_vec(), true)
    }
}

/// Normalizes an ALAC magic cookie (`ProcessALACCookie`).
///
/// Modern 24-byte cookies are wrapped into the 36-byte atom format expected by decoders.
pub fn normalize_alac_cookie(p: &[u8]) -> (Vec<u8>, bool) {
    if p.len() == ALAC_NEW_KUKI_SIZE {
        let mut out = Vec::with_capacity(ALAC_LIB_REQ_KUKI_SIZE);
        out.extend_from_slice(&(ALAC_LIB_REQ_KUKI_SIZE as u32).to_be_bytes());
        out.extend_from_slice(b"alac");
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(p);
        (out, false)
    } else if p.len() == ALAC_LIB_REQ_KUKI_SIZE {
        (p.to_vec(), false)
    } else {
        (p.to_vec(), true)
    }
}

/// Reads the next chunk header `(fourcc, size)` (`NextChunk`).
pub fn next_chunk<R: Read>(reader: &mut R) -> VlcResult<(VlcFourcc, u64)> {
    let mut header = [0u8; 12];
    reader
        .read_exact(&mut header)
        .map_err(|e| VlcError::Io(e.to_string()))?;

    let fcc = read_fourcc(&header[0..4])?;
    let mut size = u64::from_be_bytes(
        header[4..12]
            .try_into()
            .map_err(|_| VlcError::Generic("invalid chunk size slice".into()))?,
    );

    if size > i64::MAX as u64 {
        if fcc == FOURCC_DATA && size == u64::MAX {
            size = KCHUNK_SIZE_EOF;
        } else {
            return Err(VlcError::Generic("invalid negative chunk size".into()));
        }
    }

    Ok((fcc, size))
}

fn stream_size<R: Seek>(reader: &mut R) -> Option<u64> {
    let saved = reader.stream_position().ok()?;
    let end = reader.seek(SeekFrom::End(0)).ok();
    let _ = reader.seek(SeekFrom::Start(saved));
    end
}

/// Pure-Rust Core Audio File Format (CAF) demuxer (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct CafDemuxer {
    pub fmt: EsFormat,
    pub max_frames: u32,
    pub data_offset: u64,
    pub data_size: u64,
    pub position: FrameSpan,
    pub packet_table: PacketTable,
    pub last_pcr: VlcTick,
    pub warnings: Vec<String>,
}

impl CafDemuxer {
    /// Opens and parses the CAF header and required chunks (`Open`).
    pub fn open<R: Read + Seek>(reader: &mut R) -> VlcResult<Self> {
        let mut hdr = [0u8; 8];
        reader
            .read_exact(&mut hdr)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        if hdr[0..4] != CAF_MAGIC {
            return Err(VlcError::Generic("not a CAF file".into()));
        }

        let version = u16::from_be_bytes([hdr[4], hdr[5]]);
        if version != CAF_VERSION {
            return Err(VlcError::Unsupported(format!(
                "unknown CAF file version {version}"
            )));
        }

        let flags = u16::from_be_bytes([hdr[6], hdr[7]]);
        if flags != CAF_FLAGS {
            return Err(VlcError::Unsupported(format!(
                "unknown CAF file flags {flags}"
            )));
        }

        let mut sys = Self {
            fmt: EsFormat::default(),
            max_frames: u32::MAX,
            data_offset: 0,
            data_size: 0,
            position: FrameSpan::default(),
            packet_table: PacketTable::default(),
            last_pcr: VLC_TICK_INVALID,
            warnings: Vec::new(),
        };
        sys.fmt.init(EsCategory::Audio, VlcFourcc(0));

        let mut chunks: u32 = 0;

        while let Ok((fcc, size)) = next_chunk(reader) {
            let payload_start = reader
                .stream_position()
                .map_err(|e| VlcError::Io(e.to_string()))?;

            if fcc == FOURCC_DESC {
                if chunks != 0 {
                    return Err(VlcError::Generic(
                        "the audio description chunk must be the first chunk in a CAF file".into(),
                    ));
                }
                chunks |= KCHUNK_DESC;
                sys.read_desc_chunk(reader)?;
            } else if fcc == FOURCC_DATA {
                sys.read_data_chunk(payload_start, size)?;
                chunks |= KCHUNK_DATA;
            } else if fcc == FOURCC_PAKT {
                sys.read_pakt_chunk(reader, payload_start)?;
                chunks |= KCHUNK_PAKT;
            } else if fcc == FOURCC_KUKI {
                if (chunks & (KCHUNK_KUKI | KCHUNK_DESC)) != KCHUNK_DESC {
                    return Err(VlcError::Generic(
                        "invalid 'kuki' chunk ordering or duplicate cookie".into(),
                    ));
                }
                sys.read_kuki_chunk(reader, size)?;
                chunks |= KCHUNK_KUKI;
            }

            if size == KCHUNK_SIZE_EOF {
                break;
            }

            let Some(next_offset) = payload_start.checked_add(size) else {
                break;
            };
            if reader.seek(SeekFrom::Start(next_offset)).is_err() {
                break;
            }
        }

        if sys.data_offset == 0
            || sys.fmt.cat != EsCategory::Audio
            || sys.fmt.audio.rate == 0
            || (sys.needs_packet_table() && sys.packet_table.descriptions_start == 0)
        {
            return Err(VlcError::Generic(
                "did not find all necessary CAF chunks".into(),
            ));
        }

        sys.fmt.id = 0;
        Ok(sys)
    }

    /// Returns `true` when variable-size packets/frames require the `'pakt'` table (`NeedsPacketTable`).
    #[inline]
    pub fn needs_packet_table(&self) -> bool {
        self.fmt.audio.bytes_per_frame == 0 || self.fmt.audio.frame_length == 0
    }

    /// Returns total number of frames/packets (`TotalNumFrames`).
    pub fn total_num_frames<R: Seek>(&self, reader: &mut R) -> u64 {
        if !self.needs_packet_table() {
            let data_size = if self.data_size != KCHUNK_SIZE_EOF {
                self.data_size
            } else if let Some(sz) = stream_size(reader) {
                sz.saturating_sub(self.data_offset)
            } else {
                0
            };
            data_size / u64::from(self.fmt.audio.bytes_per_frame)
        } else {
            self.packet_table.num_packets
        }
    }

    /// Returns total number of audio samples (`TotalNumSamples`).
    pub fn total_num_samples<R: Seek>(&self, reader: &mut R) -> u64 {
        if !self.needs_packet_table() {
            self.total_num_frames(reader)
                .saturating_mul(u64::from(self.fmt.audio.frame_length))
        } else {
            self.packet_table
                .num_valid_frames
                .saturating_add(u64::from(self.packet_table.num_priming_frames))
                .saturating_add(u64::from(self.packet_table.num_remainder_frames))
        }
    }

    fn read_desc_chunk<R: Read>(&mut self, reader: &mut R) -> VlcResult<()> {
        let mut buf = [0u8; 8 + 6 * 4];
        reader
            .read_exact(&mut buf)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let fmt_fcc = read_fourcc(&buf[8..12])?;
        let fmt_flags = u32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let bytes_per_packet = u32::from_be_bytes([buf[16], buf[17], buf[18], buf[19]]);
        let frames_per_packet = u32::from_be_bytes([buf[20], buf[21], buf[22], buf[23]]);
        let channels_per_frame = u32::from_be_bytes([buf[24], buf[25], buf[26], buf[27]]);
        let bits_per_channel = u32::from_be_bytes([buf[28], buf[29], buf[30], buf[31]]);

        if fmt_fcc == VLC_CODEC_DVD_LPCM {
            if frames_per_packet == 0 || channels_per_frame == 0 {
                return Err(VlcError::Generic(format!(
                    "absurd LPCM parameters (frames_per_packet: {frames_per_packet}, channels_per_frame: {channels_per_frame})"
                )));
            }

            let unpacked_bits_per_sample =
                (bytes_per_packet / frames_per_packet / channels_per_frame).saturating_mul(8);
            let is_float = (fmt_flags & (1 << 0)) != 0;
            let is_be = (fmt_flags & (1 << 1)) == 0;

            if !is_float {
                let basic = if is_be { FOURCC_TWOS } else { FOURCC_SOWT };
                let codec = vlc_fourcc_get_codec_audio(basic, unpacked_bits_per_sample as i32);
                self.fmt.init(EsCategory::Audio, codec);
            } else {
                let basic = if bits_per_channel == 32 {
                    if is_be { VLC_CODEC_F32B } else { VLC_CODEC_F32L }
                } else if bits_per_channel == 64 {
                    if is_be { VLC_CODEC_F64B } else { VLC_CODEC_F64L }
                } else {
                    VlcFourcc(0)
                };

                if basic.0 != 0 {
                    let codec = vlc_fourcc_get_codec_audio(basic, bits_per_channel as i32);
                    self.fmt.init(EsCategory::Audio, codec);
                }
            }
        } else if fmt_fcc == FOURCC_AAC {
            if fmt_flags != MP4_AUDIO_AAC_LC_OBJECT_TYPE {
                self.warnings.push(format!(
                    "expected AAC format flag {MP4_AUDIO_AAC_LC_OBJECT_TYPE}, got {fmt_flags}"
                ));
            }
            let codec = vlc_fourcc_get_codec_audio(VLC_CODEC_MP4A, 0);
            self.fmt.init(EsCategory::Audio, codec);
        } else {
            let codec = vlc_fourcc_get_codec_audio(fmt_fcc, 0);
            self.fmt.init(EsCategory::Audio, codec);
        }

        if self.fmt.codec.0 == 0 {
            return Err(VlcError::Generic("could not determine codec".into()));
        }

        let d_rate = get_dbl_be(&buf[0..8])?.round();
        if !d_rate.is_finite() || d_rate <= 0.0 || d_rate > u32::MAX as f64 {
            return Err(VlcError::Generic("invalid sample rate".into()));
        }

        let rate = d_rate as u32;
        if rate == 0 {
            return Err(VlcError::Generic("sample rate must be non-zero".into()));
        }
        if channels_per_frame > AOUT_CHAN_MAX {
            return Err(VlcError::Generic(format!(
                "too many channels {channels_per_frame}"
            )));
        }

        self.fmt.audio.rate = rate;
        self.fmt.audio.channels = channels_per_frame as u8;
        self.fmt.audio.bytes_per_frame = bytes_per_packet;
        self.fmt.audio.frame_length = frames_per_packet;
        self.fmt.audio.bitspersample = bits_per_channel;
        self.fmt.audio.blockalign = bytes_per_packet;
        self.fmt.bitrate = bits_per_channel
            .saturating_mul(rate)
            .saturating_mul(channels_per_frame);

        self.max_frames = if self.fmt.codec == VLC_CODEC_OPUS {
            1
        } else {
            u32::MAX
        };

        Ok(())
    }

    fn read_kuki_chunk<R: Read>(&mut self, reader: &mut R, size: u64) -> VlcResult<()> {
        if size > isize::MAX as u64 {
            return Err(VlcError::Generic("magic cookie chunk too big".into()));
        }
        let len = size as usize;
        let mut buf = vec![0u8; len];
        if len > 0 {
            reader
                .read_exact(&mut buf)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        }

        if self.fmt.codec == VLC_CODEC_ALAC {
            let (extra, unknown) = normalize_alac_cookie(&buf);
            if unknown {
                self.warnings.push(
                    "unknown ALAC magic cookie; passing raw cookie to decoder".into(),
                );
            }
            self.fmt.extra = extra;
        } else if self.fmt.codec == VLC_CODEC_MP4A {
            let (extra, fallback) = extract_aac_cookie(&buf);
            if fallback {
                self.warnings.push(
                    "error parsing AAC cookie; passing raw cookie to decoder".into(),
                );
            }
            self.fmt.extra = extra;
        } else if self.fmt.codec.0 != 0 {
            self.fmt.extra = buf;
        }

        Ok(())
    }

    fn read_data_chunk(&mut self, payload_start: u64, size: u64) -> VlcResult<()> {
        if size < 4 {
            return Err(VlcError::Generic("'data' chunk smaller than 4 bytes".into()));
        }
        self.data_offset = payload_start.saturating_add(4);
        self.data_size = if size == KCHUNK_SIZE_EOF {
            KCHUNK_SIZE_EOF
        } else {
            size - 4
        };
        Ok(())
    }

    fn read_pakt_chunk<R: Read>(&mut self, reader: &mut R, payload_start: u64) -> VlcResult<()> {
        let mut buf = [0u8; 24];
        reader
            .read_exact(&mut buf)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        self.packet_table.num_packets = read_be_int64_to_u64(&buf[0..8])?;
        self.packet_table.num_valid_frames = read_be_int64_to_u64(&buf[8..16])?;
        self.packet_table.num_priming_frames = read_be_int32_to_u32(&buf[16..20])?;
        self.packet_table.num_remainder_frames = read_be_int32_to_u32(&buf[20..24])?;
        self.packet_table.descriptions_start = payload_start.saturating_add(24);
        Ok(())
    }

    /// Reads one packet description at `desc_offset` and adds it to `span` (`FrameSpanAddDescription`).
    pub fn frame_span_add_description<R: Read + Seek>(
        &self,
        reader: &mut R,
        desc_offset: u64,
        span: &mut FrameSpan,
    ) -> VlcResult<()> {
        if self.fmt.audio.bytes_per_frame != 0 && self.fmt.audio.frame_length != 0 {
            span.bytes = span
                .bytes
                .saturating_add(u64::from(self.fmt.audio.bytes_per_frame));
            span.samples = span
                .samples
                .saturating_add(u64::from(self.fmt.audio.frame_length));
            span.frames = span.frames.saturating_add(1);
            return Ok(());
        }

        let pos = self
            .packet_table
            .descriptions_start
            .checked_add(desc_offset)
            .ok_or_else(|| VlcError::Generic("packet description offset overflow".into()))?;
        reader
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;

        // Peek up to 20 bytes (two 64-bit varints at max 10 bytes each).
        let mut peek = [0u8; 20];
        let mut peek_len = 0usize;
        while peek_len < peek.len() {
            match reader.read(&mut peek[peek_len..]) {
                Ok(0) => break,
                Ok(n) => peek_len += n,
                Err(e) => return Err(VlcError::Io(e.to_string())),
            }
        }

        let mut desc_size: u32 = 0;

        if self.fmt.audio.bytes_per_frame != 0 {
            span.bytes = span
                .bytes
                .saturating_add(u64::from(self.fmt.audio.bytes_per_frame));
        } else {
            let (pkt_bytes, int_len) = parse_var_len_integer(&peek[..peek_len])?;
            desc_size += int_len;
            span.bytes = span.bytes.saturating_add(pkt_bytes);
        }

        if self.fmt.audio.frame_length != 0 {
            span.samples = span
                .samples
                .saturating_add(u64::from(self.fmt.audio.frame_length));
        } else {
            let used = desc_size as usize;
            if used >= peek_len {
                return Err(VlcError::Generic(
                    "truncated packet description sample count".into(),
                ));
            }
            let (num_samples, int_len) = parse_var_len_integer(&peek[used..peek_len])?;
            desc_size += int_len;
            span.samples = span.samples.saturating_add(num_samples);
        }

        span.desc_bytes = span.desc_bytes.saturating_add(u64::from(desc_size));
        span.frames = span.frames.saturating_add(1);
        Ok(())
    }

    /// Computes the frame span closest to `target_sample` (`SetSpanWithSample`).
    pub fn set_span_with_sample<R: Read + Seek>(
        &self,
        reader: &mut R,
        target_sample: u64,
    ) -> VlcResult<FrameSpan> {
        let num_frames = self.total_num_frames(reader);

        if !self.needs_packet_table() {
            let frame_len = u64::from(self.fmt.audio.frame_length);
            let mut frame = target_sample / frame_len;
            let remaining = target_sample - frame * frame_len;
            if remaining > frame_len / 2 {
                frame = frame.saturating_add(1);
            }
            if frame > num_frames {
                frame = num_frames;
            }
            return Ok(FrameSpan {
                frames: frame,
                samples: frame.saturating_mul(frame_len),
                bytes: frame.saturating_mul(u64::from(self.fmt.audio.bytes_per_frame)),
                desc_bytes: 0,
            });
        }

        let mut span = FrameSpan::default();
        while span.samples < target_sample && span.frames < num_frames {
            let prev_span = span;
            self.frame_span_add_description(reader, span.desc_bytes, &mut span)?;

            if span.samples >= target_sample {
                let this_samples = span.samples - prev_span.samples;
                if target_sample - prev_span.samples < this_samples / 2 {
                    span = prev_span;
                }
                break;
            }
        }

        Ok(span)
    }

    /// Demuxes the next audio chunk (~50 ms target for PCM or up to `max_frames` packets) (`Demux`).
    pub fn demux<R: Read + Seek>(
        &mut self,
        reader: &mut R,
    ) -> VlcResult<(DemuxStatus, Option<VlcFrame>)> {
        if self.data_size != KCHUNK_SIZE_EOF && self.position.bytes >= self.data_size {
            return Ok((DemuxStatus::Eof, None));
        }

        let mut advance = FrameSpan::default();
        let req_samples = (u64::from(self.fmt.audio.rate) / 20).max(1);

        if !self.needs_packet_table() {
            let frame_len = u64::from(self.fmt.audio.frame_length);
            let bpf = u64::from(self.fmt.audio.bytes_per_frame);
            let mut req_frames = (req_samples + (frame_len - 1)) / frame_len;

            if self.data_size != KCHUNK_SIZE_EOF
                && self
                    .position
                    .bytes
                    .saturating_add(req_frames.saturating_mul(bpf))
                    > self.data_size
            {
                let consumed = self.position.frames.saturating_mul(bpf);
                req_frames = self.data_size.saturating_sub(consumed) / bpf;
            }

            advance.frames = req_frames;
            advance.samples = req_frames.saturating_mul(frame_len);
            advance.bytes = bpf.saturating_mul(req_frames);
        } else {
            let max_frames = if self.packet_table.num_packets > self.position.frames {
                self.packet_table.num_packets - self.position.frames
            } else {
                1
            }
            .min(u64::from(self.max_frames));

            loop {
                let desc_off = self.position.desc_bytes.saturating_add(advance.desc_bytes);
                if self
                    .frame_span_add_description(reader, desc_off, &mut advance)
                    .is_err()
                {
                    break;
                }
                if req_samples <= advance.samples || advance.frames >= max_frames {
                    break;
                }
            }
        }

        if advance.frames == 0 {
            return Err(VlcError::Generic("unexpected end of file".into()));
        }

        let data_pos = self
            .data_offset
            .checked_add(self.position.bytes)
            .ok_or_else(|| VlcError::Generic("data seek overflow".into()))?;
        if reader.seek(SeekFrom::Start(data_pos)).is_err() {
            if self.data_size == KCHUNK_SIZE_EOF {
                return Ok((DemuxStatus::Eof, None));
            }
            return Err(VlcError::Generic("cannot seek data".into()));
        }

        let read_len = usize::try_from(advance.bytes)
            .map_err(|_| VlcError::Generic("packet size exceeds platform usize".into()))?;
        let mut payload = vec![0u8; read_len];
        let mut filled = 0usize;
        while filled < read_len {
            match reader.read(&mut payload[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) => return Err(VlcError::Io(e.to_string())),
            }
        }
        if filled == 0 && read_len > 0 {
            if self.data_size == KCHUNK_SIZE_EOF {
                return Ok((DemuxStatus::Eof, None));
            }
            return Err(VlcError::Generic("cannot read data".into()));
        }
        payload.truncate(filled);

        let pts = self.position.get_time(self.fmt.audio.rate);
        let mut frame = VlcFrame::new(payload);
        frame.dts = pts;
        frame.pts = pts;
        frame.nb_samples = u32::try_from(advance.samples).unwrap_or(u32::MAX);

        self.position.add_span(&advance);
        self.last_pcr = pts;

        Ok((DemuxStatus::Success, Some(frame)))
    }

    /// Executes a demuxer control query (`Control`).
    pub fn control<R: Read + Seek>(
        &mut self,
        reader: &mut R,
        query: DemuxControl,
    ) -> VlcResult<DemuxControlResult> {
        let num_samples = self.total_num_samples(reader);

        match query {
            DemuxControl::CanSeek => Ok(DemuxControlResult::Bool(true)),
            DemuxControl::GetLength => Ok(DemuxControlResult::Tick(vlc_tick_from_samples(
                num_samples,
                self.fmt.audio.rate,
            ))),
            DemuxControl::GetTime => Ok(DemuxControlResult::Tick(vlc_tick_from_samples(
                self.position.samples,
                self.fmt.audio.rate,
            ))),
            DemuxControl::GetPosition => {
                let pos = if num_samples > 0 {
                    self.position.samples as f64 / num_samples as f64
                } else {
                    0.0
                };
                Ok(DemuxControlResult::Position(pos))
            }
            DemuxControl::SetPosition(f) => {
                if !f.is_finite() || f < 0.0 {
                    return Err(VlcError::InvalidArg("invalid seek position".into()));
                }
                let clamped = f.min(1.0);
                let target_sample = (clamped * num_samples as f64) as u64;
                let span = self.set_span_with_sample(reader, target_sample)?;
                self.position = span;
                Ok(DemuxControlResult::Unit)
            }
            DemuxControl::SetTime(t) => {
                let target_sample = samples_from_vlc_tick(t, self.fmt.audio.rate);
                let span = self.set_span_with_sample(reader, target_sample)?;
                self.position = span;
                Ok(DemuxControlResult::Unit)
            }
            DemuxControl::CanPause | DemuxControl::CanControlPace => {
                Ok(DemuxControlResult::Bool(true))
            }
            DemuxControl::GetPtsDelay => Ok(DemuxControlResult::Tick(DEFAULT_PTS_DELAY)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn push_chunk(out: &mut Vec<u8>, tag: &[u8; 4], size: u64, payload: &[u8]) {
        out.extend_from_slice(tag);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(payload);
    }

    #[test]
    fn test_parse_var_len_integer() {
        assert_eq!(parse_var_len_integer(&[0x42]).unwrap(), (0x42, 1));
        assert_eq!(parse_var_len_integer(&[0x81, 0x00]).unwrap(), (128, 2));
        assert_eq!(
            parse_var_len_integer(&[0x82, 0x80, 0x01]).unwrap(),
            ((2 << 14) | 1, 3)
        );
        assert!(parse_var_len_integer(&[0x80]).is_err());
        // 9 continuation bytes -> overflows u64 on 10th shift
        let overflow = [0xffu8; 10];
        assert!(parse_var_len_integer(&overflow).is_err());
    }

    #[test]
    fn test_pcm_caf_open_demux_and_seek() {
        let mut caf = Vec::new();
        caf.extend_from_slice(&CAF_MAGIC);
        caf.extend_from_slice(&CAF_VERSION.to_be_bytes());
        caf.extend_from_slice(&CAF_FLAGS.to_be_bytes());

        // 'desc': 48000 Hz, 'lpcm', flags=0 (signed BE integer), 4 bytes/pkt, 1 frame/pkt, 2 ch, 16 bits
        let mut desc = Vec::new();
        desc.extend_from_slice(&48_000.0f64.to_be_bytes());
        desc.extend_from_slice(b"lpcm");
        desc.extend_from_slice(&0u32.to_be_bytes());
        desc.extend_from_slice(&4u32.to_be_bytes());
        desc.extend_from_slice(&1u32.to_be_bytes());
        desc.extend_from_slice(&2u32.to_be_bytes());
        desc.extend_from_slice(&16u32.to_be_bytes());
        push_chunk(&mut caf, b"desc", desc.len() as u64, &desc);

        // 'data': 4-byte edit count + 4800 frames (100 ms at 48 kHz => 19200 bytes)
        let mut data = Vec::new();
        data.extend_from_slice(&0u32.to_be_bytes());
        data.extend(std::iter::repeat_n(0x5au8, 4800 * 4));
        push_chunk(&mut caf, b"data", data.len() as u64, &data);

        let mut cursor = Cursor::new(caf);
        let mut demuxer = CafDemuxer::open(&mut cursor).unwrap();
        assert_eq!(demuxer.fmt.codec, VLC_CODEC_S16B);
        assert_eq!(demuxer.fmt.audio.rate, 48_000);
        assert_eq!(demuxer.fmt.audio.channels, 2);
        assert!(!demuxer.needs_packet_table());

        // Length should be 100 ms (100_000 ticks)
        assert_eq!(
            demuxer.control(&mut cursor, DemuxControl::GetLength).unwrap(),
            DemuxControlResult::Tick(vlc_tick_from_ms(100))
        );

        // First demux reads 50 ms = 2400 frames = 9600 bytes
        let (st1, f1) = demuxer.demux(&mut cursor).unwrap();
        assert_eq!(st1, DemuxStatus::Success);
        let f1 = f1.unwrap();
        assert_eq!(f1.data.len(), 2400 * 4);
        assert_eq!(f1.pts, VLC_TICK_0);
        assert_eq!(f1.nb_samples, 2400);

        // Second demux reads remaining 50 ms, third returns EOF
        let (st2, f2) = demuxer.demux(&mut cursor).unwrap();
        assert_eq!(st2, DemuxStatus::Success);
        assert_eq!(f2.unwrap().pts, vlc_tick_from_ms(50) + VLC_TICK_0);

        let (st3, f3) = demuxer.demux(&mut cursor).unwrap();
        assert_eq!(st3, DemuxStatus::Eof);
        assert!(f3.is_none());

        // Seek back to 50% (sample 2400)
        demuxer
            .control(&mut cursor, DemuxControl::SetPosition(0.5))
            .unwrap();
        assert_eq!(
            demuxer.control(&mut cursor, DemuxControl::GetTime).unwrap(),
            DemuxControlResult::Tick(vlc_tick_from_ms(50))
        );
    }

    #[test]
    fn test_aac_cookie_and_pakt_demux() {
        let mut caf = Vec::new();
        caf.extend_from_slice(&CAF_MAGIC);
        caf.extend_from_slice(&CAF_VERSION.to_be_bytes());
        caf.extend_from_slice(&CAF_FLAGS.to_be_bytes());

        // 'desc': 44100 Hz, 'aac ', flags=2 (LC), variable bytes/pkt (0), 1024 frames/pkt, 2 ch, 0 bpc
        let mut desc = Vec::new();
        desc.extend_from_slice(&44_100.0f64.to_be_bytes());
        desc.extend_from_slice(b"aac ");
        desc.extend_from_slice(&2u32.to_be_bytes());
        desc.extend_from_slice(&0u32.to_be_bytes());
        desc.extend_from_slice(&1024u32.to_be_bytes());
        desc.extend_from_slice(&2u32.to_be_bytes());
        desc.extend_from_slice(&0u32.to_be_bytes());
        push_chunk(&mut caf, b"desc", desc.len() as u64, &desc);

        // 'kuki': minimal ESDS wrapping 2-byte AudioSpecificConfig [0x12, 0x10]
        let esds = [
            0x03, 0x19, // ES_DescrTag, len
            0x00, 0x01, 0x00, // ES_ID, flags=0
            0x04, 0x11, // DecoderConfigDescrTag, len
            0x40, 0x15, 0x00, 0x00, 0x00, // objectType, streamType, bufferSizeDB
            0x00, 0x01, 0xf4, 0x00, // maxBitrate
            0x00, 0x01, 0xf4, 0x00, // avgBitrate
            0x05, 0x02, 0x12, 0x10, // DecoderSpecificInfoTag, len=2, ASC
        ];
        push_chunk(&mut caf, b"kuki", esds.len() as u64, &esds);

        // 'pakt': 2 packets, 2048 valid frames, sizes [5, 7]
        let mut pakt = Vec::new();
        pakt.extend_from_slice(&2i64.to_be_bytes());
        pakt.extend_from_slice(&2048i64.to_be_bytes());
        pakt.extend_from_slice(&0i32.to_be_bytes());
        pakt.extend_from_slice(&0i32.to_be_bytes());
        pakt.extend_from_slice(&[5u8, 7u8]);
        push_chunk(&mut caf, b"pakt", pakt.len() as u64, &pakt);

        // 'data': EOF-sized (-1)
        let mut data = Vec::new();
        data.extend_from_slice(&0u32.to_be_bytes());
        data.extend_from_slice(&[1, 2, 3, 4, 5, 10, 11, 12, 13, 14, 15, 16]);
        push_chunk(&mut caf, b"data", KCHUNK_SIZE_EOF, &data);

        let mut cursor = Cursor::new(caf);
        let mut demuxer = CafDemuxer::open(&mut cursor).unwrap();
        assert_eq!(demuxer.fmt.codec, VLC_CODEC_MP4A);
        assert_eq!(demuxer.fmt.extra, vec![0x12, 0x10]);
        assert!(demuxer.needs_packet_table());
        assert_eq!(demuxer.data_size, KCHUNK_SIZE_EOF);

        // 50ms at 44100 Hz = 2205 samples > 2048 total => one demux consumes both packets (12 bytes)
        let (st, frame) = demuxer.demux(&mut cursor).unwrap();
        assert_eq!(st, DemuxStatus::Success);
        let frame = frame.unwrap();
        assert_eq!(frame.data, vec![1, 2, 3, 4, 5, 10, 11, 12, 13, 14, 15, 16]);
        assert_eq!(frame.nb_samples, 2048);

        // Seek to sample 1024 -> frame 1
        demuxer
            .control(&mut cursor, DemuxControl::SetTime(vlc_tick_from_samples(1024, 44_100)))
            .unwrap();
        assert_eq!(demuxer.position.frames, 1);
        assert_eq!(demuxer.position.bytes, 5);
    }

    #[test]
    fn test_alac_cookie_and_next_chunk_validation() {
        let modern = [0xabu8; 24];
        let (upgraded, unknown) = normalize_alac_cookie(&modern);
        assert!(!unknown);
        assert_eq!(upgraded.len(), 36);
        assert_eq!(&upgraded[0..4], &36u32.to_be_bytes());
        assert_eq!(&upgraded[4..8], b"alac");
        assert_eq!(&upgraded[8..12], &0u32.to_be_bytes());
        assert_eq!(&upgraded[12..36], &modern);

        // Negative size on non-'data' chunk must fail
        let mut bad = Vec::new();
        bad.extend_from_slice(b"free");
        bad.extend_from_slice(&(-2i64).to_be_bytes());
        assert!(next_chunk(&mut Cursor::new(bad)).is_err());

        // -1 size on 'data' chunk maps to KCHUNK_SIZE_EOF
        let mut eof_data = Vec::new();
        eof_data.extend_from_slice(b"data");
        eof_data.extend_from_slice(&KCHUNK_SIZE_EOF.to_be_bytes());
        assert_eq!(
            next_chunk(&mut Cursor::new(eof_data)).unwrap(),
            (FOURCC_DATA, KCHUNK_SIZE_EOF)
        );
    }
}
