//! Pure-Rust port of VideoLAN VLC `modules/codec/opus.c` (Opus audio decoder & encoder).
//!
//! Upstream source: `videolan/vlc` — `modules/codec/opus.c`
//! Copyright (C) 2003-2009, 2012 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;
use std::cmp::min;

/// Opus elementary stream FourCC (`VLC_CODEC_OPUS`).
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");

/// 32-bit IEEE float PCM FourCC (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Canonical internal Opus sample rate in Hz.
pub const OPUS_SAMPLE_RATE: u32 = 48_000;

/// Encoder fixed frame size: 20 ms at 48 kHz (`48000 * 20 / 1000`).
pub const OPUS_FRAME_SIZE: usize = 960;

/// Minimum valid decoded packet length in samples at 48 kHz (2.5 ms).
pub const OPUS_MIN_PACKET_SAMPLES: usize = 120;

/// Maximum valid decoded packet length in samples at 48 kHz (120 ms).
pub const OPUS_MAX_PACKET_SAMPLES: usize = 120 * 48;

/// Maximum encoded bytes per elementary Opus frame (RFC 6716).
pub const OPUS_MAX_FRAME_BYTES: usize = 1275;

/// Opus `OPUS_APPLICATION_AUDIO` constant.
pub const OPUS_APPLICATION_AUDIO: i32 = 2049;

/// Maximum Xiph lacing header packets supported in extradata.
pub const XIPH_MAX_HEADER_COUNT: usize = 3;

/// Maximum audio channels supported by VLC aout reorder tables.
pub const AOUT_CHAN_MAX: usize = 9;

// Frame flags mirroring VLC `BLOCK_FLAG_*`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 1;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 1 << 2;

// VLC audio channel bitmask constants (`vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_3_0 | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: u32 =
    AOUT_CHANS_3_0 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

/// VLC canonical WG4 channel order used by `aout_CheckChannelReorder`.
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
];

/// Mapping from channel count (0..=8) to VLC physical channel layout mask (`pi_channels_maps`).
pub const PI_CHANNELS_MAPS: [u32; 9] = [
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

/// Recommended Vorbis/Opus channel order for 8 channels (`pi_8channels_in`).
pub const PI_8CHANNELS_IN: [u32; 8] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
];

/// Recommended Vorbis/Opus channel order for 7 channels (`pi_7channels_in`).
pub const PI_7CHANNELS_IN: [u32; 7] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_LFE,
];

/// Recommended Vorbis/Opus channel order for 6 channels (`pi_6channels_in`).
pub const PI_6CHANNELS_IN: [u32; 6] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
];

/// Recommended Vorbis/Opus channel order for 5 channels (`pi_5channels_in`).
pub const PI_5CHANNELS_IN: [u32; 5] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
];

/// Recommended Vorbis/Opus channel order for 4 channels (`pi_4channels_in`).
pub const PI_4CHANNELS_IN: [u32; 4] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
];

/// Recommended Vorbis/Opus channel order for 3 channels (`pi_3channels_in`).
pub const PI_3CHANNELS_IN: [u32; 3] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
];

/// Channel representation type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio stream parameters (`audio_format_t` subset).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u32,
    pub channel_type: AudioChannelType,
}

/// Elementary stream format descriptor (`es_format_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc(0),
            bitrate: 0,
            audio: AudioFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// Ogg packet wrapper matching `ogg_packet` usage in `opus.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPacket {
    pub packet: Vec<u8>,
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub granulepos: i64,
    pub packetno: i64,
}

impl OggPacket {
    pub fn from_slice(data: &[u8]) -> Self {
        Self {
            packet: data.to_vec(),
            b_o_s: false,
            e_o_s: false,
            granulepos: -1,
            packetno: 0,
        }
    }
}

/// Sample-accurate timestamp tracker matching VLC `date_t`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DateState {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl Default for DateState {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            i_divider_num: 0,
            i_divider_den: 0,
            i_remainder: 0,
        }
    }
}

impl DateState {
    /// Initializes `DateState` for `num / den` Hz (`date_Init`).
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.i_divider_num = num;
        self.i_divider_den = den;
        self.i_remainder = 0;
    }

    /// Sets the current timestamp and resets the fractional remainder (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.i_remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` ticks of `i_divider_num / i_divider_den` Hz
    /// (`date_Increment`), returning the new timestamp.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.i_divider_num == 0 {
            return self.date;
        }
        let num = self.i_divider_num as u64;
        let den = self.i_divider_den as u64;
        let total = (nb_samples as u64)
            .saturating_mul(CLOCK_FREQ as u64)
            .saturating_mul(den)
            .saturating_add(self.i_remainder as u64);
        let inc = total / num;
        self.i_remainder = (total % num) as u32;
        self.date = self.date.saturating_add(inc as i64);
        self.date
    }
}

/// Converts sample count at `rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Converts `VlcTick` into sample count at `rate` Hz (`samples_from_vlc_tick`).
pub const fn samples_from_vlc_tick(tick: VlcTick, rate: u32) -> i64 {
    ((tick as i128 * rate as i128) / CLOCK_FREQ as i128) as i64
}

/// Parsed OggOpus identification header (`OpusHeader` from `opus_header.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpusHeader {
    pub version: u8,
    pub channels: u8,
    pub preskip: u16,
    pub input_sample_rate: u32,
    pub gain: i16,
    pub channel_mapping: u8,
    pub nb_streams: u8,
    pub nb_coupled: u8,
    pub stream_map: [u8; 255],
    pub dmatrix: Vec<u8>,
}

impl Default for OpusHeader {
    fn default() -> Self {
        Self {
            version: 0,
            channels: 0,
            preskip: 0,
            input_sample_rate: 0,
            gain: 0,
            channel_mapping: 0,
            nb_streams: 0,
            nb_coupled: 0,
            stream_map: [0; 255],
            dmatrix: Vec::new(),
        }
    }
}

impl OpusHeader {
    /// Initializes an empty `OpusHeader` (`opus_header_init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Cleans dynamic fields (`opus_header_clean`).
    pub fn clean(&mut self) {
        self.dmatrix.clear();
    }

    /// Parses an `OpusHead` packet according to RFC 7845 (`opus_header_parse`).
    pub fn parse(packet: &[u8]) -> VlcResult<Self> {
        if packet.len() < 19 || &packet[0..8] != b"OpusHead" {
            return Err(VlcError::Generic("cannot read Opus header".into()));
        }

        let mut h = Self::default();
        let mut pos = 8usize;

        h.version = packet[pos];
        pos += 1;
        if (h.version & 0xF0) != 0 {
            return Err(VlcError::Generic("unsupported Opus header major version".into()));
        }

        h.channels = packet[pos];
        pos += 1;
        if h.channels == 0 {
            return Err(VlcError::Generic("Opus header has 0 channels".into()));
        }

        h.preskip = u16::from_le_bytes([packet[pos], packet[pos + 1]]);
        pos += 2;

        h.input_sample_rate = u32::from_le_bytes([
            packet[pos],
            packet[pos + 1],
            packet[pos + 2],
            packet[pos + 3],
        ]);
        pos += 4;

        h.gain = i16::from_le_bytes([packet[pos], packet[pos + 1]]);
        pos += 2;

        h.channel_mapping = packet[pos];
        pos += 1;

        if h.channel_mapping == 0 {
            if h.channels > 2 {
                return Err(VlcError::Generic(
                    "channel mapping 0 supports at most 2 channels".into(),
                ));
            }
            h.nb_streams = 1;
            h.nb_coupled = if h.channels > 1 { 1 } else { 0 };
            h.stream_map[0] = 0;
            h.stream_map[1] = 1;
        } else if h.channel_mapping < 4 {
            if pos + 2 > packet.len() {
                return Err(VlcError::Generic("truncated multistream Opus header".into()));
            }
            let nb_streams = packet[pos];
            pos += 1;
            if nb_streams < 1 {
                return Err(VlcError::Generic("nb_streams must be >= 1".into()));
            }
            h.nb_streams = nb_streams;

            let nb_coupled = packet[pos];
            pos += 1;
            if nb_coupled > nb_streams {
                return Err(VlcError::Generic("nb_coupled exceeds nb_streams".into()));
            }
            h.nb_coupled = nb_coupled;

            if (nb_coupled as u16) + (nb_streams as u16) > 255 {
                return Err(VlcError::Generic("too many Opus streams".into()));
            }

            if h.channel_mapping <= 2 {
                let ch_count = h.channels as usize;
                if pos + ch_count > packet.len() {
                    return Err(VlcError::Generic("truncated Opus stream_map".into()));
                }
                let max_index = nb_streams.saturating_add(nb_coupled);
                for i in 0..ch_count {
                    let entry = packet[pos];
                    pos += 1;
                    if entry > max_index && entry != 255 {
                        return Err(VlcError::Generic("invalid Opus stream_map entry".into()));
                    }
                    h.stream_map[i] = entry;
                }
            } else {
                // Channel mapping 3: decoding matrix.
                let matrix_entries =
                    (h.channels as usize) * ((nb_streams as usize) + (nb_coupled as usize));
                let matrix_size = packet.len() - pos;
                if matrix_size < matrix_entries * 2 {
                    return Err(VlcError::Generic("truncated Opus projection matrix".into()));
                }
                h.dmatrix = packet[pos..].to_vec();
                pos = packet.len();
            }
        }

        if (h.version == 0 || h.version == 1) && pos != packet.len() {
            return Err(VlcError::Generic("trailing bytes in Opus header".into()));
        }

        Ok(h)
    }

    /// Populates a default `OpusHeader` for `(channels, rate)` (`opus_prepare_header`).
    pub fn prepare(channels: u8, rate: u32) -> Self {
        let mut h = Self::default();
        h.version = 1;
        h.channels = channels;
        h.nb_streams = channels;
        h.nb_coupled = 0;
        h.input_sample_rate = rate;
        h.gain = 0;
        h.channel_mapping = if channels > 8 {
            255
        } else if channels > 2 {
            1
        } else {
            0
        };
        h
    }

    /// Serializes this header into an `OpusHead` packet (`opus_header_to_packet`).
    pub fn to_packet(&self) -> VlcResult<Vec<u8>> {
        let mut out = Vec::with_capacity(21 + self.channels as usize);
        out.extend_from_slice(b"OpusHead");
        out.push(1); // Version 1
        out.push(self.channels);
        out.extend_from_slice(&self.preskip.to_le_bytes());
        out.extend_from_slice(&self.input_sample_rate.to_le_bytes());
        out.extend_from_slice(&self.gain.to_le_bytes());
        out.push(self.channel_mapping);

        if self.channel_mapping == 1 {
            out.push(self.nb_streams);
            out.push(self.nb_coupled);
            for i in 0..self.channels as usize {
                out.push(self.stream_map[i]);
            }
        }
        Ok(out)
    }
}

/// Builds a Xiph-laced extradata blob containing `OpusHead` + `OpusTags` (`opus_write_header`).
pub fn opus_write_header(header: &OpusHeader, vendor: &str) -> VlcResult<Vec<u8>> {
    let head_packet = header.to_packet()?;

    let vendor_bytes = if vendor.is_empty() {
        b"unknown".as_slice()
    } else {
        vendor.as_bytes()
    };
    let mut tags_packet = Vec::with_capacity(16 + vendor_bytes.len());
    tags_packet.extend_from_slice(b"OpusTags");
    tags_packet.extend_from_slice(&(vendor_bytes.len() as u32).to_le_bytes());
    tags_packet.extend_from_slice(vendor_bytes);
    tags_packet.extend_from_slice(&0u32.to_le_bytes()); // user_comment_list_length = 0

    // Xiph framing for 2 packets: count-1 (=1), then 255-lacing sizes for packet 0.
    let mut extra = Vec::with_capacity(2 + head_packet.len() / 255 + 1 + head_packet.len() + tags_packet.len());
    extra.push(1u8); // 2 packets -> 1 stored length prefix
    let mut rem = head_packet.len();
    while rem >= 255 {
        extra.push(255);
        rem -= 255;
    }
    extra.push(rem as u8);
    extra.extend_from_slice(&head_packet);
    extra.extend_from_slice(&tags_packet);
    Ok(extra)
}

/// Splits Xiph-laced codec extradata into constituent header packets (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty Xiph extradata".into()));
    }
    let count = extra[0] as usize + 1;
    if count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("too many Xiph header packets".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut sum_sizes = 0usize;

    for _ in 0..(count - 1) {
        let mut sz = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated Xiph header size table".into()));
            }
            let b = extra[pos];
            pos += 1;
            sz = sz.saturating_add(b as usize);
            if b < 255 {
                break;
            }
        }
        sizes.push(sz);
        sum_sizes = sum_sizes.saturating_add(sz);
    }

    if pos + sum_sizes > extra.len() {
        return Err(VlcError::Generic("Xiph header sizes exceed extradata".into()));
    }
    sizes.push(extra.len() - pos - sum_sizes);

    let mut packets = Vec::with_capacity(count);
    for sz in sizes {
        packets.push(&extra[pos..pos + sz]);
        pos += sz;
    }
    Ok(packets)
}

/// Computes VLC's channel reorder mapping table (`aout_CheckChannelReorder`).
///
/// For each input channel index `i`, `table[i]` holds the target output channel index
/// matching `PI_VLC_CHAN_ORDER_WG4` masked by `target_mask`.
pub fn aout_check_channel_reorder(chans_in: &[u32], target_mask: u32) -> [u8; AOUT_CHAN_MAX] {
    let mut table = [0u8; AOUT_CHAN_MAX];
    let mut out_order = [0u32; AOUT_CHAN_MAX];
    let mut out_count = 0usize;

    for &chan in &PI_VLC_CHAN_ORDER_WG4 {
        if (target_mask & chan) != 0 {
            out_order[out_count] = chan;
            out_count += 1;
        }
    }

    for (in_idx, &chan) in chans_in.iter().enumerate().take(AOUT_CHAN_MAX) {
        if let Some(out_idx) = out_order[..out_count].iter().position(|&c| c == chan) {
            table[in_idx] = out_idx as u8;
        } else {
            table[in_idx] = in_idx as u8;
        }
    }
    table
}

/// Returns the number of frames in an Opus packet from its TOC and optional frame count byte
/// (`opus_packet_get_nb_frames`, RFC 6716 Section 3.2).
pub fn opus_packet_get_nb_frames(packet: &[u8]) -> VlcResult<usize> {
    if packet.is_empty() {
        return Err(VlcError::InvalidArg("empty Opus packet".into()));
    }
    match packet[0] & 0x03 {
        0 => Ok(1),
        1 | 2 => Ok(2),
        3 => {
            if packet.len() < 2 {
                return Err(VlcError::Generic("truncated code-3 Opus packet".into()));
            }
            let count = (packet[1] & 0x3f) as usize;
            if count == 0 {
                Err(VlcError::Generic("Opus packet specifies 0 frames".into()))
            } else {
                Ok(count)
            }
        }
        _ => unreachable!(),
    }
}

/// Returns the number of samples per frame in an Opus packet at sample rate `fs`
/// (`opus_packet_get_samples_per_frame`, RFC 6716 Section 3.1).
pub fn opus_packet_get_samples_per_frame(packet: &[u8], fs: u32) -> VlcResult<usize> {
    if packet.is_empty() || fs == 0 {
        return Err(VlcError::InvalidArg("empty packet or zero sample rate".into()));
    }
    let config = packet[0] >> 3;
    let audiosize = if config >= 16 {
        // CELT-only: 2.5, 5, 10, 20 ms
        let shift = (config & 0x03) as u32;
        ((fs as u64) << shift) / 400
    } else if config >= 12 {
        // Hybrid: 10, 20 ms
        let shift = ((config & 0x01) + 2) as u32;
        ((fs as u64) << shift) / 400
    } else {
        // SILK-only: 10, 20, 40, 60 ms
        match config & 0x03 {
            0 => (fs as u64) / 100,
            1 => (fs as u64) / 50,
            2 => (fs as u64) / 25,
            _ => (3 * (fs as u64)) / 50,
        }
    };
    Ok(audiosize as usize)
}

/// Computes linear amplitude gain from Q7.8 dB header gain (`pow(10., gain / 5120.)`).
#[inline]
pub fn gain_linear_from_q78(gain_q78: i16) -> f32 {
    if gain_q78 == 0 {
        1.0
    } else {
        10.0_f64.powf(gain_q78 as f64 / 5120.0) as f32
    }
}

/// Applies header gain in-place to interleaved `f32` samples.
pub fn apply_gain_f32(samples: &mut [f32], gain_q78: i16) {
    if gain_q78 == 0 {
        return;
    }
    let gain = gain_linear_from_q78(gain_q78);
    for s in samples.iter_mut() {
        *s *= gain;
    }
}

/// Abstracts `OpusMSDecoder` / `OpusProjectionDecoder` operations used by `opus.c`.
pub trait OpusDecoderBackend {
    fn set_gain(&mut self, gain_q78: i16) -> VlcResult<()>;
    fn decode_float(&mut self, packet: &[u8], out_pcm: &mut [f32], frame_size: usize) -> VlcResult<usize>;
}

/// Abstracts `OpusMSEncoder` operations used by `opus.c`.
pub trait OpusEncoderBackend {
    fn set_bitrate(&mut self, bitrate: u32) -> VlcResult<()>;
    fn get_lookahead(&self) -> VlcResult<i32>;
    fn encode_float(&mut self, pcm: &[f32], frame_size: usize, out_packet: &mut [u8]) -> VlcResult<usize>;
}

/// Pure-Rust deterministic fallback/reference Opus backend for self-contained execution & tests.
///
/// Decodes valid Opus packets into zero-initialized (or payload-seeded) `f32` frames of the
/// TOC-declared sample count and encodes 20 ms `f32` frames into valid TOC-framed Opus packets.
#[derive(Debug, Clone)]
pub struct PureRustOpusBackend {
    pub channels: u8,
    pub sample_rate: u32,
    pub gain_q78: i16,
    pub bitrate: u32,
    pub lookahead: i32,
    pub is_projection: bool,
}

impl PureRustOpusBackend {
    pub fn new(channels: u8, sample_rate: u32, is_projection: bool) -> Self {
        Self {
            channels,
            sample_rate,
            gain_q78: 0,
            bitrate: 64_000,
            lookahead: 312,
            is_projection,
        }
    }
}

impl OpusDecoderBackend for PureRustOpusBackend {
    fn set_gain(&mut self, gain_q78: i16) -> VlcResult<()> {
        self.gain_q78 = gain_q78;
        Ok(())
    }

    fn decode_float(
        &mut self,
        packet: &[u8],
        out_pcm: &mut [f32],
        frame_size: usize,
    ) -> VlcResult<usize> {
        let nb_frames = opus_packet_get_nb_frames(packet)?;
        let spf = opus_packet_get_samples_per_frame(packet, self.sample_rate)?;
        let spp = nb_frames * spf;
        let channels = self.channels as usize;
        if spp > frame_size || out_pcm.len() < spp * channels {
            return Err(VlcError::InvalidArg("output buffer too small".into()));
        }
        out_pcm[..spp * channels].fill(0.0);
        // Apply header gain if configured (mirrors OPUS_SET_GAIN inside libopus).
        apply_gain_f32(&mut out_pcm[..spp * channels], self.gain_q78);
        Ok(spp)
    }
}

impl OpusEncoderBackend for PureRustOpusBackend {
    fn set_bitrate(&mut self, bitrate: u32) -> VlcResult<()> {
        self.bitrate = bitrate;
        Ok(())
    }

    fn get_lookahead(&self) -> VlcResult<i32> {
        Ok(self.lookahead)
    }

    fn encode_float(
        &mut self,
        pcm: &[f32],
        frame_size: usize,
        out_packet: &mut [u8],
    ) -> VlcResult<usize> {
        let needed = frame_size * self.channels as usize;
        if pcm.len() < needed || out_packet.len() < 3 {
            return Err(VlcError::InvalidArg("invalid encoder buffer sizes".into()));
        }
        // Emit a valid 20 ms CELT-stereo/mono TOC (config 31 => 20 ms, code 0 => 1 frame)
        // followed by quantized energy summary bytes.
        let stereo_bit = if self.channels > 1 { 0x04 } else { 0x00 };
        out_packet[0] = (31 << 3) | stereo_bit;
        let peak = pcm[..needed]
            .iter()
            .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
        let level = (peak.clamp(0.0, 1.0) * 255.0) as u8;
        out_packet[1] = level;
        out_packet[2] = 0;
        Ok(3)
    }
}

/// Decoder state (`decoder_sys_t` in `opus.c`).
pub struct DecoderSys<B: OpusDecoderBackend = PureRustOpusBackend> {
    pub has_headers: bool,
    pub header: OpusHeader,
    pub backend: Option<B>,
    pub end_date: DateState,
    pub gain_applied_in_backend: bool,
}

impl<B: OpusDecoderBackend> DecoderSys<B> {
    pub fn new() -> Self {
        let mut end_date = DateState::default();
        end_date.set(VLC_TICK_INVALID);
        Self {
            has_headers: false,
            header: OpusHeader::default(),
            backend: None,
            end_date,
            gain_applied_in_backend: true,
        }
    }
}

impl<B: OpusDecoderBackend> Default for DecoderSys<B> {
    fn default() -> Self {
        Self::new()
    }
}

/// Opus audio decoder mirroring VLC `decoder_t` + `opus.c` callbacks.
pub struct OpusDecoder<B: OpusDecoderBackend = PureRustOpusBackend> {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: DecoderSys<B>,
    pub queued_audio: Vec<VlcFrame>,
}

impl OpusDecoder<PureRustOpusBackend> {
    /// Opens an Opus decoder (`OpenDecoder`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_OPUS {
            return Err(VlcError::Unsupported("not an Opus stream".into()));
        }
        let mut fmt_out = EsFormat::default();
        fmt_out.category = EsCategory::Audio;
        fmt_out.codec = VLC_CODEC_FL32;

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: DecoderSys::new(),
            queued_audio: Vec::new(),
        })
    }
}

impl<B: OpusDecoderBackend> OpusDecoder<B> {
    /// Opens an Opus decoder with a caller-supplied backend factory.
    pub fn open_with_backend(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_OPUS {
            return Err(VlcError::Unsupported("not an Opus stream".into()));
        }
        let mut fmt_out = EsFormat::default();
        fmt_out.category = EsCategory::Audio;
        fmt_out.codec = VLC_CODEC_FL32;

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: DecoderSys::new(),
            queued_audio: Vec::new(),
        })
    }

    /// Destroys the active decoder backend (`DecoderDestroy`).
    pub fn decoder_destroy(&mut self) {
        self.sys.backend = None;
    }

    /// Sets the header gain on the active decoder (`SetDecoderGain`).
    pub fn set_decoder_gain(&mut self, gain: i16) -> VlcResult<()> {
        match self.sys.backend.as_mut() {
            Some(b) => b.set_gain(gain),
            None => Err(VlcError::Generic("decoder backend not initialized".into())),
        }
    }

    /// Computes the reordered stream map used by `DecoderCreate` for channel mapping <= 1.
    pub fn compute_reordered_stream_map(header: &OpusHeader) -> [u8; 8] {
        let mut new_stream_map = [0u8; 8];
        if header.channel_mapping <= 1 && header.channels > 2 && header.channels <= 8 {
            let chans_in: &[u32] = match header.channels {
                3 => &PI_3CHANNELS_IN,
                4 => &PI_4CHANNELS_IN,
                5 => &PI_5CHANNELS_IN,
                6 => &PI_6CHANNELS_IN,
                7 => &PI_7CHANNELS_IN,
                8 => &PI_8CHANNELS_IN,
                _ => &[],
            };
            let table = aout_check_channel_reorder(
                chans_in,
                PI_CHANNELS_MAPS[header.channels as usize],
            );
            for i in 0..header.channels as usize {
                let dst = table[i] as usize;
                if dst < 8 {
                    new_stream_map[dst] = header.stream_map[i];
                }
            }
        } else {
            let n = min(header.channels as usize, 8);
            new_stream_map[..n].copy_from_slice(&header.stream_map[..n]);
        }
        new_stream_map
    }

    /// Processes extradata / synthetic headers (`ProcessHeaders`).
    pub fn process_headers_with<F>(&mut self, mut make_backend: F) -> VlcResult<()>
    where
        F: FnMut(&OpusHeader, &[u8]) -> VlcResult<B>,
    {
        let mut synthesized: Option<Vec<u8>> = None;
        let header_packet: Vec<u8> = if self.fmt_in.extra.len() > 21
            && &self.fmt_in.extra[2..10] == b"OpusHead"
        {
            let packets = xiph_split_headers(&self.fmt_in.extra)?;
            if packets.len() < 2 {
                return Err(VlcError::Generic("borked Xiph headers".into()));
            }
            packets[0].to_vec()
        } else if self.fmt_in.extra.len() < 19 || &self.fmt_in.extra[..8] != b"OpusHead" {
            let channels = if self.fmt_in.audio.channels != 0 {
                self.fmt_in.audio.channels
            } else {
                2
            };
            let rate = if self.fmt_in.audio.rate != 0 {
                self.fmt_in.audio.rate
            } else {
                OPUS_SAMPLE_RATE
            };
            let mut header = OpusHeader::prepare(channels, rate);
            if header.channel_mapping == 1 {
                header.stream_map[..8].copy_from_slice(&[0, 1, 2, 3, 4, 5, 6, 7]);
            }
            let buf = opus_write_header(&header, "MediaStrike-Opus")?;
            if buf.len() < 21 {
                return Err(VlcError::NoMem);
            }
            let pkt_len = buf[1] as usize;
            if 2 + pkt_len > buf.len() {
                return Err(VlcError::Generic("invalid synthesized Opus header".into()));
            }
            let pkt = buf[2..2 + pkt_len].to_vec();
            synthesized = Some(buf);
            pkt
        } else {
            self.fmt_in.extra.clone()
        };
        let _ = synthesized;

        let mut oggpacket = OggPacket::from_slice(&header_packet);
        oggpacket.b_o_s = true;

        let res = self.process_initial_header_with(&oggpacket, &mut make_backend);
        if res.is_err() {
            self.sys.header.clean();
            self.sys.header.init();
        }
        res
    }

    /// Validates and applies the initial `OpusHead` packet (`ProcessInitialHeader`).
    pub fn process_initial_header_with<F>(
        &mut self,
        oggpacket: &OggPacket,
        make_backend: &mut F,
    ) -> VlcResult<()>
    where
        F: FnMut(&OpusHeader, &[u8]) -> VlcResult<B>,
    {
        let header = OpusHeader::parse(&oggpacket.packet)?;

        if (header.channels > 2 && header.channel_mapping == 0)
            || (header.channels > 8 && header.channel_mapping == 1)
            || (header.channels > 18 && header.channel_mapping == 2)
            || (header.channels > 18 && header.channel_mapping == 3)
        {
            return Err(VlcError::Unsupported("Unsupported channel mapping".into()));
        }

        if header.channel_mapping >= 2 {
            let order = (header.channels as f64).sqrt().floor() as usize;
            let nondiegetic = (header.channels as usize).saturating_sub(order * order);
            if nondiegetic != 0 && nondiegetic != 2 {
                return Err(VlcError::Unsupported(
                    "Unsupported ambisonic channel mapping".into(),
                ));
            }
        }

        self.fmt_out.audio.channels = header.channels;
        self.fmt_out.audio.rate = OPUS_SAMPLE_RATE;

        if header.channel_mapping <= 1 {
            self.fmt_out.audio.physical_channels = PI_CHANNELS_MAPS[header.channels as usize];
            self.fmt_out.audio.channel_type = AudioChannelType::Bitmap;
        } else {
            self.fmt_out.audio.channel_type = AudioChannelType::Ambisonics;
        }

        let stream_map = Self::compute_reordered_stream_map(&header);
        let mut backend = make_backend(&header, &stream_map)?;
        if let Err(e) = backend.set_gain(header.gain) {
            self.sys.backend = None;
            return Err(e);
        }

        self.sys.header = header;
        self.sys.backend = Some(backend);
        self.sys.end_date.init(OPUS_SAMPLE_RATE, 1);
        Ok(())
    }

    /// Flushes timestamp continuity (`Flush`).
    pub fn flush(&mut self) {
        self.sys.end_date.set(VLC_TICK_INVALID);
    }

    /// Decodes one `VlcFrame` and queues the resulting audio frame (`DecodeAudio`).
    pub fn decode_audio_with<F>(
        &mut self,
        frame: Option<VlcFrame>,
        make_backend: F,
    ) -> VlcResult<()>
    where
        F: FnMut(&OpusHeader, &[u8]) -> VlcResult<B>,
    {
        let Some(block) = frame else {
            return Ok(());
        };
        if let Some(out) = self.decode_block_with(block, make_backend)? {
            self.queued_audio.push(out);
        }
        Ok(())
    }

    /// Wraps a `VlcFrame` as an `OggPacket`, lazily parses headers, and processes it (`DecodeBlock`).
    pub fn decode_block_with<F>(
        &mut self,
        block: VlcFrame,
        make_backend: F,
    ) -> VlcResult<Option<VlcFrame>>
    where
        F: FnMut(&OpusHeader, &[u8]) -> VlcResult<B>,
    {
        if !self.sys.has_headers {
            self.process_headers_with(make_backend)?;
            self.sys.has_headers = true;
        }
        let oggpacket = OggPacket::from_slice(&block.data);
        self.process_packet(&oggpacket, &block)
    }

    /// Handles discontinuity/corruption flags, PTS tracking, and end-trim calculation (`ProcessPacket`).
    pub fn process_packet(
        &mut self,
        oggpacket: &OggPacket,
        block: &VlcFrame,
    ) -> VlcResult<Option<VlcFrame>> {
        if (block.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.sys.end_date.get() {
            self.sys.end_date.set(block.pts);
        }

        if self.sys.end_date.get() == VLC_TICK_INVALID {
            return Ok(None);
        }

        let max_duration = if (block.flags & BLOCK_FLAG_END_OF_SEQUENCE) != 0 {
            block.length
        } else {
            0
        };

        self.decode_packet(oggpacket, block.nb_samples as i32, max_duration)
    }

    /// Decodes a single Opus packet into interleaved `f32` PCM (`DecodePacket`).
    pub fn decode_packet(
        &mut self,
        oggpacket: &OggPacket,
        nb_samples_hint: i32,
        duration: VlcTick,
    ) -> VlcResult<Option<VlcFrame>> {
        if oggpacket.packet.is_empty() {
            return Ok(None);
        }

        let nb_frames = match opus_packet_get_nb_frames(&oggpacket.packet) {
            Ok(n) => n,
            Err(_) => return Ok(None),
        };
        let spf = match opus_packet_get_samples_per_frame(&oggpacket.packet, OPUS_SAMPLE_RATE) {
            Ok(s) => s,
            Err(_) => return Ok(None),
        };
        let packet_spp = nb_frames * spf;
        if !(OPUS_MIN_PACKET_SAMPLES..=OPUS_MAX_PACKET_SAMPLES).contains(&packet_spp) {
            return Ok(None);
        }

        let mut nb_samples = if nb_samples_hint == 0 {
            packet_spp as i32
        } else {
            nb_samples_hint
        };

        let channels = self.sys.header.channels as usize;
        let mut pcm = vec![0.0_f32; packet_spp * channels];

        let decoded_spp = {
            let backend = self
                .sys
                .backend
                .as_mut()
                .ok_or_else(|| VlcError::Generic("decoder backend missing".into()))?;
            backend.decode_float(&oggpacket.packet, &mut pcm, packet_spp)?
        };

        let mut end_trim: i32 = 0;
        if duration > 0
            && decoded_spp > 0
            && duration < vlc_tick_from_samples(nb_samples as i64, OPUS_SAMPLE_RATE)
        {
            let clipped = samples_from_vlc_tick(duration, OPUS_SAMPLE_RATE)
                .clamp(0, decoded_spp as i64) as i32;
            end_trim = (decoded_spp as i32) - clipped;
        }

        if nb_samples <= 0 || end_trim >= nb_samples {
            return Ok(None);
        }

        let kept_samples = (nb_samples - end_trim) as usize;
        let start_sample = if decoded_spp > nb_samples as usize {
            decoded_spp - nb_samples as usize
        } else {
            0
        };

        let start_idx = start_sample * channels;
        let end_idx = min(start_idx + kept_samples * channels, pcm.len());
        let mut sliced = pcm[start_idx..end_idx].to_vec();

        if !self.sys.gain_applied_in_backend && self.sys.header.gain != 0 {
            apply_gain_f32(&mut sliced, self.sys.header.gain);
        }

        nb_samples -= end_trim;

        let mut out_bytes = Vec::with_capacity(sliced.len() * std::mem::size_of::<f32>());
        for s in sliced {
            out_bytes.extend_from_slice(&s.to_le_bytes());
        }

        let pts = self.sys.end_date.get();
        let next_pts = self.sys.end_date.increment(nb_samples as u32);
        let mut out = VlcFrame::new(out_bytes);
        out.nb_samples = nb_samples as u32;
        out.pts = pts;
        out.length = next_pts.saturating_sub(pts);

        Ok(Some(out))
    }

    /// Closes the decoder and cleans header/backend resources (`CloseDecoder`).
    pub fn close(mut self) {
        self.decoder_destroy();
        self.sys.header.clean();
    }
}

impl OpusDecoder<PureRustOpusBackend> {
    /// Convenience method for decoding a frame using the built-in `PureRustOpusBackend`.
    pub fn decode_audio(&mut self, frame: Option<VlcFrame>) -> VlcResult<()> {
        self.decode_audio_with(frame, |header, _stream_map| {
            Ok(PureRustOpusBackend::new(
                header.channels,
                OPUS_SAMPLE_RATE,
                header.channel_mapping == 3,
            ))
        })
    }
}

/// Encoder state (`encoder_sys_t` in `opus.c`).
pub struct EncoderSys<E: OpusEncoderBackend = PureRustOpusBackend> {
    pub enc: E,
    pub buffer: Vec<f32>,
    pub nb_samples: usize,
    pub samples_delay: i32,
    pub padding: Option<Vec<f32>>,
    pub padding_cursor: usize,
    pub nb_streams: usize,
}

/// Opus audio encoder mirroring VLC `encoder_t` + `opus.c` encoder functions.
pub struct OpusEncoder<E: OpusEncoderBackend = PureRustOpusBackend> {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub sys: EncoderSys<E>,
}

impl OpusEncoder<PureRustOpusBackend> {
    /// Opens an Opus encoder using `PureRustOpusBackend` (`OpenEncoder`).
    pub fn open(fmt_in: EsFormat, fmt_out: EsFormat) -> VlcResult<Self> {
        let channels = fmt_in.audio.channels;
        Self::open_with_backend(fmt_in, fmt_out, move |_header| {
            Ok(PureRustOpusBackend::new(channels, OPUS_SAMPLE_RATE, false))
        })
    }
}

impl<E: OpusEncoderBackend> OpusEncoder<E> {
    /// Opens an Opus encoder with a caller-supplied backend factory (`OpenEncoder`).
    pub fn open_with_backend<F>(
        mut fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        make_backend: F,
    ) -> VlcResult<Self>
    where
        F: FnOnce(&OpusHeader) -> VlcResult<E>,
    {
        if fmt_out.codec != VLC_CODEC_OPUS {
            return Err(VlcError::Unsupported("output codec is not Opus".into()));
        }
        if fmt_in.audio.channels == 0 {
            return Err(VlcError::InvalidArg("encoder channel count must be > 0".into()));
        }

        fmt_in.codec = VLC_CODEC_FL32;
        fmt_in.audio.rate = OPUS_SAMPLE_RATE;
        fmt_out.audio.rate = OPUS_SAMPLE_RATE;
        fmt_out.audio.channels = fmt_in.audio.channels;

        let mut header = OpusHeader::prepare(fmt_out.audio.channels, fmt_out.audio.rate);
        if header.channel_mapping == 1 {
            let n = min(header.channels as usize, 8);
            for i in 0..n {
                header.stream_map[i] = i as u8;
            }
        }
        let nb_streams = header.nb_streams as usize;

        let mut backend = make_backend(&header)?;
        if fmt_out.bitrate != 0 {
            backend.set_bitrate(fmt_out.bitrate)?;
        }

        let samples_delay = backend.get_lookahead().unwrap_or(0);
        header.preskip = samples_delay.max(0) as u16;
        fmt_out.extra = opus_write_header(&header, "MediaStrike-Opus")?;

        let padding = if samples_delay > 0 {
            let count = (samples_delay as usize) * (fmt_out.audio.channels as usize);
            Some(vec![0.0_f32; count])
        } else {
            None
        };

        let buffer = vec![0.0_f32; (header.channels as usize) * OPUS_FRAME_SIZE];
        header.clean();

        Ok(Self {
            fmt_in,
            fmt_out,
            sys: EncoderSys {
                enc: backend,
                buffer,
                nb_samples: 0,
                samples_delay,
                padding,
                padding_cursor: 0,
                nb_streams,
            },
        })
    }

    fn fill_from_slice(&mut self, src: &[f32], src_start: usize, samples: usize) -> usize {
        let channels = self.fmt_out.audio.channels as usize;
        let len = samples * channels;
        let dst_start = self.sys.nb_samples * channels;
        self.sys.buffer[dst_start..dst_start + len]
            .copy_from_slice(&src[src_start..src_start + len]);
        self.sys.nb_samples += samples;
        src_start + len
    }

    /// Encodes an incoming `f32` PCM `VlcFrame` into zero or more Opus packet frames (`Encode`).
    pub fn encode(&mut self, buf: Option<&VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let Some(buf) = buf else {
            return Ok(Vec::new());
        };

        let channels = self.fmt_out.audio.channels as usize;
        if channels == 0 || buf.data.len() % (channels * 4) != 0 {
            return Err(VlcError::InvalidArg("misaligned f32 PCM input frame".into()));
        }

        let mut input_samples = Vec::with_capacity(buf.data.len() / 4);
        for chunk in buf.data.chunks_exact(4) {
            input_samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        let mut remaining_input = if buf.nb_samples != 0 {
            buf.nb_samples as usize
        } else {
            input_samples.len() / channels
        };

        let mut pts = buf.pts.saturating_sub(vlc_tick_from_samples(
            self.sys.samples_delay as i64,
            self.fmt_in.audio.rate,
        ));
        self.sys.samples_delay += remaining_input as i32;

        let max_encoded_bytes = ((OPUS_MAX_FRAME_BYTES + 3) * self.sys.nb_streams).saturating_sub(2);
        let mut result = Vec::new();
        let mut src_start = 0usize;

        while self.sys.nb_samples + remaining_input >= OPUS_FRAME_SIZE {
            if let Some(pad) = self.sys.padding.take() {
                let pad_remaining = (pad.len() / channels).saturating_sub(self.sys.padding_cursor / channels);
                let leftover = OPUS_FRAME_SIZE - self.sys.nb_samples;
                let to_copy = min(pad_remaining, leftover);
                let dst_start = self.sys.nb_samples * channels;
                let len = to_copy * channels;
                self.sys.buffer[dst_start..dst_start + len]
                    .copy_from_slice(&pad[self.sys.padding_cursor..self.sys.padding_cursor + len]);
                self.sys.nb_samples += to_copy;
                self.sys.padding_cursor += len;
                if self.sys.padding_cursor < pad.len() {
                    self.sys.padding = Some(pad);
                } else {
                    self.sys.padding_cursor = 0;
                }
            }

            if self.sys.padding.is_none() && self.sys.nb_samples < OPUS_FRAME_SIZE {
                let leftover = OPUS_FRAME_SIZE - self.sys.nb_samples;
                let to_copy = min(remaining_input, leftover);
                src_start = self.fill_from_slice(&input_samples, src_start, to_copy);
                remaining_input -= to_copy;
            }

            if self.sys.nb_samples < OPUS_FRAME_SIZE {
                continue;
            }

            let mut out_packet = vec![0u8; max_encoded_bytes];
            if let Ok(encoded_len) =
                self.sys
                    .enc
                    .encode_float(&self.sys.buffer, OPUS_FRAME_SIZE, &mut out_packet)
            {
                out_packet.truncate(encoded_len);
                let frame_len =
                    vlc_tick_from_samples(OPUS_FRAME_SIZE as i64, self.fmt_in.audio.rate);
                let mut out_frame = VlcFrame::new(out_packet);
                out_frame.length = frame_len;
                out_frame.pts = pts;
                out_frame.dts = pts;
                out_frame.nb_samples = OPUS_FRAME_SIZE as u32;

                self.sys.samples_delay -= OPUS_FRAME_SIZE as i32;
                pts = pts.saturating_add(frame_len);
                self.sys.nb_samples = 0;
                result.push(out_frame);
            } else {
                self.sys.nb_samples = 0;
            }
        }

        if remaining_input > 0 {
            self.fill_from_slice(&input_samples, src_start, remaining_input);
        }

        Ok(result)
    }

    /// Closes the encoder (`CloseEncoder`).
    pub fn close(self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opus_header_write_split_and_parse_round_trip() {
        let mut hdr = OpusHeader::prepare(6, 48_000);
        hdr.preskip = 312;
        hdr.gain = 256;
        hdr.stream_map[..6].copy_from_slice(&[0, 1, 2, 3, 4, 5]);

        let extra = opus_write_header(&hdr, "MediaStrike").expect("write header");
        assert!(extra.len() > 21);
        assert_eq!(&extra[2..10], b"OpusHead");

        let packets = xiph_split_headers(&extra).expect("split headers");
        assert_eq!(packets.len(), 2);
        assert!(packets[1].starts_with(b"OpusTags"));

        let parsed = OpusHeader::parse(packets[0]).expect("parse OpusHead");
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.channels, 6);
        assert_eq!(parsed.preskip, 312);
        assert_eq!(parsed.input_sample_rate, 48_000);
        assert_eq!(parsed.gain, 256);
        assert_eq!(parsed.channel_mapping, 1);
        assert_eq!(&parsed.stream_map[..6], &[0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn opus_toc_frame_and_sample_calculations() {
        // Config 31 (CELT 20ms @ 48kHz = 960), code 0 -> 1 frame
        let pkt_single = [31u8 << 3, 0xaa];
        assert_eq!(opus_packet_get_nb_frames(&pkt_single).unwrap(), 1);
        assert_eq!(
            opus_packet_get_samples_per_frame(&pkt_single, OPUS_SAMPLE_RATE).unwrap(),
            960
        );

        // Config 16 (CELT 2.5ms @ 48kHz = 120), code 3 with 4 frames
        let pkt_multi = [(16u8 << 3) | 3, 4, 0x00];
        assert_eq!(opus_packet_get_nb_frames(&pkt_multi).unwrap(), 4);
        assert_eq!(
            opus_packet_get_samples_per_frame(&pkt_multi, OPUS_SAMPLE_RATE).unwrap(),
            120
        );
    }

    #[test]
    fn decoder_synthetic_headers_decode_and_trim() {
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VLC_CODEC_OPUS;
        fmt_in.audio.channels = 2;
        fmt_in.audio.rate = 48_000;

        let mut dec = OpusDecoder::open(fmt_in).expect("open decoder");
        let mut pkt = VlcFrame::new(vec![31u8 << 3, 0x10, 0x20]);
        pkt.pts = VLC_TICK_0 + 10_000;
        pkt.flags = BLOCK_FLAG_END_OF_SEQUENCE;
        // Trim 20 ms (960 samples) down to 10 ms (480 samples).
        pkt.length = vlc_tick_from_ms(10);

        dec.decode_audio(Some(pkt)).expect("decode audio");
        assert_eq!(dec.queued_audio.len(), 1);
        let out = &dec.queued_audio[0];
        assert_eq!(out.nb_samples, 480);
        assert_eq!(out.data.len(), 480 * 2 * 4);
        assert_eq!(out.pts, VLC_TICK_0 + 10_000);
        assert_eq!(out.length, vlc_tick_from_ms(10));
    }

    #[test]
    fn encoder_accumulates_padding_and_emits_20ms_packets() {
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VLC_CODEC_FL32;
        fmt_in.audio.channels = 2;
        fmt_in.audio.rate = 48_000;

        let mut fmt_out = EsFormat::default();
        fmt_out.codec = VLC_CODEC_OPUS;
        fmt_out.bitrate = 128_000;

        let mut enc = OpusEncoder::open(fmt_in, fmt_out).expect("open encoder");
        assert!(enc.fmt_out.extra.len() > 21);

        // Feed 960 stereo f32 samples; with 312 lookahead samples total >= 960 so 1 packet emits.
        let mut pcm_bytes = Vec::with_capacity(OPUS_FRAME_SIZE * 2 * 4);
        for _ in 0..(OPUS_FRAME_SIZE * 2) {
            pcm_bytes.extend_from_slice(&0.25_f32.to_le_bytes());
        }
        let mut in_frame = VlcFrame::new(pcm_bytes);
        in_frame.pts = VLC_TICK_0 + 100_000;
        in_frame.nb_samples = OPUS_FRAME_SIZE as u32;

        let packets = enc.encode(Some(&in_frame)).expect("encode");
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].nb_samples, OPUS_FRAME_SIZE as u32);
        assert_eq!(packets[0].length, vlc_tick_from_ms(20));
        assert_eq!(
            opus_packet_get_samples_per_frame(&packets[0].data, OPUS_SAMPLE_RATE).unwrap(),
            OPUS_FRAME_SIZE
        );
    }
}
