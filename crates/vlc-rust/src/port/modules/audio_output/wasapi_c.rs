//! Pure-Rust port of `videolan/vlc` `modules/audio_output/wasapi.c`.
//!
//! Windows Audio Session API (WASAPI) output stream plugin for VLC.
//!
//! Provenance:
//! - Upstream file: `modules/audio_output/wasapi.c` (Copyright (C) 2012 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::fmt;

// ---------------------------------------------------------------------------
// Constants, FourCCs, and Windows Audio / GUID definitions
// ---------------------------------------------------------------------------

/// Delay between periodic timing reports (`TIMING_REPORT_DELAY`).
pub const TIMING_REPORT_DELAY: VlcTick = vlc_tick_from_ms(1000);

/// Maximum VLC audio preparation time (`AOUT_MAX_PREPARE_TIME`, 2 seconds).
pub const AOUT_MAX_PREPARE_TIME: VlcTick = vlc_tick_from_sec(2);

/// Maximum channel count supported by VLC channel tables (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// Microsoft 100-nanosecond tick frequency (`10_000_000` Hz).
pub const MSFTIME_FREQ: i64 = 10_000_000;

const _: () = assert!((MSFTIME_FREQ % CLOCK_FREQ) == 0);

/// 100-nanosecond Windows reference time (`REFERENCE_TIME` / `msftime_t`).
pub type MsfTime = i64;

/// Converts `MsfTime` (100ns units) to `VlcTick` (microseconds).
pub const fn vlc_tick_from_msftime(t: MsfTime) -> VlcTick {
    t / (MSFTIME_FREQ / CLOCK_FREQ)
}

/// Converts `VlcTick` (microseconds) to `MsfTime` (100ns units).
pub const fn msftime_from_vlc_tick(t: VlcTick) -> MsfTime {
    t.saturating_mul(MSFTIME_FREQ / CLOCK_FREQ)
}

/// Converts milliseconds to `MsfTime` (100ns units).
pub const fn msftime_from_ms(ms: i64) -> MsfTime {
    ms.saturating_mul(MSFTIME_FREQ / 1_000)
}

/// Converts `num / den` seconds to `VlcTick` without intermediate overflow.
pub const fn vlc_tick_from_frac(num: i64, den: i64) -> VlcTick {
    if den == 0 {
        return VLC_TICK_INVALID;
    }
    let quot = num / den;
    let rem = num % den;
    quot.saturating_mul(CLOCK_FREQ)
        .saturating_add((rem.saturating_mul(CLOCK_FREQ)) / den)
}

/// Converts a sample count at `rate` Hz to `VlcTick`.
pub const fn vlc_tick_from_samples(samples: u64, rate: u32) -> VlcTick {
    if rate == 0 {
        return VLC_TICK_INVALID;
    }
    vlc_tick_from_frac(samples as i64, rate as i64)
}

/// VLC audio codec FourCC constants referenced by `wasapi.c`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"trhd");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");

/// VLC physical channel bitmasks (`vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x1;
pub const AOUT_CHAN_LEFT: u32 = 0x2;
pub const AOUT_CHAN_RIGHT: u32 = 0x4;
pub const AOUT_CHAN_REARCENTER: u32 = 0x10;
pub const AOUT_CHAN_REARLEFT: u32 = 0x20;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x40;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Standard VLC channel order (`pi_vlc_chan_order_wg4`).
pub const VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX] = [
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

/// Windows Wave / WASAPI channel order (`vlc_wave_channel_order`).
pub const VLC_WAVE_CHANNEL_ORDER: [u32; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
];

/// Windows WAVE format tags (`mmreg.h`).
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
pub const WAVE_FORMAT_DTS: u16 = 0x0008;
pub const WAVE_FORMAT_DOLBY_AC3_SPDIF: u16 = 0x0092;
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// Windows speaker mask bits (`ksmedia.h`).
pub const SPEAKER_FRONT_LEFT: u32 = 0x0000_0001;
pub const SPEAKER_FRONT_RIGHT: u32 = 0x0000_0002;
pub const SPEAKER_FRONT_CENTER: u32 = 0x0000_0004;
pub const SPEAKER_LOW_FREQUENCY: u32 = 0x0000_0008;
pub const SPEAKER_BACK_LEFT: u32 = 0x0000_0010;
pub const SPEAKER_BACK_RIGHT: u32 = 0x0000_0020;
pub const SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x0000_0040;
pub const SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x0000_0080;
pub const SPEAKER_BACK_CENTER: u32 = 0x0000_0100;
pub const SPEAKER_SIDE_LEFT: u32 = 0x0000_0200;
pub const SPEAKER_SIDE_RIGHT: u32 = 0x0000_0400;

pub const KSAUDIO_SPEAKER_5POINT1: u32 = SPEAKER_FRONT_LEFT
    | SPEAKER_FRONT_RIGHT
    | SPEAKER_FRONT_CENTER
    | SPEAKER_LOW_FREQUENCY
    | SPEAKER_BACK_LEFT
    | SPEAKER_BACK_RIGHT;

pub const KSAUDIO_SPEAKER_7POINT1: u32 = KSAUDIO_SPEAKER_5POINT1
    | SPEAKER_FRONT_LEFT_OF_CENTER
    | SPEAKER_FRONT_RIGHT_OF_CENTER;

/// WASAPI stream initialization flags (`audioclient.h`).
pub const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 0x0004_0000;

/// Common COM / WASAPI `HRESULT` codes.
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct HResult(pub i32);

impl HResult {
    pub const S_OK: Self = Self(0);
    pub const S_FALSE: Self = Self(1);
    pub const E_FAIL: Self = Self(0x8000_4005u32 as i32);
    pub const E_INVALIDARG: Self = Self(0x8007_0057u32 as i32);
    pub const E_OUTOFMEMORY: Self = Self(0x8007_000Eu32 as i32);
    pub const AUDCLNT_E_UNSUPPORTED_FORMAT: Self = Self(0x8889_0008u32 as i32);

    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    pub const fn as_u32(self) -> u32 {
        self.0 as u32
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult(0x{:08X})", self.0 as u32)
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08X}", self.0 as u32)
    }
}

/// Windows COM `GUID`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

impl fmt::Debug for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

pub const KSDATAFORMAT_SUBTYPE_PCM: Guid = Guid::new(
    0x0000_0001,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

pub const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid = Guid::new(
    0x0000_0003,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

/// `00000092-0000-0010-8000-00aa00389b71`
pub const KSDATAFORMAT_SUBTYPE_IEC61937_DOLBY_DIGITAL: Guid = Guid::new(
    WAVE_FORMAT_DOLBY_AC3_SPDIF as u32,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

/// `00000008-0000-0010-8000-00aa00389b71`
pub const KSDATAFORMAT_SUBTYPE_IEC61937_DTS: Guid = Guid::new(
    WAVE_FORMAT_DTS as u32,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

/// `0000000b-0cea-0010-8000-00aa00389b71`
pub const KSDATAFORMAT_SUBTYPE_IEC61937_DTS_HD: Guid = Guid::new(
    0x000b,
    0x0cea,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

/// `0000000a-0cea-0010-8000-00aa00389b71`
pub const KSDATAFORMAT_SUBTYPE_IEC61937_DOLBY_DIGITAL_PLUS: Guid = Guid::new(
    0x000a,
    0x0cea,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

/// `0000000c-0cea-0010-8000-00aa00389b71`
pub const KSDATAFORMAT_SUBTYPE_IEC61937_DOLBY_MLP: Guid = Guid::new(
    0x000c,
    0x0cea,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

// ---------------------------------------------------------------------------
// Module Metadata Constants
// ---------------------------------------------------------------------------

pub const WASAPI_MODULE_SHORTNAME: &str = "WASAPI";
pub const WASAPI_MODULE_DESCRIPTION: &str = "Windows Audio Session API output";
pub const WASAPI_MODULE_CAPABILITY: &str = "aout stream";
pub const WASAPI_MODULE_SCORE: i32 = 50;
pub const WASAPI_EXCLUSIVE_OPTION: &str = "wasapi-exclusive";
pub const WASAPI_EXCLUSIVE_TEXT: &str = "Use exclusive mode";
pub const WASAPI_EXCLUSIVE_LONGTEXT: &str = "VLC will have a direct connection of the audio endpoint device. \
This mode can be used to reduce the audio latency or \
to assure that the audio stream won't be modified by the OS. \
This mode is more likely to fail if the soundcard format is not \
handled by VLC.";

// ---------------------------------------------------------------------------
// QPC Clock Helper (GetQPC / GetQPC_100ns / InitFreq)
// ---------------------------------------------------------------------------

/// Mode selected by `InitFreq` depending on whether the hardware counter runs at 10 MHz.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QpcMode {
    /// Hardware counter runs at 10 MHz (`GetQPC_100ns`).
    Direct100Ns,
    /// Arbitrary counter frequency converted via `quot * 10^7 + (rem * 10^7) / freq` (`GetQPC`).
    Scaled { freq: i64 },
}

impl QpcMode {
    /// Initializes QPC scaling mode from a `QueryPerformanceFrequency` value.
    pub fn from_frequency(freq: i64) -> Option<Self> {
        if freq <= 0 {
            None
        } else if freq == MSFTIME_FREQ {
            Some(Self::Direct100Ns)
        } else {
            Some(Self::Scaled { freq })
        }
    }

    /// Converts a raw performance counter tick into 100-nanosecond `MsfTime`.
    pub fn to_msftime(self, counter: i64) -> MsfTime {
        match self {
            Self::Direct100Ns => counter,
            Self::Scaled { freq } => {
                let quot = counter / freq;
                let rem = counter % freq;
                quot.saturating_mul(MSFTIME_FREQ)
                    .saturating_add((rem.saturating_mul(MSFTIME_FREQ)) / freq)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// WAVEFORMAT Structures & Audio Sample Format
// ---------------------------------------------------------------------------

/// Size in bytes of C `WAVEFORMATEX`.
pub const SIZEOF_WAVEFORMATEX: usize = 18;
/// Size in bytes of C `WAVEFORMATEXTENSIBLE`.
pub const SIZEOF_WAVEFORMATEXTENSIBLE: usize = 40;
/// Size in bytes of C `WAVEFORMATEXTENSIBLE_IEC61937`.
pub const SIZEOF_WAVEFORMATEXTENSIBLE_IEC61937: usize = 52;

/// Pure-Rust representation of `WAVEFORMATEX`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

/// Pure-Rust representation of `WAVEFORMATEXTENSIBLE`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WaveFormatExtensible {
    pub format: WaveFormatEx,
    pub w_valid_bits_per_sample: u16,
    pub dw_channel_mask: u32,
    pub sub_format: Guid,
}

/// Pure-Rust representation of `WAVEFORMATEXTENSIBLE_IEC61937`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WaveFormatExtensibleIec61937 {
    pub format_ext: WaveFormatExtensible,
    pub dw_encoded_samples_per_sec: u32,
    pub dw_encoded_channel_count: u32,
    pub dw_average_bytes_per_sec: u32,
}

/// Channel layout mode (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Pure-Rust representation of VLC `audio_sample_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u16,
    pub channel_type: AudioChannelType,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
            bytes_per_frame: 8,
            frame_length: 1,
            bits_per_sample: 32,
            channel_type: AudioChannelType::Bitmap,
        }
    }
}

impl AudioSampleFormat {
    /// Mirrors `AOUT_FMT_SPDIF`.
    pub fn is_spdif(&self) -> bool {
        matches!(
            self.format,
            VLC_CODEC_SPDIFL | VLC_CODEC_SPDIFB | VLC_CODEC_A52 | VLC_CODEC_DTS
        )
    }

    /// Mirrors `AOUT_FMT_HDMI`.
    pub fn is_hdmi(&self) -> bool {
        matches!(
            self.format,
            VLC_CODEC_DTSHD | VLC_CODEC_EAC3 | VLC_CODEC_TRUEHD | VLC_CODEC_MLP
        )
    }

    /// Mirrors `AOUT_FMT_LINEAR`.
    pub fn is_linear(&self) -> bool {
        matches!(
            self.format,
            VLC_CODEC_U8 | VLC_CODEC_S16N | VLC_CODEC_S32N | VLC_CODEC_FL32 | VLC_CODEC_FL64
        )
    }

    /// Mirrors `aout_FormatPrepare`: computes `channels`, `bits_per_sample`,
    /// `bytes_per_frame`, and `frame_length` for linear PCM formats.
    pub fn prepare(&mut self) {
        let bits = match self.format {
            VLC_CODEC_U8 => 8,
            VLC_CODEC_S16N => 16,
            VLC_CODEC_S32N | VLC_CODEC_FL32 => 32,
            VLC_CODEC_FL64 => 64,
            _ => self.bits_per_sample,
        };
        let chan_count = if self.physical_channels != 0 {
            self.physical_channels.count_ones() as u16
        } else {
            self.channels
        };
        self.channels = chan_count;
        self.bits_per_sample = bits;
        self.frame_length = 1;
        self.bytes_per_frame = (bits as u32 / 8) * (chan_count as u32);
    }
}

// ---------------------------------------------------------------------------
// Channel Mask Mapping & Reordering (`windows_audio_commons.h` helpers)
// ---------------------------------------------------------------------------

const SPEAKER_MAPPINGS: &[(u32, u32)] = &[
    (AOUT_CHAN_LEFT, SPEAKER_FRONT_LEFT),
    (AOUT_CHAN_RIGHT, SPEAKER_FRONT_RIGHT),
    (AOUT_CHAN_CENTER, SPEAKER_FRONT_CENTER),
    (AOUT_CHAN_LFE, SPEAKER_LOW_FREQUENCY),
    (AOUT_CHAN_REARLEFT, SPEAKER_BACK_LEFT),
    (AOUT_CHAN_REARRIGHT, SPEAKER_BACK_RIGHT),
    (AOUT_CHAN_REARCENTER, SPEAKER_BACK_CENTER),
    (AOUT_CHAN_MIDDLELEFT, SPEAKER_SIDE_LEFT),
    (AOUT_CHAN_MIDDLERIGHT, SPEAKER_SIDE_RIGHT),
];

/// Converts VLC physical channel mask to Windows `dwChannelMask` (`VLCToWindowsSpeakers`).
pub fn vlc_to_windows_speakers(physical_channels: u32) -> u32 {
    let mut mask = 0u32;
    for &(vlc_bit, win_bit) in SPEAKER_MAPPINGS {
        if (physical_channels & vlc_bit) != 0 {
            mask |= win_bit;
        }
    }
    mask
}

/// Converts Windows `dwChannelMask` to VLC physical channel mask (`windowsSpeakersToVLC`).
pub fn windows_speakers_to_vlc(speaker_mask: u32) -> u32 {
    let mut chans = 0u32;
    for &(vlc_bit, win_bit) in SPEAKER_MAPPINGS {
        if (speaker_mask & win_bit) != 0 {
            chans |= vlc_bit;
        }
    }
    chans
}

/// Mirrors `aout_CheckChannelReorder`: computes the channel permutation table
/// from `VLC_CHAN_ORDER_WG4` to `VLC_WAVE_CHANNEL_ORDER` for the given bitmask.
/// Returns `0` if no reordering is needed, or the channel count otherwise.
pub fn aout_check_channel_reorder(
    chans_out: &[u32; AOUT_CHAN_MAX],
    mask: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let mut in_channels = [0u32; AOUT_CHAN_MAX];
    let mut out_channels = [0u32; AOUT_CHAN_MAX];
    let mut nb_in = 0usize;
    let mut nb_out = 0usize;

    for &c in &VLC_CHAN_ORDER_WG4 {
        if (mask & c) != 0 {
            in_channels[nb_in] = c;
            nb_in += 1;
        }
    }
    for &c in chans_out {
        if (mask & c) != 0 {
            out_channels[nb_out] = c;
            nb_out += 1;
        }
    }

    if nb_in == 0 || nb_in != nb_out {
        return 0;
    }

    let mut needs_reorder = false;
    for i in 0..nb_in {
        let mut found = false;
        for (j, &out_c) in out_channels[..nb_out].iter().enumerate() {
            if in_channels[i] == out_c {
                table[i] = j as u8;
                if i != j {
                    needs_reorder = true;
                }
                found = true;
                break;
            }
        }
        if !found {
            return 0;
        }
    }

    if needs_reorder {
        nb_in as u8
    } else {
        0
    }
}

/// Mirrors `aout_ChannelReorder`: reorders interleaved PCM samples in-place.
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    table: &[u8; AOUT_CHAN_MAX],
    format: VlcFourcc,
) {
    let ch = channels as usize;
    if ch == 0 || ch > AOUT_CHAN_MAX {
        return;
    }
    let sample_size = match format {
        VLC_CODEC_U8 => 1,
        VLC_CODEC_S16N => 2,
        VLC_CODEC_S32N | VLC_CODEC_FL32 => 4,
        VLC_CODEC_FL64 => 8,
        _ => return,
    };
    let frame_size = ch * sample_size;
    if frame_size == 0 {
        return;
    }

    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];
    for frame in buf.chunks_exact_mut(frame_size) {
        tmp[..frame_size].copy_from_slice(frame);
        for (src_idx, &dst_idx) in table[..ch].iter().enumerate() {
            let dst = dst_idx as usize;
            if dst < ch {
                let s_off = src_idx * sample_size;
                let d_off = dst * sample_size;
                frame[d_off..d_off + sample_size]
                    .copy_from_slice(&tmp[s_off..s_off + sample_size]);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Format Conversion Functions (vlc_HdmiToWave, vlc_SpdifToWave, etc.)
// ---------------------------------------------------------------------------

/// Configures `WaveFormatExtensibleIec61937` for HDMI bitstreaming (`vlc_HdmiToWave`).
pub fn vlc_hdmi_to_wave(
    wf_iec61937: &mut WaveFormatExtensibleIec61937,
    audio: &mut AudioSampleFormat,
) -> VlcResult<()> {
    let wf = &mut wf_iec61937.format_ext;
    match audio.format {
        VLC_CODEC_DTSHD => {
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEC61937_DTS_HD;
            wf.format.n_channels = 8;
            wf.dw_channel_mask = KSAUDIO_SPEAKER_7POINT1;
            audio.rate = 768_000;
        }
        VLC_CODEC_EAC3 => {
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEC61937_DOLBY_DIGITAL_PLUS;
            wf.format.n_channels = 2;
            wf.dw_channel_mask = KSAUDIO_SPEAKER_5POINT1;
        }
        VLC_CODEC_TRUEHD | VLC_CODEC_MLP => {
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEC61937_DOLBY_MLP;
            wf.format.n_channels = 8;
            wf.dw_channel_mask = KSAUDIO_SPEAKER_7POINT1;
            audio.rate = 768_000;
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported HDMI codec {other}"
            )));
        }
    }

    wf.format.w_format_tag = WAVE_FORMAT_EXTENSIBLE;
    wf.format.n_samples_per_sec = 192_000;
    wf.format.w_bits_per_sample = 16;
    wf.format.n_block_align = (wf.format.w_bits_per_sample / 8) * wf.format.n_channels;
    wf.format.n_avg_bytes_per_sec =
        wf.format.n_samples_per_sec * (wf.format.n_block_align as u32);
    wf.format.cb_size = (SIZEOF_WAVEFORMATEXTENSIBLE_IEC61937 - SIZEOF_WAVEFORMATEX) as u16;
    wf.w_valid_bits_per_sample = wf.format.w_bits_per_sample;

    wf_iec61937.dw_encoded_samples_per_sec = audio.rate;
    wf_iec61937.dw_encoded_channel_count = audio.channels as u32;
    wf_iec61937.dw_average_bytes_per_sec = 0;

    audio.format = VLC_CODEC_SPDIFL;
    audio.bytes_per_frame = wf.format.n_block_align as u32;
    audio.frame_length = 1;
    Ok(())
}

/// Configures `WaveFormatExtensible` for S/PDIF bitstreaming (`vlc_SpdifToWave`).
pub fn vlc_spdif_to_wave(
    wf: &mut WaveFormatExtensible,
    audio: &mut AudioSampleFormat,
) -> VlcResult<()> {
    match audio.format {
        VLC_CODEC_DTS => {
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEC61937_DTS;
        }
        VLC_CODEC_SPDIFL | VLC_CODEC_SPDIFB | VLC_CODEC_A52 => {
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEC61937_DOLBY_DIGITAL;
        }
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported S/PDIF codec {other}"
            )));
        }
    }

    wf.format.w_format_tag = WAVE_FORMAT_EXTENSIBLE;
    wf.format.n_channels = 2; // To prevent channel re-ordering
    wf.format.n_samples_per_sec = audio.rate;
    wf.format.w_bits_per_sample = 16;
    wf.format.n_block_align = 4;
    wf.format.n_avg_bytes_per_sec =
        wf.format.n_samples_per_sec * (wf.format.n_block_align as u32);
    wf.format.cb_size = (SIZEOF_WAVEFORMATEXTENSIBLE - SIZEOF_WAVEFORMATEX) as u16;
    wf.w_valid_bits_per_sample = wf.format.w_bits_per_sample;
    wf.dw_channel_mask = SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT;

    audio.format = VLC_CODEC_SPDIFL;
    audio.bytes_per_frame = wf.format.n_block_align as u32;
    audio.frame_length = 1;
    Ok(())
}

/// Configures `WaveFormatExtensible` from a linear PCM `AudioSampleFormat` (`vlc_ToWave`).
pub fn vlc_to_wave(wf: &mut WaveFormatExtensible, audio: &mut AudioSampleFormat) {
    match audio.format {
        VLC_CODEC_FL64 => {
            audio.format = VLC_CODEC_FL32;
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
        }
        VLC_CODEC_FL32 => {
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
        }
        VLC_CODEC_U8 => {
            audio.format = VLC_CODEC_S16N;
            wf.sub_format = KSDATAFORMAT_SUBTYPE_PCM;
        }
        VLC_CODEC_S16N => {
            wf.sub_format = KSDATAFORMAT_SUBTYPE_PCM;
        }
        _ => {
            audio.format = VLC_CODEC_FL32;
            wf.sub_format = KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
        }
    }
    audio.prepare();

    wf.format.w_format_tag = WAVE_FORMAT_EXTENSIBLE;
    wf.format.n_channels = audio.channels;
    wf.format.n_samples_per_sec = audio.rate;
    wf.format.n_avg_bytes_per_sec = audio.bytes_per_frame * audio.rate;
    wf.format.n_block_align = audio.bytes_per_frame as u16;
    wf.format.w_bits_per_sample = audio.bits_per_sample;
    wf.format.cb_size = (SIZEOF_WAVEFORMATEXTENSIBLE - SIZEOF_WAVEFORMATEX) as u16;
    wf.w_valid_bits_per_sample = audio.bits_per_sample;
    wf.dw_channel_mask = vlc_to_windows_speakers(audio.physical_channels);
}

/// Formats diagnostic lines for a `WaveFormatExtensible` (`LogWaveFormat`).
pub fn format_wave_log_lines(wfe: &WaveFormatExtensible) -> Vec<String> {
    let wf = &wfe.format;
    let mut lines = vec![
        format!("nChannels {}", wf.n_channels),
        format!("wBitsPerSample {}", wf.w_bits_per_sample),
        format!("nAvgBytesPerSec {}", wf.n_avg_bytes_per_sec),
        format!("nSamplesPerSec {}", wf.n_samples_per_sec),
        format!("nBlockAlign {}", wf.n_block_align),
        format!("cbSize {}", wf.cb_size),
        format!("wFormatTag 0x{:04X}", wf.w_format_tag),
    ];

    if wf.w_format_tag == WAVE_FORMAT_EXTENSIBLE
        && wf.cb_size as usize >= (SIZEOF_WAVEFORMATEXTENSIBLE - SIZEOF_WAVEFORMATEX)
    {
        if wfe.sub_format == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
            lines.push("SubFormat IEEE_FLOAT".to_string());
        } else if wfe.sub_format == KSDATAFORMAT_SUBTYPE_PCM {
            lines.push("SubFormat PCM".to_string());
        } else {
            lines.push(format!("SubFormat {}", wfe.sub_format));
        }
        lines.push(format!(
            "wValidBitsPerSample {}",
            wfe.w_valid_bits_per_sample
        ));
    }

    lines
}

/// Converts a `WaveFormatExtensible` back into a VLC `AudioSampleFormat` (`vlc_FromWave`).
pub fn vlc_from_wave(
    wfe: &WaveFormatExtensible,
    audio: &mut AudioSampleFormat,
) -> Result<(), ()> {
    let wf = &wfe.format;
    if wf.w_format_tag != WAVE_FORMAT_EXTENSIBLE
        || (wf.cb_size as usize) < (SIZEOF_WAVEFORMATEXTENSIBLE - SIZEOF_WAVEFORMATEX)
    {
        return Err(());
    }

    if wfe.sub_format == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
        match wf.w_bits_per_sample {
            64 => audio.format = VLC_CODEC_FL64,
            32 => audio.format = VLC_CODEC_FL32,
            _ => return Err(()),
        }
    } else if wfe.sub_format == KSDATAFORMAT_SUBTYPE_PCM {
        match wf.w_bits_per_sample {
            32 | 24 => audio.format = VLC_CODEC_S32N,
            16 => audio.format = VLC_CODEC_S16N,
            _ => return Err(()),
        }
    } else {
        return Err(());
    }

    if wfe.w_valid_bits_per_sample != wf.w_bits_per_sample {
        return Err(());
    }

    let physical_channels = windows_speakers_to_vlc(wfe.dw_channel_mask);
    audio.rate = wf.n_samples_per_sec;
    audio.physical_channels = physical_channels;
    audio.prepare();

    if wf.n_channels != audio.channels {
        return Err(());
    }
    Ok(())
}

/// Checks whether channel reordering is required for `wfe` (`vlc_CheckWaveOrder`).
pub fn vlc_check_wave_order(
    wfe: &WaveFormatExtensible,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let mask = if wfe.format.w_format_tag == WAVE_FORMAT_EXTENSIBLE {
        windows_speakers_to_vlc(wfe.dw_channel_mask)
    } else {
        0
    };
    aout_check_channel_reorder(&VLC_WAVE_CHANNEL_ORDER, mask, table)
}

// ---------------------------------------------------------------------------
// WASAPI Host / AudioClient Traits & Stream State Machine
// ---------------------------------------------------------------------------

/// WASAPI sharing mode (`AUDCLNT_SHAREMODE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AudclntShareMode {
    Shared,
    Exclusive,
}

/// Stream start state (`STARTED_STATE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StartedState {
    Init = 0,
    Ok = 1,
    Error = 2,
}

/// Timer callback target registered via `aout_stream_TriggerTimer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TimerKind {
    StartDeferred,
    TimingReport,
}

/// Log severity emitted by the stream.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Result of `WasapiStream::play`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlayOutcome {
    /// All samples were consumed (`S_OK`).
    Completed,
    /// Render buffer became full; caller must retain remaining samples (`S_FALSE`).
    PartialRetry,
    /// Playback failed with `HResult`.
    Failed(HResult),
}

/// Device latency and period characteristics returned by `IAudioClient`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DeviceTiming {
    pub stream_latency: MsfTime,
    pub default_period: MsfTime,
    pub minimum_period: MsfTime,
}

/// Abstract `IAudioClient` + `IAudioRenderClient` + `IAudioClock` interface.
pub trait WasapiAudioClient {
    /// `IAudioClient::IsFormatSupported`: returns `Ok(None)` for `S_OK`,
    /// `Ok(Some(closest))` for `S_FALSE`, or `Err(hr)` for failures.
    fn is_format_supported(
        &self,
        share_mode: AudclntShareMode,
        format: &WaveFormatExtensible,
    ) -> Result<Option<WaveFormatExtensible>, HResult>;

    fn get_mix_format(&self) -> Result<WaveFormatExtensible, HResult>;

    fn initialize(
        &mut self,
        share_mode: AudclntShareMode,
        stream_flags: u32,
        buffer_duration: MsfTime,
        periodicity: MsfTime,
        format: &WaveFormatExtensible,
        session_id: Option<&Guid>,
    ) -> HResult;

    fn set_event_handle(&mut self, event_id: u64) -> HResult;
    fn get_buffer_size(&self) -> Result<u32, HResult>;
    fn get_device_timing(&self) -> Result<DeviceTiming, HResult>;
    fn start(&mut self) -> HResult;
    fn stop(&mut self) -> HResult;
    fn reset(&mut self) -> HResult;
    fn get_current_padding(&self) -> Result<u32, HResult>;

    /// Writes `frames` audio frames (formatted as `block_align * frames` bytes)
    /// into the WASAPI render buffer (`GetBuffer` + copy + `ReleaseBuffer`).
    fn render_frames(&mut self, frames: u32, data: &[u8]) -> HResult;

    /// `IAudioClock::GetPosition` + `IAudioClock::GetFrequency`, returning `(position, qpc_pos, clock_freq)`.
    fn get_clock_position(&self) -> Result<(u64, u64, u64), HResult>;
}

/// Host callbacks corresponding to `aout_stream_*` and VLC object environment.
pub trait WasapiStreamHost {
    fn now_tick(&self) -> VlcTick;
    fn timing_report(&mut self, system_date: VlcTick, delay_pts: VlcTick);
    fn trigger_timer(&mut self, kind: TimerKind, deadline: VlcTick);
    fn disarm_timer(&mut self);
    fn log(&mut self, level: LogLevel, message: &str);
    fn wasapi_exclusive(&self) -> bool;
    fn activate_audio_client(&mut self) -> Result<Box<dyn WasapiAudioClient>, HResult>;
    fn buffer_ready_event_id(&self) -> u64;
}

/// Tries to find the closest exclusive PCM format accepted by the audio device (`GetExclusivePCMFormat`).
pub fn get_exclusive_pcm_format(
    client: &dyn WasapiAudioClient,
    pwfe: &WaveFormatExtensible,
) -> Result<Option<WaveFormatExtensible>, HResult> {
    let pwf = &pwfe.format;
    match client.is_format_supported(AudclntShareMode::Exclusive, pwfe) {
        Ok(None) => return Ok(None),
        Ok(Some(_)) => return Err(HResult::E_FAIL),
        Err(hr) if hr != HResult::AUDCLNT_E_UNSUPPORTED_FORMAT => return Err(hr),
        Err(_) => {}
    }

    if pwf.w_format_tag != WAVE_FORMAT_EXTENSIBLE
        || (pwfe.sub_format != KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
            && pwfe.sub_format != KSDATAFORMAT_SUBTYPE_PCM)
    {
        return Err(HResult::E_INVALIDARG);
    }

    let bits_candidates: [u16; 4] = match pwf.w_bits_per_sample {
        64 | 32 => [32, 24, 16, 8],
        24 => [24, 32, 16, 8],
        16 => [16, 24, 32, 8],
        8 => [8, 16, 24, 32],
        _ => return Err(HResult::E_INVALIDARG),
    };

    let samplerate_candidates = [
        pwf.n_samples_per_sec,
        if pwf.n_samples_per_sec == 48_000 { 0 } else { 48_000 },
        if pwf.n_samples_per_sec == 44_100 { 0 } else { 44_100 },
    ];

    let channels_candidates = [
        pwf.n_channels,
        if pwf.n_channels == 2 { 0 } else { 2 },
    ];

    for &bits in &bits_candidates {
        for &samplerate in &samplerate_candidates {
            if samplerate == 0 {
                continue;
            }
            for &channels in &channels_candidates {
                if channels == 0 {
                    continue;
                }

                let block_align = (bits / 8) * channels;
                let channel_mask = if channels == pwf.n_channels {
                    pwfe.dw_channel_mask
                } else {
                    SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT
                };

                let candidate = WaveFormatExtensible {
                    format: WaveFormatEx {
                        w_format_tag: WAVE_FORMAT_EXTENSIBLE,
                        n_channels: channels,
                        n_samples_per_sec: samplerate,
                        n_avg_bytes_per_sec: (block_align as u32) * samplerate,
                        n_block_align: block_align,
                        w_bits_per_sample: bits,
                        cb_size: pwf.cb_size,
                    },
                    w_valid_bits_per_sample: bits,
                    dw_channel_mask: channel_mask,
                    sub_format: KSDATAFORMAT_SUBTYPE_PCM,
                };

                match client.is_format_supported(AudclntShareMode::Exclusive, &candidate) {
                    Ok(None) => return Ok(Some(candidate)),
                    Ok(Some(_)) => return Err(HResult::E_FAIL),
                    Err(HResult::AUDCLNT_E_UNSUPPORTED_FORMAT) => continue,
                    Err(other) => return Err(other),
                }
            }
        }
    }

    Err(HResult::AUDCLNT_E_UNSUPPORTED_FORMAT)
}

/// Converts packed 32-bit little-endian PCM (`S32L`) samples to 24-bit (`S24L`)
/// by keeping bytes `[1, 2, 3]` of each 4-byte sample (opposite of `S24LDecode`).
pub fn convert_s32l_to_s24l(src: &[u8], dst: &mut Vec<u8>) {
    dst.clear();
    dst.reserve((src.len() / 4) * 3);
    for sample in src.chunks_exact(4) {
        dst.push(sample[1]);
        dst.push(sample[2]);
        dst.push(sample[3]);
    }
}

/// Pure-Rust WASAPI stream state (`aout_stream_sys_t`).
pub struct WasapiStream {
    client: Box<dyn WasapiAudioClient>,
    started_state: StartedState,
    chans_table: [u8; AOUT_CHAN_MAX],
    chans_to_reorder: u8,
    format: VlcFourcc,
    rate: u32,
    block_align: u32,
    written: u64,
    frames: u32,
    s24s32: bool,
    first_pts: VlcTick,
    scratch_s24: Vec<u8>,
}

impl WasapiStream {
    /// Opens and configures a WASAPI audio stream (`Start`).
    pub fn start(
        host: &mut dyn WasapiStreamHost,
        pfmt: &mut AudioSampleFormat,
        session_id: Option<&Guid>,
    ) -> Result<Self, HResult> {
        let client = host.activate_audio_client().map_err(|hr| {
            host.log(
                LogLevel::Error,
                &format!("cannot activate client (error {hr})"),
            );
            hr
        })?;

        let mut fmt = pfmt.clone();
        let b_spdif = fmt.is_spdif();
        let b_hdmi = fmt.is_hdmi();

        let mut wf_iec61937 = WaveFormatExtensibleIec61937::default();
        let mut pwf_mix: Option<WaveFormatExtensible> = None;
        let share_mode: AudclntShareMode;
        let mut buffer_duration: MsfTime;

        let negotiation: Result<Option<WaveFormatExtensible>, HResult> = if b_spdif || b_hdmi {
            let ok = if b_spdif {
                vlc_spdif_to_wave(&mut wf_iec61937.format_ext, &mut fmt).is_ok()
            } else {
                vlc_hdmi_to_wave(&mut wf_iec61937, &mut fmt).is_ok()
            };
            if !ok {
                return Err(HResult::E_FAIL);
            }
            share_mode = AudclntShareMode::Exclusive;
            buffer_duration = msftime_from_ms(200);
            client.is_format_supported(share_mode, &wf_iec61937.format_ext)
        } else if fmt.is_linear() {
            if fmt.channel_type == AudioChannelType::Ambisonics {
                fmt.channel_type = AudioChannelType::Bitmap;
                match client.get_mix_format() {
                    Ok(mix) => {
                        if vlc_from_wave(&mix, &mut fmt).is_err() {
                            host.log(LogLevel::Debug, "unsupported mix format");
                            for line in format_wave_log_lines(&mix) {
                                host.log(LogLevel::Debug, &line);
                            }
                            vlc_to_wave(&mut wf_iec61937.format_ext, &mut fmt);
                        } else {
                            pwf_mix = Some(mix);
                        }
                    }
                    Err(_) => {
                        host.log(LogLevel::Debug, "failed to use mix format");
                        vlc_to_wave(&mut wf_iec61937.format_ext, &mut fmt);
                    }
                }
                buffer_duration = msftime_from_ms(200);
            } else {
                vlc_to_wave(&mut wf_iec61937.format_ext, &mut fmt);
                buffer_duration = msftime_from_vlc_tick(AOUT_MAX_PREPARE_TIME);
            }

            let active_wf = pwf_mix.as_ref().unwrap_or(&wf_iec61937.format_ext);
            if host.wasapi_exclusive() {
                share_mode = AudclntShareMode::Exclusive;
                buffer_duration = msftime_from_ms(200);
                get_exclusive_pcm_format(client.as_ref(), active_wf)
            } else {
                share_mode = AudclntShareMode::Shared;
                client.is_format_supported(share_mode, active_wf)
            }
        } else {
            return Err(HResult::E_FAIL);
        };

        let mut active_wf = match negotiation {
            Ok(Some(closest)) => {
                if vlc_from_wave(&closest, &mut fmt).is_err() {
                    host.log(LogLevel::Error, "unsupported closest audio format");
                    for line in format_wave_log_lines(&closest) {
                        host.log(LogLevel::Debug, &line);
                    }
                    return Err(HResult::E_INVALIDARG);
                }
                host.log(LogLevel::Debug, "modified format");
                closest
            }
            Ok(None) => pwf_mix.unwrap_or(wf_iec61937.format_ext),
            Err(hr) => {
                let suffix = if hr == HResult::AUDCLNT_E_UNSUPPORTED_FORMAT
                    && fmt.format == VLC_CODEC_SPDIFL
                {
                    ": digital pass-through not supported"
                } else {
                    ""
                };
                host.log(
                    LogLevel::Error,
                    &format!("cannot negotiate audio format (error {hr}){suffix}"),
                );
                return Err(hr);
            }
        };

        let mut chans_table = [0u8; AOUT_CHAN_MAX];
        let chans_to_reorder = if fmt.format != VLC_CODEC_SPDIFL {
            vlc_check_wave_order(&active_wf, &mut chans_table)
        } else {
            0
        };

        let s24s32 = active_wf.format.w_bits_per_sample == 24 && fmt.format == VLC_CODEC_S32N;
        if s24s32 {
            host.log(LogLevel::Debug, "audio device configured as s24");
        }

        if share_mode == AudclntShareMode::Shared {
            buffer_duration = 0;
        }
        let periodicity = if share_mode == AudclntShareMode::Exclusive {
            buffer_duration
        } else {
            0
        };

        let mut client = client;
        let hr = client.initialize(
            share_mode,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            buffer_duration,
            periodicity,
            &active_wf,
            session_id,
        );
        if hr.failed() {
            host.log(
                LogLevel::Error,
                &format!("cannot initialize audio client (error {hr})"),
            );
            return Err(hr);
        }

        let event_id = host.buffer_ready_event_id();
        let hr = client.set_event_handle(event_id);
        if hr.failed() {
            host.log(
                LogLevel::Error,
                &format!("cannot set audio client EventHandle (error {hr})"),
            );
            return Err(hr);
        }

        let frames = client.get_buffer_size().map_err(|hr| {
            host.log(
                LogLevel::Error,
                &format!("cannot get buffer size (error {hr})"),
            );
            hr
        })?;
        host.log(LogLevel::Debug, &format!("buffer size    : {frames} frames"));

        if let Ok(timing) = client.get_device_timing() {
            host.log(
                LogLevel::Debug,
                &format!("maximum latency: {}00 ns", timing.stream_latency),
            );
            host.log(
                LogLevel::Debug,
                &format!("default period : {}00 ns", timing.default_period),
            );
            host.log(
                LogLevel::Debug,
                &format!("minimum period : {}00 ns", timing.minimum_period),
            );
        }

        let rate = active_wf.format.n_samples_per_sec;
        let block_align = active_wf.format.n_block_align as u32;
        // Take ownership of channel order table only after all initialization succeeded.
        active_wf.format.n_block_align = block_align as u16;
        *pfmt = fmt.clone();

        Ok(Self {
            client,
            started_state: StartedState::Init,
            chans_table,
            chans_to_reorder,
            format: fmt.format,
            rate,
            block_align,
            written: 0,
            frames,
            s24s32,
            first_pts: VLC_TICK_INVALID,
            scratch_s24: Vec::new(),
        })
    }

    pub fn started_state(&self) -> StartedState {
        self.started_state
    }

    pub fn written_frames(&self) -> u64 {
        self.written
    }

    pub fn buffer_frames(&self) -> u32 {
        self.frames
    }

    pub fn is_s24s32(&self) -> bool {
        self.s24s32
    }

    pub fn format(&self) -> VlcFourcc {
        self.format
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn block_align(&self) -> u32 {
        self.block_align
    }

    /// Queries WASAPI audio clock and reports timing (`TimingReport`).
    pub fn timing_report(&mut self, host: &mut dyn WasapiStreamHost) {
        if self.started_state != StartedState::Ok {
            return;
        }
        match self.client.get_clock_position() {
            Ok((pos, qpcpos, clock_freq)) => {
                let sys_date = vlc_tick_from_msftime(qpcpos as MsfTime);
                let stream_pts =
                    vlc_tick_from_frac(pos as i64, clock_freq as i64) + self.first_pts;
                host.timing_report(sys_date, stream_pts);
                let next = host.now_tick() + TIMING_REPORT_DELAY;
                host.trigger_timer(TimerKind::TimingReport, next);
            }
            Err(hr) => {
                host.log(
                    LogLevel::Error,
                    &format!("cannot get position (error {hr})"),
                );
            }
        }
    }

    /// Starts the WASAPI stream immediately (`StartNow`).
    pub fn start_now(&mut self, host: &mut dyn WasapiStreamHost) -> HResult {
        let hr = self.client.start();
        if hr.succeeded() {
            self.started_state = StartedState::Ok;
            self.timing_report(host);
        } else {
            self.started_state = StartedState::Error;
            host.log(LogLevel::Error, &format!("stream failed to start: {hr}"));
        }
        hr
    }

    /// Schedules or immediately runs stream start (`StartDeferred`).
    pub fn start_deferred(&mut self, host: &mut dyn WasapiStreamHost, date: VlcTick) -> HResult {
        let written = vlc_tick_from_frac(self.written as i64, self.rate as i64);
        let start_date = date - written;
        let start_delay = start_date - host.now_tick();

        if start_delay > 0 {
            host.trigger_timer(TimerKind::StartDeferred, start_date);
            host.log(
                LogLevel::Debug,
                &format!("deferring start ({start_delay} us)"),
            );
            HResult::S_OK
        } else {
            host.disarm_timer();
            if self.started_state == StartedState::Init {
                self.start_now(host)
            } else {
                HResult::S_OK
            }
        }
    }

    /// Dispatches a fired host timer (`StartDeferredCallback` / `TimingReport`).
    pub fn on_timer(&mut self, host: &mut dyn WasapiStreamHost, kind: TimerKind) {
        match kind {
            TimerKind::StartDeferred => {
                let _ = self.start_now(host);
            }
            TimerKind::TimingReport => {
                self.timing_report(host);
            }
        }
    }

    /// Renders an audio frame into the WASAPI buffer (`Play`).
    ///
    /// On `PlayOutcome::PartialRetry`, `frame.data`, `frame.nb_samples`, and
    /// `frame.length` are trimmed in-place for the next retry call.
    pub fn play(
        &mut self,
        host: &mut dyn WasapiStreamHost,
        frame: &mut VlcFrame,
        date: VlcTick,
    ) -> PlayOutcome {
        if self.started_state == StartedState::Error {
            return PlayOutcome::Failed(HResult::E_FAIL);
        }
        if self.started_state == StartedState::Init && date != VLC_TICK_INVALID {
            let hr = self.start_deferred(host, date);
            if hr.failed() {
                return PlayOutcome::Failed(hr);
            }
        }

        if self.first_pts == VLC_TICK_INVALID {
            self.first_pts = frame.pts;
        }

        if self.chans_to_reorder != 0 {
            aout_channel_reorder(
                &mut frame.data,
                self.chans_to_reorder,
                &self.chans_table,
                self.format,
            );
        }

        let mut offset = 0usize;
        while frame.nb_samples > 0 {
            let padding = match self.client.get_current_padding() {
                Ok(p) => p,
                Err(hr) => {
                    host.log(
                        LogLevel::Error,
                        &format!("cannot get current padding (error {hr})"),
                    );
                    return PlayOutcome::Failed(hr);
                }
            };

            let avail = self.frames.saturating_sub(padding);
            let to_write = avail.min(frame.nb_samples);
            if to_write == 0 {
                if offset > 0 {
                    frame.data.drain(..offset);
                }
                return PlayOutcome::PartialRetry;
            }

            let copy_bytes = (to_write as usize) * (self.block_align as usize);
            let hr = if !self.s24s32 {
                let end = offset + copy_bytes;
                if end > frame.data.len() {
                    return PlayOutcome::Failed(HResult::E_INVALIDARG);
                }
                let hr = self.client.render_frames(to_write, &frame.data[offset..end]);
                offset = end;
                hr
            } else {
                // Input S32N has 4 bytes per sample while S24N output has 3 bytes per sample.
                let src_bytes = (copy_bytes / 3) * 4;
                let end = offset + src_bytes;
                if end > frame.data.len() {
                    return PlayOutcome::Failed(HResult::E_INVALIDARG);
                }
                convert_s32l_to_s24l(&frame.data[offset..end], &mut self.scratch_s24);
                offset = end;
                self.client.render_frames(to_write, &self.scratch_s24)
            };

            if hr.failed() {
                host.log(
                    LogLevel::Error,
                    &format!("cannot render buffer (error {hr})"),
                );
                return PlayOutcome::Failed(hr);
            }

            frame.nb_samples -= to_write;
            self.written += to_write as u64;
            if frame.nb_samples == 0 {
                frame.data.clear();
                return PlayOutcome::Completed;
            }

            frame.length -= vlc_tick_from_samples(to_write as u64, self.rate);
            frame.data.drain(..offset);
            return PlayOutcome::PartialRetry;
        }

        PlayOutcome::Completed
    }

    /// Pauses or resumes the stream (`Pause`).
    pub fn pause(&mut self, host: &mut dyn WasapiStreamHost, paused: bool) -> HResult {
        if paused {
            host.disarm_timer();
            if self.started_state == StartedState::Ok {
                let hr = self.client.stop();
                if hr.failed() {
                    host.log(LogLevel::Warn, &format!("cannot stop stream (error {hr})"));
                }
                hr
            } else {
                HResult::S_OK
            }
        } else {
            self.start_now(host)
        }
    }

    /// Flushes buffered audio and resets stream position (`Flush`).
    pub fn flush(&mut self, host: &mut dyn WasapiStreamHost) -> HResult {
        host.disarm_timer();
        let hr = if self.started_state == StartedState::Ok {
            self.started_state = StartedState::Init;
            let _ = self.client.stop();
            self.client.reset()
        } else {
            HResult::S_OK
        };

        self.first_pts = VLC_TICK_INVALID;
        if hr.succeeded() {
            host.log(LogLevel::Debug, "reset");
            self.written = 0;
        } else {
            host.log(
                LogLevel::Warn,
                &format!("cannot reset stream (error {hr})"),
            );
        }
        hr
    }

    /// Stops and tears down the stream (`Stop`).
    pub fn stop(mut self, host: &mut dyn WasapiStreamHost) {
        host.disarm_timer();
        if self.started_state == StartedState::Ok {
            let _ = self.client.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAudioClient {
        buffer_frames: u32,
        padding: u32,
        exclusive_supported_rate: Option<u32>,
        exclusive_supported_bits: Option<u16>,
    }

    impl MockAudioClient {
        fn new(buffer_frames: u32) -> Self {
            Self {
                buffer_frames,
                padding: 0,
                exclusive_supported_rate: None,
                exclusive_supported_bits: None,
            }
        }
    }

    impl WasapiAudioClient for MockAudioClient {
        fn is_format_supported(
            &self,
            share_mode: AudclntShareMode,
            format: &WaveFormatExtensible,
        ) -> Result<Option<WaveFormatExtensible>, HResult> {
            if share_mode == AudclntShareMode::Exclusive {
                if let (Some(req_rate), Some(req_bits)) =
                    (self.exclusive_supported_rate, self.exclusive_supported_bits)
                {
                    if format.sub_format == KSDATAFORMAT_SUBTYPE_PCM
                        && format.format.n_samples_per_sec == req_rate
                        && format.format.w_bits_per_sample == req_bits
                    {
                        return Ok(None);
                    }
                    return Err(HResult::AUDCLNT_E_UNSUPPORTED_FORMAT);
                }
            }
            Ok(None)
        }

        fn get_mix_format(&self) -> Result<WaveFormatExtensible, HResult> {
            let mut fmt = AudioSampleFormat::default();
            let mut wfe = WaveFormatExtensible::default();
            vlc_to_wave(&mut wfe, &mut fmt);
            Ok(wfe)
        }

        fn initialize(
            &mut self,
            _share_mode: AudclntShareMode,
            _stream_flags: u32,
            _buffer_duration: MsfTime,
            _periodicity: MsfTime,
            _format: &WaveFormatExtensible,
            _session_id: Option<&Guid>,
        ) -> HResult {
            HResult::S_OK
        }

        fn set_event_handle(&mut self, _event_id: u64) -> HResult {
            HResult::S_OK
        }

        fn get_buffer_size(&self) -> Result<u32, HResult> {
            Ok(self.buffer_frames)
        }

        fn get_device_timing(&self) -> Result<DeviceTiming, HResult> {
            Ok(DeviceTiming {
                stream_latency: msftime_from_ms(10),
                default_period: msftime_from_ms(10),
                minimum_period: msftime_from_ms(3),
            })
        }

        fn start(&mut self) -> HResult {
            HResult::S_OK
        }

        fn stop(&mut self) -> HResult {
            HResult::S_OK
        }

        fn reset(&mut self) -> HResult {
            self.padding = 0;
            HResult::S_OK
        }

        fn get_current_padding(&self) -> Result<u32, HResult> {
            Ok(self.padding)
        }

        fn render_frames(&mut self, _frames: u32, _data: &[u8]) -> HResult {
            HResult::S_OK
        }

        fn get_clock_position(&self) -> Result<(u64, u64, u64), HResult> {
            Ok((4800, 1_000_000, 48_000))
        }
    }

    struct MockHost {
        now: VlcTick,
        exclusive: bool,
        client_factory: Option<Box<dyn WasapiAudioClient>>,
        timings: Vec<(VlcTick, VlcTick)>,
        timers: Vec<(TimerKind, VlcTick)>,
        disarmed: u32,
    }

    impl MockHost {
        fn new(now: VlcTick, exclusive: bool, client: MockAudioClient) -> Self {
            Self {
                now,
                exclusive,
                client_factory: Some(Box::new(client)),
                timings: Vec::new(),
                timers: Vec::new(),
                disarmed: 0,
            }
        }
    }

    impl WasapiStreamHost for MockHost {
        fn now_tick(&self) -> VlcTick {
            self.now
        }

        fn timing_report(&mut self, system_date: VlcTick, delay_pts: VlcTick) {
            self.timings.push((system_date, delay_pts));
        }

        fn trigger_timer(&mut self, kind: TimerKind, deadline: VlcTick) {
            self.timers.push((kind, deadline));
        }

        fn disarm_timer(&mut self) {
            self.disarmed += 1;
        }

        fn log(&mut self, _level: LogLevel, _message: &str) {}

        fn wasapi_exclusive(&self) -> bool {
            self.exclusive
        }

        fn activate_audio_client(&mut self) -> Result<Box<dyn WasapiAudioClient>, HResult> {
            self.client_factory.take().ok_or(HResult::E_FAIL)
        }

        fn buffer_ready_event_id(&self) -> u64 {
            42
        }
    }

    #[test]
    fn qpc_and_time_conversions_are_exact() {
        let direct = QpcMode::from_frequency(10_000_000).unwrap();
        assert_eq!(direct, QpcMode::Direct100Ns);
        assert_eq!(direct.to_msftime(123_456), 123_456);

        let scaled = QpcMode::from_frequency(2_500_000).unwrap();
        assert_eq!(scaled.to_msftime(2_500_000), 10_000_000);
        assert_eq!(vlc_tick_from_msftime(10_000_000), CLOCK_FREQ);
        assert_eq!(msftime_from_vlc_tick(CLOCK_FREQ), 10_000_000);
        assert_eq!(vlc_tick_from_samples(48_000, 48_000), CLOCK_FREQ);
    }

    #[test]
    fn wave_format_roundtrip_and_hdmi_spdif_configs() {
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_FL64,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            ..Default::default()
        };
        let mut wfe = WaveFormatExtensible::default();
        vlc_to_wave(&mut wfe, &mut fmt);
        assert_eq!(fmt.format, VLC_CODEC_FL32);
        assert_eq!(wfe.sub_format, KSDATAFORMAT_SUBTYPE_IEEE_FLOAT);
        assert_eq!(wfe.format.n_block_align, 8);

        let mut decoded = AudioSampleFormat::default();
        assert!(vlc_from_wave(&wfe, &mut decoded).is_ok());
        assert_eq!(decoded.format, VLC_CODEC_FL32);
        assert_eq!(decoded.rate, 48_000);
        assert_eq!(decoded.channels, 2);

        let mut hdmi = AudioSampleFormat {
            format: VLC_CODEC_TRUEHD,
            rate: 192_000,
            channels: 8,
            ..Default::default()
        };
        let mut iec = WaveFormatExtensibleIec61937::default();
        vlc_hdmi_to_wave(&mut iec, &mut hdmi).unwrap();
        assert_eq!(hdmi.format, VLC_CODEC_SPDIFL);
        assert_eq!(hdmi.rate, 768_000);
        assert_eq!(iec.format_ext.sub_format, KSDATAFORMAT_SUBTYPE_IEC61937_DOLBY_MLP);
        assert_eq!(iec.format_ext.format.n_channels, 8);
    }

    #[test]
    fn exclusive_pcm_fallback_and_s24l_conversion() {
        let mut client = MockAudioClient::new(1024);
        client.exclusive_supported_rate = Some(48_000);
        client.exclusive_supported_bits = Some(24);

        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 96_000,
            physical_channels: AOUT_CHANS_STEREO,
            ..Default::default()
        };
        let mut wfe = WaveFormatExtensible::default();
        vlc_to_wave(&mut wfe, &mut fmt);

        let closest = get_exclusive_pcm_format(&client, &wfe)
            .unwrap()
            .expect("should find 24-bit 48kHz fallback");
        assert_eq!(closest.format.n_samples_per_sec, 48_000);
        assert_eq!(closest.format.w_bits_per_sample, 24);
        assert_eq!(closest.sub_format, KSDATAFORMAT_SUBTYPE_PCM);

        let mut s24 = Vec::new();
        convert_s32l_to_s24l(&[0x00, 0x11, 0x22, 0x33, 0xFF, 0xAA, 0xBB, 0xCC], &mut s24);
        assert_eq!(s24, vec![0x11, 0x22, 0x33, 0xAA, 0xBB, 0xCC]);
    }

    #[test]
    fn stream_lifecycle_play_pause_flush() {
        let client = MockAudioClient::new(4);
        let mut host = MockHost::new(1_000_000, false, client);
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            ..Default::default()
        };

        let mut stream = WasapiStream::start(&mut host, &mut fmt, None).unwrap();
        assert_eq!(stream.started_state(), StartedState::Init);
        assert_eq!(stream.buffer_frames(), 4);

        // 6 frames of S16N stereo (4 bytes/frame) -> 4 written + 2 left for retry.
        let mut frame = VlcFrame::new(vec![1u8; 24]);
        frame.pts = 2_000_000;
        frame.nb_samples = 6;
        frame.length = vlc_tick_from_samples(6, 48_000);

        let outcome = stream.play(&mut host, &mut frame, 1_000_000);
        assert_eq!(outcome, PlayOutcome::PartialRetry);
        assert_eq!(stream.started_state(), StartedState::Ok);
        assert_eq!(stream.written_frames(), 4);
        assert_eq!(frame.nb_samples, 2);
        assert_eq!(frame.data.len(), 8);
        assert_eq!(host.timings.len(), 1);

        // Retry completes remaining 2 frames.
        let outcome = stream.play(&mut host, &mut frame, VLC_TICK_INVALID);
        assert_eq!(outcome, PlayOutcome::Completed);
        assert_eq!(stream.written_frames(), 6);
        assert_eq!(frame.nb_samples, 0);

        assert_eq!(stream.pause(&mut host, true), HResult::S_OK);
        assert_eq!(stream.pause(&mut host, false), HResult::S_OK);
        assert_eq!(stream.flush(&mut host), HResult::S_OK);
        assert_eq!(stream.started_state(), StartedState::Init);
        assert_eq!(stream.written_frames(), 0);
        stream.stop(&mut host);
    }
}
