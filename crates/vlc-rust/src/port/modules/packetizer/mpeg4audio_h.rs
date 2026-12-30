//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpeg4audio.h`
//! (ISO/IEC 14496-3 MPEG-4 audio definitions, AudioSpecificConfig, and StreamMuxConfig).
//!
//! Upstream provenance:
//! - Source: `modules/packetizer/mpeg4audio.h`
//! - Copyright (C) 2001-2024 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Channel bitmask type mirroring VLC's `vlc_channel_mask` (`uint16_t`).
pub type VlcChannelMask = u16;

// Channel mask constants from `include/vlc_es.h` used by `MPEG4_asc_channelsbyindex`.
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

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
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// ISO/IEC 14496-3:2009 1.5.1 Audio Object Types (`enum MPEG4_audioObjectType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Mpeg4AudioObjectType {
    #[default]
    Null,
    AacMain,
    AacLc,
    AacSsr,
    AacLtp,
    AacSbr,
    AacSc,
    TwinVq,
    Celp,
    Hvxc,
    Reserved10,
    Reserved11,
    Ttsi,
    MainSynthetic,
    Wavetables,
    GeneralMidi,
    Algorithmic,
    ErAacLc,
    Reserved18,
    ErAacLtp,
    ErAacSc,
    ErTwinVq,
    ErBsac,
    ErAacLd,
    ErCelp,
    ErHxvc,
    ErHiln,
    ErParametric,
    Ssc,
    AacPs,
    MpegSurround,
    Escape,
    Layer1,
    Layer2,
    Layer3,
    Dst,
    Als,
    Sls,
    SlsNonCore,
    ErAacEld,
    SmrSimple,
    SmrMain,
    /// Extended or reserved object type outside `0..=41`.
    Other(u8),
}

impl Mpeg4AudioObjectType {
    /// Converts a raw ISO/IEC 14496-3 Audio Object Type code into `Mpeg4AudioObjectType`.
    pub const fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::Null,
            1 => Self::AacMain,
            2 => Self::AacLc,
            3 => Self::AacSsr,
            4 => Self::AacLtp,
            5 => Self::AacSbr,
            6 => Self::AacSc,
            7 => Self::TwinVq,
            8 => Self::Celp,
            9 => Self::Hvxc,
            10 => Self::Reserved10,
            11 => Self::Reserved11,
            12 => Self::Ttsi,
            13 => Self::MainSynthetic,
            14 => Self::Wavetables,
            15 => Self::GeneralMidi,
            16 => Self::Algorithmic,
            17 => Self::ErAacLc,
            18 => Self::Reserved18,
            19 => Self::ErAacLtp,
            20 => Self::ErAacSc,
            21 => Self::ErTwinVq,
            22 => Self::ErBsac,
            23 => Self::ErAacLd,
            24 => Self::ErCelp,
            25 => Self::ErHxvc,
            26 => Self::ErHiln,
            27 => Self::ErParametric,
            28 => Self::Ssc,
            29 => Self::AacPs,
            30 => Self::MpegSurround,
            31 => Self::Escape,
            32 => Self::Layer1,
            33 => Self::Layer2,
            34 => Self::Layer3,
            35 => Self::Dst,
            36 => Self::Als,
            37 => Self::Sls,
            38 => Self::SlsNonCore,
            39 => Self::ErAacEld,
            40 => Self::SmrSimple,
            41 => Self::SmrMain,
            other => Self::Other(other),
        }
    }

    /// Returns the numeric ISO/IEC 14496-3 Audio Object Type identifier.
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Null => 0,
            Self::AacMain => 1,
            Self::AacLc => 2,
            Self::AacSsr => 3,
            Self::AacLtp => 4,
            Self::AacSbr => 5,
            Self::AacSc => 6,
            Self::TwinVq => 7,
            Self::Celp => 8,
            Self::Hvxc => 9,
            Self::Reserved10 => 10,
            Self::Reserved11 => 11,
            Self::Ttsi => 12,
            Self::MainSynthetic => 13,
            Self::Wavetables => 14,
            Self::GeneralMidi => 15,
            Self::Algorithmic => 16,
            Self::ErAacLc => 17,
            Self::Reserved18 => 18,
            Self::ErAacLtp => 19,
            Self::ErAacSc => 20,
            Self::ErTwinVq => 21,
            Self::ErBsac => 22,
            Self::ErAacLd => 23,
            Self::ErCelp => 24,
            Self::ErHxvc => 25,
            Self::ErHiln => 26,
            Self::ErParametric => 27,
            Self::Ssc => 28,
            Self::AacPs => 29,
            Self::MpegSurround => 30,
            Self::Escape => 31,
            Self::Layer1 => 32,
            Self::Layer2 => 33,
            Self::Layer3 => 34,
            Self::Dst => 35,
            Self::Als => 36,
            Self::Sls => 37,
            Self::SlsNonCore => 38,
            Self::ErAacEld => 39,
            Self::SmrSimple => 40,
            Self::SmrMain => 41,
            Self::Other(v) => v,
        }
    }
}

impl From<u8> for Mpeg4AudioObjectType {
    fn from(value: u8) -> Self {
        Self::from_u8(value)
    }
}

impl From<Mpeg4AudioObjectType> for u8 {
    fn from(value: Mpeg4AudioObjectType) -> Self {
        value.as_u8()
    }
}

// AAC profile constants mirroring the anonymous profile enum in `mpeg4audio.h`.
pub const AAC_PROFILE_MAIN: u8 = Mpeg4AudioObjectType::AacMain.as_u8() - 1;
pub const AAC_PROFILE_LC: u8 = AAC_PROFILE_MAIN + 1;
pub const AAC_PROFILE_SSR: u8 = AAC_PROFILE_LC + 1;
pub const AAC_PROFILE_LTP: u8 = AAC_PROFILE_SSR + 1;
pub const AAC_PROFILE_HE: u8 = AAC_PROFILE_LTP + 1;
pub const AAC_PROFILE_LD: u8 = Mpeg4AudioObjectType::ErAacLd.as_u8() - 1;
pub const AAC_PROFILE_HEV2: u8 = Mpeg4AudioObjectType::AacPs.as_u8() - 1;
pub const AAC_PROFILE_ELD: u8 = Mpeg4AudioObjectType::ErAacEld.as_u8() - 1;
/// Similar shift signaling as avcodec; ADTS signaling defaults to MPEG-4.
pub const AAC_PROFILE_MPEG2_LC: u8 = AAC_PROFILE_LC + 128;
pub const AAC_PROFILE_MPEG2_HE: u8 = AAC_PROFILE_HE + 128;

/// Partial channel configuration mapping from ISO/IEC 14496-3 Table 1.23 (`MPEG4_asc_channelsbyindex`).
pub const MPEG4_ASC_CHANNELS_BY_INDEX: [VlcChannelMask; 9] = [
    0,                   // 0: Set later (Program Config Element)
    AOUT_CHANS_MONO,     // 1: Mono
    AOUT_CHANS_2_0,      // 2: Stereo
    AOUT_CHANS_3_0,      // 3: 2.1ch 3.0
    AOUT_CHANS_4_0_BACK, // 4: 4ch 3.1
    AOUT_CHANS_5_0,      // 5: 5ch 3.2
    AOUT_CHANS_5_1,      // 6: 5.1ch 3.2.1
    AOUT_CHANS_7_1,      // 7: 7.1ch 5.2.1
    0,                   // 8: Reserved
];

/// Number of indexed channel configurations (`MPEG4_ASC_MAX_INDEXEDPOS`).
pub const MPEG4_ASC_MAX_INDEXEDPOS: usize = MPEG4_ASC_CHANNELS_BY_INDEX.len();

/// Standard MPEG-4 Audio sampling frequency table (`pi_sample_rates[16]`).
pub const MPEG4_SAMPLE_RATES: [u32; 16] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050,
    16000, 12000, 11025, 8000, 7350, 0, 0, 0,
];

/// Maximum raw AudioSpecificConfig bytes stored per LATM stream (`MPEG4_STREAM_MAX_EXTRADATA`).
pub const MPEG4_STREAM_MAX_EXTRADATA: usize = 64;

/// Maximum number of LATM layers per program (`MPEG4_STREAMMUX_MAX_LAYER`).
pub const MPEG4_STREAMMUX_MAX_LAYER: usize = 8;

/// Maximum number of LATM programs (`MPEG4_STREAMMUX_MAX_PROGRAM`).
pub const MPEG4_STREAMMUX_MAX_PROGRAM: usize = 16;

/// Extension signaling block inside `Mpeg4Asc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mpeg4AscExtension {
    pub object_type: Mpeg4AudioObjectType,
    pub samplerate: u32,
    pub channel_configuration: u8,
}

/// Parsed MPEG-4 `AudioSpecificConfig` (`MPEG4_asc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mpeg4Asc {
    pub object_type: Mpeg4AudioObjectType,
    pub samplerate: u32,
    pub channel_configuration: u8,
    /// `0`: no SBR, `1`: SBR, `-1`: unknown
    pub sbr: i8,
    /// `0`: no PS, `1`: PS, `-1`: unknown
    pub ps: i8,
    pub extension: Mpeg4AscExtension,
    /// Frame length from GASpecific/ELDSpecific (`1024`, `960`, `512`, `480`, `256`, or `0`).
    pub frame_length: u32,
}

/// Single elementary audio stream entry inside `Mpeg4StreamMuxConfig` (`MPEG4_audio_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mpeg4AudioStream {
    pub program: u8,
    pub layer: u8,
    /// Frame length when `frame_length_type == 1`.
    pub frame_length: u32,
    pub frame_length_type: u8,
    /// Frame length index for `frame_length_type` in `3..=7`.
    pub frame_length_index: u8,
    pub cfg: Mpeg4Asc,
    /// Number of valid bytes in `extra`.
    pub extra_len: usize,
    /// Raw AudioSpecificConfig bytes.
    pub extra: [u8; MPEG4_STREAM_MAX_EXTRADATA],
}

impl Default for Mpeg4AudioStream {
    fn default() -> Self {
        Self {
            program: 0,
            layer: 0,
            frame_length: 0,
            frame_length_type: 0,
            frame_length_index: 0,
            cfg: Mpeg4Asc::default(),
            extra_len: 0,
            extra: [0u8; MPEG4_STREAM_MAX_EXTRADATA],
        }
    }
}

/// Parsed MPEG-4 LATM `StreamMuxConfig` (`MPEG4_streammux_config_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mpeg4StreamMuxConfig {
    pub all_streams_same_time_framing: bool,
    pub num_sub_frames: u8,
    pub num_program: u8,
    pub num_layer: [u8; MPEG4_STREAMMUX_MAX_PROGRAM],
    pub stream_index: [[u8; MPEG4_STREAMMUX_MAX_LAYER]; MPEG4_STREAMMUX_MAX_PROGRAM],
    pub streams_count: u8,
    pub streams: [Mpeg4AudioStream; MPEG4_STREAMMUX_MAX_PROGRAM * MPEG4_STREAMMUX_MAX_LAYER],
    pub other_data_len_bits: u32,
}

impl Default for Mpeg4StreamMuxConfig {
    fn default() -> Self {
        Self {
            all_streams_same_time_framing: false,
            num_sub_frames: 0,
            num_program: 0,
            num_layer: [0u8; MPEG4_STREAMMUX_MAX_PROGRAM],
            stream_index: [[0u8; MPEG4_STREAMMUX_MAX_LAYER]; MPEG4_STREAMMUX_MAX_PROGRAM],
            streams_count: 0,
            streams: std::array::from_fn(|_| Mpeg4AudioStream::default()),
            other_data_len_bits: 0,
        }
    }
}

/// Self-contained MSB-first bitstream reader matching VLC's `bs_t` (`vlc_bits.h`) semantics.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
    error: bool,
}

impl<'a> BitReader<'a> {
    /// Creates a new `BitReader` positioned at the beginning of `data`.
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            bit_pos: 0,
            error: false,
        }
    }

    /// Total number of bits available in the underlying buffer.
    #[inline]
    pub const fn total_bits(&self) -> usize {
        self.data.len().saturating_mul(8)
    }

    /// Current bit offset from the start of the buffer (`bs_pos`).
    #[inline]
    pub const fn pos(&self) -> usize {
        self.bit_pos
    }

    /// Returns `true` if a read or skip attempted to advance past the end of the buffer (`bs_error`).
    #[inline]
    pub const fn error(&self) -> bool {
        self.error
    }

    /// Returns `true` when no unread bits remain (`bs_eof`).
    #[inline]
    pub const fn eof(&self) -> bool {
        self.bit_pos >= self.total_bits()
    }

    /// Skips `count` bits, setting `error` if the buffer ends before `count` bits are skipped (`bs_skip`).
    pub fn skip(&mut self, count: usize) {
        if count == 0 {
            return;
        }
        let total = self.total_bits();
        if self.bit_pos >= total {
            self.error = true;
            return;
        }
        let remaining = total - self.bit_pos;
        if count > remaining {
            self.bit_pos = total;
            self.error = true;
        } else {
            self.bit_pos += count;
        }
    }

    /// Reads up to `count` bits MSB-first into a `u32` (`bs_read`).
    ///
    /// Matches `vlc_bits.h`: if `count > 32`, reads 32 bits and skips the remaining bits;
    /// if the stream ends early, `error()` becomes `true` and partial bits remain shifted.
    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0usize;
        if count > 32 {
            drop_bits = (count - 32) as usize;
            count = 32;
        }

        let mut result: u32 = 0;
        let total = self.total_bits();

        while count > 0 {
            if self.bit_pos >= total {
                self.error = true;
                break;
            }
            let byte_idx = self.bit_pos / 8;
            let bit_off = self.bit_pos % 8;
            let left = (8 - bit_off) as u8;
            let byte = self.data[byte_idx];

            if left > count {
                let shr = left - count;
                let mask = (1u32 << count) - 1;
                result |= ((byte as u32) >> shr) & mask;
                self.bit_pos += count as usize;
                break;
            } else {
                let mask = (1u32 << left) - 1;
                let shr = count - left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= ((byte as u32) & mask) << shr;
                }
                self.bit_pos += left as usize;
                count -= left;
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits);
        }

        result
    }

    /// Reads a single bit (`0` or `1`) MSB-first (`bs_read1`).
    pub fn read1(&mut self) -> u32 {
        if self.bit_pos >= self.total_bits() {
            self.error = true;
            return 0;
        }
        let byte_idx = self.bit_pos / 8;
        let bit_off = self.bit_pos % 8;
        self.bit_pos += 1;
        ((self.data[byte_idx] >> (7 - bit_off)) & 0x01) as u32
    }

    /// Advances the bit cursor to the next byte boundary if not already byte-aligned (`bs_align`).
    #[inline]
    pub fn align(&mut self) {
        let rem = self.bit_pos % 8;
        if rem != 0 {
            self.bit_pos = self.bit_pos.saturating_add(8 - rem).min(self.total_bits());
        }
    }
}

/// Parses an ISO/IEC 14496-3 Program Config Element (`MPEG4_read_GAProgramConfigElement`).
pub fn read_ga_program_config_element(bs: &mut BitReader<'_>) -> VlcResult<()> {
    let tag = bs.read(4);
    if tag != 0x05 {
        return Err(VlcError::Generic(format!(
            "unexpected GA program config element tag: 0x{tag:x}"
        )));
    }
    bs.skip(2 + 4); // object type + sampling index
    let num_front = bs.read(4) as usize;
    let num_side = bs.read(4) as usize;
    let num_back = bs.read(4) as usize;
    let num_lfe = bs.read(2) as usize;
    let num_assoc_data = bs.read(3) as usize;
    let num_valid_cc = bs.read(4) as usize;

    if bs.read1() != 0 {
        bs.skip(4); // mono downmix
    }
    if bs.read1() != 0 {
        bs.skip(4); // stereo downmix
    }
    if bs.read1() != 0 {
        bs.skip(2 + 1); // matrix downmix + pseudo_surround
    }

    bs.skip(num_front * (1 + 4));
    bs.skip(num_side * (1 + 4));
    bs.skip(num_back * (1 + 4));
    bs.skip(num_lfe * 4);
    bs.skip(num_assoc_data * 4);
    bs.skip(num_valid_cc * 5);
    bs.align();
    let comment_bytes = bs.read(8) as usize;
    bs.skip(comment_bytes * 8);

    if bs.error() {
        Err(VlcError::Generic("truncated GA program config element".into()))
    } else {
        Ok(())
    }
}

/// Parses an ISO/IEC 14496-3 `GASpecificConfig` (`MPEG4_read_GASpecificConfig`).
pub fn read_ga_specific_config(cfg: &mut Mpeg4Asc, bs: &mut BitReader<'_>) -> VlcResult<()> {
    cfg.frame_length = if bs.read1() != 0 { 960 } else { 1024 };
    if cfg.object_type == Mpeg4AudioObjectType::ErAacLd {
        // ISO/IEC 14496-3 4.5.1.1
        cfg.frame_length >>= 1;
    } else if cfg.object_type == Mpeg4AudioObjectType::AacSsr {
        cfg.frame_length = 256;
    }

    if bs.read1() != 0 {
        // dependsOnCoreCoder + coreCoderDelay
        bs.skip(14);
    }

    let extension_flag = bs.read1();
    if cfg.channel_configuration == 0 {
        // Matches upstream behavior: parse PCE without failing GASpecificConfig if tag mismatches.
        let _ = read_ga_program_config_element(bs);
    }
    if matches!(
        cfg.object_type,
        Mpeg4AudioObjectType::AacSc | Mpeg4AudioObjectType::ErAacSc
    ) {
        bs.skip(3); // layerNr
    }

    if extension_flag != 0 {
        if cfg.object_type == Mpeg4AudioObjectType::ErBsac {
            bs.skip(5 + 11); // numOfSubFrame + layer_length
        }
        if matches!(
            cfg.object_type,
            Mpeg4AudioObjectType::ErAacLc
                | Mpeg4AudioObjectType::ErAacLtp
                | Mpeg4AudioObjectType::ErAacSc
                | Mpeg4AudioObjectType::ErAacLd
        ) {
            bs.skip(1 + 1 + 1); // ER data: section, scale, spectral
        }
        // extensionFlag3
        let _ = bs.read1();
    }

    Ok(())
}

/// Parses an ISO/IEC 14496-3 `ELDSpecificConfig` (Table 4.180, `MPEG4_read_ELDSpecificConfig`).
pub fn read_eld_specific_config(cfg: &mut Mpeg4Asc, bs: &mut BitReader<'_>) -> VlcResult<()> {
    cfg.frame_length = if bs.read1() != 0 { 480 } else { 512 };

    // ELDSpecificConfig Table 4.180
    bs.skip(3);
    if bs.read1() != 0 {
        // ldSbrPresentFlag
        bs.skip(2);
        // ld_sbr_header(channelConfiguration) Table 4.181
        let num_sbr_header: u32 = match cfg.channel_configuration {
            1 | 2 => 1,
            3 => 2,
            4..=6 => 3,
            7 => 4,
            _ => 0,
        };
        for _ in 0..num_sbr_header {
            // sbr_header() Table 4.63
            bs.skip(14);
            let header_extra_1 = bs.read1() != 0;
            let header_extra_2 = bs.read1() != 0;
            if header_extra_1 {
                bs.skip(5);
            }
            if header_extra_2 {
                bs.skip(6);
            }
        }
    }

    loop {
        let eld_ext_type = bs.read(4);
        if eld_ext_type == 0x0 || bs.error() {
            // ELDEXT_TERM or EOF
            break;
        }
        let mut eld_ext_len = bs.read(4);
        let mut eld_ext_len_add = 0u32;
        if eld_ext_len == 15 {
            eld_ext_len_add = bs.read(8);
            eld_ext_len = eld_ext_len.saturating_add(eld_ext_len_add);
        }
        if eld_ext_len_add == 255 {
            eld_ext_len = eld_ext_len.saturating_add(bs.read(16));
        }
        // Skip reserved extension bytes.
        bs.skip((eld_ext_len as usize).saturating_mul(8));
        if bs.error() {
            break;
        }
    }

    Ok(())
}

/// Reads an ISO/IEC 14496-3 `AudioObjectType` (`MPEG4_read_AudioObjectType`).
pub fn read_audio_object_type(bs: &mut BitReader<'_>) -> Mpeg4AudioObjectType {
    let mut aot = bs.read(5);
    if aot == 31 {
        aot = 32 + bs.read(6);
    }
    Mpeg4AudioObjectType::from_u8(aot as u8)
}

/// Reads an ISO/IEC 14496-3 sampling rate index or 24-bit explicit rate (`MPEG4_read_AudioSamplerate`).
pub fn read_audio_samplerate(bs: &mut BitReader<'_>) -> u32 {
    let index = bs.read(4) as usize;
    if index != 0x0f {
        MPEG4_SAMPLE_RATES[index]
    } else {
        bs.read(24)
    }
}

/// Parses an ISO/IEC 14496-3 `AudioSpecificConfig` (`MPEG4_read_AudioSpecificConfig`).
pub fn read_audio_specific_config(
    bs: &mut BitReader<'_>,
    cfg: &mut Mpeg4Asc,
    with_ext: bool,
) -> VlcResult<()> {
    cfg.object_type = read_audio_object_type(bs);
    cfg.samplerate = read_audio_samplerate(bs);
    cfg.channel_configuration = bs.read(4) as u8;

    cfg.sbr = -1;
    cfg.ps = -1;
    cfg.extension = Mpeg4AscExtension::default();
    cfg.frame_length = 0;

    if matches!(
        cfg.object_type,
        Mpeg4AudioObjectType::AacSbr | Mpeg4AudioObjectType::AacPs
    ) {
        cfg.sbr = 1;
        if cfg.object_type == Mpeg4AudioObjectType::AacPs {
            cfg.ps = 1;
        }
        cfg.extension.object_type = Mpeg4AudioObjectType::AacSbr;
        cfg.extension.samplerate = read_audio_samplerate(bs);

        cfg.object_type = read_audio_object_type(bs);
        if cfg.object_type == Mpeg4AudioObjectType::ErBsac {
            cfg.extension.channel_configuration = bs.read(4) as u8;
        }
    }

    match cfg.object_type {
        Mpeg4AudioObjectType::AacMain
        | Mpeg4AudioObjectType::AacLc
        | Mpeg4AudioObjectType::AacSsr
        | Mpeg4AudioObjectType::AacLtp
        | Mpeg4AudioObjectType::AacSc
        | Mpeg4AudioObjectType::TwinVq
        | Mpeg4AudioObjectType::ErAacLc
        | Mpeg4AudioObjectType::ErAacLtp
        | Mpeg4AudioObjectType::ErAacSc
        | Mpeg4AudioObjectType::ErTwinVq
        | Mpeg4AudioObjectType::ErBsac
        | Mpeg4AudioObjectType::ErAacLd => {
            read_ga_specific_config(cfg, bs)?;
        }
        // Matches upstream switch fallthrough into `MPEG4_read_ELDSpecificConfig`.
        Mpeg4AudioObjectType::Celp
        | Mpeg4AudioObjectType::Hvxc
        | Mpeg4AudioObjectType::Ttsi
        | Mpeg4AudioObjectType::MainSynthetic
        | Mpeg4AudioObjectType::Wavetables
        | Mpeg4AudioObjectType::GeneralMidi
        | Mpeg4AudioObjectType::Algorithmic
        | Mpeg4AudioObjectType::ErCelp
        | Mpeg4AudioObjectType::ErHxvc
        | Mpeg4AudioObjectType::ErHiln
        | Mpeg4AudioObjectType::ErParametric
        | Mpeg4AudioObjectType::Ssc
        | Mpeg4AudioObjectType::Layer1
        | Mpeg4AudioObjectType::Layer2
        | Mpeg4AudioObjectType::Layer3
        | Mpeg4AudioObjectType::Dst
        | Mpeg4AudioObjectType::Als
        | Mpeg4AudioObjectType::Sls
        | Mpeg4AudioObjectType::SlsNonCore
        | Mpeg4AudioObjectType::ErAacEld => {
            read_eld_specific_config(cfg, bs)?;
        }
        // SMR_SIMPLE, SMR_MAIN, Null, Reserved*, Escape, and unknown extended AOTs
        _ => {
            return Err(VlcError::Generic(format!(
                "unsupported MPEG-4 AudioObjectType: {:?}",
                cfg.object_type
            )));
        }
    }

    if matches!(
        cfg.object_type,
        Mpeg4AudioObjectType::ErAacLc
            | Mpeg4AudioObjectType::ErAacLtp
            | Mpeg4AudioObjectType::ErAacSc
            | Mpeg4AudioObjectType::ErTwinVq
            | Mpeg4AudioObjectType::ErBsac
            | Mpeg4AudioObjectType::ErAacLd
            | Mpeg4AudioObjectType::ErCelp
            | Mpeg4AudioObjectType::ErHxvc
            | Mpeg4AudioObjectType::ErHiln
            | Mpeg4AudioObjectType::ErParametric
            | Mpeg4AudioObjectType::ErAacEld
    ) {
        let ep_config = bs.read(2);
        if ep_config == 2 || ep_config == 3 {
            // ErrorProtectionSpecificConfig()
            if ep_config == 3 && bs.read1() != 0 {
                // directMapping
            }
        }
    }

    if with_ext
        && cfg.extension.object_type != Mpeg4AudioObjectType::AacSbr
        && !bs.eof()
        && bs.read(11) == 0x2b7
    {
        cfg.extension.object_type = read_audio_object_type(bs);
        if cfg.extension.object_type == Mpeg4AudioObjectType::AacSbr {
            cfg.sbr = bs.read1() as i8;
            if cfg.sbr == 1 {
                cfg.extension.samplerate = read_audio_samplerate(bs);
                if bs.read(11) == 0x548 {
                    cfg.ps = bs.read1() as i8;
                }
            }
        } else if cfg.extension.object_type == Mpeg4AudioObjectType::ErBsac {
            cfg.sbr = bs.read1() as i8;
            if cfg.sbr != 0 {
                cfg.extension.samplerate = read_audio_samplerate(bs);
            }
            cfg.extension.channel_configuration = bs.read(4) as u8;
        }
    }

    if bs.error() {
        Err(VlcError::Generic(
            "bitstream error while reading AudioSpecificConfig".into(),
        ))
    } else {
        Ok(())
    }
}

/// Convenience helper parsing an `AudioSpecificConfig` directly from a byte slice.
pub fn parse_audio_specific_config(data: &[u8], with_ext: bool) -> VlcResult<Mpeg4Asc> {
    let mut bs = BitReader::new(data);
    let mut cfg = Mpeg4Asc::default();
    read_audio_specific_config(&mut bs, &mut cfg, with_ext)?;
    Ok(cfg)
}

/// Reads a variable-length LATM unsigned integer (`MPEG4_LatmGetValue`).
pub fn latm_get_value(bs: &mut BitReader<'_>) -> u32 {
    let mut v: u32 = 0;
    let bytes_for_value = 1 + bs.read(2);
    for _ in 0..bytes_for_value {
        v = v.wrapping_shl(8).wrapping_add(bs.read(8));
    }
    v
}

/// Extracts `bits` bits from `bs` packed MSB-first into `data`, returning byte count (`AudioSpecificConfigBitsToBytes`).
pub fn audio_specific_config_bits_to_bytes(
    bs: &mut BitReader<'_>,
    bits: u32,
    data: &mut [u8],
) -> usize {
    let max_bytes = data.len().min(MPEG4_STREAM_MAX_EXTRADATA);
    let extra_len = ((bits as usize).saturating_add(7) / 8).min(max_bytes);
    for (i, slot) in data[..extra_len].iter_mut().enumerate() {
        let remaining_bits = (bits as usize).saturating_sub(8 * i);
        let to_read = remaining_bits.min(8) as u8;
        *slot = (bs.read(to_read) << (8 - to_read)) as u8;
    }
    extra_len
}

/// Parses an ISO/IEC 14496-3 LATM `StreamMuxConfig` (`MPEG4_parse_StreamMuxConfig`).
pub fn parse_stream_mux_config(
    bs: &mut BitReader<'_>,
    mux: &mut Mpeg4StreamMuxConfig,
) -> VlcResult<()> {
    let audio_mux_version = bs.read(1) != 0;
    if audio_mux_version && bs.read(1) != 0 {
        // Support only audioMuxVersionA == 0
        return Err(VlcError::Unsupported(
            "LATM audioMuxVersionA != 0 is not supported".into(),
        ));
    }

    *mux = Mpeg4StreamMuxConfig::default();

    if audio_mux_version {
        let _ = latm_get_value(bs); // taraBufferFullness
    }

    if bs.eof() {
        return Err(VlcError::Generic("unexpected EOF in StreamMuxConfig".into()));
    }

    mux.all_streams_same_time_framing = bs.read1() != 0;
    mux.num_sub_frames = bs.read(6) as u8;
    mux.num_program = bs.read(4) as u8;

    for i_program in 0..=mux.num_program {
        if bs.eof() {
            return Err(VlcError::Generic(
                "unexpected EOF in StreamMuxConfig program loop".into(),
            ));
        }
        let prog_idx = i_program as usize;
        let num_layer = bs.read(3) as u8;
        mux.num_layer[prog_idx] = num_layer;

        for i_layer in 0..=num_layer {
            let stream_idx = mux.streams_count as usize;
            if stream_idx >= mux.streams.len() {
                return Err(VlcError::Generic(
                    "StreamMuxConfig exceeded maximum stream count".into(),
                ));
            }

            mux.stream_index[prog_idx][i_layer as usize] = mux.streams_count;

            let previous_cfg = if i_program != 0 || i_layer != 0 {
                bs.read1() != 0
            } else {
                false
            };

            if previous_cfg {
                if stream_idx == 0 {
                    return Err(VlcError::Generic(
                        "StreamMuxConfig referenced previous config on first stream".into(),
                    ));
                }
                let prev_cfg = mux.streams[stream_idx - 1].cfg;
                let st = &mut mux.streams[stream_idx];
                st.program = i_program;
                st.layer = i_layer;
                st.cfg = prev_cfg;
            } else {
                let mut asc_size = if audio_mux_version {
                    latm_get_value(bs)
                } else {
                    0
                };
                let mut asc_bs = bs.clone();
                let st = &mut mux.streams[stream_idx];
                st.program = i_program;
                st.layer = i_layer;
                let _ = read_audio_specific_config(&mut asc_bs, &mut st.cfg, audio_mux_version);
                if !audio_mux_version {
                    asc_size = asc_bs.pos().saturating_sub(bs.pos()) as u32;
                }
                let mut asc_extra_bs = bs.clone();
                st.extra_len = audio_specific_config_bits_to_bytes(
                    &mut asc_extra_bs,
                    asc_size,
                    &mut st.extra,
                );
                bs.skip(asc_size as usize);
            }

            let st = &mut mux.streams[stream_idx];
            st.frame_length_type = bs.read(3) as u8;
            match st.frame_length_type {
                0 => {
                    bs.skip(8); // latmBufferFullness
                    if !mux.all_streams_same_time_framing
                        && matches!(
                            st.cfg.object_type,
                            Mpeg4AudioObjectType::AacSc
                                | Mpeg4AudioObjectType::Celp
                                | Mpeg4AudioObjectType::ErAacSc
                                | Mpeg4AudioObjectType::ErCelp
                        )
                    {
                        bs.skip(6); // eFrameOffset
                    }
                }
                1 => {
                    st.frame_length = bs.read(9);
                }
                3..=5 => {
                    st.frame_length_index = bs.read(6) as u8; // celp
                }
                6 | 7 => {
                    st.frame_length_index = bs.read(1) as u8; // hvxc
                }
                _ => {}
            }

            mux.streams_count += 1;
        }
    }

    if bs.error() || bs.eof() {
        return Err(VlcError::Generic(
            "unexpected EOF or bitstream error in StreamMuxConfig".into(),
        ));
    }

    // other data
    if bs.read1() != 0 {
        if audio_mux_version {
            mux.other_data_len_bits = latm_get_value(bs);
        } else {
            loop {
                let other_data_len_esc = bs.read1() != 0;
                mux.other_data_len_bits = mux
                    .other_data_len_bits
                    .wrapping_shl(8)
                    .wrapping_add(bs.read(8));
                if !other_data_len_esc || bs.error() {
                    break;
                }
            }
        }
    } else {
        mux.other_data_len_bits = 0;
    }

    // crc
    if bs.read1() != 0 {
        bs.skip(8);
    }

    if bs.error() {
        Err(VlcError::Generic(
            "bitstream error at end of StreamMuxConfig".into(),
        ))
    } else {
        Ok(())
    }
}

/// Convenience helper parsing a LATM `StreamMuxConfig` directly from a byte slice.
pub fn parse_stream_mux_config_bytes(data: &[u8]) -> VlcResult<Mpeg4StreamMuxConfig> {
    let mut bs = BitReader::new(data);
    let mut mux = Mpeg4StreamMuxConfig::default();
    parse_stream_mux_config(&mut bs, &mut mux)?;
    Ok(mux)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_object_type_roundtrip() {
        assert_eq!(AAC_PROFILE_MAIN, 0);
        assert_eq!(AAC_PROFILE_LC, 1);
        assert_eq!(AAC_PROFILE_HE, 4);
        assert_eq!(AAC_PROFILE_LD, 22);
        assert_eq!(AAC_PROFILE_HEV2, 28);
        assert_eq!(AAC_PROFILE_ELD, 38);
        assert_eq!(AAC_PROFILE_MPEG2_LC, 129);
        assert_eq!(AAC_PROFILE_MPEG2_HE, 132);
        assert_eq!(MPEG4_ASC_MAX_INDEXEDPOS, 9);
        assert_eq!(MPEG4_ASC_CHANNELS_BY_INDEX[1], AOUT_CHANS_MONO);
        assert_eq!(MPEG4_ASC_CHANNELS_BY_INDEX[6], AOUT_CHANS_5_1);
        assert_eq!(MPEG4_SAMPLE_RATES[4], 44100);

        for raw in 0u8..=95 {
            assert_eq!(Mpeg4AudioObjectType::from_u8(raw).as_u8(), raw);
        }
    }

    #[test]
    fn parse_aac_lc_and_sbr_ps_extension() {
        // AAC-LC, 44100 Hz (index 4), stereo (2), frame_length 1024
        let asc_lc = parse_audio_specific_config(&[0x12, 0x10], false).unwrap();
        assert_eq!(asc_lc.object_type, Mpeg4AudioObjectType::AacLc);
        assert_eq!(asc_lc.samplerate, 44100);
        assert_eq!(asc_lc.channel_configuration, 2);
        assert_eq!(asc_lc.frame_length, 1024);
        assert_eq!(asc_lc.sbr, -1);
        assert_eq!(asc_lc.ps, -1);

        // AAC-LC 24000 Hz mono + 0x2b7 SBR (48000 Hz) + 0x548 PS
        let hev2_bytes = [0x13, 0x08, 0x56, 0xE5, 0x9D, 0x48, 0x80];
        let asc_hev2 = parse_audio_specific_config(&hev2_bytes, true).unwrap();
        assert_eq!(asc_hev2.object_type, Mpeg4AudioObjectType::AacLc);
        assert_eq!(asc_hev2.samplerate, 24000);
        assert_eq!(asc_hev2.channel_configuration, 1);
        assert_eq!(asc_hev2.extension.object_type, Mpeg4AudioObjectType::AacSbr);
        assert_eq!(asc_hev2.extension.samplerate, 48000);
        assert_eq!(asc_hev2.sbr, 1);
        assert_eq!(asc_hev2.ps, 1);
    }

    #[test]
    fn parse_eld_and_explicit_samplerate() {
        // AOT = 31 (escape) + 7 (=39, ErAacEld), sr_idx = 0x0f + 24-bit 48000 (0x00BB80),
        // ch = 2, ELD frame_length_flag = 1 (480), 3 reserved bits = 0,
        // ldSbrPresentFlag = 0, eldExtType = 0 (TERM), epConfig = 0 (2 bits).
        // Bits:
        // 11111 (5) | 000111 (6) | 1111 (4) | 00000000_10111011_10000000 (24) |
        // 0010 (4) | 1 (1) | 000 (3) | 0 (1) | 0000 (4) | 00 (2) -> 54 bits = 7 bytes
        let bytes = [
            0b11111_000,
            0b111_1111_0,
            0b0000000_1,
            0b0111011_1,
            0b0000000_0,
            0b010_1_000_0,
            0b0000_00_00,
        ];
        let asc = parse_audio_specific_config(&bytes, false).unwrap();
        assert_eq!(asc.object_type, Mpeg4AudioObjectType::ErAacEld);
        assert_eq!(asc.samplerate, 48000);
        assert_eq!(asc.channel_configuration, 2);
        assert_eq!(asc.frame_length, 480);
    }

    #[test]
    fn parse_latm_stream_mux_config_basic() {
        // audioMuxVersion=0, allStreamsSameTimeFraming=1, numSubFrames=0, numProgram=0,
        // numLayer=0, ASC=[0x12, 0x10], frameLengthType=0, latmBufferFullness=0xff,
        // otherDataPresent=0, crcCheckPresent=0
        let mux_bytes = [0x40, 0x00, 0x24, 0x20, 0x3F, 0xC0];
        let mut bs = BitReader::new(&mux_bytes);
        let mut mux = Mpeg4StreamMuxConfig::default();
        parse_stream_mux_config(&mut bs, &mut mux).unwrap();

        assert!(mux.all_streams_same_time_framing);
        assert_eq!(mux.num_sub_frames, 0);
        assert_eq!(mux.num_program, 0);
        assert_eq!(mux.num_layer[0], 0);
        assert_eq!(mux.streams_count, 1);
        assert_eq!(mux.stream_index[0][0], 0);
        assert_eq!(mux.streams[0].cfg.object_type, Mpeg4AudioObjectType::AacLc);
        assert_eq!(mux.streams[0].cfg.samplerate, 44100);
        assert_eq!(mux.streams[0].cfg.channel_configuration, 2);
        assert_eq!(mux.streams[0].extra_len, 2);
        assert_eq!(&mux.streams[0].extra[..2], &[0x12, 0x10]);
        assert_eq!(mux.other_data_len_bits, 0);
        assert_eq!(bs.pos(), 44);
    }

    #[test]
    fn bitreader_alignment_and_eof_error() {
        let mut bs = BitReader::new(&[0b1011_0100, 0xAA]);
        assert_eq!(bs.read(3), 0b101);
        assert_eq!(bs.pos(), 3);
        bs.align();
        assert_eq!(bs.pos(), 8);
        assert!(!bs.eof());
        assert_eq!(bs.read(8), 0xAA);
        assert!(bs.eof());
        assert!(!bs.error());
        assert_eq!(bs.read1(), 0);
        assert!(bs.error());
    }
}
