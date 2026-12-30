//! Pure-Rust port of `videolan/vlc` `modules/codec/adpcm.c` (ADPCM audio decoder).
//!
//! Ported from upstream `videolan/vlc` (`modules/codec/adpcm.c`).
//! Original C module copyright (C) 2001, 2002 VLC authors and VideoLAN
//! (Authors: Laurent Aimar, Rémi Denis-Courmont).
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// FourCC for QuickTime IMA ADPCM (`'ima4'`).
pub const VLC_CODEC_ADPCM_IMA_QT: VlcFourcc = VlcFourcc::from_bytes(*b"ima4");
/// FourCC for Microsoft/WAV IMA ADPCM (`"ms\x00\x11"`).
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x11]);
/// FourCC for Microsoft ADPCM (`"ms\x00\x02"`).
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x02]);
/// FourCC for Duck DK4 ADPCM (`"ms\x00\x61"`).
pub const VLC_CODEC_ADPCM_DK4: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x61]);
/// FourCC for Duck DK3 ADPCM (`"ms\x00\x62"`).
pub const VLC_CODEC_ADPCM_DK3: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x62]);
/// FourCC for Electronic Arts XA/EA ADPCM (`"XAJ\x00"`).
pub const VLC_CODEC_ADPCM_XA_EA: VlcFourcc = VlcFourcc::from_bytes([b'X', b'A', b'J', 0x00]);

/// FourCC for signed 16-bit little-endian PCM (`'s16l'`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// FourCC for signed 16-bit big-endian PCM (`'s16b'`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// FourCC for signed 16-bit native-endian PCM.
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
/// FourCC for signed 16-bit native-endian PCM.
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Frame flag indicating discontinuity (`VLC_FRAME_FLAG_DISCONTINUITY` / `BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Frame flag indicating corrupted data (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Maximum channels supported by EA ADPCM (`MAX_CHAN`).
pub const MAX_EA_CHANNELS: usize = 5;

/// Channel bitmasks from `include/vlc_es.h` (`AOUT_CHAN_*` / `vlc_chan_maps`).
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_LFE: u16 = 1 << 12;

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_FRONT_LEFT | AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_SIDE_LEFT | AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u16 = AOUT_CHANS_6_0 | AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_1: u16 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

/// Default VLC channel layout mask indexed by channel count (`vlc_chan_maps`).
pub const VLC_CHAN_MAPS: [u16; 10] = [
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

/// Step index adjustment table (`i_index_table` from `adpcm.c`).
pub const INDEX_TABLE: [i32; 16] = [
    -1, -1, -1, -1, 2, 4, 6, 8,
    -1, -1, -1, -1, 2, 4, 6, 8,
];

/// IMA ADPCM step size table (`i_step_table` from `adpcm.c`).
pub const STEP_TABLE: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17,
    19, 21, 23, 25, 28, 31, 34, 37, 41, 45,
    50, 55, 60, 66, 73, 80, 88, 97, 107, 118,
    130, 143, 157, 173, 190, 209, 230, 253, 279, 307,
    337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
    876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358,
    5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899,
    15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// MS ADPCM delta adaptation table (`i_adaptation_table` from `adpcm.c`).
pub const ADAPTATION_TABLE: [i32; 16] = [
    230, 230, 230, 230, 307, 409, 512, 614,
    768, 614, 512, 409, 307, 230, 230, 230,
];

/// MS ADPCM predictor coefficient 1 table (`i_adaptation_coeff1` from `adpcm.c`).
pub const ADAPTATION_COEFF1: [i32; 7] = [256, 512, 0, 192, 240, 460, 392];

/// MS ADPCM predictor coefficient 2 table (`i_adaptation_coeff2` from `adpcm.c`).
pub const ADAPTATION_COEFF2: [i32; 7] = [0, -256, 0, 64, 0, -208, -232];

/// Electronic Arts ADPCM coefficient table (`EATable` from `DecodeAdpcmEA`).
pub const EA_TABLE: [i16; 20] = [
    0x0000,
    0x00F0,
    0x01CC,
    0x0188,
    0x0000,
    0x0000,
    0xFF30_u16 as i16,
    0xFF24_u16 as i16,
    0x0000,
    0x0001,
    0x0003,
    0x0004,
    0x0007,
    0x0008,
    0x000A,
    0x000B,
    0x0000,
    0xFFFF_u16 as i16,
    0xFFFD_u16 as i16,
    0xFFFC_u16 as i16,
];

/// Supported ADPCM codec variants (`enum adpcm_codec_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AdpcmCodec {
    ImaQt,
    ImaWav,
    Ms,
    Dk3,
    Dk4,
    Ea,
}

/// Audio stream format description (`audio_format_t` / `es_format_t` subset used by `adpcm.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u16,
    pub bits_per_sample: u32,
    pub block_align: usize,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            codec: VlcFourcc::default(),
            rate: 0,
            channels: 0,
            physical_channels: 0,
            bits_per_sample: 0,
            block_align: 0,
        }
    }
}

/// Error-free Bresenham timestamp accumulator (`date_t` from `vlc_tick.h` / `mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Date {
    /// Equivalent to `date_Init`.
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Equivalent to `date_Set`.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Equivalent to `date_Get`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Equivalent to `date_Increment`.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div_num = self.divider_num as i128;
        let quot = (dividend / div_num) as i64;
        let rem = (dividend % div_num) as u32;

        self.date += quot;
        self.remainder += rem;

        if self.remainder >= self.divider_num {
            self.date += 1;
            self.remainder -= self.divider_num;
        }

        self.date
    }
}

/// Per-channel state for MS ADPCM (`adpcm_ms_channel_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AdpcmMsChannel {
    pub idelta: i32,
    pub sample1: i32,
    pub sample2: i32,
    pub coeff1: i32,
    pub coeff2: i32,
}

/// Per-channel state for IMA-WAV / IMA-QT / DK4 / DK3 (`adpcm_ima_wav_channel_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AdpcmImaWavChannel {
    pub predictor: i32,
    pub step_index: i32,
}

/// Expand one 4-bit MS ADPCM nibble (`AdpcmMsExpandNibble`).
pub fn adpcm_ms_expand_nibble(channel: &mut AdpcmMsChannel, nibble: u8) -> i16 {
    let nibble = (nibble & 0x0f) as i32;
    let snibble = nibble - if (nibble & 0x08) != 0 { 0x10 } else { 0 };

    let mut predictor =
        (channel.sample1 * channel.coeff1 + channel.sample2 * channel.coeff2) / 256
            + snibble * channel.idelta;

    predictor = predictor.clamp(-32768, 32767);

    channel.sample2 = channel.sample1;
    channel.sample1 = predictor;

    channel.idelta = (ADAPTATION_TABLE[nibble as usize] * channel.idelta) / 256;
    if channel.idelta < 16 {
        channel.idelta = 16;
    }

    predictor as i16
}

/// Expand one 4-bit IMA ADPCM nibble (`AdpcmImaWavExpandNibble`).
pub fn adpcm_ima_wav_expand_nibble(channel: &mut AdpcmImaWavChannel, nibble: u8) -> i16 {
    let step = STEP_TABLE[channel.step_index.clamp(0, 88) as usize];
    let mut diff = step >> 3;
    if (nibble & 0x04) != 0 {
        diff += step;
    }
    if (nibble & 0x02) != 0 {
        diff += step >> 1;
    }
    if (nibble & 0x01) != 0 {
        diff += step >> 2;
    }
    if (nibble & 0x08) != 0 {
        channel.predictor -= diff;
    } else {
        channel.predictor += diff;
    }

    channel.predictor = channel.predictor.clamp(-32768, 32767);
    channel.step_index =
        (channel.step_index + INDEX_TABLE[(nibble & 0x0f) as usize]).clamp(0, 88);

    channel.predictor as i16
}

#[inline]
fn read_byte(buf: &[u8], pos: &mut usize) -> u8 {
    let b = buf[*pos];
    *pos += 1;
    b
}

#[inline]
fn read_word_i32(buf: &[u8], pos: &mut usize) -> i32 {
    let lo = buf[*pos];
    let hi = buf[*pos + 1];
    *pos += 2;
    i16::from_le_bytes([lo, hi]) as i32
}

/// Decode one MS ADPCM block (`DecodeAdpcmMs`).
pub fn decode_adpcm_ms(
    channels: u8,
    samples_per_block: usize,
    samples: &mut [i16],
    buffer: &[u8],
) {
    if samples_per_block < 2 {
        return;
    }
    let stereo = channels == 2;
    let header_len = if stereo { 14 } else { 7 };
    if buffer.len() < header_len {
        return;
    }

    let mut ch = [AdpcmMsChannel::default(); 2];
    let mut pos = 0usize;

    let pred0 = (read_byte(buffer, &mut pos) as i32).clamp(0, 6) as usize;
    ch[0].coeff1 = ADAPTATION_COEFF1[pred0];
    ch[0].coeff2 = ADAPTATION_COEFF2[pred0];

    if stereo {
        let pred1 = (read_byte(buffer, &mut pos) as i32).clamp(0, 6) as usize;
        ch[1].coeff1 = ADAPTATION_COEFF1[pred1];
        ch[1].coeff2 = ADAPTATION_COEFF2[pred1];
    }

    ch[0].idelta = read_word_i32(buffer, &mut pos);
    if stereo {
        ch[1].idelta = read_word_i32(buffer, &mut pos);
    }

    ch[0].sample1 = read_word_i32(buffer, &mut pos);
    if stereo {
        ch[1].sample1 = read_word_i32(buffer, &mut pos);
    }

    ch[0].sample2 = read_word_i32(buffer, &mut pos);
    if stereo {
        ch[1].sample2 = read_word_i32(buffer, &mut pos);
    }

    let mut out = 0usize;
    if stereo {
        if out + 4 <= samples.len() {
            samples[out] = ch[0].sample2 as i16;
            samples[out + 1] = ch[1].sample2 as i16;
            samples[out + 2] = ch[0].sample1 as i16;
            samples[out + 3] = ch[1].sample1 as i16;
            out += 4;
        }
    } else if out + 2 <= samples.len() {
        samples[out] = ch[0].sample2 as i16;
        samples[out + 1] = ch[0].sample1 as i16;
        out += 2;
    }

    let mut remaining = samples_per_block - 2;
    while remaining >= 2 && pos < buffer.len() && out + 2 <= samples.len() {
        let byte = buffer[pos];
        samples[out] = adpcm_ms_expand_nibble(&mut ch[0], byte >> 4);
        samples[out + 1] = adpcm_ms_expand_nibble(&mut ch[usize::from(stereo)], byte & 0x0f);
        out += 2;
        pos += 1;
        remaining -= 2;
    }
}

/// Decode one IMA-WAV ADPCM block (`DecodeAdpcmImaWav`).
pub fn decode_adpcm_ima_wav(channels: u8, block_size: usize, samples: &mut [i16], buffer: &[u8]) {
    let stereo = channels == 2;
    let header_len = if stereo { 8 } else { 4 };
    if buffer.len() < block_size || block_size < header_len {
        return;
    }

    let mut ch = [AdpcmImaWavChannel::default(); 2];
    let mut pos = 0usize;

    ch[0].predictor = read_word_i32(buffer, &mut pos);
    ch[0].step_index = (read_byte(buffer, &mut pos) as i32).clamp(0, 88);
    pos += 1;

    if stereo {
        ch[1].predictor = read_word_i32(buffer, &mut pos);
        ch[1].step_index = (read_byte(buffer, &mut pos) as i32).clamp(0, 88);
        pos += 1;
    }

    let mut out = 0usize;
    if stereo {
        let mut nibbles = 2 * (block_size - 8);
        while nibbles > 15 && pos + 8 <= buffer.len() && out + 16 <= samples.len() {
            for i in 0..4 {
                let b = buffer[pos + i];
                samples[out + i * 4] = adpcm_ima_wav_expand_nibble(&mut ch[0], b & 0x0f);
                samples[out + i * 4 + 2] = adpcm_ima_wav_expand_nibble(&mut ch[0], b >> 4);
            }
            pos += 4;

            for i in 0..4 {
                let b = buffer[pos + i];
                samples[out + i * 4 + 1] = adpcm_ima_wav_expand_nibble(&mut ch[1], b & 0x0f);
                samples[out + i * 4 + 3] = adpcm_ima_wav_expand_nibble(&mut ch[1], b >> 4);
            }
            pos += 4;
            out += 16;
            nibbles -= 16;
        }
    } else {
        let mut nibbles = 2 * (block_size - 4);
        while nibbles > 0 && pos < buffer.len() && out + 2 <= samples.len() {
            let b = buffer[pos];
            samples[out] = adpcm_ima_wav_expand_nibble(&mut ch[0], b & 0x0f);
            samples[out + 1] = adpcm_ima_wav_expand_nibble(&mut ch[0], b >> 4);
            out += 2;
            pos += 1;
            nibbles -= 2;
        }
    }
}

/// Decode one QuickTime IMA4 ADPCM block (`DecodeAdpcmImaQT`).
pub fn decode_adpcm_ima_qt(channels: u8, block_size: usize, samples: &mut [i16], buffer: &[u8]) {
    let chans = channels as usize;
    if chans == 0 || chans > 2 || buffer.len() < block_size {
        return;
    }

    let mut ch = [AdpcmImaWavChannel::default(); 2];
    let mut pos = 0usize;
    let mut sample_base = 0usize;
    let chunks = block_size / (34 * chans);

    for _ in 0..chunks {
        for ch_idx in 0..chans {
            if pos + 34 > buffer.len() {
                return;
            }
            let b0 = buffer[pos] as i32;
            let b1 = buffer[pos + 1] as i32;
            ch[ch_idx].predictor = ((((b0 << 1) | (b1 >> 7)) << 7) as i16) as i32;
            ch[ch_idx].step_index = (b1 & 0x7f).clamp(0, 88);
            pos += 2;

            let mut out_idx = sample_base + ch_idx;
            for _ in (0..64).step_by(2) {
                let b = buffer[pos];
                if out_idx < samples.len() {
                    samples[out_idx] = adpcm_ima_wav_expand_nibble(&mut ch[ch_idx], b & 0x0f);
                }
                out_idx += chans;
                if out_idx < samples.len() {
                    samples[out_idx] =
                        adpcm_ima_wav_expand_nibble(&mut ch[ch_idx], (b >> 4) & 0x0f);
                }
                out_idx += chans;
                pos += 1;
            }
        }
        sample_base += 64 * chans;
    }
}

/// Decode one Duck DK4 ADPCM block (`DecodeAdpcmDk4`).
pub fn decode_adpcm_dk4(channels: u8, block_size: usize, samples: &mut [i16], buffer: &[u8]) {
    let stereo = channels == 2;
    let header_len = 4 * if stereo { 2 } else { 1 };
    if buffer.len() < block_size || block_size < header_len {
        return;
    }

    let mut ch = [AdpcmImaWavChannel::default(); 2];
    let mut pos = 0usize;

    ch[0].predictor = read_word_i32(buffer, &mut pos);
    ch[0].step_index = (read_byte(buffer, &mut pos) as i32).clamp(0, 88);
    pos += 1;

    if stereo {
        ch[1].predictor = read_word_i32(buffer, &mut pos);
        ch[1].step_index = (read_byte(buffer, &mut pos) as i32).clamp(0, 88);
        pos += 1;
    }

    let mut out = 0usize;
    if out < samples.len() {
        samples[out] = ch[0].predictor as i16;
        out += 1;
    }
    if stereo && out < samples.len() {
        samples[out] = ch[1].predictor as i16;
        out += 1;
    }

    let data_bytes = block_size - header_len;
    for _ in 0..data_bytes {
        if pos >= buffer.len() || out + 2 > samples.len() {
            break;
        }
        let b = buffer[pos];
        samples[out] = adpcm_ima_wav_expand_nibble(&mut ch[0], b >> 4);
        samples[out + 1] =
            adpcm_ima_wav_expand_nibble(&mut ch[usize::from(stereo)], b & 0x0f);
        out += 2;
        pos += 1;
    }
}

/// Decode one Duck DK3 ADPCM block (`DecodeAdpcmDk3`).
pub fn decode_adpcm_dk3(block_size: usize, samples: &mut [i16], buffer: &[u8]) {
    if buffer.len() < block_size || block_size <= 16 {
        return;
    }

    let mut sum = AdpcmImaWavChannel::default();
    let mut diff = AdpcmImaWavChannel::default();
    let mut pos = 10usize;

    sum.predictor = read_word_i32(buffer, &mut pos);
    diff.predictor = read_word_i32(buffer, &mut pos);
    sum.step_index = (read_byte(buffer, &mut pos) as i32).clamp(0, 88);
    diff.step_index = (read_byte(buffer, &mut pos) as i32).clamp(0, 88);

    let mut diff_value = diff.predictor;
    let mut out = 0usize;

    while pos + 1 < block_size {
        let b0 = buffer[pos];
        adpcm_ima_wav_expand_nibble(&mut sum, b0 & 0x0f);
        adpcm_ima_wav_expand_nibble(&mut diff, b0 >> 4);

        diff_value = (diff_value + diff.predictor) / 2;

        if out + 2 <= samples.len() {
            samples[out] = (sum.predictor + diff_value) as i16;
            samples[out + 1] = (sum.predictor - diff_value) as i16;
            out += 2;
        }
        pos += 1;

        let b1 = buffer[pos];
        adpcm_ima_wav_expand_nibble(&mut sum, b1 & 0x0f);

        if out + 2 <= samples.len() {
            samples[out] = (sum.predictor + diff_value) as i16;
            samples[out + 1] = (sum.predictor - diff_value) as i16;
            out += 2;
        }

        adpcm_ima_wav_expand_nibble(&mut sum, b1 >> 4);
        pos += 1;

        if pos < block_size {
            let b2 = buffer[pos];
            adpcm_ima_wav_expand_nibble(&mut diff, b2 & 0x0f);
            diff_value = (diff_value + diff.predictor) / 2;

            if out + 2 <= samples.len() {
                samples[out] = (sum.predictor + diff_value) as i16;
                samples[out + 1] = (sum.predictor - diff_value) as i16;
                out += 2;
            }

            adpcm_ima_wav_expand_nibble(&mut sum, b2 >> 4);
            pos += 1;

            if out + 2 <= samples.len() {
                samples[out] = (sum.predictor + diff_value) as i16;
                samples[out + 1] = (sum.predictor - diff_value) as i16;
                out += 2;
            }
        }
    }
}

/// Decode one Electronic Arts XA/EA ADPCM block (`DecodeAdpcmEA`).
pub fn decode_adpcm_ea(
    channels: u8,
    block_size: usize,
    prev_state: &mut [i16],
    samples: &mut [i16],
    buffer: &[u8],
) {
    let chans = channels as usize;
    if chans == 0 || chans > MAX_EA_CHANNELS || prev_state.len() < 2 * chans || buffer.len() < block_size {
        return;
    }

    let mut c1 = [0i32; MAX_EA_CHANNELS];
    let mut c2 = [0i32; MAX_EA_CHANNELS];
    let mut d = [0u32; MAX_EA_CHANNELS];

    let (prev, cur) = prev_state.split_at_mut(chans);

    for c in 0..chans {
        if c >= block_size {
            return;
        }
        let input = buffer[c] as usize;
        c1[c] = EA_TABLE[input >> 4] as i32;
        c2[c] = EA_TABLE[(input >> 4) + 4] as i32;
        d[c] = ((input & 0x0f) + 8) as u32;
    }

    let mut pos = chans;
    let mut out = 0usize;
    while pos + chans <= block_size {
        for c in 0..chans {
            let u = ((buffer[pos + c] as u32) & 0xf0) << 24;
            let shifted = (u as i32) >> d[c];
            let s = ((shifted + (cur[c] as i32) * c1[c] + (prev[c] as i32) * c2[c] + 0x80) >> 8)
                .clamp(-32768, 32767);
            prev[c] = cur[c];
            cur[c] = s as i16;
            if out < samples.len() {
                samples[out] = s as i16;
                out += 1;
            }
        }

        for c in 0..chans {
            let u = ((buffer[pos + c] as u32) & 0x0f) << 28;
            let shifted = (u as i32) >> d[c];
            let s = ((shifted + (cur[c] as i32) * c1[c] + (prev[c] as i32) * c2[c] + 0x80) >> 8)
                .clamp(-32768, 32767);
            prev[c] = cur[c];
            cur[c] = s as i16;
            if out < samples.len() {
                samples[out] = s as i16;
                out += 1;
            }
        }

        pos += chans;
    }
}

/// Stateful ADPCM decoder corresponding to `decoder_t` + `decoder_sys_t` in `adpcm.c`.
#[derive(Debug, Clone)]
pub struct AdpcmDecoder {
    codec: AdpcmCodec,
    block_size: usize,
    samples_per_block: usize,
    end_date: Date,
    prev: Vec<i16>,
    fmt_out: AudioFormat,
}

impl AdpcmDecoder {
    /// Probe and open the ADPCM decoder (`OpenDecoder`).
    pub fn open(fmt_in: &AudioFormat) -> VlcResult<Self> {
        let mut max_channels: u8 = 5;
        let mut prev = Vec::new();

        let codec = if fmt_in.codec == VLC_CODEC_ADPCM_IMA_QT {
            max_channels = 2;
            AdpcmCodec::ImaQt
        } else if fmt_in.codec == VLC_CODEC_ADPCM_IMA_WAV {
            max_channels = 2;
            AdpcmCodec::ImaWav
        } else if fmt_in.codec == VLC_CODEC_ADPCM_MS {
            max_channels = 2;
            AdpcmCodec::Ms
        } else if fmt_in.codec == VLC_CODEC_ADPCM_DK4 {
            max_channels = 2;
            AdpcmCodec::Dk4
        } else if fmt_in.codec == VLC_CODEC_ADPCM_DK3 {
            max_channels = 2;
            AdpcmCodec::Dk3
        } else if fmt_in.codec == VLC_CODEC_ADPCM_XA_EA {
            AdpcmCodec::Ea
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported ADPCM codec: {}",
                fmt_in.codec
            )));
        };

        if fmt_in.rate == 0 {
            return Err(VlcError::InvalidArg("bad samplerate".to_owned()));
        }

        let mut channels = fmt_in.channels;
        if channels == 0 || channels > max_channels {
            return Err(VlcError::InvalidArg(format!(
                "invalid number of channels {channels}"
            )));
        }

        if codec == AdpcmCodec::Ea {
            prev.resize(2 * channels as usize, 0);
        }

        let block_size = if fmt_in.block_align == 0 {
            if codec == AdpcmCodec::ImaQt {
                34 * channels as usize
            } else {
                1024
            }
        } else {
            fmt_in.block_align
        };

        let chans_usize = channels as usize;
        let samples_per_block = match codec {
            AdpcmCodec::ImaQt => {
                if block_size >= 34 * chans_usize {
                    (block_size / (34 * chans_usize)) * 64
                } else {
                    0
                }
            }
            AdpcmCodec::ImaWav => {
                if channels == 2 && block_size >= (4 + 4) * 2 {
                    let padding = block_size % 8;
                    2 * (block_size - 4 * chans_usize - padding) / chans_usize
                } else if channels == 1 && block_size > 4 {
                    2 * (block_size - 4) / chans_usize
                } else {
                    0
                }
            }
            AdpcmCodec::Ms => {
                if block_size >= 7 * chans_usize {
                    2 * (block_size - 7 * chans_usize) / chans_usize + 2
                } else {
                    0
                }
            }
            AdpcmCodec::Dk4 => {
                if block_size >= 4 * chans_usize {
                    2 * (block_size - 4 * chans_usize) / chans_usize + 1
                } else {
                    0
                }
            }
            AdpcmCodec::Dk3 => {
                // DK3 is always stereo (matches `i_channels = 2` in adpcm.c).
                channels = 2;
                if block_size > 16 {
                    let payload = block_size - 16;
                    4 * (payload / 3) + if payload % 3 == 2 { 2 } else { 0 }
                } else {
                    0
                }
            }
            AdpcmCodec::Ea => {
                if block_size > chans_usize {
                    2 * (block_size - chans_usize) / chans_usize
                } else {
                    0
                }
            }
        };

        if samples_per_block == 0 {
            return Err(VlcError::Generic(
                "error computing number of samples per block".to_owned(),
            ));
        }

        let fmt_out = AudioFormat {
            codec: VLC_CODEC_S16N,
            rate: fmt_in.rate,
            channels,
            physical_channels: VLC_CHAN_MAPS[channels as usize],
            bits_per_sample: 16,
            block_align: 0,
        };

        Ok(Self {
            codec,
            block_size,
            samples_per_block,
            end_date: Date::new(fmt_out.rate, 1),
            prev,
            fmt_out,
        })
    }

    /// Return the negotiated output PCM format (`fmt_out`).
    pub const fn output_format(&self) -> &AudioFormat {
        &self.fmt_out
    }

    /// Return the active ADPCM codec variant.
    pub const fn codec(&self) -> AdpcmCodec {
        self.codec
    }

    /// Return the expected input block size in bytes (`i_block`).
    pub const fn block_size(&self) -> usize {
        self.block_size
    }

    /// Return the number of output samples per channel per block (`i_samplesperblock`).
    pub const fn samples_per_block(&self) -> usize {
        self.samples_per_block
    }

    /// Flush decoder timestamp state (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Decode a single ADPCM block from `block.data[*offset..]` (`DecodeBlock`).
    ///
    /// Returns `None` if the block is dropped or insufficient bytes remain.
    pub fn decode_block(&mut self, block: &mut VlcFrame, offset: &mut usize) -> Option<VlcFrame> {
        if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                *offset = block.data.len();
                return None;
            }
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.end_date.get() {
            self.end_date.set(block.pts);
        } else if self.end_date.get() == VLC_TICK_INVALID {
            *offset = block.data.len();
            return None;
        }

        // Don't re-use the same pts twice.
        block.pts = VLC_TICK_INVALID;

        let remaining = block.data.len().saturating_sub(*offset);
        if remaining < self.block_size {
            *offset = block.data.len();
            return None;
        }

        let in_slice = &block.data[*offset..*offset + self.block_size];
        let total_pcm_samples = self.samples_per_block * self.fmt_out.channels as usize;
        let mut pcm = vec![0i16; total_pcm_samples];

        match self.codec {
            AdpcmCodec::ImaQt => {
                decode_adpcm_ima_qt(self.fmt_out.channels, self.block_size, &mut pcm, in_slice);
            }
            AdpcmCodec::ImaWav => {
                decode_adpcm_ima_wav(self.fmt_out.channels, self.block_size, &mut pcm, in_slice);
            }
            AdpcmCodec::Ms => {
                decode_adpcm_ms(
                    self.fmt_out.channels,
                    self.samples_per_block,
                    &mut pcm,
                    in_slice,
                );
            }
            AdpcmCodec::Dk4 => {
                decode_adpcm_dk4(self.fmt_out.channels, self.block_size, &mut pcm, in_slice);
            }
            AdpcmCodec::Dk3 => {
                decode_adpcm_dk3(self.block_size, &mut pcm, in_slice);
            }
            AdpcmCodec::Ea => {
                decode_adpcm_ea(
                    self.fmt_out.channels,
                    self.block_size,
                    &mut self.prev,
                    &mut pcm,
                    in_slice,
                );
            }
        }

        let out_pts = self.end_date.get();
        let next_pts = self.end_date.increment(self.samples_per_block as u32);
        let out_length = next_pts - out_pts;

        let mut out_bytes = Vec::with_capacity(pcm.len() * 2);
        for sample in pcm {
            out_bytes.extend_from_slice(&sample.to_ne_bytes());
        }

        let mut out_frame = VlcFrame::new(out_bytes);
        out_frame.pts = out_pts;
        out_frame.length = out_length;
        out_frame.nb_samples = self.samples_per_block as u32;

        *offset += self.block_size;
        Some(out_frame)
    }

    /// Decode all complete ADPCM blocks contained in `block` (`DecodeAudio`).
    pub fn decode_audio(&mut self, block: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let Some(mut blk) = block else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        let mut offset = 0usize;
        while let Some(decoded) = self.decode_block(&mut blk, &mut offset) {
            out.push(decoded);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_ne_samples(frame: &VlcFrame) -> Vec<i16> {
        frame
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect()
    }

    #[test]
    fn open_decoder_validates_format_and_computes_block_samples() {
        let bad_codec = AudioFormat {
            codec: VLC_CODEC_S16L,
            rate: 44100,
            channels: 2,
            ..Default::default()
        };
        assert!(matches!(
            AdpcmDecoder::open(&bad_codec),
            Err(VlcError::Unsupported(_))
        ));

        let bad_rate = AudioFormat {
            codec: VLC_CODEC_ADPCM_MS,
            rate: 0,
            channels: 1,
            ..Default::default()
        };
        assert!(matches!(
            AdpcmDecoder::open(&bad_rate),
            Err(VlcError::InvalidArg(_))
        ));

        // IMA QT defaults to 34 * channels block size and 64 samples/block.
        let qt = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_IMA_QT,
            rate: 44100,
            channels: 2,
            block_align: 0,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(qt.block_size(), 68);
        assert_eq!(qt.samples_per_block(), 64);
        assert_eq!(qt.output_format().codec, VLC_CODEC_S16N);
        assert_eq!(qt.output_format().physical_channels, AOUT_CHANS_2_0);

        // DK3 coerces channels to 2 and accounts for payload % 3 == 2.
        let dk3 = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_DK3,
            rate: 22050,
            channels: 1,
            block_align: 21, // payload = 5 -> 4*(1) + 2 = 6 samples
            ..Default::default()
        })
        .unwrap();
        assert_eq!(dk3.output_format().channels, 2);
        assert_eq!(dk3.samples_per_block(), 6);
    }

    #[test]
    fn ms_adpcm_nibble_and_block_decode() {
        let mut ch = AdpcmMsChannel {
            idelta: 16,
            sample1: 100,
            sample2: 50,
            coeff1: ADAPTATION_COEFF1[0], // 256
            coeff2: ADAPTATION_COEFF2[0], // 0
        };
        // nibble 0x02 => snibble = 2 => (100*256 + 0)/256 + 2*16 = 132
        assert_eq!(adpcm_ms_expand_nibble(&mut ch, 0x02), 132);
        assert_eq!(ch.sample2, 100);
        assert_eq!(ch.sample1, 132);
        // idelta = (230 * 16) / 256 = 14 -> clamped to 16
        assert_eq!(ch.idelta, 16);

        // Mono MS ADPCM block of 8 bytes => 2 * (8 - 7) + 2 = 4 samples.
        let mut dec = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_MS,
            rate: 8000,
            channels: 1,
            block_align: 8,
            ..Default::default()
        })
        .unwrap();

        let block_data = vec![
            0,          // predictor 0 (coeff1=256, coeff2=0)
            16, 0,      // idelta = 16
            100, 0,     // sample1 = 100
            50, 0,      // sample2 = 50
            0x2F,       // high nibble = 2, low nibble = 15 (-1)
        ];
        let mut frame = VlcFrame::new(block_data);
        frame.pts = VLC_TICK_0;
        let out = dec.decode_audio(Some(frame)).unwrap();
        assert_eq!(out.len(), 1);
        let pcm = decode_ne_samples(&out[0]);
        // sample2=50, sample1=100, nibble 2 => 132, nibble 15 (-1) => 132 - 16 = 116
        assert_eq!(pcm, vec![50, 100, 132, 116]);
    }

    #[test]
    fn ima_wav_and_ima_qt_decode() {
        // Mono IMA-WAV: 4-byte header + 1 data byte => 2 samples.
        let mut wav_dec = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_IMA_WAV,
            rate: 16000,
            channels: 1,
            block_align: 5,
            ..Default::default()
        })
        .unwrap();

        let mut wav_frame = VlcFrame::new(vec![0, 0, 10, 0, 0x70]);
        wav_frame.pts = VLC_TICK_0;
        let out = wav_dec.decode_audio(Some(wav_frame)).unwrap();
        assert_eq!(out.len(), 1);
        let pcm = decode_ne_samples(&out[0]);
        // step_table[10] = 19; nibble 0 => diff = 19>>3 = 2 => pred = 2, idx = 9
        // step_table[9] = 17; nibble 7 => diff = (17>>3)+17+(17>>1)+(17>>2) = 2+17+8+4 = 31 => pred = 33
        assert_eq!(pcm, vec![2, 33]);

        // Mono IMA-QT: 34-byte block (2-byte header + 32 bytes = 64 samples).
        let mut qt_dec = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_IMA_QT,
            rate: 44100,
            channels: 1,
            block_align: 34,
            ..Default::default()
        })
        .unwrap();
        let mut qt_bytes = vec![0u8; 34];
        qt_bytes[0] = 0x00;
        qt_bytes[1] = 0x0A; // predictor = 0, step_index = 10
        qt_bytes[2] = 0x70;
        let mut qt_frame = VlcFrame::new(qt_bytes);
        qt_frame.pts = VLC_TICK_0;
        let qt_out = qt_dec.decode_audio(Some(qt_frame)).unwrap();
        assert_eq!(qt_out.len(), 1);
        let qt_pcm = decode_ne_samples(&qt_out[0]);
        assert_eq!(qt_pcm.len(), 64);
        assert_eq!(qt_pcm[0], 2);
        assert_eq!(qt_pcm[1], 33);
    }

    #[test]
    fn dk4_and_dk3_decode() {
        // Mono DK4: 4-byte header + 1 data byte => 3 samples.
        let mut dk4 = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_DK4,
            rate: 22050,
            channels: 1,
            block_align: 5,
            ..Default::default()
        })
        .unwrap();
        let mut f4 = VlcFrame::new(vec![10, 0, 0, 0, 0x08]);
        f4.pts = VLC_TICK_0;
        let out4 = dk4.decode_audio(Some(f4)).unwrap();
        let pcm4 = decode_ne_samples(&out4[0]);
        // initial predictor = 10; high nibble 0 (step=7, diff=0) => 10; low nibble 8 (step=7, diff=0, sign -) => 10
        assert_eq!(pcm4, vec![10, 10, 10]);

        // Stereo DK3: 16-byte header + 2 payload bytes = 18 bytes => 2 stereo frames (4 samples).
        let mut dk3 = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_DK3,
            rate: 22050,
            channels: 2,
            block_align: 18,
            ..Default::default()
        })
        .unwrap();
        let mut b3 = vec![0u8; 18];
        b3[10..12].copy_from_slice(&100i16.to_le_bytes()); // sum.predictor
        b3[12..14].copy_from_slice(&20i16.to_le_bytes()); // diff.predictor
        b3[14] = 0; // sum.step_index
        b3[15] = 0; // diff.step_index
        b3[16] = 0x00;
        b3[17] = 0x00;
        let mut f3 = VlcFrame::new(b3);
        f3.pts = VLC_TICK_0;
        let out3 = dk3.decode_audio(Some(f3)).unwrap();
        let pcm3 = decode_ne_samples(&out3[0]);
        assert_eq!(pcm3.len(), 4);
        assert_eq!(pcm3, vec![120, 80, 120, 80]);
    }

    #[test]
    fn ea_adpcm_stateful_and_pts_flags() {
        let mut dec = AdpcmDecoder::open(&AudioFormat {
            codec: VLC_CODEC_ADPCM_XA_EA,
            rate: 1000,
            channels: 1,
            block_align: 3, // 1 byte coeff/shift + 2 sample bytes => 4 samples
            ..Default::default()
        })
        .unwrap();

        // Wait for first PTS: frame with VLC_TICK_INVALID is dropped.
        let no_pts = VlcFrame::new(vec![0x14, 0x10, 0x20]);
        assert!(dec.decode_audio(Some(no_pts)).unwrap().is_empty());

        // Corrupted frame is dropped and flushes state.
        let mut bad = VlcFrame::new(vec![0x14, 0x10, 0x20]);
        bad.pts = VLC_TICK_0;
        bad.flags = BLOCK_FLAG_CORRUPTED;
        assert!(dec.decode_audio(Some(bad)).unwrap().is_empty());

        // Two concatenated blocks in one frame -> 2 output frames, advancing PTS by 4000 us each.
        // Header byte 0x00 => c1=0, c2=0, d=8.
        let mut multi = VlcFrame::new(vec![0x00, 0x10, 0x20, 0x00, 0x30, 0x40]);
        multi.pts = 10_000;
        let out = dec.decode_audio(Some(multi)).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].pts, 10_000);
        assert_eq!(out[0].length, 4_000);
        assert_eq!(out[0].nb_samples, 4);
        assert_eq!(out[1].pts, 14_000);
        assert_eq!(out[1].length, 4_000);
    }
}
