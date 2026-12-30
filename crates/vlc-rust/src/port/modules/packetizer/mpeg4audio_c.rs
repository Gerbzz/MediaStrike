//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpeg4audio.c`.
//!
//! Upstream source: `modules/packetizer/mpeg4audio.c` (and accompanying inline
//! definitions from `modules/packetizer/mpeg4audio.h`, `packetizer_helper.h`,
//! and `vlc_block_helper.h`).
//!
//! Copyright (C) 2001, 2002, 2006 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@netcourrier.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for MPEG-4 Audio (`"mp4a"`).
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
/// FourCC for LOAS/LATM-framed MPEG-4 Audio (`"LATM"`).
pub const FOURCC_LATM: VlcFourcc = VlcFourcc::from_bytes(*b"LATM");
/// FourCC for ADTS-framed MPEG-4 Audio (`"ADTS"`).
pub const FOURCC_ADTS: VlcFourcc = VlcFourcc::from_bytes(*b"ADTS");
/// FourCC for non-raw MPEG-4 Audio with ADTS or LOAS headers (`"HEAD"`).
pub const FOURCC_HEAD: VlcFourcc = VlcFourcc::from_bytes(*b"HEAD");

/// Maximum ADTS header length in bytes (with CRC).
pub const ADTS_HEADER_SIZE: usize = 9;
/// LOAS sync header length in bytes.
pub const LOAS_HEADER_SIZE: usize = 3;

/// Block flag indicating a stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Block flag indicating corrupted data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0002;

/// Warning bitflag: ADTS CRC is not supported (`WARN_CRC_UNSUPPORTED`).
pub const WARN_CRC_UNSUPPORTED: u32 = 1;

/// Maximum extradata buffer size per LATM audio stream (`MPEG4_STREAM_MAX_EXTRADATA`).
pub const MPEG4_STREAM_MAX_EXTRADATA: usize = 64;
/// Maximum number of LATM layers (`MPEG4_STREAMMUX_MAX_LAYER`).
pub const MPEG4_STREAMMUX_MAX_LAYER: usize = 8;
/// Maximum number of LATM programs (`MPEG4_STREAMMUX_MAX_PROGRAM`).
pub const MPEG4_STREAMMUX_MAX_PROGRAM: usize = 16;

/// Standard MPEG-4 Audio sampling frequency lookup table (`pi_sample_rates`).
pub const MPEG4_SAMPLE_RATES: [u32; 16] = [
    96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050,
    16000, 12000, 11025, 8000, 7350, 0, 0, 0,
];

/// ISO/IEC 14496-3 Table 1.23 channel configuration to VLC channel count mapping.
const AAC_CHANNELS: [u32; 16] = [
    0,  // 0: defined in AOT / PCE
    1,  // AOUT_CHANS_MONO
    2,  // AOUT_CHANS_2_0
    3,  // AOUT_CHANS_3_0
    4,  // AOUT_CHANS_4_0_BACK
    5,  // AOUT_CHANS_5_0
    6,  // AOUT_CHANS_5_1
    8,  // 7.1 Front
    0,
    0,
    0,
    7,  // 6.1
    8,  // 7.1 Back
    24, // 22.2
    8,  // 7.1 Top
    0,
];

/// AAC profile constants matching `AAC_PROFILE_*` in `mpeg4audio.h`.
pub const AAC_PROFILE_MAIN: i32 = 0;
pub const AAC_PROFILE_LC: i32 = 1;
pub const AAC_PROFILE_SSR: i32 = 2;
pub const AAC_PROFILE_LTP: i32 = 3;
pub const AAC_PROFILE_HE: i32 = 4;
pub const AAC_PROFILE_LD: i32 = 22;
pub const AAC_PROFILE_HE_V2: i32 = 28;
pub const AAC_PROFILE_ELD: i32 = 38;
pub const AAC_PROFILE_MPEG2_LC: i32 = AAC_PROFILE_LC + 128;
pub const AAC_PROFILE_MPEG2_HE: i32 = AAC_PROFILE_HE + 128;

/// Packetizer state machine (`enum vlc_packetizer_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PacketizerState {
    #[default]
    NoSync,
    Sync,
    Header,
    NextSync,
    GetData,
    SendData,
    CustomFirst,
}

/// Detected or configured MPEG-4 audio encapsulation mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Mpeg4AudioStreamType {
    /// AAC samples with or without headers.
    #[default]
    Unknown,
    /// Unpacketized or packetized ADTS or LOAS.
    UnknownNonRaw,
    /// Raw AAC access units without framing headers.
    Raw,
    /// ADTS framed stream.
    Adts,
    /// LOAS/LATM framed stream.
    Loas,
}

/// ISO/IEC 14496-3 Audio Object Type (`enum MPEG4_audioObjectType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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
    Other(u8),
}

impl Mpeg4AudioObjectType {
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

/// Converts a 4-bit MPEG-4 channel configuration index into a VLC channel count.
///
/// Mirrors `ChannelConfigurationToVLC` in `modules/packetizer/mpeg4audio.c`.
pub fn channel_configuration_to_vlc(channel: u8) -> u32 {
    debug_assert!(channel < 16);
    AAC_CHANNELS.get(channel as usize).copied().unwrap_or(0)
}

/// Maps an MPEG-4 Audio Object Type to an AAC profile identifier (`-1` if unsupported).
///
/// Mirrors `AOTtoAACProfile` in `modules/packetizer/mpeg4audio.c`.
pub const fn aot_to_aac_profile(object_type: Mpeg4AudioObjectType) -> i32 {
    match object_type {
        Mpeg4AudioObjectType::AacMain
        | Mpeg4AudioObjectType::AacLc
        | Mpeg4AudioObjectType::AacSsr
        | Mpeg4AudioObjectType::AacLtp
        | Mpeg4AudioObjectType::AacSbr
        | Mpeg4AudioObjectType::AacSc
        | Mpeg4AudioObjectType::ErAacLd
        | Mpeg4AudioObjectType::AacPs
        | Mpeg4AudioObjectType::ErAacEld => (object_type.as_u8() as i32) - 1,
        _ => -1,
    }
}

/// Checks whether a 2+ byte buffer begins with an ADTS syncword (`0xfff`).
#[inline]
pub fn has_adts_header(header: &[u8]) -> bool {
    header.len() >= 2 && header[0] == 0xff && (header[1] & 0xf6) == 0xf0
}

/// Checks whether a 2+ byte buffer begins with a LOAS syncword (`0x2b7`).
#[inline]
pub fn has_loas_header(header: &[u8]) -> bool {
    header.len() >= 2 && header[0] == 0x56 && (header[1] & 0xe0) == 0xe0
}

/// Extracts `(frame_size, header_size)` from a 3-byte LOAS sync header.
#[inline]
pub fn loas_sync_info(header: &[u8]) -> Option<(usize, usize)> {
    if header.len() < LOAS_HEADER_SIZE {
        return None;
    }
    let frame_size = (((header[1] & 0x1f) as usize) << 8) + (header[2] as usize);
    Some((frame_size, LOAS_HEADER_SIZE))
}

/// Bitstream reader mirroring VLC's `bs_t`.
#[derive(Clone, Debug)]
pub struct BitReader<'a> {
    data: &'a [u8],
    pos_bits: usize,
    error: bool,
}

impl<'a> BitReader<'a> {
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos_bits: 0,
            error: false,
        }
    }

    pub const fn pos(&self) -> usize {
        self.pos_bits
    }

    pub const fn eof(&self) -> bool {
        self.pos_bits >= self.data.len() * 8
    }

    pub const fn error(&self) -> bool {
        self.error
    }

    pub fn read(&mut self, mut count: u8) -> u32 {
        if count == 0 {
            return 0;
        }
        if count > 32 {
            count = 32;
        }
        let total_bits = self.data.len() * 8;
        if self.pos_bits + (count as usize) > total_bits {
            self.pos_bits = total_bits;
            self.error = true;
            return 0;
        }

        let mut value: u32 = 0;
        for _ in 0..count {
            let byte_idx = self.pos_bits / 8;
            let bit_idx = 7 - (self.pos_bits % 8);
            let bit = ((self.data[byte_idx] >> bit_idx) & 1) as u32;
            value = (value << 1) | bit;
            self.pos_bits += 1;
        }
        value
    }

    #[inline]
    pub fn read1(&mut self) -> bool {
        self.read(1) != 0
    }

    pub fn skip(&mut self, count: usize) {
        let total_bits = self.data.len() * 8;
        if self.pos_bits.saturating_add(count) > total_bits {
            self.pos_bits = total_bits;
            self.error = true;
        } else {
            self.pos_bits += count;
        }
    }

    pub fn align(&mut self) {
        let rem = self.pos_bits % 8;
        if rem != 0 {
            self.skip(8 - rem);
        }
    }
}

/// Exact sub-tick timestamp accumulator mirroring VLC's `date_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl Default for VlcDate {
    fn default() -> Self {
        Self::new(48000, 1)
    }
}

impl VlcDate {
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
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

    pub const fn get(&self) -> VlcTick {
        self.date
    }

    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 && divider_num != 0 {
            self.remainder = ((self.remainder as u64) * (divider_num as u64)
                / (self.divider_num as u64)) as u32;
        } else {
            self.remainder = 0;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = (count as u128)
            * (CLOCK_FREQ as u128)
            * (self.divider_den as u128)
            + (self.remainder as u128);
        let den = self.divider_num as u128;
        let ticks = (num / den) as i64;
        self.remainder = (num % den) as u32;
        self.date = self.date.saturating_add(ticks);
        self.date
    }
}

/// Extension fields of `MPEG4_asc_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mpeg4AscExtension {
    pub object_type: Mpeg4AudioObjectType,
    pub samplerate: u32,
    pub channel_configuration: u8,
}

/// Parsed MPEG-4 AudioSpecificConfig (`MPEG4_asc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Mpeg4Asc {
    pub object_type: Mpeg4AudioObjectType,
    pub samplerate: u32,
    pub channel_configuration: u8,
    /// `0`: no SBR, `1`: SBR, `-1`: unknown.
    pub sbr: i8,
    /// `0`: no PS, `1`: PS, `-1`: unknown.
    pub ps: i8,
    pub extension: Mpeg4AscExtension,
    /// Frame length in samples (`1024`, `960`, `512`, `480`, or `256`).
    pub frame_length: u32,
}

impl Default for Mpeg4Asc {
    fn default() -> Self {
        Self {
            object_type: Mpeg4AudioObjectType::Null,
            samplerate: 0,
            channel_configuration: 0,
            sbr: -1,
            ps: -1,
            extension: Mpeg4AscExtension::default(),
            frame_length: 0,
        }
    }
}

fn read_audio_object_type(s: &mut BitReader<'_>) -> Mpeg4AudioObjectType {
    let mut ty = s.read(5) as u8;
    if ty == 31 {
        ty = 32 + (s.read(6) as u8);
    }
    Mpeg4AudioObjectType::from_u8(ty)
}

fn read_audio_samplerate(s: &mut BitReader<'_>) -> u32 {
    let index = s.read(4) as usize;
    if index != 0x0f {
        MPEG4_SAMPLE_RATES.get(index).copied().unwrap_or(0)
    } else {
        s.read(24)
    }
}

fn read_ga_program_config_element(s: &mut BitReader<'_>) -> VlcResult<()> {
    let tag = s.read(4);
    if tag != 0x05 {
        return Err(VlcError::Generic("invalid PCE tag".into()));
    }
    s.skip(2 + 4);
    let num_front = s.read(4) as usize;
    let num_side = s.read(4) as usize;
    let num_back = s.read(4) as usize;
    let num_lfe = s.read(2) as usize;
    let num_assoc_data = s.read(3) as usize;
    let num_valid_cc = s.read(4) as usize;

    if s.read1() {
        s.skip(4);
    }
    if s.read1() {
        s.skip(4);
    }
    if s.read1() {
        s.skip(2 + 1);
    }

    s.skip(num_front * (1 + 4));
    s.skip(num_side * (1 + 4));
    s.skip(num_back * (1 + 4));
    s.skip(num_lfe * 4);
    s.skip(num_assoc_data * 4);
    s.skip(num_valid_cc * 5);
    s.align();
    let comment = s.read(8) as usize;
    s.skip(comment * 8);
    Ok(())
}

fn read_ga_specific_config(cfg: &mut Mpeg4Asc, s: &mut BitReader<'_>) -> VlcResult<()> {
    cfg.frame_length = if s.read1() { 960 } else { 1024 };
    if cfg.object_type == Mpeg4AudioObjectType::ErAacLd {
        cfg.frame_length >>= 1;
    } else if cfg.object_type == Mpeg4AudioObjectType::AacSsr {
        cfg.frame_length = 256;
    }

    if s.read1() {
        s.skip(14);
    }

    let extension_flag = s.read1();
    if cfg.channel_configuration == 0 {
        let _ = read_ga_program_config_element(s);
    }
    if matches!(
        cfg.object_type,
        Mpeg4AudioObjectType::AacSc | Mpeg4AudioObjectType::ErAacSc
    ) {
        s.skip(3);
    }

    if extension_flag {
        if cfg.object_type == Mpeg4AudioObjectType::ErBsac {
            s.skip(5 + 11);
        }
        if matches!(
            cfg.object_type,
            Mpeg4AudioObjectType::ErAacLc
                | Mpeg4AudioObjectType::ErAacLtp
                | Mpeg4AudioObjectType::ErAacSc
                | Mpeg4AudioObjectType::ErAacLd
        ) {
            s.skip(1 + 1 + 1);
        }
        let _ext3 = s.read1();
    }
    Ok(())
}

fn read_eld_specific_config(cfg: &mut Mpeg4Asc, s: &mut BitReader<'_>) -> VlcResult<()> {
    cfg.frame_length = if s.read1() { 480 } else { 512 };
    s.skip(3);
    if s.read1() {
        s.skip(2);
        let num_sbr_header = match cfg.channel_configuration {
            1 | 2 => 1,
            3 => 2,
            4 | 5 | 6 => 3,
            7 => 4,
            _ => 0,
        };
        for _ in 0..num_sbr_header {
            s.skip(14);
            let header_extra_1 = s.read1();
            let header_extra_2 = s.read1();
            if header_extra_1 {
                s.skip(5);
            }
            if header_extra_2 {
                s.skip(6);
            }
        }
    }

    loop {
        if s.eof() || s.error() {
            break;
        }
        let eld_ext_type = s.read(4);
        if eld_ext_type == 0x0 {
            break;
        }
        let mut eld_ext_len = s.read(4);
        let mut eld_ext_len_add = 0;
        if eld_ext_len == 15 {
            eld_ext_len_add = s.read(8);
            eld_ext_len += eld_ext_len_add;
        }
        if eld_ext_len_add == 255 {
            eld_ext_len += s.read(16);
        }
        s.skip((eld_ext_len as usize) * 8);
    }
    Ok(())
}

/// Parses an ISO/IEC 14496-3 `AudioSpecificConfig` from `s`.
///
/// Mirrors `MPEG4_read_AudioSpecificConfig` in `modules/packetizer/mpeg4audio.h`.
pub fn read_audio_specific_config(s: &mut BitReader<'_>, with_ext: bool) -> VlcResult<Mpeg4Asc> {
    let mut cfg = Mpeg4Asc::default();
    cfg.object_type = read_audio_object_type(s);
    cfg.samplerate = read_audio_samplerate(s);
    cfg.channel_configuration = s.read(4) as u8;

    if matches!(
        cfg.object_type,
        Mpeg4AudioObjectType::AacSbr | Mpeg4AudioObjectType::AacPs
    ) {
        cfg.sbr = 1;
        if cfg.object_type == Mpeg4AudioObjectType::AacPs {
            cfg.ps = 1;
        }
        cfg.extension.object_type = Mpeg4AudioObjectType::AacSbr;
        cfg.extension.samplerate = read_audio_samplerate(s);
        cfg.object_type = read_audio_object_type(s);
        if cfg.object_type == Mpeg4AudioObjectType::ErBsac {
            cfg.extension.channel_configuration = s.read(4) as u8;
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
            read_ga_specific_config(&mut cfg, s)?;
        }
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
            read_eld_specific_config(&mut cfg, s)?;
        }
        _ => return Err(VlcError::Generic("unsupported AudioObjectType".into())),
    }

    match cfg.object_type {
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
        | Mpeg4AudioObjectType::ErAacEld => {
            let ep_config = s.read(2);
            if ep_config == 3 {
                let _ = s.read1();
            }
        }
        _ => {}
    }

    if with_ext
        && cfg.extension.object_type != Mpeg4AudioObjectType::AacSbr
        && !s.eof()
        && s.read(11) == 0x2b7
    {
        cfg.extension.object_type = read_audio_object_type(s);
        if cfg.extension.object_type == Mpeg4AudioObjectType::AacSbr {
            cfg.sbr = s.read1() as i8;
            if cfg.sbr == 1 {
                cfg.extension.samplerate = read_audio_samplerate(s);
                if s.read(11) == 0x548 {
                    cfg.ps = s.read1() as i8;
                }
            }
        } else if cfg.extension.object_type == Mpeg4AudioObjectType::ErBsac {
            cfg.sbr = s.read1() as i8;
            if cfg.sbr != 0 {
                cfg.extension.samplerate = read_audio_samplerate(s);
            }
            cfg.extension.channel_configuration = s.read(4) as u8;
        }
    }

    if s.error() {
        Err(VlcError::Generic("bitstream error reading AudioSpecificConfig".into()))
    } else {
        Ok(cfg)
    }
}

/// Per-stream configuration inside a LATM StreamMuxConfig (`MPEG4_audio_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Mpeg4AudioStream {
    pub program: u8,
    pub layer: u8,
    pub frame_length: u32,
    pub frame_length_type: u8,
    pub frame_length_index: u8,
    pub cfg: Mpeg4Asc,
    pub extra: Vec<u8>,
}

/// Parsed LATM StreamMuxConfig (`MPEG4_streammux_config_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mpeg4StreamMuxConfig {
    pub all_streams_same_time_framing: bool,
    pub num_sub_frames: u8,
    pub num_program: u8,
    pub num_layer: [u8; MPEG4_STREAMMUX_MAX_PROGRAM],
    pub stream_map: [[u8; MPEG4_STREAMMUX_MAX_LAYER]; MPEG4_STREAMMUX_MAX_PROGRAM],
    pub streams: Vec<Mpeg4AudioStream>,
    pub other_data_len_bits: u32,
}

impl Default for Mpeg4StreamMuxConfig {
    fn default() -> Self {
        Self {
            all_streams_same_time_framing: false,
            num_sub_frames: 0,
            num_program: 0,
            num_layer: [0; MPEG4_STREAMMUX_MAX_PROGRAM],
            stream_map: [[0; MPEG4_STREAMMUX_MAX_LAYER]; MPEG4_STREAMMUX_MAX_PROGRAM],
            streams: Vec::new(),
            other_data_len_bits: 0,
        }
    }
}

fn latm_get_value(s: &mut BitReader<'_>) -> u32 {
    let mut v: u32 = 0;
    let bytes = 1 + s.read(2);
    for _ in 0..bytes {
        v = (v << 8) + s.read(8);
    }
    v
}

fn asc_bits_to_bytes(s: &mut BitReader<'_>, bits: usize) -> Vec<u8> {
    let extra_len = bits.div_ceil(8).min(MPEG4_STREAM_MAX_EXTRADATA);
    let mut out = Vec::with_capacity(extra_len);
    for i in 0..extra_len {
        let to_read = (bits - 8 * i).min(8) as u8;
        let val = (s.read(to_read) as u8) << (8 - to_read);
        out.push(val);
    }
    out
}

/// Parses a LATM `StreamMuxConfig` structure from `s`.
///
/// Mirrors `MPEG4_parse_StreamMuxConfig` in `modules/packetizer/mpeg4audio.h`.
pub fn parse_stream_mux_config(s: &mut BitReader<'_>) -> VlcResult<Mpeg4StreamMuxConfig> {
    let audio_mux_version = s.read1();
    if audio_mux_version && s.read1() {
        return Err(VlcError::Unsupported("audioMuxVersionA != 0".into()));
    }

    let mut m = Mpeg4StreamMuxConfig::default();

    if audio_mux_version {
        let _tara_buffer_fullness = latm_get_value(s);
    }

    if s.eof() {
        return Err(VlcError::Eof);
    }

    m.all_streams_same_time_framing = s.read1();
    m.num_sub_frames = s.read(6) as u8;
    m.num_program = s.read(4) as u8;

    for i_program in 0..=(m.num_program as usize) {
        if s.eof() || i_program >= MPEG4_STREAMMUX_MAX_PROGRAM {
            return Err(VlcError::Generic("invalid program index".into()));
        }
        let layers = s.read(3) as u8;
        m.num_layer[i_program] = layers;

        for i_layer in 0..=(layers as usize) {
            if i_layer >= MPEG4_STREAMMUX_MAX_LAYER {
                return Err(VlcError::Generic("invalid layer index".into()));
            }
            let stream_idx = m.streams.len();
            if stream_idx >= MPEG4_STREAMMUX_MAX_PROGRAM * MPEG4_STREAMMUX_MAX_LAYER {
                return Err(VlcError::Generic("too many LATM streams".into()));
            }
            m.stream_map[i_program][i_layer] = stream_idx as u8;

            let mut st = Mpeg4AudioStream {
                program: i_program as u8,
                layer: i_layer as u8,
                ..Mpeg4AudioStream::default()
            };

            let previous_cfg = if i_program != 0 || i_layer != 0 {
                s.read1()
            } else {
                false
            };

            if previous_cfg {
                let prev = m
                    .streams
                    .last()
                    .ok_or_else(|| VlcError::Generic("missing previous LATM stream".into()))?;
                st.cfg = prev.cfg;
            } else {
                let asc_size = if audio_mux_version {
                    latm_get_value(s) as usize
                } else {
                    0
                };
                let mut asc_bs = s.clone();
                if let Ok(cfg) = read_audio_specific_config(&mut asc_bs, audio_mux_version) {
                    st.cfg = cfg;
                }
                let final_size = if !audio_mux_version {
                    asc_bs.pos().saturating_sub(s.pos())
                } else {
                    asc_size
                };
                let mut copy_bs = s.clone();
                st.extra = asc_bits_to_bytes(&mut copy_bs, final_size);
                s.skip(final_size);
            }

            st.frame_length_type = s.read(3) as u8;
            match st.frame_length_type {
                0 => {
                    s.skip(8); // latmBufferFullness
                    if !m.all_streams_same_time_framing
                        && matches!(
                            st.cfg.object_type,
                            Mpeg4AudioObjectType::AacSc
                                | Mpeg4AudioObjectType::Celp
                                | Mpeg4AudioObjectType::ErAacSc
                                | Mpeg4AudioObjectType::ErCelp
                        )
                    {
                        s.skip(6); // eFrameOffset
                    }
                }
                1 => {
                    st.frame_length = s.read(9);
                }
                3 | 4 | 5 => {
                    st.frame_length_index = s.read(6) as u8;
                }
                6 | 7 => {
                    st.frame_length_index = s.read(1) as u8;
                }
                _ => {}
            }

            m.streams.push(st);
        }
    }

    if s.error() || s.eof() {
        return Err(VlcError::Generic("truncated StreamMuxConfig".into()));
    }

    if s.read1() {
        if audio_mux_version {
            m.other_data_len_bits = latm_get_value(s);
        } else {
            loop {
                let esc = s.read1();
                m.other_data_len_bits = (m.other_data_len_bits << 8) + s.read(8);
                if !esc || s.error() {
                    break;
                }
            }
        }
    } else {
        m.other_data_len_bits = 0;
    }

    if s.read1() {
        s.skip(8); // crcCheckSum
    }

    if s.error() {
        Err(VlcError::Generic("bitstream error in StreamMuxConfig".into()))
    } else {
        Ok(m)
    }
}

/// Audio format parameters (`audio_format_t` subset used by the packetizer).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

/// Elementary stream format (`es_format_t` subset used by the packetizer).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            profile: -1,
            audio: AudioFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// FIFO bytestream buffer over `VlcFrame`s mirroring `block_bytestream_t`.
#[derive(Debug, Clone, Default)]
pub struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    block_offset: usize,
    total_bytes: usize,
}

impl BlockBytestream {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn empty(&mut self) {
        self.blocks.clear();
        self.block_offset = 0;
        self.total_bytes = 0;
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn flush(&mut self) {
        while let Some(front) = self.blocks.front() {
            if self.block_offset >= front.data.len() {
                let consumed = front.data.len();
                self.block_offset -= consumed;
                self.total_bytes -= consumed;
                self.blocks.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn push(&mut self, block: VlcFrame) {
        if block.data.is_empty() {
            return;
        }
        self.total_bytes += block.data.len();
        self.blocks.push_back(block);
    }

    pub fn remaining(&self) -> usize {
        self.total_bytes.saturating_sub(self.block_offset)
    }

    pub fn front_pts(&self) -> VlcTick {
        self.blocks
            .front()
            .map(|b| b.pts)
            .unwrap_or(VLC_TICK_INVALID)
    }

    pub fn clear_front_pts(&mut self) {
        if let Some(front) = self.blocks.front_mut() {
            front.pts = VLC_TICK_INVALID;
        }
    }

    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();
        if self.blocks.is_empty() {
            return None;
        }
        if self.blocks.len() == 1 {
            let mut block = self.blocks.pop_front()?;
            if self.block_offset > 0 {
                block.data.drain(..self.block_offset);
                self.block_offset = 0;
            }
            self.total_bytes = 0;
            return Some(block);
        }
        let tail = self.blocks.pop_back()?;
        self.total_bytes -= tail.data.len();
        Some(tail)
    }

    pub fn wait_bytes(&self, count: usize) -> bool {
        self.remaining() >= count
    }

    pub fn peek_offset_bytes(&self, offset: usize, dst: &mut [u8]) -> bool {
        if self.remaining() < offset + dst.len() {
            return false;
        }
        let mut to_skip = self.block_offset + offset;
        let mut written = 0;
        for blk in &self.blocks {
            if to_skip >= blk.data.len() {
                to_skip -= blk.data.len();
                continue;
            }
            let avail = blk.data.len() - to_skip;
            let take = avail.min(dst.len() - written);
            dst[written..written + take].copy_from_slice(&blk.data[to_skip..to_skip + take]);
            written += take;
            to_skip = 0;
            if written == dst.len() {
                break;
            }
        }
        written == dst.len()
    }

    pub fn peek_bytes(&self, dst: &mut [u8]) -> bool {
        self.peek_offset_bytes(0, dst)
    }

    pub fn get_bytes(&mut self, mut dst: Option<&mut [u8]>, count: usize) -> bool {
        if self.remaining() < count {
            return false;
        }
        let mut remaining = count;
        let mut written = 0;
        while remaining > 0 {
            let Some(front) = self.blocks.front() else {
                break;
            };
            let avail = front.data.len() - self.block_offset;
            let take = avail.min(remaining);
            if let Some(ref mut out) = dst {
                out[written..written + take]
                    .copy_from_slice(&front.data[self.block_offset..self.block_offset + take]);
            }
            written += take;
            remaining -= take;
            self.block_offset += take;
            if self.block_offset >= front.data.len() {
                let len = front.data.len();
                self.block_offset -= len;
                self.total_bytes -= len;
                self.blocks.pop_front();
            }
        }
        true
    }

    #[inline]
    pub fn skip_bytes(&mut self, count: usize) -> bool {
        self.get_bytes(None, count)
    }

    #[inline]
    pub fn skip_byte(&mut self) -> bool {
        self.get_bytes(None, 1)
    }
}

/// Pure-Rust MPEG-4 audio (AAC raw / ADTS / LOAS-LATM) packetizer.
///
/// Mirrors `decoder_t` + `decoder_sys_t` in `modules/packetizer/mpeg4audio.c`.
#[derive(Debug, Clone)]
pub struct Mpeg4AudioPacketizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,

    state: PacketizerState,
    stream_type: Mpeg4AudioStreamType,
    bytestream: BlockBytestream,

    end_date: VlcDate,
    pts: VlcTick,
    discontinuity: bool,

    frame_size: isize,
    channels: u32,
    rate: u32,
    frame_length: u32,
    header_size: usize,
    aac_profile: i32,

    latm_cfg: bool,
    latm: Mpeg4StreamMuxConfig,
    warnings: u32,
}

impl Mpeg4AudioPacketizer {
    /// Probes and opens an MPEG-4 audio packetizer for `fmt_in`.
    ///
    /// Mirrors `OpenPacketizer` in `modules/packetizer/mpeg4audio.c`.
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MP4A {
            return Err(VlcError::Generic("codec is not mp4a".into()));
        }

        let stream_type = if fmt_in.original_fourcc == FOURCC_LATM {
            Mpeg4AudioStreamType::Loas
        } else if fmt_in.original_fourcc == FOURCC_ADTS {
            Mpeg4AudioStreamType::Adts
        } else if fmt_in.original_fourcc == FOURCC_HEAD {
            Mpeg4AudioStreamType::UnknownNonRaw
        } else {
            Mpeg4AudioStreamType::Unknown
        };

        let mut fmt_out = EsFormat {
            category: fmt_in.category,
            codec: VLC_CODEC_MP4A,
            original_fourcc: VlcFourcc::default(),
            profile: -1,
            audio: AudioFormat {
                rate: fmt_in.audio.rate,
                ..AudioFormat::default()
            },
            extra: Vec::new(),
        };

        if !fmt_in.extra.is_empty() {
            let mut s = BitReader::new(&fmt_in.extra);
            if let Ok(asc) = read_audio_specific_config(&mut s, true) {
                fmt_out.audio.rate = asc.samplerate;
                fmt_out.audio.frame_length = asc.frame_length;
                fmt_out.audio.channels = channel_configuration_to_vlc(asc.channel_configuration);
                if fmt_out.profile != -1 {
                    fmt_out.profile = aot_to_aac_profile(asc.object_type);
                }
            }
            fmt_out.extra = fmt_in.extra.clone();
        }

        let initial_rate = if fmt_out.audio.rate != 0 {
            fmt_out.audio.rate
        } else {
            48000
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            state: PacketizerState::NoSync,
            stream_type,
            bytestream: BlockBytestream::new(),
            end_date: VlcDate::new(initial_rate, 1),
            pts: VLC_TICK_INVALID,
            discontinuity: false,
            frame_size: 0,
            channels: 0,
            rate: 0,
            frame_length: 0,
            header_size: 0,
            aac_profile: -1,
            latm_cfg: false,
            latm: Mpeg4StreamMuxConfig::default(),
            warnings: 0,
        })
    }

    /// Returns the detected or configured encapsulation mode.
    pub const fn stream_type(&self) -> Mpeg4AudioStreamType {
        self.stream_type
    }

    /// Returns accumulated warning flags (e.g., `WARN_CRC_UNSUPPORTED`).
    pub const fn warnings(&self) -> u32 {
        self.warnings
    }

    /// Flushes buffered bytestream state and resets timeline tracking.
    ///
    /// Mirrors `Flush` in `modules/packetizer/mpeg4audio.c`.
    pub fn flush(&mut self) {
        self.state = PacketizerState::NoSync;
        self.bytestream.empty();
        self.end_date.set(VLC_TICK_INVALID);
        self.discontinuity = true;
    }

    /// Packetizes a raw/ADTS/LOAS block or drains remaining buffered frames when `block` is `None`.
    ///
    /// Mirrors `Packetize` in `modules/packetizer/mpeg4audio.c`.
    pub fn packetize(&mut self, block: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        if let Some(b) = block.as_ref() {
            if (b.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                if matches!(
                    self.stream_type,
                    Mpeg4AudioStreamType::Adts | Mpeg4AudioStreamType::Loas
                ) {
                    let mut drain_input = None;
                    if let Some(drain) = self.packetize_stream_block(&mut drain_input, false) {
                        return Some(drain);
                    }
                }

                self.flush();

                if (b.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                    *block = None;
                    return None;
                }
            }

            if b.pts == VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
                *block = None;
                return None;
            }
        }

        if let Some(b) = block.as_ref() {
            if self.stream_type == Mpeg4AudioStreamType::Unknown {
                self.stream_type = Mpeg4AudioStreamType::Raw;
                if b.data.len() > 1 {
                    if has_adts_header(&b.data) {
                        self.stream_type = Mpeg4AudioStreamType::Adts;
                    } else if has_loas_header(&b.data) {
                        self.stream_type = Mpeg4AudioStreamType::Loas;
                    }
                }
            }
        }

        let mut out = if self.stream_type == Mpeg4AudioStreamType::Raw {
            self.forward_raw_block(block)
        } else {
            let has_pp = block.is_some();
            self.packetize_stream_block(block, has_pp)
        };

        if let Some(ref mut f) = out {
            if self.discontinuity {
                f.flags |= BLOCK_FLAG_DISCONTINUITY;
                self.discontinuity = false;
            }
        }

        out
    }

    /// Forwards a pre-framed raw AAC block while computing PTS/DTS/length.
    fn forward_raw_block(&mut self, pp_block: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        let mut block = pp_block.take()?;
        let mut diff: VlcTick = 0;

        if block.pts != VLC_TICK_INVALID && block.pts != self.end_date.get() {
            if self.end_date.get() != VLC_TICK_INVALID {
                diff = self.end_date.get().saturating_sub(block.pts).saturating_abs();
            }
            self.end_date.set(block.pts);
        }

        let pts = self.end_date.get();
        block.pts = pts;
        block.dts = pts;

        if self.fmt_out.audio.frame_length != 0 && block.pts != VLC_TICK_INVALID {
            let next = self.end_date.increment(self.fmt_out.audio.frame_length);
            block.length = next.saturating_sub(block.pts);
            if diff > block.length {
                self.discontinuity = true;
            }
        }

        Some(block)
    }

    /// Parses an ADTS header and returns the payload size (`frame_size - header_size`) or `<= 0`.
    fn adts_sync_info(&mut self, buf: &[u8]) -> isize {
        if buf.len() < 7 {
            return 0;
        }
        let b_crc = (buf[1] & 0x01) == 0;
        let i_profile = buf[2] >> 6;
        let i_sample_rate_idx = (buf[2] >> 2) & 0x0f;
        let sample_rate = MPEG4_SAMPLE_RATES[i_sample_rate_idx as usize];
        let mut channels = (((buf[2] & 0x01) << 2) | ((buf[3] >> 6) & 0x03)) as u32;
        if channels == 0 {
            channels = 2;
        }

        let i_frame_size = (((buf[3] & 0x03) as usize) << 11)
            | ((buf[4] as usize) << 3)
            | ((buf[5] >> 5) as usize);
        let raw_blocks_in_frame = buf[6] & 0x03;

        if sample_rate == 0 || i_frame_size == 0 {
            return 0;
        }

        self.rate = sample_rate;
        self.channels = channels;
        self.frame_length = 1024;

        if raw_blocks_in_frame == 0 {
            if b_crc {
                self.warnings |= WARN_CRC_UNSUPPORTED;
            }
        } else {
            return 0;
        }

        if self.fmt_out.extra.is_empty() {
            let b0 = ((i_profile + 1) << 3) | (i_sample_rate_idx >> 1);
            let b1 = ((i_sample_rate_idx & 0x01) << 7) | ((channels as u8) << 3);
            self.fmt_out.extra = vec![b0, b1];
        }

        self.header_size = if b_crc { 9 } else { 7 };
        (i_frame_size as isize) - (self.header_size as isize)
    }

    /// Parses a LOAS/LATM frame in place, extracting the first audio stream payload.
    fn loas_parse(&mut self, buffer: &mut [u8]) -> usize {
        let mut s = BitReader::new(buffer);
        let mut extracted: Vec<u8> = Vec::new();

        if !s.read1() {
            if let Ok(mux) = parse_stream_mux_config(&mut s) {
                if !mux.streams.is_empty() {
                    self.latm = mux;
                    let st = &self.latm.streams[0];
                    let ch = channel_configuration_to_vlc(st.cfg.channel_configuration);
                    if st.cfg.samplerate == 0 || st.cfg.frame_length == 0 || ch == 0 {
                        return 0;
                    }

                    self.channels = ch;
                    self.rate = st.cfg.samplerate;
                    self.frame_length = st.cfg.frame_length;
                    self.aac_profile = aot_to_aac_profile(st.cfg.object_type);

                    if self.fmt_out.extra != st.extra {
                        if !st.extra.is_empty() {
                            self.fmt_out.extra = st.extra.clone();
                            self.latm_cfg = true;
                        } else {
                            self.fmt_out.extra.clear();
                            self.latm_cfg = false;
                        }
                    }
                }
            }
        }

        if !self.latm_cfg {
            if !self.fmt_in.extra.is_empty()
                && self.channels != 0
                && self.rate != 0
                && self.frame_length != 0
            {
                self.latm_cfg = true;
            } else {
                return 0;
            }
        }

        if s.eof() && !buffer.is_empty() {
            return 0;
        }

        let mut payload_sizes = [[0usize; MPEG4_STREAMMUX_MAX_LAYER]; MPEG4_STREAMMUX_MAX_PROGRAM];

        for _sub in 0..=self.latm.num_sub_frames {
            if self.latm.all_streams_same_time_framing {
                for prog in 0..=(self.latm.num_program as usize) {
                    if prog >= MPEG4_STREAMMUX_MAX_PROGRAM {
                        break;
                    }
                    let num_layer = self.latm.num_layer[prog] as usize;
                    for layer in 0..=num_layer {
                        if layer >= MPEG4_STREAMMUX_MAX_LAYER {
                            break;
                        }
                        let st_idx = self.latm.stream_map[prog][layer] as usize;
                        let Some(st) = self.latm.streams.get(st_idx) else {
                            return 0;
                        };
                        payload_sizes[prog][layer] = match st.frame_length_type {
                            0 => {
                                let mut payload_len = 0usize;
                                loop {
                                    let tmp = s.read(8) as usize;
                                    payload_len += tmp;
                                    if tmp != 255 || s.error() {
                                        break;
                                    }
                                }
                                payload_len
                            }
                            1 => (st.frame_length / 8) as usize,
                            3 | 5 | 7 => {
                                s.skip(2);
                                0
                            }
                            _ => 0,
                        };
                    }
                }

                for prog in 0..=(self.latm.num_program as usize) {
                    if prog >= MPEG4_STREAMMUX_MAX_PROGRAM {
                        break;
                    }
                    let num_layer = self.latm.num_layer[prog] as usize;
                    for layer in 0..=num_layer {
                        if prog != 0 || layer != 0 {
                            break;
                        }
                        let len = payload_sizes[prog][layer];
                        if len == 0 {
                            continue;
                        }
                        if len > buffer.len().saturating_sub(extracted.len()) {
                            return 0;
                        }
                        extracted.reserve(len);
                        for _ in 0..len {
                            let b = s.read(8) as u8;
                            if s.error() {
                                return 0;
                            }
                            extracted.push(b);
                        }
                    }
                }
            } else {
                let chunks = s.read(4) as usize;
                for _ in 0..chunks {
                    let stream_idx = s.read(4) as usize;
                    let Some(st) = self.latm.streams.get(stream_idx) else {
                        return 0;
                    };
                    let prog = st.program as usize;
                    let layer = st.layer as usize;
                    if st.frame_length_type == 0 {
                        let mut payload_len = 0usize;
                        loop {
                            let tmp = s.read(8) as usize;
                            payload_len += tmp;
                            if tmp != 255 || s.error() {
                                break;
                            }
                        }
                        if prog < MPEG4_STREAMMUX_MAX_PROGRAM && layer < MPEG4_STREAMMUX_MAX_LAYER {
                            payload_sizes[prog][layer] = payload_len;
                        }
                        s.skip(1); // auEndFlag
                    } else if st.frame_length_type == 1 {
                        if prog < MPEG4_STREAMMUX_MAX_PROGRAM && layer < MPEG4_STREAMMUX_MAX_LAYER {
                            payload_sizes[prog][layer] = (st.frame_length / 8) as usize;
                        }
                    } else if matches!(st.frame_length_type, 3 | 5 | 7) {
                        s.skip(2);
                    }
                }
            }
        }

        s.skip(self.latm.other_data_len_bits as usize);
        s.align();
        let _ = s;

        let accumulated = extracted.len();
        buffer[..accumulated].copy_from_slice(&extracted);
        accumulated
    }

    fn setup_output(&mut self, out: &mut VlcFrame) {
        if self.fmt_out.audio.rate != self.rate && self.rate > 0 {
            self.end_date.change(self.rate, 1);
        }

        self.fmt_out.audio.rate = self.rate;
        self.fmt_out.audio.channels = self.channels;
        self.fmt_out.audio.bytes_per_frame = self.frame_size.max(0) as u32;
        self.fmt_out.audio.frame_length = self.frame_length;
        self.fmt_out.profile = self.aac_profile;

        let pts = self.end_date.get();
        out.pts = pts;
        out.dts = pts;
        out.length = self
            .end_date
            .increment(self.frame_length)
            .saturating_sub(pts);
    }

    /// ADTS/LOAS stream packetizer state machine (`PacketizeStreamBlock`).
    fn packetize_stream_block(
        &mut self,
        pp_block: &mut Option<VlcFrame>,
        has_pp: bool,
    ) -> Option<VlcFrame> {
        let mut header = [0u8; ADTS_HEADER_SIZE + LOAS_HEADER_SIZE];
        let had_input = pp_block.is_some();

        if let Some(blk) = pp_block.take() {
            self.bytestream.push(blk);
        }

        loop {
            match self.state {
                PacketizerState::NoSync => {
                    while self.bytestream.peek_bytes(&mut header[..2]) {
                        if (self.stream_type == Mpeg4AudioStreamType::Adts
                            || self.stream_type == Mpeg4AudioStreamType::UnknownNonRaw)
                            && has_adts_header(&header[..2])
                        {
                            self.state = PacketizerState::Sync;
                            self.stream_type = Mpeg4AudioStreamType::Adts;
                            break;
                        } else if (self.stream_type == Mpeg4AudioStreamType::Loas
                            || self.stream_type == Mpeg4AudioStreamType::UnknownNonRaw)
                            && has_loas_header(&header[..2])
                        {
                            self.state = PacketizerState::Sync;
                            self.stream_type = Mpeg4AudioStreamType::Loas;
                            break;
                        }
                        self.bytestream.skip_byte();
                    }

                    if self.state != PacketizerState::Sync {
                        self.bytestream.flush();
                        return None;
                    }
                    // fallthrough to Sync
                    self.pts = self.bytestream.front_pts();
                    if self.pts != VLC_TICK_INVALID && self.pts != self.end_date.get() {
                        self.end_date.set(self.pts);
                    }
                    self.state = PacketizerState::Header;
                }
                PacketizerState::Sync => {
                    self.pts = self.bytestream.front_pts();
                    if self.pts != VLC_TICK_INVALID && self.pts != self.end_date.get() {
                        self.end_date.set(self.pts);
                    }
                    self.state = PacketizerState::Header;
                }
                PacketizerState::Header => {
                    if self.stream_type == Mpeg4AudioStreamType::Adts {
                        if !self.bytestream.peek_bytes(&mut header[..ADTS_HEADER_SIZE]) {
                            return None;
                        }
                        self.frame_size = self.adts_sync_info(&header[..ADTS_HEADER_SIZE]);
                    } else {
                        debug_assert_eq!(self.stream_type, Mpeg4AudioStreamType::Loas);
                        if !self.bytestream.peek_bytes(&mut header[..LOAS_HEADER_SIZE]) {
                            return None;
                        }
                        if let Some((fs, hs)) = loas_sync_info(&header[..LOAS_HEADER_SIZE]) {
                            self.frame_size = fs as isize;
                            self.header_size = hs;
                        } else {
                            self.frame_size = 0;
                        }
                    }

                    if self.frame_size <= 0 {
                        self.bytestream.skip_byte();
                        self.state = PacketizerState::NoSync;
                        continue;
                    }

                    self.state = PacketizerState::NextSync;
                }
                PacketizerState::NextSync => {
                    if self.bytestream.is_empty() {
                        self.state = PacketizerState::NoSync;
                        self.bytestream.flush();
                        return None;
                    }

                    let next_off = (self.frame_size as usize) + self.header_size;
                    if !self.bytestream.peek_offset_bytes(next_off, &mut header[..2]) {
                        if !had_input {
                            self.state = PacketizerState::SendData;
                            continue;
                        }
                        return None;
                    }

                    let mismatch = (self.stream_type == Mpeg4AudioStreamType::Adts
                        && !has_adts_header(&header[..2]))
                        || (self.stream_type == Mpeg4AudioStreamType::Loas
                            && !has_loas_header(&header[..2]));

                    if mismatch {
                        if self.bytestream.peek_offset_bytes(next_off, &mut header[..3])
                            && header[0] == 0x00
                            && ((self.stream_type == Mpeg4AudioStreamType::Adts
                                && has_adts_header(&header[1..3]))
                                || (self.stream_type == Mpeg4AudioStreamType::Loas
                                    && !has_loas_header(&header[1..3])))
                        {
                            self.state = PacketizerState::SendData;
                        } else {
                            self.state = PacketizerState::NoSync;
                            self.bytestream.skip_byte();
                        }
                        continue;
                    }

                    self.state = PacketizerState::SendData;
                }
                PacketizerState::GetData => {
                    let needed = (self.frame_size as usize) + self.header_size;
                    if !self.bytestream.wait_bytes(needed) {
                        return None;
                    }
                    self.state = PacketizerState::SendData;
                }
                PacketizerState::SendData => {
                    let frame_size = self.frame_size.max(0) as usize;
                    if self.bytestream.remaining() < self.header_size + frame_size {
                        return None;
                    }

                    let mut out_buf = vec![0u8; frame_size];
                    self.bytestream.skip_bytes(self.header_size);
                    self.bytestream.get_bytes(Some(&mut out_buf), frame_size);

                    if self.stream_type != Mpeg4AudioStreamType::Adts {
                        debug_assert_eq!(self.stream_type, Mpeg4AudioStreamType::Loas);
                        let parsed_len = self.loas_parse(&mut out_buf);
                        if parsed_len == 0 {
                            self.state = PacketizerState::NoSync;
                            continue;
                        }
                        out_buf.truncate(parsed_len);
                    }

                    let mut out = VlcFrame::new(out_buf);
                    self.setup_output(&mut out);

                    if self.pts == self.bytestream.front_pts() {
                        self.pts = VLC_TICK_INVALID;
                        self.bytestream.clear_front_pts();
                    }

                    if has_pp {
                        *pp_block = self.bytestream.pop();
                    }

                    self.state = PacketizerState::NoSync;
                    return Some(out);
                }
                PacketizerState::CustomFirst => {
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_adts_frame(sample_rate_idx: u8, channels: u8, payload: &[u8]) -> Vec<u8> {
        let total_len = 7 + payload.len();
        let profile = 1u8; // AAC-LC (object_type 2 - 1)
        let mut out = Vec::with_capacity(total_len);
        out.push(0xff);
        out.push(0xf1); // MPEG-4, no CRC
        out.push((profile << 6) | ((sample_rate_idx & 0x0f) << 2) | ((channels >> 2) & 0x01));
        out.push(((channels & 0x03) << 6) | (((total_len >> 11) & 0x03) as u8));
        out.push(((total_len >> 3) & 0xff) as u8);
        out.push((((total_len & 0x07) << 5) | 0x1f) as u8);
        out.push(0xfc); // 1 raw data block (raw_blocks_in_frame = 0)
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn channel_config_and_aot_profile_mapping() {
        assert_eq!(channel_configuration_to_vlc(0), 0);
        assert_eq!(channel_configuration_to_vlc(1), 1);
        assert_eq!(channel_configuration_to_vlc(2), 2);
        assert_eq!(channel_configuration_to_vlc(6), 6);
        assert_eq!(channel_configuration_to_vlc(7), 8);
        assert_eq!(channel_configuration_to_vlc(11), 7);
        assert_eq!(channel_configuration_to_vlc(13), 24);
        assert_eq!(channel_configuration_to_vlc(15), 0);

        assert_eq!(aot_to_aac_profile(Mpeg4AudioObjectType::AacMain), AAC_PROFILE_MAIN);
        assert_eq!(aot_to_aac_profile(Mpeg4AudioObjectType::AacLc), AAC_PROFILE_LC);
        assert_eq!(aot_to_aac_profile(Mpeg4AudioObjectType::AacSbr), AAC_PROFILE_HE);
        assert_eq!(aot_to_aac_profile(Mpeg4AudioObjectType::AacPs), AAC_PROFILE_HE_V2);
        assert_eq!(aot_to_aac_profile(Mpeg4AudioObjectType::ErAacEld), AAC_PROFILE_ELD);
        assert_eq!(aot_to_aac_profile(Mpeg4AudioObjectType::Celp), -1);
    }

    #[test]
    fn audio_specific_config_and_raw_forwarding() {
        // AAC-LC (2), 48000 Hz (idx 3), stereo (2), 1024 samples -> 0x11, 0x90
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VLC_CODEC_MP4A;
        fmt_in.extra = vec![0x11, 0x90];

        let mut pkt = Mpeg4AudioPacketizer::open(fmt_in).expect("open raw mp4a");
        assert_eq!(pkt.fmt_out.audio.rate, 48000);
        assert_eq!(pkt.fmt_out.audio.channels, 2);
        assert_eq!(pkt.fmt_out.audio.frame_length, 1024);

        let mut raw = VlcFrame::new(vec![0x21, 0x10, 0x05]);
        raw.pts = vlc_tick_from_ms(100);
        let mut input = Some(raw);
        let out = pkt.packetize(&mut input).expect("raw frame forwarded");
        assert!(input.is_none());
        assert_eq!(pkt.stream_type(), Mpeg4AudioStreamType::Raw);
        assert_eq!(out.pts, vlc_tick_from_ms(100));
        assert_eq!(out.length, 21333);
    }

    #[test]
    fn adts_packetizes_two_frames_and_synthesizes_asc() {
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VLC_CODEC_MP4A;
        fmt_in.original_fourcc = FOURCC_ADTS;
        let mut pkt = Mpeg4AudioPacketizer::open(fmt_in).expect("open adts");

        // 44100 Hz (index 4), 2 channels
        let f1 = build_adts_frame(4, 2, &[0xaa, 0xbb, 0xcc]);
        let f2 = build_adts_frame(4, 2, &[0x11, 0x22, 0x33, 0x44]);
        let mut combined = Vec::new();
        combined.extend_from_slice(&f1);
        combined.extend_from_slice(&f2);

        let mut block = VlcFrame::new(combined);
        block.pts = vlc_tick_from_sec(1);
        let mut input = Some(block);

        let out1 = pkt.packetize(&mut input).expect("first ADTS frame");
        assert_eq!(out1.data, &[0xaa, 0xbb, 0xcc]);
        assert_eq!(out1.pts, vlc_tick_from_sec(1));
        assert_eq!(pkt.fmt_out.audio.rate, 44100);
        assert_eq!(pkt.fmt_out.audio.channels, 2);
        assert_eq!(pkt.fmt_out.extra, vec![0x12, 0x10]);

        // Feed remaining slice back in, then drain
        assert!(input.is_some());
        assert!(pkt.packetize(&mut input).is_none());
        let mut drain = None;
        let out2 = pkt.packetize(&mut drain).expect("drained second ADTS frame");
        assert_eq!(out2.data, &[0x11, 0x22, 0x33, 0x44]);
        assert!(out2.pts > out1.pts);
    }

    #[test]
    fn loas_latm_parses_stream_mux_config_and_extracts_payload() {
        // Construct an 11-byte LATM AudioMuxElement:
        // useSameStreamMux=0 (1b), audioMuxVersion=0 (1b),
        // allStreamsSameTimeFraming=1 (1b), numSubFrames=0 (6b),
        // numProgram=0 (4b), numLayer=0 (3b) -> 16 bits = 0x20, 0x00
        // ASC: AAC-LC (2, 5b), 48kHz (3, 4b), 2ch (2, 4b), GA(0,0,0, 3b) -> 0x11, 0x90
        // frameLengthType=0 (3b), fullness=0xff (8b), otherData=0 (1b), crc=0 (1b) -> 13b
        // payloadLen=4 (8b)
        // payload: 0xde, 0xad, 0xbe, 0xef (32b)
        // Total = 16 + 16 + 13 + 8 + 32 = 85 bits -> 11 bytes.
        let mut latm_bits: Vec<u8> = Vec::new();
        let mut acc: u64 = 0;
        let mut nbits: u8 = 0;
        let mut push_bits = |val: u32, count: u8| {
            acc = (acc << count) | (val as u64 & ((1u64 << count) - 1));
            nbits += count;
            while nbits >= 8 {
                nbits -= 8;
                latm_bits.push(((acc >> nbits) & 0xff) as u8);
            }
        };

        push_bits(0, 1); // useSameStreamMux
        push_bits(0, 1); // audioMuxVersion
        push_bits(1, 1); // allStreamsSameTimeFraming
        push_bits(0, 6); // numSubFrames
        push_bits(0, 4); // numProgram
        push_bits(0, 3); // numLayer
        push_bits(2, 5); // AOT = AAC-LC
        push_bits(3, 4); // 48000 Hz
        push_bits(2, 4); // 2 channels
        push_bits(0, 3); // GA config (1024, 0, 0)
        push_bits(0, 3); // frameLengthType = 0
        push_bits(0xff, 8); // latmBufferFullness
        push_bits(0, 1); // otherDataPresent
        push_bits(0, 1); // crcCheckPresent
        push_bits(4, 8); // payload length = 4
        push_bits(0xde, 8);
        push_bits(0xad, 8);
        push_bits(0xbe, 8);
        push_bits(0xef, 8);
        if nbits > 0 {
            latm_bits.push(((acc << (8 - nbits)) & 0xff) as u8);
        }

        let len = latm_bits.len();
        let mut loas = vec![0x56, 0xe0 | ((len >> 8) as u8 & 0x1f), (len & 0xff) as u8];
        loas.extend_from_slice(&latm_bits);

        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VLC_CODEC_MP4A;
        fmt_in.original_fourcc = FOURCC_LATM;
        let mut pkt = Mpeg4AudioPacketizer::open(fmt_in).expect("open loas");

        let mut blk = VlcFrame::new(loas);
        blk.pts = VLC_TICK_0 + 50_000;
        let mut input = Some(blk);
        // Needs next sync or drain
        assert!(pkt.packetize(&mut input).is_none());
        let mut drain = None;
        let out = pkt.packetize(&mut drain).expect("drained LOAS frame");
        assert_eq!(out.data, &[0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(pkt.fmt_out.audio.rate, 48000);
        assert_eq!(pkt.fmt_out.audio.channels, 2);
        assert_eq!(pkt.fmt_out.profile, AAC_PROFILE_LC);
        assert_eq!(pkt.fmt_out.extra, vec![0x11, 0x90]);
    }
}
