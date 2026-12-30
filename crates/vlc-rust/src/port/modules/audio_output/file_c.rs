//! Pure-Rust port of `videolan/vlc` `modules/audio_output/file.c`.
//!
//! Audio output module which writes audio samples to a file (or stdout when
//! `"-"`) with an optional RIFF/WAVE header.
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` `modules/audio_output/file.c`
//! - Copyright (C) 2002 VLC authors and VideoLAN
//! - Authors: Christophe Massiot, Gildas Bazin
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Cursor, Seek, SeekFrom, Stdout, Write};
use std::path::Path;

use crate::prelude::*;

/// Number of samples in an A/52 frame (`A52_FRAME_NB` in `file.c` / `vlc_aout.h`).
pub const A52_FRAME_NB: u32 = 1536;

/// Size of a frame for S/PDIF output (`AOUT_SPDIF_SIZE` in `vlc_aout.h`).
pub const AOUT_SPDIF_SIZE: u32 = 6144;

/// Maximum number of channels configurable via `"audiofile-channels"`.
pub const CHANNELS_MAX: usize = 6;

/// RIFF WAVE format tag for PCM (`WAVE_FORMAT_PCM` in `vlc_codecs.h`).
pub const WAVE_FORMAT_PCM: u16 = 0x0001;

/// RIFF WAVE format tag for IEEE float (`WAVE_FORMAT_IEEE_FLOAT` in `vlc_codecs.h`).
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;

/// Audio codec FourCCs from `vlc_fourcc.h` and `vlc_aout.h`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;

/// RIFF/WAVE FourCC chunk identifiers.
pub const RIFF_MAIN_CHUNK_ID: VlcFourcc = VlcFourcc::from_bytes(*b"RIFF");
pub const RIFF_WAVE_TYPE_ID: VlcFourcc = VlcFourcc::from_bytes(*b"WAVE");
pub const RIFF_FMT_CHUNK_ID: VlcFourcc = VlcFourcc::from_bytes(*b"fmt ");
pub const RIFF_DATA_CHUNK_ID: VlcFourcc = VlcFourcc::from_bytes(*b"data");

/// Channel bitmap flags from `vlc_es.h`.
pub const AOUT_CHAN_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_MIDDLELEFT: u16 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_LFE: u16 = 1 << 12;

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u16 = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_1: u16 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

/// Default VLC channel layout for a given channel count (`vlc_chan_maps` in `vlc_es.h`).
pub const VLC_CHAN_MAPS: [u16; 10] = [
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

/// Module option keys and defaults from `vlc_module_begin ()` in `file.c`.
pub const OPTION_FILE: &str = "audiofile-file";
pub const DEFAULT_FILE: &str = "audiofile.wav";
pub const OPTION_FORMAT: &str = "audiofile-format";
pub const DEFAULT_FORMAT: &str = "s16";
pub const OPTION_CHANNELS: &str = "audiofile-channels";
pub const DEFAULT_CHANNELS: usize = 0;
pub const OPTION_WAV: &str = "audiofile-wav";
pub const DEFAULT_WAV: bool = true;

pub const MODULE_DESCRIPTION: &str = "File audio output";
pub const MODULE_SHORTNAME: &str = "File";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: &[&str] = &["file", "audiofile"];

/// Format string list (`format_list` in `file.c`).
#[cfg(target_endian = "little")]
pub const FORMAT_LIST: &[&str] = &["u8", "s16", "float32", "spdif"];
#[cfg(target_endian = "big")]
pub const FORMAT_LIST: &[&str] = &["u8", "s16", "spdif"];

/// Format FourCC table paired 1:1 with [`FORMAT_LIST`] (`format_int` in `file.c`).
#[cfg(target_endian = "little")]
pub const FORMAT_INT: &[VlcFourcc] = &[
    VLC_CODEC_U8,
    VLC_CODEC_S16N,
    VLC_CODEC_FL32,
    VLC_CODEC_SPDIFL,
];
#[cfg(target_endian = "big")]
pub const FORMAT_INT: &[VlcFourcc] = &[VLC_CODEC_U8, VLC_CODEC_S16N, VLC_CODEC_SPDIFL];

/// Audio channel representation (`audio_channel_type_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_sample_format_t` / `struct audio_format_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

impl AudioSampleFormat {
    /// Returns the number of channels set in `i_physical_channels`
    /// (`aout_FormatNbChannels` in `vlc_aout.h`).
    pub const fn nb_channels(&self) -> u32 {
        self.i_physical_channels.count_ones()
    }

    /// Returns `true` if `i_format` is an S/PDIF pass-through codec
    /// (`AOUT_FMT_SPDIF` in `vlc_aout.h`).
    pub fn is_spdif(&self) -> bool {
        self.i_format == VLC_CODEC_SPDIFL
            || self.i_format == VLC_CODEC_SPDIFB
            || self.i_format == VLC_CODEC_A52
            || self.i_format == VLC_CODEC_DTS
    }
}

/// Supported output sample formats configured via `"audiofile-format"`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioFileFormat {
    U8,
    S16,
    Float32,
    Spdif,
}

impl AudioFileFormat {
    /// Looks up a format string in [`FORMAT_LIST`] and returns the corresponding
    /// [`VlcFourcc`] from [`FORMAT_INT`], mirroring the loop in `Start()`.
    pub fn fourcc_from_str(name: &str) -> Option<VlcFourcc> {
        FORMAT_LIST
            .iter()
            .zip(FORMAT_INT.iter())
            .find_map(|(&label, &fourcc)| (label == name).then_some(fourcc))
    }

    /// Parses an `"audiofile-format"` option string honoring platform endianness.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "u8" => Some(Self::U8),
            "s16" => Some(Self::S16),
            #[cfg(target_endian = "little")]
            "float32" => Some(Self::Float32),
            "spdif" => Some(Self::Spdif),
            _ => None,
        }
    }

    /// Returns the VLC option string for this format.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::U8 => "u8",
            Self::S16 => "s16",
            Self::Float32 => "float32",
            Self::Spdif => "spdif",
        }
    }

    /// Returns the corresponding VLC FourCC.
    pub const fn to_fourcc(self) -> VlcFourcc {
        match self {
            Self::U8 => VLC_CODEC_U8,
            Self::S16 => VLC_CODEC_S16N,
            Self::Float32 => VLC_CODEC_FL32,
            Self::Spdif => VLC_CODEC_SPDIFL,
        }
    }
}

/// 44-byte RIFF/WAVE header (`WAVEHEADER` in `vlc_codecs.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveHeader {
    pub main_chunk_id: VlcFourcc,
    pub length: u32,
    pub chunk_type_id: VlcFourcc,
    pub sub_chunk_id: VlcFourcc,
    pub sub_chunk_length: u32,
    pub format: u16,
    pub modus: u16,
    pub sample_freq: u32,
    pub bytes_per_sec: u32,
    pub bytes_per_sample: u16,
    pub bits_per_sample: u16,
    pub data_chunk_id: VlcFourcc,
    pub data_length: u32,
}

impl WaveHeader {
    /// Serialized size of `WAVEHEADER` in bytes (`sizeof(WAVEHEADER)` = 44).
    pub const SIZE: usize = 44;

    /// Builds the initial `WaveHeader` for a given `AudioSampleFormat`, matching
    /// `Start()` in `file.c`.
    pub fn for_format(fmt: &AudioSampleFormat) -> Self {
        let (format, bits_per_sample) = if cfg!(target_endian = "little") && fmt.i_format == VLC_CODEC_FL32 {
            (WAVE_FORMAT_IEEE_FLOAT, 32u16)
        } else if fmt.i_format == VLC_CODEC_U8 {
            (WAVE_FORMAT_PCM, 8u16)
        } else {
            (WAVE_FORMAT_PCM, 16u16)
        };

        let modus = fmt.nb_channels().min(u16::MAX as u32) as u16;
        let sample_freq = fmt.i_rate;
        let bytes_per_sample = modus.saturating_mul(bits_per_sample / 8);
        let bytes_per_sec = u32::from(bytes_per_sample).saturating_mul(sample_freq);

        Self {
            main_chunk_id: RIFF_MAIN_CHUNK_ID,
            length: 0,
            chunk_type_id: RIFF_WAVE_TYPE_ID,
            sub_chunk_id: RIFF_FMT_CHUNK_ID,
            sub_chunk_length: 16,
            format,
            modus,
            sample_freq,
            bytes_per_sec,
            bytes_per_sample,
            bits_per_sample,
            data_chunk_id: RIFF_DATA_CHUNK_ID,
            data_length: 0,
        }
    }

    /// Updates `length` from `data_length` before finalizing the header in `Stop()`.
    ///
    /// Matches upstream `file.c`: `waveh.Length = waveh.DataLength + sizeof(WAVEHEADER) - 4`.
    pub const fn finalize_lengths(&mut self) {
        self.length = self.data_length.wrapping_add((Self::SIZE as u32) - 4);
    }

    /// Encodes the header into its 44-byte little-endian on-disk representation.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut buf = [0u8; Self::SIZE];
        buf[0..4].copy_from_slice(&self.main_chunk_id.to_bytes());
        buf[4..8].copy_from_slice(&self.length.to_le_bytes());
        buf[8..12].copy_from_slice(&self.chunk_type_id.to_bytes());
        buf[12..16].copy_from_slice(&self.sub_chunk_id.to_bytes());
        buf[16..20].copy_from_slice(&self.sub_chunk_length.to_le_bytes());
        buf[20..22].copy_from_slice(&self.format.to_le_bytes());
        buf[22..24].copy_from_slice(&self.modus.to_le_bytes());
        buf[24..28].copy_from_slice(&self.sample_freq.to_le_bytes());
        buf[28..32].copy_from_slice(&self.bytes_per_sec.to_le_bytes());
        buf[32..34].copy_from_slice(&self.bytes_per_sample.to_le_bytes());
        buf[34..36].copy_from_slice(&self.bits_per_sample.to_le_bytes());
        buf[36..40].copy_from_slice(&self.data_chunk_id.to_bytes());
        buf[40..44].copy_from_slice(&self.data_length.to_le_bytes());
        buf
    }

    /// Decodes a 44-byte little-endian buffer into a `WaveHeader`.
    pub fn from_le_bytes(buf: &[u8; Self::SIZE]) -> Self {
        Self {
            main_chunk_id: VlcFourcc::from_bytes([buf[0], buf[1], buf[2], buf[3]]),
            length: u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]),
            chunk_type_id: VlcFourcc::from_bytes([buf[8], buf[9], buf[10], buf[11]]),
            sub_chunk_id: VlcFourcc::from_bytes([buf[12], buf[13], buf[14], buf[15]]),
            sub_chunk_length: u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]),
            format: u16::from_le_bytes([buf[20], buf[21]]),
            modus: u16::from_le_bytes([buf[22], buf[23]]),
            sample_freq: u32::from_le_bytes([buf[24], buf[25], buf[26], buf[27]]),
            bytes_per_sec: u32::from_le_bytes([buf[28], buf[29], buf[30], buf[31]]),
            bytes_per_sample: u16::from_le_bytes([buf[32], buf[33]]),
            bits_per_sample: u16::from_le_bytes([buf[34], buf[35]]),
            data_chunk_id: VlcFourcc::from_bytes([buf[36], buf[37], buf[38], buf[39]]),
            data_length: u32::from_le_bytes([buf[40], buf[41], buf[42], buf[43]]),
        }
    }
}

/// Configuration variables for the file audio output module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FileAudioConfig {
    /// Target file path, or `"-"` for standard output (`"audiofile-file"`).
    pub file: String,
    /// Sample format name (`"audiofile-format"`, default `"s16"`).
    pub format: String,
    /// Optional channel restriction `0..=CHANNELS_MAX` (`"audiofile-channels"`).
    pub channels: i64,
    /// Whether to prepend and update a 44-byte RIFF/WAVE header (`"audiofile-wav"`).
    pub add_wav_header: bool,
}

impl Default for FileAudioConfig {
    fn default() -> Self {
        Self {
            file: DEFAULT_FILE.to_owned(),
            format: DEFAULT_FORMAT.to_owned(),
            channels: DEFAULT_CHANNELS as i64,
            add_wav_header: DEFAULT_WAV,
        }
    }
}

impl FileAudioConfig {
    /// Builds a configuration from a VLC variable map (`var_Inherit*` semantics).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::String(s)) = vars.get(OPTION_FILE) {
            cfg.file = s.clone();
        }
        if let Some(VlcValue::String(s)) = vars.get(OPTION_FORMAT) {
            cfg.format = s.clone();
        }
        if let Some(VlcValue::Int(c)) = vars.get(OPTION_CHANNELS) {
            cfg.channels = (*c).clamp(0, CHANNELS_MAX as i64);
        }
        if let Some(VlcValue::Bool(w)) = vars.get(OPTION_WAV) {
            cfg.add_wav_header = *w;
        }
        cfg
    }
}

/// Output sink abstraction supporting files, `stdout` (`"-"`), and in-memory buffers.
pub trait AudioSink: Write {
    /// Seeks back to the beginning of the stream to patch the WAV header.
    fn seek_start(&mut self) -> io::Result<()>;
}

impl AudioSink for File {
    fn seek_start(&mut self) -> io::Result<()> {
        self.seek(SeekFrom::Start(0)).map(|_| ())
    }
}

impl AudioSink for Cursor<Vec<u8>> {
    fn seek_start(&mut self) -> io::Result<()> {
        self.seek(SeekFrom::Start(0)).map(|_| ())
    }
}

impl AudioSink for Stdout {
    fn seek_start(&mut self) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "cannot seek on standard output",
        ))
    }
}

/// Active stream state (`aout_sys_t` in `file.c`).
struct ActiveStream {
    sink: Box<dyn AudioSink>,
    add_wav_header: bool,
    waveh: WaveHeader,
}

/// Lifecycle state of the audio output instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AoutState {
    Stopped,
    Playing,
    Paused,
}

/// Pure-Rust representation of the `file` audio output module (`audio_output_t` + `aout_sys_t`).
pub struct FileAudioOutput {
    config: FileAudioConfig,
    state: AoutState,
    sys: Option<ActiveStream>,
}

impl FileAudioOutput {
    /// Opens the file audio output module in stopped state (`Open()` in `file.c`).
    pub fn open(config: FileAudioConfig) -> VlcResult<Self> {
        Ok(Self {
            config,
            state: AoutState::Stopped,
            sys: None,
        })
    }

    /// Returns the current lifecycle state.
    pub const fn state(&self) -> AoutState {
        self.state
    }

    /// Returns the active module configuration.
    pub fn config(&self) -> &FileAudioConfig {
        &self.config
    }

    /// Returns the current `WaveHeader` while a stream is active.
    pub fn wave_header(&self) -> Option<&WaveHeader> {
        self.sys.as_ref().map(|s| &s.waveh)
    }

    /// Starts a new audio stream opening the configured file or `stdout` (`Start()` in `file.c`).
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if self.state != AoutState::Stopped {
            return Err(VlcError::Generic("audio output already started".to_owned()));
        }
        if self.config.file.is_empty() {
            return Err(VlcError::Generic(
                "you need to specify an output file name".to_owned(),
            ));
        }

        let sink: Box<dyn AudioSink> = if self.config.file == "-" {
            Box::new(io::stdout())
        } else {
            let file = File::create(Path::new(&self.config.file))
                .map_err(|e| VlcError::Io(format!("cannot open {}: {e}", self.config.file)))?;
            Box::new(file)
        };

        self.start_with_sink(fmt, sink)
    }

    /// Starts a new audio stream using a caller-supplied [`AudioSink`]
    /// (useful for custom targets and deterministic testing).
    pub fn start_with_sink(
        &mut self,
        fmt: &mut AudioSampleFormat,
        mut sink: Box<dyn AudioSink>,
    ) -> VlcResult<()> {
        if self.state != AoutState::Stopped {
            return Err(VlcError::Generic("audio output already started".to_owned()));
        }
        if fmt.nb_channels() == 0 {
            return Err(VlcError::Generic("input format has 0 channels".to_owned()));
        }

        let resolved_fourcc = AudioFileFormat::fourcc_from_str(&self.config.format).ok_or_else(
            || {
                VlcError::Generic(format!(
                    "cannot understand the format string ({})",
                    self.config.format
                ))
            },
        )?;
        fmt.i_format = resolved_fourcc;

        if fmt.is_spdif() {
            fmt.i_bytes_per_frame = AOUT_SPDIF_SIZE;
            fmt.i_frame_length = A52_FRAME_NB;
        }

        if self.config.channels > 0 && self.config.channels <= CHANNELS_MAX as i64 {
            fmt.i_physical_channels = VLC_CHAN_MAPS[self.config.channels as usize];
        }
        fmt.channel_type = AudioChannelType::Bitmap;

        let waveh = if self.config.add_wav_header {
            let wh = WaveHeader::for_format(fmt);
            let header_bytes = wh.to_le_bytes();
            sink.write_all(&header_bytes)
                .map_err(|e| VlcError::Io(format!("write error: {e}")))?;
            wh
        } else {
            WaveHeader::default()
        };

        self.sys = Some(ActiveStream {
            sink,
            add_wav_header: self.config.add_wav_header,
            waveh,
        });
        self.state = AoutState::Playing;
        Ok(())
    }

    /// Writes a block of audio samples to the output stream (`Play()` in `file.c`).
    pub fn play(&mut self, frame: VlcFrame, _date: VlcTick) -> VlcResult<()> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("audio output is stopped".to_owned()))?;

        if !frame.data.is_empty() {
            sys.sink
                .write_all(&frame.data)
                .map_err(|e| VlcError::Io(format!("write error: {e}")))?;
        }

        if sys.add_wav_header {
            sys.waveh.data_length = sys
                .waveh
                .data_length
                .wrapping_add(u32::try_from(frame.data.len()).unwrap_or(u32::MAX));
        }

        drop(frame);
        Ok(())
    }

    /// Pauses or resumes playback (`Pause()` in `file.c` — no-op for file output).
    pub fn pause(&mut self, paused: bool, _date: VlcTick) -> VlcResult<()> {
        if self.state == AoutState::Stopped {
            return Err(VlcError::Generic("audio output is stopped".to_owned()));
        }
        self.state = if paused {
            AoutState::Paused
        } else {
            AoutState::Playing
        };
        Ok(())
    }

    /// Flushes buffered samples to the underlying sink (`Flush()` in `file.c`).
    pub fn flush(&mut self) -> VlcResult<()> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("audio output is stopped".to_owned()))?;
        sys.sink
            .flush()
            .map_err(|e| VlcError::Io(format!("flush error: {e}")))
    }

    /// Stops the active stream, patching the RIFF/WAVE header if enabled (`Stop()` in `file.c`).
    pub fn stop(&mut self) -> VlcResult<()> {
        let mut sys = match self.sys.take() {
            Some(sys) => sys,
            None => return Err(VlcError::Generic("audio output is already stopped".to_owned())),
        };
        self.state = AoutState::Stopped;

        let mut first_err: Option<VlcError> = None;

        if sys.add_wav_header {
            sys.waveh.finalize_lengths();
            if let Err(e) = sys.sink.seek_start() {
                first_err.get_or_insert_with(|| VlcError::Io(format!("seek error: {e}")));
            } else {
                let bytes = sys.waveh.to_le_bytes();
                if let Err(e) = sys.sink.write_all(&bytes) {
                    first_err.get_or_insert_with(|| VlcError::Io(format!("write error: {e}")));
                }
            }
        }

        if let Err(e) = sys.sink.flush() {
            first_err.get_or_insert_with(|| VlcError::Io(format!("flush error: {e}")));
        }

        match first_err {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// Shared in-memory buffer implementing `AudioSink` so tests can inspect bytes after `stop()`.
    #[derive(Clone, Default)]
    struct SharedSink(Arc<Mutex<Cursor<Vec<u8>>>>);

    impl SharedSink {
        fn snapshot(&self) -> Vec<u8> {
            self.0.lock().unwrap().get_ref().clone()
        }
    }

    impl Write for SharedSink {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.lock().unwrap().flush()
        }
    }

    impl AudioSink for SharedSink {
        fn seek_start(&mut self) -> io::Result<()> {
            self.0.lock().unwrap().seek(SeekFrom::Start(0)).map(|_| ())
        }
    }

    fn stereo_48k_fmt() -> AudioSampleFormat {
        AudioSampleFormat {
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_2_0,
            ..AudioSampleFormat::default()
        }
    }

    #[test]
    fn wave_header_roundtrip_and_pcm_lifecycle() {
        let cfg = FileAudioConfig {
            file: "ignored.wav".to_owned(),
            format: "s16".to_owned(),
            channels: 0,
            add_wav_header: true,
        };
        let mut aout = FileAudioOutput::open(cfg).unwrap();
        assert_eq!(aout.state(), AoutState::Stopped);

        let shared = SharedSink::default();
        let mut fmt = stereo_48k_fmt();
        aout.start_with_sink(&mut fmt, Box::new(shared.clone())).unwrap();
        assert_eq!(aout.state(), AoutState::Playing);
        assert_eq!(fmt.i_format, VLC_CODEC_S16N);
        assert_eq!(fmt.channel_type, AudioChannelType::Bitmap);

        let samples = vec![0x11u8, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
        aout.play(VlcFrame::new(samples.clone()), VLC_TICK_0).unwrap();
        aout.pause(true, VLC_TICK_0).unwrap();
        assert_eq!(aout.state(), AoutState::Paused);
        aout.flush().unwrap();
        aout.stop().unwrap();
        assert_eq!(aout.state(), AoutState::Stopped);

        let out = shared.snapshot();
        assert_eq!(out.len(), WaveHeader::SIZE + samples.len());
        assert_eq!(&out[WaveHeader::SIZE..], &samples[..]);

        let hdr_arr: [u8; WaveHeader::SIZE] = out[..WaveHeader::SIZE].try_into().unwrap();
        let parsed = WaveHeader::from_le_bytes(&hdr_arr);
        assert_eq!(parsed.main_chunk_id, RIFF_MAIN_CHUNK_ID);
        assert_eq!(parsed.chunk_type_id, RIFF_WAVE_TYPE_ID);
        assert_eq!(parsed.sub_chunk_id, RIFF_FMT_CHUNK_ID);
        assert_eq!(parsed.sub_chunk_length, 16);
        assert_eq!(parsed.format, WAVE_FORMAT_PCM);
        assert_eq!(parsed.modus, 2);
        assert_eq!(parsed.sample_freq, 48_000);
        assert_eq!(parsed.bits_per_sample, 16);
        assert_eq!(parsed.bytes_per_sample, 4);
        assert_eq!(parsed.bytes_per_sec, 192_000);
        assert_eq!(parsed.data_chunk_id, RIFF_DATA_CHUNK_ID);
        assert_eq!(parsed.data_length, 8);
        assert_eq!(parsed.length, 8 + 44 - 4);
    }

    #[test]
    fn spdif_and_channel_override_behavior() {
        let cfg = FileAudioConfig {
            file: "spdif.raw".to_owned(),
            format: "spdif".to_owned(),
            channels: 6,
            add_wav_header: false,
        };
        let mut aout = FileAudioOutput::open(cfg).unwrap();
        let shared = SharedSink::default();
        let mut fmt = stereo_48k_fmt();

        aout.start_with_sink(&mut fmt, Box::new(shared.clone())).unwrap();
        assert_eq!(fmt.i_format, VLC_CODEC_SPDIFL);
        assert_eq!(fmt.i_bytes_per_frame, AOUT_SPDIF_SIZE);
        assert_eq!(fmt.i_frame_length, A52_FRAME_NB);
        assert_eq!(fmt.i_physical_channels, AOUT_CHANS_5_1);
        assert_eq!(fmt.nb_channels(), 6);

        aout.play(VlcFrame::new(vec![0xAA, 0xBB]), VLC_TICK_0).unwrap();
        aout.stop().unwrap();
        assert_eq!(shared.snapshot(), vec![0xAA, 0xBB]);
    }

    #[test]
    fn float32_and_u8_wave_header_formats() {
        let mut fmt = stereo_48k_fmt();
        fmt.i_format = VLC_CODEC_U8;
        let u8_hdr = WaveHeader::for_format(&fmt);
        assert_eq!(u8_hdr.format, WAVE_FORMAT_PCM);
        assert_eq!(u8_hdr.bits_per_sample, 8);
        assert_eq!(u8_hdr.bytes_per_sample, 2);

        #[cfg(target_endian = "little")]
        {
            fmt.i_format = VLC_CODEC_FL32;
            let f32_hdr = WaveHeader::for_format(&fmt);
            assert_eq!(f32_hdr.format, WAVE_FORMAT_IEEE_FLOAT);
            assert_eq!(f32_hdr.bits_per_sample, 32);
            assert_eq!(f32_hdr.bytes_per_sample, 8);
            assert_eq!(f32_hdr.bytes_per_sec, 384_000);
        }
    }

    #[test]
    fn rejects_invalid_format_and_zero_channels() {
        let bad_fmt_cfg = FileAudioConfig {
            format: "invalid_codec".to_owned(),
            ..FileAudioConfig::default()
        };
        let mut aout = FileAudioOutput::open(bad_fmt_cfg).unwrap();
        let mut fmt = stereo_48k_fmt();
        let err = aout
            .start_with_sink(&mut fmt, Box::new(SharedSink::default()))
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(aout.state(), AoutState::Stopped);

        let mut zero_chan_aout = FileAudioOutput::open(FileAudioConfig::default()).unwrap();
        let mut zero_fmt = AudioSampleFormat::default();
        let err = zero_chan_aout
            .start_with_sink(&mut zero_fmt, Box::new(SharedSink::default()))
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
