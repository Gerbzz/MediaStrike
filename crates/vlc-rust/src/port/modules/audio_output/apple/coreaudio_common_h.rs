//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/coreaudio_common.h`.
//!
//! Common AudioUnit / CoreAudio structures, format-logging helpers, Mach timebase
//! conversions, and audio output state-machine interfaces for iOS and macOS.
//!
//! Upstream provenance:
//! - Original file: `modules/audio_output/apple/coreaudio_common.h` (~141 LOC)
//! - Copyright (C) 2005 - 2026 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne, David Fuhrmann
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::sync::Mutex;

use crate::prelude::*;

/// Maximum number of discrete audio channels supported by VLC (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// CoreAudio `OSStatus` integer result code (`0` indicates `noErr`).
pub type OsStatus = i32;

/// CoreAudio `OSType` four-character identifier (`UInt32`).
pub type OsType = u32;

/// CoreAudio success status (`noErr`).
pub const OS_STATUS_NO_ERR: OsStatus = 0;

/// CoreAudio parameter/invalid-value error (`paramErr`).
pub const OS_STATUS_PARAM_ERR: OsStatus = -50;

/// CoreAudio uninitialized unit error (`kAudioUnitErr_Uninitialized`).
pub const OS_STATUS_UNINITIALIZED: OsStatus = -10867;

/// CoreAudio default output AudioUnit subtype (`'def '` / `kAudioUnitSubType_DefaultOutput`).
pub const AUDIO_UNIT_SUBTYPE_DEFAULT_OUTPUT: OsType = u32::from_be_bytes(*b"def ");

/// CoreAudio HAL output AudioUnit subtype (`'ahal'` / `kAudioUnitSubType_HALOutput`).
pub const AUDIO_UNIT_SUBTYPE_HAL_OUTPUT: OsType = u32::from_be_bytes(*b"ahal");

/// CoreAudio RemoteIO AudioUnit subtype (`'rioc'` / `kAudioUnitSubType_RemoteIO`).
pub const AUDIO_UNIT_SUBTYPE_REMOTE_IO: OsType = u32::from_be_bytes(*b"rioc");

/// CoreAudio Linear PCM format ID (`'lpcm'` / `kAudioFormatLinearPCM`).
pub const AUDIO_FORMAT_LINEAR_PCM: OsType = u32::from_be_bytes(*b"lpcm");

/// CoreAudio AC-3 format ID (`'ac-3'` / `kAudioFormatAC3`).
pub const AUDIO_FORMAT_AC3: OsType = u32::from_be_bytes(*b"ac-3");

/// Mach timebase numerator/denominator pair (`mach_timebase_info_data_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MachTimebaseInfo {
    pub numer: u32,
    pub denom: u32,
}

impl Default for MachTimebaseInfo {
    fn default() -> Self {
        Self { numer: 1, denom: 1 }
    }
}

impl MachTimebaseInfo {
    /// Creates a new Mach timebase descriptor, rejecting a zero denominator.
    pub fn new(numer: u32, denom: u32) -> VlcResult<Self> {
        if denom == 0 {
            return Err(VlcError::InvalidArg(
                String::from("mach_timebase_info denom must be non-zero"),
            ));
        }
        Ok(Self { numer, denom })
    }

    /// Converts Mach absolute host time units into nanoseconds.
    pub fn host_time_to_ns(self, host_time: u64) -> u64 {
        if self.denom == 0 {
            return 0;
        }
        let ns = (host_time as u128)
            .saturating_mul(self.numer as u128)
            / (self.denom as u128);
        ns.min(u64::MAX as u128) as u64
    }

    /// Converts Mach absolute host time units into VLC microsecond ticks.
    pub fn host_time_to_ticks(self, host_time: u64) -> VlcTick {
        let ns = self.host_time_to_ns(host_time);
        let ticks = (ns / 1_000).min(i64::MAX as u64);
        ticks as VlcTick
    }

    /// Converts VLC microsecond ticks into Mach absolute host time units.
    pub fn ticks_to_host_time(self, ticks: VlcTick) -> u64 {
        if ticks <= 0 || self.numer == 0 {
            return 0;
        }
        let ns = (ticks as u128).saturating_mul(1_000);
        let host = ns.saturating_mul(self.denom as u128) / (self.numer as u128);
        host.min(u64::MAX as u128) as u64
    }
}

/// CoreAudio `AudioStreamBasicDescription` metadata for `STREAM_FORMAT_MSG`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioStreamBasicDescription {
    pub m_sample_rate: f64,
    pub m_format_id: u32,
    pub m_format_flags: u32,
    pub m_bytes_per_packet: u32,
    pub m_frames_per_packet: u32,
    pub m_bytes_per_frame: u32,
    pub m_channels_per_frame: u32,
    pub m_bits_per_channel: u32,
}

impl AudioStreamBasicDescription {
    /// Returns the 4-byte ASCII representation of `m_format_id`
    /// (equivalent to `OSSwapInt32(sfm.mFormatID)` on little-endian macOS/iOS).
    pub fn format_id_fourcc_str(&self) -> String {
        self.m_format_id
            .to_be_bytes()
            .iter()
            .map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' })
            .collect()
    }
}

/// Pure-Rust equivalent of the `STREAM_FORMAT_MSG(pre, sfm)` macro.
pub fn format_stream_format_msg(prefix: &str, sfm: &AudioStreamBasicDescription) -> String {
    format!(
        "{prefix}[{:.6}][{}][{}][{}][{}][{}][{}][{}]",
        sfm.m_sample_rate,
        sfm.format_id_fourcc_str(),
        sfm.m_format_flags,
        sfm.m_bytes_per_packet,
        sfm.m_frames_per_packet,
        sfm.m_bytes_per_frame,
        sfm.m_channels_per_frame,
        sfm.m_bits_per_channel,
    )
}

/// Pure-Rust equivalent of the `ca_LogErr(fmt)` macro (`"<msg>, OSStatus: <err>"`).
pub fn format_ca_err(msg: &str, err: OsStatus) -> String {
    format!("{msg}, OSStatus: {err}")
}

/// Pure-Rust equivalent of the `ca_LogWarn(fmt)` macro (`"<msg>, OSStatus: <err>"`).
pub fn format_ca_warn(msg: &str, err: OsStatus) -> String {
    format!("{msg}, OSStatus: {err}")
}

/// CoreAudio `AudioChannelDescription` descriptor.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioChannelDescription {
    pub channel_label: u32,
    pub channel_flags: u32,
    pub coordinates: [f32; 3],
}

/// CoreAudio `AudioChannelLayout` descriptor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioChannelLayout {
    pub channel_layout_tag: u32,
    pub channel_bitmap: u32,
    pub channel_descriptions: Vec<AudioChannelDescription>,
}

impl AudioChannelLayout {
    /// Returns the number of channels implied by this layout.
    pub fn channel_count(&self) -> usize {
        if !self.channel_descriptions.is_empty() {
            self.channel_descriptions.len()
        } else if self.channel_bitmap != 0 {
            self.channel_bitmap.count_ones() as usize
        } else {
            (self.channel_layout_tag & 0xFFFF) as usize
        }
    }
}

/// Opaque safe handle representing a CoreAudio `AudioUnit` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioUnitHandle {
    pub id: u64,
    pub component_sub_type: OsType,
    pub initialized: bool,
}

impl AudioUnitHandle {
    pub const fn new(id: u64, component_sub_type: OsType) -> Self {
        Self {
            id,
            component_sub_type,
            initialized: false,
        }
    }
}

/// Pure-Rust representation of `audio_sample_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub channel_type: u8,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u8,
    pub i_channels: u8,
}

impl AudioSampleFormat {
    /// Constructs a linear PCM sample format with derived frame geometry.
    pub fn pcm(fourcc: VlcFourcc, rate: u32, channels: u8, bits_per_sample: u8) -> Self {
        let bytes_per_sample = (bits_per_sample as u32).div_ceil(8);
        Self {
            i_format: fourcc,
            i_rate: rate,
            i_physical_channels: 0,
            i_chan_mode: 0,
            channel_type: 0,
            i_bytes_per_frame: bytes_per_sample.saturating_mul(channels as u32),
            i_frame_length: 1,
            i_bitspersample: bits_per_sample,
            i_channels: channels,
        }
    }
}

/// Callback type matching `typedef vlc_tick_t (*get_latency_cb)(audio_output_t *);`.
pub type GetLatencyCb = fn(&AudioOutput) -> VlcTick;

/// Locking strategy matching `union lock { os_unfair_lock unfair; vlc_mutex_t mutex; }`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CaLockKind {
    Unfair,
    Mutex,
}

/// Safe synchronization wrapper mirroring `aout_sys_common::lock`.
#[derive(Debug)]
pub struct CaLock {
    pub kind: CaLockKind,
    inner: Mutex<()>,
}

impl Default for CaLock {
    fn default() -> Self {
        Self::new(CaLockKind::Unfair)
    }
}

impl CaLock {
    pub const fn new(kind: CaLockKind) -> Self {
        Self {
            kind,
            inner: Mutex::new(()),
        }
    }

    /// Acquires the lock, recovering cleanly if a previous holder panicked.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Pure-Rust port of `struct aout_sys_common`.
#[derive(Debug)]
pub struct AoutSysCommon {
    pub tinfo: MachTimebaseInfo,

    pub i_underrun_size: usize,
    pub started: bool,
    pub b_paused: bool,
    pub b_muted: bool,
    pub b_draining: bool,
    pub b_device_lost: bool,
    pub drain_ticks: VlcTick,

    pub b_played: bool,
    /// Frame FIFO replacing the C intrusive `p_out_chain` / `pp_out_last` queue.
    pub out_chain: VecDeque<VlcFrame>,
    /// Size of the frame FIFO in bytes.
    pub i_out_size: usize,
    /// Size written via the render callback.
    pub i_total_bytes: u64,
    pub first_pts: VlcTick,
    /// Date when the data callback should start to process audio.
    pub first_play_date: VlcTick,
    /// Bytes written since the last timing report.
    pub timing_report_last_written_bytes: usize,
    /// Number of bytes to write before sending a timing report.
    pub timing_report_delay_bytes: usize,
    /// AudioUnit latency in VLC ticks.
    pub au_latency_ticks: VlcTick,

    pub lock: CaLock,

    pub i_rate: i32,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    /// `ca_TimeGet` extra latency, in VLC ticks.
    pub i_dev_latency_ticks: VlcTick,
    pub get_latency: Option<GetLatencyCb>,
}

impl Default for AoutSysCommon {
    fn default() -> Self {
        Self {
            tinfo: MachTimebaseInfo::default(),
            i_underrun_size: 0,
            started: false,
            b_paused: false,
            b_muted: false,
            b_draining: false,
            b_device_lost: false,
            drain_ticks: VLC_TICK_INVALID,
            b_played: false,
            out_chain: VecDeque::new(),
            i_out_size: 0,
            i_total_bytes: 0,
            first_pts: VLC_TICK_INVALID,
            first_play_date: VLC_TICK_INVALID,
            timing_report_last_written_bytes: 0,
            timing_report_delay_bytes: 0,
            au_latency_ticks: 0,
            lock: CaLock::default(),
            i_rate: 0,
            i_bytes_per_frame: 0,
            i_frame_length: 0,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            i_dev_latency_ticks: 0,
            get_latency: None,
        }
    }
}

impl AoutSysCommon {
    /// Converts a byte count in the FIFO to VLC microsecond ticks using the
    /// active sample rate, bytes per frame, and frame length.
    pub fn bytes_to_ticks(&self, bytes: usize) -> VlcTick {
        if self.i_rate <= 0 || self.i_bytes_per_frame == 0 || self.i_frame_length == 0 {
            return 0;
        }
        let frames = (bytes as u128)
            .saturating_mul(self.i_frame_length as u128)
            / (self.i_bytes_per_frame as u128);
        let ticks = frames.saturating_mul(CLOCK_FREQ as u128) / (self.i_rate as u128);
        ticks.min(i64::MAX as u128) as VlcTick
    }

    /// Converts a byte count into audio frames.
    pub fn bytes_to_frames(&self, bytes: usize) -> usize {
        if self.i_bytes_per_frame == 0 || self.i_frame_length == 0 {
            return 0;
        }
        (bytes / self.i_bytes_per_frame as usize) * self.i_frame_length as usize
    }

    /// Converts audio frames into bytes.
    pub fn frames_to_bytes(&self, frames: usize) -> usize {
        if self.i_frame_length == 0 {
            return 0;
        }
        (frames / self.i_frame_length as usize) * self.i_bytes_per_frame as usize
    }
}

/// Pure-Rust representation of VLC's `audio_output_t` context used by CoreAudio.
#[derive(Debug)]
pub struct AudioOutput {
    pub sys: AoutSysCommon,
    pub format: AudioSampleFormat,
    pub stream_desc: AudioStreamBasicDescription,
    pub volume: f32,
    pub effective_gain: f32,
    pub next_au_id: u64,
    pub logs: Vec<String>,
    pub meta: VlcMeta,
}

impl Default for AudioOutput {
    fn default() -> Self {
        Self {
            sys: AoutSysCommon::default(),
            format: AudioSampleFormat::default(),
            stream_desc: AudioStreamBasicDescription::default(),
            volume: 1.0,
            effective_gain: 1.0,
            next_au_id: 1,
            logs: Vec::new(),
            meta: VlcMeta::new(),
        }
    }
}

impl AudioOutput {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Initializes `aout_sys_common` state (`ca_Open`).
pub fn ca_open(p_aout: &mut AudioOutput) -> VlcResult<()> {
    p_aout.sys = AoutSysCommon::default();
    p_aout.sys.tinfo = MachTimebaseInfo::default();
    p_aout.volume = 1.0;
    p_aout.effective_gain = 1.0;
    Ok(())
}

/// Renders queued audio frames into `p_output` (`ca_Render`).
///
/// If the stream is unstarted, paused, device-lost, or empty, fills `p_output`
/// with silence and sets `*is_silence = true`.
pub fn ca_render(
    p_aout: &mut AudioOutput,
    i_host_time: u64,
    p_output: &mut [u8],
    is_silence: &mut bool,
) {
    let _guard = p_aout.sys.lock.lock();
    let requested = p_output.len();
    if requested == 0 {
        *is_silence = true;
        return;
    }

    if !p_aout.sys.started || p_aout.sys.b_paused || p_aout.sys.b_device_lost {
        p_output.fill(0);
        *is_silence = true;
        return;
    }

    let _host_ns = p_aout.sys.tinfo.host_time_to_ns(i_host_time);

    if p_aout.sys.out_chain.is_empty() {
        p_output.fill(0);
        *is_silence = true;
        if p_aout.sys.b_played {
            p_aout.sys.i_underrun_size = p_aout.sys.i_underrun_size.saturating_add(requested);
        }
        if p_aout.sys.b_draining {
            p_aout.sys.b_draining = false;
            p_aout.sys.drain_ticks = 0;
        }
        return;
    }

    let mut copied = 0usize;
    while copied < requested {
        let Some(front) = p_aout.sys.out_chain.front_mut() else {
            break;
        };
        let remaining = requested - copied;
        if front.data.len() <= remaining {
            let len = front.data.len();
            p_output[copied..copied + len].copy_from_slice(&front.data);
            copied += len;
            p_aout.sys.i_out_size = p_aout.sys.i_out_size.saturating_sub(len);
            p_aout.sys.out_chain.pop_front();
        } else {
            p_output[copied..copied + remaining].copy_from_slice(&front.data[..remaining]);
            front.data.drain(..remaining);
            p_aout.sys.i_out_size = p_aout.sys.i_out_size.saturating_sub(remaining);
            copied += remaining;
        }
    }

    if copied < requested {
        p_output[copied..].fill(0);
        if p_aout.sys.b_played {
            p_aout.sys.i_underrun_size =
                p_aout.sys.i_underrun_size.saturating_add(requested - copied);
        }
    }

    p_aout.sys.b_played = true;
    p_aout.sys.i_total_bytes = p_aout.sys.i_total_bytes.saturating_add(copied as u64);
    p_aout.sys.timing_report_last_written_bytes = p_aout
        .sys
        .timing_report_last_written_bytes
        .saturating_add(copied);

    if p_aout.sys.b_muted || copied == 0 {
        p_output.fill(0);
        *is_silence = true;
    } else {
        *is_silence = false;
    }

    if p_aout.sys.b_draining && p_aout.sys.out_chain.is_empty() {
        p_aout.sys.b_draining = false;
        p_aout.sys.drain_ticks = 0;
    }
}

/// Computes the current playback delay in VLC ticks (`ca_TimeGet`).
pub fn ca_time_get(p_aout: &AudioOutput) -> VlcResult<VlcTick> {
    let sys = &p_aout.sys;
    if sys.b_device_lost {
        return Err(VlcError::Io(String::from("CoreAudio device lost")));
    }
    if !sys.started || !sys.b_played {
        return Err(VlcError::Generic(String::from("CoreAudio stream not yet playing")));
    }
    if sys.i_rate <= 0 || sys.i_bytes_per_frame == 0 {
        return Err(VlcError::InvalidArg(String::from(
            "invalid CoreAudio sample rate or frame size",
        )));
    }

    let fifo_delay = sys.bytes_to_ticks(sys.i_out_size);
    let backend_latency = sys.get_latency.map(|cb| cb(p_aout)).unwrap_or(0);
    Ok(fifo_delay
        .saturating_add(sys.au_latency_ticks)
        .saturating_add(sys.i_dev_latency_ticks)
        .saturating_add(backend_latency))
}

/// Flushes all queued audio frames and resets timing counters (`ca_Flush`).
pub fn ca_flush(p_aout: &mut AudioOutput) {
    let _guard = p_aout.sys.lock.lock();
    p_aout.sys.out_chain.clear();
    p_aout.sys.i_out_size = 0;
    p_aout.sys.b_played = false;
    p_aout.sys.b_draining = false;
    p_aout.sys.drain_ticks = VLC_TICK_INVALID;
    p_aout.sys.first_pts = VLC_TICK_INVALID;
    p_aout.sys.first_play_date = VLC_TICK_INVALID;
    p_aout.sys.i_total_bytes = 0;
    p_aout.sys.timing_report_last_written_bytes = 0;
    p_aout.sys.i_underrun_size = 0;
}

/// Marks the output as draining and computes remaining drain duration (`ca_Drain`).
pub fn ca_drain(p_aout: &mut AudioOutput) {
    let _guard = p_aout.sys.lock.lock();
    let remaining_ticks = p_aout.sys.bytes_to_ticks(p_aout.sys.i_out_size);
    p_aout.sys.drain_ticks = remaining_ticks;
    p_aout.sys.b_draining = p_aout.sys.i_out_size > 0;
}

/// Cancels an active drain (`ca_AbortDrain`).
pub fn ca_abort_drain(p_aout: &mut AudioOutput) {
    let _guard = p_aout.sys.lock.lock();
    p_aout.sys.b_draining = false;
    p_aout.sys.drain_ticks = VLC_TICK_INVALID;
}

/// Clears the device-lost flag (`ca_ResetDeviceLost`).
pub fn ca_reset_device_lost(p_aout: &mut AudioOutput) {
    let _guard = p_aout.sys.lock.lock();
    p_aout.sys.b_device_lost = false;
}

/// Sets or clears pause state (`ca_Pause`).
pub fn ca_pause(p_aout: &mut AudioOutput, pause: bool, date: VlcTick) {
    let _guard = p_aout.sys.lock.lock();
    p_aout.sys.b_paused = pause;
    if !pause && !p_aout.sys.b_played && date != VLC_TICK_INVALID {
        p_aout.sys.first_play_date = date;
    }
}

/// Sets or clears mute state (`ca_MuteSet`).
pub fn ca_mute_set(p_aout: &mut AudioOutput, mute: bool) {
    {
        let _guard = p_aout.sys.lock.lock();
        p_aout.sys.b_muted = mute;
    }
    au_volume_set(p_aout);
}

/// Enqueues an audio frame into the CoreAudio FIFO (`ca_Play`).
pub fn ca_play(p_aout: &mut AudioOutput, block: VlcFrame, date: VlcTick) {
    let _guard = p_aout.sys.lock.lock();
    if !p_aout.sys.started || p_aout.sys.b_device_lost {
        return;
    }
    if p_aout.sys.first_pts == VLC_TICK_INVALID {
        p_aout.sys.first_pts = block.pts;
        p_aout.sys.first_play_date = date;
    }
    p_aout.sys.b_draining = false;
    p_aout.sys.i_out_size = p_aout.sys.i_out_size.saturating_add(block.data.len());
    p_aout.sys.out_chain.push_back(block);
}

/// Initializes common CoreAudio playback geometry and timing (`ca_Initialize`).
pub fn ca_initialize(
    p_aout: &mut AudioOutput,
    fmt: &AudioSampleFormat,
    i_dev_latency_ticks: VlcTick,
    get_latency: Option<GetLatencyCb>,
) -> VlcResult<()> {
    if fmt.i_rate == 0 || fmt.i_bytes_per_frame == 0 || fmt.i_frame_length == 0 {
        return Err(VlcError::InvalidArg(String::from(
            "AudioSampleFormat rate, bytes_per_frame, and frame_length must be non-zero",
        )));
    }
    if fmt.i_rate > i32::MAX as u32 {
        return Err(VlcError::InvalidArg(String::from("sample rate overflows i32")));
    }

    let _guard = p_aout.sys.lock.lock();
    p_aout.format = *fmt;
    p_aout.sys.out_chain.clear();
    p_aout.sys.i_out_size = 0;
    p_aout.sys.i_underrun_size = 0;
    p_aout.sys.i_total_bytes = 0;
    p_aout.sys.first_pts = VLC_TICK_INVALID;
    p_aout.sys.first_play_date = VLC_TICK_INVALID;
    p_aout.sys.timing_report_last_written_bytes = 0;
    p_aout.sys.i_rate = fmt.i_rate as i32;
    p_aout.sys.i_bytes_per_frame = fmt.i_bytes_per_frame;
    p_aout.sys.i_frame_length = fmt.i_frame_length;
    p_aout.sys.timing_report_delay_bytes = p_aout.sys.frames_to_bytes(fmt.i_rate as usize);
    p_aout.sys.i_dev_latency_ticks = i_dev_latency_ticks;
    p_aout.sys.get_latency = get_latency;
    p_aout.sys.b_paused = false;
    p_aout.sys.b_draining = false;
    p_aout.sys.b_played = false;
    p_aout.sys.b_device_lost = false;
    p_aout.sys.drain_ticks = VLC_TICK_INVALID;
    p_aout.sys.started = true;
    Ok(())
}

/// Tears down common CoreAudio playback state (`ca_Uninitialize`).
pub fn ca_uninitialize(p_aout: &mut AudioOutput) {
    let _guard = p_aout.sys.lock.lock();
    p_aout.sys.started = false;
    p_aout.sys.b_paused = false;
    p_aout.sys.b_draining = false;
    p_aout.sys.b_played = false;
    p_aout.sys.out_chain.clear();
    p_aout.sys.i_out_size = 0;
    p_aout.sys.i_total_bytes = 0;
    p_aout.sys.first_pts = VLC_TICK_INVALID;
    p_aout.sys.first_play_date = VLC_TICK_INVALID;
    p_aout.sys.timing_report_last_written_bytes = 0;
    p_aout.sys.drain_ticks = VLC_TICK_INVALID;
}

/// Updates device-alive state (`ca_SetAliveState`).
pub fn ca_set_alive_state(p_aout: &mut AudioOutput, alive: bool) {
    let _guard = p_aout.sys.lock.lock();
    p_aout.sys.b_device_lost = !alive;
}

/// Resets cached device and AudioUnit latencies (`ca_ResetDeviceLatency`).
pub fn ca_reset_device_latency(p_aout: &mut AudioOutput) {
    let _guard = p_aout.sys.lock.lock();
    p_aout.sys.i_dev_latency_ticks = 0;
    p_aout.sys.au_latency_ticks = 0;
}

/// Allocates a new AudioUnit output handle for the given component subtype (`au_NewOutputInstance`).
pub fn au_new_output_instance(
    p_aout: &mut AudioOutput,
    comp_sub_type: OsType,
) -> VlcResult<AudioUnitHandle> {
    if comp_sub_type == 0 {
        let msg = format_ca_err("invalid AudioUnit component subtype", OS_STATUS_PARAM_ERR);
        p_aout.logs.push(msg.clone());
        return Err(VlcError::InvalidArg(msg));
    }
    let id = p_aout.next_au_id;
    p_aout.next_au_id = p_aout.next_au_id.saturating_add(1);
    Ok(AudioUnitHandle::new(id, comp_sub_type))
}

/// Configures an `AudioUnitHandle` and initializes common CoreAudio state (`au_Initialize`).
pub fn au_initialize(
    p_aout: &mut AudioOutput,
    au: &mut AudioUnitHandle,
    fmt: &mut AudioSampleFormat,
    outlayout: Option<&AudioChannelLayout>,
    i_dev_latency_ticks: VlcTick,
    get_latency: Option<GetLatencyCb>,
    warn_configuration: &mut bool,
) -> VlcResult<()> {
    *warn_configuration = false;
    if au.id == 0 {
        let msg = format_ca_err("AudioUnit handle is null", OS_STATUS_UNINITIALIZED);
        p_aout.logs.push(msg.clone());
        return Err(VlcError::NoObj);
    }

    let layout_channels = outlayout.map(AudioChannelLayout::channel_count).unwrap_or(0);
    if layout_channels > AOUT_CHAN_MAX || (fmt.i_channels as usize) > AOUT_CHAN_MAX {
        *warn_configuration = true;
        p_aout.logs.push(format_ca_warn(
            "channel count exceeds AOUT_CHAN_MAX",
            OS_STATUS_NO_ERR,
        ));
    }

    let desc = AudioStreamBasicDescription {
        m_sample_rate: fmt.i_rate as f64,
        m_format_id: AUDIO_FORMAT_LINEAR_PCM,
        m_format_flags: 0,
        m_bytes_per_packet: fmt.i_bytes_per_frame,
        m_frames_per_packet: fmt.i_frame_length,
        m_bytes_per_frame: fmt.i_bytes_per_frame,
        m_channels_per_frame: fmt.i_channels as u32,
        m_bits_per_channel: fmt.i_bitspersample as u32,
    };

    ca_initialize(p_aout, fmt, i_dev_latency_ticks, get_latency)?;
    p_aout.stream_desc = desc;
    p_aout
        .logs
        .push(format_stream_format_msg("AudioUnit stream format: ", &desc));
    au.initialized = true;
    au_volume_set(p_aout);
    Ok(())
}

/// Uninitializes an `AudioUnitHandle` and common CoreAudio state (`au_Uninitialize`).
pub fn au_uninitialize(p_aout: &mut AudioOutput, au: &mut AudioUnitHandle) {
    au.initialized = false;
    ca_uninitialize(p_aout);
}

/// Updates the AudioUnit output gain from `p_aout.volume` and `sys.b_muted` (`au_VolumeSet`).
pub fn au_volume_set(p_aout: &mut AudioOutput) {
    let clamped = p_aout.volume.clamp(0.0, 2.0);
    p_aout.volume = clamped;
    p_aout.effective_gain = if p_aout.sys.b_muted { 0.0 } else { clamped };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_latency_cb(_aout: &AudioOutput) -> VlcTick {
        vlc_tick_from_ms(5)
    }

    #[test]
    fn stream_format_and_log_macros_match_c_format() {
        let sfm = AudioStreamBasicDescription {
            m_sample_rate: 48000.0,
            m_format_id: AUDIO_FORMAT_LINEAR_PCM,
            m_format_flags: 9,
            m_bytes_per_packet: 8,
            m_frames_per_packet: 1,
            m_bytes_per_frame: 8,
            m_channels_per_frame: 2,
            m_bits_per_channel: 32,
        };
        let formatted = format_stream_format_msg("sfm=", &sfm);
        assert_eq!(formatted, "sfm=[48000.000000][lpcm][9][8][1][8][2][32]");
        assert_eq!(
            format_ca_err("AudioUnitInitialize failed", -50),
            "AudioUnitInitialize failed, OSStatus: -50"
        );
        assert_eq!(
            format_ca_warn("AudioUnitSetProperty failed", -10867),
            "AudioUnitSetProperty failed, OSStatus: -10867"
        );
    }

    #[test]
    fn mach_timebase_and_byte_tick_conversions() {
        let tinfo = MachTimebaseInfo::new(125, 3).expect("valid timebase");
        assert_eq!(tinfo.host_time_to_ns(24), 1_000);
        assert_eq!(tinfo.host_time_to_ticks(24), 1);
        assert_eq!(tinfo.ticks_to_host_time(10), 240);
        assert!(MachTimebaseInfo::new(1, 0).is_err());

        let mut sys = AoutSysCommon::default();
        sys.i_rate = 48_000;
        sys.i_bytes_per_frame = 4;
        sys.i_frame_length = 1;
        // 48_000 frames * 4 bytes = 192_000 bytes = 1 second = CLOCK_FREQ ticks
        assert_eq!(sys.bytes_to_ticks(192_000), CLOCK_FREQ);
        assert_eq!(sys.bytes_to_frames(400), 100);
        assert_eq!(sys.frames_to_bytes(100), 400);
    }

    #[test]
    fn play_render_drain_pause_mute_and_time_get_state_machine() {
        let mut aout = AudioOutput::new();
        ca_open(&mut aout).unwrap();
        let mut au = au_new_output_instance(&mut aout, AUDIO_UNIT_SUBTYPE_HAL_OUTPUT).unwrap();
        let mut fmt = AudioSampleFormat::pcm(VlcFourcc::from_bytes(*b"f32l"), 48_000, 2, 32);
        let mut warn = false;

        au_initialize(
            &mut aout,
            &mut au,
            &mut fmt,
            None,
            vlc_tick_from_ms(10),
            Some(test_latency_cb),
            &mut warn,
        )
        .unwrap();
        assert!(au.initialized);
        assert!(!warn);

        // Enqueue 8 bytes (1 frame @ 8 bytes/frame, 48kHz -> ~20 us) and 8 more bytes
        let mut f1 = VlcFrame::new(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        f1.pts = VLC_TICK_0 + 1000;
        let f2 = VlcFrame::new(vec![9, 10, 11, 12, 13, 14, 15, 16]);
        ca_play(&mut aout, f1, VLC_TICK_0 + 500);
        ca_play(&mut aout, f2, VLC_TICK_0 + 600);
        assert_eq!(aout.sys.i_out_size, 16);

        // Partial render of 6 bytes
        let mut out = [0u8; 6];
        let mut is_silence = true;
        ca_render(&mut aout, 1_000, &mut out, &mut is_silence);
        assert!(!is_silence);
        assert_eq!(out, [1, 2, 3, 4, 5, 6]);
        assert_eq!(aout.sys.i_out_size, 10);
        assert_eq!(aout.sys.i_total_bytes, 6);

        // TimeGet includes dev latency (10ms) + callback latency (5ms) + fifo delay
        let delay = ca_time_get(&aout).unwrap();
        assert!(delay >= vlc_tick_from_ms(15));

        // Mute zeroes output while consuming FIFO
        ca_mute_set(&mut aout, true);
        assert_eq!(aout.effective_gain, 0.0);
        let mut muted_out = [0xAAu8; 4];
        ca_render(&mut aout, 2_000, &mut muted_out, &mut is_silence);
        assert!(is_silence);
        assert_eq!(muted_out, [0, 0, 0, 0]);
        assert_eq!(aout.sys.i_out_size, 6);

        // Drain completes once remaining bytes are rendered
        ca_mute_set(&mut aout, false);
        ca_drain(&mut aout);
        assert!(aout.sys.b_draining);
        let mut tail = [0u8; 6];
        ca_render(&mut aout, 3_000, &mut tail, &mut is_silence);
        assert!(!is_silence);
        assert_eq!(tail, [11, 12, 13, 14, 15, 16]);
        assert!(!aout.sys.b_draining);
        assert_eq!(aout.sys.i_out_size, 0);

        au_uninitialize(&mut aout, &mut au);
        assert!(!au.initialized);
        assert!(!aout.sys.started);
    }

    #[test]
    fn flush_pause_and_device_lost_behavior() {
        let mut aout = AudioOutput::new();
        ca_open(&mut aout).unwrap();
        let fmt = AudioSampleFormat::pcm(VlcFourcc::from_bytes(*b"s16l"), 44_100, 2, 16);
        ca_initialize(&mut aout, &fmt, 0, None).unwrap();

        ca_play(&mut aout, VlcFrame::new(vec![1, 2, 3, 4]), VLC_TICK_0);
        ca_pause(&mut aout, true, VLC_TICK_0 + 100);
        let mut out = [0xFFu8; 4];
        let mut is_silence = false;
        ca_render(&mut aout, 0, &mut out, &mut is_silence);
        assert!(is_silence);
        assert_eq!(out, [0, 0, 0, 0]);
        assert_eq!(aout.sys.i_out_size, 4);

        ca_flush(&mut aout);
        assert_eq!(aout.sys.i_out_size, 0);
        assert!(!aout.sys.b_played);

        ca_set_alive_state(&mut aout, false);
        assert!(aout.sys.b_device_lost);
        assert!(ca_time_get(&aout).is_err());
        ca_reset_device_lost(&mut aout);
        assert!(!aout.sys.b_device_lost);
    }
}
