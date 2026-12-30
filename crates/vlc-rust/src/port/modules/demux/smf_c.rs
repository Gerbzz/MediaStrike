//! Pure-Rust port of `videolan/vlc` `modules/demux/smf.c` — Standard MIDI File (`.mid`, `.kar`, `.rmi`) demuxer.
//!
//! Upstream source: `videolan/vlc` [`modules/demux/smf.c`](https://code.videolan.org/videolan/vlc/-/blob/master/modules/demux/smf.c).
//!
//! Copyright (C) 2007 Rémi Denis-Courmont (upstream VLC C module)
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Minimum supported MIDI tempo in beats per minute (`TEMPO_MIN`).
pub const TEMPO_MIN: u32 = 20;

/// Maximum supported MIDI tempo in beats per minute (`TEMPO_MAX`).
pub const TEMPO_MAX: u32 = 250;

/// Interval between MIDI Tick (`0xF9`) synchronization pings (`TICK = VLC_TICK_FROM_MS(10)`).
pub const SMF_TICK_INTERVAL: VlcTick = vlc_tick_from_ms(10);

/// MIDI real-time clock / tick command byte emitted every [`SMF_TICK_INTERVAL`].
pub const SMF_MIDI_TICK_BYTE: u8 = 0xF9;

/// Initial running status sentinel (`0xF6` Tuning Calibration, 0 data bytes) used to
/// detect invalid running status on the first track event.
pub const SMF_INITIAL_RUNNING_EVENT: u8 = 0xF6;

/// FourCC for MIDI elementary streams (`VLC_CODEC_MIDI`).
pub const VLC_CODEC_MIDI: VlcFourcc = VlcFourcc::from_bytes(*b"MIDI");

/// File extensions supported by the SMF demuxer (`kar`, `mid`, `rmi`).
pub const SMF_FILE_EXTENSIONS: &[&str] = &["kar", "mid", "rmi"];

/// SMF format variant declared in the `MThd` header.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SmfFormat {
    /// Type 0: single-track Standard MIDI File.
    Type0,
    /// Type 1: multi-track synchronous Standard MIDI File.
    Type1,
}

impl SmfFormat {
    /// Returns `true` when the format supports multiple simultaneous tracks.
    pub const fn is_multitrack(self) -> bool {
        matches!(self, Self::Type1)
    }
}

/// Elementary stream descriptor produced by [`SmfDemuxer`] (`es_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SmfEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio_channels: u32,
    pub audio_rate: u32,
    pub id: i32,
}

impl Default for SmfEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_MIDI,
            audio_channels: 2,
            audio_rate: 44_100,
            id: 0,
        }
    }
}

/// Demuxer step status mirroring `VLC_DEMUXER_*` return values.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SmfDemuxStatus {
    /// A frame or batch of events was processed; more data remains (`VLC_DEMUXER_SUCCESS`).
    Success,
    /// All tracks have reached end-of-stream (`VLC_DEMUXER_EOF`).
    Eof,
}

/// Error-free fractional timestamp accumulator mirroring VLC's `date_t` (`src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SmfDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u64,
}

impl Default for SmfDate {
    fn default() -> Self {
        Self::new(1, 1)
    }
}

impl SmfDate {
    /// Initializes a `SmfDate` with the given rate (`num / den`), mirroring `date_Init`.
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Re-initializes the date rate and resets the timestamp to `VLC_TICK_INVALID`.
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Changes the time-base divider while rescaling the fractional remainder (`date_Change`).
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        debug_assert!(self.divider_num != 0);
        if self.divider_num != 0 {
            self.remainder = (self.remainder as u128 * u128::from(divider_num)
                / u128::from(self.divider_num)) as u64;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Sets the exact tick timestamp and clears the fractional remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `samples` ticks of the current rate (`date_Increment`).
    pub fn increment(&mut self, samples: u64) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.divider_num == 0 {
            return self.date;
        }

        let num = u128::from(self.divider_num);
        let dividend =
            u128::from(samples) * (CLOCK_FREQ as u128) * u128::from(self.divider_den);
        let quot = dividend / num;
        let rem = dividend % num;

        self.date = self.date.saturating_add(quot as VlcTick);
        let mut new_rem = u128::from(self.remainder) + rem;
        if new_rem >= num {
            self.date = self.date.saturating_add(1);
            new_rem -= num;
        }
        self.remainder = new_rem as u64;
        self.date
    }
}

/// State of a single `MTrk` track (`mtrk_t` / `struct smf_track_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SmfTrack {
    /// Pulse time of the next pending event (`UINT64_MAX` when track is finished).
    pub next: u64,
    /// Byte offset of the track payload in the underlying stream.
    pub start: u64,
    /// Track payload length in bytes.
    pub length: u32,
    /// Current read offset relative to `start`.
    pub offset: u32,
    /// Running status byte carried across MIDI channel events.
    pub running_event: u8,
}

impl SmfTrack {
    const fn new(start: u64, length: u32) -> Self {
        Self {
            next: 0,
            start,
            length,
            offset: 0,
            running_event: SMF_INITIAL_RUNNING_EVENT,
        }
    }
}

/// Parsed SMF Meta Event payload classification (`0xFF <type> <len> <data>`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SmfMetaEvent {
    SequenceNumber,
    Text(String),
    Copyright(String),
    TrackName(String),
    InstrumentName(String),
    Lyric(Vec<u8>),
    Marker(String),
    CuePoint(String),
    ProgramName(String),
    MidiPortName(String),
    EndOfTrack,
    Tempo { us_per_quarter_note: u32, bpm: u32 },
    SmpteOffset([u8; 5]),
    TimeSignature([u8; 4]),
    KeySignature(Vec<u8>),
    Proprietary(Vec<u8>),
    Unknown { event_type: u8, data: Vec<u8> },
}

/// Output sink receiving MIDI packets and PCR ticks from [`SmfDemuxer::demux`].
pub trait SmfEsOut {
    /// Sends a MIDI packet (`es_out_Send`).
    fn send(&mut self, frame: VlcFrame);
    /// Updates the program clock reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// Simple in-memory [`SmfEsOut`] collector storing emitted frames and the latest PCR.
#[derive(Debug, Clone, Default)]
pub struct VecEsOut {
    pub frames: Vec<VlcFrame>,
    pub pcrs: Vec<VlcTick>,
}

impl SmfEsOut for VecEsOut {
    fn send(&mut self, frame: VlcFrame) {
        self.frames.push(frame);
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }
}

/// Demuxer control queries mirroring `Control` (`DEMUX_*`) in `smf.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum SmfControl {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
}

/// Response returned by [`SmfDemuxer::control`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum SmfControlValue {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Ack,
}

/// Standard MIDI File demuxer (`demux_sys_t` + `stream_t` owner).
#[derive(Debug)]
pub struct SmfDemuxer<R> {
    stream: R,
    format: SmfFormat,
    pts: SmfDate,
    pulse: u64,
    tick: VlcTick,
    duration: VlcTick,
    ppqn: u32,
    tracks: Vec<SmfTrack>,
    es_format: SmfEsFormat,
    meta: VlcMeta,
    last_pcr: VlcTick,
}

/// Reads a MIDI variable-length quantity (7, 14, 21, or 28 bits), mirroring `ReadVarInt`.
pub fn read_var_int<R: Read>(reader: &mut R) -> VlcResult<u32> {
    let mut val: u32 = 0;
    let mut buf = [0u8; 1];

    for _ in 0..4 {
        read_exact_or_err(reader, &mut buf)?;
        let byte = buf[0];
        val = (val << 7) | u32::from(byte & 0x7f);
        if (byte & 0x80) == 0 {
            return Ok(val);
        }
    }

    Err(VlcError::Generic(
        "MIDI variable-length integer exceeded 4 bytes".to_owned(),
    ))
}

fn read_exact_or_err<R: Read>(reader: &mut R, buf: &mut [u8]) -> VlcResult<()> {
    reader.read_exact(buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            VlcError::Eof
        } else {
            VlcError::Io(e.to_string())
        }
    })
}

fn read_exact_vec<R: Read>(reader: &mut R, len: usize) -> VlcResult<Vec<u8>> {
    if len == 0 {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut limited = reader.take(len as u64);
    limited
        .read_to_end(&mut out)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    if out.len() != len {
        return Err(VlcError::Eof);
    }
    Ok(out)
}

fn stream_seek<R: Seek>(stream: &mut R, pos: u64) -> VlcResult<u64> {
    stream
        .seek(SeekFrom::Start(pos))
        .map_err(|e| VlcError::Io(e.to_string()))
}

fn stream_tell<R: Seek>(stream: &mut R) -> VlcResult<u64> {
    stream
        .stream_position()
        .map_err(|e| VlcError::Io(e.to_string()))
}

fn peek_exact<R: Read + Seek>(stream: &mut R, buf: &mut [u8]) -> VlcResult<()> {
    let saved = stream_tell(stream)?;
    let res = read_exact_or_err(stream, buf);
    stream_seek(stream, saved)?;
    res
}

fn skip_bytes<R: Read + Seek>(stream: &mut R, count: u64) -> VlcResult<()> {
    let pos = stream_tell(stream)?;
    let target = pos
        .checked_add(count)
        .ok_or_else(|| VlcError::Generic("stream offset overflow".to_owned()))?;
    stream_seek(stream, target)?;
    Ok(())
}

fn read_delta_time<R: Read + Seek>(stream: &mut R, track: &mut SmfTrack) -> VlcResult<()> {
    let pos = stream_tell(stream)?;
    let expected = track
        .start
        .checked_add(u64::from(track.offset))
        .ok_or_else(|| VlcError::Generic("track offset overflow".to_owned()))?;
    if pos != expected {
        return Err(VlcError::Generic(format!(
            "stream position mismatch: at {pos}, expected {expected}"
        )));
    }

    if track.offset >= track.length {
        track.next = u64::MAX;
        return Ok(());
    }

    let delta_time = read_var_int(stream)?;
    track.next = track
        .next
        .checked_add(u64::from(delta_time))
        .ok_or_else(|| VlcError::Generic("MIDI pulse counter overflow".to_owned()))?;
    let new_pos = stream_tell(stream)?;
    track.offset = u32::try_from(new_pos - track.start)
        .map_err(|_| VlcError::Generic("track offset exceeded u32".to_owned()))?;
    Ok(())
}

impl<R: Read + Seek> SmfDemuxer<R> {
    /// Opens and probes an SMF (or RIFF/RMID-wrapped SMF) stream, mirroring `Open`.
    ///
    /// When `can_fastseek` is `true`, performs an upfront dry-run pass across all tracks
    /// to compute the exact total playback duration.
    pub fn open(mut stream: R, can_fastseek: bool) -> VlcResult<Self> {
        let mut peek = [0u8; 14];
        peek_exact(&mut stream, &mut peek)
            .map_err(|_| VlcError::Generic("stream too short for SMF header".to_owned()))?;

        // Skip RIFF MIDI header if present
        if &peek[0..4] == b"RIFF" && &peek[8..12] == b"RMID" {
            let mut riff_len = u32::from_le_bytes([peek[4], peek[5], peek[6], peek[7]]);
            skip_bytes(&mut stream, 12)?;

            loop {
                if riff_len < 8 {
                    return Err(VlcError::Generic("truncated RIFF MIDI container".to_owned()));
                }
                let mut chnk_hdr = [0u8; 8];
                read_exact_or_err(&mut stream, &mut chnk_hdr)?;
                riff_len -= 8;

                let chnk_len =
                    u32::from_le_bytes([chnk_hdr[4], chnk_hdr[5], chnk_hdr[6], chnk_hdr[7]]);
                if riff_len < chnk_len {
                    return Err(VlcError::Generic("RIFF chunk exceeds container length".to_owned()));
                }
                riff_len -= chnk_len;

                if &chnk_hdr[0..4] == b"data" {
                    break;
                }
                skip_bytes(&mut stream, u64::from(chnk_len))?;
            }

            peek_exact(&mut stream, &mut peek)?;
        }

        if &peek[0..8] != b"MThd\x00\x00\x00\x06" {
            return Err(VlcError::Generic("missing MThd SMF header".to_owned()));
        }

        let smf_type = u16::from_be_bytes([peek[8], peek[9]]);
        let format = match smf_type {
            0 => SmfFormat::Type0,
            1 => SmfFormat::Type1,
            other => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported SMF file type {other}"
                )));
            }
        };

        let track_count = usize::from(u16::from_be_bytes([peek[10], peek[11]]));
        if !format.is_multitrack() && track_count != 1 {
            return Err(VlcError::Generic("invalid SMF type 0 file".to_owned()));
        }

        let raw_ppqn = u16::from_be_bytes([peek[12], peek[13]]);
        if (raw_ppqn & 0x8000) != 0 {
            return Err(VlcError::Unsupported(
                "SMPTE timestamps not implemented".to_owned(),
            ));
        }
        if raw_ppqn == 0 {
            return Err(VlcError::Generic("invalid SMF file PPQN: 0".to_owned()));
        }
        let ppqn = u32::from(raw_ppqn);

        // Valid SMF header: consume the 14-byte MThd header.
        skip_bytes(&mut stream, 14)?;

        // Prefetch track offsets (`MTrk` chunks).
        let mut tracks: Vec<SmfTrack> = Vec::with_capacity(track_count);
        for i in 0..track_count {
            if i > 0 {
                let prev = tracks[i - 1];
                let next_pos = prev
                    .start
                    .checked_add(u64::from(prev.length))
                    .ok_or_else(|| VlcError::Generic("SMF track offset overflow".to_owned()))?;
                stream_seek(&mut stream, next_pos)?;
            }

            let mut head = [0u8; 8];
            loop {
                read_exact_or_err(&mut stream, &mut head).map_err(|_| {
                    VlcError::Generic("incomplete SMF chunk, file is corrupted".to_owned())
                })?;

                if &head[0..4] == b"MTrk" {
                    break;
                }

                let chunk_len = u32::from_be_bytes([head[4], head[5], head[6], head[7]]);
                let cur = stream_tell(&mut stream)?;
                let target = cur
                    .checked_add(u64::from(chunk_len))
                    .ok_or_else(|| VlcError::Generic("SMF chunk length overflow".to_owned()))?;
                stream_seek(&mut stream, target)?;
            }

            let start = stream_tell(&mut stream)?;
            let length = u32::from_be_bytes([head[4], head[5], head[6], head[7]]);
            tracks.push(SmfTrack::new(start, length));
        }

        let mut demuxer = Self {
            stream,
            format,
            pts: SmfDate::new(ppqn * 2, 1),
            pulse: 0,
            tick: VLC_TICK_0,
            duration: 0,
            ppqn,
            tracks,
            es_format: SmfEsFormat::default(),
            meta: VlcMeta::new(),
            last_pcr: VLC_TICK_INVALID,
        };

        if can_fastseek {
            demuxer.seek_set_0()?;
            let mut pulse = 0u64;
            while pulse != u64::MAX {
                if demuxer.read_events(&mut pulse, None).is_err() {
                    break;
                }
            }
            demuxer.duration = demuxer.pts.get();
        }

        demuxer.seek_set_0()?;
        Ok(demuxer)
    }

    /// Returns the detected SMF format (`Type0` or `Type1`).
    pub const fn format(&self) -> SmfFormat {
        self.format
    }

    /// Returns pulses per quarter note (PPQN) from the `MThd` header.
    pub const fn ppqn(&self) -> u32 {
        self.ppqn
    }

    /// Returns the total computed duration in ticks (`0` if fast-seek scan was disabled).
    pub const fn duration(&self) -> VlcTick {
        self.duration
    }

    /// Returns the current playback tick cursor.
    pub const fn current_tick(&self) -> VlcTick {
        self.tick
    }

    /// Returns the current pulse position (`UINT64_MAX` once all tracks end).
    pub const fn current_pulse(&self) -> u64 {
        self.pulse
    }

    /// Returns the current timestamp accumulator state.
    pub const fn current_pts(&self) -> VlcTick {
        self.pts.get()
    }

    /// Returns the last PCR emitted by [`Self::demux`].
    pub const fn last_pcr(&self) -> VlcTick {
        self.last_pcr
    }

    /// Returns the MIDI elementary stream descriptor.
    pub const fn es_format(&self) -> SmfEsFormat {
        self.es_format
    }

    /// Returns the parsed SMF track table.
    pub fn tracks(&self) -> &[SmfTrack] {
        &self.tracks
    }

    /// Returns UTF-8 normalized metadata extracted from SMF Meta Events (`0xFF`).
    pub fn meta(&self) -> &VlcMeta {
        &self.meta
    }

    /// Rewinds all tracks to pulse `0` and resets default 120 BPM timing (`SeekSet0`).
    pub fn seek_set_0(&mut self) -> VlcResult<()> {
        // Default SMF tempo is 120 BPM (2 quarter notes per second).
        self.pts.init(self.ppqn * 2, 1);
        self.pts.set(VLC_TICK_0);
        self.pulse = 0;
        self.tick = VLC_TICK_0;

        for track in &mut self.tracks {
            track.offset = 0;
            track.next = 0;
            track.running_event = SMF_INITIAL_RUNNING_EVENT;

            stream_seek(&mut self.stream, track.start)?;
            read_delta_time(&mut self.stream, track)?;
        }
        Ok(())
    }

    /// Runs one demux iteration (`Demux`), emitting either a `0xF9` MIDI Tick ping
    /// every 10 ms or all MIDI messages scheduled at the current pulse.
    pub fn demux(&mut self, out: &mut dyn SmfEsOut) -> VlcResult<SmfDemuxStatus> {
        if self.tick <= self.pts.get() {
            let mut tick_frame = VlcFrame::new(vec![SMF_MIDI_TICK_BYTE]);
            tick_frame.dts = self.tick;
            tick_frame.pts = self.tick;
            out.send(tick_frame);
            out.set_pcr(self.tick);
            self.last_pcr = self.tick;
            self.tick = self.tick.saturating_add(SMF_TICK_INTERVAL);
            return Ok(SmfDemuxStatus::Success);
        }

        let mut pulse = self.pulse;
        self.read_events(&mut pulse, Some(out))?;

        if pulse == u64::MAX {
            return Ok(SmfDemuxStatus::Eof);
        }

        self.pulse = pulse;
        Ok(SmfDemuxStatus::Success)
    }

    /// Convenience wrapper collecting frames from one [`Self::demux`] call into a `Vec<VlcFrame>`.
    pub fn demux_into_vec(&mut self, out: &mut Vec<VlcFrame>) -> VlcResult<SmfDemuxStatus> {
        struct VecSink<'a>(&'a mut Vec<VlcFrame>);
        impl SmfEsOut for VecSink<'_> {
            fn send(&mut self, frame: VlcFrame) {
                self.0.push(frame);
            }
            fn set_pcr(&mut self, _pcr: VlcTick) {}
        }
        self.demux(&mut VecSink(out))
    }

    /// Seeks to timestamp `pts` (`Seek`), rewinding if `pts < pts.get()` and fast-forwarding
    /// without emitting downstream frames.
    pub fn seek(&mut self, pts: VlcTick) -> VlcResult<()> {
        if pts < self.pts.get() {
            self.seek_set_0()?;
        }

        let mut pulse = self.pulse;
        while pts > self.pts.get() {
            if pulse == u64::MAX {
                return Ok(());
            }
            self.read_events(&mut pulse, None)?;
        }

        self.pulse = pulse;
        let current = self.pts.get();
        self.tick = ((current - VLC_TICK_0) / SMF_TICK_INTERVAL) * SMF_TICK_INTERVAL + VLC_TICK_0;
        Ok(())
    }

    /// Handles demuxer control queries (`Control`), mirroring `DEMUX_*`.
    pub fn control(&mut self, query: SmfControl) -> VlcResult<SmfControlValue> {
        match query {
            SmfControl::CanSeek => Ok(SmfControlValue::Bool(true)),
            SmfControl::GetPosition => {
                if self.duration == 0 {
                    return Err(VlcError::Generic("unknown SMF duration".to_owned()));
                }
                let pos = (self.tick - VLC_TICK_0) as f64 / self.duration as f64;
                Ok(SmfControlValue::Position(pos))
            }
            SmfControl::SetPosition(pos) => {
                let target = (pos * self.duration as f64) as VlcTick;
                self.seek(target)?;
                Ok(SmfControlValue::Ack)
            }
            SmfControl::GetLength => Ok(SmfControlValue::Tick(self.duration)),
            SmfControl::GetTime => Ok(SmfControlValue::Tick(self.tick - VLC_TICK_0)),
            SmfControl::SetTime(pts) => {
                self.seek(pts)?;
                Ok(SmfControlValue::Ack)
            }
        }
    }

    fn read_events<'a>(
        &mut self,
        pulse: &mut u64,
        mut out: Option<&mut (dyn SmfEsOut + 'a)>,
    ) -> VlcResult<()> {
        let cur_pulse = *pulse;
        let mut next_pulse = u64::MAX;
        let track_count = self.tracks.len();

        for idx in 0..track_count {
            while self.tracks[idx].next <= cur_pulse {
                self.handle_message(idx, out.as_deref_mut())?;
                read_delta_time(&mut self.stream, &mut self.tracks[idx])?;
            }

            if next_pulse > self.tracks[idx].next {
                next_pulse = self.tracks[idx].next;
            }
        }

        if next_pulse != u64::MAX {
            self.pts.increment(next_pulse - cur_pulse);
        }
        *pulse = next_pulse;
        Ok(())
    }

    fn handle_message<'a>(
        &mut self,
        track_idx: usize,
        out: Option<&mut (dyn SmfEsOut + 'a)>,
    ) -> VlcResult<()> {
        let start = self.tracks[track_idx].start;
        let offset = self.tracks[track_idx].offset;
        let running_event = self.tracks[track_idx].running_event;

        let pos = start
            .checked_add(u64::from(offset))
            .ok_or_else(|| VlcError::Generic("track offset overflow".to_owned()))?;
        stream_seek(&mut self.stream, pos)?;

        let mut first_buf = [0u8; 1];
        read_exact_or_err(&mut self.stream, &mut first_buf)?;
        let first = first_buf[0];
        let event = if (first & 0x80) != 0 {
            first
        } else {
            running_event
        };

        let frame_data: Option<Vec<u8>> = match event & 0xF0 {
            0xF0 => match event {
                0xF0 | 0xF7 => {
                    let len = read_var_int(&mut self.stream)? as usize;
                    let mut buf = Vec::with_capacity(1 + len);
                    buf.push(event);
                    let payload = read_exact_vec(&mut self.stream, len)?;
                    buf.extend_from_slice(&payload);
                    Some(buf)
                }
                0xFF => {
                    self.handle_meta(track_idx)?;
                    // Must NOT pass SMF Meta Events downstream (0xFF would mean MIDI Reset).
                    None
                }
                0xF1 | 0xF3 => Some(self.read_channel_or_common_payload(event, first, 1)?),
                0xF2 => Some(self.read_channel_or_common_payload(event, first, 2)?),
                _ => Some(self.read_channel_or_common_payload(event, first, 0)?),
            },
            0xC0 | 0xD0 => Some(self.read_channel_or_common_payload(event, first, 1)?),
            _ => Some(self.read_channel_or_common_payload(event, first, 2)?),
        };

        if let Some(data) = frame_data
            && let Some(sink) = out
        {
            let mut frame = VlcFrame::new(data);
            let pts = self.pts.get();
            frame.dts = pts;
            frame.pts = pts;
            sink.send(frame);
        }

        if event < 0xF8 {
            self.tracks[track_idx].running_event = event;
        }

        let end_pos = stream_tell(&mut self.stream)?;
        self.tracks[track_idx].offset = u32::try_from(end_pos - start)
            .map_err(|_| VlcError::Generic("track offset exceeded u32".to_owned()))?;
        Ok(())
    }

    fn read_channel_or_common_payload(
        &mut self,
        event: u8,
        first: u8,
        datalen: usize,
    ) -> VlcResult<Vec<u8>> {
        let mut buf = vec![0u8; 1 + datalen];
        buf[0] = event;

        if (first & 0x80) != 0 {
            if datalen > 0 {
                read_exact_or_err(&mut self.stream, &mut buf[1..])?;
            }
        } else {
            if datalen == 0 {
                return Err(VlcError::Generic("malformatted MIDI event".to_owned()));
            }
            buf[1] = first;
            if datalen > 1 {
                read_exact_or_err(&mut self.stream, &mut buf[2..])?;
            }
        }

        Ok(buf)
    }

    fn handle_meta(&mut self, track_idx: usize) -> VlcResult<SmfMetaEvent> {
        let mut type_buf = [0u8; 1];
        read_exact_or_err(&mut self.stream, &mut type_buf)?;
        let meta_type = type_buf[0];

        let length = read_var_int(&mut self.stream)? as usize;
        let payload = read_exact_vec(&mut self.stream, length)?;

        let parsed = match meta_type {
            0x00 => SmfMetaEvent::SequenceNumber,
            0x01 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                self.meta.set("comment", text.clone());
                SmfMetaEvent::Text(text)
            }
            0x02 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                self.meta.set("copyright", text.clone());
                SmfMetaEvent::Copyright(text)
            }
            0x03 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                self.meta.set("title", text.clone());
                SmfMetaEvent::TrackName(text)
            }
            0x04 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                self.meta.set("instrument", text.clone());
                SmfMetaEvent::InstrumentName(text)
            }
            0x05 => SmfMetaEvent::Lyric(payload),
            0x06 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                SmfMetaEvent::Marker(text)
            }
            0x07 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                SmfMetaEvent::CuePoint(text)
            }
            0x08 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                SmfMetaEvent::ProgramName(text)
            }
            0x09 => {
                let text = String::from_utf8_lossy(&payload).into_owned();
                SmfMetaEvent::MidiPortName(text)
            }
            0x2F => {
                let track = self.tracks[track_idx];
                let expected_end = track
                    .start
                    .checked_add(u64::from(track.length))
                    .ok_or_else(|| VlcError::Generic("track end overflow".to_owned()))?;
                let pos = stream_tell(&mut self.stream)?;
                if expected_end != pos {
                    return Err(VlcError::Generic("misplaced end of track".to_owned()));
                }
                SmfMetaEvent::EndOfTrack
            }
            0x51 => {
                if payload.len() != 3 {
                    return Err(VlcError::Generic(
                        "invalid SMF tempo meta event length".to_owned(),
                    ));
                }
                let uspqn = (u32::from(payload[0]) << 16)
                    | (u32::from(payload[1]) << 8)
                    | u32::from(payload[2]);
                let raw_tempo = 60 * 1_000_000 / if uspqn != 0 { uspqn } else { 1 };
                let tempo = raw_tempo.clamp(TEMPO_MIN, TEMPO_MAX);
                self.pts.change(self.ppqn * tempo, 60);
                SmfMetaEvent::Tempo {
                    us_per_quarter_note: uspqn,
                    bpm: tempo,
                }
            }
            0x54 => {
                let arr: [u8; 5] = payload.try_into().map_err(|_| {
                    VlcError::Generic("invalid SMPTE offset meta event length".to_owned())
                })?;
                SmfMetaEvent::SmpteOffset(arr)
            }
            0x58 => {
                let arr: [u8; 4] = payload.try_into().map_err(|_| {
                    VlcError::Generic("invalid time signature meta event length".to_owned())
                })?;
                SmfMetaEvent::TimeSignature(arr)
            }
            0x59 => SmfMetaEvent::KeySignature(payload),
            0x7F => SmfMetaEvent::Proprietary(payload),
            other => SmfMetaEvent::Unknown {
                event_type: other,
                data: payload,
            },
        };

        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn build_single_track_smf(ppqn: u16, track_payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"MThd\x00\x00\x00\x06");
        out.extend_from_slice(&0u16.to_be_bytes()); // Type 0
        out.extend_from_slice(&1u16.to_be_bytes()); // 1 track
        out.extend_from_slice(&ppqn.to_be_bytes());
        out.extend_from_slice(b"MTrk");
        out.extend_from_slice(&(track_payload.len() as u32).to_be_bytes());
        out.extend_from_slice(track_payload);
        out
    }

    #[test]
    fn test_read_var_int_values_and_errors() {
        let mut c1 = Cursor::new([0x00u8]);
        assert_eq!(read_var_int(&mut c1).unwrap(), 0);

        let mut c2 = Cursor::new([0x7Fu8]);
        assert_eq!(read_var_int(&mut c2).unwrap(), 0x7F);

        let mut c3 = Cursor::new([0x81u8, 0x00]);
        assert_eq!(read_var_int(&mut c3).unwrap(), 128);

        let mut c4 = Cursor::new([0xFFu8, 0xFF, 0xFF, 0x7F]);
        assert_eq!(read_var_int(&mut c4).unwrap(), 0x0FFF_FFFF);

        // 5-byte VLQ is rejected (max 4 bytes)
        let mut c_over = Cursor::new([0x81u8, 0x81, 0x81, 0x81, 0x00]);
        assert!(read_var_int(&mut c_over).is_err());

        // Truncated VLQ returns EOF
        let mut c_eof = Cursor::new([0x81u8]);
        assert_eq!(read_var_int(&mut c_eof), Err(VlcError::Eof));
    }

    #[test]
    fn test_smf_demux_tempo_running_status_and_ticks() {
        // PPQN = 480, default 120 BPM => 500ms per 480 pulses.
        // Event 0 @ pulse 0: Meta TrackName "Lead", NoteOn ch0 0x90 0x3C 0x64
        // Event 1 @ delta 480 (500ms): running status 0x3C 0x00 (NoteOff velocity 0)
        // Event 2 @ delta 0: Meta EndOfTrack (0xFF 0x2F 0x00)
        let track: &[u8] = &[
            0x00, 0xFF, 0x03, 0x04, b'L', b'e', b'a', b'd', // TrackName
            0x00, 0x90, 0x3C, 0x64, // Note On
            0x83, 0x60, 0x3C, 0x00, // delta 480 (0x83 0x60) + running status
            0x00, 0xFF, 0x2F, 0x00, // End of track
        ];
        let smf = build_single_track_smf(480, track);
        let mut demux = SmfDemuxer::open(Cursor::new(smf), true).unwrap();

        assert_eq!(demux.format(), SmfFormat::Type0);
        assert_eq!(demux.ppqn(), 480);
        assert_eq!(demux.meta().get("title"), Some("Lead"));
        assert_eq!(demux.duration(), VLC_TICK_0 + vlc_tick_from_ms(500));
        assert_eq!(demux.es_format().codec, VLC_CODEC_MIDI);

        let mut sink = VecEsOut::default();
        loop {
            match demux.demux(&mut sink).unwrap() {
                SmfDemuxStatus::Success => {}
                SmfDemuxStatus::Eof => break,
            }
        }

        // Expect 0x90 NoteOn at VLC_TICK_0 and running-status 0x90 NoteOff at +500ms,
        // plus 51 MIDI Tick (0xF9) pings (0ms..=500ms every 10ms).
        let note_events: Vec<&VlcFrame> = sink
            .frames
            .iter()
            .filter(|f| f.data != [SMF_MIDI_TICK_BYTE])
            .collect();
        assert_eq!(note_events.len(), 2);
        assert_eq!(note_events[0].data, vec![0x90, 0x3C, 0x64]);
        assert_eq!(note_events[0].pts, VLC_TICK_0);
        assert_eq!(note_events[1].data, vec![0x90, 0x3C, 0x00]);
        assert_eq!(note_events[1].pts, VLC_TICK_0 + vlc_tick_from_ms(500));

        let tick_events = sink
            .frames
            .iter()
            .filter(|f| f.data == [SMF_MIDI_TICK_BYTE])
            .count();
        assert_eq!(tick_events, 51);
        assert_eq!(sink.pcrs.len(), 51);
    }

    #[test]
    fn test_riff_rmid_wrapper_and_seek() {
        // 60 BPM tempo (1_000_000 us/qn) -> 480 pulses = 1000ms.
        let track: &[u8] = &[
            0x00, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40, // 1,000,000 us/qn = 60 BPM
            0x00, 0xC0, 0x05, // Program Change (1 data byte)
            0x83, 0x60, 0x90, 0x40, 0x7F, // delta 480 -> Note On at 1000ms
            0x00, 0xFF, 0x2F, 0x00, // End of track
        ];
        let smf = build_single_track_smf(480, track);

        // Wrap inside a RIFF/RMID container with an extra dummy chunk before "data".
        let mut rmid = Vec::new();
        let riff_payload_len = 4 + (8 + 2) + (8 + smf.len() as u32);
        rmid.extend_from_slice(b"RIFF");
        rmid.extend_from_slice(&riff_payload_len.to_le_bytes());
        rmid.extend_from_slice(b"RMID");
        rmid.extend_from_slice(b"INFO");
        rmid.extend_from_slice(&2u32.to_le_bytes());
        rmid.extend_from_slice(b"ok");
        rmid.extend_from_slice(b"data");
        rmid.extend_from_slice(&(smf.len() as u32).to_le_bytes());
        rmid.extend_from_slice(&smf);

        let mut demux = SmfDemuxer::open(Cursor::new(rmid), true).unwrap();
        assert_eq!(demux.duration(), VLC_TICK_0 + vlc_tick_from_sec(1));

        // Seek to 500ms, verify position & tick alignment, then rewind to 0.
        demux.seek(VLC_TICK_0 + vlc_tick_from_ms(500)).unwrap();
        assert_eq!(demux.current_pts(), VLC_TICK_0 + vlc_tick_from_sec(1));
        assert_eq!(
            demux.control(SmfControl::GetLength).unwrap(),
            SmfControlValue::Tick(VLC_TICK_0 + vlc_tick_from_sec(1))
        );

        demux.control(SmfControl::SetTime(VLC_TICK_0)).unwrap();
        assert_eq!(demux.current_tick(), VLC_TICK_0);
        assert_eq!(demux.current_pulse(), 0);
    }

    #[test]
    fn test_rejects_invalid_headers_and_smpte() {
        // Unsupported SMF type 2
        let mut type2 = build_single_track_smf(480, &[0x00, 0xFF, 0x2F, 0x00]);
        type2[9] = 2;
        assert!(SmfDemuxer::open(Cursor::new(type2), true).is_err());

        // SMPTE timing bit (0x8000)
        let smpte = build_single_track_smf(0xE728, &[0x00, 0xFF, 0x2F, 0x00]);
        assert!(SmfDemuxer::open(Cursor::new(smpte), true).is_err());

        // First event using running status without prior status byte
        let bad_running = build_single_track_smf(480, &[0x00, 0x3C, 0x64, 0x00, 0xFF, 0x2F, 0x00]);
        let mut demux = SmfDemuxer::open(Cursor::new(bad_running), false).unwrap();
        let mut sink = VecEsOut::default();
        // First demux emits the 0ms tick, second demux parses the malformed running status event.
        assert_eq!(demux.demux(&mut sink).unwrap(), SmfDemuxStatus::Success);
        assert!(demux.demux(&mut sink).is_err());
    }
}
