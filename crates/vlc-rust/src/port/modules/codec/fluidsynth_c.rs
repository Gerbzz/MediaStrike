//! Pure-Rust port of `videolan/vlc` `modules/codec/fluidsynth.c`.
//!
//! Software MIDI synthesizer decoder originally authored by Rémi Denis-Courmont
//! (Copyright © 2007), licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Ports module metadata/configuration, SoundFont discovery & loading, VLC
//! `date_t` sample-accurate timestamp progression, MIDI event parsing (SysEx,
//! System Reset, Note Off/On, Polyphonic Key Pressure, Control Change, Program
//! Change, Channel Pressure, Pitch Bend), flush semantics, and stereo `FL32`
//! audio frame synthesis.

use std::f32::consts::TAU;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Module description strings matching `fluidsynth.c`.
pub const MODULE_DESCRIPTION: &str = "FluidSynth MIDI synthesizer";
pub const MODULE_SHORTNAME: &str = "FluidSynth";
pub const MODULE_CAPABILITY: &str = "audio decoder";
pub const MODULE_SCORE: i32 = 100;

pub const SOUNDFONT_TEXT: &str = "SoundFont file";
pub const SOUNDFONT_LONGTEXT: &str = "SoundFont file to use for software synthesis.";
pub const CHORUS_TEXT: &str = "Chorus";
pub const GAIN_TEXT: &str = "Synthesis gain";
pub const GAIN_LONGTEXT: &str = "This gain is applied to synthesis output. High values may cause saturation when many notes are played at a time.";
pub const POLYPHONY_TEXT: &str = "Polyphony";
pub const POLYPHONY_LONGTEXT: &str = "The polyphony defines how many voices can be played at a time. Larger values require more processing power.";
pub const REVERB_TEXT: &str = "Reverb";
pub const SAMPLE_RATE_TEXT: &str = "Sample rate";

pub const MIDI_SETUP_ERR_TITLE: &str = "MIDI synthesis not set up";
pub const MIDI_SETUP_ERR_BODY: &str = "A sound font file (.SF2) is required for MIDI synthesis.\n\
    Please install a sound font and configure it from the VLC preferences \
    (Input / Codecs > Audio codecs > FluidSynth).\n";

/// Default and range constants from `vlc_module_begin ()`.
pub const DEFAULT_SYNTH_CHORUS: bool = true;
pub const DEFAULT_SYNTH_GAIN: f32 = 0.5;
pub const MIN_SYNTH_GAIN: f32 = 0.0;
pub const MAX_SYNTH_GAIN: f32 = 10.0;
pub const DEFAULT_SYNTH_POLYPHONY: u32 = 256;
pub const MIN_SYNTH_POLYPHONY: u32 = 1;
pub const MAX_SYNTH_POLYPHONY: u32 = 65535;
pub const DEFAULT_SYNTH_REVERB: bool = true;
pub const DEFAULT_SYNTH_SAMPLE_RATE: u32 = 44100;
pub const MIN_SYNTH_SAMPLE_RATE: u32 = 22050;
pub const MAX_SYNTH_SAMPLE_RATE: u32 = 96000;

/// Codec FourCC constants (`VLC_CODEC_MIDI`, `VLC_CODEC_FL32`).
pub const VLC_CODEC_MIDI: VlcFourcc = VlcFourcc::from_bytes(*b"MIDI");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Stereo channel mask (`AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT`).
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Block/frame discontinuity and corruption flags (`BLOCK_FLAG_*`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// MIDI channel and note space constants.
pub const MIDI_CHANNEL_COUNT: usize = 16;
pub const MIDI_NOTE_COUNT: usize = 128;

/// Decoder configuration mirroring the VLC module options in `fluidsynth.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct FluidSynthConfig {
    pub soundfont: Option<String>,
    pub synth_chorus: bool,
    pub synth_gain: f32,
    pub synth_polyphony: u32,
    pub synth_reverb: bool,
    pub synth_sample_rate: u32,
}

impl Default for FluidSynthConfig {
    fn default() -> Self {
        Self {
            soundfont: None,
            synth_chorus: DEFAULT_SYNTH_CHORUS,
            synth_gain: DEFAULT_SYNTH_GAIN,
            synth_polyphony: DEFAULT_SYNTH_POLYPHONY,
            synth_reverb: DEFAULT_SYNTH_REVERB,
            synth_sample_rate: DEFAULT_SYNTH_SAMPLE_RATE,
        }
    }
}

impl FluidSynthConfig {
    /// Returns a copy with numeric options clamped to VLC's declared ranges.
    pub fn clamped(&self) -> Self {
        let gain = if self.synth_gain.is_nan() {
            DEFAULT_SYNTH_GAIN
        } else {
            self.synth_gain.clamp(MIN_SYNTH_GAIN, MAX_SYNTH_GAIN)
        };
        Self {
            soundfont: self
                .soundfont
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
            synth_chorus: self.synth_chorus,
            synth_gain: gain,
            synth_polyphony: self
                .synth_polyphony
                .clamp(MIN_SYNTH_POLYPHONY, MAX_SYNTH_POLYPHONY),
            synth_reverb: self.synth_reverb,
            synth_sample_rate: self
                .synth_sample_rate
                .clamp(MIN_SYNTH_SAMPLE_RATE, MAX_SYNTH_SAMPLE_RATE),
        }
    }
}

/// Output PCM audio format configured by `Open` (`p_dec->fmt_out.audio`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioOutFormat {
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u32,
    pub bits_per_sample: u8,
}

impl AudioOutFormat {
    pub const fn stereo_fl32(rate: u32) -> Self {
        Self {
            codec: VLC_CODEC_FL32,
            rate,
            channels: 2,
            physical_channels: AOUT_CHANS_STEREO,
            bits_per_sample: 32,
        }
    }
}

/// Sample-accurate tick accumulator mirroring VLC's `date_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VlcDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl VlcDate {
    /// Initializes a `date_t` with `num / den` ticks per second (`date_Init`).
    pub fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: divider_num.max(1),
            divider_den: divider_den.max(1),
            remainder: 0,
        }
    }

    /// Sets the current timestamp and resets remainder (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as i128;
        let den = self.divider_den as i128;
        let total = (nb_samples as i128) * (CLOCK_FREQ as i128) * den + (self.remainder as i128);
        let delta_ticks = total / num;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(delta_ticks as i64);
        self.date
    }
}

/// Builds the ordered POSIX SoundFont search directories matching `fluidsynth.c`.
pub fn soundfont_search_dirs(user_data_dir: Option<&Path>, data_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(udd) = user_data_dir {
        dirs.push(udd.join("sounds").join("sf2"));
        dirs.push(udd.join("soundfonts"));
    }
    if let Some(dd) = data_dir {
        dirs.push(dd.join("sounds").join("sf2"));
        dirs.push(dd.join("soundfonts"));
        if dd != Path::new("/usr/share") {
            dirs.push(PathBuf::from("/usr/share/sounds/sf2"));
            dirs.push(PathBuf::from("/usr/share/soundfonts"));
        }
    } else {
        dirs.push(PathBuf::from("/usr/share/sounds/sf2"));
        dirs.push(PathBuf::from("/usr/share/soundfonts"));
    }
    dirs
}

/// Discovers `.sf2` candidate files across the standard SoundFont search directories.
pub fn discover_soundfonts(user_data_dir: Option<&Path>, data_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for dir in soundfont_search_dirs(user_data_dir, data_dir) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut dir_files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("sf2"))
            })
            .collect();
        dir_files.sort();
        candidates.extend(dir_files);
    }
    candidates
}

/// Parsed MIDI event from a `block_t` payload (`DecodeBlock`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiEvent<'a> {
    SysEx(&'a [u8]),
    SystemReset,
    NoteOff { channel: u8, key: u8 },
    NoteOn { channel: u8, key: u8, vel: u8 },
    KeyPressure { channel: u8, key: u8, val: u8 },
    ControlChange { channel: u8, ctrl: u8, val: u8 },
    ProgramChange { channel: u8, program: u8 },
    ChannelPressure { channel: u8, val: u8 },
    PitchBend { channel: u8, val: u16 },
    Ignored { status: u8 },
}

/// Error returned when a MIDI block cannot be dispatched (e.g. fragmented SysEx).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiParseError {
    EmptyBuffer,
    FragmentedSysEx,
}

/// Parses a single MIDI packet using the exact logic in `DecodeBlock`.
pub fn parse_midi_payload(buf: &[u8]) -> Result<MidiEvent<'_>, MidiParseError> {
    if buf.is_empty() {
        return Err(MidiParseError::EmptyBuffer);
    }

    let status = buf[0];
    let channel = status & 0x0F;
    let event = status & 0xF0;

    if event == 0xF0 {
        return match channel {
            0 => {
                if buf.len() < 2 || *buf.last().unwrap_or(&0) != 0xF7 {
                    Err(MidiParseError::FragmentedSysEx)
                } else {
                    Ok(MidiEvent::SysEx(&buf[1..buf.len() - 1]))
                }
            }
            7 => Err(MidiParseError::FragmentedSysEx),
            0xF => Ok(MidiEvent::SystemReset),
            _ => Ok(MidiEvent::Ignored { status }),
        };
    }

    let p1 = buf.get(1).map_or(0, |&b| b & 0x7F);
    let p2 = buf.get(2).map_or(0, |&b| b & 0x7F);

    let parsed = match event {
        0x80 => MidiEvent::NoteOff { channel, key: p1 },
        0x90 => MidiEvent::NoteOn {
            channel,
            key: p1,
            vel: p2,
        },
        0xA0 => MidiEvent::KeyPressure {
            channel,
            key: p1,
            val: p2,
        },
        0xB0 => MidiEvent::ControlChange {
            channel,
            ctrl: p1,
            val: p2,
        },
        0xC0 => MidiEvent::ProgramChange {
            channel,
            program: p1,
        },
        0xD0 => MidiEvent::ChannelPressure { channel, val: p1 },
        0xE0 => MidiEvent::PitchBend {
            channel,
            val: ((p2 as u16) << 7) | (p1 as u16),
        },
        _ => MidiEvent::Ignored { status },
    };
    Ok(parsed)
}

/// Abstract FluidSynth engine interface matching the `libfluidsynth` / `fluidlite` calls
/// used in `fluidsynth.c`.
pub trait FluidSynthEngine {
    fn set_sample_rate(&mut self, sample_rate: u32);
    fn sfload(&mut self, path: &str, reset_presets: bool) -> Result<i32, VlcError>;
    fn sfunload(&mut self, sf_id: i32, reset_presets: bool);
    fn set_chorus_on(&mut self, on: bool);
    fn set_gain(&mut self, gain: f32);
    fn set_polyphony(&mut self, polyphony: u32);
    fn set_reverb_on(&mut self, on: bool);
    fn system_reset(&mut self);
    fn program_reset(&mut self);
    fn sysex(&mut self, data: &[u8]);
    fn note_off(&mut self, channel: u8, key: u8);
    fn note_on(&mut self, channel: u8, key: u8, vel: u8);
    fn key_pressure(&mut self, channel: u8, key: u8, val: u8);
    fn cc(&mut self, channel: u8, ctrl: u8, val: u8);
    fn program_change(&mut self, channel: u8, program: u8);
    fn channel_pressure(&mut self, channel: u8, val: u8);
    fn pitch_bend(&mut self, channel: u8, val: u16);
    fn write_float(&mut self, samples: usize, out_interleaved_stereo: &mut [f32]);
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    program: u8,
    volume: u8,
    pan: u8,
    pressure: u8,
    pitch_bend: u16,
    sustain: bool,
}

impl Default for ChannelState {
    fn default() -> Self {
        Self {
            program: 0,
            volume: 100,
            pan: 64,
            pressure: 0,
            pitch_bend: 8192,
            sustain: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Voice {
    channel: u8,
    key: u8,
    key_pressure: u8,
    phase: f32,
    amp: f32,
    releasing: bool,
    sustained: bool,
    age: u64,
}

/// Pure-Rust polyphonic MIDI synthesizer implementing `FluidSynthEngine`.
///
/// Validates RIFF/SF2 SoundFont headers on `sfload` (or accepts virtual soundfonts
/// in-memory when `allow_virtual_soundfont` is enabled for headless testing) and
/// synthesizes stereo `f32` audio buffers.
#[derive(Debug, Clone)]
pub struct BuiltinFluidSynth {
    sample_rate: u32,
    chorus_on: bool,
    reverb_on: bool,
    gain: f32,
    polyphony: usize,
    loaded_soundfonts: Vec<(i32, String)>,
    next_sf_id: i32,
    channels: [ChannelState; MIDI_CHANNEL_COUNT],
    voices: Vec<Voice>,
    voice_seq: u64,
    reverb_delay_l: Vec<f32>,
    reverb_delay_r: Vec<f32>,
    reverb_pos: usize,
    chorus_phase: f32,
    sysex_log: Vec<Vec<u8>>,
    allow_virtual_soundfont: bool,
}

impl Default for BuiltinFluidSynth {
    fn default() -> Self {
        Self::new(DEFAULT_SYNTH_SAMPLE_RATE, false)
    }
}

impl BuiltinFluidSynth {
    pub fn new(sample_rate: u32, allow_virtual_soundfont: bool) -> Self {
        let rate = sample_rate.clamp(MIN_SYNTH_SAMPLE_RATE, MAX_SYNTH_SAMPLE_RATE);
        let delay_len = (rate as usize / 20).max(64);
        Self {
            sample_rate: rate,
            chorus_on: DEFAULT_SYNTH_CHORUS,
            reverb_on: DEFAULT_SYNTH_REVERB,
            gain: DEFAULT_SYNTH_GAIN,
            polyphony: DEFAULT_SYNTH_POLYPHONY as usize,
            loaded_soundfonts: Vec::new(),
            next_sf_id: 1,
            channels: [ChannelState::default(); MIDI_CHANNEL_COUNT],
            voices: Vec::new(),
            voice_seq: 0,
            reverb_delay_l: vec![0.0; delay_len],
            reverb_delay_r: vec![0.0; delay_len],
            reverb_pos: 0,
            chorus_phase: 0.0,
            sysex_log: Vec::new(),
            allow_virtual_soundfont,
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    pub fn channel_program(&self, channel: u8) -> Option<u8> {
        self.channels.get(channel as usize).map(|c| c.program)
    }

    pub fn channel_pitch_bend(&self, channel: u8) -> Option<u16> {
        self.channels.get(channel as usize).map(|c| c.pitch_bend)
    }

    pub fn sysex_history(&self) -> &[Vec<u8>] {
        &self.sysex_log
    }

    fn note_frequency_hz(key: u8, pitch_bend: u16) -> f32 {
        // 14-bit pitch bend centered at 8192 with +/-2 semitone standard range.
        let bend_semitones = ((pitch_bend as f32) - 8192.0) / 8192.0 * 2.0;
        let semitones_from_a4 = (key as f32) - 69.0 + bend_semitones;
        440.0 * 2.0_f32.powf(semitones_from_a4 / 12.0)
    }

    fn validate_sf2_file(path: &str) -> Result<(), VlcError> {
        let data = std::fs::read(path)
            .map_err(|e| VlcError::Io(format!("cannot load sound fonts file {path}: {e}")))?;
        if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"sfbk" {
            return Err(VlcError::InvalidArg(format!(
                "invalid SoundFont RIFF/sfbk header in {path}"
            )));
        }
        Ok(())
    }
}

impl FluidSynthEngine for BuiltinFluidSynth {
    fn set_sample_rate(&mut self, sample_rate: u32) {
        self.sample_rate = sample_rate.clamp(MIN_SYNTH_SAMPLE_RATE, MAX_SYNTH_SAMPLE_RATE);
        let delay_len = (self.sample_rate as usize / 20).max(64);
        self.reverb_delay_l.resize(delay_len, 0.0);
        self.reverb_delay_r.resize(delay_len, 0.0);
        self.reverb_pos %= delay_len;
    }

    fn sfload(&mut self, path: &str, reset_presets: bool) -> Result<i32, VlcError> {
        if path.trim().is_empty() {
            return Err(VlcError::InvalidArg("empty soundfont path".into()));
        }
        if !self.allow_virtual_soundfont {
            Self::validate_sf2_file(path)?;
        }
        let id = self.next_sf_id;
        self.next_sf_id += 1;
        self.loaded_soundfonts.push((id, path.to_owned()));
        if reset_presets {
            self.program_reset();
        }
        Ok(id)
    }

    fn sfunload(&mut self, sf_id: i32, reset_presets: bool) {
        self.loaded_soundfonts.retain(|(id, _)| *id != sf_id);
        if reset_presets {
            self.program_reset();
        }
    }

    fn set_chorus_on(&mut self, on: bool) {
        self.chorus_on = on;
    }

    fn set_gain(&mut self, gain: f32) {
        self.gain = if gain.is_nan() {
            DEFAULT_SYNTH_GAIN
        } else {
            gain.clamp(MIN_SYNTH_GAIN, MAX_SYNTH_GAIN)
        };
    }

    fn set_polyphony(&mut self, polyphony: u32) {
        self.polyphony = polyphony.clamp(MIN_SYNTH_POLYPHONY, MAX_SYNTH_POLYPHONY) as usize;
        while self.voices.len() > self.polyphony {
            if let Some((oldest_idx, _)) = self
                .voices
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| v.age)
            {
                self.voices.remove(oldest_idx);
            }
        }
    }

    fn set_reverb_on(&mut self, on: bool) {
        self.reverb_on = on;
    }

    fn system_reset(&mut self) {
        self.channels = [ChannelState::default(); MIDI_CHANNEL_COUNT];
        self.voices.clear();
        self.reverb_delay_l.fill(0.0);
        self.reverb_delay_r.fill(0.0);
        self.reverb_pos = 0;
    }

    fn program_reset(&mut self) {
        for ch in &mut self.channels {
            ch.program = 0;
            ch.pitch_bend = 8192;
            ch.pressure = 0;
            ch.sustain = false;
        }
    }

    fn sysex(&mut self, data: &[u8]) {
        self.sysex_log.push(data.to_vec());
        // GM System On: F0 7E 7F 09 01 F7 -> payload [7E, 7F, 09, 01]
        if data == [0x7E, 0x7F, 0x09, 0x01] {
            self.system_reset();
        }
    }

    fn note_off(&mut self, channel: u8, key: u8) {
        let ch = (channel as usize) % MIDI_CHANNEL_COUNT;
        let sustain = self.channels[ch].sustain;
        for voice in &mut self.voices {
            if voice.channel as usize == ch && voice.key == key {
                if sustain {
                    voice.sustained = true;
                } else {
                    voice.releasing = true;
                }
            }
        }
    }

    fn note_on(&mut self, channel: u8, key: u8, vel: u8) {
        if vel == 0 {
            self.note_off(channel, key);
            return;
        }
        let ch = (channel as usize) % MIDI_CHANNEL_COUNT;
        // Retrigger existing matching voice or allocate a new one within polyphony limit.
        self.voices
            .retain(|v| !(v.channel as usize == ch && v.key == key && !v.releasing));

        if self.voices.len() >= self.polyphony {
            if let Some((oldest_idx, _)) = self
                .voices
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| v.age)
            {
                self.voices.remove(oldest_idx);
            }
        }

        self.voice_seq += 1;
        self.voices.push(Voice {
            channel: ch as u8,
            key,
            key_pressure: 0,
            phase: 0.0,
            amp: (vel as f32) / 127.0,
            releasing: false,
            sustained: false,
            age: self.voice_seq,
        });
    }

    fn key_pressure(&mut self, channel: u8, key: u8, val: u8) {
        let ch = (channel as usize) % MIDI_CHANNEL_COUNT;
        for voice in &mut self.voices {
            if voice.channel as usize == ch && voice.key == key {
                voice.key_pressure = val;
            }
        }
    }

    fn cc(&mut self, channel: u8, ctrl: u8, val: u8) {
        let ch = (channel as usize) % MIDI_CHANNEL_COUNT;
        match ctrl {
            7 => self.channels[ch].volume = val,
            10 => self.channels[ch].pan = val,
            64 => {
                let on = val >= 64;
                self.channels[ch].sustain = on;
                if !on {
                    for voice in &mut self.voices {
                        if voice.channel as usize == ch && voice.sustained {
                            voice.sustained = false;
                            voice.releasing = true;
                        }
                    }
                }
            }
            120 => {
                // All Sound Off
                self.voices.retain(|v| v.channel as usize != ch);
            }
            121 => {
                // Reset All Controllers
                self.channels[ch].volume = 100;
                self.channels[ch].pan = 64;
                self.channels[ch].pressure = 0;
                self.channels[ch].pitch_bend = 8192;
                self.channels[ch].sustain = false;
            }
            123 => {
                // All Notes Off
                for voice in &mut self.voices {
                    if voice.channel as usize == ch {
                        voice.releasing = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn program_change(&mut self, channel: u8, program: u8) {
        let ch = (channel as usize) % MIDI_CHANNEL_COUNT;
        self.channels[ch].program = program & 0x7F;
    }

    fn channel_pressure(&mut self, channel: u8, val: u8) {
        let ch = (channel as usize) % MIDI_CHANNEL_COUNT;
        self.channels[ch].pressure = val & 0x7F;
    }

    fn pitch_bend(&mut self, channel: u8, val: u16) {
        let ch = (channel as usize) % MIDI_CHANNEL_COUNT;
        self.channels[ch].pitch_bend = val.min(16383);
    }

    fn write_float(&mut self, samples: usize, out_interleaved_stereo: &mut [f32]) {
        let sr = self.sample_rate as f32;
        let delay_len = self.reverb_delay_l.len().max(1);
        let frame_count = samples.min(out_interleaved_stereo.len() / 2);

        for i in 0..frame_count {
            let mut mix_l = 0.0_f32;
            let mut mix_r = 0.0_f32;

            let chorus_detune = if self.chorus_on {
                self.chorus_phase = (self.chorus_phase + TAU * 1.2 / sr) % TAU;
                0.002 * self.chorus_phase.sin()
            } else {
                0.0
            };

            for voice in &mut self.voices {
                let ch = &self.channels[voice.channel as usize];
                let freq = Self::note_frequency_hz(voice.key, ch.pitch_bend);
                voice.phase = (voice.phase + TAU * freq / sr) % TAU;

                let aftertouch = 1.0 + (voice.key_pressure.max(ch.pressure) as f32) / 254.0;
                let ch_vol = (ch.volume as f32) / 127.0;
                // Add subtle harmonic overtone shaped by MIDI program index.
                let overtone = ((ch.program as f32) / 127.0) * 0.25 * (2.0 * voice.phase).sin();
                let raw = (voice.phase.sin() + overtone) * voice.amp * ch_vol * aftertouch;

                let sample_val = if self.chorus_on {
                    let detuned = ((voice.phase * (1.0 + chorus_detune)).sin()) * voice.amp * ch_vol;
                    0.75 * raw + 0.25 * detuned
                } else {
                    raw
                };

                let pan = (ch.pan as f32) / 127.0;
                mix_l += sample_val * (1.0 - pan).sqrt();
                mix_r += sample_val * pan.sqrt();

                if voice.releasing {
                    voice.amp *= 0.995;
                } else {
                    // Gentle natural decay so sustained notes don't clip indefinitely.
                    voice.amp *= 0.99995;
                }
            }

            mix_l *= self.gain;
            mix_r *= self.gain;

            if self.reverb_on {
                let rev_l = self.reverb_delay_l[self.reverb_pos];
                let rev_r = self.reverb_delay_r[self.reverb_pos];
                self.reverb_delay_l[self.reverb_pos] = (mix_l + rev_r * 0.28).clamp(-2.0, 2.0);
                self.reverb_delay_r[self.reverb_pos] = (mix_r + rev_l * 0.28).clamp(-2.0, 2.0);
                self.reverb_pos = (self.reverb_pos + 1) % delay_len;
                mix_l += rev_l * 0.22;
                mix_r += rev_r * 0.22;
            }

            out_interleaved_stereo[i * 2] = mix_l.clamp(-1.0, 1.0);
            out_interleaved_stereo[i * 2 + 1] = mix_r.clamp(-1.0, 1.0);
        }

        self.voices.retain(|v| !(v.releasing && v.amp < 1e-4));
    }
}

/// Stateful FluidSynth audio decoder mirroring `decoder_sys_t` and `Open`/`Close`/`Flush`/`DecodeBlock`.
#[derive(Debug)]
pub struct FluidSynthDecoder<E: FluidSynthEngine> {
    engine: E,
    soundfont: i32,
    end_date: VlcDate,
    fmt_out: AudioOutFormat,
    warnings: Vec<String>,
}

pub type DefaultFluidSynthDecoder = FluidSynthDecoder<BuiltinFluidSynth>;

impl DefaultFluidSynthDecoder {
    /// Opens a pure-Rust `BuiltinFluidSynth` decoder (`Open` callback).
    pub fn open_builtin(
        fmt_in_codec: VlcFourcc,
        config: &FluidSynthConfig,
        user_data_dir: Option<&Path>,
        data_dir: Option<&Path>,
    ) -> VlcResult<Self> {
        let clamped = config.clamped();
        let engine = BuiltinFluidSynth::new(clamped.synth_sample_rate, false);
        Self::open_with_engine(fmt_in_codec, &clamped, engine, user_data_dir, data_dir)
    }
}

impl<E: FluidSynthEngine> FluidSynthDecoder<E> {
    /// Opens a decoder using any `FluidSynthEngine` implementation (`Open` callback).
    pub fn open_with_engine(
        fmt_in_codec: VlcFourcc,
        config: &FluidSynthConfig,
        mut engine: E,
        user_data_dir: Option<&Path>,
        data_dir: Option<&Path>,
    ) -> VlcResult<Self> {
        if fmt_in_codec != VLC_CODEC_MIDI {
            return Err(VlcError::Unsupported(format!(
                "expected MIDI codec ({VLC_CODEC_MIDI}), got {fmt_in_codec}"
            )));
        }

        let cfg = config.clamped();
        engine.set_sample_rate(cfg.synth_sample_rate);

        let mut soundfont = -1;
        if let Some(ref font_path) = cfg.soundfont {
            if let Ok(id) = engine.sfload(font_path, true) {
                soundfont = id;
            }
        } else {
            for candidate in discover_soundfonts(user_data_dir, data_dir) {
                if let Some(path_str) = candidate.to_str() {
                    if let Ok(id) = engine.sfload(path_str, true) {
                        soundfont = id;
                        break;
                    }
                }
            }
        }

        if soundfont == -1 {
            return Err(VlcError::NotFound(format!(
                "{MIDI_SETUP_ERR_TITLE}: {MIDI_SETUP_ERR_BODY}"
            )));
        }

        engine.set_chorus_on(cfg.synth_chorus);
        engine.set_gain(cfg.synth_gain);
        engine.set_polyphony(cfg.synth_polyphony);
        engine.set_reverb_on(cfg.synth_reverb);

        let fmt_out = AudioOutFormat::stereo_fl32(cfg.synth_sample_rate);
        let end_date = VlcDate::init(fmt_out.rate, 1);

        Ok(Self {
            engine,
            soundfont,
            end_date,
            fmt_out,
            warnings: Vec::new(),
        })
    }

    /// Output audio format (`p_dec->fmt_out.audio`).
    pub const fn output_format(&self) -> AudioOutFormat {
        self.fmt_out
    }

    /// Current synthesizer timeline cursor (`p_sys->end_date`).
    pub const fn end_date(&self) -> VlcTick {
        self.end_date.get()
    }

    /// Loaded SoundFont handle ID.
    pub const fn soundfont_id(&self) -> i32 {
        self.soundfont
    }

    /// Read-only access to the underlying synthesizer engine.
    pub const fn engine(&self) -> &E {
        &self.engine
    }

    /// Mutable access to the underlying synthesizer engine.
    pub fn engine_mut(&mut self) -> &mut E {
        &mut self.engine
    }

    /// Accumulated decoder warnings (e.g. `"MIDI message in the past?"`).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Closes the decoder and unloads its SoundFont (`Close` callback).
    pub fn close(mut self) -> E {
        if self.soundfont != -1 {
            self.engine.sfunload(self.soundfont, true);
            self.soundfont = -1;
        }
        self.engine
    }

    /// Flushes active notes and invalidates `end_date` (`Flush` callback).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
        self.engine.program_reset();
        for channel in 0..MIDI_CHANNEL_COUNT as u8 {
            for note in 0..MIDI_NOTE_COUNT as u8 {
                self.engine.note_off(channel, note);
            }
        }
    }

    /// Decodes a single MIDI `VlcFrame` into a stereo `FL32` `VlcFrame` (`DecodeBlock`).
    ///
    /// Returns `Ok(None)` when `block` is `None` (no drain), corrupted, in the past,
    /// fragmented SysEx, or yields 0 audio samples.
    pub fn decode_block(&mut self, block: Option<&VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        let Some(p_block) = block else {
            return Ok(None);
        };

        if (p_block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (p_block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if p_block.pts != VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
            self.end_date.set(p_block.pts);
        } else if p_block.pts < self.end_date.get() {
            self.warnings.push("MIDI message in the past?".to_owned());
            return Ok(None);
        }

        match parse_midi_payload(&p_block.data) {
            Ok(MidiEvent::SysEx(payload)) => self.engine.sysex(payload),
            Ok(MidiEvent::SystemReset) => self.engine.system_reset(),
            Ok(MidiEvent::NoteOff { channel, key }) => self.engine.note_off(channel, key),
            Ok(MidiEvent::NoteOn { channel, key, vel }) => self.engine.note_on(channel, key, vel),
            Ok(MidiEvent::KeyPressure { channel, key, val }) => {
                self.engine.key_pressure(channel, key, val)
            }
            Ok(MidiEvent::ControlChange { channel, ctrl, val }) => {
                self.engine.cc(channel, ctrl, val)
            }
            Ok(MidiEvent::ProgramChange { channel, program }) => {
                self.engine.program_change(channel, program)
            }
            Ok(MidiEvent::ChannelPressure { channel, val }) => {
                self.engine.channel_pressure(channel, val)
            }
            Ok(MidiEvent::PitchBend { channel, val }) => self.engine.pitch_bend(channel, val),
            Ok(MidiEvent::Ignored { .. }) => {}
            Err(MidiParseError::EmptyBuffer) => return Ok(None),
            Err(MidiParseError::FragmentedSysEx) => {
                self.warnings
                    .push("fragmented SysEx not implemented".to_owned());
                return Ok(None);
            }
        }

        // Exact upstream sample calculation: (i_pts - end_date) * 441 / 10000.
        let delta_ticks = p_block.pts.saturating_sub(self.end_date.get());
        if delta_ticks <= 0 {
            return Ok(None);
        }
        let samples_i128 = (delta_ticks as i128) * 441 / 10_000;
        if samples_i128 <= 0 {
            return Ok(None);
        }
        let samples = samples_i128 as usize;

        let out_pts = self.end_date.get();
        let new_end = self.end_date.increment(samples as u32);
        let out_length = new_end.saturating_sub(out_pts);

        let mut float_buf = vec![0.0_f32; samples * 2];
        self.engine.write_float(samples, &mut float_buf);

        let mut pcm_bytes = Vec::with_capacity(float_buf.len() * 4);
        for sample in float_buf {
            pcm_bytes.extend_from_slice(&sample.to_le_bytes());
        }

        let mut out = VlcFrame::new(pcm_bytes);
        out.pts = out_pts;
        out.dts = out_pts;
        out.length = out_length;
        out.nb_samples = samples as u32;
        Ok(Some(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_virtual_decoder(rate: u32) -> FluidSynthDecoder<BuiltinFluidSynth> {
        let cfg = FluidSynthConfig {
            soundfont: Some("virtual.sf2".into()),
            synth_sample_rate: rate,
            ..FluidSynthConfig::default()
        };
        let engine = BuiltinFluidSynth::new(rate, true);
        FluidSynthDecoder::open_with_engine(VLC_CODEC_MIDI, &cfg, engine, None, None)
            .expect("virtual decoder should open")
    }

    #[test]
    fn config_clamping_and_codec_rejection() {
        let raw = FluidSynthConfig {
            soundfont: Some("  ".into()),
            synth_chorus: false,
            synth_gain: 42.0,
            synth_polyphony: 0,
            synth_reverb: true,
            synth_sample_rate: 192_000,
        };
        let clamped = raw.clamped();
        assert_eq!(clamped.soundfont, None);
        assert_eq!(clamped.synth_gain, MAX_SYNTH_GAIN);
        assert_eq!(clamped.synth_polyphony, MIN_SYNTH_POLYPHONY);
        assert_eq!(clamped.synth_sample_rate, MAX_SYNTH_SAMPLE_RATE);

        let err = FluidSynthDecoder::open_with_engine(
            VLC_CODEC_FL32,
            &FluidSynthConfig {
                soundfont: Some("virtual.sf2".into()),
                ..FluidSynthConfig::default()
            },
            BuiltinFluidSynth::new(44100, true),
            None,
            None,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn missing_soundfont_returns_setup_error() {
        let cfg = FluidSynthConfig::default();
        let err = FluidSynthDecoder::open_with_engine(
            VLC_CODEC_MIDI,
            &cfg,
            BuiltinFluidSynth::new(44100, true),
            None,
            None,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::NotFound(msg) if msg.contains(MIDI_SETUP_ERR_TITLE)));
    }

    #[test]
    fn midi_parsing_and_synthesis_progression() {
        let mut dec = make_virtual_decoder(44100);
        assert_eq!(dec.output_format(), AudioOutFormat::stereo_fl32(44100));

        // First NoteOn at t=1_000_000 sets end_date and yields 0 delta samples.
        let mut note_on = VlcFrame::new(vec![0x90, 69, 100]);
        note_on.pts = vlc_tick_from_sec(1);
        assert_eq!(dec.decode_block(Some(&note_on)).unwrap(), None);
        assert_eq!(dec.end_date(), vlc_tick_from_sec(1));
        assert_eq!(dec.engine().active_voice_count(), 1);

        // Second message 100 ms later produces 4410 stereo f32 frames.
        let mut pitch = VlcFrame::new(vec![0xE0, 0x00, 0x40]);
        pitch.pts = vlc_tick_from_sec(1) + vlc_tick_from_ms(100);
        let out = dec
            .decode_block(Some(&pitch))
            .unwrap()
            .expect("100ms delta should synthesize audio");
        assert_eq!(out.nb_samples, 4410);
        assert_eq!(out.data.len(), 4410 * 2 * 4);
        assert_eq!(out.pts, vlc_tick_from_sec(1));
        assert_eq!(out.length, vlc_tick_from_ms(100));

        // Non-zero stereo audio must be synthesized from the active A4 note.
        let max_abs = out
            .data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_abs > 0.01, "expected audible output, got max={max_abs}");
    }

    #[test]
    fn sysex_past_pts_and_flush_behavior() {
        let mut dec = make_virtual_decoder(44100);

        // Fragmented SysEx (missing 0xF7) is dropped with warning.
        let mut bad_sysex = VlcFrame::new(vec![0xF0, 0x7E, 0x7F]);
        bad_sysex.pts = vlc_tick_from_sec(2);
        assert_eq!(dec.decode_block(Some(&bad_sysex)).unwrap(), None);
        assert_eq!(
            dec.warnings().last().map(String::as_str),
            Some("fragmented SysEx not implemented")
        );

        // Valid SysEx is recorded and delivered.
        let mut ok_sysex = VlcFrame::new(vec![0xF0, 0x41, 0x10, 0xF7]);
        ok_sysex.pts = vlc_tick_from_sec(2);
        assert_eq!(dec.decode_block(Some(&ok_sysex)).unwrap(), None);
        assert_eq!(dec.engine().sysex_history(), &[vec![0x41, 0x10]]);

        // Message in the past is dropped with warning.
        let mut past = VlcFrame::new(vec![0x90, 60, 100]);
        past.pts = vlc_tick_from_sec(1);
        assert_eq!(dec.decode_block(Some(&past)).unwrap(), None);
        assert_eq!(
            dec.warnings().last().map(String::as_str),
            Some("MIDI message in the past?")
        );

        // Corrupted flag flushes end_date to VLC_TICK_INVALID.
        let mut corrupted = VlcFrame::new(vec![0x90, 60, 100]);
        corrupted.pts = vlc_tick_from_sec(3);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode_block(Some(&corrupted)).unwrap(), None);
        assert_eq!(dec.end_date(), VLC_TICK_INVALID);
    }
}
