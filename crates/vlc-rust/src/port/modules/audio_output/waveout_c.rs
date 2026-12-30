//! Pure-Rust port of `videolan/vlc` `modules/audio_output/waveout.c`.
//!
//! Original upstream provenance:
//! - File: `modules/audio_output/waveout.c`
//! - Copyright (C) 2001-2009 VLC authors and VideoLAN
//! - Authors: Gildas Bazin, André Weber
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the Windows WaveOut audio output state machine,
//! format negotiation (`WAVEFORMATEX` / `WAVEFORMATEXTENSIBLE`), channel-mask
//! mapping and reordering, device enumeration and matching, buffer queue
//! lifecycle (`play`, `clean`, `flush`, `drain`, `pause`), and software/hardware
//! volume & mute control in 100% safe, self-contained Rust.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

// ============================================================================
// Codec FourCCs & Audio Constants
// ============================================================================

/// S/PDIF little-endian compressed audio (`VLC_CODEC_SPDIFL`).
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdl");
/// 32-bit IEEE float PCM little-endian (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// 16-bit signed integer PCM little-endian (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Frame size in samples (`#define FRAME_SIZE 4096`).
pub const FRAME_SIZE: usize = 4096;

/// Standard S/PDIF frame byte size (`AOUT_SPDIF_SIZE`).
pub const AOUT_SPDIF_SIZE: usize = 6144;

/// Standard AC-3/A52 samples per S/PDIF frame (`A52_FRAME_NB`).
pub const A52_FRAME_NB: u32 = 1536;

/// Maximum channel count supported by VLC channel tables (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// Windows WaveMapper sentinel device ID (`WAVE_MAPPER`).
pub const WAVE_MAPPER: u32 = u32::MAX;

/// Volume capability bit in `WAVEOUTCAPS.dwSupport` (`WAVECAPS_VOLUME`).
pub const WAVECAPS_VOLUME: u32 = 0x0004;

/// `waveOutOpen` format query probe flag (`WAVE_FORMAT_QUERY`).
pub const WAVE_FORMAT_QUERY: u32 = 0x0001;

/// `waveOutOpen` callback function flag (`CALLBACK_FUNCTION`).
pub const CALLBACK_FUNCTION: u32 = 0x0003_0000;

/// WaveOut completion callback message (`WOM_DONE`).
pub const WOM_DONE: u32 = 0x03BD;

/// `MMTIME` sample counter type (`TIME_SAMPLES`).
pub const TIME_SAMPLES: u32 = 0x0002;

/// Volume polling interval when paused (`VLC_TICK_FROM_MS(200)`).
pub const VOLUME_POLL_INTERVAL: VlcTick = vlc_tick_from_ms(200);

/// Scale factor used by `waveOutSetVolume`/`waveOutGetVolume` (`0x7fff.fp0`).
pub const WAVEOUT_VOLUME_SCALE: f32 = 32767.9375; // 0x7fff.fp0

/// Module defaults matching `vlc_module_begin()` in `waveout.c`.
pub const WAVEOUT_DEFAULT_DEVICE: &str = "wavemapper";
pub const WAVEOUT_DEFAULT_DEVICE_DESC: &str = "Microsoft Soundmapper";
pub const WAVEOUT_DEFAULT_VOLUME: f32 = 1.0;
pub const WAVEOUT_MIN_VOLUME: f32 = 0.0;
pub const WAVEOUT_MAX_VOLUME: f32 = 2.0;
pub const WAVEOUT_DEFAULT_FLOAT32: bool = true;
pub const WAVEOUT_DEFAULT_CHANNELS: usize = 9;
pub const WAVEOUT_MIN_CHANNELS: usize = 1;
pub const WAVEOUT_MAX_CHANNELS: usize = 9;

// ============================================================================
// Wave Format Tags, GUIDs & Extensible Headers
// ============================================================================

pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
pub const WAVE_FORMAT_DOLBY_AC3_SPDIF: u16 = 0x0092;
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// `sizeof(WAVEFORMATEXTENSIBLE) - sizeof(WAVEFORMATEX)` on Win32 = 22 bytes.
pub const WAVEFORMATEXTENSIBLE_CB_SIZE: u16 = 22;

/// Windows `GUID` structure.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

pub const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT: Guid = Guid::new(
    WAVE_FORMAT_IEEE_FLOAT as u32,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

pub const KSDATAFORMAT_SUBTYPE_PCM: Guid = Guid::new(
    WAVE_FORMAT_PCM as u32,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

pub const KSDATAFORMAT_SUBTYPE_DOLBY_AC3_SPDIF: Guid = Guid::new(
    WAVE_FORMAT_DOLBY_AC3_SPDIF as u32,
    0x0000,
    0x0010,
    [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
);

/// Win32 `WAVEFORMATEX`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
}

/// Win32 `WAVEFORMATEXTENSIBLE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatExtensible {
    pub format: WaveFormatEx,
    /// Represents the `Samples` union (`wValidBitsPerSample` / `wSamplesPerBlock`).
    pub valid_bits_per_sample: u16,
    pub channel_mask: u32,
    pub sub_format: Guid,
}

// ============================================================================
// VLC Audio Channel Masks & Windows Speaker Mapping
// ============================================================================

/// VLC physical channel bitmap flags.
pub type VlcChannelMask = u32;

pub const AOUT_CHAN_CENTER: VlcChannelMask = 0x0001;
pub const AOUT_CHAN_LEFT: VlcChannelMask = 0x0002;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = 0x0004;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 0x0010;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 0x0020;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = 0x0200;
pub const AOUT_CHAN_LFE: VlcChannelMask = 0x1000;

pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_2_1: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_7_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_8_1: VlcChannelMask = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

/// `wav_chans_map[1 + 9]` from `Start()` in `waveout.c`.
pub const WAV_CHANS_MAP: [VlcChannelMask; 10] = [
    AOUT_CHANS_MONO,
    AOUT_CHANS_MONO,
    AOUT_CHANS_STEREO,
    AOUT_CHANS_2_1,
    AOUT_CHANS_4_0,
    AOUT_CHANS_4_1,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_0,
    AOUT_CHANS_7_1,
    AOUT_CHANS_8_1,
];

/// Windows `SPEAKER_*` channel bitmask constants.
pub const SPEAKER_FRONT_LEFT: u32 = 0x1;
pub const SPEAKER_FRONT_RIGHT: u32 = 0x2;
pub const SPEAKER_FRONT_CENTER: u32 = 0x4;
pub const SPEAKER_LOW_FREQUENCY: u32 = 0x8;
pub const SPEAKER_BACK_LEFT: u32 = 0x10;
pub const SPEAKER_BACK_RIGHT: u32 = 0x20;
pub const SPEAKER_BACK_CENTER: u32 = 0x100;
pub const SPEAKER_SIDE_LEFT: u32 = 0x200;
pub const SPEAKER_SIDE_RIGHT: u32 = 0x400;

/// Standard VLC channel order (`pi_vlc_chan_order_wg4`).
pub const VLC_CHAN_ORDER_WG4: [VlcChannelMask; AOUT_CHAN_MAX] = [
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

/// Windows WAVE speaker order (`vlc_wave_channel_order`).
pub const VLC_WAVE_CHANNEL_ORDER: [VlcChannelMask; AOUT_CHAN_MAX] = [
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

/// Converts VLC physical channel bitmap to Windows `dwChannelMask` (`VLCToWindowsSpeakers`).
pub const fn vlc_to_windows_speakers(channels: VlcChannelMask) -> u32 {
    let mut mask = 0u32;
    if (channels & AOUT_CHAN_LEFT) != 0 {
        mask |= SPEAKER_FRONT_LEFT;
    }
    if (channels & AOUT_CHAN_RIGHT) != 0 {
        mask |= SPEAKER_FRONT_RIGHT;
    }
    if (channels & AOUT_CHAN_CENTER) != 0 {
        mask |= SPEAKER_FRONT_CENTER;
    }
    if (channels & AOUT_CHAN_LFE) != 0 {
        mask |= SPEAKER_LOW_FREQUENCY;
    }
    if (channels & AOUT_CHAN_REARLEFT) != 0 {
        mask |= SPEAKER_BACK_LEFT;
    }
    if (channels & AOUT_CHAN_REARRIGHT) != 0 {
        mask |= SPEAKER_BACK_RIGHT;
    }
    if (channels & AOUT_CHAN_REARCENTER) != 0 {
        mask |= SPEAKER_BACK_CENTER;
    }
    if (channels & AOUT_CHAN_MIDDLELEFT) != 0 {
        mask |= SPEAKER_SIDE_LEFT;
    }
    if (channels & AOUT_CHAN_MIDDLERIGHT) != 0 {
        mask |= SPEAKER_SIDE_RIGHT;
    }
    mask
}

/// Counts active channels in a physical channel mask (`aout_FormatNbChannels`).
pub const fn aout_format_nb_channels(physical_channels: VlcChannelMask) -> usize {
    physical_channels.count_ones() as usize
}

/// Computes the channel permutation table (`aout_CheckChannelReorder`).
/// Returns the number of channels if reordering is required, or `0` if identity.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[VlcChannelMask]>,
    chans_out: &[VlcChannelMask],
    mask: VlcChannelMask,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let in_order = chans_in.unwrap_or(&VLC_CHAN_ORDER_WG4);

    let mut active_in = Vec::with_capacity(AOUT_CHAN_MAX);
    for &c in in_order {
        if (mask & c) != 0 {
            active_in.push(c);
        }
    }

    let mut active_out = Vec::with_capacity(AOUT_CHAN_MAX);
    for &c in chans_out {
        if (mask & c) != 0 {
            active_out.push(c);
        }
    }

    let count = active_in.len().min(active_out.len()).min(AOUT_CHAN_MAX);
    if count == 0 {
        return 0;
    }

    let mut needs_reorder = false;
    for (i, &in_chan) in active_in.iter().take(count).enumerate() {
        if let Some(out_idx) = active_out.iter().take(count).position(|&c| c == in_chan) {
            table[i] = out_idx as u8;
            if out_idx != i {
                needs_reorder = true;
            }
        } else {
            table[i] = i as u8;
        }
    }

    if needs_reorder { count as u8 } else { 0 }
}

/// Reorders interleaved audio samples in-place (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chan_table: &[u8; AOUT_CHAN_MAX],
    format: VlcFourcc,
) {
    let ch = channels as usize;
    if ch == 0 || ch > AOUT_CHAN_MAX {
        return;
    }
    let sample_size = match format {
        f if f == VLC_CODEC_FL32 => 4usize,
        f if f == VLC_CODEC_S16N => 2usize,
        _ => return,
    };
    let frame_bytes = ch * sample_size;
    if frame_bytes == 0 || buf.len() < frame_bytes {
        return;
    }

    let mut scratch = [0u8; AOUT_CHAN_MAX * 4];
    for frame in buf.chunks_exact_mut(frame_bytes) {
        scratch[..frame_bytes].copy_from_slice(frame);
        for src_ch in 0..ch {
            let dst_ch = chan_table[src_ch] as usize;
            if dst_ch < ch {
                let src_off = src_ch * sample_size;
                let dst_off = dst_ch * sample_size;
                frame[dst_off..dst_off + sample_size]
                    .copy_from_slice(&scratch[src_off..src_off + sample_size]);
            }
        }
    }
}

// ============================================================================
// Sample Format & Channel Type
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub physical_channels: VlcChannelMask,
    pub rate: u32,
    pub bytes_per_frame: usize,
    pub frame_length: u32,
    pub channel_type: AudioChannelType,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_S16N,
            physical_channels: AOUT_CHANS_STEREO,
            rate: 44_100,
            bytes_per_frame: 4,
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        }
    }
}

impl AudioSampleFormat {
    /// Returns true if the format represents compressed S/PDIF (`AOUT_FMT_SPDIF`).
    pub fn is_spdif(&self) -> bool {
        self.format == VLC_CODEC_SPDIFL
    }

    /// Computes `bytes_per_frame` and `frame_length` (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        let nb_channels = aout_format_nb_channels(self.physical_channels);
        let bits = match self.format {
            f if f == VLC_CODEC_FL32 => 32usize,
            f if f == VLC_CODEC_S16N => 16usize,
            f if f == VLC_CODEC_SPDIFL => 16usize,
            _ => 16usize,
        };
        if self.format == VLC_CODEC_SPDIFL {
            self.bytes_per_frame = AOUT_SPDIF_SIZE;
            self.frame_length = A52_FRAME_NB;
        } else {
            self.bytes_per_frame = (bits / 8) * nb_channels;
            self.frame_length = 1;
        }
    }
}

// ============================================================================
// MMSYSTEM Types & Error Codes
// ============================================================================

/// Win32 `MMRESULT` codes used by WaveOut calls.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MmResult {
    NoError,
    Error,
    BadDeviceId,
    Allocated,
    InvalHandle,
    NoDriver,
    NoMem,
    NotSupported,
    InvalParam,
    BadFormat,
    StillPlaying,
    Unprepared,
    Other(u32),
}

impl MmResult {
    pub const fn code(self) -> u32 {
        match self {
            Self::NoError => 0,
            Self::Error => 1,
            Self::BadDeviceId => 2,
            Self::Allocated => 4,
            Self::InvalHandle => 5,
            Self::NoDriver => 6,
            Self::NoMem => 7,
            Self::NotSupported => 8,
            Self::InvalParam => 11,
            Self::BadFormat => 32,
            Self::StillPlaying => 33,
            Self::Unprepared => 34,
            Self::Other(c) => c,
        }
    }
}

/// Win32 `WAVEOUTCAPS`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WaveOutCaps {
    pub mid: u16,
    pub pid: u16,
    pub driver_version: u16,
    pub pname: String,
    pub formats: u32,
    pub channels: u16,
    pub support: u32,
}

/// Win32 `MMTIME`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmTime {
    pub w_type: u32,
    pub sample: u32,
}

/// Opaque safe handle representing `HWAVEOUT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WaveOutHandle(pub u64);

/// Tag stored in `WAVEHDR.dwUser` (`(DWORD_PTR)p_buffer` or `(DWORD_PTR)1`).
#[derive(Debug, Clone, PartialEq)]
pub enum WaveHdrUser {
    Silence,
    Frame(VlcFrame),
}

/// Mirrors `struct lkwavehdr` (`WAVEHDR` + linked node / buffer payload).
#[derive(Debug, Clone, PartialEq)]
pub struct LkWaveHdr {
    pub data: Vec<u8>,
    pub buffer_length: u32,
    pub user: WaveHdrUser,
    pub flags: u32,
    pub prepared: bool,
}

impl LkWaveHdr {
    pub fn new_for_frame(data: Vec<u8>, frame: Option<VlcFrame>) -> Self {
        let len = data.len() as u32;
        Self {
            data,
            buffer_length: len,
            user: match frame {
                Some(f) => WaveHdrUser::Frame(f),
                None => WaveHdrUser::Silence,
            },
            flags: 0,
            prepared: false,
        }
    }
}

// ============================================================================
// Device Naming & Enumeration
// ============================================================================

/// Formats a device ID/description string matching `L"%ls ($%x,$%x)"`.
pub fn format_waveout_device_name(caps: &WaveOutCaps) -> String {
    format!("{} (${:x},${:x})", caps.pname, caps.mid, caps.pid)
}

/// Enumerates WaveOut devices (`ReloadWaveoutDevices`), always prepending
/// `("wavemapper", "Microsoft Soundmapper")`.
pub fn reload_waveout_devices<B: WaveOutBackend>(backend: &B) -> Vec<(String, String)> {
    let nb_devices = backend.get_num_devs();
    let mut devices = Vec::with_capacity(nb_devices as usize + 1);
    devices.push((
        WAVEOUT_DEFAULT_DEVICE.to_string(),
        WAVEOUT_DEFAULT_DEVICE_DESC.to_string(),
    ));

    for i in 0..nb_devices {
        if let Ok(caps) = backend.get_dev_caps(i) {
            let formatted = format_waveout_device_name(&caps);
            devices.push((formatted.clone(), formatted));
        }
    }

    devices
}

/// Resolves a configured device name to its WaveOut device index (`findDeviceID`).
/// Returns `WAVE_MAPPER` if `device_name` is `None` or not found.
pub fn find_device_id<B: WaveOutBackend>(backend: &B, device_name: Option<&str>) -> u32 {
    let Some(target) = device_name else {
        return WAVE_MAPPER;
    };

    let wave_devices = backend.get_num_devs();
    for i in 0..wave_devices {
        if let Ok(caps) = backend.get_dev_caps(i) {
            let u8_name = format_waveout_device_name(&caps);
            if u8_name.eq_ignore_ascii_case(target) {
                return i;
            }
        }
    }

    WAVE_MAPPER
}

/// Converts a sample count and sample rate into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

// ============================================================================
// Safe Backend & Report Abstractions
// ============================================================================

/// Safe abstraction over Win32 `mmsystem` WaveOut functions.
pub trait WaveOutBackend {
    fn get_num_devs(&self) -> u32;
    fn get_dev_caps(&self, device_id: u32) -> Result<WaveOutCaps, MmResult>;
    fn open(
        &mut self,
        device_id: u32,
        format: &WaveFormatExtensible,
        probe: bool,
    ) -> Result<Option<WaveOutHandle>, MmResult>;
    fn close(&mut self, handle: WaveOutHandle) -> MmResult;
    fn reset(&mut self, handle: WaveOutHandle) -> MmResult;
    fn pause(&mut self, handle: WaveOutHandle) -> MmResult;
    fn restart(&mut self, handle: WaveOutHandle) -> MmResult;
    fn prepare_header(&mut self, handle: WaveOutHandle, hdr: &mut LkWaveHdr) -> MmResult;
    fn unprepare_header(&mut self, handle: WaveOutHandle, hdr: &mut LkWaveHdr) -> MmResult;
    fn write(&mut self, handle: WaveOutHandle, hdr: &LkWaveHdr) -> MmResult;
    fn get_volume(&self, handle: WaveOutHandle) -> Result<u32, MmResult>;
    fn set_volume(&mut self, handle: WaveOutHandle, vol: u32) -> MmResult;
    fn get_position(&self, handle: WaveOutHandle, w_type: u32) -> Result<MmTime, MmResult>;
}

/// Configuration variables read/updated by the WaveOut module.
#[derive(Debug, Clone, PartialEq)]
pub struct WaveOutConfig {
    pub audio_device: String,
    pub volume: f32,
    pub float32: bool,
    pub audio_channels: usize,
    pub spdif: bool,
    pub mute: bool,
    pub volume_save: bool,
}

impl Default for WaveOutConfig {
    fn default() -> Self {
        Self {
            audio_device: WAVEOUT_DEFAULT_DEVICE.to_string(),
            volume: WAVEOUT_DEFAULT_VOLUME,
            float32: WAVEOUT_DEFAULT_FLOAT32,
            audio_channels: WAVEOUT_DEFAULT_CHANNELS,
            spdif: false,
            mute: false,
            volume_save: false,
        }
    }
}

/// Events/reports emitted to VLC's audio output core (`aout_*Report` / `aout_GainRequest`).
#[derive(Debug, Clone, PartialEq)]
pub enum AoutEvent {
    VolumeReport(f32),
    MuteReport(bool),
    GainRequest(f32),
    DeviceReport(Option<String>),
    HotplugReport { id: String, name: String },
    RestartRequest(bool),
    DrainedReport,
    Log { level: LogLevel, message: String },
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Dbg,
    Warn,
    Err,
}

// ============================================================================
// WaveOut Module State Machine (`aout_sys_t`)
// ============================================================================

#[derive(Debug)]
struct SharedQueueState {
    frames: usize,
    draining: bool,
    f_volume: f32,
    b_mute: bool,
    free_list: Vec<LkWaveHdr>,
}

/// Pure-Rust port of `struct aout_sys_t` + `audio_output_t` wrapper.
pub struct WaveOutSys<B: WaveOutBackend> {
    pub backend: B,
    pub config: WaveOutConfig,
    pub h_waveout: Option<WaveOutHandle>,
    pub waveformat: WaveFormatExtensible,
    pub i_repeat_counter: i32,
    pub i_buffer_size: usize,
    pub i_rate: u32,
    pub silence_buffer: Vec<u8>,
    pub b_spdif: bool,
    pub b_soft: bool,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    pub format: VlcFourcc,
    pub i_played_length: VlcTick,
    pub volume_poll_armed: bool,
    pub volume_poll_interval: VlcTick,
    pub events: Vec<AoutEvent>,
    shared: Arc<(Mutex<SharedQueueState>, Condvar)>,
}

impl<B: WaveOutBackend> WaveOutSys<B> {
    /// Allocates and initializes the WaveOut output (`Open`).
    pub fn open(backend: B, config: WaveOutConfig) -> Self {
        let f_volume = config.volume;
        let b_mute = config.mute;

        let shared = Arc::new((
            Mutex::new(SharedQueueState {
                frames: 0,
                draining: false,
                f_volume,
                b_mute,
                free_list: Vec::new(),
            }),
            Condvar::new(),
        ));

        let mut sys = Self {
            backend,
            config,
            h_waveout: None,
            waveformat: WaveFormatExtensible::default(),
            i_repeat_counter: 0,
            i_buffer_size: 0,
            i_rate: 0,
            silence_buffer: Vec::new(),
            b_spdif: false,
            b_soft: true,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            format: VlcFourcc::default(),
            i_played_length: 0,
            volume_poll_armed: false,
            volume_poll_interval: VOLUME_POLL_INTERVAL,
            events: Vec::new(),
            shared,
        };

        sys.events.push(AoutEvent::MuteReport(b_mute));
        sys.events.push(AoutEvent::VolumeReport(f_volume));

        // WaveOut does not support hot-plug events so list devices at startup.
        let devices = reload_waveout_devices(&sys.backend);
        for (id, name) in devices {
            sys.events.push(AoutEvent::HotplugReport { id, name });
        }

        let dev = if sys.config.audio_device.is_empty() {
            None
        } else {
            Some(sys.config.audio_device.clone())
        };
        sys.events.push(AoutEvent::DeviceReport(dev));

        sys
    }

    /// Closes the module (`Close`).
    pub fn close(&mut self) {
        self.volume_poll_armed = false;
        self.config.audio_device.clear();
        self.silence_buffer.clear();
    }

    /// Starts audio playback and opens the WaveOut device (`Start`).
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if aout_format_nb_channels(fmt.physical_channels) == 0 {
            return Err(VlcError::Generic("zero audio channels".to_string()));
        }

        if let Ok(mut guard) = self.shared.0.lock() {
            guard.draining = false;
        }
        self.b_soft = true;

        let dev_opt = if self.config.audio_device.is_empty() {
            None
        } else {
            Some(self.config.audio_device.clone())
        };
        let devid = find_device_id(&self.backend, dev_opt.as_deref());

        if devid == WAVE_MAPPER {
            if let Some(ref dev) = dev_opt {
                if !dev.eq_ignore_ascii_case(WAVEOUT_DEFAULT_DEVICE) {
                    self.log(
                        LogLevel::Warn,
                        format!(
                            "configured audio device '{dev}' not available, using default instead"
                        ),
                    );
                }
            }
        }

        let caps = self.backend.get_dev_caps(devid).ok();
        if let Some(ref c) = caps {
            self.log(LogLevel::Dbg, format!("Drivername: {}", c.pname));
            self.log(
                LogLevel::Dbg,
                format!(
                    "Driver Version: {}.{}",
                    (c.driver_version >> 8) & 255,
                    c.driver_version & 255
                ),
            );
            self.log(
                LogLevel::Dbg,
                format!("Manufacturer identifier: 0x{:x}", c.mid),
            );
            self.log(LogLevel::Dbg, format!("Product identifier: 0x{:x}", c.pid));
        }

        // Attempt S/PDIF pass-through if requested and enabled.
        if fmt.is_spdif() && self.config.spdif {
            let nb = aout_format_nb_channels(fmt.physical_channels);
            if self
                .open_wave_out(
                    devid,
                    VLC_CODEC_SPDIFL,
                    fmt.physical_channels,
                    nb,
                    fmt.rate,
                    false,
                )
                .is_ok()
            {
                fmt.format = VLC_CODEC_SPDIFL;
                fmt.bytes_per_frame = AOUT_SPDIF_SIZE;
                fmt.frame_length = A52_FRAME_NB;
                self.i_buffer_size = fmt.bytes_per_frame;
                self.b_spdif = true;
            } else {
                self.log(
                    LogLevel::Err,
                    "cannot open waveout audio device for spdif fallback to PCM",
                );
            }
        }

        if fmt.format != VLC_CODEC_SPDIFL {
            fmt.format = if self.config.float32 {
                VLC_CODEC_FL32
            } else {
                VLC_CODEC_S16N
            };

            let max_chan = self
                .config
                .audio_channels
                .clamp(WAVEOUT_MIN_CHANNELS, WAVEOUT_MAX_CHANNELS);
            let mut i_channels = aout_format_nb_channels(fmt.physical_channels).min(max_chan);

            let mut opened = false;
            while i_channels > 0 {
                fmt.physical_channels = WAV_CHANS_MAP[i_channels];
                self.log(LogLevel::Dbg, format!("Trying {i_channels} channels"));

                if self
                    .open_wave_out_pcm(
                        devid,
                        &mut fmt.format,
                        fmt.physical_channels,
                        i_channels,
                        fmt.rate,
                        false,
                    )
                    .is_ok()
                {
                    opened = true;
                    break;
                }
                i_channels -= 1;
            }

            if !opened {
                self.log(
                    LogLevel::Err,
                    "Waveout couldn't find appropriate channel mapping",
                );
                return Err(VlcError::Generic(
                    "Waveout couldn't find appropriate channel mapping".to_string(),
                ));
            }

            fmt.prepare();
            self.i_buffer_size = FRAME_SIZE * fmt.bytes_per_frame;

            if let Some(ref c) = caps {
                if (c.support & WAVECAPS_VOLUME) != 0 {
                    self.events.push(AoutEvent::GainRequest(1.0));
                    self.b_soft = false;
                }
            }

            let current_mute = self
                .shared
                .0
                .lock()
                .map(|g| g.b_mute)
                .unwrap_or(self.config.mute);
            let _ = self.mute_set(current_mute);
            self.b_spdif = false;
        }

        self.i_rate = fmt.rate;

        if let Some(handle) = self.h_waveout {
            let _ = self.backend.reset(handle);
        }

        self.silence_buffer = vec![0u8; self.i_buffer_size];
        self.i_repeat_counter = 0;

        self.i_played_length = 0;
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.frames = 0;
            guard.free_list.clear();
        }

        fmt.channel_type = AudioChannelType::Bitmap;
        Ok(())
    }

    /// Configures `WAVEFORMATEXTENSIBLE` and opens the WaveOut device (`OpenWaveOut`).
    pub fn open_wave_out(
        &mut self,
        device_id: u32,
        format: VlcFourcc,
        mut channels: VlcChannelMask,
        mut nb_channels: usize,
        rate: u32,
        probe: bool,
    ) -> VlcResult<()> {
        let (bits_per_sample, format_tag, sub_format) = match format {
            f if f == VLC_CODEC_SPDIFL => {
                nb_channels = 2;
                channels = AOUT_CHANS_STEREO;
                (
                    16u16,
                    WAVE_FORMAT_DOLBY_AC3_SPDIF,
                    KSDATAFORMAT_SUBTYPE_DOLBY_AC3_SPDIF,
                )
            }
            f if f == VLC_CODEC_FL32 => {
                (32u16, WAVE_FORMAT_IEEE_FLOAT, KSDATAFORMAT_SUBTYPE_IEEE_FLOAT)
            }
            f if f == VLC_CODEC_S16N => (16u16, WAVE_FORMAT_PCM, KSDATAFORMAT_SUBTYPE_PCM),
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported waveOut codec {format}"
                )));
            }
        };

        let block_align = (bits_per_sample / 8) * nb_channels as u16;
        let avg_bytes_per_sec = rate.saturating_mul(block_align as u32);
        let (final_tag, cb_size) = if nb_channels <= 2 {
            (format_tag, 0u16)
        } else {
            (WAVE_FORMAT_EXTENSIBLE, WAVEFORMATEXTENSIBLE_CB_SIZE)
        };

        self.waveformat = WaveFormatExtensible {
            format: WaveFormatEx {
                format_tag: final_tag,
                channels: nb_channels as u16,
                samples_per_sec: rate,
                avg_bytes_per_sec,
                block_align,
                bits_per_sample,
                cb_size,
            },
            valid_bits_per_sample: bits_per_sample,
            channel_mask: vlc_to_windows_speakers(channels),
            sub_format,
        };

        if !probe {
            self.log(LogLevel::Dbg, format!("OpenWaveDevice-ID: {device_id}"));
            self.log(
                LogLevel::Dbg,
                format!(
                    "waveformat.Format.wFormatTag = {}",
                    self.waveformat.format.format_tag
                ),
            );
            self.log(
                LogLevel::Dbg,
                format!(
                    "waveformat.Format.nChannels = {}",
                    self.waveformat.format.channels
                ),
            );
            self.log(
                LogLevel::Dbg,
                format!(
                    "waveformat.Format.nSamplesPerSec = {}",
                    self.waveformat.format.samples_per_sec
                ),
            );
            self.log(
                LogLevel::Dbg,
                format!("waveformat.dwChannelMask = {}", self.waveformat.channel_mask),
            );
        }

        match self.backend.open(device_id, &self.waveformat, probe) {
            Ok(handle) => {
                if !probe {
                    self.h_waveout = handle;
                }
            }
            Err(MmResult::BadFormat) => {
                self.log(LogLevel::Warn, "waveOutOpen failed WAVERR_BADFORMAT");
                return Err(VlcError::Generic("WAVERR_BADFORMAT".to_string()));
            }
            Err(MmResult::Allocated) => {
                self.log(LogLevel::Warn, "waveOutOpen failed WAVERR_ALLOCATED");
                return Err(VlcError::Generic("MMSYSERR_ALLOCATED".to_string()));
            }
            Err(_) => {
                self.log(LogLevel::Warn, "waveOutOpen failed");
                return Err(VlcError::Generic("waveOutOpen failed".to_string()));
            }
        }

        self.chans_to_reorder = aout_check_channel_reorder(
            None,
            &VLC_WAVE_CHANNEL_ORDER,
            channels,
            &mut self.chan_table,
        );
        if self.chans_to_reorder != 0 {
            self.log(LogLevel::Dbg, "channel reordering needed");
        }
        self.format = format;

        Ok(())
    }

    /// Tries float32 (if enabled) and falls back to 16-bit PCM (`OpenWaveOutPCM`).
    pub fn open_wave_out_pcm(
        &mut self,
        device_id: u32,
        format: &mut VlcFourcc,
        channels: VlcChannelMask,
        nb_channels: usize,
        rate: u32,
        probe: bool,
    ) -> VlcResult<()> {
        let use_float32 = self.config.float32;
        if use_float32
            && self
                .open_wave_out(device_id, VLC_CODEC_FL32, channels, nb_channels, rate, probe)
                .is_ok()
        {
            *format = VLC_CODEC_FL32;
            return Ok(());
        }

        self.open_wave_out(device_id, VLC_CODEC_S16N, channels, nb_channels, rate, probe)?;
        *format = VLC_CODEC_S16N;
        Ok(())
    }

    /// Prepares and writes a single `LkWaveHdr` to the WaveOut device (`PlayWaveOut`).
    pub fn play_wave_out(
        &mut self,
        handle: WaveOutHandle,
        buffer: Option<VlcFrame>,
        spdif: bool,
    ) -> VlcResult<LkWaveHdr> {
        let payload = if let Some(ref frame) = buffer {
            if spdif {
                let copy_len = frame.data.len().min(self.silence_buffer.len());
                self.silence_buffer[..copy_len].copy_from_slice(&frame.data[..copy_len]);
                self.i_repeat_counter = 2;
            }
            frame.data.clone()
        } else {
            if self.i_repeat_counter > 0 {
                self.i_repeat_counter -= 1;
                if self.i_repeat_counter == 0 {
                    self.silence_buffer.fill(0);
                }
            }
            self.silence_buffer.clone()
        };

        let mut hdr = LkWaveHdr::new_for_frame(payload, buffer);

        if self.backend.prepare_header(handle, &mut hdr) != MmResult::NoError {
            self.log(LogLevel::Err, "waveOutPrepareHeader failed");
            return Err(VlcError::Io("waveOutPrepareHeader failed".to_string()));
        }

        if self.backend.write(handle, &hdr) != MmResult::NoError {
            self.log(LogLevel::Err, "waveOutWrite failed");
            let _ = self.backend.unprepare_header(handle, &mut hdr);
            return Err(VlcError::Io("waveOutWrite failed".to_string()));
        }

        Ok(hdr)
    }

    /// Submits an audio block for playback (`Play`).
    /// Returns the submitted `LkWaveHdr` so callers/drivers can return it via `wave_out_callback`.
    pub fn play(&mut self, mut block: Option<VlcFrame>, _date: VlcTick) -> VlcResult<LkWaveHdr> {
        let handle = self
            .h_waveout
            .ok_or_else(|| VlcError::Generic("waveOut handle not open".to_string()))?;

        if let Some(ref mut b) = block {
            if self.chans_to_reorder != 0 {
                aout_channel_reorder(
                    &mut b.data,
                    self.chans_to_reorder,
                    &self.chan_table,
                    self.format,
                );
            }
        }

        let block_len = block.as_ref().map(|b| b.length).unwrap_or(0);
        let hdr = self.play_wave_out(handle, block, self.b_spdif)?;

        self.clean();
        self.poll_volume();

        if let Ok(mut guard) = self.shared.0.lock() {
            guard.frames += 1;
        }
        self.i_played_length += block_len;

        Ok(hdr)
    }

    /// WaveOut completion callback (`WaveOutCallback`).
    pub fn wave_out_callback(&mut self, u_msg: u32, hdr: LkWaveHdr) {
        if u_msg != WOM_DONE {
            return;
        }

        let mut drained = false;
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.free_list.push(hdr);
            guard.frames = guard.frames.saturating_sub(1);

            if guard.frames == 0 && guard.draining {
                guard.draining = false;
                drained = true;
            }
            self.shared.1.notify_all();
        }

        if drained {
            self.events.push(AoutEvent::DrainedReport);
        }
    }

    /// Unprepares and frees completed headers (`WaveOutClean` & `WaveOutClearBuffer`).
    pub fn clean(&mut self) -> usize {
        let list = match self.shared.0.lock() {
            Ok(mut guard) => std::mem::take(&mut guard.free_list),
            Err(_) => return 0,
        };

        let count = list.len();
        if let Some(handle) = self.h_waveout {
            for mut hdr in list {
                let _ = self.backend.unprepare_header(handle, &mut hdr);
            }
        }
        count
    }

    /// Stops playback and closes the WaveOut handle (`Stop`).
    pub fn stop(&mut self) {
        if let Some(handle) = self.h_waveout {
            let _ = self.backend.reset(handle);
        }

        // Wait (with bounded timeout to remain deterministic) and clean completed buffers.
        let _ = self.drain_with_timeout(Duration::from_millis(1));
        self.clean();

        if let Some(handle) = self.h_waveout.take() {
            if self.backend.close(handle) != MmResult::NoError {
                self.log(LogLevel::Err, "waveOutClose failed");
            }
        }

        self.silence_buffer.clear();
        self.i_played_length = 0;
        self.b_soft = true;
    }

    /// Flushes queued WaveOut buffers (`WaveOutFlush`).
    pub fn flush(&mut self) {
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.draining = false;
        }

        if let Some(handle) = self.h_waveout {
            if self.backend.reset(handle) != MmResult::NoError {
                self.log(LogLevel::Err, "waveOutReset failed");
            }
        }
        self.i_played_length = 0;
    }

    /// Synchronously drains queued frames (`WaveOutDrain`) with a bounded wait.
    pub fn drain_with_timeout(&self, timeout: Duration) -> bool {
        let Ok(mut guard) = self.shared.0.lock() else {
            return true;
        };
        while guard.frames > 0 {
            let (next_guard, res) = match self.shared.1.wait_timeout(guard, timeout) {
                Ok(pair) => pair,
                Err(_) => return false,
            };
            guard = next_guard;
            if res.timed_out() && guard.frames > 0 {
                return false;
            }
        }
        true
    }

    /// Asynchronously marks stream as draining or immediately emits `DrainedReport` (`WaveOutDrainAsync`).
    pub fn drain_async(&mut self) {
        let mut immediate = false;
        if let Ok(mut guard) = self.shared.0.lock() {
            if guard.frames == 0 {
                immediate = true;
            } else {
                guard.draining = true;
            }
        }
        if immediate {
            self.events.push(AoutEvent::DrainedReport);
        }
    }

    /// Pauses or resumes WaveOut playback and toggles the 200ms volume poll timer (`WaveOutPause`).
    pub fn pause(&mut self, paused: bool, _date: VlcTick) {
        let Some(handle) = self.h_waveout else {
            return;
        };

        if paused {
            self.volume_poll_armed = true;
            self.volume_poll_interval = VOLUME_POLL_INTERVAL;
            let res = self.backend.pause(handle);
            if res != MmResult::NoError {
                self.log(
                    LogLevel::Err,
                    format!("waveOutPause failed (0x{:x})", res.code()),
                );
            }
        } else {
            self.volume_poll_armed = false;
            let res = self.backend.restart(handle);
            if res != MmResult::NoError {
                self.log(
                    LogLevel::Err,
                    format!("waveOutRestart failed (0x{:x})", res.code()),
                );
            }
        }
    }

    /// Sets volume using either cubic software gain or hardware `waveOutSetVolume` (`WaveoutVolumeSet`).
    pub fn volume_set(&mut self, mut volume: f32) -> VlcResult<()> {
        let b_mute = self
            .shared
            .0
            .lock()
            .map(|g| g.b_mute)
            .unwrap_or(self.config.mute);

        if self.b_soft {
            let gain = volume * volume * volume;
            if !b_mute {
                self.events.push(AoutEvent::GainRequest(gain));
            }
        } else if let Some(handle) = self.h_waveout {
            let mut vol = (volume * WAVEOUT_VOLUME_SCALE).round() as i64;
            if !b_mute {
                if vol > 0xffff {
                    vol = 0xffff;
                    volume = 2.0;
                } else if vol < 0 {
                    vol = 0;
                }
                let packed = (vol as u32) | ((vol as u32) << 16);
                let r = self.backend.set_volume(handle, packed);
                if r != MmResult::NoError {
                    self.log(
                        LogLevel::Err,
                        format!("waveOutSetVolume failed ({})", r.code()),
                    );
                    return Err(VlcError::Io("waveOutSetVolume failed".to_string()));
                }
            }
        }

        if let Ok(mut guard) = self.shared.0.lock() {
            guard.f_volume = volume;
        }
        if self.config.volume_save {
            self.config.volume = volume;
        }
        self.events.push(AoutEvent::VolumeReport(volume));
        Ok(())
    }

    /// Sets mute state (`WaveoutMuteSet`).
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        let f_volume = self
            .shared
            .0
            .lock()
            .map(|g| g.f_volume)
            .unwrap_or(self.config.volume);

        if self.b_soft {
            let gain = f_volume * f_volume * f_volume;
            self.events
                .push(AoutEvent::GainRequest(if mute { 0.0 } else { gain }));
        } else if let Some(handle) = self.h_waveout {
            let vol = if mute {
                0u32
            } else {
                let raw = (f_volume * WAVEOUT_VOLUME_SCALE).round() as i64;
                raw.clamp(0, 0xffff) as u32
            };
            let packed = vol | (vol << 16);
            let r = self.backend.set_volume(handle, packed);
            if r != MmResult::NoError {
                self.log(
                    LogLevel::Err,
                    format!("waveOutSetVolume failed ({})", r.code()),
                );
                return Err(VlcError::Io("waveOutSetVolume failed".to_string()));
            }
        }

        if let Ok(mut guard) = self.shared.0.lock() {
            guard.b_mute = mute;
        }
        self.config.mute = mute;
        self.events.push(AoutEvent::MuteReport(mute));
        Ok(())
    }

    /// Polls hardware volume changes (`WaveoutPollVolume`).
    pub fn poll_volume(&mut self) {
        let Some(handle) = self.h_waveout else {
            return;
        };

        let vol = match self.backend.get_volume(handle) {
            Ok(v) => v,
            Err(r) => {
                self.log(
                    LogLevel::Err,
                    format!("waveOutGetVolume failed ({})", r.code()),
                );
                return;
            }
        };

        let volume = ((vol & 0xffff) as f32) / WAVEOUT_VOLUME_SCALE;
        let mut changed = false;

        if let Ok(mut guard) = self.shared.0.lock() {
            if !guard.b_mute && volume != guard.f_volume {
                guard.f_volume = volume;
                changed = true;
            }
        }

        if changed {
            if self.config.volume_save {
                self.config.volume = volume;
            }
            self.events.push(AoutEvent::VolumeReport(volume));
        }
    }

    /// Selects a WaveOut device and requests restart (`DeviceSelect`).
    pub fn device_select(&mut self, id: Option<&str>) -> VlcResult<()> {
        self.config.audio_device = id.unwrap_or("").to_string();
        self.events
            .push(AoutEvent::DeviceReport(id.map(str::to_string)));
        self.events.push(AoutEvent::RestartRequest(true));
        Ok(())
    }

    /// Estimates remaining playback delay (`WaveOutTimeGet`).
    pub fn time_get(&self) -> VlcResult<VlcTick> {
        let frames = self.shared.0.lock().map(|g| g.frames).unwrap_or(0);
        if frames == 0 {
            return Err(VlcError::Generic("no frames queued".to_string()));
        }
        let handle = self
            .h_waveout
            .ok_or_else(|| VlcError::Generic("waveOut handle not open".to_string()))?;

        let mmtime = self
            .backend
            .get_position(handle, TIME_SAMPLES)
            .map_err(|_| VlcError::Io("waveOutGetPosition failed".to_string()))?;

        let pos = vlc_tick_from_samples(mmtime.sample as u64, self.i_rate);
        Ok(self.i_played_length - pos)
    }

    /// Returns the number of queued in-flight frames.
    pub fn queued_frames(&self) -> usize {
        self.shared.0.lock().map(|g| g.frames).unwrap_or(0)
    }

    /// Returns the current tracked volume.
    pub fn current_volume(&self) -> f32 {
        self.shared
            .0
            .lock()
            .map(|g| g.f_volume)
            .unwrap_or(self.config.volume)
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.events.push(AoutEvent::Log {
            level,
            message: message.into(),
        });
    }
}

// ============================================================================
// In-Memory Deterministic Backend (for testing & headless simulation)
// ============================================================================

/// Pure-Rust deterministic simulation of the Win32 WaveOut driver layer.
#[derive(Debug, Default)]
pub struct MemoryWaveOutBackend {
    pub devices: Vec<WaveOutCaps>,
    pub reject_float32: bool,
    pub max_channels: u16,
    pub next_handle: u64,
    pub active_handle: Option<WaveOutHandle>,
    pub last_format: Option<WaveFormatExtensible>,
    pub hw_volume: u32,
    pub paused: bool,
    pub played_samples: u32,
    pub written_buffers: VecDeque<Vec<u8>>,
    pub resets: u32,
}

impl MemoryWaveOutBackend {
    pub fn new(devices: Vec<WaveOutCaps>) -> Self {
        Self {
            devices,
            reject_float32: false,
            max_channels: 8,
            next_handle: 1,
            active_handle: None,
            last_format: None,
            hw_volume: 0x8000_8000,
            paused: false,
            played_samples: 0,
            written_buffers: VecDeque::new(),
            resets: 0,
        }
    }
}

impl WaveOutBackend for MemoryWaveOutBackend {
    fn get_num_devs(&self) -> u32 {
        self.devices.len() as u32
    }

    fn get_dev_caps(&self, device_id: u32) -> Result<WaveOutCaps, MmResult> {
        if device_id == WAVE_MAPPER {
            return self
                .devices
                .first()
                .cloned()
                .ok_or(MmResult::BadDeviceId);
        }
        self.devices
            .get(device_id as usize)
            .cloned()
            .ok_or(MmResult::BadDeviceId)
    }

    fn open(
        &mut self,
        device_id: u32,
        format: &WaveFormatExtensible,
        probe: bool,
    ) -> Result<Option<WaveOutHandle>, MmResult> {
        if device_id != WAVE_MAPPER && (device_id as usize) >= self.devices.len() {
            return Err(MmResult::BadDeviceId);
        }
        if self.reject_float32
            && (format.format.format_tag == WAVE_FORMAT_IEEE_FLOAT
                || format.sub_format == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT)
        {
            return Err(MmResult::BadFormat);
        }
        if self.max_channels > 0 && format.format.channels > self.max_channels {
            return Err(MmResult::BadFormat);
        }
        if probe {
            return Ok(None);
        }
        let h = WaveOutHandle(self.next_handle);
        self.next_handle += 1;
        self.active_handle = Some(h);
        self.last_format = Some(*format);
        Ok(Some(h))
    }

    fn close(&mut self, handle: WaveOutHandle) -> MmResult {
        if self.active_handle == Some(handle) {
            self.active_handle = None;
            MmResult::NoError
        } else {
            MmResult::InvalHandle
        }
    }

    fn reset(&mut self, handle: WaveOutHandle) -> MmResult {
        if self.active_handle == Some(handle) {
            self.resets += 1;
            self.written_buffers.clear();
            MmResult::NoError
        } else {
            MmResult::InvalHandle
        }
    }

    fn pause(&mut self, handle: WaveOutHandle) -> MmResult {
        if self.active_handle == Some(handle) {
            self.paused = true;
            MmResult::NoError
        } else {
            MmResult::InvalHandle
        }
    }

    fn restart(&mut self, handle: WaveOutHandle) -> MmResult {
        if self.active_handle == Some(handle) {
            self.paused = false;
            MmResult::NoError
        } else {
            MmResult::InvalHandle
        }
    }

    fn prepare_header(&mut self, handle: WaveOutHandle, hdr: &mut LkWaveHdr) -> MmResult {
        if self.active_handle == Some(handle) {
            hdr.prepared = true;
            MmResult::NoError
        } else {
            MmResult::InvalHandle
        }
    }

    fn unprepare_header(&mut self, handle: WaveOutHandle, hdr: &mut LkWaveHdr) -> MmResult {
        if self.active_handle == Some(handle) {
            hdr.prepared = false;
            MmResult::NoError
        } else {
            MmResult::InvalHandle
        }
    }

    fn write(&mut self, handle: WaveOutHandle, hdr: &LkWaveHdr) -> MmResult {
        if self.active_handle == Some(handle) && hdr.prepared {
            self.written_buffers.push_back(hdr.data.clone());
            MmResult::NoError
        } else {
            MmResult::Unprepared
        }
    }

    fn get_volume(&self, handle: WaveOutHandle) -> Result<u32, MmResult> {
        if self.active_handle == Some(handle) {
            Ok(self.hw_volume)
        } else {
            Err(MmResult::InvalHandle)
        }
    }

    fn set_volume(&mut self, handle: WaveOutHandle, vol: u32) -> MmResult {
        if self.active_handle == Some(handle) {
            self.hw_volume = vol;
            MmResult::NoError
        } else {
            MmResult::InvalHandle
        }
    }

    fn get_position(&self, handle: WaveOutHandle, w_type: u32) -> Result<MmTime, MmResult> {
        if self.active_handle == Some(handle) {
            Ok(MmTime {
                w_type,
                sample: self.played_samples,
            })
        } else {
            Err(MmResult::InvalHandle)
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_devices() -> Vec<WaveOutCaps> {
        vec![
            WaveOutCaps {
                mid: 0x0001,
                pid: 0x0064,
                driver_version: 0x0A00,
                pname: "Speakers (Realtek Audio)".to_string(),
                formats: 0,
                channels: 2,
                support: WAVECAPS_VOLUME,
            },
            WaveOutCaps {
                mid: 0x10DE,
                pid: 0x0091,
                driver_version: 0x0102,
                pname: "NVIDIA HDMI Output".to_string(),
                formats: 0,
                channels: 8,
                support: 0,
            },
        ]
    }

    #[test]
    fn device_enumeration_and_case_insensitive_lookup() {
        let backend = MemoryWaveOutBackend::new(sample_devices());
        let list = reload_waveout_devices(&backend);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0], ("wavemapper".into(), "Microsoft Soundmapper".into()));
        assert_eq!(list[1].0, "Speakers (Realtek Audio) ($1,$64)");
        assert_eq!(list[2].0, "NVIDIA HDMI Output ($10de,$91)");

        assert_eq!(
            find_device_id(&backend, Some("nvidia hdmi output ($10DE,$91)")),
            1
        );
        assert_eq!(find_device_id(&backend, Some("wavemapper")), WAVE_MAPPER);
        assert_eq!(find_device_id(&backend, None), WAVE_MAPPER);
    }

    #[test]
    fn format_negotiation_and_channel_reorder() {
        let mut backend = MemoryWaveOutBackend::new(sample_devices());
        backend.reject_float32 = true;
        backend.max_channels = 6;

        let mut cfg = WaveOutConfig::default();
        cfg.audio_device = "Speakers (Realtek Audio) ($1,$64)".to_string();

        let mut sys = WaveOutSys::open(backend, cfg);
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            physical_channels: AOUT_CHANS_7_1,
            rate: 48_000,
            ..Default::default()
        };

        sys.start(&mut fmt).expect("start should negotiate 5.1 S16N");
        assert_eq!(fmt.format, VLC_CODEC_S16N);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(aout_format_nb_channels(fmt.physical_channels), 6);
        assert_eq!(sys.waveformat.format.format_tag, WAVE_FORMAT_EXTENSIBLE);
        assert_eq!(sys.waveformat.format.cb_size, WAVEFORMATEXTENSIBLE_CB_SIZE);
        assert_eq!(
            sys.waveformat.channel_mask,
            vlc_to_windows_speakers(AOUT_CHANS_5_1)
        );
        assert!(!sys.b_soft);
        assert_ne!(sys.chans_to_reorder, 0);

        sys.stop();
        assert!(sys.h_waveout.is_none());
    }

    #[test]
    fn volume_mute_and_hardware_polling() {
        let backend = MemoryWaveOutBackend::new(sample_devices());
        let cfg = WaveOutConfig {
            audio_device: "Speakers (Realtek Audio) ($1,$64)".to_string(),
            volume_save: true,
            ..Default::default()
        };
        let mut sys = WaveOutSys::open(backend, cfg);
        let mut fmt = AudioSampleFormat::default();
        sys.start(&mut fmt).unwrap();

        assert!(!sys.b_soft);
        sys.volume_set(2.5).unwrap();
        assert_eq!(sys.current_volume(), 2.0);
        assert_eq!(sys.backend.hw_volume, 0xFFFF_FFFF);

        sys.mute_set(true).unwrap();
        assert_eq!(sys.backend.hw_volume, 0);

        sys.mute_set(false).unwrap();
        assert_eq!(sys.backend.hw_volume, 0xFFFF_FFFF);

        // Simulate external mixer change and verify poll_volume updates state.
        sys.backend.hw_volume = 0x8000_8000;
        sys.poll_volume();
        assert!((sys.current_volume() - (32768.0 / WAVEOUT_VOLUME_SCALE)).abs() < 1e-4);
    }

    #[test]
    fn play_callback_drain_and_spdif_silence_repeat() {
        let backend = MemoryWaveOutBackend::new(sample_devices());
        let cfg = WaveOutConfig {
            spdif: true,
            ..Default::default()
        };
        let mut sys = WaveOutSys::open(backend, cfg);
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_SPDIFL,
            physical_channels: AOUT_CHANS_STEREO,
            rate: 48_000,
            ..Default::default()
        };
        sys.start(&mut fmt).unwrap();
        assert!(sys.b_spdif);
        assert_eq!(sys.i_buffer_size, AOUT_SPDIF_SIZE);

        let mut frame = VlcFrame::new(vec![0xAB; AOUT_SPDIF_SIZE]);
        frame.length = vlc_tick_from_ms(32);

        let hdr1 = sys.play(Some(frame), VLC_TICK_0).unwrap();
        assert_eq!(sys.queued_frames(), 1);
        assert_eq!(sys.i_repeat_counter, 2);

        // Drain async defers DrainedReport until WOM_DONE arrives.
        sys.drain_async();
        assert!(!sys.events.iter().any(|e| matches!(e, AoutEvent::DrainedReport)));

        sys.wave_out_callback(WOM_DONE, hdr1);
        assert_eq!(sys.queued_frames(), 0);
        assert!(sys.events.iter().any(|e| matches!(e, AoutEvent::DrainedReport)));
        assert_eq!(sys.clean(), 1);

        // Playing silence twice keeps repeated S/PDIF frame then zeros silence buffer.
        let _ = sys.play(None, VLC_TICK_0).unwrap();
        assert_eq!(sys.silence_buffer[0], 0xAB);
        let _ = sys.play(None, VLC_TICK_0).unwrap();
        assert_eq!(sys.silence_buffer[0], 0x00);

        sys.pause(true, VLC_TICK_0);
        assert!(sys.volume_poll_armed);
        assert!(sys.backend.paused);
        sys.pause(false, VLC_TICK_0);
        assert!(!sys.volume_poll_armed);
        assert!(!sys.backend.paused);
    }
}
