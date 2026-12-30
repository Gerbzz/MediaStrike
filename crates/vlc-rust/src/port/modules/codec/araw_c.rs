//! Pure-Rust port of `videolan/vlc` `modules/codec/araw.c`
//! ("Raw/Log Audio decoder" and "Raw audio encoder").
//!
//! Upstream provenance:
//! - Source: `modules/codec/araw.c` from `videolan/vlc`
//! - Copyright (C) 2001, 2003 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Upstream module metadata (`vlc_module_begin`).
pub const DECODER_DESCRIPTION: &str = "Raw/Log Audio decoder";
pub const DECODER_CAPABILITY: &str = "audio decoder";
pub const DECODER_SCORE: i32 = 100;

pub const ENCODER_DESCRIPTION: &str = "Raw audio encoder";
pub const ENCODER_CAPABILITY: &str = "audio encoder";
pub const ENCODER_SCORE: i32 = 150;

/// Maximum supported audio sample rate in Hz (upstream `araw.c` line 249).
pub const MAX_SAMPLE_RATE: u32 = 384_000;

/// Maximum number of mapped physical channels (`AOUT_CHAN_MAX` in `vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Maximum number of unmapped input channels (`INPUT_CHAN_MAX` in `vlc_es.h`).
pub const INPUT_CHAN_MAX: u8 = 64;

/// Block / frame flags (`vlc_frame.h`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

// ---------------------------------------------------------------------------
// FourCC Codec Constants (`include/vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub const CODEC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
pub const CODEC_AFLT: VlcFourcc = VlcFourcc::from_bytes(*b"aflt");
pub const CODEC_TWOS: VlcFourcc = VlcFourcc::from_bytes(*b"twos");
pub const CODEC_SOWT: VlcFourcc = VlcFourcc::from_bytes(*b"sowt");

pub const CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const CODEC_S20B: VlcFourcc = VlcFourcc::from_bytes(*b"s20b");
pub const CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
pub const CODEC_DAT12: VlcFourcc = VlcFourcc::from_bytes(*b"LP12");

#[cfg(target_endian = "big")]
pub const CODEC_S16N: VlcFourcc = CODEC_S16B;
#[cfg(target_endian = "big")]
pub const CODEC_U16N: VlcFourcc = CODEC_U16B;
#[cfg(target_endian = "big")]
pub const CODEC_S24N: VlcFourcc = CODEC_S24B;
#[cfg(target_endian = "big")]
pub const CODEC_U24N: VlcFourcc = CODEC_U24B;
#[cfg(target_endian = "big")]
pub const CODEC_S32N: VlcFourcc = CODEC_S32B;
#[cfg(target_endian = "big")]
pub const CODEC_U32N: VlcFourcc = CODEC_U32B;
#[cfg(target_endian = "big")]
pub const CODEC_FL32: VlcFourcc = CODEC_F32B;
#[cfg(target_endian = "big")]
pub const CODEC_FL64: VlcFourcc = CODEC_F64B;
#[cfg(target_endian = "big")]
pub const CODEC_S16I: VlcFourcc = CODEC_S16L;
#[cfg(target_endian = "big")]
pub const CODEC_U16I: VlcFourcc = CODEC_U16L;
#[cfg(target_endian = "big")]
pub const CODEC_S24I: VlcFourcc = CODEC_S24L;
#[cfg(target_endian = "big")]
pub const CODEC_U24I: VlcFourcc = CODEC_U24L;
#[cfg(target_endian = "big")]
pub const CODEC_S32I: VlcFourcc = CODEC_S32L;
#[cfg(target_endian = "big")]
pub const CODEC_U32I: VlcFourcc = CODEC_U32L;

#[cfg(target_endian = "little")]
pub const CODEC_S16N: VlcFourcc = CODEC_S16L;
#[cfg(target_endian = "little")]
pub const CODEC_U16N: VlcFourcc = CODEC_U16L;
#[cfg(target_endian = "little")]
pub const CODEC_S24N: VlcFourcc = CODEC_S24L;
#[cfg(target_endian = "little")]
pub const CODEC_U24N: VlcFourcc = CODEC_U24L;
#[cfg(target_endian = "little")]
pub const CODEC_S32N: VlcFourcc = CODEC_S32L;
#[cfg(target_endian = "little")]
pub const CODEC_U32N: VlcFourcc = CODEC_U32L;
#[cfg(target_endian = "little")]
pub const CODEC_FL32: VlcFourcc = CODEC_F32L;
#[cfg(target_endian = "little")]
pub const CODEC_FL64: VlcFourcc = CODEC_F64L;
#[cfg(target_endian = "little")]
pub const CODEC_S16I: VlcFourcc = CODEC_S16B;
#[cfg(target_endian = "little")]
pub const CODEC_U16I: VlcFourcc = CODEC_U16B;
#[cfg(target_endian = "little")]
pub const CODEC_S24I: VlcFourcc = CODEC_S24B;
#[cfg(target_endian = "little")]
pub const CODEC_U24I: VlcFourcc = CODEC_U24B;
#[cfg(target_endian = "little")]
pub const CODEC_S32I: VlcFourcc = CODEC_S32B;
#[cfg(target_endian = "little")]
pub const CODEC_U32I: VlcFourcc = CODEC_U32B;

// ---------------------------------------------------------------------------
// Channel Bitmasks & Tables (`include/vlc_es.h`, `include/vlc_aout.h`)
// ---------------------------------------------------------------------------

pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u32 = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: u32 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u32 = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_1: u32 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

/// Default VLC channel layout for a given channel count (`vlc_chan_maps` in `vlc_es.h`).
pub const VLC_CHAN_MAPS: [u32; 10] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_0,
    AOUT_CHANS_7_1,
    AOUT_CHANS_8_1,
];

/// Internal VLC channel order (WG4: `pi_vlc_chan_order_wg4` in `vlc_aout.h`).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

/// RTP/AVP (RFC 3551 section 4.1) channel order for octet-unaligned formats (`S20B`, `DAT12`).
const RTP_CHAN_ORDER: [u32; 6] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
];

/// RTP puts right before center for 3.0, unlike 3.1.
const RTP_CHAN_ORDER_3: [u32; 3] = [AOUT_CHAN_LEFT, AOUT_CHAN_RIGHT, AOUT_CHAN_CENTER];

// ---------------------------------------------------------------------------
// Audio Format, Elementary Stream Format, and Bresenham Date
// ---------------------------------------------------------------------------

/// Audio channel representation type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio format description (`audio_sample_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u32,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
}

/// Elementary stream format (`es_format_t`) scoped to audio PCM usage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc::default(),
            bitrate: 0,
            audio: AudioFormat::default(),
        }
    }
}

/// Timestamps without long-term rounding errors (`date_t` in `vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl Date {
    /// Initializes a `Date` with sample rate `num / den` (`date_Init`).
    pub const fn init(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        }
    }

    /// Sets the exact timestamp and resets the Bresenham remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Moves the timestamp forward by `nb_samples` using Bresenham error accumulation (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.divider_num != 0, "date divider_num must be non-zero");

        let dividend = (nb_samples as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(self.divider_den as u128);
        let div = self.divider_num as u128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u32;

        self.date += quot;
        self.remainder += rem;
        if self.remainder >= self.divider_num {
            self.date += 1;
            self.remainder -= self.divider_num;
        }

        self.date
    }
}

// ---------------------------------------------------------------------------
// FourCC & Aout Helpers (`fourcc.c`, `audio_output/common.c`)
// ---------------------------------------------------------------------------

/// Maps container pseudo-FourCCs (`araw`, `aflt`, `twos`, `sowt`) + bit depth
/// to concrete PCM/float FourCCs (`vlc_fourcc_GetCodecAudio`).
pub fn vlc_fourcc_get_codec_audio(fourcc: VlcFourcc, bits_per_sample: u32) -> Option<VlcFourcc> {
    if fourcc == CODEC_AFLT {
        if (25..=32).contains(&bits_per_sample) {
            return Some(CODEC_FL32);
        }
        if (57..=64).contains(&bits_per_sample) {
            return Some(CODEC_FL64);
        }
        return None;
    }
    if fourcc == CODEC_ARAW {
        if (1..=8).contains(&bits_per_sample) {
            return Some(CODEC_U8);
        }
        if (9..=16).contains(&bits_per_sample) {
            return Some(CODEC_S16L);
        }
        if (17..=24).contains(&bits_per_sample) {
            return Some(CODEC_S24L);
        }
        if (25..=32).contains(&bits_per_sample) {
            return Some(CODEC_S32L);
        }
        return None;
    }
    if fourcc == CODEC_TWOS {
        if (1..=8).contains(&bits_per_sample) {
            return Some(CODEC_S8);
        }
        if (9..=16).contains(&bits_per_sample) {
            return Some(CODEC_S16B);
        }
        if (17..=24).contains(&bits_per_sample) {
            return Some(CODEC_S24B);
        }
        if (25..=32).contains(&bits_per_sample) {
            return Some(CODEC_S32B);
        }
        return None;
    }
    if fourcc == CODEC_SOWT {
        if (1..=8).contains(&bits_per_sample) {
            return Some(CODEC_S8);
        }
        if (9..=16).contains(&bits_per_sample) {
            return Some(CODEC_S16L);
        }
        if (17..=24).contains(&bits_per_sample) {
            return Some(CODEC_S24L);
        }
        if (25..=32).contains(&bits_per_sample) {
            return Some(CODEC_S32L);
        }
        return None;
    }
    Some(fourcc)
}

/// Returns bits per sample for linear audio formats (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format == CODEC_U8 || format == CODEC_S8 {
        8
    } else if format == CODEC_U16L
        || format == CODEC_S16L
        || format == CODEC_U16B
        || format == CODEC_S16B
    {
        16
    } else if format == CODEC_U24L
        || format == CODEC_S24L
        || format == CODEC_U24B
        || format == CODEC_S24B
    {
        24
    } else if format == CODEC_S24L32
        || format == CODEC_S24B32
        || format == CODEC_U32L
        || format == CODEC_U32B
        || format == CODEC_S32L
        || format == CODEC_S32B
        || format == CODEC_F32L
        || format == CODEC_F32B
    {
        32
    } else if format == CODEC_F64L || format == CODEC_F64B {
        64
    } else {
        0
    }
}

/// Prepares derived `AudioFormat` fields (`aout_FormatPrepare`).
pub fn aout_format_prepare(format: &mut AudioFormat) {
    let nb_channels = format.physical_channels.count_ones() as u8;
    if nb_channels > 0 {
        format.channels = nb_channels;
    }
    format.bits_per_sample = aout_bits_per_sample(format.format);
    if format.bits_per_sample > 0 {
        format.bytes_per_frame = (format.bits_per_sample / 8) * (format.channels as u32);
        format.frame_length = 1;
    }
}

/// Computes the channel permutation needed to go from `chans_in` to `chans_out`
/// (`aout_CheckChannelReorder` in `src/audio_output/common.c`).
///
/// Returns `0` when no reordering is necessary (identity permutation or unmapped).
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let order_in = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let order_out = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);

    let mut channels: usize = 0;
    for &chan in order_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in order_out {
            if out_chan == 0 {
                break;
            }
            if out_chan == chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out += 1;
            }
        }
        if !found || channels >= AOUT_CHAN_MAX {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &slot) in table[..channels].iter().enumerate() {
        if slot as usize != i {
            return channels as u8;
        }
    }
    0
}

/// Reorders interleaved linear audio samples in place (`aout_ChannelReorder`).
pub fn aout_channel_reorder(buf: &mut [u8], channels: u8, chans_table: &[u8], fourcc: VlcFourcc) {
    if buf.is_empty() || channels == 0 {
        return;
    }
    let sample_size = (aout_bits_per_sample(fourcc) / 8) as usize;
    if sample_size == 0 || sample_size > 8 {
        return;
    }
    let ch = channels as usize;
    let frame_size = sample_size * ch;
    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];

    for frame in buf.chunks_exact_mut(frame_size) {
        for j in 0..ch {
            let dst_idx = (chans_table[j] as usize) * sample_size;
            let src_idx = j * sample_size;
            tmp[dst_idx..dst_idx + sample_size]
                .copy_from_slice(&frame[src_idx..src_idx + sample_size]);
        }
        frame.copy_from_slice(&tmp[..frame_size]);
    }
}

// ---------------------------------------------------------------------------
// Sample Conversion Functions (Decoder & Encoder)
// ---------------------------------------------------------------------------

/// Function pointer type for sample-level PCM conversion (`out`, `in`, `samples`).
pub type SampleConvertFn = fn(&mut [u8], &[u8], usize);

/// Decodes S8 to U8 (and also encodes U8 to S8): XOR with `0x80`.
pub fn s8_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len()).min(inp.len());
    for i in 0..n {
        out[i] = inp[i] ^ 0x80;
    }
}

/// Decodes big-endian U16 to native-endian S16N.
pub fn u16b_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 2).min(inp.len() / 2);
    for i in 0..n {
        let s = u16::from_be_bytes([inp[2 * i], inp[2 * i + 1]]).wrapping_sub(0x8000);
        out[2 * i..2 * i + 2].copy_from_slice(&s.to_ne_bytes());
    }
}

/// Decodes little-endian U16 to native-endian S16N.
pub fn u16l_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 2).min(inp.len() / 2);
    for i in 0..n {
        let s = u16::from_le_bytes([inp[2 * i], inp[2 * i + 1]]).wrapping_sub(0x8000);
        out[2 * i..2 * i + 2].copy_from_slice(&s.to_ne_bytes());
    }
}

/// Byte-swaps 16-bit samples (`swab` in `S16IDecode`, also used for `S16I` encode).
pub fn s16i_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 2).min(inp.len() / 2);
    for i in 0..n {
        out[2 * i] = inp[2 * i + 1];
        out[2 * i + 1] = inp[2 * i];
    }
}

/// Decodes 20-bit big-endian packed samples (`S20B`) to native-endian `S32N`.
pub fn s20b_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let mut rem = samples.min(out.len() / 4);
    let mut in_off = 0usize;
    let mut out_off = 0usize;

    while rem >= 2 && in_off + 5 <= inp.len() && out_off + 8 <= out.len() {
        let dw = u32::from_be_bytes([
            inp[in_off],
            inp[in_off + 1],
            inp[in_off + 2],
            inp[in_off + 3],
        ]);
        let s0 = dw & !0xFFF;
        let s1 = (dw << 20) | ((inp[in_off + 4] as u32) << 12);
        out[out_off..out_off + 4].copy_from_slice(&s0.to_ne_bytes());
        out[out_off + 4..out_off + 8].copy_from_slice(&s1.to_ne_bytes());
        in_off += 5;
        out_off += 8;
        rem -= 2;
    }

    // No 32-bit read for the last odd sample: avoid off-by-one overflow!
    if rem >= 1 && in_off + 3 <= inp.len() && out_off + 4 <= out.len() {
        let w = u16::from_be_bytes([inp[in_off], inp[in_off + 1]]) as u32;
        let s = (w << 16) | (((inp[in_off + 2] & 0xF0) as u32) << 8);
        out[out_off..out_off + 4].copy_from_slice(&s.to_ne_bytes());
    }
}

/// Decodes 24-bit big-endian unsigned PCM (`U24B`) to native-endian `S32N`.
pub fn u24b_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 3);
    for i in 0..n {
        let hi = inp[3 * i] as u32;
        let mid = inp[3 * i + 1] as u32;
        let lo = inp[3 * i + 2] as u32;
        let u = ((hi << 24) | (mid << 16) | (lo << 8)).wrapping_sub(0x8000_0000);
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes 24-bit little-endian unsigned PCM (`U24L`) to native-endian `S32N`.
pub fn u24l_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 3);
    for i in 0..n {
        let lo = inp[3 * i] as u32;
        let mid = inp[3 * i + 1] as u32;
        let hi = inp[3 * i + 2] as u32;
        let u = ((hi << 24) | (mid << 16) | (lo << 8)).wrapping_sub(0x8000_0000);
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes 24-bit big-endian signed PCM (`S24B`) to native-endian `S32N`.
pub fn s24b_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 3);
    for i in 0..n {
        let hi = inp[3 * i] as u32;
        let mid = inp[3 * i + 1] as u32;
        let lo = inp[3 * i + 2] as u32;
        let u = (hi << 24) | (mid << 16) | (lo << 8);
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes 24-bit little-endian signed PCM (`S24L`) to native-endian `S32N`.
pub fn s24l_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 3);
    for i in 0..n {
        let lo = inp[3 * i] as u32;
        let mid = inp[3 * i + 1] as u32;
        let hi = inp[3 * i + 2] as u32;
        let u = (hi << 24) | (mid << 16) | (lo << 8);
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes 24-bit in 32-bit big-endian signed PCM (`S24B32`) to native-endian `S32N`.
pub fn s24b32_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let u = u32::from_be_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            << 8;
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes 24-bit in 32-bit little-endian signed PCM (`S24L32`) to native-endian `S32N`.
pub fn s24l32_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let u = u32::from_le_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            << 8;
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes 32-bit big-endian unsigned PCM (`U32B`) to native-endian `S32N`.
pub fn u32b_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let u = u32::from_be_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            .wrapping_sub(0x8000_0000);
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes 32-bit little-endian unsigned PCM (`U32L`) to native-endian `S32N`.
pub fn u32l_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let u = u32::from_le_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            .wrapping_sub(0x8000_0000);
        out[4 * i..4 * i + 4].copy_from_slice(&u.to_ne_bytes());
    }
}

/// Decodes opposite-endian 32-bit signed PCM (`S32I`) to native-endian `S32N`.
pub fn s32i_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let raw = [inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]];
        #[cfg(target_endian = "big")]
        let v = u32::from_le_bytes(raw);
        #[cfg(target_endian = "little")]
        let v = u32::from_be_bytes(raw);
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_ne_bytes());
    }
}

/// Sanitizes native-endian 32-bit floats (`FL32`), clamping non-finite values to `0.0`.
pub fn f32n_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let mut f =
            f32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]]);
        if !f.is_finite() {
            f = 0.0;
        }
        out[4 * i..4 * i + 4].copy_from_slice(&f.to_ne_bytes());
    }
}

/// Decodes opposite-endian 32-bit floats (`F32I`) to native-endian `FL32`, clamping non-finite values to `0.0`.
pub fn f32i_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let raw = [inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]];
        #[cfg(target_endian = "big")]
        let bits = u32::from_le_bytes(raw);
        #[cfg(target_endian = "little")]
        let bits = u32::from_be_bytes(raw);
        let mut f = f32::from_bits(bits);
        if !f.is_finite() {
            f = 0.0;
        }
        out[4 * i..4 * i + 4].copy_from_slice(&f.to_ne_bytes());
    }
}

/// Sanitizes native-endian 64-bit floats (`FL64`), clamping non-finite values to `0.0`.
pub fn f64n_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 8).min(inp.len() / 8);
    for i in 0..n {
        let mut d = f64::from_ne_bytes([
            inp[8 * i],
            inp[8 * i + 1],
            inp[8 * i + 2],
            inp[8 * i + 3],
            inp[8 * i + 4],
            inp[8 * i + 5],
            inp[8 * i + 6],
            inp[8 * i + 7],
        ]);
        if !d.is_finite() {
            d = 0.0;
        }
        out[8 * i..8 * i + 8].copy_from_slice(&d.to_ne_bytes());
    }
}

/// Decodes opposite-endian 64-bit floats (`F64I`) to native-endian `FL64`, clamping non-finite values to `0.0`.
pub fn f64i_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 8).min(inp.len() / 8);
    for i in 0..n {
        let raw = [
            inp[8 * i],
            inp[8 * i + 1],
            inp[8 * i + 2],
            inp[8 * i + 3],
            inp[8 * i + 4],
            inp[8 * i + 5],
            inp[8 * i + 6],
            inp[8 * i + 7],
        ];
        #[cfg(target_endian = "big")]
        let bits = u64::from_le_bytes(raw);
        #[cfg(target_endian = "little")]
        let bits = u64::from_be_bytes(raw);
        let mut d = f64::from_bits(bits);
        if !d.is_finite() {
            d = 0.0;
        }
        out[8 * i..8 * i + 8].copy_from_slice(&d.to_ne_bytes());
    }
}

/// Expands a 12-bit non-linear DAT12 sample (`y < 0x1000`) to 16-bit signed linear (`dat12tos16`).
#[inline]
pub fn dat12_to_s16(y: u16) -> i16 {
    const DIFF: [i16; 16] = [
        0x0000, 0x0000, 0x0100, 0x0200, 0x0300, 0x0400, 0x0500, 0x0600, 0x0A00, 0x0B00, 0x0C00,
        0x0D00, 0x0E00, 0x0F00, 0x1000, 0x1000,
    ];
    const SHIFT: [u8; 16] = [0, 0, 1, 2, 3, 4, 5, 6, 6, 5, 4, 3, 2, 1, 0, 0];

    assert!(y < 0x1000, "DAT12 sample out of 12-bit range: {y:#x}");
    let d = (y >> 8) as usize;
    ((y as i32 - DIFF[d] as i32) << SHIFT[d]) as i16
}

/// Decodes packed 12-bit DAT12 (`LP12`) samples to native-endian `S16N`.
pub fn dat12_decode(out: &mut [u8], inp: &[u8], samples: usize) {
    let mut rem = samples.min(out.len() / 2);
    let mut in_off = 0usize;
    let mut out_off = 0usize;

    while rem >= 2 && in_off + 3 <= inp.len() && out_off + 4 <= out.len() {
        let s0 = dat12_to_s16(u16::from_be_bytes([inp[in_off], inp[in_off + 1]]) >> 4);
        let s1 = dat12_to_s16(u16::from_be_bytes([inp[in_off + 1], inp[in_off + 2]]) & !0xF000);
        out[out_off..out_off + 2].copy_from_slice(&s0.to_ne_bytes());
        out[out_off + 2..out_off + 4].copy_from_slice(&s1.to_ne_bytes());
        in_off += 3;
        out_off += 4;
        rem -= 2;
    }

    if rem >= 1 && in_off + 2 <= inp.len() && out_off + 2 <= out.len() {
        let s = dat12_to_s16(u16::from_be_bytes([inp[in_off], inp[in_off + 1]]) >> 4);
        out[out_off..out_off + 2].copy_from_slice(&s.to_ne_bytes());
    }
}

// ---------------------------------------------------------------------------
// Encoder Sample Conversion Functions
// ---------------------------------------------------------------------------

/// Encodes native-endian `S16N` to opposite-endian unsigned `U16I`.
pub fn u16i_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 2).min(inp.len() / 2);
    for i in 0..n {
        let v = u16::from_ne_bytes([inp[2 * i], inp[2 * i + 1]])
            .wrapping_add(0x8000)
            .swap_bytes();
        out[2 * i..2 * i + 2].copy_from_slice(&v.to_ne_bytes());
    }
}

/// Encodes native-endian `S16N` to native-endian unsigned `U16N`.
pub fn u16n_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 2).min(inp.len() / 2);
    for i in 0..n {
        let v = u16::from_ne_bytes([inp[2 * i], inp[2 * i + 1]]).wrapping_add(0x8000);
        out[2 * i..2 * i + 2].copy_from_slice(&v.to_ne_bytes());
    }
}

/// Encodes native-endian `S32N` to 24-bit big-endian unsigned `U24B`.
pub fn u24b_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 3).min(inp.len() / 4);
    for i in 0..n {
        let s = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]]);
        out[3 * i] = ((s >> 24) as u8).wrapping_add(0x80);
        out[3 * i + 1] = (s >> 16) as u8;
        out[3 * i + 2] = (s >> 8) as u8;
    }
}

/// Encodes native-endian `S32N` to 24-bit little-endian unsigned `U24L`.
pub fn u24l_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 3).min(inp.len() / 4);
    for i in 0..n {
        let s = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]]);
        out[3 * i] = (s >> 8) as u8;
        out[3 * i + 1] = (s >> 16) as u8;
        out[3 * i + 2] = ((s >> 24) as u8).wrapping_add(0x80);
    }
}

/// Encodes native-endian `S32N` to 24-bit big-endian signed `S24B`.
pub fn s24b_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 3).min(inp.len() / 4);
    for i in 0..n {
        let s = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]]);
        out[3 * i] = (s >> 24) as u8;
        out[3 * i + 1] = (s >> 16) as u8;
        out[3 * i + 2] = (s >> 8) as u8;
    }
}

/// Encodes native-endian `S32N` to 24-bit little-endian signed `S24L`.
pub fn s24l_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 3).min(inp.len() / 4);
    for i in 0..n {
        let s = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]]);
        out[3 * i] = (s >> 8) as u8;
        out[3 * i + 1] = (s >> 16) as u8;
        out[3 * i + 2] = (s >> 24) as u8;
    }
}

/// Encodes native-endian `S32N` to opposite-endian unsigned `U32I`.
pub fn u32i_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let v = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            .wrapping_add(0x8000_0000)
            .swap_bytes();
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_ne_bytes());
    }
}

/// Encodes native-endian `S32N` to native-endian unsigned `U32N`.
pub fn u32n_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let v = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            .wrapping_add(0x8000_0000);
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_ne_bytes());
    }
}

/// Encodes native-endian `S32N` to opposite-endian signed `S32I`.
pub fn s32i_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let v = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            .swap_bytes();
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_ne_bytes());
    }
}

/// Encodes native-endian `FL32` to opposite-endian `F32I`.
pub fn f32i_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 4).min(inp.len() / 4);
    for i in 0..n {
        let v = u32::from_ne_bytes([inp[4 * i], inp[4 * i + 1], inp[4 * i + 2], inp[4 * i + 3]])
            .swap_bytes();
        out[4 * i..4 * i + 4].copy_from_slice(&v.to_ne_bytes());
    }
}

/// Encodes native-endian `FL64` to opposite-endian `F64I`.
pub fn f64i_encode(out: &mut [u8], inp: &[u8], samples: usize) {
    let n = samples.min(out.len() / 8).min(inp.len() / 8);
    for i in 0..n {
        let v = u64::from_ne_bytes([
            inp[8 * i],
            inp[8 * i + 1],
            inp[8 * i + 2],
            inp[8 * i + 3],
            inp[8 * i + 4],
            inp[8 * i + 5],
            inp[8 * i + 6],
            inp[8 * i + 7],
        ])
        .swap_bytes();
        out[8 * i..8 * i + 8].copy_from_slice(&v.to_ne_bytes());
    }
}

// ---------------------------------------------------------------------------
// Raw/Log Audio Decoder (`DecoderOpen`, `DecodeBlock`, `Flush`)
// ---------------------------------------------------------------------------

/// Raw/Log PCM audio decoder (`modules/codec/araw.c`).
#[derive(Debug, Clone)]
pub struct ArawDecoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    decode: Option<SampleConvertFn>,
    framebits: usize,
    end_date: Date,
    chan_table: [u8; AOUT_CHAN_MAX],
    chans_to_reorder: u8,
}

impl ArawDecoder {
    /// Probes and opens the raw/log audio decoder (`DecoderOpen`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        let mut format = fmt_in.codec;
        if format == CODEC_ARAW
            || format == CODEC_AFLT
            || format == CODEC_TWOS
            || format == CODEC_SOWT
        {
            format = vlc_fourcc_get_codec_audio(format, fmt_in.audio.bits_per_sample)
                .ok_or_else(|| VlcError::InvalidArg("bad parameters(bits/sample)".into()))?;
        }

        let (out_format, decode, bits): (VlcFourcc, Option<SampleConvertFn>, usize) =
            if is_opposite_f64(format) {
                (CODEC_FL64, Some(f64i_decode), 64)
            } else if format == CODEC_FL64 {
                (CODEC_FL64, Some(f64n_decode), 64)
            } else if is_opposite_f32(format) {
                (CODEC_FL32, Some(f32i_decode), 32)
            } else if format == CODEC_FL32 {
                (CODEC_FL32, Some(f32n_decode), 32)
            } else if format == CODEC_U32B {
                (CODEC_S32N, Some(u32b_decode), 32)
            } else if format == CODEC_U32L {
                (CODEC_S32N, Some(u32l_decode), 32)
            } else if format == CODEC_S32I {
                (CODEC_S32N, Some(s32i_decode), 32)
            } else if format == CODEC_S32N {
                (CODEC_S32N, None, 32)
            } else if format == CODEC_S24B32 {
                (CODEC_S32N, Some(s24b32_decode), 32)
            } else if format == CODEC_S24L32 {
                (CODEC_S32N, Some(s24l32_decode), 32)
            } else if format == CODEC_U24B {
                (CODEC_S32N, Some(u24b_decode), 24)
            } else if format == CODEC_U24L {
                (CODEC_S32N, Some(u24l_decode), 24)
            } else if format == CODEC_S24B {
                (CODEC_S32N, Some(s24b_decode), 24)
            } else if format == CODEC_S24L {
                (CODEC_S32N, Some(s24l_decode), 24)
            } else if format == CODEC_S20B {
                (CODEC_S32N, Some(s20b_decode), 20)
            } else if format == CODEC_U16B {
                (CODEC_S16N, Some(u16b_decode), 16)
            } else if format == CODEC_U16L {
                (CODEC_S16N, Some(u16l_decode), 16)
            } else if format == CODEC_S16I {
                (CODEC_S16N, Some(s16i_decode), 16)
            } else if format == CODEC_S16N {
                (CODEC_S16N, None, 16)
            } else if format == CODEC_DAT12 {
                (CODEC_S16N, Some(dat12_decode), 12)
            } else if format == CODEC_S8 {
                (CODEC_U8, Some(s8_decode), 8)
            } else if format == CODEC_U8 {
                (CODEC_U8, None, 8)
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported raw audio codec: {}",
                    format
                )));
            };

        if fmt_in.audio.channels == 0 || fmt_in.audio.channels > INPUT_CHAN_MAX {
            return Err(VlcError::InvalidArg(format!(
                "bad channels count (1-{}): {}",
                AOUT_CHAN_MAX, fmt_in.audio.channels
            )));
        }

        if fmt_in.audio.rate == 0 || fmt_in.audio.rate > MAX_SAMPLE_RATE {
            return Err(VlcError::InvalidArg(format!(
                "bad samplerate: {} Hz",
                fmt_in.audio.rate
            )));
        }

        let mut fmt_out = EsFormat {
            category: EsCategory::Audio,
            codec: out_format,
            bitrate: 0,
            audio: AudioFormat {
                format: out_format,
                rate: fmt_in.audio.rate,
                channel_type: fmt_in.audio.channel_type,
                ..AudioFormat::default()
            },
        };

        if fmt_in.audio.physical_channels != 0 {
            fmt_out.audio.physical_channels = fmt_in.audio.physical_channels;
        } else if (fmt_in.audio.channels as usize) < VLC_CHAN_MAPS.len() {
            fmt_out.audio.physical_channels = VLC_CHAN_MAPS[fmt_in.audio.channels as usize];
        } else {
            // Unknown channel map, let the aout/filters decide what to do.
            fmt_out.audio.channels = fmt_in.audio.channels;
            fmt_out.audio.physical_channels = 0;
        }
        aout_format_prepare(&mut fmt_out.audio);

        let framebits = bits * (fmt_out.audio.channels as usize);
        if framebits == 0 {
            return Err(VlcError::InvalidArg("framebits must be non-zero".into()));
        }

        let mut chan_table = [0u8; AOUT_CHAN_MAX];
        let mut chans_to_reorder = 0;
        if (fmt_in.codec == CODEC_S20B || fmt_in.codec == CODEC_DAT12)
            && fmt_out.audio.physical_channels != 0
            && (fmt_out.audio.physical_channels & !AOUT_CHANS_5_1) == 0
        {
            let order: &[u32] = if fmt_out.audio.physical_channels == AOUT_CHANS_3_0 {
                &RTP_CHAN_ORDER_3
            } else {
                &RTP_CHAN_ORDER
            };
            chans_to_reorder = aout_check_channel_reorder(
                Some(order),
                None,
                fmt_out.audio.physical_channels,
                &mut chan_table,
            );
        }

        let end_date = Date::init(fmt_out.audio.rate, 1);

        Ok(Self {
            fmt_in,
            fmt_out,
            decode,
            framebits,
            end_date,
            chan_table,
            chans_to_reorder,
        })
    }

    /// Resets the timestamp interpolator (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Returns the bit width per full multichannel sample frame (`framebits`).
    pub const fn framebits(&self) -> usize {
        self.framebits
    }

    /// Returns the current internal end timestamp.
    pub const fn end_date(&self) -> VlcTick {
        self.end_date.get()
    }

    /// Decodes a single input block (`DecodeBlock`).
    ///
    /// Returns `Ok(None)` when draining (`block == None`), or when the block is
    /// skipped (corrupted, waiting for initial PTS, or fewer than 1 full sample).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        let Some(mut frame) = block else {
            return Ok(None);
        };

        if (frame.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            self.flush();
            if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if frame.pts != VLC_TICK_INVALID && frame.pts != self.end_date.get() {
            self.end_date.set(frame.pts);
        } else if self.end_date.get() == VLC_TICK_INVALID {
            // We've just started the stream, wait for the first PTS.
            return Ok(None);
        }

        let samples = (8 * frame.data.len()) / self.framebits;
        if samples == 0 {
            return Ok(None);
        }

        let mut out = if let Some(decode_fn) = self.decode {
            let out_bytes = samples * (self.fmt_out.audio.bytes_per_frame as usize);
            let mut out_buf = vec![0u8; out_bytes];
            decode_fn(
                &mut out_buf,
                &frame.data,
                samples * (self.fmt_in.audio.channels as usize),
            );
            if self.chans_to_reorder != 0 {
                aout_channel_reorder(
                    &mut out_buf,
                    self.chans_to_reorder,
                    &self.chan_table,
                    self.fmt_out.codec,
                );
            }
            VlcFrame {
                data: out_buf,
                pts: VLC_TICK_INVALID,
                dts: frame.dts,
                length: 0,
                flags: frame.flags,
                nb_samples: samples as u32,
            }
        } else {
            // Passthrough: VLC_CODEC_S32N | VLC_CODEC_S16N | VLC_CODEC_U8
            frame.nb_samples = samples as u32;
            frame.data.truncate(samples * (self.framebits / 8));
            frame
        };

        out.pts = self.end_date.get();
        out.length = self.end_date.increment(samples as u32) - out.pts;
        Ok(Some(out))
    }
}

// ---------------------------------------------------------------------------
// Raw Audio Encoder (`EncoderOpen`, `Encode`)
// ---------------------------------------------------------------------------

/// Raw PCM audio encoder (`modules/codec/araw.c`).
#[derive(Debug, Clone)]
pub struct ArawEncoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    encode: Option<SampleConvertFn>,
}

impl ArawEncoder {
    /// Probes and opens the raw audio encoder (`EncoderOpen`).
    pub fn open(mut fmt_in: EsFormat, mut fmt_out: EsFormat) -> VlcResult<Self> {
        let out_codec = fmt_out.codec;
        let (in_codec, bits_per_sample, encode): (VlcFourcc, u32, Option<SampleConvertFn>) =
            if out_codec == CODEC_S8 {
                (CODEC_U8, 8, Some(s8_decode))
            } else if out_codec == CODEC_U8 {
                (CODEC_U8, 8, None)
            } else if out_codec == CODEC_U16I {
                (CODEC_S16N, 16, Some(u16i_encode))
            } else if out_codec == CODEC_U16N {
                (CODEC_S16N, 16, Some(u16n_encode))
            } else if out_codec == CODEC_S16I {
                (CODEC_S16N, 16, Some(s16i_decode))
            } else if out_codec == CODEC_S16N {
                (CODEC_S16N, 16, None)
            } else if out_codec == CODEC_U24B {
                (CODEC_S32N, 24, Some(u24b_encode))
            } else if out_codec == CODEC_U24L {
                (CODEC_S32N, 24, Some(u24l_encode))
            } else if out_codec == CODEC_S24B {
                (CODEC_S32N, 24, Some(s24b_encode))
            } else if out_codec == CODEC_S24L {
                (CODEC_S32N, 24, Some(s24l_encode))
            } else if out_codec == CODEC_U32I {
                (CODEC_S32N, 32, Some(u32i_encode))
            } else if out_codec == CODEC_U32N {
                (CODEC_S32N, 32, Some(u32n_encode))
            } else if out_codec == CODEC_S32I {
                (CODEC_S32N, 32, Some(s32i_encode))
            } else if out_codec == CODEC_S32N {
                (CODEC_S32N, 32, None)
            } else if is_opposite_f32(out_codec) {
                (CODEC_FL32, 32, Some(f32i_encode))
            } else if out_codec == CODEC_FL32 {
                (CODEC_FL32, 32, None)
            } else if is_opposite_f64(out_codec) {
                (CODEC_FL64, 64, Some(f64i_encode))
            } else if out_codec == CODEC_FL64 {
                (CODEC_FL64, 64, None)
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported raw audio encoder output codec: {}",
                    out_codec
                )));
            };

        fmt_in.codec = in_codec;
        fmt_in.audio.format = in_codec;
        fmt_out.audio.format = out_codec;
        fmt_out.audio.bits_per_sample = bits_per_sample;
        if fmt_out.audio.channels == 0 {
            fmt_out.audio.channels = fmt_in.audio.channels;
        }
        if fmt_out.audio.rate == 0 {
            fmt_out.audio.rate = fmt_in.audio.rate;
        }
        fmt_out.audio.bytes_per_frame =
            (fmt_out.audio.bits_per_sample / 8) * (fmt_in.audio.channels as u32);
        fmt_out.bitrate = (fmt_in.audio.channels as u32)
            .saturating_mul(fmt_in.audio.rate)
            .saturating_mul(fmt_out.audio.bits_per_sample);

        Ok(Self {
            fmt_in,
            fmt_out,
            encode,
        })
    }

    /// Encodes one audio block (`Encode`).
    pub fn encode(&self, input: Option<&VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        let Some(in_frame) = input else {
            return Ok(None);
        };

        let out_bytes =
            (in_frame.nb_samples as usize) * (self.fmt_out.audio.bytes_per_frame as usize);
        let mut out_data = vec![0u8; out_bytes];

        if let Some(encode_fn) = self.encode {
            let channels = if self.fmt_out.audio.channels != 0 {
                self.fmt_out.audio.channels
            } else {
                self.fmt_in.audio.channels
            };
            encode_fn(
                &mut out_data,
                &in_frame.data,
                (in_frame.nb_samples as usize) * (channels as usize),
            );
        } else {
            if out_data.len() < in_frame.data.len() {
                return Err(VlcError::InvalidArg(
                    "encoder output buffer smaller than input block".into(),
                ));
            }
            out_data[..in_frame.data.len()].copy_from_slice(&in_frame.data);
        }

        Ok(Some(VlcFrame {
            data: out_data,
            pts: in_frame.pts,
            dts: in_frame.dts,
            length: in_frame.length,
            flags: in_frame.flags,
            nb_samples: in_frame.nb_samples,
        }))
    }
}

#[inline]
fn is_opposite_f32(codec: VlcFourcc) -> bool {
    #[cfg(target_endian = "big")]
    {
        codec == CODEC_F32L
    }
    #[cfg(target_endian = "little")]
    {
        codec == CODEC_F32B
    }
}

#[inline]
fn is_opposite_f64(codec: VlcFourcc) -> bool {
    #[cfg(target_endian = "big")]
    {
        codec == CODEC_F64L
    }
    #[cfg(target_endian = "little")]
    {
        codec == CODEC_F64B
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fourcc_audio_alias_resolution() {
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_ARAW, 8), Some(CODEC_U8));
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_ARAW, 16), Some(CODEC_S16L));
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_ARAW, 24), Some(CODEC_S24L));
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_ARAW, 32), Some(CODEC_S32L));
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_ARAW, 64), None);

        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_AFLT, 32), Some(CODEC_FL32));
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_AFLT, 64), Some(CODEC_FL64));
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_AFLT, 16), None);

        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_TWOS, 16), Some(CODEC_S16B));
        assert_eq!(vlc_fourcc_get_codec_audio(CODEC_SOWT, 24), Some(CODEC_S24L));
    }

    #[test]
    fn dat12_and_s20b_decoding() {
        assert_eq!(dat12_to_s16(0x000), 0);
        assert_eq!(dat12_to_s16(0x800), i16::MIN);
        assert_eq!(dat12_to_s16(0xFFF), -1);
        assert_eq!(dat12_to_s16(0x7FF), 32704);

        // 2 packed DAT12 samples: 0x001 and 0xFFF -> [0x00, 0x1F, 0xFF]
        let mut dat_out = [0u8; 4];
        dat12_decode(&mut dat_out, &[0x00, 0x1F, 0xFF], 2);
        let s0 = i16::from_ne_bytes([dat_out[0], dat_out[1]]);
        let s1 = i16::from_ne_bytes([dat_out[2], dat_out[3]]);
        assert_eq!(s0, 1);
        assert_eq!(s1, -1);

        // 2 packed S20B samples (5 bytes): 0x12345 and 0xABCDE
        let mut s20_out = [0u8; 8];
        s20b_decode(&mut s20_out, &[0x12, 0x34, 0x5A, 0xBC, 0xDE], 2);
        let v0 = i32::from_ne_bytes([s20_out[0], s20_out[1], s20_out[2], s20_out[3]]);
        let v1 = i32::from_ne_bytes([s20_out[4], s20_out[5], s20_out[6], s20_out[7]]);
        assert_eq!(v0, 0x1234_5000u32 as i32);
        assert_eq!(v1, 0xABCD_E000u32 as i32);
    }

    #[test]
    fn decoder_s24b_and_float_sanitization() {
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = CODEC_S24B;
        fmt_in.audio.rate = 48_000;
        fmt_in.audio.channels = 2;

        let mut dec = ArawDecoder::open(fmt_in).expect("S24B decoder should open");
        assert_eq!(dec.fmt_out.codec, CODEC_S32N);
        assert_eq!(dec.framebits(), 48);

        // 1 stereo frame = 6 bytes -> 2 * 32-bit samples = 8 bytes
        let mut frame = VlcFrame::new(vec![0x7F, 0x00, 0x01, 0x80, 0x00, 0x02]);
        frame.pts = VLC_TICK_0 + 1_000;

        let out = dec.decode_block(Some(frame)).unwrap().unwrap();
        assert_eq!(out.nb_samples, 1);
        assert_eq!(out.pts, VLC_TICK_0 + 1_000);
        assert_eq!(out.data.len(), 8);
        assert_eq!(
            i32::from_ne_bytes([out.data[0], out.data[1], out.data[2], out.data[3]]),
            0x7F00_0100
        );
        assert_eq!(
            i32::from_ne_bytes([out.data[4], out.data[5], out.data[6], out.data[7]]),
            0x8000_0200u32 as i32
        );

        // Non-finite floats should be clamped to 0.0
        let mut f_in = Vec::new();
        f_in.extend_from_slice(&1.5f32.to_ne_bytes());
        f_in.extend_from_slice(&f32::NAN.to_ne_bytes());
        f_in.extend_from_slice(&f32::INFINITY.to_ne_bytes());
        let mut f_out = [0u8; 12];
        f32n_decode(&mut f_out, &f_in, 3);
        assert_eq!(
            f32::from_ne_bytes([f_out[0], f_out[1], f_out[2], f_out[3]]),
            1.5
        );
        assert_eq!(
            f32::from_ne_bytes([f_out[4], f_out[5], f_out[6], f_out[7]]),
            0.0
        );
        assert_eq!(
            f32::from_ne_bytes([f_out[8], f_out[9], f_out[10], f_out[11]]),
            0.0
        );
    }

    #[test]
    fn encoder_u24l_and_decoder_roundtrip() {
        let mut fmt_in = EsFormat::default();
        fmt_in.audio.rate = 44_100;
        fmt_in.audio.channels = 1;

        let mut fmt_out = EsFormat::default();
        fmt_out.codec = CODEC_U24L;
        fmt_out.audio.rate = 44_100;
        fmt_out.audio.channels = 1;

        let enc = ArawEncoder::open(fmt_in, fmt_out).expect("U24L encoder should open");
        assert_eq!(enc.fmt_in.codec, CODEC_S32N);
        assert_eq!(enc.fmt_out.audio.bytes_per_frame, 3);

        let mut src = Vec::new();
        src.extend_from_slice(&0i32.to_ne_bytes());
        src.extend_from_slice(&(0x1234_5600i32).to_ne_bytes());

        let mut in_frame = VlcFrame::new(src);
        in_frame.nb_samples = 2;
        in_frame.pts = VLC_TICK_0;

        let encoded = enc.encode(Some(&in_frame)).unwrap().unwrap();
        assert_eq!(encoded.data.len(), 6);

        let mut dec_fmt = EsFormat::default();
        dec_fmt.codec = CODEC_U24L;
        dec_fmt.audio.rate = 44_100;
        dec_fmt.audio.channels = 1;
        let mut dec = ArawDecoder::open(dec_fmt).unwrap();
        let decoded = dec.decode_block(Some(encoded)).unwrap().unwrap();

        assert_eq!(decoded.nb_samples, 2);
        assert_eq!(
            i32::from_ne_bytes([
                decoded.data[0],
                decoded.data[1],
                decoded.data[2],
                decoded.data[3]
            ]),
            0
        );
        assert_eq!(
            i32::from_ne_bytes([
                decoded.data[4],
                decoded.data[5],
                decoded.data[6],
                decoded.data[7]
            ]),
            0x1234_5600
        );
    }

    #[test]
    fn rtp_channel_reorder_for_s20b_5_1() {
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = CODEC_S20B;
        fmt_in.audio.rate = 48_000;
        fmt_in.audio.channels = 6;

        let mut dec = ArawDecoder::open(fmt_in).expect("S20B 5.1 decoder should open");
        assert_eq!(dec.chans_to_reorder, 6);

        // 6 channels * 20 bits = 120 bits = 15 bytes for 1 frame
        // RTP order: L, RL, C, R, RR, LFE -> WG4 order: L, R, RL, RR, C, LFE
        let mut raw = vec![0u8; 15];
        // Pack 6 x 20-bit values: 1, 2, 3, 4, 5, 6 (top 20 bits of each 32-bit slot)
        // Pair 0 (1, 2): 0x00001_00002 -> bytes [00, 00, 10, 00, 02]
        raw[0..5].copy_from_slice(&[0x00, 0x00, 0x10, 0x00, 0x02]);
        // Pair 1 (3, 4): 0x00003_00004 -> bytes [00, 00, 30, 00, 04]
        raw[5..10].copy_from_slice(&[0x00, 0x00, 0x30, 0x00, 0x04]);
        // Pair 2 (5, 6): 0x00005_00006 -> bytes [00, 00, 50, 00, 06]
        raw[10..15].copy_from_slice(&[0x00, 0x00, 0x50, 0x00, 0x06]);

        let mut frame = VlcFrame::new(raw);
        frame.pts = VLC_TICK_0;
        let out = dec.decode_block(Some(frame)).unwrap().unwrap();
        let vals: Vec<i32> = out
            .data
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]) >> 12)
            .collect();
        // WG4 order: L(1), R(4), RL(2), RR(5), C(3), LFE(6)
        assert_eq!(vals, vec![1, 4, 2, 5, 3, 6]);
    }
}
