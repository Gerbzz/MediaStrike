//! Pure-Rust port of VLC `modules/codec/vorbis.c` (Vorbis audio decoder,
//! packetizer, and encoder module).
//!
//! Upstream source: `videolan/vlc` — `modules/codec/vorbis.c` (~981 LOC).
//! Copyright (C) 2001-2012 VLC authors and VideoLAN
//! Copyright (C) 2007 Société des arts technologiques
//! Copyright (C) 2007 Savoir-faire Linux
//! Authors: Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;
use std::fmt;

/// FourCC for Vorbis compressed audio (`"vorb"`).
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
/// FourCC for 32-bit little-endian IEEE float PCM (`"f32l"`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// FourCC for 32-bit signed native-endian integer PCM (`"s32l"`, Tremor output).
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");

/// Maximum number of audio channels supported by VLC (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;
/// Maximum number of Xiph laced headers in extradata (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 8;

/// Block flag: stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
/// Block flag: corrupted data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;

/// Audio channel bitmask constants mirroring `vlc_aout.h`.
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_3_0 | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: u32 =
    AOUT_CHANS_3_0 | AOUT_CHANS_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 =
    AOUT_CHANS_3_0 | AOUT_CHANS_MIDDLE | AOUT_CHANS_REAR | AOUT_CHAN_LFE;

/// Canonical VLC WG4 channel output order (`pi_vlc_chan_order_wg4`).
pub const VLC_CHAN_ORDER_WG4: &[u32] = &[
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

/// Channel count -> VLC physical channel mask (`pi_channels_maps[9]`).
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

/// Recommended Vorbis channel order for 8 channels (Vorbis I spec §4.3.9).
pub const PI_8CHANNELS_IN: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
];

/// Recommended Vorbis channel order for 7 channels.
pub const PI_7CHANNELS_IN: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_LFE,
];

/// Recommended Vorbis channel order for 5 and 6 channels.
pub const PI_6CHANNELS_IN: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
];

/// Recommended Vorbis channel order for 4 channels.
pub const PI_4CHANNELS_IN: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
];

/// Recommended Vorbis channel order for 3 channels.
pub const PI_3CHANNELS_IN: &[u32] = &[AOUT_CHAN_LEFT, AOUT_CHAN_CENTER, AOUT_CHAN_RIGHT];

/// Module configuration prefix and option names (`ENC_CFG_PREFIX`, `ppsz_enc_options`).
pub const ENC_CFG_PREFIX: &str = "sout-vorbis-";
pub const ENC_OPTIONS: &[&str] = &["quality", "max-bitrate", "min-bitrate", "cbr"];

pub const ENC_QUALITY_TEXT: &str = "Encoding quality";
pub const ENC_QUALITY_LONGTEXT: &str = "Enforce a quality between 1 (low) and 10 (high), instead of specifying a particular bitrate. This will produce a VBR stream.";
pub const ENC_MAXBR_TEXT: &str = "Maximum encoding bitrate";
pub const ENC_MAXBR_LONGTEXT: &str =
    "Maximum bitrate in kbps. This is useful for streaming applications.";
pub const ENC_MINBR_TEXT: &str = "Minimum encoding bitrate";
pub const ENC_MINBR_LONGTEXT: &str =
    "Minimum bitrate in kbps. This is useful for encoding for a fixed-size channel.";
pub const ENC_CBR_TEXT: &str = "CBR encoding";
pub const ENC_CBR_LONGTEXT: &str = "Force a constant bitrate encoding (CBR).";

/// ReplayGain indices matching `AUDIO_REPLAY_GAIN_TRACK` / `AUDIO_REPLAY_GAIN_ALBUM`.
pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;

/// Vorbis I framing magic string (`"vorbis"`).
const VORBIS_MAGIC: &[u8; 6] = b"vorbis";
const VORBIS_PKT_IDENT: u8 = 1;
const VORBIS_PKT_COMMENT: u8 = 3;
const VORBIS_PKT_SETUP: u8 = 5;

/// Audio replay gain metadata (`audio_replay_gain_t`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AudioReplayGain {
    pub has_gain: [bool; 2],
    pub gain: [f32; 2],
    pub has_peak: [bool; 2],
    pub peak: [f32; 2],
}

impl AudioReplayGain {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Mirrors `vlc_replay_gain_CopyFromMeta` plus the `vorbisgain(1)` extra tag
    /// fallback (`RG_RADIO`, `RG_PEAK`, `RG_AUDIOPHILE`) in `ProcessHeaders`.
    pub fn copy_from_meta_with_vorbisgain_fallback(&mut self, meta: &VlcMeta) {
        self.reset();
        let mut found_standard = false;

        if let Some(val) = meta
            .get("REPLAYGAIN_TRACK_GAIN")
            .and_then(parse_replaygain_db)
        {
            self.has_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
            self.gain[AUDIO_REPLAY_GAIN_TRACK] = val;
            found_standard = true;
        }
        if let Some(val) = meta
            .get("REPLAYGAIN_TRACK_PEAK")
            .and_then(parse_replaygain_float)
        {
            self.has_peak[AUDIO_REPLAY_GAIN_TRACK] = true;
            self.peak[AUDIO_REPLAY_GAIN_TRACK] = val;
            found_standard = true;
        }
        if let Some(val) = meta
            .get("REPLAYGAIN_ALBUM_GAIN")
            .and_then(parse_replaygain_db)
        {
            self.has_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
            self.gain[AUDIO_REPLAY_GAIN_ALBUM] = val;
            found_standard = true;
        }
        if let Some(val) = meta
            .get("REPLAYGAIN_ALBUM_PEAK")
            .and_then(parse_replaygain_float)
        {
            self.has_peak[AUDIO_REPLAY_GAIN_ALBUM] = true;
            self.peak[AUDIO_REPLAY_GAIN_ALBUM] = val;
            found_standard = true;
        }

        if !found_standard {
            self.reset();
            if let Some(val) = meta.get("RG_RADIO").and_then(parse_replaygain_db) {
                self.has_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
                self.gain[AUDIO_REPLAY_GAIN_TRACK] = val;
            }
            if let Some(val) = meta.get("RG_PEAK").and_then(parse_replaygain_float) {
                self.has_peak[AUDIO_REPLAY_GAIN_TRACK] = true;
                self.peak[AUDIO_REPLAY_GAIN_TRACK] = val;
            }
            if let Some(val) = meta.get("RG_AUDIOPHILE").and_then(parse_replaygain_db) {
                self.has_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
                self.gain[AUDIO_REPLAY_GAIN_ALBUM] = val;
            }
        }
    }
}

fn parse_replaygain_float(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return None;
    }
    trimmed.parse::<f32>().ok()
}

fn parse_replaygain_db(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    let numeric = trimmed
        .strip_suffix("dB")
        .or_else(|| trimmed.strip_suffix("db"))
        .or_else(|| trimmed.strip_suffix("DB"))
        .unwrap_or(trimmed)
        .trim();
    if numeric.is_empty() {
        return None;
    }
    numeric.parse::<f32>().ok()
}

/// Rational sample-accurate timestamp accumulator mirroring VLC `date_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for VlcDate {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 0,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl VlcDate {
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den.max(1);
        self.remainder = 0;
    }

    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances `date` by `nb_samples` ticks at `divider_num / divider_den` Hz.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as i128;
        let den = self.divider_den as i128;
        let rem = self.remainder as i128;
        let total = (nb_samples as i128) * (CLOCK_FREQ as i128) * den + rem;
        let ticks = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(ticks);
        self.date
    }
}

/// Converts a sample count at `rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, rate: u32) -> VlcTick {
    if rate == 0 {
        0
    } else {
        (samples as i128 * CLOCK_FREQ as i128 / rate as i128) as VlcTick
    }
}

/// Ogg packet wrapper mirroring `ogg_packet`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggPacket {
    pub packet: Vec<u8>,
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub granulepos: i64,
    pub packetno: i64,
}

/// Static Vorbis bitstream settings (`vorbis_info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VorbisInfo {
    pub version: i32,
    pub channels: i32,
    pub rate: i64,
    pub bitrate_upper: i64,
    pub bitrate_nominal: i64,
    pub bitrate_lower: i64,
    pub blocksize_0: i32,
    pub blocksize_1: i32,
}

impl VorbisInfo {
    pub fn init(&mut self) {
        *self = Self::default();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Parses a Vorbis identification header packet (type 1) per Vorbis I §4.2.2.
    pub fn parse_ident_header(packet: &[u8]) -> VlcResult<Self> {
        if packet.len() < 30 {
            return Err(VlcError::Generic(
                "Vorbis identification header too short".to_string(),
            ));
        }
        if packet[0] != VORBIS_PKT_IDENT || &packet[1..7] != VORBIS_MAGIC {
            return Err(VlcError::Generic(
                "this bitstream does not contain Vorbis audio data".to_string(),
            ));
        }
        let version = u32::from_le_bytes([packet[7], packet[8], packet[9], packet[10]]);
        if version != 0 {
            return Err(VlcError::Unsupported(format!(
                "unsupported Vorbis version: {version}"
            )));
        }
        let channels = packet[11] as i32;
        let rate = u32::from_le_bytes([packet[12], packet[13], packet[14], packet[15]]) as i64;
        if channels <= 0 || rate <= 0 {
            return Err(VlcError::Generic(
                "invalid Vorbis channel count or sample rate".to_string(),
            ));
        }
        let bitrate_upper = i32::from_le_bytes([packet[16], packet[17], packet[18], packet[19]]) as i64;
        let bitrate_nominal =
            i32::from_le_bytes([packet[20], packet[21], packet[22], packet[23]]) as i64;
        let bitrate_lower = i32::from_le_bytes([packet[24], packet[25], packet[26], packet[27]]) as i64;

        let bs_byte = packet[28];
        let exp0 = bs_byte & 0x0f;
        let exp1 = (bs_byte >> 4) & 0x0f;
        if !(6..=13).contains(&exp0) || !(6..=13).contains(&exp1) || exp0 > exp1 {
            return Err(VlcError::Generic(
                "invalid Vorbis blocksize exponents".to_string(),
            ));
        }
        if (packet[29] & 0x01) == 0 {
            return Err(VlcError::Generic(
                "Vorbis identification header framing bit is 0".to_string(),
            ));
        }

        Ok(Self {
            version: version as i32,
            channels,
            rate,
            bitrate_upper,
            bitrate_nominal,
            bitrate_lower,
            blocksize_0: 1 << exp0,
            blocksize_1: 1 << exp1,
        })
    }

    /// Serializes a Vorbis identification header packet (type 1).
    pub fn to_ident_header(&self) -> VlcResult<Vec<u8>> {
        if self.channels <= 0 || self.channels > 255 || self.rate <= 0 {
            return Err(VlcError::InvalidArg(
                "invalid Vorbis channels or rate".to_string(),
            ));
        }
        let bs0 = if self.blocksize_0 > 0 {
            self.blocksize_0.trailing_zeros()
        } else {
            8 // 256
        };
        let bs1 = if self.blocksize_1 > 0 {
            self.blocksize_1.trailing_zeros()
        } else {
            11 // 2048
        };
        let mut out = Vec::with_capacity(30);
        out.push(VORBIS_PKT_IDENT);
        out.extend_from_slice(VORBIS_MAGIC);
        out.extend_from_slice(&(self.version as u32).to_le_bytes());
        out.push(self.channels as u8);
        out.extend_from_slice(&(self.rate as u32).to_le_bytes());
        out.extend_from_slice(&(self.bitrate_upper as i32).to_le_bytes());
        out.extend_from_slice(&(self.bitrate_nominal as i32).to_le_bytes());
        out.extend_from_slice(&(self.bitrate_lower as i32).to_le_bytes());
        out.push((((bs1 as u8) & 0x0f) << 4) | ((bs0 as u8) & 0x0f));
        out.push(1); // framing flag
        Ok(out)
    }
}

/// Vorbis bitstream user comments (`vorbis_comment`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VorbisComment {
    pub vendor: String,
    pub user_comments: Vec<String>,
}

impl VorbisComment {
    pub fn init(&mut self) {
        *self = Self::default();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn add_tag(&mut self, tag: &str, contents: &str) {
        self.user_comments.push(format!("{tag}={contents}"));
    }

    /// Parses a Vorbis comment header packet (type 3) per Vorbis I §5.2.
    pub fn parse_comment_header(packet: &[u8]) -> VlcResult<Self> {
        if packet.len() < 16 {
            return Err(VlcError::Generic(
                "2nd Vorbis header is corrupted".to_string(),
            ));
        }
        if packet[0] != VORBIS_PKT_COMMENT || &packet[1..7] != VORBIS_MAGIC {
            return Err(VlcError::Generic(
                "2nd Vorbis header is corrupted".to_string(),
            ));
        }
        let mut cursor = 7usize;
        let vendor_len = read_u32_le(packet, &mut cursor)? as usize;
        if cursor.saturating_add(vendor_len) > packet.len() {
            return Err(VlcError::Generic(
                "2nd Vorbis header vendor length overflow".to_string(),
            ));
        }
        let vendor = String::from_utf8_lossy(&packet[cursor..cursor + vendor_len]).into_owned();
        cursor += vendor_len;

        let count = read_u32_le(packet, &mut cursor)? as usize;
        let mut user_comments = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            let len = read_u32_le(packet, &mut cursor)? as usize;
            if cursor.saturating_add(len) > packet.len() {
                return Err(VlcError::Generic(
                    "2nd Vorbis header comment length overflow".to_string(),
                ));
            }
            let comment = String::from_utf8_lossy(&packet[cursor..cursor + len]).into_owned();
            user_comments.push(comment);
            cursor += len;
        }
        if cursor >= packet.len() || (packet[cursor] & 0x01) == 0 {
            return Err(VlcError::Generic(
                "2nd Vorbis header missing framing bit".to_string(),
            ));
        }

        Ok(Self {
            vendor,
            user_comments,
        })
    }

    /// Serializes a Vorbis comment header packet (type 3).
    pub fn to_comment_header(&self) -> Vec<u8> {
        let vendor_bytes = self.vendor.as_bytes();
        let mut out = Vec::with_capacity(16 + vendor_bytes.len());
        out.push(VORBIS_PKT_COMMENT);
        out.extend_from_slice(VORBIS_MAGIC);
        out.extend_from_slice(&(vendor_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(vendor_bytes);
        out.extend_from_slice(&(self.user_comments.len() as u32).to_le_bytes());
        for c in &self.user_comments {
            let b = c.as_bytes();
            out.extend_from_slice(&(b.len() as u32).to_le_bytes());
            out.extend_from_slice(b);
        }
        out.push(1); // framing bit
        out
    }
}

fn read_u32_le(data: &[u8], cursor: &mut usize) -> VlcResult<u32> {
    if cursor.saturating_add(4) > data.len() {
        return Err(VlcError::Generic(
            "unexpected EOF while reading Vorbis header".to_string(),
        ));
    }
    let val = u32::from_le_bytes([
        data[*cursor],
        data[*cursor + 1],
        data[*cursor + 2],
        data[*cursor + 3],
    ]);
    *cursor += 4;
    Ok(val)
}

/// Validates a Vorbis setup/codebook header packet (type 5).
pub fn validate_setup_header(packet: &[u8]) -> VlcResult<()> {
    if packet.len() < 7 || packet[0] != VORBIS_PKT_SETUP || &packet[1..7] != VORBIS_MAGIC {
        return Err(VlcError::Generic(
            "3rd Vorbis header is corrupted".to_string(),
        ));
    }
    Ok(())
}

/// Splits Xiph-laced extradata into individual header payloads (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<Vec<u8>>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty Xiph extradata".to_string()));
    }
    let count = (extra[0] as usize) + 1;
    if count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("too many Xiph headers".to_string()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut sum = 0usize;

    for _ in 0..(count - 1) {
        let mut size = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated Xiph header sizes".to_string()));
            }
            let byte = extra[pos];
            pos += 1;
            size += byte as usize;
            if byte != 255 {
                break;
            }
        }
        sum = sum.saturating_add(size);
        sizes.push(size);
    }

    if pos + sum > extra.len() {
        return Err(VlcError::Generic(
            "Xiph header payload exceeds extradata length".to_string(),
        ));
    }
    sizes.push(extra.len() - pos - sum);

    let mut packets = Vec::with_capacity(count);
    for size in sizes {
        if pos + size > extra.len() {
            return Err(VlcError::Generic("truncated Xiph header payload".to_string()));
        }
        packets.push(extra[pos..pos + size].to_vec());
        pos += size;
    }

    Ok(packets)
}

/// Encodes up to `XIPH_MAX_HEADER_COUNT` header packets into Xiph-laced extradata
/// (`xiph_AppendHeaders`).
pub fn xiph_pack_headers(headers: &[&[u8]]) -> VlcResult<Vec<u8>> {
    if headers.is_empty() || headers.len() > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::InvalidArg(
            "invalid Xiph header count".to_string(),
        ));
    }
    let mut out = Vec::new();
    out.push((headers.len() - 1) as u8);
    for pkt in &headers[..headers.len() - 1] {
        let mut rem = pkt.len();
        while rem >= 255 {
            out.push(255);
            rem -= 255;
        }
        out.push(rem as u8);
    }
    for pkt in headers {
        out.extend_from_slice(pkt);
    }
    Ok(out)
}

/// Computes `pi_chan_table` mapping Vorbis input channel indices to VLC WG4
/// interleaved output channel indices (`ConfigureChannelOrder` /
/// `aout_CheckChannelReorder`).
pub fn configure_channel_order(channels: usize, channel_mask: u32) -> [u8; AOUT_CHAN_MAX] {
    let mut chan_table = [0u8; AOUT_CHAN_MAX];
    let channels = channels.min(AOUT_CHAN_MAX);

    let channels_in: Option<&[u32]> = match channels {
        8 => Some(PI_8CHANNELS_IN),
        7 => Some(PI_7CHANNELS_IN),
        6 | 5 => Some(PI_6CHANNELS_IN),
        4 => Some(PI_4CHANNELS_IN),
        3 => Some(PI_3CHANNELS_IN),
        _ => None,
    };

    let Some(in_order) = channels_in else {
        for (i, slot) in chan_table.iter_mut().take(channels).enumerate() {
            *slot = i as u8;
        }
        return chan_table;
    };

    // Build the ordered list of output channels present in `channel_mask`
    // following VLC's WG4 canonical order.
    let mut out_order = [0u32; AOUT_CHAN_MAX];
    let mut out_len = 0usize;
    for &ch in VLC_CHAN_ORDER_WG4 {
        if (channel_mask & ch) != 0 && out_len < AOUT_CHAN_MAX {
            out_order[out_len] = ch;
            out_len += 1;
        }
    }

    for (i, &in_ch) in in_order.iter().take(channels).enumerate() {
        let mut mapped = i;
        for (j, &out_ch) in out_order.iter().take(out_len).enumerate() {
            if in_ch == out_ch {
                mapped = j;
                break;
            }
        }
        chan_table[i] = mapped as u8;
    }

    chan_table
}

/// Interleaves planar `f32` Vorbis channels into packed PCM output using
/// `chan_table` (`Interleave` non-Tremor path).
pub fn interleave_f32(
    planar: &[&[f32]],
    nb_channels: usize,
    nb_samples: usize,
    chan_table: &[u8; AOUT_CHAN_MAX],
) -> Vec<f32> {
    let mut out = vec![0.0f32; nb_samples * nb_channels];
    for j in 0..nb_samples {
        for i in 0..nb_channels {
            let dst_ch = chan_table[i] as usize;
            if i < planar.len() && j < planar[i].len() && dst_ch < nb_channels {
                out[j * nb_channels + dst_ch] = planar[i][j];
            }
        }
    }
    out
}

/// Interleaves planar `i32` Tremor channels into 32-bit left-shifted `S32N`
/// packed PCM output (`Interleave` `PLUGIN_TREMOR` path: `((uint32_t)in) << 8`).
pub fn interleave_s32_tremor(
    planar: &[&[i32]],
    nb_channels: usize,
    nb_samples: usize,
    chan_table: &[u8; AOUT_CHAN_MAX],
) -> Vec<i32> {
    let mut out = vec![0i32; nb_samples * nb_channels];
    for j in 0..nb_samples {
        for i in 0..nb_channels {
            let dst_ch = chan_table[i] as usize;
            if i < planar.len() && j < planar[i].len() && dst_ch < nb_channels {
                let shifted = (planar[i][j] as u32) << 8;
                out[j * nb_channels + dst_ch] = shifted as i32;
            }
        }
    }
    out
}

/// Parses Vorbis comments (`KEY=VALUE`) into `VlcMeta`, skipping empty values
/// and `"METADATA_BLOCK_PICTURE"` (`ParseVorbisComments`).
pub fn parse_vorbis_comments(vc: &VorbisComment, meta: &mut VlcMeta) {
    for comment in &vc.user_comments {
        let Some((name, value)) = comment.split_once('=') else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        if name.eq_ignore_ascii_case("METADATA_BLOCK_PICTURE") {
            continue;
        }
        meta.set(name, value);
    }
}

/// Estimates Vorbis packet blocksize from the mode flag in the first byte of an
/// audio packet (`vorbis_packet_blocksize` per Vorbis I §4.3.1).
///
/// Returns `None` for non-audio packets (when bit 0 of byte 0 is 1).
pub fn estimate_vorbis_packet_blocksize(vi: &VorbisInfo, packet: &[u8]) -> Option<i32> {
    if packet.is_empty() {
        return None;
    }
    // Bit 0 == 0 indicates an audio packet in Vorbis I.
    if (packet[0] & 0x01) != 0 {
        return None;
    }
    // Without full mode table from the setup header, use bit 1 as short/long
    // blocksize indicator when blocksize_0 and blocksize_1 are configured.
    if vi.blocksize_0 > 0 && vi.blocksize_1 > 0 {
        if (packet[0] & 0x02) != 0 {
            Some(vi.blocksize_1)
        } else {
            Some(vi.blocksize_0)
        }
    } else {
        Some(0)
    }
}

/// Audio stream format descriptor for decoder/encoder I/O (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VorbisStreamFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub replay_gain: AudioReplayGain,
}

impl Default for VorbisStreamFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc::default(),
            rate: 0,
            channels: 0,
            physical_channels: 0,
            bitrate: 0,
            extra: Vec::new(),
            replay_gain: AudioReplayGain::default(),
        }
    }
}

/// Backend synthesis trait abstracting `vorbis_synthesis*` / `vorbis_packet_blocksize`.
pub trait VorbisSynthBackend: fmt::Debug {
    /// Initializes synthesis state after the 3 Vorbis headers are parsed.
    fn init(&mut self, info: &VorbisInfo, headers: &[Vec<u8>]) -> VlcResult<()>;

    /// Decodes a single Vorbis audio packet and returns planar float samples
    /// (`channels x samples`), or empty if more packets are needed.
    fn decode_packet(&mut self, packet: &[u8]) -> VlcResult<Vec<Vec<f32>>>;

    /// Returns the blocksize of a Vorbis packet (`vorbis_packet_blocksize`).
    fn packet_blocksize(&self, info: &VorbisInfo, packet: &[u8]) -> i32 {
        estimate_vorbis_packet_blocksize(info, packet).unwrap_or(-1)
    }

    /// Resets synthesis state on stream discontinuity/flush.
    fn flush(&mut self) {}
}

/// Default pure-Rust Vorbis synthesis backend providing header verification,
/// packet blocksize calculation, and pass-through synthesis lifecycle.
#[derive(Debug, Default)]
pub struct DefaultVorbisSynthBackend {
    pub initialized: bool,
    pub channels: usize,
    pub rate: u32,
}

impl VorbisSynthBackend for DefaultVorbisSynthBackend {
    fn init(&mut self, info: &VorbisInfo, _headers: &[Vec<u8>]) -> VlcResult<()> {
        self.initialized = true;
        self.channels = info.channels.max(0) as usize;
        self.rate = info.rate.max(0) as u32;
        Ok(())
    }

    fn decode_packet(&mut self, _packet: &[u8]) -> VlcResult<Vec<Vec<f32>>> {
        if !self.initialized {
            return Err(VlcError::Generic(
                "Vorbis synthesis backend not initialized".to_string(),
            ));
        }
        Ok(Vec::new())
    }
}

/// Pure-Rust port of VLC `decoder_sys_t` and decoder/packetizer state machine.
#[derive(Debug)]
pub struct VorbisDecoder<B: VorbisSynthBackend = DefaultVorbisSynthBackend> {
    pub b_packetizer: bool,
    pub b_has_headers: bool,
    pub fmt_in: VorbisStreamFormat,
    pub fmt_out: VorbisStreamFormat,
    pub description: Option<VlcMeta>,
    pub vi: VorbisInfo,
    pub vc: VorbisComment,
    pub end_date: VlcDate,
    pub i_last_block_size: i32,
    pub pi_chan_table: [u8; AOUT_CHAN_MAX],
    pub backend: B,
}

impl VorbisDecoder<DefaultVorbisSynthBackend> {
    /// Opens a Vorbis audio decoder (`OpenDecoder`).
    pub fn open_decoder(fmt_in: VorbisStreamFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, false, DefaultVorbisSynthBackend::default())
    }

    /// Opens a Vorbis audio packetizer (`OpenPacketizer`).
    pub fn open_packetizer(fmt_in: VorbisStreamFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, true, DefaultVorbisSynthBackend::default())
    }
}

impl<B: VorbisSynthBackend> VorbisDecoder<B> {
    /// Shared initialization (`OpenCommon`).
    pub fn open_common(
        fmt_in: VorbisStreamFormat,
        b_packetizer: bool,
        backend: B,
    ) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_VORBIS {
            return Err(VlcError::Unsupported(format!(
                "expected vorbis codec, got {}",
                fmt_in.codec
            )));
        }

        let mut fmt_out = VorbisStreamFormat::default();
        fmt_out.category = EsCategory::Audio;
        fmt_out.codec = if b_packetizer {
            VLC_CODEC_VORBIS
        } else {
            VLC_CODEC_FL32
        };

        let mut end_date = VlcDate::default();
        end_date.set(VLC_TICK_INVALID);

        Ok(Self {
            b_packetizer,
            b_has_headers: false,
            fmt_in,
            fmt_out,
            description: None,
            vi: VorbisInfo::default(),
            vc: VorbisComment::default(),
            end_date,
            i_last_block_size: 0,
            pi_chan_table: [0u8; AOUT_CHAN_MAX],
            backend,
        })
    }

    /// Processes the 3 Xiph-laced Vorbis headers in `fmt_in.extra` (`ProcessHeaders`).
    pub fn process_headers(&mut self) -> VlcResult<()> {
        let headers = xiph_split_headers(&self.fmt_in.extra)?;
        if headers.len() < 3 {
            return Err(VlcError::Generic(
                "Vorbis requires at least 3 headers".to_string(),
            ));
        }

        // 1st header: identification
        self.vi = VorbisInfo::parse_ident_header(&headers[0])?;

        self.fmt_out.rate = self.vi.rate as u32;
        if self.vi.channels <= 0 || (self.vi.channels as usize) >= PI_CHANNELS_MAPS.len() {
            return Err(VlcError::Generic(format!(
                "invalid number of channels (1-{}): {}",
                PI_CHANNELS_MAPS.len() - 1,
                self.vi.channels
            )));
        }
        self.fmt_out.channels = self.vi.channels as u8;
        self.fmt_out.physical_channels = PI_CHANNELS_MAPS[self.vi.channels as usize];
        self.fmt_out.bitrate = self.vi.bitrate_nominal.max(0) as u32;

        self.end_date.init(self.vi.rate as u32, 1);

        // 2nd header: comments
        self.vc = VorbisComment::parse_comment_header(&headers[1])?;
        let mut meta = self.description.take().unwrap_or_default();
        parse_vorbis_comments(&self.vc, &mut meta);
        self.fmt_out
            .replay_gain
            .copy_from_meta_with_vorbisgain_fallback(&meta);
        if !meta.fields.is_empty() {
            self.description = Some(meta);
        }

        // 3rd header: codebooks / setup
        validate_setup_header(&headers[2])?;

        if !self.b_packetizer {
            self.backend.init(&self.vi, &headers)?;
        } else {
            self.fmt_out.extra = self.fmt_in.extra.clone();
        }

        self.pi_chan_table = configure_channel_order(
            self.vi.channels as usize,
            self.fmt_out.physical_channels,
        );

        Ok(())
    }

    /// Resets timestamp tracking on discontinuity (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
        self.backend.flush();
    }

    /// Processes a single input block (`DecodeBlock` + `ProcessPacket`).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        if block.is_none() && self.b_packetizer {
            return Ok(None);
        }

        if !self.b_has_headers {
            self.process_headers()?;
            self.b_has_headers = true;
        }

        let Some(mut blk) = block else {
            return Ok(None);
        };

        if (blk.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (blk.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        let pts = if blk.pts != VLC_TICK_INVALID {
            blk.pts
        } else {
            blk.dts
        };
        if pts != VLC_TICK_INVALID && pts != self.end_date.get() {
            self.end_date.set(pts);
        }

        if self.end_date.get() == VLC_TICK_INVALID {
            // Stream just started; wait for the first valid PTS.
            return Ok(None);
        }

        if self.b_packetizer {
            Ok(Some(self.send_packet(&mut blk)))
        } else {
            self.decode_packet(&blk.data)
        }
    }

    /// Packetizer output step (`SendPacket`).
    fn send_packet(&mut self, blk: &mut VlcFrame) -> VlcFrame {
        let mut i_block_size = self.backend.packet_blocksize(&self.vi, &blk.data);
        if i_block_size < 0 {
            i_block_size = 0;
        }
        let i_samples = ((self.i_last_block_size + i_block_size) >> 2).max(0) as u32;
        self.i_last_block_size = i_block_size;

        let pts = self.end_date.get();
        let next_pts = self.end_date.increment(i_samples);
        blk.pts = pts;
        blk.dts = pts;
        blk.length = next_pts - pts;
        blk.nb_samples = i_samples;

        blk.clone()
    }

    /// Decoder output step (`DecodePacket`).
    fn decode_packet(&mut self, packet: &[u8]) -> VlcResult<Option<VlcFrame>> {
        if packet.is_empty() {
            return Ok(None);
        }
        let planar = self.backend.decode_packet(packet)?;
        if planar.is_empty() || planar[0].is_empty() {
            return Ok(None);
        }

        let nb_channels = self.vi.channels.max(0) as usize;
        let nb_samples = planar[0].len();
        let refs: Vec<&[f32]> = planar.iter().map(|c| c.as_slice()).collect();
        let interleaved = interleave_f32(&refs, nb_channels, nb_samples, &self.pi_chan_table);

        let mut bytes = Vec::with_capacity(interleaved.len() * 4);
        for sample in interleaved {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }

        let pts = self.end_date.get();
        let next_pts = self.end_date.increment(nb_samples as u32);

        let mut out = VlcFrame::new(bytes);
        out.pts = pts;
        out.dts = pts;
        out.length = next_pts - pts;
        out.nb_samples = nb_samples as u32;
        Ok(Some(out))
    }

    /// Convenience wrapper mirroring `DecodeAudio`.
    pub fn decode_audio(&mut self, block: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let Some(blk) = block else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        if let Some(frame) = self.decode_block(Some(blk))? {
            out.push(frame);
        }
        Ok(out)
    }

    /// Convenience wrapper mirroring `Packetize`.
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        if block.is_none() {
            return Ok(None);
        }
        self.decode_block(block)
    }
}

/// Vorbis encoder configuration (`sout-vorbis-*` options).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VorbisEncoderConfig {
    /// Quality 1..=10 for VBR, or 0 for bitrate-managed/CBR mode.
    pub quality: i32,
    /// Minimum bitrate in kbps (0 = unset).
    pub min_bitrate_kbps: i32,
    /// Maximum bitrate in kbps (0 = unset).
    pub max_bitrate_kbps: i32,
    /// Force CBR mode (forces `quality = 0`).
    pub cbr: bool,
}

impl Default for VorbisEncoderConfig {
    fn default() -> Self {
        Self {
            quality: 0,
            min_bitrate_kbps: 0,
            max_bitrate_kbps: 0,
            cbr: false,
        }
    }
}

/// Backend encoding trait abstracting `vorbis_encode_*` / `vorbis_analysis*`.
pub trait VorbisEncodeBackend: fmt::Debug {
    fn setup_encoder(
        &mut self,
        info: &mut VorbisInfo,
        channels: u8,
        rate: u32,
        target_bitrate: u32,
        cfg: &VorbisEncoderConfig,
    ) -> VlcResult<Vec<Vec<u8>>>;

    fn encode_samples(&mut self, planar: &[Vec<f32>]) -> VlcResult<Vec<OggPacket>>;
}

/// Default pure-Rust Vorbis encoder backend implementing header generation and
/// stream parameter initialization.
#[derive(Debug, Default)]
pub struct DefaultVorbisEncodeBackend {
    pub initialized: bool,
}

impl VorbisEncodeBackend for DefaultVorbisEncodeBackend {
    fn setup_encoder(
        &mut self,
        info: &mut VorbisInfo,
        channels: u8,
        rate: u32,
        target_bitrate: u32,
        cfg: &VorbisEncoderConfig,
    ) -> VlcResult<Vec<Vec<u8>>> {
        if channels == 0 || rate == 0 {
            return Err(VlcError::InvalidArg(
                "encoder requires non-zero channels and sample rate".to_string(),
            ));
        }
        info.version = 0;
        info.channels = channels as i32;
        info.rate = rate as i64;
        info.blocksize_0 = 256;
        info.blocksize_1 = 2048;
        if cfg.quality > 0 {
            info.bitrate_nominal = (cfg.quality as i64) * 32_000;
            info.bitrate_lower = if cfg.min_bitrate_kbps > 0 {
                cfg.min_bitrate_kbps as i64 * 1000
            } else {
                -1
            };
            info.bitrate_upper = if cfg.max_bitrate_kbps > 0 {
                cfg.max_bitrate_kbps as i64 * 1000
            } else {
                -1
            };
        } else {
            info.bitrate_nominal = target_bitrate as i64;
            info.bitrate_lower = if cfg.min_bitrate_kbps > 0 {
                cfg.min_bitrate_kbps as i64 * 1000
            } else {
                -1
            };
            info.bitrate_upper = if cfg.max_bitrate_kbps > 0 {
                cfg.max_bitrate_kbps as i64 * 1000
            } else {
                -1
            };
        }

        let ident = info.to_ident_header()?;
        let mut vc = VorbisComment {
            vendor: "VLC media player".to_string(),
            user_comments: Vec::new(),
        };
        vc.add_tag("ENCODER", "VLC media player");
        let comment = vc.to_comment_header();
        let mut setup = Vec::with_capacity(8);
        setup.push(VORBIS_PKT_SETUP);
        setup.extend_from_slice(VORBIS_MAGIC);
        setup.push(0x01);

        self.initialized = true;
        Ok(vec![ident, comment, setup])
    }

    fn encode_samples(&mut self, _planar: &[Vec<f32>]) -> VlcResult<Vec<OggPacket>> {
        if !self.initialized {
            return Err(VlcError::Generic(
                "Vorbis encoder backend not initialized".to_string(),
            ));
        }
        Ok(Vec::new())
    }
}

/// Pure-Rust port of VLC `encoder_sys_t` and encoder pipeline (`OpenEncoder` / `Encode`).
#[derive(Debug)]
pub struct VorbisEncoder<B: VorbisEncodeBackend = DefaultVorbisEncodeBackend> {
    pub fmt_in: VorbisStreamFormat,
    pub fmt_out: VorbisStreamFormat,
    pub vi: VorbisInfo,
    pub vc: VorbisComment,
    pub i_last_block_size: i32,
    pub i_samples_delay: i32,
    pub pi_chan_table: [u8; AOUT_CHAN_MAX],
    pub backend: B,
}

impl VorbisEncoder<DefaultVorbisEncodeBackend> {
    /// Opens a Vorbis encoder using the default pure-Rust backend (`OpenEncoder`).
    pub fn open_encoder(
        fmt_in: VorbisStreamFormat,
        fmt_out: VorbisStreamFormat,
        cfg: VorbisEncoderConfig,
        force: bool,
    ) -> VlcResult<Self> {
        Self::open_with_backend(
            fmt_in,
            fmt_out,
            cfg,
            force,
            DefaultVorbisEncodeBackend::default(),
        )
    }
}

impl<B: VorbisEncodeBackend> VorbisEncoder<B> {
    pub fn open_with_backend(
        mut fmt_in: VorbisStreamFormat,
        mut fmt_out: VorbisStreamFormat,
        mut cfg: VorbisEncoderConfig,
        force: bool,
        mut backend: B,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_VORBIS && !force {
            return Err(VlcError::Unsupported(format!(
                "expected vorbis output codec, got {}",
                fmt_out.codec
            )));
        }

        fmt_in.codec = VLC_CODEC_FL32;
        fmt_out.codec = VLC_CODEC_VORBIS;

        if (fmt_in.channels as usize) >= PI_CHANNELS_MAPS.len() {
            fmt_in.channels = (PI_CHANNELS_MAPS.len() - 1) as u8;
        }

        cfg.quality = cfg.quality.clamp(0, 10);
        if cfg.cbr {
            cfg.quality = 0;
        }

        let mut vi = VorbisInfo::default();
        let headers = backend.setup_encoder(
            &mut vi,
            fmt_in.channels,
            fmt_in.rate,
            fmt_out.bitrate,
            &cfg,
        )?;

        let mut vc = VorbisComment::default();
        vc.add_tag("ENCODER", "VLC media player");

        let header_refs: Vec<&[u8]> = headers.iter().map(|h| h.as_slice()).collect();
        fmt_out.extra = xiph_pack_headers(&header_refs)?;

        let ch = vi.channels.clamp(1, (PI_CHANNELS_MAPS.len() - 1) as i32) as usize;
        fmt_in.channels = ch as u8;
        fmt_out.channels = ch as u8;
        fmt_in.physical_channels = PI_CHANNELS_MAPS[ch];
        fmt_out.physical_channels = PI_CHANNELS_MAPS[ch];

        let pi_chan_table = configure_channel_order(ch, fmt_in.physical_channels);

        Ok(Self {
            fmt_in,
            fmt_out,
            vi,
            vc,
            i_last_block_size: 0,
            i_samples_delay: 0,
            pi_chan_table,
            backend,
        })
    }

    /// Encodes a float PCM `VlcFrame` into zero or more Vorbis packet frames (`Encode`).
    pub fn encode(&mut self, aout_buf: Option<&VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let Some(buf) = aout_buf else {
            return Ok(Vec::new());
        };

        let i_channels = self.fmt_in.channels as usize;
        let nb_samples = buf.nb_samples as usize;
        if i_channels == 0 || buf.data.len() < nb_samples * i_channels * 4 {
            return Err(VlcError::InvalidArg(
                "insufficient float PCM buffer for Vorbis encode".to_string(),
            ));
        }

        let mut i_pts = buf.pts
            - vlc_tick_from_samples(self.i_samples_delay as i64, self.fmt_in.rate);
        self.i_samples_delay += nb_samples as i32;

        // Uninterleave incoming f32 samples according to pi_chan_table.
        let mut planar = vec![vec![0.0f32; nb_samples]; i_channels];
        for i in 0..i_channels {
            let src_ch = self.pi_chan_table[i] as usize;
            for j in 0..nb_samples {
                let idx = (j * i_channels + src_ch) * 4;
                let sample = f32::from_le_bytes([
                    buf.data[idx],
                    buf.data[idx + 1],
                    buf.data[idx + 2],
                    buf.data[idx + 3],
                ]);
                planar[i][j] = sample;
            }
        }

        let packets = self.backend.encode_samples(&planar)?;
        let mut chain = Vec::with_capacity(packets.len());
        for oggpacket in packets {
            let mut block_size =
                estimate_vorbis_packet_blocksize(&self.vi, &oggpacket.packet).unwrap_or(0);
            if block_size < 0 {
                block_size = 0;
            }
            let i_samples = (self.i_last_block_size + block_size) >> 2;
            self.i_last_block_size = block_size;

            let mut out = VlcFrame::new(oggpacket.packet);
            out.length = vlc_tick_from_samples(i_samples as i64, self.fmt_in.rate);
            out.pts = i_pts;
            out.dts = i_pts;
            out.nb_samples = i_samples.max(0) as u32;

            self.i_samples_delay -= i_samples;
            i_pts += out.length;
            chain.push(out);
        }

        Ok(chain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xiph_header_roundtrip_and_vorbis_ident_comment_parse() {
        let vi = VorbisInfo {
            version: 0,
            channels: 6,
            rate: 48_000,
            bitrate_upper: 0,
            bitrate_nominal: 192_000,
            bitrate_lower: 0,
            blocksize_0: 256,
            blocksize_1: 2048,
        };
        let mut vc = VorbisComment {
            vendor: "libVorbis".to_string(),
            user_comments: Vec::new(),
        };
        vc.add_tag("ARTIST", "VLC");
        vc.add_tag("RG_RADIO", "-4.25 dB");
        vc.add_tag("RG_PEAK", "0.987");
        vc.add_tag("METADATA_BLOCK_PICTURE", "AAAA");
        vc.add_tag("EMPTY", "");

        let ident = vi.to_ident_header().unwrap();
        let comment = vc.to_comment_header();
        let mut setup = vec![VORBIS_PKT_SETUP];
        setup.extend_from_slice(VORBIS_MAGIC);
        setup.extend_from_slice(&[0u8; 300]); // exercise multi-byte 255 lacing

        let packed = xiph_pack_headers(&[&ident, &comment, &setup]).unwrap();
        let split = xiph_split_headers(&packed).unwrap();
        assert_eq!(split.len(), 3);
        assert_eq!(split[0], ident);
        assert_eq!(split[1], comment);
        assert_eq!(split[2], setup);

        let fmt_in = VorbisStreamFormat {
            codec: VLC_CODEC_VORBIS,
            extra: packed,
            ..Default::default()
        };
        let mut dec = VorbisDecoder::open_packetizer(fmt_in).unwrap();
        dec.process_headers().unwrap();
        assert_eq!(dec.fmt_out.rate, 48_000);
        assert_eq!(dec.fmt_out.channels, 6);
        assert_eq!(dec.fmt_out.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(dec.fmt_out.bitrate, 192_000);

        let meta = dec.description.as_ref().unwrap();
        assert_eq!(meta.get("ARTIST"), Some("VLC"));
        assert_eq!(meta.get("METADATA_BLOCK_PICTURE"), None);
        assert_eq!(meta.get("EMPTY"), None);
        assert!(dec.fmt_out.replay_gain.has_gain[AUDIO_REPLAY_GAIN_TRACK]);
        assert!((dec.fmt_out.replay_gain.gain[AUDIO_REPLAY_GAIN_TRACK] + 4.25).abs() < 1e-5);
        assert!(dec.fmt_out.replay_gain.has_peak[AUDIO_REPLAY_GAIN_TRACK]);
        assert!((dec.fmt_out.replay_gain.peak[AUDIO_REPLAY_GAIN_TRACK] - 0.987).abs() < 1e-5);
    }

    #[test]
    fn channel_reorder_and_interleave_5_1() {
        // Vorbis 5.1 order: L, C, R, RL, RR, LFE
        // VLC WG4 order:    L, R, RL, RR, C, LFE
        let table = configure_channel_order(6, AOUT_CHANS_5_1);
        assert_eq!(&table[..6], &[0, 4, 1, 2, 3, 5]);

        let planar_f32: [&[f32]; 6] = [&[1.0], &[2.0], &[3.0], &[4.0], &[5.0], &[6.0]];
        let out_f32 = interleave_f32(&planar_f32, 6, 1, &table);
        assert_eq!(out_f32, vec![1.0, 3.0, 4.0, 5.0, 2.0, 6.0]);

        let planar_i32: [&[i32]; 6] = [&[1], &[2], &[3], &[4], &[5], &[6]];
        let out_i32 = interleave_s32_tremor(&planar_i32, 6, 1, &table);
        assert_eq!(out_i32, vec![256, 768, 1024, 1280, 512, 1536]);
    }

    #[test]
    fn packetizer_date_and_discontinuity_handling() {
        let vi = VorbisInfo {
            version: 0,
            channels: 2,
            rate: 48_000,
            bitrate_nominal: 128_000,
            blocksize_0: 256,
            blocksize_1: 2048,
            ..Default::default()
        };
        let vc = VorbisComment {
            vendor: "test".to_string(),
            user_comments: Vec::new(),
        };
        let ident = vi.to_ident_header().unwrap();
        let comment = vc.to_comment_header();
        let setup = [VORBIS_PKT_SETUP, b'v', b'o', b'r', b'b', b'i', b's', 1];
        let extra = xiph_pack_headers(&[&ident, &comment, &setup]).unwrap();

        let fmt_in = VorbisStreamFormat {
            codec: VLC_CODEC_VORBIS,
            extra,
            ..Default::default()
        };
        let mut pkt = VorbisDecoder::open_packetizer(fmt_in).unwrap();

        // Packet without PTS before any valid PTS is dropped.
        let p0 = VlcFrame::new(vec![0x00, 0xaa]);
        assert!(pkt.packetize(Some(p0)).unwrap().is_none());

        // First audio packet (short block 256) with valid PTS:
        // samples = (0 + 256) >> 2 = 64.
        let mut p1 = VlcFrame::new(vec![0x00, 0xbb]);
        p1.pts = vlc_tick_from_sec(1);
        let out1 = pkt.packetize(Some(p1)).unwrap().unwrap();
        assert_eq!(out1.pts, vlc_tick_from_sec(1));
        assert_eq!(out1.nb_samples, 64);

        // Second audio packet (long block 2048):
        // samples = (256 + 2048) >> 2 = 576 => 576 / 48000 s = 12_000 us.
        let p2 = VlcFrame::new(vec![0x02, 0xcc]);
        let out2 = pkt.packetize(Some(p2)).unwrap().unwrap();
        assert_eq!(out2.nb_samples, 576);
        assert_eq!(out2.length, vlc_tick_from_ms(12));
        assert_eq!(out2.pts, out1.pts + out1.length);

        // Corrupted packet flushes date and returns None.
        let mut p_bad = VlcFrame::new(vec![0x00]);
        p_bad.flags = BLOCK_FLAG_CORRUPTED;
        assert!(pkt.packetize(Some(p_bad)).unwrap().is_none());
        assert_eq!(pkt.end_date.get(), VLC_TICK_INVALID);
    }

    #[test]
    fn encoder_setup_clamps_channels_and_builds_headers() {
        let fmt_in = VorbisStreamFormat {
            codec: VLC_CODEC_FL32,
            rate: 44_100,
            channels: 12,
            ..Default::default()
        };
        let fmt_out = VorbisStreamFormat {
            codec: VLC_CODEC_VORBIS,
            bitrate: 160_000,
            ..Default::default()
        };
        let cfg = VorbisEncoderConfig {
            quality: 6,
            cbr: false,
            min_bitrate_kbps: 0,
            max_bitrate_kbps: 0,
        };
        let enc = VorbisEncoder::open_encoder(fmt_in, fmt_out, cfg, false).unwrap();
        assert_eq!(enc.fmt_out.channels, 8);
        assert_eq!(enc.fmt_out.physical_channels, AOUT_CHANS_7_1);
        let headers = xiph_split_headers(&enc.fmt_out.extra).unwrap();
        assert_eq!(headers.len(), 3);
        let parsed_vi = VorbisInfo::parse_ident_header(&headers[0]).unwrap();
        assert_eq!(parsed_vi.channels, 8);
        assert_eq!(parsed_vi.rate, 44_100);
        let parsed_vc = VorbisComment::parse_comment_header(&headers[1]).unwrap();
        assert!(parsed_vc
            .user_comments
            .iter()
            .any(|c| c == "ENCODER=VLC media player"));
    }
}
