//! Pure-Rust port of `videolan/vlc` `modules/codec/g711.c`
//! ("G.711 decoder" and "G.711 encoder" for µ-law and A-law audio).
//!
//! Upstream provenance:
//! - Source: `modules/codec/g711.c` from `videolan/vlc`
//! - Copyright (C) 2001, 2003 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module Metadata (`vlc_module_begin` / `vlc_module_end`)
// ---------------------------------------------------------------------------

/// Upstream decoder module description (`set_description`).
pub const DECODER_DESCRIPTION: &str = "G.711 decoder";
/// Upstream decoder module capability (`set_capability`).
pub const DECODER_CAPABILITY: &str = "audio decoder";
/// Upstream decoder capability priority score.
pub const DECODER_SCORE: i32 = 100;

/// Upstream encoder module description (`set_description`).
pub const ENCODER_DESCRIPTION: &str = "G.711 encoder";
/// Upstream encoder module capability (`set_capability`).
pub const ENCODER_CAPABILITY: &str = "audio encoder";
/// Upstream encoder capability priority score.
pub const ENCODER_SCORE: i32 = 150;

// ---------------------------------------------------------------------------
// FourCC Codec & Frame Flag Constants (`vlc_fourcc.h`, `vlc_frame.h`)
// ---------------------------------------------------------------------------

/// FourCC for ITU-T G.711 A-law (`'alaw'`).
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
/// FourCC for ITU-T G.711 µ-law (`'mlaw'`).
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
/// FourCC for signed 16-bit little-endian linear PCM (`'s16l'`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// FourCC for signed 16-bit big-endian linear PCM (`'s16b'`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// FourCC for signed 16-bit native-endian linear PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
/// FourCC for signed 16-bit native-endian linear PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Block/frame flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Block/frame flag indicating corrupted input data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

// ---------------------------------------------------------------------------
// Channel Bitmasks & Layout Map (`vlc_es.h`, `g711.c`)
// ---------------------------------------------------------------------------

/// Maximum supported mapped physical channel count (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;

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

/// Default VLC physical channel masks indexed by channel count (`pi_channels_maps` in `g711.c`).
pub const PI_CHANNELS_MAPS: [u32; 10] = [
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

// ---------------------------------------------------------------------------
// ITU-T G.711 Lookup Tables (`ulawtos16`, `alawtos16`, `alaw_encode`, `ulaw_encode`)
// ---------------------------------------------------------------------------

/// µ-law (8-bit) to signed 16-bit linear PCM decoding table (`ulawtos16` in `g711.c`).
pub const ULAW_TO_S16: [i16; 256] = [
    -32124, -31100, -30076, -29052, -28028, -27004, -25980, -24956,
    -23932, -22908, -21884, -20860, -19836, -18812, -17788, -16764,
    -15996, -15484, -14972, -14460, -13948, -13436, -12924, -12412,
    -11900, -11388, -10876, -10364,  -9852,  -9340,  -8828,  -8316,
     -7932,  -7676,  -7420,  -7164,  -6908,  -6652,  -6396,  -6140,
     -5884,  -5628,  -5372,  -5116,  -4860,  -4604,  -4348,  -4092,
     -3900,  -3772,  -3644,  -3516,  -3388,  -3260,  -3132,  -3004,
     -2876,  -2748,  -2620,  -2492,  -2364,  -2236,  -2108,  -1980,
     -1884,  -1820,  -1756,  -1692,  -1628,  -1564,  -1500,  -1436,
     -1372,  -1308,  -1244,  -1180,  -1116,  -1052,   -988,   -924,
      -876,   -844,   -812,   -780,   -748,   -716,   -684,   -652,
      -620,   -588,   -556,   -524,   -492,   -460,   -428,   -396,
      -372,   -356,   -340,   -324,   -308,   -292,   -276,   -260,
      -244,   -228,   -212,   -196,   -180,   -164,   -148,   -132,
      -120,   -112,   -104,    -96,    -88,    -80,    -72,    -64,
       -56,    -48,    -40,    -32,    -24,    -16,     -8,      0,
     32124,  31100,  30076,  29052,  28028,  27004,  25980,  24956,
     23932,  22908,  21884,  20860,  19836,  18812,  17788,  16764,
     15996,  15484,  14972,  14460,  13948,  13436,  12924,  12412,
     11900,  11388,  10876,  10364,   9852,   9340,   8828,   8316,
      7932,   7676,   7420,   7164,   6908,   6652,   6396,   6140,
      5884,   5628,   5372,   5116,   4860,   4604,   4348,   4092,
      3900,   3772,   3644,   3516,   3388,   3260,   3132,   3004,
      2876,   2748,   2620,   2492,   2364,   2236,   2108,   1980,
      1884,   1820,   1756,   1692,   1628,   1564,   1500,   1436,
      1372,   1308,   1244,   1180,   1116,   1052,    988,    924,
       876,    844,    812,    780,    748,    716,    684,    652,
       620,    588,    556,    524,    492,    460,    428,    396,
       372,    356,    340,    324,    308,    292,    276,    260,
       244,    228,    212,    196,    180,    164,    148,    132,
       120,    112,    104,     96,     88,     80,     72,     64,
        56,     48,     40,     32,     24,     16,      8,      0,
];

/// A-law (8-bit) to signed 16-bit linear PCM decoding table (`alawtos16` in `g711.c`).
pub const ALAW_TO_S16: [i16; 256] = [
     -5504,  -5248,  -6016,  -5760,  -4480,  -4224,  -4992,  -4736,
     -7552,  -7296,  -8064,  -7808,  -6528,  -6272,  -7040,  -6784,
     -2752,  -2624,  -3008,  -2880,  -2240,  -2112,  -2496,  -2368,
     -3776,  -3648,  -4032,  -3904,  -3264,  -3136,  -3520,  -3392,
    -22016, -20992, -24064, -23040, -17920, -16896, -19968, -18944,
    -30208, -29184, -32256, -31232, -26112, -25088, -28160, -27136,
    -11008, -10496, -12032, -11520,  -8960,  -8448,  -9984,  -9472,
    -15104, -14592, -16128, -15616, -13056, -12544, -14080, -13568,
      -344,   -328,   -376,   -360,   -280,   -264,   -312,   -296,
      -472,   -456,   -504,   -488,   -408,   -392,   -440,   -424,
       -88,    -72,   -120,   -104,    -24,     -8,    -56,    -40,
      -216,   -200,   -248,   -232,   -152,   -136,   -184,   -168,
     -1376,  -1312,  -1504,  -1440,  -1120,  -1056,  -1248,  -1184,
     -1888,  -1824,  -2016,  -1952,  -1632,  -1568,  -1760,  -1696,
      -688,   -656,   -752,   -720,   -560,   -528,   -624,   -592,
      -944,   -912,  -1008,   -976,   -816,   -784,   -880,   -848,
      5504,   5248,   6016,   5760,   4480,   4224,   4992,   4736,
      7552,   7296,   8064,   7808,   6528,   6272,   7040,   6784,
      2752,   2624,   3008,   2880,   2240,   2112,   2496,   2368,
      3776,   3648,   4032,   3904,   3264,   3136,   3520,   3392,
     22016,  20992,  24064,  23040,  17920,  16896,  19968,  18944,
     30208,  29184,  32256,  31232,  26112,  25088,  28160,  27136,
     11008,  10496,  12032,  11520,   8960,   8448,   9984,   9472,
     15104,  14592,  16128,  15616,  13056,  12544,  14080,  13568,
       344,    328,    376,    360,    280,    264,    312,    296,
       472,    456,    504,    488,    408,    392,    440,    424,
        88,     72,    120,    104,     24,      8,     56,     40,
       216,    200,    248,    232,    152,    136,    184,    168,
      1376,   1312,   1504,   1440,   1120,   1056,   1248,   1184,
      1888,   1824,   2016,   1952,   1632,   1568,   1760,   1696,
       688,    656,    752,    720,    560,    528,    624,    592,
       944,    912,   1008,    976,    816,    784,    880,    848,
];

/// Constructs the exact 2049-byte `alaw_encode` lookup table from `g711.c`.
const fn build_alaw_encode() -> [u8; 2049] {
    let mut table = [0u8; 2049];
    let mut idx = 0usize;

    // Segments 0 and 1 (indices 0..32): step size 16 in S16 (1 entry each).
    let mut q = 0usize;
    while q < 32 {
        table[idx] = 0xD5 ^ (q as u8);
        idx += 1;
        q += 1;
    }

    // Segments 2..=7 (indices 32..2048): 16 steps each, repeated 2^(chord - 1) times.
    let mut chord = 2usize;
    while chord < 8 {
        let repeat = 1usize << (chord - 1);
        let mut step = 0usize;
        while step < 16 {
            let val = 0xD5 ^ ((chord * 16 + step) as u8);
            let mut r = 0usize;
            while r < repeat {
                table[idx] = val;
                idx += 1;
                r += 1;
            }
            step += 1;
        }
        chord += 1;
    }

    // Special entry for `i16::MIN / -16 == 2048` (sign bit already cleared).
    table[2048] = 0x2A;
    table
}

/// Constructs the exact 8193-byte `ulaw_encode` lookup table from `g711.c`.
const fn build_ulaw_encode() -> [u8; 8193] {
    let mut table = [0u8; 8193];
    let mut idx = 0usize;

    // Index 0: 0xFF (zero-crossing code).
    table[idx] = 0xFF;
    idx += 1;

    // Chord 0 (0xFE..=0xF0): 15 values repeated 2 times each (indices 1..31).
    let mut v = 0xFEu8;
    while v >= 0xF0 {
        table[idx] = v;
        table[idx + 1] = v;
        idx += 2;
        v -= 1;
    }

    // Chords 1..=6: 16 values per chord, repeated 2^(chord + 1) times (indices 31..4063).
    let mut chord = 1usize;
    while chord <= 6 {
        let repeat = 1usize << (chord + 1);
        let base = 0xFFu8 - ((chord as u8) * 16);
        let mut step = 0u8;
        while step < 16 {
            let val = base - step;
            let mut r = 0usize;
            while r < repeat {
                table[idx] = val;
                idx += 1;
                r += 1;
            }
            step += 1;
        }
        chord += 1;
    }

    // Chord 7: 0x8F..=0x81 repeated 256 times each (indices 4063..7903),
    // then 0x80 for indices 7903..8192 (289 entries).
    let mut step = 0u8;
    while step < 15 {
        let val = 0x8Fu8 - step;
        let mut r = 0usize;
        while r < 256 {
            table[idx] = val;
            idx += 1;
            r += 1;
        }
        step += 1;
    }

    while idx < 8192 {
        table[idx] = 0x80;
        idx += 1;
    }

    // Special entry for `i16::MIN / -4 == 8192` (sign bit already cleared).
    table[8192] = 0x00;
    table
}

/// Linear PCM (`|s| / 16`) to A-law encoding table (`alaw_encode` in `g711.c`).
pub const ALAW_ENCODE: [u8; 2049] = build_alaw_encode();

/// Linear PCM (`|s| / 4`) to µ-law encoding table (`ulaw_encode` in `g711.c`).
pub const ULAW_ENCODE: [u8; 8193] = build_ulaw_encode();

// ---------------------------------------------------------------------------
// Audio Format & Bresenham Date Primitives (`vlc_es.h`, `vlc_aout.h`, `vlc_tick.h`)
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

/// Elementary stream format (`es_format_t`) scoped to audio codec usage.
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

/// Bresenham timestamp accumulator (`date_t` in `vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl Date {
    /// Initializes a `Date` with rational rate `num / den` (`date_Init`).
    pub const fn init(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        }
    }

    /// Sets the current timestamp and resets the Bresenham remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` without long-term drift (`date_Increment`).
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

/// Returns bits per sample for linear PCM formats used by `g711.c` (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format == VLC_CODEC_ALAW || format == VLC_CODEC_MULAW {
        8
    } else if format == VLC_CODEC_S16L || format == VLC_CODEC_S16B {
        16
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

/// Converts a sample count at `samp_rate` Hz to `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128) * (samples as i128) / (samp_rate as i128)) as VlcTick
}

// ---------------------------------------------------------------------------
// G.711 Companding Variant & Stateless Sample/Slice Conversions
// ---------------------------------------------------------------------------

/// ITU-T G.711 companding law.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum G711Law {
    /// G.711 A-law (`VLC_CODEC_ALAW` / `'alaw'`).
    Alaw,
    /// G.711 µ-law (`VLC_CODEC_MULAW` / `'mlaw'`).
    Mulaw,
}

impl G711Law {
    /// Resolves a `G711Law` from its VLC FourCC (`VLC_CODEC_ALAW` or `VLC_CODEC_MULAW`).
    pub fn from_fourcc(fourcc: VlcFourcc) -> Option<Self> {
        if fourcc == VLC_CODEC_ALAW {
            Some(Self::Alaw)
        } else if fourcc == VLC_CODEC_MULAW {
            Some(Self::Mulaw)
        } else {
            None
        }
    }

    /// Returns the VLC FourCC for this companding law.
    pub const fn to_fourcc(self) -> VlcFourcc {
        match self {
            Self::Alaw => VLC_CODEC_ALAW,
            Self::Mulaw => VLC_CODEC_MULAW,
        }
    }

    /// Returns the 256-entry decoding lookup table (`alawtos16` / `ulawtos16`).
    pub const fn decode_table(self) -> &'static [i16; 256] {
        match self {
            Self::Alaw => &ALAW_TO_S16,
            Self::Mulaw => &ULAW_TO_S16,
        }
    }
}

/// Decodes a single A-law byte into signed 16-bit PCM.
#[inline]
pub const fn alaw_to_s16(byte: u8) -> i16 {
    ALAW_TO_S16[byte as usize]
}

/// Decodes a single µ-law byte into signed 16-bit PCM.
#[inline]
pub const fn ulaw_to_s16(byte: u8) -> i16 {
    ULAW_TO_S16[byte as usize]
}

/// Encodes a single signed 16-bit PCM sample into A-law using `ALAW_ENCODE`.
#[inline]
pub const fn s16_to_alaw(sample: i16) -> u8 {
    let s = sample as i32;
    if s >= 0 {
        ALAW_ENCODE[(s / 16) as usize]
    } else {
        0x7F & ALAW_ENCODE[(s / -16) as usize]
    }
}

/// Encodes a single signed 16-bit PCM sample into µ-law using `ULAW_ENCODE`.
#[inline]
pub const fn s16_to_ulaw(sample: i16) -> u8 {
    let s = sample as i32;
    if s >= 0 {
        ULAW_ENCODE[(s / 4) as usize]
    } else {
        0x7F & ULAW_ENCODE[(s / -4) as usize]
    }
}

/// Decodes a slice of A-law bytes into signed 16-bit PCM samples, returning samples written.
pub fn decode_alaw_samples(src: &[u8], dst: &mut [i16]) -> usize {
    let n = src.len().min(dst.len());
    for (out, &inp) in dst[..n].iter_mut().zip(src[..n].iter()) {
        *out = ALAW_TO_S16[inp as usize];
    }
    n
}

/// Decodes a slice of µ-law bytes into signed 16-bit PCM samples, returning samples written.
pub fn decode_ulaw_samples(src: &[u8], dst: &mut [i16]) -> usize {
    let n = src.len().min(dst.len());
    for (out, &inp) in dst[..n].iter_mut().zip(src[..n].iter()) {
        *out = ULAW_TO_S16[inp as usize];
    }
    n
}

/// Encodes a slice of signed 16-bit PCM samples into A-law bytes, returning bytes written.
pub fn encode_alaw_samples(src: &[i16], dst: &mut [u8]) -> usize {
    let n = src.len().min(dst.len());
    for (out, &inp) in dst[..n].iter_mut().zip(src[..n].iter()) {
        *out = s16_to_alaw(inp);
    }
    n
}

/// Encodes a slice of signed 16-bit PCM samples into µ-law bytes, returning bytes written.
pub fn encode_ulaw_samples(src: &[i16], dst: &mut [u8]) -> usize {
    let n = src.len().min(dst.len());
    for (out, &inp) in dst[..n].iter_mut().zip(src[..n].iter()) {
        *out = s16_to_ulaw(inp);
    }
    n
}

// ---------------------------------------------------------------------------
// G.711 Decoder (`DecoderOpen`, `Flush`, `DecodeBlock`)
// ---------------------------------------------------------------------------

/// Pure-Rust G.711 A-law / µ-law audio decoder (`decoder_t` + `decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct G711Decoder {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    law: G711Law,
    table: &'static [i16; 256],
    end_date: Date,
}

impl G711Decoder {
    /// Opens and validates a G.711 decoder for `fmt_in` (`DecoderOpen`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        let law = G711Law::from_fourcc(fmt_in.codec).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported G.711 codec: {}", fmt_in.codec))
        })?;
        let table = law.decode_table();

        let channels = fmt_in.audio.channels as usize;
        if channels == 0
            || channels > AOUT_CHAN_MAX
            || (fmt_in.audio.physical_channels == 0 && channels >= PI_CHANNELS_MAPS.len())
        {
            return Err(VlcError::Generic(format!(
                "bad channels count (1-{}): {}",
                AOUT_CHAN_MAX, fmt_in.audio.channels
            )));
        }

        if fmt_in.audio.rate == 0 {
            return Err(VlcError::Generic(format!(
                "bad samplerate: {} Hz",
                fmt_in.audio.rate
            )));
        }

        let mut fmt_out = EsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_S16N,
            bitrate: 0,
            audio: AudioFormat {
                format: VLC_CODEC_S16N,
                rate: fmt_in.audio.rate,
                physical_channels: if fmt_in.audio.physical_channels != 0 {
                    fmt_in.audio.physical_channels
                } else {
                    PI_CHANNELS_MAPS[channels]
                },
                channels: fmt_in.audio.channels,
                ..AudioFormat::default()
            },
        };
        aout_format_prepare(&mut fmt_out.audio);

        let end_date = Date::init(fmt_out.audio.rate, 1);

        Ok(Self {
            fmt_in,
            fmt_out,
            law,
            table,
            end_date,
        })
    }

    /// Returns the input elementary stream format.
    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    /// Returns the negotiated output PCM elementary stream format (`VLC_CODEC_S16N`).
    pub fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    /// Returns the active companding law.
    pub const fn law(&self) -> G711Law {
        self.law
    }

    /// Returns the current Bresenham end timestamp (`date_Get(&p_sys->end_date)`).
    pub const fn end_date(&self) -> VlcTick {
        self.end_date.get()
    }

    /// Resets timestamp tracking on discontinuity or seek (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Decodes one G.711 packet into native-endian S16 PCM (`DecodeBlock`).
    ///
    /// Mirrors upstream `DecodeBlock(decoder_t *, block_t *)`:
    /// - `None` (drain) returns `Ok(None)`.
    /// - `BLOCK_FLAG_DISCONTINUITY` flushes timestamp state; `BLOCK_FLAG_CORRUPTED`
    ///   flushes and drops the packet.
    /// - Waits for the first valid PTS before emitting audio.
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        match block {
            None => Ok(None),
            Some(mut frame) => self.decode_block_mut(Some(&mut frame)),
        }
    }

    /// Decodes one G.711 packet in place on a mutable `VlcFrame`, clearing `frame.pts`
    /// after consumption just as upstream `p_block->i_pts = VLC_TICK_INVALID` does.
    pub fn decode_block_mut(
        &mut self,
        block: Option<&mut VlcFrame>,
    ) -> VlcResult<Option<VlcFrame>> {
        let Some(p_block) = block else {
            return Ok(None);
        };

        if (p_block.flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            self.flush();
            if (p_block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if p_block.pts != VLC_TICK_INVALID && p_block.pts != self.end_date.get() {
            self.end_date.set(p_block.pts);
        } else if self.end_date.get() == VLC_TICK_INVALID {
            // We've just started the stream, wait for the first PTS.
            return Ok(None);
        }

        // Don't re-use the same pts twice.
        p_block.pts = VLC_TICK_INVALID;

        let channels = self.fmt_in.audio.channels as usize;
        let samples = p_block.data.len() / channels;
        if samples == 0 {
            return Ok(None);
        }

        let total_samples = samples * channels;
        let mut out_data = Vec::with_capacity(total_samples * 2);
        for &byte in &p_block.data[..total_samples] {
            let pcm = self.table[byte as usize];
            out_data.extend_from_slice(&pcm.to_ne_bytes());
        }

        let pts = self.end_date.get();
        let next_pts = self.end_date.increment(samples as u32);
        let length = next_pts - pts;

        let mut out = VlcFrame::new(out_data);
        out.pts = pts;
        out.length = length;
        out.nb_samples = samples as u32;

        Ok(Some(out))
    }
}

// ---------------------------------------------------------------------------
// G.711 Encoder (`EncoderOpen`, `EncoderEncode`)
// ---------------------------------------------------------------------------

/// Pure-Rust G.711 A-law / µ-law audio encoder (`encoder_t`).
#[derive(Debug, Clone)]
pub struct G711Encoder {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    law: G711Law,
}

impl G711Encoder {
    /// Opens and configures a G.711 encoder (`EncoderOpen`).
    pub fn open(mut fmt_in: EsFormat, mut fmt_out: EsFormat) -> VlcResult<Self> {
        let law = G711Law::from_fourcc(fmt_out.codec).ok_or_else(|| {
            VlcError::Generic(format!("unsupported G.711 encoder codec: {}", fmt_out.codec))
        })?;

        fmt_in.codec = VLC_CODEC_S16N;
        fmt_in.audio.format = VLC_CODEC_S16N;
        fmt_in.audio.bits_per_sample = 16;

        fmt_out.audio.format = law.to_fourcc();
        fmt_out.audio.bits_per_sample = 8;
        fmt_out.bitrate = 8u32
            .saturating_mul(fmt_in.audio.channels as u32)
            .saturating_mul(fmt_in.audio.rate);

        Ok(Self {
            fmt_in,
            fmt_out,
            law,
        })
    }

    /// Returns the input linear PCM elementary stream format (`VLC_CODEC_S16N`).
    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    /// Returns the configured output G.711 elementary stream format.
    pub fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    /// Returns the active companding law.
    pub const fn law(&self) -> G711Law {
        self.law
    }

    /// Encodes a native-endian S16 PCM audio frame into G.711 A-law or µ-law (`EncoderEncode`).
    pub fn encode(&self, aout_buf: Option<&VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        let Some(p_aout_buf) = aout_buf else {
            return Ok(None);
        };
        if p_aout_buf.data.is_empty() {
            return Ok(None);
        }

        let num_bytes = p_aout_buf.data.len() / 2;
        if num_bytes == 0 {
            return Ok(None);
        }

        let mut encoded = Vec::with_capacity(num_bytes);
        match self.law {
            G711Law::Alaw => {
                for chunk in p_aout_buf.data.chunks_exact(2) {
                    let s = i16::from_ne_bytes([chunk[0], chunk[1]]);
                    encoded.push(s16_to_alaw(s));
                }
            }
            G711Law::Mulaw => {
                for chunk in p_aout_buf.data.chunks_exact(2) {
                    let s = i16::from_ne_bytes([chunk[0], chunk[1]]);
                    encoded.push(s16_to_ulaw(s));
                }
            }
        }

        let mut out = VlcFrame::new(encoded);
        out.dts = p_aout_buf.pts;
        out.pts = p_aout_buf.pts;
        out.length = vlc_tick_from_samples(p_aout_buf.nb_samples as i64, self.fmt_in.audio.rate);
        out.nb_samples = p_aout_buf.nb_samples;

        Ok(Some(out))
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fmt(codec: VlcFourcc, rate: u32, channels: u8, physical_channels: u32) -> EsFormat {
        EsFormat {
            category: EsCategory::Audio,
            codec,
            bitrate: 0,
            audio: AudioFormat {
                format: codec,
                rate,
                physical_channels,
                channels,
                ..AudioFormat::default()
            },
        }
    }

    #[test]
    fn test_tables_and_fourcc_constants() {
        assert_eq!(VLC_CODEC_ALAW.to_bytes(), *b"alaw");
        assert_eq!(VLC_CODEC_MULAW.to_bytes(), *b"mlaw");

        // Spot-check key endpoints in decode and encode tables matching g711.c.
        assert_eq!(ULAW_TO_S16[0], -32124);
        assert_eq!(ULAW_TO_S16[127], 0);
        assert_eq!(ULAW_TO_S16[128], 32124);
        assert_eq!(ULAW_TO_S16[255], 0);

        assert_eq!(ALAW_TO_S16[0], -5504);
        assert_eq!(ALAW_TO_S16[42], -32256);
        assert_eq!(ALAW_TO_S16[128], 5504);
        assert_eq!(ALAW_TO_S16[170], 32256);

        assert_eq!(ALAW_ENCODE[0], 0xD5);
        assert_eq!(ALAW_ENCODE[32], 0xF5);
        assert_eq!(ALAW_ENCODE[64], 0xE5);
        assert_eq!(ALAW_ENCODE[128], 0x95);
        assert_eq!(ALAW_ENCODE[256], 0x85);
        assert_eq!(ALAW_ENCODE[512], 0xB5);
        assert_eq!(ALAW_ENCODE[1024], 0xA5);
        assert_eq!(ALAW_ENCODE[2047], 0xAA);
        assert_eq!(ALAW_ENCODE[2048], 0x2A);

        assert_eq!(ULAW_ENCODE[0], 0xFF);
        assert_eq!(ULAW_ENCODE[1], 0xFE);
        assert_eq!(ULAW_ENCODE[31], 0xEF);
        assert_eq!(ULAW_ENCODE[95], 0xDF);
        assert_eq!(ULAW_ENCODE[223], 0xCF);
        assert_eq!(ULAW_ENCODE[479], 0xBF);
        assert_eq!(ULAW_ENCODE[991], 0xAF);
        assert_eq!(ULAW_ENCODE[2015], 0x9F);
        assert_eq!(ULAW_ENCODE[4063], 0x8F);
        assert_eq!(ULAW_ENCODE[7903], 0x80);
        assert_eq!(ULAW_ENCODE[8191], 0x80);
        assert_eq!(ULAW_ENCODE[8192], 0x00);

        // Verify extreme negative/positive PCM values never panic or index out of bounds.
        assert_eq!(s16_to_alaw(i16::MIN), 0x2A);
        assert_eq!(s16_to_alaw(i16::MAX), 0xAA);
        assert_eq!(s16_to_alaw(0), 0xD5);
        assert_eq!(s16_to_ulaw(i16::MIN), 0x00);
        assert_eq!(s16_to_ulaw(i16::MAX), 0x80);
        assert_eq!(s16_to_ulaw(0), 0xFF);
    }

    #[test]
    fn test_decoder_open_validation_and_channel_mapping() {
        // Invalid codec, zero rate, zero channels, and unmapped >9 channels must fail.
        assert!(G711Decoder::open(make_fmt(VLC_CODEC_S16N, 8000, 1, 0)).is_err());
        assert!(G711Decoder::open(make_fmt(VLC_CODEC_ALAW, 0, 1, 0)).is_err());
        assert!(G711Decoder::open(make_fmt(VLC_CODEC_ALAW, 8000, 0, 0)).is_err());
        assert!(G711Decoder::open(make_fmt(VLC_CODEC_ALAW, 8000, 10, 0)).is_err());
        assert!(G711Decoder::open(make_fmt(VLC_CODEC_ALAW, 8000, 16, 0xFFFF)).is_err());

        // Valid stereo without physical_channels resolves to AOUT_CHANS_2_0.
        let dec = G711Decoder::open(make_fmt(VLC_CODEC_MULAW, 8000, 2, 0)).unwrap();
        assert_eq!(dec.law(), G711Law::Mulaw);
        assert_eq!(dec.fmt_out().codec, VLC_CODEC_S16N);
        assert_eq!(dec.fmt_out().audio.physical_channels, AOUT_CHANS_2_0);
        assert_eq!(dec.fmt_out().audio.bits_per_sample, 16);
        assert_eq!(dec.fmt_out().audio.bytes_per_frame, 4);
    }

    #[test]
    fn test_decoder_pts_flush_and_decode_block() {
        let mut dec = G711Decoder::open(make_fmt(VLC_CODEC_ALAW, 8000, 1, 0)).unwrap();

        // Drain returns None.
        assert!(dec.decode_block(None).unwrap().is_none());

        // Stream start without PTS waits for first valid PTS.
        let no_pts = VlcFrame::new(vec![0xD5, 0x55]);
        assert!(dec.decode_block(Some(no_pts)).unwrap().is_none());

        // First valid PTS initializes end_date and decodes 4 samples (500 us at 8 kHz).
        let mut pkt1 = VlcFrame::new(vec![0xD5, 0x55, 0xAA, 0x2A]);
        pkt1.pts = VLC_TICK_0 + 1000;
        let out1 = dec.decode_block(Some(pkt1)).unwrap().unwrap();
        assert_eq!(out1.pts, VLC_TICK_0 + 1000);
        assert_eq!(out1.length, 500);
        assert_eq!(out1.nb_samples, 4);
        let decoded_pcm: Vec<i16> = out1
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(decoded_pcm, vec![8, -8, 32256, -32256]);

        // Subsequent packet without PTS interpolates from end_date.
        let pkt2 = VlcFrame::new(vec![0xD5, 0xD5]);
        let out2 = dec.decode_block(Some(pkt2)).unwrap().unwrap();
        assert_eq!(out2.pts, VLC_TICK_0 + 1500);
        assert_eq!(out2.length, 250);

        // Corrupted packet flushes end_date and drops packet.
        let mut corrupt = VlcFrame::new(vec![0xD5, 0xD5]);
        corrupt.flags = BLOCK_FLAG_CORRUPTED;
        corrupt.pts = VLC_TICK_0 + 2000;
        assert!(dec.decode_block(Some(corrupt)).unwrap().is_none());
        assert_eq!(dec.end_date(), VLC_TICK_INVALID);
    }

    #[test]
    fn test_encoder_and_roundtrip_alaw_ulaw() {
        let fmt_in = make_fmt(VLC_CODEC_S16N, 8000, 1, AOUT_CHANS_MONO);
        let fmt_alaw = make_fmt(VLC_CODEC_ALAW, 8000, 1, AOUT_CHANS_MONO);
        let fmt_ulaw = make_fmt(VLC_CODEC_MULAW, 8000, 1, AOUT_CHANS_MONO);

        let enc_alaw = G711Encoder::open(fmt_in.clone(), fmt_alaw.clone()).unwrap();
        let enc_ulaw = G711Encoder::open(fmt_in, fmt_ulaw.clone()).unwrap();
        assert_eq!(enc_alaw.fmt_out().bitrate, 64_000);
        assert_eq!(enc_ulaw.fmt_out().audio.bits_per_sample, 8);

        // Test every entry of ALAW_TO_S16 and ULAW_TO_S16 round-trips cleanly.
        let pcm_alaw: Vec<u8> = ALAW_TO_S16
            .iter()
            .flat_map(|&s| s.to_ne_bytes())
            .collect();
        let mut frame_alaw = VlcFrame::new(pcm_alaw);
        frame_alaw.pts = VLC_TICK_0 + 5000;
        frame_alaw.nb_samples = 256;

        let encoded_alaw = enc_alaw.encode(Some(&frame_alaw)).unwrap().unwrap();
        assert_eq!(encoded_alaw.pts, VLC_TICK_0 + 5000);
        assert_eq!(encoded_alaw.dts, VLC_TICK_0 + 5000);
        assert_eq!(encoded_alaw.length, 32_000);
        assert_eq!(encoded_alaw.data.len(), 256);

        let mut dec_alaw = G711Decoder::open(fmt_alaw).unwrap();
        let decoded_alaw = dec_alaw.decode_block(Some(encoded_alaw)).unwrap().unwrap();
        let roundtrip_alaw: Vec<i16> = decoded_alaw
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(roundtrip_alaw.as_slice(), &ALAW_TO_S16[..]);

        // µ-law round-trip for every 256-entry reconstruction value (note +/-0 both map to 0).
        let pcm_ulaw: Vec<u8> = ULAW_TO_S16
            .iter()
            .flat_map(|&s| s.to_ne_bytes())
            .collect();
        let mut frame_ulaw = VlcFrame::new(pcm_ulaw);
        frame_ulaw.pts = VLC_TICK_0 + 10_000;
        frame_ulaw.nb_samples = 256;

        let encoded_ulaw = enc_ulaw.encode(Some(&frame_ulaw)).unwrap().unwrap();
        let mut dec_ulaw = G711Decoder::open(fmt_ulaw).unwrap();
        let decoded_ulaw = dec_ulaw.decode_block(Some(encoded_ulaw)).unwrap().unwrap();
        let roundtrip_ulaw: Vec<i16> = decoded_ulaw
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(roundtrip_ulaw.as_slice(), &ULAW_TO_S16[..]);
    }
}
