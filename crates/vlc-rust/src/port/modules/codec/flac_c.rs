//! Pure-Rust port of `videolan/vlc` `modules/codec/flac.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/codec/flac.c` (FLAC audio decoder and encoder module)
//! - Original authors: Gildas Bazin <gbazin@videolan.org>,
//!   Sigmund Augdal Helberg <dnumgis@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module is 100% self-contained safe pure Rust using only `std` and
//! `crate::prelude::*`. It ports VLC's FLAC decoder/encoder descriptors,
//! channel layout & WAVEFORMATEXTENSIBLE remapping, WG4 channel reordering,
//! 32-bit sample interleaving, Bresenham `date_t` timestamp tracking, header
//! reconstruction, error/state diagnostics, and a spec-compliant pure-Rust
//! FLAC metadata/frame decoder and encoder.

use crate::prelude::*;

// ============================================================================
// Codec FourCCs, Frame Flags, and Format Constants
// ============================================================================

/// FourCC for FLAC compressed audio (`'flac'`).
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");

/// FourCC for native-endian signed 32-bit PCM (`'s32l'` or `'s32b'`).
pub const VLC_CODEC_S32N: VlcFourcc = if cfg!(target_endian = "big") {
    VlcFourcc::from_bytes(*b"s32b")
} else {
    VlcFourcc::from_bytes(*b"s32l")
};

/// FourCC for native-endian signed 16-bit PCM (`'s16l'` or `'s16b'`).
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "big") {
    VlcFourcc::from_bytes(*b"s16b")
} else {
    VlcFourcc::from_bytes(*b"s16l")
};

/// Frame discontinuity flag (`VLC_FRAME_FLAG_DISCONTINUITY` / `BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame header flag (`VLC_FRAME_FLAG_HEADER`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
/// Frame corrupted flag (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Maximum channel count supported by FLAC (`FLAC__MAX_CHANNELS`).
pub const FLAC_MAX_CHANNELS: usize = 8;

/// Byte length of a FLAC `STREAMINFO` metadata block payload (`STREAMINFO_SIZE`).
pub const STREAMINFO_SIZE: usize = 34;

/// Four-byte FLAC stream marker (`"fLaC"`).
pub const FLAC_STREAM_MARKER: [u8; 4] = *b"fLaC";

/// Maximum mapped audio channels in VLC (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

// ============================================================================
// VLC Audio Channel Masks & WAVEFORMATEXTENSIBLE Mapping
// ============================================================================

/// Bitfield of physical audio channels (`vlc_channel_mask`).
pub type VlcChannelMask = u16;

pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_1_MIDDLE: VlcChannelMask =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

// Microsoft WAVEFORMATEXTENSIBLE speaker definitions (`vlc_codecs.h`).
pub const WAVE_SPEAKER_FRONT_LEFT: u32 = 0x1;
pub const WAVE_SPEAKER_FRONT_RIGHT: u32 = 0x2;
pub const WAVE_SPEAKER_FRONT_CENTER: u32 = 0x4;
pub const WAVE_SPEAKER_LOW_FREQUENCY: u32 = 0x8;
pub const WAVE_SPEAKER_BACK_LEFT: u32 = 0x10;
pub const WAVE_SPEAKER_BACK_RIGHT: u32 = 0x20;
pub const WAVE_SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x40;
pub const WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x80;
pub const WAVE_SPEAKER_BACK_CENTER: u32 = 0x100;
pub const WAVE_SPEAKER_SIDE_LEFT: u32 = 0x200;
pub const WAVE_SPEAKER_SIDE_RIGHT: u32 = 0x400;
pub const WAVE_SPEAKER_TOP_CENTER: u32 = 0x800;
pub const WAVE_SPEAKER_TOP_FRONT_LEFT: u32 = 0x1000;
pub const WAVE_SPEAKER_TOP_FRONT_CENTER: u32 = 0x2000;
pub const WAVE_SPEAKER_TOP_FRONT_RIGHT: u32 = 0x4000;

/// Mapping table between `WAVE_SPEAKER_*` and `AOUT_CHAN_*` (`windows_audio_commons.h`).
pub const WFX_REMAPPING: &[(u32, VlcChannelMask)] = &[
    (WAVE_SPEAKER_FRONT_LEFT, AOUT_CHAN_LEFT),
    (WAVE_SPEAKER_FRONT_RIGHT, AOUT_CHAN_RIGHT),
    (WAVE_SPEAKER_FRONT_CENTER, AOUT_CHAN_CENTER),
    (WAVE_SPEAKER_LOW_FREQUENCY, AOUT_CHAN_LFE),
    (WAVE_SPEAKER_BACK_LEFT, AOUT_CHAN_REARLEFT),
    (WAVE_SPEAKER_BACK_RIGHT, AOUT_CHAN_REARRIGHT),
    (WAVE_SPEAKER_FRONT_LEFT_OF_CENTER, AOUT_CHAN_FRONT_LEFT_CENTER),
    (WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER, AOUT_CHAN_FRONT_RIGHT_CENTER),
    (WAVE_SPEAKER_BACK_CENTER, AOUT_CHAN_REARCENTER),
    (WAVE_SPEAKER_SIDE_LEFT, AOUT_CHAN_MIDDLELEFT),
    (WAVE_SPEAKER_SIDE_RIGHT, AOUT_CHAN_MIDDLERIGHT),
    (WAVE_SPEAKER_TOP_CENTER, AOUT_CHAN_TOP_CENTER),
    (WAVE_SPEAKER_TOP_FRONT_LEFT, AOUT_CHAN_TOP_FRONT_LEFT),
    (WAVE_SPEAKER_TOP_FRONT_CENTER, AOUT_CHAN_TOP_FRONT_CENTER),
    (WAVE_SPEAKER_TOP_FRONT_RIGHT, AOUT_CHAN_TOP_FRONT_RIGHT),
];

/// Converts a Windows `WAVEFORMATEXTENSIBLE` speaker bitmask to VLC's `VlcChannelMask`.
pub fn windows_speakers_to_vlc(dw_channel_mask: u32) -> VlcChannelMask {
    let mut physical_channels: VlcChannelMask = 0;
    for &(wav_ch, vlc_ch) in WFX_REMAPPING {
        if (dw_channel_mask & wav_ch) != 0 {
            physical_channels |= vlc_ch;
        }
    }
    physical_channels
}

/// Converts VLC's `VlcChannelMask` back to a Windows `WAVEFORMATEXTENSIBLE` speaker bitmask.
pub fn vlc_to_windows_speakers(mask: VlcChannelMask) -> u32 {
    let mut dw_channel_mask: u32 = 0;
    for &(wav_ch, vlc_ch) in WFX_REMAPPING {
        if (mask & vlc_ch) != 0 {
            dw_channel_mask |= wav_ch;
        }
    }
    dw_channel_mask
}

/// VLC internal WG4 audio channel order (`pi_vlc_chan_order_wg4`, 0-terminated).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX + 1] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_REARCENTER as u32,
    AOUT_CHAN_FRONT_LEFT_CENTER as u32,
    AOUT_CHAN_FRONT_RIGHT_CENTER as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_LFE as u32,
    AOUT_CHAN_TOP_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_LEFT as u32,
    AOUT_CHAN_TOP_FRONT_RIGHT as u32,
    0,
];

/// WAVEFORMATEXTENSIBLE channel order expressed as VLC channel bits (`vlc_wave_channel_order`).
pub const VLC_WAVE_CHANNEL_ORDER: [u32; AOUT_CHAN_MAX + 1] = [
    AOUT_CHAN_LEFT as u32,
    AOUT_CHAN_RIGHT as u32,
    AOUT_CHAN_CENTER as u32,
    AOUT_CHAN_LFE as u32,
    AOUT_CHAN_REARLEFT as u32,
    AOUT_CHAN_REARRIGHT as u32,
    AOUT_CHAN_FRONT_LEFT_CENTER as u32,
    AOUT_CHAN_FRONT_RIGHT_CENTER as u32,
    AOUT_CHAN_REARCENTER as u32,
    AOUT_CHAN_MIDDLELEFT as u32,
    AOUT_CHAN_MIDDLERIGHT as u32,
    AOUT_CHAN_TOP_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_LEFT as u32,
    AOUT_CHAN_TOP_FRONT_CENTER as u32,
    AOUT_CHAN_TOP_FRONT_RIGHT as u32,
    0,
];

/// Computes the channel permutation table needed to go from `chans_in` to `chans_out`.
///
/// Mirrors `aout_CheckChannelReorder()` from `src/audio_output/common.c`:
/// populates `table[0..channels]` with destination indices for each input channel,
/// and returns `channels` if any permutation is non-identity or `0` if already ordered
/// (or if an input channel bit cannot be mapped).
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8],
) -> usize {
    let chans_in = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let mut channels = 0usize;

    for &chan in chans_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in chans_out {
            if out_chan == 0 {
                break;
            }
            if out_chan == chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found {
            return 0;
        }
        if channels < table.len() {
            table[channels] = index_out;
        }
        channels += 1;
    }

    for (i, &val) in table.iter().take(channels).enumerate() {
        if val as usize != i {
            return channels;
        }
    }
    0
}

/// Default FLAC-to-VLC channel mask map indexed by channel count (`pi_channels_maps`).
pub const PI_CHANNELS_MAPS: [VlcChannelMask; FLAC_MAX_CHANNELS + 1] = [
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

/// Default FLAC-to-WG4 source-index channel reorder table (`ppi_reorder`).
pub const PPI_REORDER: [[u8; FLAC_MAX_CHANNELS]; FLAC_MAX_CHANNELS + 1] = [
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0],
    [0, 1, 0, 0, 0, 0, 0, 0],
    [0, 1, 2, 0, 0, 0, 0, 0],
    [0, 1, 2, 3, 0, 0, 0, 0],
    [0, 1, 3, 4, 2, 0, 0, 0],
    [0, 1, 4, 5, 2, 3, 0, 0],
    [0, 1, 5, 6, 4, 2, 3, 0],
    [0, 1, 6, 7, 4, 5, 2, 3],
];

// ============================================================================
// Core Audio Format, Date Tracking, and Diagnostic Structures
// ============================================================================

/// Audio sample format descriptor (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormat {
    pub codec: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub bitspersample: u32,
    pub channels: u8,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            codec: VlcFourcc::default(),
            rate: 0,
            physical_channels: 0,
            bitspersample: 0,
            channels: 0,
        }
    }
}

/// Elementary stream format descriptor (`es_format_t` subset for audio codecs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsAudioFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

impl EsAudioFormat {
    pub fn new(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            audio: AudioFormat {
                codec,
                ..AudioFormat::default()
            },
            extra: Vec::new(),
        }
    }
}

/// Exact Bresenham sample-rate timestamp accumulator (`date_t` from `vlc_tick.h`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl VlcDate {
    pub fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num > 0 {
            let scaled = (self.remainder as u64) * (divider_num as u64) / (self.divider_num as u64);
            self.remainder = scaled as u32;
        } else {
            self.remainder = 0;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend =
            (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u32;

        self.date = self.date.saturating_add(quot);
        self.remainder = self.remainder.saturating_add(rem);

        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }
        self.date
    }
}

/// Converts a sample count at `samp_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / samp_rate as i128) as VlcTick
}

/// Log severity matching VLC's `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Diagnostic log record emitted by the FLAC decoder or encoder.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DiagnosticMessage {
    pub level: LogLevel,
    pub message: String,
}

/// Decoder block processing status (`VLCDEC_SUCCESS`, `VLCDEC_ECRITICAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeStatus {
    Success,
    Critical,
}

// ============================================================================
// FLAC Metadata, State, and Error Types
// ============================================================================

/// FLAC `STREAMINFO` metadata block (`FLAC__StreamMetadata_StreamInfo`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlacStreamInfo {
    pub min_blocksize: u32,
    pub max_blocksize: u32,
    pub min_framesize: u32,
    pub max_framesize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub total_samples: u64,
    pub md5sum: [u8; 16],
}

impl FlacStreamInfo {
    /// Parses a 34-byte raw FLAC `STREAMINFO` block.
    pub fn parse(data: &[u8]) -> VlcResult<Self> {
        if data.len() < STREAMINFO_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "STREAMINFO too short: {} < {STREAMINFO_SIZE}",
                data.len()
            )));
        }
        let min_blocksize = u16::from_be_bytes([data[0], data[1]]) as u32;
        let max_blocksize = u16::from_be_bytes([data[2], data[3]]) as u32;
        let min_framesize = ((data[4] as u32) << 16) | ((data[5] as u32) << 8) | (data[6] as u32);
        let max_framesize = ((data[7] as u32) << 16) | ((data[8] as u32) << 8) | (data[9] as u32);

        // Bytes 10..18 hold 20-bit sample_rate, 3-bit (channels-1), 5-bit (bps-1), 36-bit total_samples.
        let packed = u64::from_be_bytes([
            data[10], data[11], data[12], data[13], data[14], data[15], data[16], data[17],
        ]);
        let sample_rate = ((packed >> 44) & 0xF_FFFF) as u32;
        let channels = (((packed >> 41) & 0x7) as u32) + 1;
        let bits_per_sample = (((packed >> 36) & 0x1F) as u32) + 1;
        let total_samples = packed & 0xF_FFFF_FFFF;

        let mut md5sum = [0u8; 16];
        md5sum.copy_from_slice(&data[18..34]);

        Ok(Self {
            min_blocksize,
            max_blocksize,
            min_framesize,
            max_framesize,
            sample_rate,
            channels,
            bits_per_sample,
            total_samples,
            md5sum,
        })
    }

    /// Serializes this `STREAMINFO` into a 34-byte payload.
    pub fn to_payload(&self) -> [u8; STREAMINFO_SIZE] {
        let mut out = [0u8; STREAMINFO_SIZE];
        let min_bs = (self.min_blocksize.min(u16::MAX as u32)) as u16;
        let max_bs = (self.max_blocksize.min(u16::MAX as u32)) as u16;
        out[0..2].copy_from_slice(&min_bs.to_be_bytes());
        out[2..4].copy_from_slice(&max_bs.to_be_bytes());

        out[4] = ((self.min_framesize >> 16) & 0xFF) as u8;
        out[5] = ((self.min_framesize >> 8) & 0xFF) as u8;
        out[6] = (self.min_framesize & 0xFF) as u8;
        out[7] = ((self.max_framesize >> 16) & 0xFF) as u8;
        out[8] = ((self.max_framesize >> 8) & 0xFF) as u8;
        out[9] = (self.max_framesize & 0xFF) as u8;

        let sr = (self.sample_rate as u64) & 0xF_FFFF;
        let ch = (self.channels.saturating_sub(1) as u64) & 0x7;
        let bps = (self.bits_per_sample.saturating_sub(1) as u64) & 0x1F;
        let tot = self.total_samples & 0xF_FFFF_FFFF;
        let packed = (sr << 44) | (ch << 41) | (bps << 36) | tot;
        out[10..18].copy_from_slice(&packed.to_be_bytes());
        out[18..34].copy_from_slice(&self.md5sum);
        out
    }

    /// Serializes `"fLaC"` + 4-byte metadata block header + 34-byte `STREAMINFO` (42 bytes).
    pub fn to_extradata(&self, is_last_block: bool) -> [u8; STREAMINFO_SIZE + 8] {
        let mut extra = [0u8; STREAMINFO_SIZE + 8];
        extra[0..4].copy_from_slice(&FLAC_STREAM_MARKER);
        extra[4] = if is_last_block { 0x80 } else { 0x00 };
        extra[5] = 0;
        extra[6] = 0;
        extra[7] = STREAMINFO_SIZE as u8;
        extra[8..42].copy_from_slice(&self.to_payload());
        extra
    }
}

/// Single FLAC Vorbis comment entry (`FLAC__StreamMetadata_VorbisComment_Entry`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacVorbisCommentEntry {
    pub entry: Vec<u8>,
}

impl FlacVorbisCommentEntry {
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.entry).ok()
    }
}

/// FLAC Vorbis comment metadata block (`FLAC__StreamMetadata_VorbisComment`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FlacVorbisComment {
    pub vendor_string: Vec<u8>,
    pub comments: Vec<FlacVorbisCommentEntry>,
}

impl FlacVorbisComment {
    /// Parses a raw FLAC `VORBIS_COMMENT` metadata block payload.
    pub fn parse(data: &[u8]) -> VlcResult<Self> {
        if data.len() < 8 {
            return Err(VlcError::InvalidArg("VORBIS_COMMENT too short".into()));
        }
        let mut pos = 0usize;
        let vendor_len = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
            as usize;
        pos += 4;
        if pos + vendor_len + 4 > data.len() {
            return Err(VlcError::InvalidArg("VORBIS_COMMENT vendor truncated".into()));
        }
        let vendor_string = data[pos..pos + vendor_len].to_vec();
        pos += vendor_len;

        let num_comments =
            u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
        pos += 4;

        let mut comments = Vec::with_capacity(num_comments.min(1024));
        for _ in 0..num_comments {
            if pos + 4 > data.len() {
                return Err(VlcError::InvalidArg("VORBIS_COMMENT entry header truncated".into()));
            }
            let len =
                u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
                    as usize;
            pos += 4;
            if pos + len > data.len() {
                return Err(VlcError::InvalidArg("VORBIS_COMMENT entry truncated".into()));
            }
            comments.push(FlacVorbisCommentEntry {
                entry: data[pos..pos + len].to_vec(),
            });
            pos += len;
        }

        Ok(Self {
            vendor_string,
            comments,
        })
    }
}

/// FLAC metadata block variants (`FLAC__MetadataType`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacMetadata {
    StreamInfo(FlacStreamInfo),
    Padding(usize),
    Application { id: [u8; 4], data: Vec<u8> },
    SeekTable(Vec<u8>),
    VorbisComment(FlacVorbisComment),
    CueSheet(Vec<u8>),
    Picture(Vec<u8>),
    Unknown { block_type: u8, data: Vec<u8> },
}

/// FLAC stream decoder state (`FLAC__StreamDecoderState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FlacStreamDecoderState {
    SearchForMetadata,
    ReadMetadata,
    SearchForFrameSync,
    ReadFrame,
    EndOfStream,
    OggError,
    SeekError,
    Aborted,
    UnparseableStream,
    MemoryAllocationError,
    AlreadyInitialized,
    InvalidCallback,
    Uninitialized,
}

/// FLAC stream decoder error status (`FLAC__StreamDecoderErrorStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FlacStreamDecoderErrorStatus {
    LostSync,
    BadHeader,
    FrameCrcMismatch,
    UnparseableStream,
}

/// FLAC decoder write callback status (`FLAC__StreamDecoderWriteStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FlacStreamDecoderWriteStatus {
    Continue,
    Abort,
}

/// FLAC decoder read callback status (`FLAC__StreamDecoderReadStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FlacStreamDecoderReadStatus {
    Continue,
    EndOfStream,
    Abort,
}

/// FLAC encoder write callback status (`FLAC__StreamEncoderWriteStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FlacStreamEncoderWriteStatus {
    Ok,
    FatalError,
}

/// FLAC channel assignment mode from frame header.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FlacChannelAssignment {
    Independent,
    LeftSide,
    RightSide,
    MidSide,
}

/// Parsed FLAC frame header (`FLAC__FrameHeader`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacFrameHeader {
    pub blocksize: u32,
    pub sample_rate: u32,
    pub channels: u32,
    pub channel_assignment: FlacChannelAssignment,
    pub bits_per_sample: u32,
    pub variable_blocksize: bool,
    pub number: u64,
    pub crc: u8,
}

// ============================================================================
// Pure-Rust FLAC Bitstream Helpers, CRCs, Frame Decoder & Encoder
// ============================================================================

/// Computes FLAC 8-bit header CRC (`x^8 + x^2 + x + 1`, poly `0x07`).
pub fn flac_crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Computes FLAC 16-bit frame CRC (`x^16 + x^15 + x^2 + 1`, poly `0x8005`).
pub fn flac_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn bits_left(&self) -> usize {
        self.data.len().saturating_mul(8).saturating_sub(self.bit_pos)
    }

    fn read_bit(&mut self) -> Result<u32, FlacStreamDecoderErrorStatus> {
        if self.bit_pos >= self.data.len() * 8 {
            return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
        }
        let byte = self.data[self.bit_pos >> 3];
        let bit = (byte >> (7 - (self.bit_pos & 7))) & 1;
        self.bit_pos += 1;
        Ok(bit as u32)
    }

    fn read_bits(&mut self, n: u32) -> Result<u32, FlacStreamDecoderErrorStatus> {
        if n == 0 {
            return Ok(0);
        }
        if n > 32 || self.bits_left() < n as usize {
            return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
        }
        let mut val: u32 = 0;
        for _ in 0..n {
            val = (val << 1) | self.read_bit()?;
        }
        Ok(val)
    }

    fn read_signed_bits(&mut self, n: u32) -> Result<i32, FlacStreamDecoderErrorStatus> {
        if n == 0 {
            return Ok(0);
        }
        let u = self.read_bits(n)?;
        if n == 32 {
            Ok(u as i32)
        } else {
            let sign_bit = 1u32 << (n - 1);
            if (u & sign_bit) != 0 {
                Ok((u | !((1u32 << n) - 1)) as i32)
            } else {
                Ok(u as i32)
            }
        }
    }

    fn read_unary(&mut self) -> Result<u32, FlacStreamDecoderErrorStatus> {
        let mut count = 0u32;
        loop {
            if self.read_bit()? == 1 {
                return Ok(count);
            }
            count += 1;
            if count > 1_000_000 {
                return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
            }
        }
    }

    fn align_to_byte(&mut self) {
        let rem = self.bit_pos & 7;
        if rem != 0 {
            self.bit_pos += 8 - rem;
        }
    }

    fn byte_offset(&self) -> usize {
        self.bit_pos >> 3
    }

    fn read_byte(&mut self) -> Result<u8, FlacStreamDecoderErrorStatus> {
        debug_assert_eq!(self.bit_pos & 7, 0);
        let idx = self.byte_offset();
        if idx >= self.data.len() {
            return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
        }
        self.bit_pos += 8;
        Ok(self.data[idx])
    }
}

struct BitWriter {
    buf: Vec<u8>,
    cur: u8,
    bits_in_cur: u8,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            buf: Vec::new(),
            cur: 0,
            bits_in_cur: 0,
        }
    }

    fn write_bits(&mut self, val: u64, n: u32) {
        for shift in (0..n).rev() {
            let bit = ((val >> shift) & 1) as u8;
            self.cur = (self.cur << 1) | bit;
            self.bits_in_cur += 1;
            if self.bits_in_cur == 8 {
                self.buf.push(self.cur);
                self.cur = 0;
                self.bits_in_cur = 0;
            }
        }
    }

    fn write_signed_bits(&mut self, val: i32, n: u32) {
        let mask = if n == 32 {
            u32::MAX
        } else {
            (1u32 << n) - 1
        };
        self.write_bits(((val as u32) & mask) as u64, n);
    }

    fn align_to_byte(&mut self) {
        if self.bits_in_cur > 0 {
            self.cur <<= 8 - self.bits_in_cur;
            self.buf.push(self.cur);
            self.cur = 0;
            self.bits_in_cur = 0;
        }
    }

    fn finish(mut self) -> Vec<u8> {
        self.align_to_byte();
        self.buf
    }
}

fn read_utf8_uint64(r: &mut BitReader<'_>) -> Result<u64, FlacStreamDecoderErrorStatus> {
    let b0 = r.read_byte()?;
    if (b0 & 0x80) == 0 {
        return Ok(b0 as u64);
    }
    let ones = b0.leading_ones() as usize;
    if !(2..=7).contains(&ones) {
        return Err(FlacStreamDecoderErrorStatus::BadHeader);
    }
    let mut val = (b0 & ((1u8 << (7 - ones)) - 1)) as u64;
    for _ in 1..ones {
        let bx = r.read_byte()?;
        if (bx & 0xC0) != 0x80 {
            return Err(FlacStreamDecoderErrorStatus::BadHeader);
        }
        val = (val << 6) | ((bx & 0x3F) as u64);
    }
    Ok(val)
}

fn write_utf8_uint64(w: &mut BitWriter, v: u64) {
    if v < 0x80 {
        w.write_bits(v, 8);
    } else if v < 0x800 {
        w.write_bits(0xC0 | (v >> 6), 8);
        w.write_bits(0x80 | (v & 0x3F), 8);
    } else if v < 0x10000 {
        w.write_bits(0xE0 | (v >> 12), 8);
        w.write_bits(0x80 | ((v >> 6) & 0x3F), 8);
        w.write_bits(0x80 | (v & 0x3F), 8);
    } else if v < 0x20_0000 {
        w.write_bits(0xF0 | (v >> 18), 8);
        w.write_bits(0x80 | ((v >> 12) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 6) & 0x3F), 8);
        w.write_bits(0x80 | (v & 0x3F), 8);
    } else if v < 0x400_0000 {
        w.write_bits(0xF8 | (v >> 24), 8);
        w.write_bits(0x80 | ((v >> 18) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 12) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 6) & 0x3F), 8);
        w.write_bits(0x80 | (v & 0x3F), 8);
    } else if v < 0x8000_0000 {
        w.write_bits(0xFC | (v >> 30), 8);
        w.write_bits(0x80 | ((v >> 24) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 18) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 12) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 6) & 0x3F), 8);
        w.write_bits(0x80 | (v & 0x3F), 8);
    } else {
        w.write_bits(0xFE, 8);
        w.write_bits(0x80 | ((v >> 30) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 24) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 18) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 12) & 0x3F), 8);
        w.write_bits(0x80 | ((v >> 6) & 0x3F), 8);
        w.write_bits(0x80 | (v & 0x3F), 8);
    }
}

fn decode_residual(
    r: &mut BitReader<'_>,
    blocksize: usize,
    predictor_order: usize,
    out: &mut [i32],
) -> Result<(), FlacStreamDecoderErrorStatus> {
    let coding_method = r.read_bits(2)?;
    if coding_method > 1 {
        return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
    }
    let param_bits = if coding_method == 0 { 4 } else { 5 };
    let escape_code = if coding_method == 0 { 15 } else { 31 };

    let partition_order = r.read_bits(4)? as usize;
    let partitions = 1usize << partition_order;
    if blocksize < predictor_order || (blocksize % partitions) != 0 {
        return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
    }
    let partition_samples = blocksize / partitions;
    if partition_samples < predictor_order {
        return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
    }

    let mut idx = predictor_order;
    for p in 0..partitions {
        let count = if p == 0 {
            partition_samples - predictor_order
        } else {
            partition_samples
        };
        let rice_param = r.read_bits(param_bits)?;
        if rice_param == escape_code {
            let bps = r.read_bits(5)?;
            for _ in 0..count {
                out[idx] = r.read_signed_bits(bps)?;
                idx += 1;
            }
        } else {
            for _ in 0..count {
                let q = r.read_unary()?;
                let rem = r.read_bits(rice_param)?;
                let folded = (q << rice_param) | rem;
                let signed = ((folded >> 1) as i32) ^ -((folded & 1) as i32);
                out[idx] = signed;
                idx += 1;
            }
        }
    }
    Ok(())
}

fn decode_subframe(
    r: &mut BitReader<'_>,
    blocksize: usize,
    bps: u32,
    out: &mut [i32],
) -> Result<(), FlacStreamDecoderErrorStatus> {
    let zero_bit = r.read_bit()?;
    if zero_bit != 0 {
        return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
    }
    let subframe_type = r.read_bits(6)?;
    let has_wasted = r.read_bit()? != 0;
    let wasted_bits = if has_wasted { r.read_unary()? + 1 } else { 0 };
    if wasted_bits >= bps {
        return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
    }
    let effective_bps = bps - wasted_bits;

    if subframe_type == 0 {
        // CONSTANT
        let val = r.read_signed_bits(effective_bps)?;
        for s in out.iter_mut().take(blocksize) {
            *s = val;
        }
    } else if subframe_type == 1 {
        // VERBATIM
        for s in out.iter_mut().take(blocksize) {
            *s = r.read_signed_bits(effective_bps)?;
        }
    } else if (0b001000..=0b001100).contains(&subframe_type) {
        // FIXED
        let order = (subframe_type & 0x07) as usize;
        if order > blocksize {
            return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
        }
        for s in out.iter_mut().take(order) {
            *s = r.read_signed_bits(effective_bps)?;
        }
        decode_residual(r, blocksize, order, out)?;
        match order {
            0 => {}
            1 => {
                for i in 1..blocksize {
                    out[i] = out[i].wrapping_add(out[i - 1]);
                }
            }
            2 => {
                for i in 2..blocksize {
                    let pred = out[i - 1].wrapping_mul(2).wrapping_sub(out[i - 2]);
                    out[i] = out[i].wrapping_add(pred);
                }
            }
            3 => {
                for i in 3..blocksize {
                    let pred = out[i - 1]
                        .wrapping_sub(out[i - 2])
                        .wrapping_mul(3)
                        .wrapping_add(out[i - 3]);
                    out[i] = out[i].wrapping_add(pred);
                }
            }
            4 => {
                for i in 4..blocksize {
                    let pred = (out[i - 1] as i64) * 4
                        - (out[i - 2] as i64) * 6
                        + (out[i - 3] as i64) * 4
                        - (out[i - 4] as i64);
                    out[i] = out[i].wrapping_add(pred as i32);
                }
            }
            _ => return Err(FlacStreamDecoderErrorStatus::UnparseableStream),
        }
    } else if (0b100000..=0b111111).contains(&subframe_type) {
        // LPC
        let order = ((subframe_type & 0x1F) + 1) as usize;
        if order > blocksize {
            return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
        }
        for s in out.iter_mut().take(order) {
            *s = r.read_signed_bits(effective_bps)?;
        }
        let qlp_prec = r.read_bits(4)? + 1;
        if qlp_prec == 16 {
            return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
        }
        let qlp_shift = r.read_signed_bits(5)?;
        let mut coeffs = [0i32; 32];
        for c in coeffs.iter_mut().take(order) {
            *c = r.read_signed_bits(qlp_prec)?;
        }
        decode_residual(r, blocksize, order, out)?;
        for i in order..blocksize {
            let mut sum: i64 = 0;
            for j in 0..order {
                sum += (coeffs[j] as i64) * (out[i - j - 1] as i64);
            }
            let pred = if qlp_shift >= 0 {
                (sum >> (qlp_shift as u32)) as i32
            } else {
                (sum << ((-qlp_shift) as u32)) as i32
            };
            out[i] = out[i].wrapping_add(pred);
        }
    } else {
        return Err(FlacStreamDecoderErrorStatus::UnparseableStream);
    }

    if wasted_bits > 0 {
        for s in out.iter_mut().take(blocksize) {
            *s = s.wrapping_shl(wasted_bits);
        }
    }

    Ok(())
}

fn decode_flac_frame(
    data: &[u8],
    stream_info: Option<&FlacStreamInfo>,
) -> Result<(FlacFrameHeader, Vec<Vec<i32>>, usize), FlacStreamDecoderErrorStatus> {
    if data.len() < 6 {
        return Err(FlacStreamDecoderErrorStatus::LostSync);
    }

    // Search for 14-bit sync code 0x3FFE (`0xFF` followed by `0xF8..=0xFF`, reserved bit 0).
    let mut sync_pos = None;
    for i in 0..data.len() - 1 {
        if data[i] == 0xFF && (data[i + 1] & 0xFC) == 0xF8 {
            sync_pos = Some(i);
            break;
        }
    }
    let start = sync_pos.ok_or(FlacStreamDecoderErrorStatus::LostSync)?;
    let frame_slice = &data[start..];
    let mut r = BitReader::new(frame_slice);

    let sync = r.read_bits(14)?;
    if sync != 0x3FFE {
        return Err(FlacStreamDecoderErrorStatus::LostSync);
    }
    if r.read_bit()? != 0 {
        return Err(FlacStreamDecoderErrorStatus::BadHeader);
    }
    let variable_blocksize = r.read_bit()? != 0;
    let bs_code = r.read_bits(4)?;
    let sr_code = r.read_bits(4)?;
    let ch_code = r.read_bits(4)?;
    let bps_code = r.read_bits(3)?;
    if r.read_bit()? != 0 {
        return Err(FlacStreamDecoderErrorStatus::BadHeader);
    }

    let number = read_utf8_uint64(&mut r)?;

    let blocksize = match bs_code {
        0 => return Err(FlacStreamDecoderErrorStatus::BadHeader),
        1 => 192,
        2..=5 => 576u32 << (bs_code - 2),
        6 => r.read_byte()? as u32 + 1,
        7 => {
            let hi = r.read_byte()? as u32;
            let lo = r.read_byte()? as u32;
            ((hi << 8) | lo) + 1
        }
        8..=15 => 256u32 << (bs_code - 8),
        _ => return Err(FlacStreamDecoderErrorStatus::BadHeader),
    };

    let sample_rate = match sr_code {
        0 => stream_info.map(|s| s.sample_rate).unwrap_or(0),
        1 => 88_200,
        2 => 176_400,
        3 => 192_000,
        4 => 8_000,
        5 => 16_000,
        6 => 22_050,
        7 => 24_000,
        8 => 32_000,
        9 => 44_100,
        10 => 48_000,
        11 => 96_000,
        12 => (r.read_byte()? as u32) * 1_000,
        13 => {
            let hi = r.read_byte()? as u32;
            let lo = r.read_byte()? as u32;
            (hi << 8) | lo
        }
        14 => {
            let hi = r.read_byte()? as u32;
            let lo = r.read_byte()? as u32;
            ((hi << 8) | lo) * 10
        }
        _ => return Err(FlacStreamDecoderErrorStatus::BadHeader),
    };

    let (channels, channel_assignment) = match ch_code {
        0..=7 => (ch_code + 1, FlacChannelAssignment::Independent),
        8 => (2, FlacChannelAssignment::LeftSide),
        9 => (2, FlacChannelAssignment::RightSide),
        10 => (2, FlacChannelAssignment::MidSide),
        _ => return Err(FlacStreamDecoderErrorStatus::BadHeader),
    };

    let bits_per_sample = match bps_code {
        0 => stream_info.map(|s| s.bits_per_sample).unwrap_or(0),
        1 => 8,
        2 => 12,
        3 => return Err(FlacStreamDecoderErrorStatus::BadHeader),
        4 => 16,
        5 => 20,
        6 => 24,
        7 => 32,
        _ => return Err(FlacStreamDecoderErrorStatus::BadHeader),
    };

    if bits_per_sample == 0 {
        return Err(FlacStreamDecoderErrorStatus::BadHeader);
    }

    let hdr_len = r.byte_offset();
    let hdr_crc = r.read_byte()?;
    if flac_crc8(&frame_slice[..hdr_len]) != hdr_crc {
        return Err(FlacStreamDecoderErrorStatus::BadHeader);
    }

    let mut channels_buf = vec![vec![0i32; blocksize as usize]; channels as usize];
    for ch in 0..channels as usize {
        let ch_bps = match (channel_assignment, ch) {
            (FlacChannelAssignment::LeftSide, 1) => bits_per_sample + 1,
            (FlacChannelAssignment::RightSide, 0) => bits_per_sample + 1,
            (FlacChannelAssignment::MidSide, 1) => bits_per_sample + 1,
            _ => bits_per_sample,
        };
        decode_subframe(&mut r, blocksize as usize, ch_bps, &mut channels_buf[ch])?;
    }

    // Channel decorrelation for stereo side modes.
    match channel_assignment {
        FlacChannelAssignment::Independent => {}
        FlacChannelAssignment::LeftSide => {
            for i in 0..blocksize as usize {
                channels_buf[1][i] = channels_buf[0][i].wrapping_sub(channels_buf[1][i]);
            }
        }
        FlacChannelAssignment::RightSide => {
            for i in 0..blocksize as usize {
                channels_buf[0][i] = channels_buf[0][i].wrapping_add(channels_buf[1][i]);
            }
        }
        FlacChannelAssignment::MidSide => {
            for i in 0..blocksize as usize {
                let side = channels_buf[1][i] as i64;
                let mut mid = (channels_buf[0][i] as i64) << 1;
                mid |= side & 1;
                channels_buf[0][i] = ((mid + side) >> 1) as i32;
                channels_buf[1][i] = ((mid - side) >> 1) as i32;
            }
        }
    }

    r.align_to_byte();
    let crc_offset = r.byte_offset();
    let crc_hi = r.read_byte()? as u16;
    let crc_lo = r.read_byte()? as u16;
    let expected_crc = (crc_hi << 8) | crc_lo;
    if flac_crc16(&frame_slice[..crc_offset]) != expected_crc {
        return Err(FlacStreamDecoderErrorStatus::FrameCrcMismatch);
    }

    let header = FlacFrameHeader {
        blocksize,
        sample_rate,
        channels,
        channel_assignment,
        bits_per_sample,
        variable_blocksize,
        number,
        crc: hdr_crc,
    };
    let consumed = start + r.byte_offset();
    Ok((header, channels_buf, consumed))
}

fn encode_flac_frame(
    samples_interleaved: &[i32],
    channels: u32,
    sample_rate: u32,
    bits_per_sample: u32,
    frame_number: u64,
    nb_samples: u32,
) -> VlcResult<Vec<u8>> {
    if channels == 0 || channels as usize > FLAC_MAX_CHANNELS {
        return Err(VlcError::InvalidArg("invalid FLAC channel count".into()));
    }
    if nb_samples == 0 || nb_samples > 65535 {
        return Err(VlcError::InvalidArg("invalid FLAC blocksize".into()));
    }
    if samples_interleaved.len() < (nb_samples as usize) * (channels as usize) {
        return Err(VlcError::InvalidArg(
            "insufficient interleaved samples for FLAC frame".into(),
        ));
    }

    let mut w = BitWriter::new();
    // 14-bit sync code 0x3FFE + reserved(0) + fixed blocking strategy(0)
    w.write_bits(0x3FFE, 14);
    w.write_bits(0, 1);
    w.write_bits(0, 1);

    // Blocksize code
    let (bs_code, bs_extra) = match nb_samples {
        192 => (1, None),
        576 => (2, None),
        1152 => (3, None),
        2304 => (4, None),
        4608 => (5, None),
        256 => (8, None),
        512 => (9, None),
        1024 => (10, None),
        2048 => (11, None),
        4096 => (12, None),
        8192 => (13, None),
        16384 => (14, None),
        32768 => (15, None),
        n if n <= 256 => (6, Some((8u32, n - 1))),
        n => (7, Some((16u32, n - 1))),
    };
    w.write_bits(bs_code, 4);

    // Sample rate code
    let (sr_code, sr_extra) = match sample_rate {
        88_200 => (1, None),
        176_400 => (2, None),
        192_000 => (3, None),
        8_000 => (4, None),
        16_000 => (5, None),
        22_050 => (6, None),
        24_000 => (7, None),
        32_000 => (8, None),
        44_100 => (9, None),
        48_000 => (10, None),
        96_000 => (11, None),
        r if r <= 65535 => (13, Some((16u32, r))),
        _ => (0, None),
    };
    w.write_bits(sr_code, 4);

    // Independent channels (`channels - 1`), sample size code, reserved 0
    w.write_bits((channels - 1) as u64, 4);
    let bps_code = match bits_per_sample {
        8 => 1,
        12 => 2,
        16 => 4,
        20 => 5,
        24 => 6,
        32 => 7,
        _ => 0,
    };
    w.write_bits(bps_code, 3);
    w.write_bits(0, 1);

    write_utf8_uint64(&mut w, frame_number);

    if let Some((bits, val)) = bs_extra {
        w.write_bits(val as u64, bits);
    }
    if let Some((bits, val)) = sr_extra {
        w.write_bits(val as u64, bits);
    }

    // Header CRC-8
    w.align_to_byte();
    let hdr_crc = flac_crc8(&w.buf);
    w.write_bits(hdr_crc as u64, 8);

    // Encode each channel subframe (CONSTANT if all equal, else VERBATIM).
    let ch_count = channels as usize;
    let n_samples = nb_samples as usize;
    for ch in 0..ch_count {
        let first = samples_interleaved[ch];
        let all_equal = (0..n_samples).all(|s| samples_interleaved[s * ch_count + ch] == first);
        // Zero bit (1) + type (6) + wasted flag (1)
        w.write_bits(0, 1);
        if all_equal {
            w.write_bits(0, 6); // CONSTANT
            w.write_bits(0, 1);
            w.write_signed_bits(first, bits_per_sample);
        } else {
            w.write_bits(1, 6); // VERBATIM
            w.write_bits(0, 1);
            for s in 0..n_samples {
                w.write_signed_bits(samples_interleaved[s * ch_count + ch], bits_per_sample);
            }
        }
    }

    w.align_to_byte();
    let frame_crc = flac_crc16(&w.buf);
    w.write_bits(frame_crc as u64, 16);
    Ok(w.finish())
}

// ============================================================================
// Ported Decoder Helper Functions & State Machine (`modules/codec/flac.c`)
// ============================================================================

/// Interleaves planar `i32` FLAC samples into packed native-endian `S32N` PCM bytes.
///
/// Mirrors `Interleave()` from `modules/codec/flac.c` lines 147-161.
pub fn interleave(
    planes: &[Vec<i32>],
    channel_index: &[u8],
    nb_channels: usize,
    samples: usize,
    bits: u32,
) -> VlcResult<Vec<u8>> {
    if bits == 0 || bits > 32 {
        return Err(VlcError::InvalidArg(format!("invalid FLAC bit depth: {bits}")));
    }
    if nb_channels == 0 || channel_index.len() < nb_channels {
        return Err(VlcError::InvalidArg("invalid channel index map".into()));
    }
    let shift = 32 - bits;
    let mut out = Vec::with_capacity(samples * nb_channels * 4);
    for j in 0..samples {
        for &src_idx in channel_index.iter().take(nb_channels) {
            let ch = src_idx as usize;
            let raw = planes
                .get(ch)
                .and_then(|p| p.get(j))
                .copied()
                .ok_or_else(|| VlcError::InvalidArg("FLAC sample plane out of bounds".into()))?;
            let shifted = (raw as u32).wrapping_shl(shift) as i32;
            out.extend_from_slice(&shifted.to_ne_bytes());
        }
    }
    Ok(out)
}

/// Validates and populates the output `AudioFormat` and channel reorder table.
///
/// Mirrors `DecoderSetOutputFormat()` from `modules/codec/flac.c` lines 166-183.
pub fn decoder_set_output_format(
    channels: u32,
    rate: u32,
    streaminfo_rate: u32,
    bits_per_sample: u32,
    fmt: &mut AudioFormat,
    channels_reorder: &mut [u8; AOUT_CHAN_MAX],
) -> VlcResult<()> {
    if channels == 0
        || channels as usize > FLAC_MAX_CHANNELS
        || bits_per_sample == 0
        || (rate == 0 && streaminfo_rate == 0)
    {
        return Err(VlcError::Generic("invalid FLAC audio format parameters".into()));
    }

    let ch = channels as usize;
    fmt.channels = channels as u8;
    fmt.rate = if rate > 0 { rate } else { streaminfo_rate };
    fmt.physical_channels = PI_CHANNELS_MAPS[ch];
    channels_reorder[..ch].copy_from_slice(&PPI_REORDER[ch][..ch]);
    fmt.bitspersample = bits_per_sample;
    Ok(())
}

/// Maps `FlacStreamDecoderState` to its log severity and diagnostic message.
///
/// Mirrors `decoder_state_error()` from `modules/codec/flac.c` lines 515-575.
pub fn decoder_state_error(state: FlacStreamDecoderState) -> (LogLevel, &'static str) {
    match state {
        FlacStreamDecoderState::SearchForMetadata => {
            (LogLevel::Debug, "the decoder is ready to search for metadata.")
        }
        FlacStreamDecoderState::ReadMetadata => (
            LogLevel::Debug,
            "the decoder is ready to or is in the process of reading metadata.",
        ),
        FlacStreamDecoderState::SearchForFrameSync => (
            LogLevel::Debug,
            "the decoder is ready to or is in the process of searching for the frame sync code.",
        ),
        FlacStreamDecoderState::ReadFrame => (
            LogLevel::Debug,
            "the decoder is ready to or is in the process of reading a frame.",
        ),
        FlacStreamDecoderState::EndOfStream => {
            (LogLevel::Debug, "the decoder has reached the end of the stream.")
        }
        FlacStreamDecoderState::OggError => (LogLevel::Error, "error occurred in the Ogg layer."),
        FlacStreamDecoderState::SeekError => (LogLevel::Error, "error occurred while seeking."),
        FlacStreamDecoderState::Aborted => {
            (LogLevel::Warn, "the decoder was aborted by the read callback.")
        }
        FlacStreamDecoderState::UnparseableStream => (
            LogLevel::Warn,
            "the decoder encountered reserved fields in use in the stream.",
        ),
        FlacStreamDecoderState::MemoryAllocationError => {
            (LogLevel::Error, "error when allocating memory.")
        }
        FlacStreamDecoderState::AlreadyInitialized => (
            LogLevel::Error,
            "FLAC__stream_decoder_init() was called when the decoder was already initialized.",
        ),
        FlacStreamDecoderState::InvalidCallback => (
            LogLevel::Error,
            "FLAC__stream_decoder_init() was called without all callbacks being set.",
        ),
        FlacStreamDecoderState::Uninitialized => {
            (LogLevel::Error, "decoder in uninitialized state.")
        }
    }
}

/// Maps `FlacStreamDecoderErrorStatus` to its log severity and diagnostic message.
///
/// Mirrors `DecoderErrorCallback()` from `modules/codec/flac.c` lines 346-377.
pub fn decoder_error_message(status: FlacStreamDecoderErrorStatus) -> (LogLevel, &'static str) {
    match status {
        FlacStreamDecoderErrorStatus::LostSync => (
            LogLevel::Warn,
            "an error in the stream caused the decoder to lose synchronization.",
        ),
        FlacStreamDecoderErrorStatus::BadHeader => {
            (LogLevel::Error, "the decoder encountered a corrupted frame header.")
        }
        FlacStreamDecoderErrorStatus::FrameCrcMismatch => (
            LogLevel::Error,
            "frame's data did not match the CRC in the footer.",
        ),
        FlacStreamDecoderErrorStatus::UnparseableStream => (
            LogLevel::Error,
            "The decoder encountered reserved fields in use in the stream.",
        ),
    }
}

/// Pure-Rust FLAC audio decoder (`decoder_sys_t` + `OpenDecoder`/`DecodeBlock`/`Flush`).
#[derive(Debug, Clone)]
pub struct FlacDecoder {
    pub fmt_in: EsAudioFormat,
    pub fmt_out: EsAudioFormat,
    pub end_date: VlcDate,
    pub stream_info: FlacStreamInfo,
    pub rgi_channels_reorder: [u8; AOUT_CHAN_MAX],
    pub b_stream_info: bool,
    pub state: FlacStreamDecoderState,
    pub respond_vorbis_comment: bool,
    pub diagnostics: Vec<DiagnosticMessage>,
    pending_input: Vec<u8>,
}

impl FlacDecoder {
    /// Opens and initializes a FLAC decoder (`OpenDecoder`, `flac.c` lines 381-452).
    pub fn open(fmt_in: EsAudioFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_FLAC {
            return Err(VlcError::Generic("input codec is not FLAC".into()));
        }

        let mut fmt_out = EsAudioFormat::new(VLC_CODEC_S32N);
        fmt_out.audio.codec = VLC_CODEC_S32N;

        Ok(Self {
            fmt_in,
            fmt_out,
            end_date: VlcDate::default(),
            stream_info: FlacStreamInfo::default(),
            rgi_channels_reorder: [0u8; AOUT_CHAN_MAX],
            b_stream_info: false,
            state: FlacStreamDecoderState::SearchForMetadata,
            respond_vorbis_comment: true,
            diagnostics: Vec::new(),
            pending_input: Vec::new(),
        })
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.diagnostics.push(DiagnosticMessage {
            level,
            message: message.into(),
        });
    }

    /// Applies a parsed FLAC metadata block (`DecoderMetadataCallback`, `flac.c` lines 269-341).
    pub fn apply_metadata(&mut self, metadata: &FlacMetadata) {
        match metadata {
            FlacMetadata::StreamInfo(si) => {
                let mut audio = self.fmt_out.audio.clone();
                if decoder_set_output_format(
                    si.channels,
                    si.sample_rate,
                    si.sample_rate,
                    si.bits_per_sample,
                    &mut audio,
                    &mut self.rgi_channels_reorder,
                )
                .is_ok()
                {
                    self.fmt_out.audio = audio;
                }
                self.log(
                    LogLevel::Debug,
                    format!(
                        "channels:{} samplerate:{} bitspersamples:{}",
                        self.fmt_out.audio.channels,
                        self.fmt_out.audio.rate,
                        self.fmt_out.audio.bitspersample
                    ),
                );
                self.b_stream_info = true;
                self.stream_info = si.clone();
                self.end_date.init(self.fmt_out.audio.rate, 1);
            }
            FlacMetadata::VorbisComment(vc) if self.respond_vorbis_comment => {
                const PREFIX: &[u8] = b"WAVEFORMATEXTENSIBLE_CHANNEL_MASK=";
                for comment in &vc.comments {
                    if comment.entry.len() > PREFIX.len()
                        && &comment.entry[..PREFIX.len()] == PREFIX
                    {
                        let hex_str = std::str::from_utf8(&comment.entry[PREFIX.len()..])
                            .unwrap_or("")
                            .trim();
                        let hex_clean = hex_str
                            .strip_prefix("0x")
                            .or_else(|| hex_str.strip_prefix("0X"))
                            .unwrap_or(hex_str);
                        if let Ok(wfx_mask) = u32::from_str_radix(hex_clean, 16) {
                            let wfx_channels = wfx_mask.count_ones() as usize;
                            if wfx_channels > 0 && wfx_channels <= AOUT_CHAN_MAX {
                                let vlc_mask = windows_speakers_to_vlc(wfx_mask);
                                if vlc_mask.count_ones() as usize != wfx_channels {
                                    self.log(
                                        LogLevel::Warn,
                                        format!("Unsupported channel mask {wfx_mask:x}"),
                                    );
                                    return;
                                }

                                let mut neworder = [0u8; AOUT_CHAN_MAX];
                                aout_check_channel_reorder(
                                    Some(&VLC_WAVE_CHANNEL_ORDER),
                                    None,
                                    vlc_mask as u32,
                                    &mut neworder,
                                );

                                for (j, &dst) in neworder.iter().take(wfx_channels).enumerate() {
                                    if (dst as usize) < AOUT_CHAN_MAX {
                                        self.rgi_channels_reorder[dst as usize] = j as u8;
                                    }
                                }
                                self.fmt_out.audio.physical_channels = vlc_mask;
                                self.fmt_out.audio.channels = wfx_channels as u8;
                            }
                        }
                        break;
                    }
                }
            }
            _ => {}
        }
    }

    /// Processes `fmt_in.extra` as FLAC metadata header (`ProcessHeader`, `flac.c` lines 473-510).
    pub fn process_header(&mut self) {
        if self.fmt_in.extra.is_empty() {
            return;
        }
        self.log(LogLevel::Debug, "decode STREAMINFO");

        let mut buf = Vec::new();
        if self.fmt_in.extra.len() >= 4 && self.fmt_in.extra[..4] == FLAC_STREAM_MARKER {
            buf.extend_from_slice(&self.fmt_in.extra);
        } else {
            buf.extend_from_slice(&FLAC_STREAM_MARKER);
            buf.push(0x80); // STREAMINFO faked as last block
            buf.push(0);
            buf.push(0);
            buf.push(STREAMINFO_SIZE as u8);
            buf.extend_from_slice(&self.fmt_in.extra);
        }

        if buf.len() >= 4 && buf[..4] == FLAC_STREAM_MARKER {
            let mut pos = 4usize;
            while pos + 4 <= buf.len() {
                let header_byte = buf[pos];
                let is_last = (header_byte & 0x80) != 0;
                let block_type = header_byte & 0x7F;
                let block_len = ((buf[pos + 1] as usize) << 16)
                    | ((buf[pos + 2] as usize) << 8)
                    | (buf[pos + 3] as usize);
                pos += 4;
                if pos + block_len > buf.len() {
                    self.state = FlacStreamDecoderState::Aborted;
                    break;
                }
                let payload = &buf[pos..pos + block_len];
                pos += block_len;

                match block_type {
                    0 => {
                        if let Ok(si) = FlacStreamInfo::parse(payload) {
                            self.apply_metadata(&FlacMetadata::StreamInfo(si));
                        }
                    }
                    4 => {
                        if let Ok(vc) = FlacVorbisComment::parse(payload) {
                            self.apply_metadata(&FlacMetadata::VorbisComment(vc));
                        }
                    }
                    _ => {}
                }

                if is_last {
                    self.state = FlacStreamDecoderState::SearchForFrameSync;
                    break;
                }
            }
        }
        self.log(LogLevel::Debug, "STREAMINFO decoded");
    }

    /// Flushes internal decoder buffers and invalidates `end_date` (`Flush`, `flac.c` lines 580-587).
    pub fn flush(&mut self) {
        if self.b_stream_info {
            self.pending_input.clear();
            self.state = FlacStreamDecoderState::SearchForFrameSync;
        }
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Resets the decoder state (`FLAC__stream_decoder_reset`).
    pub fn reset(&mut self) {
        self.pending_input.clear();
        self.state = FlacStreamDecoderState::SearchForMetadata;
    }

    /// Decodes a single compressed FLAC packet (`DecodeBlock`, `flac.c` lines 592-653).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> (DecodeStatus, Option<VlcFrame>) {
        let Some(block) = block else {
            return (DecodeStatus::Success, None);
        };

        if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return (DecodeStatus::Success, None);
            }
        }

        if !self.b_stream_info {
            self.process_header();
            if !self.b_stream_info {
                return (DecodeStatus::Critical, None);
            }
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.end_date.get() {
            self.end_date.set(block.pts);
        }

        self.pending_input.extend_from_slice(&block.data);
        let mut produced: Option<VlcFrame> = None;

        match decode_flac_frame(&self.pending_input, Some(&self.stream_info)) {
            Ok((header, planes, consumed)) => {
                self.pending_input.drain(..consumed);
                self.state = FlacStreamDecoderState::SearchForFrameSync;

                let streaminfo_rate = if self.b_stream_info {
                    self.stream_info.sample_rate
                } else {
                    0
                };
                let mut audio = self.fmt_out.audio.clone();
                if decoder_set_output_format(
                    header.channels,
                    header.sample_rate,
                    streaminfo_rate,
                    header.bits_per_sample,
                    &mut audio,
                    &mut self.rgi_channels_reorder,
                )
                .is_ok()
                {
                    self.fmt_out.audio = audio;

                    if self.end_date.divider_num != self.fmt_out.audio.rate {
                        if self.end_date.divider_num > 0 {
                            self.end_date.change(self.fmt_out.audio.rate, 1);
                        } else {
                            self.end_date.init(self.fmt_out.audio.rate, 1);
                        }
                    }

                    if self.end_date.get() != VLC_TICK_INVALID {
                        if let Ok(pcm) = interleave(
                            &planes,
                            &self.rgi_channels_reorder,
                            header.channels as usize,
                            header.blocksize as usize,
                            header.bits_per_sample,
                        ) {
                            let mut out = VlcFrame::new(pcm);
                            out.pts = self.end_date.get();
                            let next_pts = self.end_date.increment(header.blocksize);
                            out.length = next_pts.saturating_sub(out.pts);
                            out.nb_samples = header.blocksize;
                            produced = Some(out);
                        }
                    }
                }
            }
            Err(err) => {
                let (lvl, msg) = decoder_error_message(err);
                self.log(lvl, msg);
                self.state = match err {
                    FlacStreamDecoderErrorStatus::UnparseableStream => {
                        FlacStreamDecoderState::UnparseableStream
                    }
                    _ => FlacStreamDecoderState::Aborted,
                };
                let (slvl, smsg) = decoder_state_error(self.state);
                self.log(slvl, smsg);
                self.flush();
            }
        }

        match self.state {
            FlacStreamDecoderState::Aborted => self.flush(),
            FlacStreamDecoderState::EndOfStream => self.reset(),
            _ => {}
        }

        (DecodeStatus::Success, produced)
    }
}

// ============================================================================
// Ported Encoder (`encoder_sys_t` + `OpenEncoder` + `Encode` + `CloseEncoder`)
// ============================================================================

/// Pure-Rust FLAC audio encoder (`encoder_sys_t`, `flac.c` lines 660-887).
#[derive(Debug, Clone)]
pub struct FlacEncoder {
    pub fmt_in: EsAudioFormat,
    pub fmt_out: EsAudioFormat,
    pub i_headers: i32,
    pub i_samples_delay: i32,
    pub buffer: Vec<i32>,
    pub stream_info: FlacStreamInfo,
    pub i_pts: VlcTick,
    pub frame_number: u64,
    pub streamable_subset: bool,
    pub diagnostics: Vec<DiagnosticMessage>,
}

impl FlacEncoder {
    /// Opens and initializes a FLAC encoder (`OpenEncoder`, `flac.c` lines 760-833).
    pub fn open(
        mut fmt_in: EsAudioFormat,
        mut fmt_out: EsAudioFormat,
        force: bool,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_FLAC && !force {
            return Err(VlcError::Generic("output codec is not FLAC".into()));
        }
        if fmt_in.audio.channels == 0
            || fmt_in.audio.channels as usize > FLAC_MAX_CHANNELS
            || fmt_in.audio.rate == 0
        {
            return Err(VlcError::InvalidArg("invalid input audio format for FLAC encoder".into()));
        }

        fmt_out.codec = VLC_CODEC_FLAC;
        fmt_out.audio.codec = VLC_CODEC_FLAC;
        fmt_in.codec = VLC_CODEC_S16N;
        fmt_in.audio.codec = VLC_CODEC_S16N;
        fmt_in.audio.bitspersample = 16;

        let stream_info = FlacStreamInfo {
            min_blocksize: 16,
            max_blocksize: 65535,
            min_framesize: 0,
            max_framesize: 0,
            sample_rate: fmt_in.audio.rate,
            channels: fmt_in.audio.channels as u32,
            bits_per_sample: 16,
            total_samples: 0,
            md5sum: [0u8; 16],
        };

        // Emit `"fLaC"` + STREAMINFO metadata block as `fmt_out.extra`.
        fmt_out.extra = stream_info.to_extradata(true).to_vec();

        Ok(Self {
            fmt_in,
            fmt_out,
            i_headers: 2,
            i_samples_delay: 0,
            buffer: Vec::new(),
            stream_info,
            i_pts: VLC_TICK_INVALID,
            frame_number: 0,
            streamable_subset: true,
            diagnostics: Vec::new(),
        })
    }

    /// Encodes an interleaved `S16N` audio block into FLAC packet(s) (`Encode`, `flac.c` lines 840-874).
    pub fn encode(&mut self, aout_buf: Option<&VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let Some(buf) = aout_buf else {
            return Ok(Vec::new());
        };

        let rate = self.fmt_in.audio.rate;
        let channels = self.fmt_in.audio.channels as u32;
        if rate == 0 || channels == 0 {
            return Err(VlcError::InvalidArg("encoder audio format uninitialized".into()));
        }

        let delay_ticks = vlc_tick_from_samples(self.i_samples_delay as i64, rate);
        self.i_pts = if buf.pts != VLC_TICK_INVALID {
            buf.pts.saturating_sub(delay_ticks)
        } else {
            VLC_TICK_INVALID
        };

        let sample_count_total = buf.data.len() / 2;
        let nb_samples = if buf.nb_samples > 0 {
            buf.nb_samples
        } else {
            (sample_count_total / channels as usize) as u32
        };
        self.i_samples_delay += nb_samples as i32;

        self.buffer.clear();
        self.buffer.reserve(sample_count_total);
        for chunk in buf.data.chunks_exact(2) {
            let sample = i16::from_ne_bytes([chunk[0], chunk[1]]);
            self.buffer.push(sample as i32);
        }

        if nb_samples == 0 {
            return Ok(Vec::new());
        }

        let encoded = encode_flac_frame(
            &self.buffer,
            channels,
            rate,
            16,
            self.frame_number,
            nb_samples,
        )?;
        self.frame_number += 1;

        let mut out = VlcFrame::new(encoded);
        out.pts = self.i_pts;
        out.dts = self.i_pts;
        self.i_samples_delay -= nb_samples as i32;
        out.length = vlc_tick_from_samples(nb_samples as i64, rate);
        out.nb_samples = nb_samples;
        if self.i_pts != VLC_TICK_INVALID {
            self.i_pts = self.i_pts.saturating_add(out.length);
        }

        Ok(vec![out])
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_reorder_and_interleave_5_1() {
        let mut fmt = AudioFormat::default();
        let mut reorder = [0u8; AOUT_CHAN_MAX];
        decoder_set_output_format(6, 48_000, 48_000, 16, &mut fmt, &mut reorder)
            .expect("valid 5.1 FLAC format");

        assert_eq!(fmt.channels, 6);
        assert_eq!(fmt.rate, 48_000);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(&reorder[..6], &[0, 1, 4, 5, 2, 3]);

        // 1 sample across 6 FLAC channels: L=1, R=2, C=3, LFE=4, Ls=5, Rs=6
        let planes = vec![vec![1], vec![2], vec![3], vec![4], vec![5], vec![6]];
        let pcm = interleave(&planes, &reorder, 6, 1, 16).expect("interleave ok");
        let words: Vec<i32> = pcm
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]) >> 16)
            .collect();
        // WG4 order: L, R, Ls, Rs, C, LFE -> [1, 2, 5, 6, 3, 4]
        assert_eq!(words, vec![1, 2, 5, 6, 3, 4]);
    }

    #[test]
    fn vorbis_comment_wfx_channel_mask_remapping() {
        let fmt_in = EsAudioFormat::new(VLC_CODEC_FLAC);
        let mut dec = FlacDecoder::open(fmt_in).expect("open decoder");

        // WAVEFORMATEXTENSIBLE mask 0x3F = FL, FR, FC, LFE, BL, BR (6 channels)
        let vc = FlacVorbisComment {
            vendor_string: b"test".to_vec(),
            comments: vec![FlacVorbisCommentEntry {
                entry: b"WAVEFORMATEXTENSIBLE_CHANNEL_MASK=0x3F".to_vec(),
            }],
        };
        dec.apply_metadata(&FlacMetadata::VorbisComment(vc));
        assert_eq!(dec.fmt_out.audio.channels, 6);
        assert_eq!(dec.fmt_out.audio.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(&dec.rgi_channels_reorder[..6], &[0, 1, 4, 5, 2, 3]);
    }

    #[test]
    fn streaminfo_roundtrip_and_encoder_decoder_roundtrip() {
        let mut fmt_in = EsAudioFormat::new(VLC_CODEC_S16N);
        fmt_in.audio.rate = 44_100;
        fmt_in.audio.channels = 2;
        let fmt_out = EsAudioFormat::new(VLC_CODEC_FLAC);

        let mut enc = FlacEncoder::open(fmt_in, fmt_out, false).expect("open encoder");
        assert_eq!(enc.fmt_out.extra.len(), STREAMINFO_SIZE + 8);
        assert_eq!(&enc.fmt_out.extra[0..4], b"fLaC");
        assert_eq!(enc.fmt_out.extra[4], 0x80);

        let samples_i16: [i16; 8] = [100, -200, 300, -400, 500, -600, 700, -800];
        let mut pcm_bytes = Vec::with_capacity(samples_i16.len() * 2);
        for s in samples_i16 {
            pcm_bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut in_frame = VlcFrame::new(pcm_bytes);
        in_frame.pts = VLC_TICK_0 + 10_000;
        in_frame.nb_samples = 4;

        let packets = enc.encode(Some(&in_frame)).expect("encode");
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].pts, in_frame.pts);
        assert!(packets[0].length > 0);

        let mut dec_in = EsAudioFormat::new(VLC_CODEC_FLAC);
        dec_in.extra = enc.fmt_out.extra.clone();
        let mut dec = FlacDecoder::open(dec_in).expect("open decoder");
        let (status, out_frame) = dec.decode_block(Some(packets[0].clone()));
        assert_eq!(status, DecodeStatus::Success);
        let out_frame = out_frame.expect("decoded audio frame");
        assert_eq!(out_frame.nb_samples, 4);
        assert_eq!(out_frame.pts, in_frame.pts);

        let decoded_i16: Vec<i16> = out_frame
            .data
            .chunks_exact(4)
            .map(|c| (i32::from_ne_bytes([c[0], c[1], c[2], c[3]]) >> 16) as i16)
            .collect();
        assert_eq!(decoded_i16, samples_i16);
    }

    #[test]
    fn date_bresenham_and_state_messages() {
        let mut d = VlcDate::new(44_100, 1);
        d.set(VLC_TICK_0);
        let t1 = d.increment(44_100);
        assert_eq!(t1 - VLC_TICK_0, CLOCK_FREQ);

        let (lvl, msg) = decoder_state_error(FlacStreamDecoderState::Aborted);
        assert_eq!(lvl, LogLevel::Warn);
        assert!(msg.contains("aborted"));

        let (elvl, emsg) = decoder_error_message(FlacStreamDecoderErrorStatus::FrameCrcMismatch);
        assert_eq!(elvl, LogLevel::Error);
        assert!(emsg.contains("CRC"));
    }
}
