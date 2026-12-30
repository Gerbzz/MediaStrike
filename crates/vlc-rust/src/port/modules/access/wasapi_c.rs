//! Pure-Rust port of `videolan/vlc` `modules/access/wasapi.c`.
//!
//! Windows Audio Session API (WASAPI) audio capture & loopback access module.
//!
//! Upstream provenance:
//! - Source: `modules/access/wasapi.c` (VideoLAN VLC)
//! - Copyright (C) 2014-2015 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later.

use crate::prelude::*;

/// 100-nanosecond reference time (`msftime_t` / `REFERENCE_TIME`).
pub type MsfTime = i64;

/// Number of 100-nanosecond intervals per second (`10_000_000`).
pub const MSFTIME_FREQ: i64 = 10_000_000;

const _: () = assert!(CLOCK_FREQ * 10 == MSFTIME_FREQ);

/// Maximum number of audio channels supported by VLC's audio output core (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// `WAVE_FORMAT_EXTENSIBLE` tag (`0xFFFE`).
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// `AUDCLNT_SHAREMODE_SHARED`.
pub const AUDCLNT_SHAREMODE_SHARED: u32 = 0;

/// `AUDCLNT_STREAMFLAGS_LOOPBACK`.
pub const AUDCLNT_STREAMFLAGS_LOOPBACK: u32 = 0x0002_0000;

/// `AUDCLNT_STREAMFLAGS_EVENTCALLBACK`.
pub const AUDCLNT_STREAMFLAGS_EVENTCALLBACK: u32 = 0x0004_0000;

/// `WAVE_FORMAT_EXTENSIBLE` extra header bytes beyond `WAVEFORMATEX` (`sizeof(WAVEFORMATEXTENSIBLE) - sizeof(WAVEFORMATEX)`).
pub const WAVE_FORMAT_EXTENSIBLE_EXTRA_SIZE: u16 = 22;

/// VLC audio codec FourCC constants referenced by `wasapi.c`.
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24N: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x02");

/// Windows speaker position bits (`WAVE_SPEAKER_*`).
pub const WAVE_SPEAKER_FRONT_LEFT: u32 = 0x0000_0001;
pub const WAVE_SPEAKER_FRONT_RIGHT: u32 = 0x0000_0002;
pub const WAVE_SPEAKER_FRONT_CENTER: u32 = 0x0000_0004;
pub const WAVE_SPEAKER_LOW_FREQUENCY: u32 = 0x0000_0008;
pub const WAVE_SPEAKER_BACK_LEFT: u32 = 0x0000_0010;
pub const WAVE_SPEAKER_BACK_RIGHT: u32 = 0x0000_0020;
pub const WAVE_SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x0000_0040;
pub const WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x0000_0080;
pub const WAVE_SPEAKER_BACK_CENTER: u32 = 0x0000_0100;
pub const WAVE_SPEAKER_SIDE_LEFT: u32 = 0x0000_0200;
pub const WAVE_SPEAKER_SIDE_RIGHT: u32 = 0x0000_0400;
pub const WAVE_SPEAKER_TOP_CENTER: u32 = 0x0000_0800;
pub const WAVE_SPEAKER_TOP_FRONT_LEFT: u32 = 0x0000_1000;
pub const WAVE_SPEAKER_TOP_FRONT_CENTER: u32 = 0x0000_2000;
pub const WAVE_SPEAKER_TOP_FRONT_RIGHT: u32 = 0x0000_4000;

/// VLC physical channel mask bits (`AOUT_CHAN_*`).
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 0x2000;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 0x4000;
pub const AOUT_CHAN_TOP_CENTER: u32 = 0x8000;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 0x0001_0000;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 0x0002_0000;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 0x0004_0000;

/// Canonical VLC internal channel order (`AOUT_CHAN_MAX` slots, matching `pi_vlc_chan_order_wg4`).
pub const VLC_INTERNAL_CHAN_ORDER: [u32; AOUT_CHAN_MAX] = [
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

/// WAVE speaker order matching `vlc_wave_channel_order`.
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

/// Mapping table from Windows `WAVE_SPEAKER_*` bits to VLC `AOUT_CHAN_*` bits.
const WFX_REMAPPING: [(u32, u32); 15] = [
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

/// COM / KSDataFormat GUID value (`GUID` / `IID` / `CLSID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self { data1, data2, data3, data4 }
    }
}

pub const CLSID_MMDEVICE_ENUMERATOR: Guid =
    Guid::new(0xbcde_0395, 0xe52f, 0x467c, [0x8e, 0x3d, 0xc4, 0x57, 0x92, 0x91, 0x69, 0x2e]);
pub const IID_IMM_ENDPOINT: Guid =
    Guid::new(0x1be0_9788, 0x6894, 0x4089, [0x85, 0x86, 0x9a, 0x2a, 0x6c, 0x26, 0x5a, 0xc5]);
pub const IID_IMM_DEVICE_ENUMERATOR: Guid =
    Guid::new(0xa956_64d2, 0x9614, 0x4f35, [0xa7, 0x46, 0xde, 0x8d, 0xb6, 0x36, 0x17, 0xe6]);
pub const IID_IAUDIO_CLIENT: Guid =
    Guid::new(0x1cb9_ad4c, 0xdbfa, 0x4c32, [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2]);
pub const IID_IAUDIO_CAPTURE_CLIENT: Guid =
    Guid::new(0xc8ad_bd64, 0xe71e, 0x48a0, [0xa4, 0xde, 0x18, 0x5c, 0x39, 0x5c, 0xd3, 0x17]);

pub const KSDATAFORMAT_SUBTYPE_PCM: Guid =
    Guid::new(0x0000_0001, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const KSDATAFORMAT_SUBTYPE_ADPCM: Guid =
    Guid::new(0x0000_0002, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid =
    Guid::new(0x0000_0003, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const KSDATAFORMAT_SUBTYPE_ALAW: Guid =
    Guid::new(0x0000_0006, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);
pub const KSDATAFORMAT_SUBTYPE_MULAW: Guid =
    Guid::new(0x0000_0007, 0x0000, 0x0010, [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);

/// Convert VLC microsecond ticks to 100-ns `MsfTime` (`MSFTIME_FROM_VLC_TICK`).
pub const fn msftime_from_vlc_tick(tick: VlcTick) -> MsfTime {
    tick.saturating_mul(10)
}

/// Convert 100-ns `MsfTime` to VLC microsecond ticks (`VLC_TICK_FROM_MSFTIME`).
pub const fn vlc_tick_from_msftime(msf: MsfTime) -> VlcTick {
    msf / 10
}

/// Convert a hardware performance counter sample to 100-ns `MsfTime` (`GetQPC` / `GetQPC_100ns`).
pub fn qpc_to_msftime(counter: i64, freq: i64) -> VlcResult<MsfTime> {
    if freq <= 0 {
        return Err(VlcError::InvalidArg("QPC frequency must be positive".into()));
    }
    if freq == MSFTIME_FREQ {
        return Ok(counter);
    }
    let quot = counter / freq;
    let rem = counter % freq;
    let whole = quot
        .checked_mul(MSFTIME_FREQ)
        .ok_or_else(|| VlcError::Generic("QPC multiplication overflow".into()))?;
    let frac = (rem as i128 * MSFTIME_FREQ as i128 / freq as i128) as i64;
    whole
        .checked_add(frac)
        .ok_or_else(|| VlcError::Generic("QPC addition overflow".into()))
}

/// WASAPI endpoint data flow direction (`EDataFlow`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EDataFlow {
    Render,
    Capture,
    All,
}

/// WASAPI endpoint role (`ERole`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ERole {
    Console,
    Multimedia,
    Communications,
}

/// Pure-Rust representation of `WAVEFORMATEX`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
}

/// Pure-Rust representation of `WAVEFORMATEXTENSIBLE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WaveFormatExtensible {
    pub format: WaveFormatEx,
    pub valid_bits_per_sample: u16,
    pub channel_mask: u32,
    pub sub_format: Guid,
}

/// Audio sample format (`audio_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u8,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u8,
}

impl AudioSampleFormat {
    /// Compute channel count, bit depth, and frame byte stride (`aout_FormatPrepare`).
    pub fn prepare(&mut self) -> VlcResult<()> {
        self.channels = self.physical_channels.count_ones() as u8;
        self.bits_per_sample = match self.format {
            VLC_CODEC_S8 | VLC_CODEC_ALAW | VLC_CODEC_MULAW => 8,
            VLC_CODEC_S16N => 16,
            VLC_CODEC_S24N => 24,
            VLC_CODEC_S32N | VLC_CODEC_S24L32 | VLC_CODEC_FL32 => 32,
            VLC_CODEC_FL64 => 64,
            VLC_CODEC_ADPCM_MS => 4,
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported audio format {other}"
                )));
            }
        };
        self.frame_length = 1;
        self.bytes_per_frame = (self.bits_per_sample as u32 * self.channels as u32) / 8;
        Ok(())
    }
}

/// Elementary stream descriptor (`es_format_t`) for WASAPI audio capture.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioSampleFormat,
}

impl EsFormat {
    pub fn new_audio() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VlcFourcc::default(),
            bitrate: 0,
            audio: AudioSampleFormat::default(),
        }
    }
}

/// Map a Windows `dwChannelMask` to VLC physical channel flags (`windowsSpeakersToVLC`).
pub fn windows_speakers_to_vlc(dw_channel_mask: u32) -> u32 {
    let mut physical = 0u32;
    for &(wav_ch, vlc_ch) in &WFX_REMAPPING {
        if (dw_channel_mask & wav_ch) != 0 {
            physical |= vlc_ch;
        }
    }
    physical
}

/// Compute channel reorder permutation (`aout_CheckChannelReorder`).
///
/// Returns `(channels_to_reorder, chans_table)` mapping input channel index `i`
/// to VLC internal output channel index `chans_table[i]`.
pub fn check_channel_reorder(
    in_order: &[u32; AOUT_CHAN_MAX],
    physical_channels: u32,
) -> (usize, [u8; AOUT_CHAN_MAX]) {
    let mut out_channels = [0u32; AOUT_CHAN_MAX];
    let mut out_count = 0usize;
    for &ch in &VLC_INTERNAL_CHAN_ORDER {
        if (physical_channels & ch) != 0 && out_count < AOUT_CHAN_MAX {
            out_channels[out_count] = ch;
            out_count += 1;
        }
    }

    let mut table = [0u8; AOUT_CHAN_MAX];
    let mut in_count = 0usize;
    let mut reorder_needed = false;

    for &ch in in_order {
        if (physical_channels & ch) != 0 && in_count < out_count {
            if let Some(dst_idx) = out_channels[..out_count].iter().position(|&c| c == ch) {
                table[in_count] = dst_idx as u8;
                if dst_idx != in_count {
                    reorder_needed = true;
                }
                in_count += 1;
            }
        }
    }

    if reorder_needed {
        (in_count, table)
    } else {
        (0, table)
    }
}

/// Reorder interleaved PCM/float samples in place (`aout_ChannelReorder`).
pub fn reorder_channels(
    buf: &mut [u8],
    channels: usize,
    chans_table: &[u8; AOUT_CHAN_MAX],
    format: VlcFourcc,
) -> VlcResult<()> {
    if channels == 0 {
        return Ok(());
    }
    if channels > AOUT_CHAN_MAX {
        return Err(VlcError::InvalidArg("channel count exceeds AOUT_CHAN_MAX".into()));
    }
    let sample_bytes = match format {
        VLC_CODEC_S8 | VLC_CODEC_ALAW | VLC_CODEC_MULAW => 1,
        VLC_CODEC_S16N => 2,
        VLC_CODEC_S24N => 3,
        VLC_CODEC_S32N | VLC_CODEC_S24L32 | VLC_CODEC_FL32 => 4,
        VLC_CODEC_FL64 => 8,
        _ => return Ok(()),
    };

    let frame_bytes = channels * sample_bytes;
    if frame_bytes == 0 || buf.len() % frame_bytes != 0 {
        return Err(VlcError::InvalidArg("buffer length not aligned to audio frame".into()));
    }

    let mut scratch = [0u8; AOUT_CHAN_MAX * 8];
    for frame in buf.chunks_exact_mut(frame_bytes) {
        scratch[..frame_bytes].copy_from_slice(frame);
        for (src_ch, &dst_ch) in chans_table[..channels].iter().enumerate() {
            let dst = dst_ch as usize;
            if dst >= channels {
                return Err(VlcError::InvalidArg("channel reorder index out of bounds".into()));
            }
            let s0 = src_ch * sample_bytes;
            let d0 = dst * sample_bytes;
            frame[d0..d0 + sample_bytes].copy_from_slice(&scratch[s0..s0 + sample_bytes]);
        }
    }
    Ok(())
}

/// Output of `vlc_from_wave`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WaveDecodeResult {
    pub sample_format: AudioSampleFormat,
    pub chans_table: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: usize,
}

/// Translate a `WAVEFORMATEXTENSIBLE` mix format into a VLC `AudioSampleFormat` (`vlc_FromWave`).
pub fn vlc_from_wave(wfe: &WaveFormatExtensible) -> VlcResult<WaveDecodeResult> {
    let wf = &wfe.format;
    if wf.format_tag != WAVE_FORMAT_EXTENSIBLE {
        return Err(VlcError::Unsupported(
            "expected WAVE_FORMAT_EXTENSIBLE".into(),
        ));
    }
    if wf.cb_size < WAVE_FORMAT_EXTENSIBLE_EXTRA_SIZE {
        return Err(VlcError::InvalidArg(
            "WAVEFORMATEXTENSIBLE cbSize too small".into(),
        ));
    }
    if wfe.channel_mask.count_ones() != wf.channels as u32 {
        return Err(VlcError::InvalidArg(
            "channel mask bit count does not match nChannels".into(),
        ));
    }

    let mut fmt = AudioSampleFormat {
        rate: wf.samples_per_sec,
        physical_channels: windows_speakers_to_vlc(wfe.channel_mask),
        ..Default::default()
    };

    let (chans_to_reorder, chans_table) =
        check_channel_reorder(&VLC_WAVE_CHANNEL_ORDER, fmt.physical_channels);

    if wfe.sub_format == KSDATAFORMAT_SUBTYPE_PCM {
        fmt.format = match (wf.bits_per_sample, wfe.valid_bits_per_sample) {
            (32, 32) => VLC_CODEC_S32N,
            (32, 24) => VLC_CODEC_S24L32,
            (24, 24) => VLC_CODEC_S24N,
            (16, 16) => VLC_CODEC_S16N,
            (8, 8) => VLC_CODEC_S8,
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported PCM bit depth {}/{}",
                    wf.bits_per_sample, wfe.valid_bits_per_sample
                )));
            }
        };
    } else if wfe.sub_format == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT {
        if wf.bits_per_sample != wfe.valid_bits_per_sample {
            return Err(VlcError::Unsupported(
                "float valid bits must match container bits".into(),
            ));
        }
        fmt.format = match wf.bits_per_sample {
            64 => VLC_CODEC_FL64,
            32 => VLC_CODEC_FL32,
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported IEEE float width {other}"
                )));
            }
        };
    } else if wfe.sub_format == KSDATAFORMAT_SUBTYPE_ALAW {
        fmt.format = VLC_CODEC_ALAW;
    } else if wfe.sub_format == KSDATAFORMAT_SUBTYPE_MULAW {
        fmt.format = VLC_CODEC_MULAW;
    } else if wfe.sub_format == KSDATAFORMAT_SUBTYPE_ADPCM {
        fmt.format = VLC_CODEC_ADPCM_MS;
    } else {
        return Err(VlcError::Unsupported("unknown WAVE subformat GUID".into()));
    }

    fmt.prepare()?;
    if wf.channels != fmt.channels as u16 {
        return Err(VlcError::InvalidArg(
            "mapped physical channels do not match WAVE nChannels".into(),
        ));
    }

    Ok(WaveDecodeResult {
        sample_format: fmt,
        chans_table,
        chans_to_reorder,
    })
}

/// Captured audio packet returned by `AudioCaptureClient::get_buffer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CapturedBuffer {
    pub data: Vec<u8>,
    pub frames: u32,
    pub flags: u32,
    pub qpc_position: i64,
}

/// Abstraction over Windows `IAudioCaptureClient`.
pub trait AudioCaptureClient {
    fn get_buffer(&mut self) -> VlcResult<Option<CapturedBuffer>>;
    fn release_buffer(&mut self, frames: u32) -> VlcResult<()>;
}

/// Abstraction over Windows `IAudioClient`.
pub trait AudioClient {
    fn get_mix_format(&self) -> VlcResult<WaveFormatExtensible>;
    fn initialize(
        &mut self,
        share_mode: u32,
        stream_flags: u32,
        buffer_duration: MsfTime,
        periodicity: MsfTime,
        format: &WaveFormatExtensible,
    ) -> VlcResult<()>;
    fn set_event_handle(&mut self) -> VlcResult<()>;
    fn get_service_capture(&mut self) -> VlcResult<Box<dyn AudioCaptureClient>>;
    fn start(&mut self) -> VlcResult<()>;
    fn stop(&mut self) -> VlcResult<()>;
}

/// Abstraction over Windows `IMMDevice` / `IMMEndpoint`.
pub trait MmDevice {
    fn get_data_flow(&self) -> VlcResult<EDataFlow>;
    fn activate_audio_client(&mut self) -> VlcResult<Box<dyn AudioClient>>;
}

/// Abstraction over Windows `IMMDeviceEnumerator`.
pub trait MmDeviceEnumerator {
    fn get_default_audio_endpoint(
        &mut self,
        flow: EDataFlow,
        role: ERole,
    ) -> VlcResult<Box<dyn MmDevice>>;
}

/// Abstraction over VLC `es_out_t`.
pub trait EsOut {
    fn add(&mut self, fmt: &EsFormat) -> VlcResult<u32>;
    fn del(&mut self, id: u32);
    fn set_pcr(&mut self, pts: VlcTick);
    fn send(&mut self, id: u32, frame: VlcFrame) -> VlcResult<()>;
}

/// Resolve the default WASAPI client and effective loopback mode (`GetClient` + `GetDeviceFlow`).
pub fn get_client(
    enumerator: &mut dyn MmDeviceEnumerator,
    loopback: bool,
) -> VlcResult<(Box<dyn AudioClient>, bool)> {
    let flow = if loopback {
        EDataFlow::Render
    } else {
        EDataFlow::Capture
    };
    let role = if loopback {
        ERole::Console
    } else {
        ERole::Communications
    };

    let mut dev = enumerator.get_default_audio_endpoint(flow, role)?;
    let device_flow = dev.get_data_flow().unwrap_or(EDataFlow::All);
    let client = dev.activate_audio_client()?;
    Ok((client, device_flow == EDataFlow::Render))
}

/// Result of initializing the `IAudioClient` and creating the VLC audio ES (`CreateES`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CreatedEs {
    pub es_id: u32,
    pub frame_size: usize,
    pub format: VlcFourcc,
    pub chans_to_reorder: usize,
    pub chans_table: [u8; AOUT_CHAN_MAX],
    pub es_format: EsFormat,
}

/// Query mix format, initialize `IAudioClient`, and register the elementary stream (`CreateES`).
pub fn create_es(
    client: &mut dyn AudioClient,
    es_out: &mut dyn EsOut,
    loopback: bool,
    caching: VlcTick,
) -> VlcResult<CreatedEs> {
    let wfe = client.get_mix_format()?;
    let decoded = vlc_from_wave(&wfe)?;

    let mut es_fmt = EsFormat::new_audio();
    es_fmt.audio = decoded.sample_format;
    es_fmt.codec = es_fmt.audio.format;
    es_fmt.bitrate = es_fmt.audio.bits_per_sample as u32
        * es_fmt.audio.channels as u32
        * es_fmt.audio.rate;

    let frame_size =
        (es_fmt.audio.bits_per_sample as usize * es_fmt.audio.channels as usize) / 8;

    let mut flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
    if loopback {
        flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
    }

    // Request at least thrice the PTS delay, or 0 for pure event-driven capture.
    let bufsize = if flags == AUDCLNT_STREAMFLAGS_EVENTCALLBACK {
        0
    } else {
        msftime_from_vlc_tick(caching) * 3
    };

    client.initialize(AUDCLNT_SHAREMODE_SHARED, flags, bufsize, 0, &wfe)?;
    let es_id = es_out.add(&es_fmt)?;

    Ok(CreatedEs {
        es_id,
        frame_size,
        format: es_fmt.codec,
        chans_to_reorder: decoded.chans_to_reorder,
        chans_table: decoded.chans_table,
        es_format: es_fmt,
    })
}

/// Demux control queries handled by `Control` in `wasapi.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    GetTime,
    GetPtsDelay,
    HasUnsupportedMeta,
    CanRecord,
    CanPause,
    CanControlPace,
    CanControlRate,
    CanSeek,
}

/// Demux control responses returned by `WasapiDemux::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlReply {
    Tick(VlcTick),
    Bool(bool),
}

/// Module descriptor metadata mirroring `vlc_module_begin()` in `wasapi.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WasapiModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub default_loopback: bool,
}

pub const WASAPI_MODULE_DESCRIPTOR: WasapiModuleDescriptor = WasapiModuleDescriptor {
    shortname: "WASAPI",
    description: "Windows Audio Session API input",
    capability: "access",
    score: 0,
    shortcut: "wasapi",
    default_loopback: false,
};

/// Pure-Rust state machine for the WASAPI demux/access instance (`demux_sys_t`).
pub struct WasapiDemux {
    client: Box<dyn AudioClient>,
    capture: Option<Box<dyn AudioCaptureClient>>,
    es_id: u32,
    frame_size: usize,
    caching: VlcTick,
    start_time: VlcTick,
    format: VlcFourcc,
    chans_to_reorder: usize,
    chans_table: [u8; AOUT_CHAN_MAX],
    running: bool,
}

impl WasapiDemux {
    /// Open and configure a WASAPI capture session (`Open` in `wasapi.c`).
    pub fn open(
        enumerator: &mut dyn MmDeviceEnumerator,
        es_out: &mut dyn EsOut,
        location: &str,
        loopback_pref: bool,
        live_caching_ms: i64,
        now_tick: VlcTick,
    ) -> VlcResult<Self> {
        if !location.is_empty() {
            return Err(VlcError::Unsupported(
                "non-default WASAPI device location is not supported".into(),
            ));
        }

        let caching = vlc_tick_from_ms(live_caching_ms);
        let (mut client, loopback) = get_client(enumerator, loopback_pref)?;
        let created = create_es(client.as_mut(), es_out, loopback, caching)?;

        if let Err(e) = client.set_event_handle() {
            es_out.del(created.es_id);
            return Err(e);
        }

        Ok(Self {
            client,
            capture: None,
            es_id: created.es_id,
            frame_size: created.frame_size,
            caching,
            start_time: now_tick,
            format: created.format,
            chans_to_reorder: created.chans_to_reorder,
            chans_table: created.chans_table,
            running: false,
        })
    }

    /// Acquire the capture service and start audio streaming (prologue of `Thread`).
    pub fn start_capture(&mut self) -> VlcResult<()> {
        if self.running {
            return Ok(());
        }
        let capture = self.client.get_service_capture()?;
        self.client.start()?;
        self.capture = Some(capture);
        self.running = true;
        Ok(())
    }

    /// Poll and emit one captured WASAPI packet to `es_out` (body of `Thread` loop).
    ///
    /// Returns `Ok(true)` if a packet was processed, `Ok(false)` if no packet was ready.
    pub fn poll_capture_packet(
        &mut self,
        es_out: &mut dyn EsOut,
        now_tick: VlcTick,
        current_qpc: i64,
        qpc_freq: i64,
    ) -> VlcResult<bool> {
        let capture = self
            .capture
            .as_mut()
            .ok_or_else(|| VlcError::Generic("WASAPI capture not started".into()))?;

        let Some(mut pkt) = capture.get_buffer()? else {
            return Ok(false);
        };

        let now_msf = qpc_to_msftime(current_qpc, qpc_freq)?;
        let delta_msf = now_msf.saturating_sub(pkt.qpc_position);
        let pts = now_tick - vlc_tick_from_msftime(delta_msf);

        es_out.set_pcr(pts);

        let expected_bytes = pkt.frames as usize * self.frame_size;
        if pkt.data.len() >= expected_bytes {
            pkt.data.truncate(expected_bytes);
            if self.chans_to_reorder != 0 {
                reorder_channels(
                    &mut pkt.data,
                    self.chans_to_reorder,
                    &self.chans_table,
                    self.format,
                )?;
            }
            let mut frame = VlcFrame::new(pkt.data);
            frame.nb_samples = pkt.frames;
            frame.pts = pts;
            frame.dts = pts;
            es_out.send(self.es_id, frame)?;
        }

        capture.release_buffer(pkt.frames)?;
        Ok(true)
    }

    /// Stop streaming and release the elementary stream (`Close` in `wasapi.c`).
    pub fn close(&mut self, es_out: &mut dyn EsOut) -> VlcResult<()> {
        if self.running {
            let _ = self.client.stop();
            self.capture = None;
            self.running = false;
        }
        es_out.del(self.es_id);
        Ok(())
    }

    /// Handle demux control queries (`Control` in `wasapi.c`).
    pub fn control(&self, query: DemuxQuery, now_tick: VlcTick) -> DemuxControlReply {
        match query {
            DemuxQuery::GetTime => DemuxControlReply::Tick(now_tick - self.start_time),
            DemuxQuery::GetPtsDelay => DemuxControlReply::Tick(self.caching),
            DemuxQuery::HasUnsupportedMeta
            | DemuxQuery::CanRecord
            | DemuxQuery::CanPause
            | DemuxQuery::CanControlPace
            | DemuxQuery::CanControlRate
            | DemuxQuery::CanSeek => DemuxControlReply::Bool(false),
        }
    }

    pub fn es_id(&self) -> u32 {
        self.es_id
    }

    pub fn frame_size(&self) -> usize {
        self.frame_size
    }

    pub fn caching(&self) -> VlcTick {
        self.caching
    }

    pub fn format(&self) -> VlcFourcc {
        self.format
    }

    pub fn is_running(&self) -> bool {
        self.running
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockClientState {
        init_flags: u32,
        init_bufsize: MsfTime,
        event_set: bool,
        started: bool,
        stopped: bool,
        released: Vec<u32>,
    }

    struct MockCapture {
        packets: VecDeque<CapturedBuffer>,
        state: Rc<RefCell<MockClientState>>,
    }

    impl AudioCaptureClient for MockCapture {
        fn get_buffer(&mut self) -> VlcResult<Option<CapturedBuffer>> {
            Ok(self.packets.pop_front())
        }

        fn release_buffer(&mut self, frames: u32) -> VlcResult<()> {
            self.state.borrow_mut().released.push(frames);
            Ok(())
        }
    }

    struct MockAudioClient {
        mix_format: WaveFormatExtensible,
        packets: VecDeque<CapturedBuffer>,
        state: Rc<RefCell<MockClientState>>,
    }

    impl AudioClient for MockAudioClient {
        fn get_mix_format(&self) -> VlcResult<WaveFormatExtensible> {
            Ok(self.mix_format)
        }

        fn initialize(
            &mut self,
            _share_mode: u32,
            stream_flags: u32,
            buffer_duration: MsfTime,
            _periodicity: MsfTime,
            _format: &WaveFormatExtensible,
        ) -> VlcResult<()> {
            let mut st = self.state.borrow_mut();
            st.init_flags = stream_flags;
            st.init_bufsize = buffer_duration;
            Ok(())
        }

        fn set_event_handle(&mut self) -> VlcResult<()> {
            self.state.borrow_mut().event_set = true;
            Ok(())
        }

        fn get_service_capture(&mut self) -> VlcResult<Box<dyn AudioCaptureClient>> {
            Ok(Box::new(MockCapture {
                packets: std::mem::take(&mut self.packets),
                state: Rc::clone(&self.state),
            }))
        }

        fn start(&mut self) -> VlcResult<()> {
            self.state.borrow_mut().started = true;
            Ok(())
        }

        fn stop(&mut self) -> VlcResult<()> {
            self.state.borrow_mut().stopped = true;
            Ok(())
        }
    }

    struct MockDevice {
        flow: EDataFlow,
        client: Option<Box<dyn AudioClient>>,
    }

    impl MmDevice for MockDevice {
        fn get_data_flow(&self) -> VlcResult<EDataFlow> {
            Ok(self.flow)
        }

        fn activate_audio_client(&mut self) -> VlcResult<Box<dyn AudioClient>> {
            self.client
                .take()
                .ok_or_else(|| VlcError::Generic("client already activated".into()))
        }
    }

    struct MockEnumerator {
        flow: EDataFlow,
        client: Option<Box<dyn AudioClient>>,
    }

    impl MmDeviceEnumerator for MockEnumerator {
        fn get_default_audio_endpoint(
            &mut self,
            _flow: EDataFlow,
            _role: ERole,
        ) -> VlcResult<Box<dyn MmDevice>> {
            Ok(Box::new(MockDevice {
                flow: self.flow,
                client: self.client.take(),
            }))
        }
    }

    #[derive(Default)]
    struct MockEsOut {
        added: Vec<EsFormat>,
        deleted: Vec<u32>,
        pcrs: Vec<VlcTick>,
        frames: Vec<(u32, VlcFrame)>,
    }

    impl EsOut for MockEsOut {
        fn add(&mut self, fmt: &EsFormat) -> VlcResult<u32> {
            self.added.push(fmt.clone());
            Ok(self.added.len() as u32)
        }

        fn del(&mut self, id: u32) {
            self.deleted.push(id);
        }

        fn set_pcr(&mut self, pts: VlcTick) {
            self.pcrs.push(pts);
        }

        fn send(&mut self, id: u32, frame: VlcFrame) -> VlcResult<()> {
            self.frames.push((id, frame));
            Ok(())
        }
    }

    fn stereo_float_format() -> WaveFormatExtensible {
        WaveFormatExtensible {
            format: WaveFormatEx {
                format_tag: WAVE_FORMAT_EXTENSIBLE,
                channels: 2,
                samples_per_sec: 48_000,
                avg_bytes_per_sec: 384_000,
                block_align: 8,
                bits_per_sample: 32,
                cb_size: WAVE_FORMAT_EXTENSIBLE_EXTRA_SIZE,
            },
            valid_bits_per_sample: 32,
            channel_mask: WAVE_SPEAKER_FRONT_LEFT | WAVE_SPEAKER_FRONT_RIGHT,
            sub_format: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
        }
    }

    #[test]
    fn wave_extensible_decodes_pcm_and_float() {
        let flt = vlc_from_wave(&stereo_float_format()).expect("float mix format");
        assert_eq!(flt.sample_format.format, VLC_CODEC_FL32);
        assert_eq!(flt.sample_format.rate, 48_000);
        assert_eq!(flt.sample_format.channels, 2);
        assert_eq!(flt.chans_to_reorder, 0);

        let mut s24_in_32 = stereo_float_format();
        s24_in_32.sub_format = KSDATAFORMAT_SUBTYPE_PCM;
        s24_in_32.valid_bits_per_sample = 24;
        let dec = vlc_from_wave(&s24_in_32).expect("s24l32 format");
        assert_eq!(dec.sample_format.format, VLC_CODEC_S24L32);
    }

    #[test]
    fn channel_reorder_5_1_wave_to_vlc() {
        let mask = WAVE_SPEAKER_FRONT_LEFT
            | WAVE_SPEAKER_FRONT_RIGHT
            | WAVE_SPEAKER_FRONT_CENTER
            | WAVE_SPEAKER_LOW_FREQUENCY
            | WAVE_SPEAKER_BACK_LEFT
            | WAVE_SPEAKER_BACK_RIGHT;
        let phys = windows_speakers_to_vlc(mask);
        let (count, table) = check_channel_reorder(&VLC_WAVE_CHANNEL_ORDER, phys);
        assert_eq!(count, 6);
        // WAVE order [L, R, C, LFE, RL, RR] -> VLC order [L, R, RL, RR, C, LFE]
        assert_eq!(&table[..6], &[0, 1, 4, 5, 2, 3]);

        // Reorder one 16-bit 6-channel frame: [1, 2, 3, 4, 5, 6] -> [1, 2, 5, 6, 3, 4]
        let mut buf = Vec::with_capacity(12);
        for s in 1i16..=6 {
            buf.extend_from_slice(&s.to_le_bytes());
        }
        reorder_channels(&mut buf, count, &table, VLC_CODEC_S16N).unwrap();
        let out: Vec<i16> = buf
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(out, vec![1, 2, 5, 6, 3, 4]);
    }

    #[test]
    fn qpc_and_msftime_conversions() {
        assert_eq!(msftime_from_vlc_tick(1_000), 10_000);
        assert_eq!(vlc_tick_from_msftime(10_000), 1_000);
        assert_eq!(qpc_to_msftime(12_345_678, 10_000_000).unwrap(), 12_345_678);
        // 3.5 seconds at 2 MHz -> 35_000_000 in 100ns units
        assert_eq!(qpc_to_msftime(7_000_000, 2_000_000).unwrap(), 35_000_000);
    }

    #[test]
    fn open_poll_control_and_close_lifecycle() {
        let mut packets = VecDeque::new();
        packets.push_back(CapturedBuffer {
            data: vec![0u8; 16], // 2 stereo f32 frames
            frames: 2,
            flags: 0,
            qpc_position: 9_990_000,
        });

        let state = Rc::new(RefCell::new(MockClientState::default()));
        let client = MockAudioClient {
            mix_format: stereo_float_format(),
            packets,
            state: Rc::clone(&state),
        };

        let mut enumerator = MockEnumerator {
            flow: EDataFlow::Capture,
            client: Some(Box::new(client)),
        };
        let mut es_out = MockEsOut::default();

        let mut demux = WasapiDemux::open(
            &mut enumerator,
            &mut es_out,
            "",
            false,
            300,
            1_000_000,
        )
        .expect("open wasapi demux");

        assert_eq!(state.borrow().init_flags, AUDCLNT_STREAMFLAGS_EVENTCALLBACK);
        assert_eq!(state.borrow().init_bufsize, 0);
        assert!(state.borrow().event_set);
        assert_eq!(demux.frame_size(), 8);
        assert_eq!(demux.caching(), vlc_tick_from_ms(300));
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay, 1_500_000),
            DemuxControlReply::Tick(300_000)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetTime, 1_500_000),
            DemuxControlReply::Tick(500_000)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek, 1_500_000),
            DemuxControlReply::Bool(false)
        );

        demux.start_capture().unwrap();
        assert!(state.borrow().started);
        let processed = demux
            .poll_capture_packet(&mut es_out, 2_000_000, 10_000_000, 10_000_000)
            .unwrap();
        assert!(processed);
        assert_eq!(state.borrow().released, vec![2]);
        assert_eq!(es_out.pcrs, vec![1_999_000]);
        assert_eq!(es_out.frames.len(), 1);
        assert_eq!(es_out.frames[0].1.nb_samples, 2);
        assert_eq!(es_out.frames[0].1.pts, 1_999_000);

        demux.close(&mut es_out).unwrap();
        assert!(state.borrow().stopped);
        assert!(!demux.is_running());
        assert_eq!(es_out.deleted, vec![1]);
    }
}
