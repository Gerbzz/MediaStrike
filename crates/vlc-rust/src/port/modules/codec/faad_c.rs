//! Pure-Rust port of `videolan/vlc` `modules/codec/faad.c` (AAC audio decoder).
//!
//! # Upstream Provenance
//! - **Source file:** `modules/codec/faad.c` (with channel table constants from
//!   `modules/packetizer/mpeg4audio.h` and `include/vlc_es.h` / `include/vlc_aout.h`)
//! - **Copyright:** (C) 2001, 2003 VLC authors and VideoLAN
//!   (Authors: Laurent Aimar, Gildas Bazin)
//! - **License:** GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later);
//!   note that upstream `faad.c` documents that linking against `libfaad2` subjects
//!   combined builds to GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module implements the full AAC decoder control flow, AudioSpecificConfig
//! probing, ELD rejection, ADTS header stripping, padding removal, timestamp
//! (`date_t`) tracking and rebasing, SBR/PS metadata reporting, FAAD2 channel
//! position workarounds (`PATCH_PCA` & multi-pair 5.1/7.1 remapping), WG4
//! channel reordering, error 12/21 decoder reinitialization, and discontinuity
//! propagation in 100% safe pure Rust without `unsafe` or FFI bindings.

use std::collections::VecDeque;

use crate::prelude::*;

/// Upstream VLC module descriptor metadata (`vlc_module_begin`).
pub const MODULE_DESCRIPTION: &str = "AAC audio decoder (using libfaad2)";
pub const MODULE_CAPABILITY: &str = "audio decoder";
pub const MODULE_SCORE: i32 = 100;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACODEC";

/// FourCC codes used by `modules/codec/faad.c`.
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

/// Block / frame flags from `include/vlc_frame.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Audio channel mask bits from `include/vlc_es.h`.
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
pub const AOUT_CHANS_CENTER: u32 = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Maximum unmapped channels supported by VLC (`INPUT_CHAN_MAX`).
pub const INPUT_CHAN_MAX: usize = 64;

/// Internal VLC WG4 channel order (`pi_vlc_chan_order_wg4` in `include/vlc_aout.h`),
/// terminated by `0`.
pub const PI_VLC_CHAN_ORDER_WG4: [u32; 16] = [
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
    0,
];

/// AAC profile identifiers from `modules/packetizer/mpeg4audio.h` (`AOT - 1`).
pub const AAC_PROFILE_MAIN: i32 = 0;
pub const AAC_PROFILE_LC: i32 = 1;
pub const AAC_PROFILE_SSR: i32 = 2;
pub const AAC_PROFILE_LTP: i32 = 3;
pub const AAC_PROFILE_HE: i32 = 4;
pub const AAC_PROFILE_LD: i32 = 22;
pub const AAC_PROFILE_HEV2: i32 = 28;
pub const AAC_PROFILE_ELD: i32 = 38;

/// Indexed channel masks from ISO/IEC 14496-3 table 1.23 (`MPEG4_asc_channelsbyindex`).
pub const MPEG4_ASC_CHANNELS_BY_INDEX: [u32; 9] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0_BACK,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_1,
    0,
];

pub const MPEG4_ASC_MAX_INDEXEDPOS: usize = MPEG4_ASC_CHANNELS_BY_INDEX.len();

/// FAAD2 channel position identifiers (`neaacdec.h`).
pub const UNKNOWN_CHANNEL: u8 = 0;
pub const FRONT_CHANNEL_CENTER: u8 = 1;
pub const FRONT_CHANNEL_LEFT: u8 = 2;
pub const FRONT_CHANNEL_RIGHT: u8 = 3;
pub const SIDE_CHANNEL_LEFT: u8 = 4;
pub const SIDE_CHANNEL_RIGHT: u8 = 5;
pub const BACK_CHANNEL_LEFT: u8 = 6;
pub const BACK_CHANNEL_RIGHT: u8 = 7;
pub const BACK_CHANNEL_CENTER: u8 = 8;
pub const LFE_CHANNEL: u8 = 9;

pub const FAAD_CHANNEL_ID_COUNT: usize = LFE_CHANNEL as usize + 1;

// Upstream `static_assert(MPEG4_ASC_MAX_INDEXEDPOS == LFE_CHANNEL, "Mismatch");`
const _: () = assert!(MPEG4_ASC_MAX_INDEXEDPOS == LFE_CHANNEL as usize);

/// Mapping from FAAD channel IDs to VLC channel bitmasks (`pi_tovlcmapping`).
pub const PI_TO_VLC_MAPPING: [u32; FAAD_CHANNEL_ID_COUNT] = [
    0,                      // UNKNOWN_CHANNEL (0)
    AOUT_CHAN_CENTER,       // FRONT_CHANNEL_CENTER (1)
    AOUT_CHAN_LEFT,         // FRONT_CHANNEL_LEFT (2)
    AOUT_CHAN_RIGHT,        // FRONT_CHANNEL_RIGHT (3)
    AOUT_CHAN_MIDDLELEFT,   // SIDE_CHANNEL_LEFT (4)
    AOUT_CHAN_MIDDLERIGHT,  // SIDE_CHANNEL_RIGHT (5)
    AOUT_CHAN_REARLEFT,     // BACK_CHANNEL_LEFT (6)
    AOUT_CHAN_REARRIGHT,    // BACK_CHANNEL_RIGHT (7)
    AOUT_CHAN_REARCENTER,   // BACK_CHANNEL_CENTER (8)
    AOUT_CHAN_LFE,          // LFE_CHANNEL (9)
];

/// FAAD2 errors requiring decoder reinitialization (`faad.c` line 382).
pub const FAAD_ERR_INVALID_NUM_CHANNELS: u8 = 12;
pub const FAAD_ERR_UNEXPECTED_CHAN_CONFIG_CHANGE: u8 = 21;

/// ISO/IEC 14496-3 sampling frequency table (`pi_sample_rates`).
pub const MPEG4_SAMPLE_RATES: [u32; 16] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050,
    16000, 12000, 11025, 8000, 7350, 0, 0, 0,
];

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub channels: u8,
}

/// Decoder input format (`es_format_t` subset used by `faad.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderInputFormat {
    pub codec: VlcFourcc,
    pub profile: i32,
    pub extra: Vec<u8>,
    pub audio: AudioFormat,
}

impl Default for DecoderInputFormat {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_MP4A,
            profile: AAC_PROFILE_LC,
            extra: Vec::new(),
            audio: AudioFormat::default(),
        }
    }
}

/// Decoder output format (`es_format_t` subset updated by `faad.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DecoderOutputFormat {
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
}

/// Error-free timestamp accumulator mirroring VLC `date_t` (`include/vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateCounter {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for DateCounter {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 0,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl DateCounter {
    /// `date_Init`: initializes divider and resets remainder; `date` becomes `VLC_TICK_INVALID`.
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num;
        self.divider_den = den;
        self.remainder = 0;
    }

    /// `date_Set`: sets exact timestamp and clears remainder.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// `date_Get`: returns the current timestamp.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// `date_Increment`: advances timestamp by `count` samples without drift.
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = self.divider_num as u128;
        let total = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128)
            + (self.remainder as u128);
        let delta = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// Output PCM sample format requested from FAAD (`NeAACDecConfiguration.outputFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FaadOutputFormat {
    Int16 = 1,
    Float = 4,
}

/// Decoded PCM sample buffer produced by a `FaadBackend`.
#[derive(Debug, Clone, PartialEq)]
pub enum DecodedSamples {
    Float(Vec<f32>),
    Int16(Vec<i16>),
}

impl DecodedSamples {
    pub fn len(&self) -> usize {
        match self {
            Self::Float(v) => v.len(),
            Self::Int16(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Configuration structure mirroring `NeAACDecConfiguration`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NeAacDecConfig {
    pub def_object_type: u8,
    pub def_sample_rate: u32,
    pub output_format: FaadOutputFormat,
}

impl Default for NeAacDecConfig {
    fn default() -> Self {
        Self {
            def_object_type: 2, // LC
            def_sample_rate: 44100,
            output_format: FaadOutputFormat::Float,
        }
    }
}

/// Parsed MPEG-4 AudioSpecificConfig (`mp4AudioSpecificConfig`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mp4AudioSpecificConfig {
    pub object_type_index: u8,
    pub sampling_frequency_index: u8,
    pub sampling_frequency: u32,
    pub channels_configuration: u8,
    pub frame_length_flag: bool,
    pub sbr_present_flag: i8,
    pub ps_present_flag: i8,
}

/// Decoded frame metadata mirroring `NeAACDecFrameInfo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NeAacDecFrameInfo {
    pub bytes_consumed: usize,
    pub samples: usize,
    pub channels: u8,
    pub error: u8,
    pub samplerate: u32,
    /// `0` = no SBR, `1` = SBR upsampled, `2` = SBR downsampled.
    pub sbr: u8,
    pub object_type: u8,
    pub header_type: u8,
    pub num_front_channels: u8,
    pub num_side_channels: u8,
    pub num_back_channels: u8,
    pub num_lfe_channels: u8,
    pub channel_position: [u8; INPUT_CHAN_MAX],
    pub ps: bool,
}

impl Default for NeAacDecFrameInfo {
    fn default() -> Self {
        Self {
            bytes_consumed: 0,
            samples: 0,
            channels: 0,
            error: 0,
            samplerate: 0,
            sbr: 0,
            object_type: 0,
            header_type: 0,
            num_front_channels: 0,
            num_side_channels: 0,
            num_back_channels: 0,
            num_lfe_channels: 0,
            channel_position: [0u8; INPUT_CHAN_MAX],
            ps: false,
        }
    }
}

/// Result of a single `FaadBackend::decode` call.
#[derive(Debug, Clone, PartialEq)]
pub struct FaadDecodeOutput {
    pub info: NeAacDecFrameInfo,
    pub samples: DecodedSamples,
}

/// Pure-Rust trait abstracting `libfaad2` (`neaacdec.h`) operations.
pub trait FaadBackend: Send {
    type Handle;

    fn get_version(&self) -> Option<(&'static str, &'static str)>;
    fn open(&mut self) -> Option<Self::Handle>;
    fn close(&mut self, handle: Self::Handle);

    fn audio_specific_config(&self, extra: &[u8]) -> Option<Mp4AudioSpecificConfig> {
        parse_audio_specific_config(extra)
    }

    fn init(&mut self, handle: &mut Self::Handle, data: &[u8]) -> Result<(usize, u32, u8), i32>;
    fn init2(
        &mut self,
        handle: &mut Self::Handle,
        extra: &[u8],
    ) -> Result<(u32, u8), i32>;

    fn current_configuration(&self, handle: &Self::Handle) -> NeAacDecConfig;
    fn set_configuration(&mut self, handle: &mut Self::Handle, cfg: NeAacDecConfig) -> bool;

    fn decode(&mut self, handle: &mut Self::Handle, data: &[u8]) -> FaadDecodeOutput;

    fn error_message(&self, err: u8) -> &'static str {
        ne_aac_dec_get_error_message(err)
    }
}

/// Returns human-readable FAAD2 error messages (`NeAACDecGetErrorMessage`).
pub const fn ne_aac_dec_get_error_message(error: u8) -> &'static str {
    match error {
        0 => "No error",
        1 => "Unable to initialize library",
        2 => "Wrong data",
        3 => "Maximum number of bitstream elements exceeded",
        4 => "Input data buffer too small",
        5 => "Array index out of range",
        6 => "Maximum number of scalefactor bands exceeded",
        7 => "Quantised value out of range",
        8 => "Huffman data overflow",
        9 => "Bit error in scalefactor data",
        10 => "Maximum number of channels exceeded",
        11 => "Wrong number of channels",
        12 => "Invalid number of channels",
        13 => "Maximum number of bitstream elements exceeded in CPE",
        14 => "Attempt to decode unsupported object type",
        15 => "ADTS syncword not found",
        16 => "ADIF header not found",
        17 => "Unsupported channel configuration",
        18 => "Maximum number of bitstream elements exceeded in SCE",
        19 => "Gain control not yet implemented",
        20 => "Pulse data not allowed in short blocks",
        21 => "Unexpected channel configuration change",
        22 => "Invalid ADTS frame length",
        23 => "Not enough bits in frame",
        _ => "Unknown FAAD2 error",
    }
}

/// Small MSB-first bit reader for MPEG-4 AudioSpecificConfig parsing.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    const fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn bits_left(&self) -> usize {
        self.data.len().saturating_mul(8).saturating_sub(self.bit_pos)
    }

    fn read_bits(&mut self, n: usize) -> Option<u32> {
        if n > 32 || self.bits_left() < n {
            return None;
        }
        let mut val: u32 = 0;
        for _ in 0..n {
            let byte = self.data[self.bit_pos / 8];
            let shift = 7 - (self.bit_pos % 8);
            val = (val << 1) | u32::from((byte >> shift) & 1);
            self.bit_pos += 1;
        }
        Some(val)
    }
}

fn read_aot(br: &mut BitReader<'_>) -> Option<u8> {
    let mut aot = br.read_bits(5)? as u8;
    if aot == 31 {
        aot = 32u8.saturating_add(br.read_bits(6)? as u8);
    }
    Some(aot)
}

fn read_sample_rate(br: &mut BitReader<'_>) -> Option<(u8, u32)> {
    let idx = br.read_bits(4)? as u8;
    if idx != 0x0f {
        Some((idx, MPEG4_SAMPLE_RATES[idx as usize]))
    } else {
        Some((idx, br.read_bits(24)?))
    }
}

/// Pure-Rust ISO/IEC 14496-3 AudioSpecificConfig parser (`NeAACDecAudioSpecificConfig`).
pub fn parse_audio_specific_config(extra: &[u8]) -> Option<Mp4AudioSpecificConfig> {
    if extra.is_empty() {
        return None;
    }
    let mut br = BitReader::new(extra);
    let mut object_type = read_aot(&mut br)?;
    let (sr_idx, mut sampling_frequency) = read_sample_rate(&mut br)?;
    let channels_configuration = br.read_bits(4)? as u8;

    let mut sbr_present_flag = -1i8;
    let mut ps_present_flag = -1i8;

    // Explicit hierarchical SBR (AOT 5) / PS (AOT 29)
    if object_type == 5 || object_type == 29 {
        sbr_present_flag = 1;
        if object_type == 29 {
            ps_present_flag = 1;
        }
        let (_ext_idx, ext_sr) = read_sample_rate(&mut br)?;
        if ext_sr != 0 {
            sampling_frequency = ext_sr;
        }
        object_type = read_aot(&mut br)?;
    }

    let frame_length_flag = match object_type {
        1 | 2 | 3 | 4 | 6 | 7 | 17 | 19 | 20 | 21 | 22 | 23 => {
            br.read_bits(1).unwrap_or(0) != 0
        }
        _ => false,
    };

    Some(Mp4AudioSpecificConfig {
        object_type_index: object_type,
        sampling_frequency_index: sr_idx,
        sampling_frequency,
        channels_configuration,
        frame_length_flag,
        sbr_present_flag,
        ps_present_flag,
    })
}

/// Strips an ADTS header when decoder specific config is present (`faad.c` lines 273-287).
pub fn strip_adts_header(has_extra: bool, buf: &[u8]) -> &[u8] {
    if has_extra && buf.len() > 7 && buf[0] == 0xff && (buf[1] & 0xf0) == 0xf0 {
        // 7 bytes (+ 2 bytes for CRC when protection_absent == 0)
        let header_size = 7 + if (buf[1] & 0x01) != 0 { 0 } else { 2 };
        if buf.len() > header_size {
            return &buf[header_size..];
        }
    }
    buf
}

/// Applies the `PATCH_PCA` PS bug and FDK 7.1 channel repeat hotfixes (`faad.c` lines 478-516).
pub fn apply_pca_and_fdk_channel_workarounds(
    channels: u8,
    channel_position: &mut [u8; INPUT_CHAN_MAX],
) -> Vec<&'static str> {
    let mut warnings = Vec::new();

    // PS Enabled FAAD PCA bug hotfix
    if channels == 8 {
        const PS_BUG_CONFIG: [[u8; 8]; 3] = [
            [2, 3, 2, 3, 2, 3, 6, 7], // fdk 7.1 (4 Front)
            [2, 3, 2, 3, 2, 3, 4, 5], // 7.1
            [1, 2, 3, 4, 5, 6, 7, 9], // fixed
        ];
        for faulty in &PS_BUG_CONFIG[..2] {
            if &channel_position[..8] == faulty {
                warnings.push("Unpatched FAAD2 library with PS Bug. Trying to workaround !");
                channel_position[..8].copy_from_slice(&PS_BUG_CONFIG[2]);
                break;
            }
        }
    }

    // Hotfix channels misdetection/repetition for FDK 7.1
    struct RepeatFix {
        chans: u8,
        faulty: [u8; 8],
        fixed: [u8; 8],
    }
    const CHANNEL_REPEAT_FIXES: [RepeatFix; 2] = [
        RepeatFix {
            chans: 7,
            faulty: [2, 3, 2, 3, 2, 3, 6, 0],
            fixed: [1, 2, 3, 6, 7, 8, 9, 0],
        },
        RepeatFix {
            chans: 8,
            faulty: [1, 2, 3, 6, 7, 6, 7, 9],
            fixed: [1, 2, 3, 6, 7, 4, 5, 9],
        },
    ];

    for fix in &CHANNEL_REPEAT_FIXES {
        let c = fix.chans as usize;
        if fix.chans == channels && channel_position[..c] == fix.faulty[..c] {
            warnings.push("Patching for Front channel repeat bug");
            channel_position[..c].copy_from_slice(&fix.fixed[..c]);
            break;
        }
    }

    warnings
}

/// Remaps duplicate surround channel pairs in >1 local pair 5.1 setups (`faad.c` lines 525-548).
pub fn remap_duplicate_channel_pairs(channels: u8, channel_position: &mut [u8; INPUT_CHAN_MAX]) {
    let n = (channels as usize).min(INPUT_CHAN_MAX);
    let mut faad_used: u32 = 0;
    for &pos in &channel_position[..n] {
        if pos > 0 && pos < 32 {
            faad_used |= 1u32 << pos;
        }
    }

    for i in 3..n {
        let p0 = channel_position[i - 3];
        let p1 = channel_position[i - 1];
        let p2 = channel_position[i - 2];
        let p3 = channel_position[i];
        if p0 == p1
            && p2 == p3
            && (SIDE_CHANNEL_LEFT..=BACK_CHANNEL_CENTER).contains(&p1)
            && p0 >= 2
            && p2 >= 2
        {
            let shifted_0 = p0 - 2;
            let shifted_2 = p2 - 2;
            if ((1u32 << shifted_0) & faad_used) == 0 && ((1u32 << shifted_2) & faad_used) == 0 {
                channel_position[i - 3] = shifted_0;
                channel_position[i - 2] = shifted_2;
                faad_used |= 1u32 << shifted_0;
                faad_used |= 1u32 << shifted_2;
            }
        }
    }
}

/// Computes the channel permutation table from `chans_in` to `chans_out`
/// (`aout_CheckChannelReorder` in `src/audio_output/common.c`).
///
/// Returns `0` when no reordering is needed (or mapping failed), otherwise returns
/// the number of channels in the permutation `table`.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8],
) -> usize {
    let cin = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let cout = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let mut channels = 0usize;

    for &chan in cin {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }
        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in cout {
            if out_chan == 0 {
                break;
            }
            if chan == out_chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found || channels >= table.len() {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &mapped) in table[..channels].iter().enumerate() {
        if usize::from(mapped) != i {
            return channels;
        }
    }
    0
}

/// Reorders interleaved audio samples (`DoReordering` in `faad.c` lines 653-670).
pub fn do_reordering<T: Copy>(
    out: &mut [T],
    input: &[T],
    nb_samples: usize,
    nb_channels: usize,
    chan_positions: &[u8],
) {
    for i in 0..nb_samples {
        for j in 0..nb_channels {
            let dst_chan = chan_positions[j] as usize;
            let src_idx = i * nb_channels + j;
            let dst_idx = i * nb_channels + dst_chan;
            if src_idx < input.len() && dst_idx < out.len() {
                out[dst_idx] = input[src_idx];
            }
        }
    }
}

/// Stateful pure-Rust AAC decoder wrapping a `FaadBackend` (`decoder_t` + `decoder_sys_t`).
pub struct FaadDecoder<B: FaadBackend> {
    backend: B,
    handle: Option<B::Handle>,
    pub fmt_in: DecoderInputFormat,
    pub fmt_out: DecoderOutputFormat,
    pub description: Option<VlcMeta>,
    pub date: DateCounter,
    pub last_length: VlcTick,
    pub buffer: Vec<u8>,
    pub sbr: bool,
    pub ps: bool,
    pub discontinuity: bool,
    pub patch_pca: bool,
    pub use_fpu: bool,
    pub queued_audio: VecDeque<VlcFrame>,
    pub logs: Vec<String>,
}

impl<B: FaadBackend> FaadDecoder<B> {
    /// Port of `Open()` (`faad.c` lines 112-212).
    pub fn open(mut backend: B, fmt_in: DecoderInputFormat, use_fpu: bool) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MP4A
            || fmt_in.profile >= AAC_PROFILE_ELD
            || (fmt_in.extra.len() > 1
                && (u16::from_be_bytes([fmt_in.extra[0], fmt_in.extra[1]]) & 0xffe0) >= 0xf8e0)
        {
            return Err(VlcError::Generic("unsupported codec or ELD AOT".into()));
        }

        let mut handle = backend
            .open()
            .ok_or_else(|| VlcError::Generic("cannot initialize faad".into()))?;

        let mut logs = Vec::new();
        if let Some((ver, _date)) = backend.get_version() {
            logs.push(format!("using version {ver}"));
        }

        let mut fmt_out = DecoderOutputFormat {
            codec: if use_fpu { VLC_CODEC_FL32 } else { VLC_CODEC_S16N },
            audio: AudioFormat {
                channel_type: fmt_in.audio.channel_type,
                chan_mode: fmt_in.audio.chan_mode,
                ..AudioFormat::default()
            },
        };
        let mut date = DateCounter::default();

        if !fmt_in.extra.is_empty() {
            let mut rate = 0u32;
            let mut channels = 0u8;
            if let Some(mp4_conf) = backend.audio_specific_config(&fmt_in.extra) {
                if mp4_conf.sampling_frequency != 0 {
                    match backend.init2(&mut handle, &fmt_in.extra) {
                        Ok((r, c)) if (c as usize) < MPEG4_ASC_MAX_INDEXEDPOS => {
                            rate = r;
                            channels = c;
                        }
                        _ => {
                            backend.close(handle);
                            return Err(VlcError::Generic(
                                "Failed to initialize faad using extra data".into(),
                            ));
                        }
                    }
                }
            }

            if rate != 0 {
                fmt_out.audio.rate = rate;
                fmt_out.audio.channels = channels;
                fmt_out.audio.physical_channels = MPEG4_ASC_CHANNELS_BY_INDEX[channels as usize];
                date.init(rate, 1);
            }
        } else {
            fmt_out.audio.physical_channels = 0;
            fmt_out.audio.rate = 0;
            fmt_out.audio.channels = 0;
            date.set(VLC_TICK_INVALID);
        }

        let mut cfg = backend.current_configuration(&handle);
        if fmt_in.audio.rate != 0 {
            cfg.def_sample_rate = fmt_in.audio.rate;
        }
        cfg.output_format = if use_fpu {
            FaadOutputFormat::Float
        } else {
            FaadOutputFormat::Int16
        };
        if !backend.set_configuration(&mut handle, cfg) {
            backend.close(handle);
            return Err(VlcError::Generic("Failed to set faad configuration".into()));
        }

        Ok(Self {
            backend,
            handle: Some(handle),
            fmt_in,
            fmt_out,
            description: None,
            date,
            last_length: 0,
            buffer: Vec::new(),
            sbr: false,
            ps: false,
            discontinuity: false,
            patch_pca: true,
            use_fpu,
            queued_audio: VecDeque::new(),
            logs,
        })
    }

    /// Port of `FlushBuffer()` (`faad.c` lines 217-239).
    pub fn flush_buffer(&mut self, mut used: usize) {
        if self.buffer.is_empty() {
            return;
        }
        if used < self.buffer.len() {
            // Drop padding zero bytes
            while used < self.buffer.len() && self.buffer[used] == 0x00 {
                used += 1;
            }
            self.buffer.drain(..used);
        } else {
            self.buffer.clear();
        }
    }

    /// Port of `Flush()` (`faad.c` lines 244-250).
    pub fn flush(&mut self) {
        self.date.set(VLC_TICK_INVALID);
        self.flush_buffer(usize::MAX);
    }

    /// Port of `DecodeBlock()` (`faad.c` lines 255-634).
    pub fn decode_block(&mut self, frame_in: Option<VlcFrame>) -> VlcResult<()> {
        let Some(mut block) = frame_in else {
            // No Drain
            return Ok(());
        };

        if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(());
            }
        }

        // Remove ADTS header if we have decoder specific config
        let stripped = strip_adts_header(!self.fmt_in.extra.is_empty(), &block.data);
        if stripped.len() != block.data.len() {
            let delta = block.data.len() - stripped.len();
            block.data.drain(..delta);
        }

        let pts = block.pts;
        self.buffer.extend_from_slice(&block.data);

        if self.fmt_out.audio.rate == 0 {
            let mut rate = 0u32;
            let mut channels = 0u8;

            if !self.fmt_in.extra.is_empty() {
                if let Some(mp4_conf) = self.backend.audio_specific_config(&self.fmt_in.extra) {
                    if mp4_conf.sampling_frequency != 0 {
                        if let Some(handle) = self.handle.as_mut() {
                            if let Ok((r, c)) = self.backend.init2(handle, &self.fmt_in.extra) {
                                rate = r;
                                channels = c;
                            }
                        }
                    }
                }
            }

            if rate == 0 && !self.buffer.is_empty() {
                if let Some(handle) = self.handle.as_mut() {
                    match self.backend.init(handle, &self.buffer) {
                        Ok((read, r, c)) if read <= self.buffer.len() => {
                            rate = r;
                            channels = c;
                            self.flush_buffer(read);
                        }
                        _ => {
                            rate = 0;
                        }
                    }
                }
            }

            if rate == 0 || (channels as usize) >= MPEG4_ASC_MAX_INDEXEDPOS {
                self.flush_buffer(usize::MAX);
                return Ok(());
            }

            self.fmt_out.audio.rate = rate;
            self.fmt_out.audio.channels = channels;
            self.fmt_out.audio.physical_channels = MPEG4_ASC_CHANNELS_BY_INDEX[channels as usize];
            self.date.init(rate, 1);
        }

        if pts != VLC_TICK_INVALID && pts != self.date.get() {
            if self.last_length == 0
                || pts.abs_diff(self.date.get()) > (self.last_length.unsigned_abs() * 3) / 2
            {
                self.date.set(pts);
            }
        } else if self.date.get() == VLC_TICK_INVALID {
            // We've just started the stream, wait for the first PTS.
            self.flush_buffer(usize::MAX);
            return Ok(());
        }

        // Decode all buffered data
        while !self.buffer.is_empty() {
            let Some(handle) = self.handle.as_mut() else {
                break;
            };
            let decoded = self.backend.decode(handle, &self.buffer);
            let mut info = decoded.info;

            if info.error > 0 {
                let msg = self.backend.error_message(info.error);
                self.logs.push(msg.to_string());

                if info.error == FAAD_ERR_UNEXPECTED_CHAN_CONFIG_CHANGE
                    || info.error == FAAD_ERR_INVALID_NUM_CHANNELS
                {
                    let old_cfg = self.handle.as_ref().map(|h| self.backend.current_configuration(h));
                    if let (Some(old_cfg), Some(mut new_handle)) = (old_cfg, self.backend.open()) {
                        let mut new_cfg = self.backend.current_configuration(&new_handle);
                        if old_cfg.def_sample_rate != 0 {
                            new_cfg.def_sample_rate = old_cfg.def_sample_rate;
                        }
                        new_cfg.def_object_type = old_cfg.def_object_type;
                        new_cfg.output_format = old_cfg.output_format;
                        self.backend.set_configuration(&mut new_handle, new_cfg);

                        match self.backend.init(&mut new_handle, &self.buffer) {
                            Ok((_read, rate, channels))
                                if (channels as usize) < MPEG4_ASC_MAX_INDEXEDPOS =>
                            {
                                if let Some(old_handle) = self.handle.replace(new_handle) {
                                    self.backend.close(old_handle);
                                }
                                self.fmt_out.audio.rate = rate;
                                self.fmt_out.audio.channels = channels;
                                self.fmt_out.audio.physical_channels =
                                    MPEG4_ASC_CHANNELS_BY_INDEX[channels as usize];
                                self.date.init(rate, 1);
                            }
                            _ => {
                                self.backend.close(new_handle);
                                if let Some(h) = self.handle.as_mut() {
                                    self.backend.set_configuration(h, old_cfg);
                                }
                            }
                        }
                    }
                }

                self.flush();
                self.discontinuity = true;
                continue;
            }

            let used = if info.bytes_consumed != 0 {
                info.bytes_consumed
            } else {
                usize::MAX
            };

            if info.channels == 0 || usize::from(info.channels) >= INPUT_CHAN_MAX {
                self.logs
                    .push(format!("invalid channels count: {}", info.channels));
                if info.channels == 0 {
                    self.discontinuity = true;
                }
                self.flush_buffer(used);
                continue;
            }

            if info.samples == 0 {
                self.logs.push("decoded zero sample".to_string());
                self.flush_buffer(used);
                continue;
            }

            // Valid frame decoded
            if self.fmt_out.audio.rate != info.samplerate {
                self.date.init(info.samplerate, 1);
                self.date.set(pts);
            }
            self.fmt_out.audio.rate = info.samplerate;

            // Adjust stream info when dealing with SBR/PS
            let b_sbr = info.sbr == 1 || info.sbr == 2;
            if self.sbr != b_sbr || self.ps != info.ps {
                let ext = if b_sbr && info.ps {
                    "SBR+PS"
                } else if b_sbr {
                    "SBR"
                } else {
                    "PS"
                };
                self.logs.push(format!(
                    "AAC {ext} (channels: {}, samplerate: {})",
                    info.channels, info.samplerate
                ));
                let meta = self.description.get_or_insert_with(VlcMeta::new);
                meta.set("AAC extension", ext);
                self.sbr = b_sbr;
                self.ps = info.ps;
            }

            if self.patch_pca {
                for w in apply_pca_and_fdk_channel_workarounds(
                    info.channels,
                    &mut info.channel_position,
                ) {
                    self.logs.push(w.to_string());
                }
            }

            remap_duplicate_channel_pairs(info.channels, &mut info.channel_position);

            // Convert frame.channel_position to VLC channel masks
            self.fmt_out.audio.physical_channels = 0;
            let mut new_order_table = [0u8; INPUT_CHAN_MAX];
            let mut faad_channels_positions = [0u32; INPUT_CHAN_MAX + 1];

            if self.fmt_out.audio.channel_type == AudioChannelType::Bitmap {
                for i in 0..usize::from(info.channels) {
                    let pos = usize::from(info.channel_position[i]);
                    if pos < FAAD_CHANNEL_ID_COUNT {
                        let mask = PI_TO_VLC_MAPPING[pos];
                        faad_channels_positions[i] = mask;
                        self.fmt_out.audio.physical_channels |= mask;
                    } else {
                        faad_channels_positions[i] = 0;
                    }
                }
            } else if self.fmt_out.audio.channel_type == AudioChannelType::Ambisonics
                && info.channels == 4
            {
                faad_channels_positions[0] = AOUT_CHAN_REARCENTER;
                faad_channels_positions[1] = AOUT_CHAN_LEFT;
                faad_channels_positions[2] = AOUT_CHAN_RIGHT;
                faad_channels_positions[3] = AOUT_CHAN_CENTER;
                self.fmt_out.audio.physical_channels =
                    MPEG4_ASC_CHANNELS_BY_INDEX[usize::from(info.channels)];
            }

            let reorder_chans = aout_check_channel_reorder(
                Some(&faad_channels_positions),
                None,
                self.fmt_out.audio.physical_channels,
                &mut new_order_table,
            );
            let b_reorder = reorder_chans > 0;

            let phys_count = self.fmt_out.audio.physical_channels.count_ones() as u8;
            self.fmt_out.audio.channels = phys_count;

            let chan_count = usize::from(info.channels);
            let samples_per_chan = info.samples / chan_count;

            if phys_count > 0 {
                let frame_pts = self.date.get();
                let next_pts = self.date.increment(samples_per_chan as u32);
                let frame_length = next_pts.saturating_sub(frame_pts);
                self.last_length = frame_length;

                let out_chans = usize::from(phys_count);
                let out_nb_samples = info.samples / out_chans;
                let zero_fill = self.fmt_out.audio.channel_type == AudioChannelType::Bitmap
                    && phys_count != info.channels;

                let data_bytes = match decoded.samples {
                    DecodedSamples::Float(ref src) => {
                        let mut out_samples = vec![0.0f32; out_nb_samples * out_chans];
                        if !zero_fill {
                            if b_reorder {
                                do_reordering(
                                    &mut out_samples,
                                    src,
                                    samples_per_chan,
                                    chan_count,
                                    &new_order_table,
                                );
                            } else {
                                let copy_len = out_samples.len().min(src.len());
                                out_samples[..copy_len].copy_from_slice(&src[..copy_len]);
                            }
                        }
                        let mut bytes = Vec::with_capacity(out_samples.len() * 4);
                        for s in out_samples {
                            bytes.extend_from_slice(&s.to_ne_bytes());
                        }
                        bytes
                    }
                    DecodedSamples::Int16(ref src) => {
                        let mut out_samples = vec![0i16; out_nb_samples * out_chans];
                        if !zero_fill {
                            if b_reorder {
                                do_reordering(
                                    &mut out_samples,
                                    src,
                                    samples_per_chan,
                                    chan_count,
                                    &new_order_table,
                                );
                            } else {
                                let copy_len = out_samples.len().min(src.len());
                                out_samples[..copy_len].copy_from_slice(&src[..copy_len]);
                            }
                        }
                        let mut bytes = Vec::with_capacity(out_samples.len() * 2);
                        for s in out_samples {
                            bytes.extend_from_slice(&s.to_ne_bytes());
                        }
                        bytes
                    }
                };

                let mut flags = 0u32;
                if self.discontinuity {
                    flags |= BLOCK_FLAG_DISCONTINUITY;
                    self.discontinuity = false;
                }

                self.queued_audio.push_back(VlcFrame {
                    data: data_bytes,
                    pts: frame_pts,
                    dts: frame_pts,
                    length: frame_length,
                    flags,
                    nb_samples: out_nb_samples as u32,
                });
            } else {
                self.date.increment(samples_per_chan as u32);
            }

            self.flush_buffer(used);

            if self.buffer.len() == 1 {
                // Drop byte of padding
                self.flush_buffer(0);
            }
        }

        Ok(())
    }

    /// Port of `Close()` (`faad.c` lines 639-647).
    pub fn close(mut self) {
        if let Some(handle) = self.handle.take() {
            self.backend.close(handle);
        }
        self.flush_buffer(usize::MAX);
    }
}

impl<B: FaadBackend> Drop for FaadDecoder<B> {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            self.backend.close(handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFaadBackend {
        rate: u32,
        channels: u8,
        chan_pos: [u8; INPUT_CHAN_MAX],
        sbr: u8,
        ps: bool,
        next_error: u8,
        reinit_calls: usize,
    }

    impl MockFaadBackend {
        fn new(rate: u32, channels: u8) -> Self {
            let mut chan_pos = [0u8; INPUT_CHAN_MAX];
            if channels == 2 {
                chan_pos[0] = FRONT_CHANNEL_LEFT;
                chan_pos[1] = FRONT_CHANNEL_RIGHT;
            } else if channels == 6 {
                // Typical AAC 5.1 order: C, L, R, Ls, Rs, LFE
                chan_pos[0] = FRONT_CHANNEL_CENTER;
                chan_pos[1] = FRONT_CHANNEL_LEFT;
                chan_pos[2] = FRONT_CHANNEL_RIGHT;
                chan_pos[3] = BACK_CHANNEL_LEFT;
                chan_pos[4] = BACK_CHANNEL_RIGHT;
                chan_pos[5] = LFE_CHANNEL;
            }
            Self {
                rate,
                channels,
                chan_pos,
                sbr: 0,
                ps: false,
                next_error: 0,
                reinit_calls: 0,
            }
        }
    }

    struct MockHandle {
        cfg: NeAacDecConfig,
    }

    impl FaadBackend for MockFaadBackend {
        type Handle = MockHandle;

        fn get_version(&self) -> Option<(&'static str, &'static str)> {
            Some(("2.10.1", "pure-rust-test"))
        }

        fn open(&mut self) -> Option<Self::Handle> {
            Some(MockHandle {
                cfg: NeAacDecConfig::default(),
            })
        }

        fn close(&mut self, _handle: Self::Handle) {}

        fn init(
            &mut self,
            _handle: &mut Self::Handle,
            data: &[u8],
        ) -> Result<(usize, u32, u8), i32> {
            self.reinit_calls += 1;
            if data.is_empty() {
                Err(-1)
            } else {
                Ok((0, self.rate, self.channels))
            }
        }

        fn init2(
            &mut self,
            _handle: &mut Self::Handle,
            extra: &[u8],
        ) -> Result<(u32, u8), i32> {
            let asc = parse_audio_specific_config(extra).ok_or(-1)?;
            Ok((asc.sampling_frequency, asc.channels_configuration))
        }

        fn current_configuration(&self, handle: &Self::Handle) -> NeAacDecConfig {
            handle.cfg.clone()
        }

        fn set_configuration(&mut self, handle: &mut Self::Handle, cfg: NeAacDecConfig) -> bool {
            handle.cfg = cfg;
            true
        }

        fn decode(&mut self, _handle: &mut Self::Handle, data: &[u8]) -> FaadDecodeOutput {
            if self.next_error != 0 {
                let err = self.next_error;
                self.next_error = 0;
                return FaadDecodeOutput {
                    info: NeAacDecFrameInfo {
                        error: err,
                        ..NeAacDecFrameInfo::default()
                    },
                    samples: DecodedSamples::Float(Vec::new()),
                };
            }

            let per_ch = 4usize;
            let total = per_ch * usize::from(self.channels);
            let mut samples = Vec::with_capacity(total);
            for i in 0..per_ch {
                for ch in 0..self.channels {
                    samples.push((i as f32) * 10.0 + f32::from(ch + 1));
                }
            }
            FaadDecodeOutput {
                info: NeAacDecFrameInfo {
                    bytes_consumed: data.len(),
                    samples: total,
                    channels: self.channels,
                    error: 0,
                    samplerate: self.rate,
                    sbr: self.sbr,
                    channel_position: self.chan_pos,
                    ps: self.ps,
                    ..NeAacDecFrameInfo::default()
                },
                samples: DecodedSamples::Float(samples),
            }
        }
    }

    #[test]
    fn rejects_non_mp4a_and_eld_profiles() {
        let mut fmt = DecoderInputFormat::default();
        fmt.codec = VlcFourcc::from_bytes(*b"mp3 ");
        assert!(FaadDecoder::open(MockFaadBackend::new(48000, 2), fmt, true).is_err());

        let mut eld_fmt = DecoderInputFormat::default();
        eld_fmt.profile = AAC_PROFILE_ELD;
        assert!(FaadDecoder::open(MockFaadBackend::new(48000, 2), eld_fmt, true).is_err());

        // ELD AOT in extradata (0xffe0 mask check >= 0xf8e0)
        let mut eld_extra_fmt = DecoderInputFormat::default();
        eld_extra_fmt.extra = vec![0xf8, 0xe0];
        assert!(FaadDecoder::open(MockFaadBackend::new(48000, 2), eld_extra_fmt, true).is_err());
    }

    #[test]
    fn parses_asc_and_decodes_with_51_wg4_channel_reordering() {
        // AAC-LC (AOT=2: 00010), 48000 Hz (idx=3: 0011), 5.1 (ch=6: 0110) => 0x11, 0xb0
        let asc_bytes = vec![0x11, 0xb0];
        let asc = parse_audio_specific_config(&asc_bytes).expect("ASC should parse");
        assert_eq!(asc.object_type_index, 2);
        assert_eq!(asc.sampling_frequency, 48000);
        assert_eq!(asc.channels_configuration, 6);

        let mut fmt = DecoderInputFormat::default();
        fmt.extra = asc_bytes;
        let mut backend = MockFaadBackend::new(48000, 6);
        backend.sbr = 1;
        backend.ps = true;

        let mut dec = FaadDecoder::open(backend, fmt, true).expect("open should succeed");
        assert_eq!(dec.fmt_out.audio.rate, 48000);
        assert_eq!(dec.fmt_out.audio.channels, 6);
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_FL32);

        // ADTS header (7 bytes, no CRC) + 4-byte payload
        let mut pkt = VlcFrame::new(vec![0xff, 0xf1, 0x50, 0x80, 0x01, 0x9f, 0xfc, 1, 2, 3, 4]);
        pkt.pts = vlc_tick_from_ms(100);
        dec.decode_block(Some(pkt)).expect("decode_block succeeds");

        assert_eq!(dec.queued_audio.len(), 1);
        let out = dec.queued_audio.pop_front().unwrap();
        assert_eq!(out.pts, vlc_tick_from_ms(100));
        assert_eq!(out.nb_samples, 4);
        assert_eq!(
            dec.description.as_ref().and_then(|m| m.get("AAC extension")),
            Some("SBR+PS")
        );

        // Input order: C(1), L(2), R(3), Ls(4), Rs(5), LFE(6)
        // WG4 order:   L(2), R(3), Ls(4), Rs(5), C(1), LFE(6)
        let first_frame_floats: Vec<f32> = out.data[..24]
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(first_frame_floats, vec![2.0, 3.0, 4.0, 5.0, 1.0, 6.0]);
    }

    #[test]
    fn fixes_pca_and_fdk_channel_repeat_bugs_and_reorders() {
        let mut pos = [0u8; INPUT_CHAN_MAX];
        pos[..8].copy_from_slice(&[2, 3, 2, 3, 2, 3, 4, 5]);
        let warnings = apply_pca_and_fdk_channel_workarounds(8, &mut pos);
        assert_eq!(warnings.len(), 1);
        assert_eq!(&pos[..8], &[1, 2, 3, 4, 5, 6, 7, 9]);

        let mut dup_pos = [0u8; INPUT_CHAN_MAX];
        dup_pos[..4].copy_from_slice(&[6, 7, 6, 7]);
        remap_duplicate_channel_pairs(4, &mut dup_pos);
        assert_eq!(&dup_pos[..4], &[4, 5, 6, 7]);
    }

    #[test]
    fn handles_error_21_reinit_and_discontinuity_flag() {
        let mut backend = MockFaadBackend::new(44100, 2);
        backend.next_error = FAAD_ERR_UNEXPECTED_CHAN_CONFIG_CHANGE;
        let fmt = DecoderInputFormat::default();
        let mut dec = FaadDecoder::open(backend, fmt, true).expect("open succeeds");

        let mut pkt1 = VlcFrame::new(vec![0xaa, 0xbb, 0xcc]);
        pkt1.pts = VLC_TICK_0;
        dec.decode_block(Some(pkt1)).expect("error 21 handled");
        assert!(dec.discontinuity);
        assert_eq!(dec.backend.reinit_calls, 2);
        assert!(dec.queued_audio.is_empty());

        let mut pkt2 = VlcFrame::new(vec![0x11, 0x22, 0x33, 0x00]);
        pkt2.pts = vlc_tick_from_ms(50);
        dec.decode_block(Some(pkt2)).expect("recovery frame decoded");
        assert!(!dec.discontinuity);
        let out = dec.queued_audio.pop_front().unwrap();
        assert_ne!(out.flags & BLOCK_FLAG_DISCONTINUITY, 0);
        dec.close();
    }

    #[test]
    fn date_counter_and_flush_buffer_drop_padding() {
        let mut date = DateCounter::default();
        date.init(44100, 1);
        date.set(VLC_TICK_0);
        // 44100 samples at 44100 Hz == exactly 1 second (CLOCK_FREQ) without drift
        let after = date.increment(44100);
        assert_eq!(after - VLC_TICK_0, CLOCK_FREQ);

        let backend = MockFaadBackend::new(44100, 2);
        let mut dec = FaadDecoder::open(backend, DecoderInputFormat::default(), false)
            .expect("16-bit open succeeds");
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_S16N);
        dec.buffer = vec![0xaa, 0xbb, 0x00, 0x00, 0xcc];
        dec.flush_buffer(2);
        assert_eq!(dec.buffer, vec![0xcc]);
        dec.flush_buffer(1);
        assert!(dec.buffer.is_empty());
        assert_eq!(
            ne_aac_dec_get_error_message(FAAD_ERR_INVALID_NUM_CHANNELS),
            "Invalid number of channels"
        );
    }
}
