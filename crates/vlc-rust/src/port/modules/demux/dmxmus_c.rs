//! Pure-Rust port of `videolan/vlc` `modules/demux/dmxmus.c`:
//! DMX audio music (`.mus`) demuxer.
//!
//! Upstream provenance:
//! - File: `modules/demux/dmxmus.c`
//! - Copyright (C) 2019 Remi Denis-Courmont (perusing documentation by
//!   Vladimir Arnost and Adam Nielsen)
//! - License: GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`)

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Upstream module metadata.
pub const MODULE_DESCRIPTION: &str = "DMX music demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 20;

/// FourCC for MIDI elementary streams (`VLC_CODEC_MIDI`).
pub const VLC_CODEC_MIDI: VlcFourcc = VlcFourcc::from_bytes(*b"MIDI");

/// Magic 4-byte header signature at offset 0 of a DMX `.mus` file (`"MUS\x1A"`).
pub const MUS_MAGIC: [u8; 4] = *b"MUS\x1a";

/// DMX MUS tick frequency in Hz (`#define MUS_FREQ 140`).
pub const MUS_FREQ: u32 = 140;

/// Interval between injected MIDI Timing Clock (`0xF9`) frames in milliseconds.
pub const MIDI_TICK_INTERVAL_MS: i64 = 10;

/// MIDI Timing Clock / Tick byte injected every 10 ms (`0xF9`).
pub const MIDI_TICK_BYTE: u8 = 0xF9;

/// Maximum primary channels permitted in a `.mus` header (`primaries > 8` is invalid).
pub const MUS_MAX_PRIMARIES: u16 = 8;

/// Maximum secondary channels permitted in a `.mus` header (`secondaries > 5` is invalid).
pub const MUS_MAX_SECONDARIES: u16 = 5;

/// Minimum `.mus` header size in bytes.
pub const MUS_HEADER_MIN_LEN: usize = 16;

/// DMX `.mus` event types encoded in bits 4..=6 of the event descriptor byte.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MusEvent {
    Release = 0,
    Play = 1,
    Pitch = 2,
    Control = 3,
    ControlValue = 4,
    MeasureEnd = 5,
    TrackEnd = 6,
    Dummy = 7,
}

impl MusEvent {
    /// Extracts the 3-bit event type from an event descriptor byte (`MUS_EV(byte)`).
    #[inline]
    pub const fn from_byte(byte: u8) -> Self {
        match (byte >> 4) & 0x7 {
            0 => Self::Release,
            1 => Self::Play,
            2 => Self::Pitch,
            3 => Self::Control,
            4 => Self::ControlValue,
            5 => Self::MeasureEnd,
            6 => Self::TrackEnd,
            _ => Self::Dummy,
        }
    }
}

/// Extracts the raw 3-bit MUS event code (`#define MUS_EV(byte) (((byte) >> 4) & 0x7)`).
#[inline]
pub const fn mus_ev(byte: u8) -> u8 {
    (byte >> 4) & 0x7
}

/// DMX `.mus` controller numbers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MusControl {
    ProgramChange = 0,
    BankSelect = 1,
    Modulation = 2,
    Volume = 3,
    Pan = 4,
    Expression = 5,
    Reverb = 6,
    Chorus = 7,
    PedalHold = 8,
    PedalSoft = 9,
    SoundOff = 10,
    NotesOff = 11,
    Mono = 12,
    Poly = 13,
    Reset = 14,
    Event = 15,
}

impl MusControl {
    /// Converts a 7-bit controller number into a known [`MusControl`], if defined.
    #[inline]
    pub const fn from_u8(num: u8) -> Option<Self> {
        match num & 0x7f {
            0 => Some(Self::ProgramChange),
            1 => Some(Self::BankSelect),
            2 => Some(Self::Modulation),
            3 => Some(Self::Volume),
            4 => Some(Self::Pan),
            5 => Some(Self::Expression),
            6 => Some(Self::Reverb),
            7 => Some(Self::Chorus),
            8 => Some(Self::PedalHold),
            9 => Some(Self::PedalSoft),
            10 => Some(Self::SoundOff),
            11 => Some(Self::NotesOff),
            12 => Some(Self::Mono),
            13 => Some(Self::Poly),
            14 => Some(Self::Reset),
            15 => Some(Self::Event),
            _ => None,
        }
    }
}

/// Exact rational timestamp accumulator mirroring VLC's `date_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MusDate {
    pub date: VlcTick,
    pub remainder: u32,
    pub divider_num: u32,
    pub divider_den: u32,
}

impl MusDate {
    /// Initializes a `MusDate` with rate `divider_num / divider_den` (`date_Init`).
    pub const fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            remainder: 0,
            divider_num,
            divider_den,
        }
    }

    /// Sets the current tick value and clears the fractional remainder (`date_Set`).
    #[inline]
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Returns the current tick value (`date_Get`).
    #[inline]
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `count` samples at the configured rate (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        assert!(self.divider_num != 0, "MusDate divider_num must be non-zero");
        let total = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128)
            + (self.remainder as u128);
        let div = self.divider_num as u128;
        let delta = (total / div) as i64;
        self.remainder = (total % div) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// Converts a sample/tick count at `freq` Hz into [`VlcTick`] (`vlc_tick_from_samples`).
#[inline]
pub const fn vlc_tick_from_samples(samples: u64, freq: u32) -> VlcTick {
    if freq == 0 {
        return VLC_TICK_INVALID;
    }
    ((samples as u128 * CLOCK_FREQ as u128) / freq as u128) as VlcTick
}

/// Audio elementary stream format descriptor produced by `Open`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MusEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub channels: u16,
    pub rate: u32,
}

impl Default for MusEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_MIDI,
            channels: 2,
            rate: 44_100,
        }
    }
}

/// Parsed DMX `.mus` file header.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MusHeader {
    pub song_length: u16,
    pub song_offset: u16,
    pub primaries: u16,
    pub secondaries: u16,
    pub instrument_count: u16,
}

impl MusHeader {
    /// Parses and validates a 16-byte `.mus` header (`Open` header check).
    pub fn parse(hdr: &[u8]) -> VlcResult<Self> {
        if hdr.len() < MUS_HEADER_MIN_LEN {
            return Err(VlcError::Generic("short MUS header".into()));
        }
        if hdr[..4] != MUS_MAGIC {
            return Err(VlcError::Generic("invalid MUS magic".into()));
        }

        let song_length = u16::from_le_bytes([hdr[4], hdr[5]]);
        let song_offset = u16::from_le_bytes([hdr[6], hdr[7]]);
        let primaries = u16::from_le_bytes([hdr[8], hdr[9]]);
        let secondaries = u16::from_le_bytes([hdr[10], hdr[11]]);
        let instrument_count = u16::from_le_bytes([hdr[12], hdr[13]]);

        if primaries > MUS_MAX_PRIMARIES || secondaries > MUS_MAX_SECONDARIES {
            return Err(VlcError::Generic(format!(
                "invalid MUS channel counts: primaries={primaries}, secondaries={secondaries}"
            )));
        }

        let hdrlen = MUS_HEADER_MIN_LEN + 2 * (instrument_count as usize);
        if (song_offset as usize) < hdrlen {
            return Err(VlcError::Generic(format!(
                "MUS offset {song_offset} smaller than header length {hdrlen}"
            )));
        }

        Ok(Self {
            song_length,
            song_offset,
            primaries,
            secondaries,
            instrument_count,
        })
    }

    /// Returns the total byte offset where music event data ends.
    #[inline]
    pub const fn end_offset(&self) -> u32 {
        (self.song_offset as u32) + (self.song_length as u32)
    }

    /// Returns the minimum header length including the patch list (`16 + 2 * instc`).
    #[inline]
    pub const fn header_byte_len(&self) -> usize {
        MUS_HEADER_MIN_LEN + 2 * (self.instrument_count as usize)
    }
}

/// Abstract stream trait mirroring VLC's `stream_t` operations needed by `dmxmus.c`.
pub trait MusInputStream {
    /// Peeks at least `len` bytes from the current position without advancing the cursor.
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    /// Reads a single byte, returning `Ok(None)` on EOF.
    fn read_byte(&mut self) -> VlcResult<Option<u8>>;
    /// Skips `count` bytes forward from the current position.
    fn skip(&mut self, count: usize) -> VlcResult<()>;
    /// Returns the current byte offset from the start of the stream (`vlc_stream_Tell`).
    fn tell(&self) -> u64;
    /// Reports whether the stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool;
    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
}

/// Seekable [`MusInputStream`] adapter wrapping any `Read + Seek`.
pub struct SeekableStream<R: Read + Seek> {
    inner: R,
    pos: u64,
    seekable: bool,
}

impl<R: Read + Seek> SeekableStream<R> {
    /// Wraps a `Read + Seek` source as a seekable `MusInputStream`.
    pub fn new(mut inner: R) -> VlcResult<Self> {
        let pos = inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(Self {
            inner,
            pos,
            seekable: true,
        })
    }

    /// Wraps a `Read + Seek` source while overriding `can_seek` (useful for testing).
    pub fn with_seekable(mut inner: R, seekable: bool) -> VlcResult<Self> {
        let pos = inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(Self {
            inner,
            pos,
            seekable,
        })
    }
}

impl<R: Read + Seek> MusInputStream for SeekableStream<R> {
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let saved = self.pos;
        let mut buf = vec![0u8; len];
        let mut filled = 0;
        while filled < len {
            match self.inner.read(&mut buf[filled..]) {
                Ok(0) => break,
                Ok(n) => filled += n,
                Err(e) => {
                    let _ = self.inner.seek(SeekFrom::Start(saved));
                    return Err(VlcError::Io(e.to_string()));
                }
            }
        }
        buf.truncate(filled);
        self.inner
            .seek(SeekFrom::Start(saved))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.pos = saved;
        Ok(buf)
    }

    fn read_byte(&mut self) -> VlcResult<Option<u8>> {
        let mut b = [0u8; 1];
        match self.inner.read(&mut b) {
            Ok(0) => Ok(None),
            Ok(_) => {
                self.pos += 1;
                Ok(Some(b[0]))
            }
            Err(e) => Err(VlcError::Io(e.to_string())),
        }
    }

    fn skip(&mut self, count: usize) -> VlcResult<()> {
        let mut remaining = count;
        let mut scratch = [0u8; 256];
        while remaining > 0 {
            let chunk = remaining.min(scratch.len());
            match self.inner.read(&mut scratch[..chunk]) {
                Ok(0) => return Err(VlcError::Eof),
                Ok(n) => {
                    self.pos += n as u64;
                    remaining -= n;
                }
                Err(e) => return Err(VlcError::Io(e.to_string())),
            }
        }
        Ok(())
    }

    fn tell(&self) -> u64 {
        self.pos
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        self.inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.pos = pos;
        Ok(())
    }
}

/// Output status from a single `demux()` step (`VLC_DEMUXER_*`).
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxStep {
    /// One demux step completed successfully (`VLC_DEMUXER_SUCCESS`).
    Success {
        frame: Option<VlcFrame>,
        pcr: Option<VlcTick>,
    },
    /// End of stream / `MUS_EV_TRACK_END` reached (`VLC_DEMUXER_EOF`).
    Eof,
}

/// Control queries corresponding to `Control()` in `dmxmus.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetPosition,
    SetPosition,
    GetLength,
    GetTime,
    SetTime,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

/// Control query response values.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Ack,
}

/// Core demuxer state corresponding to `demux_sys_t` in `dmxmus.c`.
#[derive(Debug, Clone)]
pub struct DemuxSys {
    pub es_format: MusEsFormat,
    pub pts: MusDate,
    pub tick: VlcTick,
    pub length: VlcTick,
    pub start_offset: u16,
    pub end_offset: u32,
    pub primaries: u8,
    pub secondaries: u8,
    pub volume: [u8; 16],
    pub warnings: Vec<String>,
}

/// DMX `.mus` demuxer owning an input stream and `DemuxSys` state.
pub struct DmxMusDemuxer<S: MusInputStream> {
    stream: S,
    pub sys: DemuxSys,
}

impl<S: MusInputStream> DmxMusDemuxer<S> {
    /// Opens a `.mus` stream, validates the header, calculates duration if seekable,
    /// and positions the stream at `start_offset` (`Open`).
    pub fn open(mut stream: S) -> VlcResult<Self> {
        let hdr_bytes = stream.peek(MUS_HEADER_MIN_LEN)?;
        let hdr = MusHeader::parse(&hdr_bytes)?;

        let mut sys = DemuxSys {
            es_format: MusEsFormat::default(),
            pts: MusDate::init(MUS_FREQ, 1),
            tick: VLC_TICK_0,
            length: VLC_TICK_INVALID,
            start_offset: hdr.song_offset,
            end_offset: hdr.end_offset(),
            primaries: hdr.primaries as u8,
            secondaries: hdr.secondaries as u8,
            volume: [0u8; 16],
            warnings: Vec::new(),
        };

        if stream.can_seek() {
            sys.length = Self::compute_length(&mut stream, &mut sys)?;
            Self::seek_set_0(&mut stream, &mut sys)?;
        } else {
            sys.length = VLC_TICK_INVALID;
            // Upstream `vlc_stream_Peek(..., 16)` does not advance the read cursor,
            // so advance directly to `start_offset` on non-seekable streams.
            let current = stream.tell();
            let target = hdr.song_offset as u64;
            if target < current {
                return Err(VlcError::Generic("non-seekable stream past start offset".into()));
            }
            stream.skip((target - current) as usize)?;
        }

        sys.pts.set(VLC_TICK_0);
        sys.tick = VLC_TICK_0;

        Ok(Self { stream, sys })
    }

    /// Reads one MUS event and its variable-length delay from `stream` (`ReadEvent`).
    fn read_event(stream: &mut S) -> VlcResult<([u8; 3], u32)> {
        let mut buf = [0u8; 3];
        let mut byte = match stream.read_byte()? {
            Some(b) => b,
            None => return Err(VlcError::Eof),
        };
        let ev_type = MusEvent::from_byte(byte);
        buf[0] = byte;

        if ev_type != MusEvent::MeasureEnd && ev_type != MusEvent::TrackEnd {
            let c = match stream.read_byte()? {
                Some(b) => b,
                None => return Err(VlcError::Eof),
            };
            buf[1] = c;

            match ev_type {
                MusEvent::Play if (c & 0x80) != 0 => {
                    buf[2] = match stream.read_byte()? {
                        Some(b) => b,
                        None => return Err(VlcError::Eof),
                    };
                }
                MusEvent::ControlValue => {
                    buf[2] = match stream.read_byte()? {
                        Some(b) => b,
                        None => return Err(VlcError::Eof),
                    };
                }
                _ => {}
            }
        }

        let mut delay: u32 = 0;
        while (byte & 0x80) != 0 {
            byte = match stream.read_byte()? {
                Some(b) => b,
                None => return Err(VlcError::Eof),
            };
            delay = (delay << 7) | ((byte & 0x7f) as u32);
        }

        Ok((buf, delay))
    }

    /// Builds a 2-byte MIDI event frame (`Event2`).
    #[inline]
    fn event2(ev_type: u8, channel: u8, data: u8) -> VlcFrame {
        VlcFrame::new(vec![ev_type | channel, data])
    }

    /// Builds a 3-byte MIDI event frame (`Event3`).
    #[inline]
    fn event3(ev_type: u8, channel: u8, data: u8, data2: u8) -> VlcFrame {
        VlcFrame::new(vec![ev_type | channel, data, data2])
    }

    /// Maps a `MUS_EV_CONTROL` event without value byte (`HandleControl`).
    fn handle_control(sys: &mut DemuxSys, channel: u8, num: u8) -> Option<VlcFrame> {
        let ctrl_num = num & 0x7f;
        match MusControl::from_u8(ctrl_num) {
            Some(MusControl::SoundOff) => Some(Self::event3(0xB0, channel, 120, 0)),
            Some(MusControl::NotesOff) => Some(Self::event3(0xB0, channel, 123, 0)),
            Some(MusControl::Mono) | Some(MusControl::Poly) => None,
            Some(MusControl::Reset) => Some(Self::event3(0xB0, channel, 121, 0)),
            Some(MusControl::Event) => None,
            _ => {
                sys.warnings.push(format!("unknown control {ctrl_num}"));
                None
            }
        }
    }

    /// Maps a `MUS_EV_CONTROL_VALUE` event (`HandleControlValue`).
    fn handle_control_value(
        sys: &mut DemuxSys,
        channel: u8,
        num: u8,
        val: u8,
    ) -> Option<VlcFrame> {
        let val = val & 0x7f;
        match MusControl::from_u8(num) {
            Some(MusControl::ProgramChange) => Some(Self::event2(0xC0, channel, val)),
            Some(MusControl::BankSelect) => None,
            Some(MusControl::Modulation) => Some(Self::event3(0xB0, channel, 1, val)),
            Some(MusControl::Volume) => Some(Self::event3(0xB0, channel, 7, val)),
            Some(MusControl::Pan) => Some(Self::event3(0xB0, channel, 10, val)),
            Some(MusControl::Expression) => Some(Self::event3(0xB0, channel, 11, val)),
            Some(MusControl::Reverb) => Some(Self::event3(0xB0, channel, 91, val)),
            Some(MusControl::Chorus) => Some(Self::event3(0xB0, channel, 93, val)),
            Some(MusControl::PedalHold) => Some(Self::event3(0xB0, channel, 64, val)),
            Some(MusControl::PedalSoft) => Some(Self::event3(0xB0, channel, 67, val)),
            _ => Self::handle_control(sys, channel, num),
        }
    }

    /// Seeks back to the start of the event stream (`SeekSet0`).
    fn seek_set_0(stream: &mut S, sys: &mut DemuxSys) -> VlcResult<()> {
        stream.seek(sys.start_offset as u64)?;
        sys.pts.set(VLC_TICK_0);
        Ok(())
    }

    /// Scans the event stream from `start_offset` to compute total tick length (`GetLength`).
    fn compute_length(stream: &mut S, sys: &mut DemuxSys) -> VlcResult<VlcTick> {
        if Self::seek_set_0(stream, sys).is_err() {
            return Ok(VLC_TICK_INVALID);
        }

        let mut parts: u64 = 0;
        loop {
            let (buf, delay) = match Self::read_event(stream) {
                Ok(v) => v,
                Err(_) => break,
            };
            if MusEvent::from_byte(buf[0]) == MusEvent::TrackEnd
                || stream.tell() >= sys.end_offset as u64
            {
                break;
            }
            parts = parts.saturating_add(delay as u64);
        }

        Ok(vlc_tick_from_samples(parts, MUS_FREQ))
    }

    /// Maps a MUS channel (0..=15) onto MIDI channels using `primaries` and `secondaries`.
    #[inline]
    pub const fn map_channel(raw_channel: u8, primaries: u8, secondaries: u8) -> u8 {
        let ch = raw_channel & 0xf;
        let limit = if ch < 10 {
            primaries
        } else {
            10 + secondaries
        };
        if ch >= limit { 9 } else { ch }
    }

    /// Executes one demultiplexing iteration (`Demux`).
    pub fn demux(&mut self) -> VlcResult<DemuxStep> {
        if self.stream.tell() >= self.sys.end_offset as u64 {
            return Ok(DemuxStep::Eof);
        }

        // Inject the MIDI Tick every 10 ms.
        if self.sys.tick < self.sys.pts.get() {
            let mut tick_frame = VlcFrame::new(vec![MIDI_TICK_BYTE]);
            tick_frame.pts = self.sys.tick;
            tick_frame.dts = self.sys.tick;

            let pcr = self.sys.tick;
            self.sys.tick = self
                .sys
                .tick
                .saturating_add(vlc_tick_from_ms(MIDI_TICK_INTERVAL_MS));

            return Ok(DemuxStep::Success {
                frame: Some(tick_frame),
                pcr: Some(pcr),
            });
        }

        // Read one MIDI event.
        let (buf, delay) = Self::read_event(&mut self.stream)
            .map_err(|_| VlcError::Generic("failed to read MUS event".into()))?;

        let channel = Self::map_channel(buf[0], self.sys.primaries, self.sys.secondaries);

        let mut ev = match MusEvent::from_byte(buf[0]) {
            MusEvent::Release => Some(Self::event2(0x80, channel, buf[1] & 0x7f)),
            MusEvent::Play => {
                if (buf[1] & 0x80) != 0 {
                    self.sys.volume[channel as usize] = buf[2] & 0x7f;
                }
                Some(Self::event3(
                    0x90,
                    channel,
                    buf[1] & 0x7f,
                    self.sys.volume[channel as usize],
                ))
            }
            MusEvent::Pitch => Some(Self::event3(
                0xE0,
                channel,
                (buf[1] << 6) & 0x7f,
                (buf[1] >> 1) & 0x7f,
            )),
            MusEvent::Control => Self::handle_control(&mut self.sys, channel, buf[1]),
            MusEvent::ControlValue => {
                Self::handle_control_value(&mut self.sys, channel, buf[1], buf[2])
            }
            MusEvent::MeasureEnd | MusEvent::Dummy => None,
            MusEvent::TrackEnd => return Ok(DemuxStep::Eof),
        };

        if let Some(ref mut frame) = ev {
            let pts = self.sys.pts.get();
            frame.pts = pts;
            frame.dts = pts;
        }

        self.sys.pts.increment(delay);
        Ok(DemuxStep::Success {
            frame: ev,
            pcr: None,
        })
    }

    /// Handles a demux control query (`Control`).
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlValue::Bool(false)),
            DemuxQuery::GetPosition => {
                let pos = if self.sys.length > 0 {
                    (self.sys.pts.get() - VLC_TICK_0) as f64 / self.sys.length as f64
                } else {
                    0.0
                };
                Ok(DemuxControlValue::Position(pos))
            }
            DemuxQuery::SetPosition | DemuxQuery::SetTime => {
                Err(VlcError::Generic("seek not supported".into()))
            }
            DemuxQuery::GetLength => {
                if self.sys.length == VLC_TICK_INVALID {
                    Err(VlcError::Generic("length unknown".into()))
                } else {
                    Ok(DemuxControlValue::Tick(self.sys.length))
                }
            }
            DemuxQuery::GetTime => Ok(DemuxControlValue::Tick(self.sys.pts.get() - VLC_TICK_0)),
            DemuxQuery::CanPause => Ok(DemuxControlValue::Bool(self.stream.can_seek())),
            DemuxQuery::CanControlPace => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::SetPauseState(_) => Ok(DemuxControlValue::Ack),
            DemuxQuery::GetPtsDelay => Ok(DemuxControlValue::Tick(vlc_tick_from_ms(300))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn build_sample_mus(primaries: u16, secondaries: u16, events: &[u8]) -> Vec<u8> {
        let inst_count: u16 = 1;
        let offset: u16 = 16 + 2 * inst_count;
        let length: u16 = events.len() as u16;

        let mut data = Vec::with_capacity(offset as usize + events.len());
        data.extend_from_slice(&MUS_MAGIC);
        data.extend_from_slice(&length.to_le_bytes());
        data.extend_from_slice(&offset.to_le_bytes());
        data.extend_from_slice(&primaries.to_le_bytes());
        data.extend_from_slice(&secondaries.to_le_bytes());
        data.extend_from_slice(&inst_count.to_le_bytes());
        data.extend_from_slice(&0u16.to_le_bytes());
        // Single dummy patch entry
        data.extend_from_slice(&1u16.to_le_bytes());
        data.extend_from_slice(events);
        data
    }

    #[test]
    fn header_validation_and_rejection() {
        let valid = build_sample_mus(2, 0, &[0x60]);
        let hdr = MusHeader::parse(&valid).expect("valid MUS header");
        assert_eq!(hdr.song_offset, 18);
        assert_eq!(hdr.song_length, 1);
        assert_eq!(hdr.end_offset(), 19);

        // Bad magic
        let mut bad_magic = valid.clone();
        bad_magic[0] = b'X';
        assert!(MusHeader::parse(&bad_magic).is_err());

        // Too many primaries (> 8)
        let bad_primaries = build_sample_mus(9, 0, &[0x60]);
        assert!(MusHeader::parse(&bad_primaries).is_err());

        // Too many secondaries (> 5)
        let bad_secondaries = build_sample_mus(2, 6, &[0x60]);
        assert!(MusHeader::parse(&bad_secondaries).is_err());
    }

    #[test]
    fn demux_play_tick_release_and_length() {
        // Event 1: Play note 60, vol 100 on ch 0, delay = 140 (1.0s = 0x81 0x0C)
        // Event 2: Release note 60 on ch 0, delay = 70 (0.5s = 0x46)
        // Event 3: TrackEnd (0x60)
        let events = [0x90, 0x80 | 60, 100, 0x81, 0x0C, 0x80, 60, 0x46, 0x60];
        let mus = build_sample_mus(2, 0, &events);
        let stream = SeekableStream::new(Cursor::new(mus)).unwrap();
        let mut demuxer = DmxMusDemuxer::open(stream).unwrap();

        assert_eq!(
            demuxer.control(DemuxQuery::GetLength).unwrap(),
            DemuxControlValue::Tick(1_500_000)
        );
        assert_eq!(
            demuxer.control(DemuxQuery::CanSeek).unwrap(),
            DemuxControlValue::Bool(false)
        );

        // First step emits Note On [0x90, 60, 100] at VLC_TICK_0.
        match demuxer.demux().unwrap() {
            DemuxStep::Success { frame: Some(f), pcr: None } => {
                assert_eq!(f.data, vec![0x90, 60, 100]);
                assert_eq!(f.pts, VLC_TICK_0);
            }
            other => panic!("unexpected step: {other:?}"),
        }

        // Next 100 steps emit 10ms MIDI tick 0xF9 with PCR updates.
        let mut tick_count = 0;
        let release_frame = loop {
            match demuxer.demux().unwrap() {
                DemuxStep::Success {
                    frame: Some(f),
                    pcr: Some(pcr),
                } => {
                    assert_eq!(f.data, vec![MIDI_TICK_BYTE]);
                    assert_eq!(f.pts, pcr);
                    tick_count += 1;
                }
                DemuxStep::Success {
                    frame: Some(f),
                    pcr: None,
                } => break f,
                other => panic!("unexpected step: {other:?}"),
            }
        };
        assert_eq!(tick_count, 100);
        assert_eq!(release_frame.data, vec![0x80, 60]);
        assert_eq!(release_frame.pts, VLC_TICK_0 + CLOCK_FREQ);

        // Drain remaining 50 ticks until TrackEnd EOF.
        let mut remaining_ticks = 0;
        loop {
            match demuxer.demux().unwrap() {
                DemuxStep::Success { .. } => remaining_ticks += 1,
                DemuxStep::Eof => break,
            }
        }
        assert_eq!(remaining_ticks, 50);
    }

    #[test]
    fn channel_mapping_and_controllers() {
        // Channel 15 maps to percussion channel 9 when secondaries < 5;
        // channel 2 >= primaries (2) also maps to 9; channel 1 stays 1.
        assert_eq!(DmxMusDemuxer::<SeekableStream<Cursor<Vec<u8>>>>::map_channel(15, 4, 0), 9);
        assert_eq!(DmxMusDemuxer::<SeekableStream<Cursor<Vec<u8>>>>::map_channel(2, 2, 0), 9);
        assert_eq!(DmxMusDemuxer::<SeekableStream<Cursor<Vec<u8>>>>::map_channel(1, 2, 0), 1);
        assert_eq!(DmxMusDemuxer::<SeekableStream<Cursor<Vec<u8>>>>::map_channel(11, 2, 2), 11);

        // Program change + volume + pitch bend + control reset + track end.
        let events = [
            0x40, 0x00, 42,   // ch 0 program change 42
            0x40, 0x03, 99,   // ch 0 volume 99 -> CC 7
            0x20, 0x80,       // ch 0 pitch wheel 0x80 -> LSB 0, MSB 64
            0x30, 14,         // ch 0 reset all controllers -> CC 121
            0x60,             // track end
        ];
        let mus = build_sample_mus(2, 0, &events);
        let stream = SeekableStream::new(Cursor::new(mus)).unwrap();
        let mut demuxer = DmxMusDemuxer::open(stream).unwrap();

        let mut packets = Vec::new();
        while let DemuxStep::Success { frame, .. } = demuxer.demux().unwrap() {
            if let Some(f) = frame {
                packets.push(f.data);
            }
        }
        assert_eq!(
            packets,
            vec![
                vec![0xC0, 42],
                vec![0xB0, 7, 99],
                vec![0xE0, 0, 64],
                vec![0xB0, 121, 0],
            ]
        );
    }

    #[test]
    fn non_seekable_stream_reports_unknown_length() {
        let events = [0x10, 60, 0x60];
        let mus = build_sample_mus(2, 0, &events);
        let stream = SeekableStream::with_seekable(Cursor::new(mus), false).unwrap();
        let mut demuxer = DmxMusDemuxer::open(stream).unwrap();

        assert!(demuxer.control(DemuxQuery::GetLength).is_err());
        assert_eq!(
            demuxer.control(DemuxQuery::GetPosition).unwrap(),
            DemuxControlValue::Position(0.0)
        );
        match demuxer.demux().unwrap() {
            DemuxStep::Success { frame: Some(f), .. } => assert_eq!(f.data, vec![0x90, 60, 0]),
            other => panic!("unexpected step: {other:?}"),
        }
        assert_eq!(demuxer.demux().unwrap(), DemuxStep::Eof);
    }
}
