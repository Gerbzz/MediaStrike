//! Pure-Rust port of `videolan/vlc` `modules/codec/audiotoolbox_midi.c`.
//!
//! Software MIDI synthesizer decoder originally implemented via Apple's
//! AudioToolbox (`AUGraph` + `DLSSynth`/`MIDISynth` + `PeakLimiter` + `GenericOutput`).
//!
//! Provenance:
//! - Upstream file: `modules/codec/audiotoolbox_midi.c`
//! - Copyright (C) 2017 VLC authors and VideoLAN (Marvin Scholz; based on the
//!   fluidsynth module by Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fs::File;
use std::io::Read;

use crate::prelude::{
    CLOCK_FREQ, EsCategory, VLC_TICK_INVALID, VlcError, VlcFourcc, VlcFrame, VlcResult, VlcTick,
};

/// Module configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "aumidi-";
/// Configuration key for the custom SoundFont file (`CFG_PREFIX "soundfont"`).
pub const CFG_SOUNDFONT: &str = "aumidi-soundfont";
/// Human-readable option title (`SOUNDFONT_TEXT`).
pub const SOUNDFONT_TEXT: &str = "SoundFont file";
/// Human-readable option description (`SOUNDFONT_LONGTEXT`).
pub const SOUNDFONT_LONGTEXT: &str = "SoundFont file to use for software synthesis.";

/// VLC module descriptor metadata from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "AudioToolbox MIDI synthesizer";
pub const MODULE_CAPABILITY: &str = "audio decoder";
pub const MODULE_SCORE: i32 = 100;
pub const MODULE_SHORTNAME: &str = "AUMIDI";
pub const MODULE_CATEGORY: EsCategory = EsCategory::Audio;

/// Standard VLC codec FourCCs used by this module.
pub const VLC_CODEC_MIDI: VlcFourcc = VlcFourcc::from_bytes(*b"MIDI");
pub const VLC_CODEC_FL32: VlcFourcc = if cfg!(target_endian = "little") {
    VlcFourcc::from_bytes(*b"f32l")
} else {
    VlcFourcc::from_bytes(*b"f32b")
};

/// Stereo physical channel bitmask (`AOUT_CHANS_STEREO`).
pub const AOUT_CHAN_LEFT: u32 = 0x0001;
pub const AOUT_CHAN_RIGHT: u32 = 0x0002;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Block flags checked in `DecodeBlock`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0002;

/// Fixed synthesizer output parameters from `Open`.
pub const SYNTH_SAMPLE_RATE: u32 = 44_100;
pub const SYNTH_CHANNELS: u8 = 2;
pub const SYNTH_BITS_PER_SAMPLE: u8 = 32;
pub const BYTES_PER_SAMPLE: usize = std::mem::size_of::<f32>();
pub const BYTES_PER_FRAME: usize = BYTES_PER_SAMPLE * (SYNTH_CHANNELS as usize);

/// Conservative default slice limit (`kAudioUnitDefaultMaxFrames`).
pub const AUDIO_UNIT_DEFAULT_MAX_FRAMES: u32 = 1024;

/// Number of MIDI channels (0..15).
pub const MIDI_CHANNEL_COUNT: usize = 16;

/// OSStatus / AudioUnit result codes.
pub type OsStatus = i32;
pub const NO_ERR: OsStatus = 0;
pub const K_AUDIO_UNIT_ERR_UNINITIALIZED: OsStatus = -10867;
pub const K_AUDIO_UNIT_ERR_FORMAT_NOT_SUPPORTED: OsStatus = -10868;
pub const K_AUDIO_UNIT_ERR_INVALID_FILE: OsStatus = -10871;
pub const K_AUDIO_UNIT_ERR_INVALID_PROPERTY: OsStatus = -10879;
pub const K_AUDIO_UNIT_ERR_INVALID_PARAMETER: OsStatus = -50;

/// Four-character OSType helper for CoreAudio component constants.
pub type FourCharCode = u32;

pub const fn four_char_code(bytes: [u8; 4]) -> FourCharCode {
    u32::from_be_bytes(bytes)
}

pub const K_AUDIO_UNIT_MANUFACTURER_APPLE: FourCharCode = four_char_code(*b"appl");
pub const K_AUDIO_UNIT_TYPE_MUSIC_DEVICE: FourCharCode = four_char_code(*b"aumu");
pub const K_AUDIO_UNIT_TYPE_EFFECT: FourCharCode = four_char_code(*b"aufx");
pub const K_AUDIO_UNIT_TYPE_OUTPUT: FourCharCode = four_char_code(*b"auou");

pub const K_AUDIO_UNIT_SUBTYPE_MIDI_SYNTH: FourCharCode = four_char_code(*b"msyn");
pub const K_AUDIO_UNIT_SUBTYPE_DLS_SYNTH: FourCharCode = four_char_code(*b"dls ");
pub const K_AUDIO_UNIT_SUBTYPE_PEAK_LIMITER: FourCharCode = four_char_code(*b"lmtr");
pub const K_AUDIO_UNIT_SUBTYPE_GENERIC_OUTPUT: FourCharCode = four_char_code(*b"genr");

pub const K_AUDIO_FORMAT_LINEAR_PCM: FourCharCode = four_char_code(*b"lpcm");
pub const K_AUDIO_FORMAT_FLAG_IS_FLOAT: u32 = 1 << 0;
pub const K_AUDIO_FORMAT_FLAG_IS_PACKED: u32 = 1 << 3;
pub const K_AUDIO_TIME_STAMP_SAMPLE_TIME_VALID: u32 = 1 << 0;

/// MIDI message and controller constants ported from the C enum.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MidiMessage {
    NoteOff = 0x80,
    NoteOn = 0x90,
    PolyPressure = 0xA0,
    ControlChange = 0xB0,
    ProgramChange = 0xC0,
    ChannelPressure = 0xD0,
    PitchWheel = 0xE0,
    SysEx = 0xF0,
    SysExEnd = 0xF7,
}

pub const MIDI_MESSAGE_NOTE_OFF: u8 = MidiMessage::NoteOff as u8;
pub const MIDI_MESSAGE_NOTE_ON: u8 = MidiMessage::NoteOn as u8;
pub const MIDI_MESSAGE_POLY_PRESSURE: u8 = MidiMessage::PolyPressure as u8;
pub const MIDI_MESSAGE_CONTROL_CHANGE: u8 = MidiMessage::ControlChange as u8;
pub const MIDI_MESSAGE_PROGRAM_CHANGE: u8 = MidiMessage::ProgramChange as u8;
pub const MIDI_MESSAGE_CHANNEL_PRESSURE: u8 = MidiMessage::ChannelPressure as u8;
pub const MIDI_MESSAGE_PITCH_WHEEL: u8 = MidiMessage::PitchWheel as u8;
pub const MIDI_MESSAGE_SYS_EX: u8 = MidiMessage::SysEx as u8;
pub const MIDI_MESSAGE_SYS_EX_END: u8 = MidiMessage::SysExEnd as u8;

pub const MIDI_MESSAGE_BANK_MSB_CONTROL: u8 = 0;
pub const MIDI_MESSAGE_BANK_LSB_CONTROL: u8 = 32;

pub const MIDI_CONTROLLER_ALL_SOUND_OFF: u8 = 0x78;
pub const MIDI_CONTROLLER_RESET_ALL_CONTROLLERS: u8 = 0x79;
pub const MIDI_CONTROLLER_ALL_NOTES_OFF: u8 = 0x7B;

/// Mirrors VLC's `date_t` exact sample-to-tick accumulator without cumulative drift.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for VlcDate {
    fn default() -> Self {
        Self::new(SYNTH_SAMPLE_RATE, 1)
    }
}

impl VlcDate {
    /// Mirrors `date_Init(date_t *, uint32_t num, uint32_t den)`.
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Mirrors `date_Set(date_t *, vlc_tick_t)`.
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Mirrors `date_Get(const date_t *)`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Increment(date_t *, uint32_t i_nb_samples)`.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as u128;
        let total = (nb_samples as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128)
            + (self.remainder as u128);
        let ticks = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(ticks);
        self.date
    }
}

/// Output audio stream format corresponding to VLC `audio_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub codec: VlcFourcc,
    pub bits_per_sample: u8,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_FL32,
            bits_per_sample: SYNTH_BITS_PER_SAMPLE,
            rate: SYNTH_SAMPLE_RATE,
            channels: SYNTH_CHANNELS,
            physical_channels: AOUT_CHANS_STEREO,
        }
    }
}

/// Decoder input/output configuration matching `decoder_t` fields used by `Open`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderConfig {
    pub input_codec: VlcFourcc,
    pub soundfont_path: Option<String>,
    pub target_ios: bool,
}

impl Default for DecoderConfig {
    fn default() -> Self {
        Self {
            input_codec: VLC_CODEC_MIDI,
            soundfont_path: None,
            target_ios: cfg!(any(target_os = "ios", target_os = "tvos")),
        }
    }
}

/// Diagnostic log level emitted by the decoder (`msg_Dbg`, `msg_Warn`, `msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Captured diagnostic message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// CoreAudio `AudioComponentDescription` equivalent.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioComponentDescription {
    pub component_type: FourCharCode,
    pub component_sub_type: FourCharCode,
    pub component_manufacturer: FourCharCode,
}

/// CoreAudio `AudioStreamBasicDescription` equivalent.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AudioStreamBasicDescription {
    pub format_id: FourCharCode,
    pub format_flags: u32,
    pub sample_rate: f64,
    pub frames_per_packet: u32,
    pub channels_per_frame: u32,
    pub bytes_per_frame: u32,
    pub bytes_per_packet: u32,
    pub bits_per_channel: u32,
}

impl Default for AudioStreamBasicDescription {
    fn default() -> Self {
        let bytes_per_sample = BYTES_PER_SAMPLE as u32;
        let channels_per_frame = SYNTH_CHANNELS as u32;
        let frames_per_packet = 1;
        let bytes_per_frame = bytes_per_sample * channels_per_frame;
        Self {
            format_id: K_AUDIO_FORMAT_LINEAR_PCM,
            format_flags: K_AUDIO_FORMAT_FLAG_IS_FLOAT | K_AUDIO_FORMAT_FLAG_IS_PACKED,
            sample_rate: SYNTH_SAMPLE_RATE as f64,
            frames_per_packet,
            channels_per_frame,
            bytes_per_frame,
            bytes_per_packet: bytes_per_frame * frames_per_packet,
            bits_per_channel: 8 * bytes_per_sample,
        }
    }
}

/// CoreAudio `AudioTimeStamp` equivalent.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioTimeStamp {
    pub sample_time: f64,
    pub flags: u32,
}

/// Handle to a node in an `AuGraph`.
pub type AuNode = usize;

/// Role of a node inside the AudioUnit graph.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AuNodeKind {
    Synth,
    PeakLimiter,
    GenericOutput,
}

/// Metadata stored for each node added via `AddAppleAUNode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AuNodeDescriptor {
    pub id: AuNode,
    pub kind: AuNodeKind,
    pub component: AudioComponentDescription,
}

/// Directed audio connection between nodes in the graph.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AuConnection {
    pub source_node: AuNode,
    pub source_output: u32,
    pub dest_node: AuNode,
    pub dest_input: u32,
}

#[derive(Debug, Copy, Clone)]
struct MidiChannelState {
    bank_msb: u8,
    bank_lsb: u8,
    program: u8,
    volume: f32,
    pan: f32,
    pitch_bend_semitones: f32,
    pressure: u8,
}

impl Default for MidiChannelState {
    fn default() -> Self {
        Self {
            bank_msb: 0,
            bank_lsb: 0,
            program: 0,
            volume: 1.0,
            pan: 0.5,
            pitch_bend_semitones: 0.0,
            pressure: 0,
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct SynthVoice {
    active: bool,
    releasing: bool,
    channel: u8,
    note: u8,
    velocity: f32,
    pressure: f32,
    phase: f32,
    env: f32,
}

impl Default for SynthVoice {
    fn default() -> Self {
        Self {
            active: false,
            releasing: false,
            channel: 0,
            note: 0,
            velocity: 0.0,
            pressure: 0.0,
            phase: 0.0,
            env: 0.0,
        }
    }
}

const MAX_POLYPHONY: usize = 64;

/// Pure-Rust polyphonic software MIDI synthesizer + peak limiter modeled after
/// Apple's `DLSSynth`/`MIDISynth` -> `PeakLimiter` -> `GenericOutput` graph.
#[derive(Debug, Clone)]
pub struct AuGraph {
    nodes: Vec<AuNodeDescriptor>,
    connections: Vec<AuConnection>,
    pub synth_node: Option<AuNode>,
    pub output_node: Option<AuNode>,
    pub is_open: bool,
    pub is_initialized: bool,
    pub is_running: bool,
    pub soundfont_path: Option<String>,
    pub stream_format: AudioStreamBasicDescription,
    pub max_frames_per_slice: u32,
    channels: [MidiChannelState; MIDI_CHANNEL_COUNT],
    voices: [SynthVoice; MAX_POLYPHONY],
    last_sample_time: f64,
    midi_events_received: u64,
}

impl AuGraph {
    /// Creates an empty `AuGraph` (`NewAUGraph`).
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            connections: Vec::new(),
            synth_node: None,
            output_node: None,
            is_open: false,
            is_initialized: false,
            is_running: false,
            soundfont_path: None,
            stream_format: AudioStreamBasicDescription::default(),
            max_frames_per_slice: AUDIO_UNIT_DEFAULT_MAX_FRAMES,
            channels: [MidiChannelState::default(); MIDI_CHANNEL_COUNT],
            voices: [SynthVoice::default(); MAX_POLYPHONY],
            last_sample_time: 0.0,
            midi_events_received: 0,
        }
    }

    /// Mirrors `AddAppleAUNode(AUGraph, OSType, OSType, AUNode *)`.
    pub fn add_apple_au_node(
        &mut self,
        component_type: FourCharCode,
        component_sub_type: FourCharCode,
    ) -> Result<AuNode, OsStatus> {
        let kind = match (component_type, component_sub_type) {
            (K_AUDIO_UNIT_TYPE_MUSIC_DEVICE, K_AUDIO_UNIT_SUBTYPE_DLS_SYNTH)
            | (K_AUDIO_UNIT_TYPE_MUSIC_DEVICE, K_AUDIO_UNIT_SUBTYPE_MIDI_SYNTH) => AuNodeKind::Synth,
            (K_AUDIO_UNIT_TYPE_EFFECT, K_AUDIO_UNIT_SUBTYPE_PEAK_LIMITER) => AuNodeKind::PeakLimiter,
            (K_AUDIO_UNIT_TYPE_OUTPUT, K_AUDIO_UNIT_SUBTYPE_GENERIC_OUTPUT) => {
                AuNodeKind::GenericOutput
            }
            _ => return Err(K_AUDIO_UNIT_ERR_INVALID_PARAMETER),
        };

        let id = self.nodes.len();
        self.nodes.push(AuNodeDescriptor {
            id,
            kind,
            component: AudioComponentDescription {
                component_type,
                component_sub_type,
                component_manufacturer: K_AUDIO_UNIT_MANUFACTURER_APPLE,
            },
        });
        Ok(id)
    }

    /// Mirrors `CreateAUGraph` topology setup (`synth -> limiter -> output`).
    pub fn create_default_midi_graph(target_ios: bool) -> Result<Self, OsStatus> {
        let mut graph = Self::new();
        let synth_subtype = if target_ios {
            K_AUDIO_UNIT_SUBTYPE_MIDI_SYNTH
        } else {
            K_AUDIO_UNIT_SUBTYPE_DLS_SYNTH
        };

        let synth_node =
            graph.add_apple_au_node(K_AUDIO_UNIT_TYPE_MUSIC_DEVICE, synth_subtype)?;
        let limiter_node = graph.add_apple_au_node(
            K_AUDIO_UNIT_TYPE_EFFECT,
            K_AUDIO_UNIT_SUBTYPE_PEAK_LIMITER,
        )?;
        let out_node = graph.add_apple_au_node(
            K_AUDIO_UNIT_TYPE_OUTPUT,
            K_AUDIO_UNIT_SUBTYPE_GENERIC_OUTPUT,
        )?;

        graph.open()?;
        graph.connect_node_input(synth_node, 0, limiter_node, 0)?;
        graph.connect_node_input(limiter_node, 0, out_node, 0)?;
        graph.synth_node = Some(synth_node);
        graph.output_node = Some(out_node);

        Ok(graph)
    }

    /// Mirrors `AUGraphOpen`.
    pub fn open(&mut self) -> Result<(), OsStatus> {
        if self.nodes.is_empty() {
            return Err(K_AUDIO_UNIT_ERR_INVALID_PARAMETER);
        }
        self.is_open = true;
        Ok(())
    }

    /// Mirrors `AUGraphConnectNodeInput`.
    pub fn connect_node_input(
        &mut self,
        source_node: AuNode,
        source_output: u32,
        dest_node: AuNode,
        dest_input: u32,
    ) -> Result<(), OsStatus> {
        if source_node >= self.nodes.len() || dest_node >= self.nodes.len() {
            return Err(K_AUDIO_UNIT_ERR_INVALID_PARAMETER);
        }
        self.connections.push(AuConnection {
            source_node,
            source_output,
            dest_node,
            dest_input,
        });
        Ok(())
    }

    /// Sets custom SoundFont path (`kMusicDeviceProperty_SoundBankURL`).
    pub fn set_soundbank_path(&mut self, path: &str) -> Result<(), OsStatus> {
        if self.synth_node.is_none() {
            return Err(K_AUDIO_UNIT_ERR_INVALID_PROPERTY);
        }
        self.soundfont_path = Some(path.to_owned());
        Ok(())
    }

    /// Mirrors `AudioUnitSetProperty(..., kAudioUnitProperty_StreamFormat, ...)`.
    pub fn set_output_stream_format(
        &mut self,
        asbd: AudioStreamBasicDescription,
    ) -> Result<(), OsStatus> {
        let valid = asbd.format_id == K_AUDIO_FORMAT_LINEAR_PCM
            && (asbd.format_flags & K_AUDIO_FORMAT_FLAG_IS_FLOAT) != 0
            && asbd.sample_rate > 0.0
            && asbd.channels_per_frame == SYNTH_CHANNELS as u32
            && asbd.bits_per_channel == SYNTH_BITS_PER_SAMPLE as u32
            && asbd.bytes_per_frame == BYTES_PER_FRAME as u32;
        if !valid {
            return Err(K_AUDIO_UNIT_ERR_FORMAT_NOT_SUPPORTED);
        }
        self.stream_format = asbd;
        Ok(())
    }

    /// Mirrors `AudioUnitGetProperty(..., kAudioUnitProperty_MaximumFramesPerSlice, ...)`.
    pub fn get_max_frames_per_slice(&self) -> Result<u32, OsStatus> {
        if !self.is_open {
            return Err(K_AUDIO_UNIT_ERR_UNINITIALIZED);
        }
        Ok(self.max_frames_per_slice)
    }

    /// Mirrors `AUGraphInitialize`. Validates custom SoundFont if configured.
    pub fn initialize(&mut self) -> Result<(), OsStatus> {
        if !self.is_open || self.synth_node.is_none() || self.output_node.is_none() {
            return Err(K_AUDIO_UNIT_ERR_UNINITIALIZED);
        }
        if let Some(ref sf_path) = self.soundfont_path {
            if !validate_soundfont_file(sf_path) {
                return Err(K_AUDIO_UNIT_ERR_INVALID_FILE);
            }
        }
        self.is_initialized = true;
        Ok(())
    }

    /// Mirrors `AUGraphStart`.
    pub fn start(&mut self) -> Result<(), OsStatus> {
        if !self.is_initialized {
            return Err(K_AUDIO_UNIT_ERR_UNINITIALIZED);
        }
        self.is_running = true;
        Ok(())
    }

    /// Mirrors `AUGraphStop`.
    pub fn stop(&mut self) {
        self.is_running = false;
    }

    /// Mirrors `DisposeAUGraph`.
    pub fn dispose(&mut self) {
        self.is_running = false;
        self.is_initialized = false;
        self.is_open = false;
        self.voices = [SynthVoice::default(); MAX_POLYPHONY];
    }

    /// Returns the registered nodes in graph creation order.
    pub fn nodes(&self) -> &[AuNodeDescriptor] {
        &self.nodes
    }

    /// Returns the connections in the graph.
    pub fn connections(&self) -> &[AuConnection] {
        &self.connections
    }

    /// Number of MIDI events dispatched to the synthesizer unit.
    pub const fn midi_events_received(&self) -> u64 {
        self.midi_events_received
    }

    /// Number of currently sounding voices.
    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    /// Returns `(bank_msb, bank_lsb, program)` for a MIDI channel (0..15).
    pub fn channel_program(&self, channel: usize) -> Option<(u8, u8, u8)> {
        self.channels
            .get(channel)
            .map(|ch| (ch.bank_msb, ch.bank_lsb, ch.program))
    }

    /// Returns the last `AudioTimeStamp::sample_time` passed to `render`.
    pub const fn last_sample_time(&self) -> f64 {
        self.last_sample_time
    }

    /// Mirrors `MusicDeviceMIDIEvent(synthUnit, inStatus, inData1, inData2, inOffsetSampleFrame)`.
    pub fn music_device_midi_event(
        &mut self,
        status: u8,
        data1: u8,
        data2: u8,
        _offset_sample_frame: u32,
    ) -> OsStatus {
        self.midi_events_received = self.midi_events_received.saturating_add(1);
        let msg_type = status & 0xF0;
        let channel = (status & 0x0F) as usize;

        match msg_type {
            MIDI_MESSAGE_NOTE_OFF => {
                self.note_off(channel as u8, data1 & 0x7F);
            }
            MIDI_MESSAGE_NOTE_ON => {
                let note = data1 & 0x7F;
                let velocity = data2 & 0x7F;
                if velocity == 0 {
                    self.note_off(channel as u8, note);
                } else {
                    self.note_on(channel as u8, note, velocity);
                }
            }
            MIDI_MESSAGE_POLY_PRESSURE => {
                let note = data1 & 0x7F;
                let pressure = (data2 & 0x7F) as f32 / 127.0;
                for v in &mut self.voices {
                    if v.active && v.channel == channel as u8 && v.note == note {
                        v.pressure = pressure;
                    }
                }
            }
            MIDI_MESSAGE_CONTROL_CHANGE => {
                let cc = data1 & 0x7F;
                let val = data2 & 0x7F;
                match cc {
                    MIDI_MESSAGE_BANK_MSB_CONTROL => {
                        self.channels[channel].bank_msb = val;
                    }
                    MIDI_MESSAGE_BANK_LSB_CONTROL => {
                        self.channels[channel].bank_lsb = val;
                    }
                    7 => {
                        self.channels[channel].volume = val as f32 / 127.0;
                    }
                    10 => {
                        self.channels[channel].pan = val as f32 / 127.0;
                    }
                    MIDI_CONTROLLER_ALL_SOUND_OFF => {
                        for v in &mut self.voices {
                            if v.channel == channel as u8 {
                                *v = SynthVoice::default();
                            }
                        }
                    }
                    MIDI_CONTROLLER_RESET_ALL_CONTROLLERS => {
                        let ch = &mut self.channels[channel];
                        ch.volume = 1.0;
                        ch.pan = 0.5;
                        ch.pitch_bend_semitones = 0.0;
                        ch.pressure = 0;
                    }
                    MIDI_CONTROLLER_ALL_NOTES_OFF => {
                        for v in &mut self.voices {
                            if v.active && v.channel == channel as u8 {
                                v.releasing = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
            MIDI_MESSAGE_PROGRAM_CHANGE => {
                self.channels[channel].program = data1 & 0x7F;
            }
            MIDI_MESSAGE_CHANNEL_PRESSURE => {
                self.channels[channel].pressure = data1 & 0x7F;
            }
            MIDI_MESSAGE_PITCH_WHEEL => {
                let raw = (((data2 & 0x7F) as i32) << 7) | ((data1 & 0x7F) as i32);
                let normalized = (raw - 8192) as f32 / 8192.0;
                self.channels[channel].pitch_bend_semitones = normalized * 2.0;
            }
            _ => return K_AUDIO_UNIT_ERR_INVALID_PARAMETER,
        }

        NO_ERR
    }

    fn note_on(&mut self, channel: u8, note: u8, velocity: u8) {
        let vel = (velocity as f32) / 127.0;
        // Retrigger existing voice for same channel/note if present.
        if let Some(slot) = self
            .voices
            .iter()
            .position(|v| v.active && v.channel == channel && v.note == note)
        {
            self.voices[slot] = SynthVoice {
                active: true,
                releasing: false,
                channel,
                note,
                velocity: vel,
                pressure: 0.0,
                phase: 0.0,
                env: 1.0,
            };
            return;
        }

        // Otherwise choose a free voice slot, or steal the quietest releasing/active voice.
        let slot = self
            .voices
            .iter()
            .position(|v| !v.active)
            .or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| v.releasing)
                    .min_by(|(_, a), (_, b)| a.env.total_cmp(&b.env))
                    .map(|(idx, _)| idx)
            })
            .unwrap_or(0);

        self.voices[slot] = SynthVoice {
            active: true,
            releasing: false,
            channel,
            note,
            velocity: vel,
            pressure: 0.0,
            phase: 0.0,
            env: 1.0,
        };
    }

    fn note_off(&mut self, channel: u8, note: u8) {
        for v in &mut self.voices {
            if v.active && v.channel == channel && v.note == note {
                v.releasing = true;
            }
        }
    }

    /// Mirrors `AudioUnitRender(outputUnit, NULL, &timestamp, 0, chunk_frames, &bufferList)`.
    pub fn render(
        &mut self,
        timestamp: &AudioTimeStamp,
        chunk_frames: u32,
        output_bytes: &mut [u8],
    ) -> OsStatus {
        if !self.is_running {
            return K_AUDIO_UNIT_ERR_UNINITIALIZED;
        }
        if (timestamp.flags & K_AUDIO_TIME_STAMP_SAMPLE_TIME_VALID) == 0 {
            return K_AUDIO_UNIT_ERR_INVALID_PARAMETER;
        }
        let expected_bytes = (chunk_frames as usize) * BYTES_PER_FRAME;
        if output_bytes.len() < expected_bytes {
            return K_AUDIO_UNIT_ERR_INVALID_PARAMETER;
        }

        self.last_sample_time = timestamp.sample_time;
        let sample_rate = self.stream_format.sample_rate.max(1.0) as f32;
        let release_step = 1.0 / (0.04 * sample_rate);

        for frame_idx in 0..(chunk_frames as usize) {
            let mut left = 0.0_f32;
            let mut right = 0.0_f32;

            for voice in &mut self.voices {
                if !voice.active {
                    continue;
                }

                let ch = &self.channels[voice.channel as usize];
                let midi_note = (voice.note as f32) + ch.pitch_bend_semitones;
                let freq = 440.0 * 2.0_f32.powf((midi_note - 69.0) / 12.0);
                let phase_inc = freq / sample_rate;

                // Soft additive waveform (fundamental + subtle 2nd harmonic)
                let two_pi_p = voice.phase * std::f32::consts::TAU;
                let raw = (two_pi_p.sin() + 0.25 * (2.0 * two_pi_p).sin()) * 0.2;
                let aftertouch = 1.0 + 0.1 * voice.pressure + 0.05 * (ch.pressure as f32 / 127.0);
                let gain = voice.velocity * voice.env * ch.volume * aftertouch;
                let sample = raw * gain;

                let pan_r = ch.pan.clamp(0.0, 1.0);
                let pan_l = 1.0 - pan_r;
                left += sample * pan_l;
                right += sample * pan_r;

                voice.phase += phase_inc;
                if voice.phase >= 1.0 {
                    voice.phase -= voice.phase.floor();
                }

                if voice.releasing {
                    voice.env -= release_step;
                    if voice.env <= 0.0001 {
                        *voice = SynthVoice::default();
                    }
                }
            }

            // PeakLimiter unit: soft-knee peak limiting into [-1.0, 1.0].
            left = peak_limit(left);
            right = peak_limit(right);

            let base = frame_idx * BYTES_PER_FRAME;
            output_bytes[base..base + BYTES_PER_SAMPLE].copy_from_slice(&left.to_ne_bytes());
            output_bytes[base + BYTES_PER_SAMPLE..base + BYTES_PER_FRAME]
                .copy_from_slice(&right.to_ne_bytes());
        }

        NO_ERR
    }
}

impl Default for AuGraph {
    fn default() -> Self {
        Self::new()
    }
}

fn peak_limit(x: f32) -> f32 {
    let abs = x.abs();
    if abs <= 0.95 {
        x
    } else {
        x.signum() * (0.95 + 0.05 * ((abs - 0.95) / (1.0 + (abs - 0.95))))
    }
}

/// Validates a SoundFont/DLS file by checking readability and RIFF (`sfbk`/`DLS `) magic.
fn validate_soundfont_file(path: &str) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut header = [0u8; 12];
    if file.read_exact(&mut header).is_err() {
        return false;
    }
    let is_riff = &header[0..4] == b"RIFF";
    let is_sf2_or_dls = &header[8..12] == b"sfbk" || &header[8..12] == b"DLS ";
    is_riff && is_sf2_or_dls
}

/// Pure-Rust representation of `decoder_sys_t` and VLC `decoder_t` callbacks
/// (`Open`, `Close`, `Flush`, `DecodeBlock`, `RenderAudioUnit`, `SetSoundfont`).
#[derive(Debug, Clone)]
pub struct AudioToolboxMidiDecoder {
    pub graph: AuGraph,
    pub end_date: VlcDate,
    pub sysex_in_progress: bool,
    pub max_frames_per_slice: u32,
    pub sample_time: i64,
    pub fmt_out: AudioFormat,
    logs: Vec<LogEntry>,
}

impl AudioToolboxMidiDecoder {
    /// Mirrors `Open(vlc_object_t *)`.
    pub fn open(config: &DecoderConfig) -> VlcResult<Self> {
        if config.input_codec != VLC_CODEC_MIDI {
            return Err(VlcError::Generic("unsupported codec (expected MIDI)".into()));
        }

        let mut logs = Vec::new();
        let mut graph = AuGraph::create_default_midi_graph(config.target_ios).map_err(|status| {
            VlcError::Generic(format!("failed to create audiograph ({status})"))
        })?;

        let sf_opt = config
            .soundfont_path
            .as_deref()
            .filter(|s| !s.is_empty());
        Self::set_soundfont(&mut graph, sf_opt, &mut logs)?;

        let fmt_out = AudioFormat::default();
        let asbd = AudioStreamBasicDescription::default();
        if let Err(status) = graph.set_output_stream_format(asbd) {
            graph.dispose();
            return Err(VlcError::Generic(format!(
                "failed setting output format for output unit ({status})"
            )));
        }

        let max_frames_per_slice = match graph.get_max_frames_per_slice() {
            Ok(max_frames) if max_frames > 0 => max_frames,
            _ => AUDIO_UNIT_DEFAULT_MAX_FRAMES,
        };

        if let Err(status) = graph.initialize() {
            let msg = if status == K_AUDIO_UNIT_ERR_INVALID_FILE {
                "failed initializing audiograph: invalid soundfont file".to_string()
            } else {
                format!("failed initializing audiograph ({status})")
            };
            graph.dispose();
            return Err(VlcError::Generic(msg));
        }

        // Prepare MIDI soundbank
        graph.music_device_midi_event(
            MIDI_MESSAGE_CONTROL_CHANGE,
            MIDI_MESSAGE_BANK_MSB_CONTROL,
            0,
            0,
        );

        if let Err(status) = graph.start() {
            graph.dispose();
            return Err(VlcError::Generic(format!(
                "failed starting audiograph ({status})"
            )));
        }

        Ok(Self {
            graph,
            end_date: VlcDate::new(fmt_out.rate, 1),
            sysex_in_progress: false,
            max_frames_per_slice,
            sample_time: 0,
            fmt_out,
            logs,
        })
    }

    /// Mirrors `SetSoundfont(decoder_t *, AudioUnit, const char *)`.
    fn set_soundfont(
        graph: &mut AuGraph,
        sf_path: Option<&str>,
        logs: &mut Vec<LogEntry>,
    ) -> VlcResult<()> {
        let Some(path) = sf_path else {
            logs.push(LogEntry {
                level: LogLevel::Debug,
                message: "using default soundfont".to_string(),
            });
            return Ok(());
        };

        logs.push(LogEntry {
            level: LogLevel::Debug,
            message: format!("using custom soundfont: '{path}'"),
        });

        if let Err(status) = graph.set_soundbank_path(path) {
            logs.push(LogEntry {
                level: LogLevel::Error,
                message: format!("failed setting custom SoundFont for MIDI synthesis ({status})"),
            });
            graph.dispose();
            return Err(VlcError::Generic(format!(
                "failed setting custom SoundFont for MIDI synthesis ({status})"
            )));
        }
        Ok(())
    }

    /// Mirrors `Close(vlc_object_t *)`.
    pub fn close(mut self) {
        self.graph.stop();
        self.graph.dispose();
    }

    /// Mirrors `Flush(decoder_t *)`.
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
        self.sysex_in_progress = false;
        self.sample_time = 0;

        // Turn all sound on all channels off so old notes do not keep playing.
        for channel in 0..MIDI_CHANNEL_COUNT as u8 {
            self.graph.music_device_midi_event(
                MIDI_MESSAGE_CONTROL_CHANGE | channel,
                MIDI_CONTROLLER_ALL_SOUND_OFF,
                0,
                0,
            );
        }
    }

    /// Mirrors `RenderAudioUnit(decoder_t *, decoder_sys_t *, block_t *, unsigned, int64_t)`.
    pub fn render_audio_unit(
        &mut self,
        out_frame: &mut VlcFrame,
        frames: u32,
        base_sample_time: i64,
    ) -> VlcResult<()> {
        let expected_len = (frames as usize) * BYTES_PER_FRAME;
        if out_frame.data.len() < expected_len {
            return Err(VlcError::InvalidArg("output buffer smaller than frame count".into()));
        }

        let max_frames = self.max_frames_per_slice.max(1);
        let mut rendered: u32 = 0;

        while rendered < frames {
            let chunk_frames = (frames - rendered).min(max_frames);
            let byte_start = (rendered as usize) * BYTES_PER_FRAME;
            let byte_end = byte_start + (chunk_frames as usize) * BYTES_PER_FRAME;

            let timestamp = AudioTimeStamp {
                sample_time: (base_sample_time + rendered as i64) as f64,
                flags: K_AUDIO_TIME_STAMP_SAMPLE_TIME_VALID,
            };

            let status = self.graph.render(
                &timestamp,
                chunk_frames,
                &mut out_frame.data[byte_start..byte_end],
            );
            if status != NO_ERR {
                self.logs.push(LogEntry {
                    level: LogLevel::Warn,
                    message: format!("rendering audio unit failed: {status}"),
                });
                return Err(VlcError::Generic(format!(
                    "rendering audio unit failed: {status}"
                )));
            }

            rendered += chunk_frames;
        }

        Ok(())
    }

    /// Mirrors `DecodeBlock(decoder_t *, block_t *)`.
    ///
    /// Returns `Ok(Some(audio_frame))` when audio was synthesized (`decoder_QueueAudio`),
    /// or `Ok(None)` when the input packet was consumed without emitting audio
    /// (drain `None`, corrupted packet, past PTS, SysEx fragment, or zero-frame delta).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        let Some(block) = block else {
            // No Drain
            return Ok(None);
        };

        if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if block.pts != VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
            self.end_date.set(block.pts);
            self.sample_time = 0;
        } else if block.pts < self.end_date.get() {
            self.logs.push(LogEntry {
                level: LogLevel::Warn,
                message: "MIDI message in the past?".to_string(),
            });
            return Ok(None);
        }

        if block.data.is_empty() {
            return Ok(None);
        }

        let event = block.data[0];
        let data1 = block.data.get(1).copied().unwrap_or(0);
        let data2 = block.data.get(2).copied().unwrap_or(0);
        let sysex_continue =
            self.sysex_in_progress && (event < 0x80 || event == MIDI_MESSAGE_SYS_EX_END);

        if event == MIDI_MESSAGE_SYS_EX || sysex_continue {
            let ends_here = block.data.last().copied() == Some(MIDI_MESSAGE_SYS_EX_END);
            self.sysex_in_progress = !ends_here;
            return Ok(None);
        }

        match event & 0xF0 {
            MIDI_MESSAGE_NOTE_OFF
            | MIDI_MESSAGE_NOTE_ON
            | MIDI_MESSAGE_POLY_PRESSURE
            | MIDI_MESSAGE_CONTROL_CHANGE
            | MIDI_MESSAGE_PROGRAM_CHANGE
            | MIDI_MESSAGE_CHANNEL_PRESSURE
            | MIDI_MESSAGE_PITCH_WHEEL => {
                self.sysex_in_progress = false;
                self.graph.music_device_midi_event(event, data1, data2, 0);
            }
            other => {
                self.sysex_in_progress = false;
                self.logs.push(LogEntry {
                    level: LogLevel::Warn,
                    message: format!("unhandled MIDI event: {other:x}"),
                });
            }
        }

        // Calculate frame count: simplification of 44100 / 1000000.
        let delta_ticks = block.pts.saturating_sub(self.end_date.get()).max(0) as u128;
        let frames = ((delta_ticks * 441) / 10_000) as u32;
        if frames == 0 {
            return Ok(None);
        }

        let mut out_frame = VlcFrame::new(vec![0u8; (frames as usize) * BYTES_PER_FRAME]);
        out_frame.nb_samples = frames;
        out_frame.pts = self.end_date.get();
        let base_sample_time = self.sample_time;
        out_frame.length = self.end_date.increment(frames) - out_frame.pts;
        self.sample_time += frames as i64;

        if self
            .render_audio_unit(&mut out_frame, frames, base_sample_time)
            .is_err()
        {
            return Ok(None);
        }

        Ok(Some(out_frame))
    }

    /// Returns captured diagnostic log entries.
    pub fn logs(&self) -> &[LogEntry] {
        &self.logs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::{VLC_TICK_0, vlc_tick_from_ms};

    #[test]
    fn open_rejects_non_midi_and_configures_stereo_fl32_graph() {
        let bad_cfg = DecoderConfig {
            input_codec: VlcFourcc::from_bytes(*b"mp4a"),
            ..DecoderConfig::default()
        };
        assert!(AudioToolboxMidiDecoder::open(&bad_cfg).is_err());

        let ok_cfg = DecoderConfig::default();
        let dec = AudioToolboxMidiDecoder::open(&ok_cfg).expect("open MIDI decoder");
        assert_eq!(dec.fmt_out.codec, VLC_CODEC_FL32);
        assert_eq!(dec.fmt_out.rate, 44_100);
        assert_eq!(dec.fmt_out.channels, 2);
        assert_eq!(dec.fmt_out.bits_per_sample, 32);
        assert_eq!(dec.fmt_out.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(dec.max_frames_per_slice, AUDIO_UNIT_DEFAULT_MAX_FRAMES);
        assert!(dec.graph.is_open && dec.graph.is_initialized && dec.graph.is_running);
        assert_eq!(dec.graph.nodes().len(), 3);
        assert_eq!(dec.graph.connections().len(), 2);
    }

    #[test]
    fn invalid_soundfont_fails_open() {
        let cfg = DecoderConfig {
            soundfont_path: Some("nonexistent_missing_soundfont_file_12345.sf2".into()),
            ..DecoderConfig::default()
        };
        let err = AudioToolboxMidiDecoder::open(&cfg).unwrap_err();
        assert!(err.to_string().contains("invalid soundfont file"));
    }

    #[test]
    fn sysex_continuation_and_flush_state_machine() {
        let mut dec = AudioToolboxMidiDecoder::open(&DecoderConfig::default()).unwrap();

        // Start SysEx without SysExEnd -> stays in sysex_in_progress, emits no audio.
        let mut f1 = VlcFrame::new(vec![MIDI_MESSAGE_SYS_EX, 0x7E, 0x7F]);
        f1.pts = VLC_TICK_0;
        assert!(dec.decode_block(Some(f1)).unwrap().is_none());
        assert!(dec.sysex_in_progress);

        // Continuation bytes (< 0x80) ending with SysExEnd -> clears flag.
        let mut f2 = VlcFrame::new(vec![0x01, 0x02, MIDI_MESSAGE_SYS_EX_END]);
        f2.pts = VLC_TICK_0 + vlc_tick_from_ms(10);
        assert!(dec.decode_block(Some(f2)).unwrap().is_none());
        assert!(!dec.sysex_in_progress);

        // Flush resets end_date, sample_time, sysex_in_progress, and sends AllSoundOff on 16 channels.
        let events_before = dec.graph.midi_events_received();
        dec.sysex_in_progress = true;
        dec.sample_time = 2048;
        dec.flush();
        assert_eq!(dec.end_date.get(), VLC_TICK_INVALID);
        assert_eq!(dec.sample_time, 0);
        assert!(!dec.sysex_in_progress);
        assert_eq!(
            dec.graph.midi_events_received(),
            events_before + MIDI_CHANNEL_COUNT as u64
        );
    }

    #[test]
    fn note_on_renders_chunked_stereo_pcm_and_past_pts_drops() {
        let mut dec = AudioToolboxMidiDecoder::open(&DecoderConfig::default()).unwrap();

        // First block establishes end_date at t0 (0 frame delta -> no audio yet).
        let mut note_on = VlcFrame::new(vec![MIDI_MESSAGE_NOTE_ON | 0, 69, 100]);
        note_on.pts = VLC_TICK_0;
        assert!(dec.decode_block(Some(note_on)).unwrap().is_none());
        assert_eq!(dec.graph.active_voice_count(), 1);

        // Advance 50 ms -> 50_000 * 441 / 10_000 = 2205 frames (> 1024 slice limit -> multi-chunk render).
        let mut advance = VlcFrame::new(vec![MIDI_MESSAGE_CONTROL_CHANGE | 0, 7, 127]);
        advance.pts = VLC_TICK_0 + vlc_tick_from_ms(50);
        let out = dec
            .decode_block(Some(advance))
            .unwrap()
            .expect("expected 50ms synthesized audio frame");
        assert_eq!(out.nb_samples, 2205);
        assert_eq!(out.data.len(), 2205 * BYTES_PER_FRAME);
        assert_eq!(out.pts, VLC_TICK_0);
        assert_eq!(out.length, vlc_tick_from_ms(50));
        assert_eq!(dec.sample_time, 2205);

        // Verify non-silent finite samples.
        let non_zero_samples = out
            .data
            .chunks_exact(BYTES_PER_SAMPLE)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .filter(|&s| s.is_finite() && s.abs() > 1e-6)
            .count();
        assert!(non_zero_samples > 100);

        // Past PTS should be dropped with warning.
        let mut past = VlcFrame::new(vec![MIDI_MESSAGE_NOTE_OFF | 0, 69, 0]);
        past.pts = VLC_TICK_0 + vlc_tick_from_ms(10);
        assert!(dec.decode_block(Some(past)).unwrap().is_none());
        assert!(
            dec.logs()
                .iter()
                .any(|l| l.level == LogLevel::Warn && l.message.contains("past"))
        );
    }

    #[test]
    fn drain_and_corrupted_discontinuity_handling() {
        let mut dec = AudioToolboxMidiDecoder::open(&DecoderConfig::default()).unwrap();

        // Drain (None) returns Ok(None).
        assert!(dec.decode_block(None).unwrap().is_none());

        // Seed state with a NoteOn at VLC_TICK_0.
        let mut note_on = VlcFrame::new(vec![MIDI_MESSAGE_NOTE_ON | 1, 60, 90]);
        note_on.pts = VLC_TICK_0;
        assert!(dec.decode_block(Some(note_on)).unwrap().is_none());
        assert_eq!(dec.end_date.get(), VLC_TICK_0);

        // Corrupted block triggers Flush and drops without updating end_date.
        let mut corrupted = VlcFrame::new(vec![MIDI_MESSAGE_NOTE_ON | 1, 64, 90]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        corrupted.pts = VLC_TICK_0 + vlc_tick_from_ms(20);
        assert!(dec.decode_block(Some(corrupted)).unwrap().is_none());
        assert_eq!(dec.end_date.get(), VLC_TICK_INVALID);
        assert_eq!(dec.graph.active_voice_count(), 0);
    }
}
