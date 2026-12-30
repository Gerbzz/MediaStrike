//! Pure-Rust port of `videolan/vlc` `modules/demux/gme.c` (Game Music Emu demuxer).
//!
//! Upstream source: `modules/demux/gme.c`
//! Copyright © 2010 Rémi Denis-Courmont
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!          GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin()` in `modules/demux/gme.c`.
pub const GME_MODULE_SHORTNAME: &str = "GME";
pub const GME_MODULE_DESCRIPTION: &str = "Game Music Emu";
pub const GME_MODULE_CAPABILITY: &str = "demux";
pub const GME_MODULE_SCORE: i32 = 10;

/// Configuration option key and description for fadeout playback limit (`gme >= 0.6.3`).
pub const GME_CFG_PLAYBACK_LIMIT: &str = "gme-playback-limit";
pub const GME_PLAYBACK_LIMIT_TEXT: &str =
    "Automatically use track length metadata as the fadeout time";

/// Fixed output sample rate in Hz (`#define RATE 48000`).
pub const GME_RATE: u32 = 48_000;

/// Samples per channel per demux block (`#define SAMPLES (RATE / 10)`).
pub const GME_SAMPLES: usize = (GME_RATE / 10) as usize;

/// Maximum stream size accepted by libgme (`LONG_MAX` portable bound).
pub const GME_MAX_STREAM_SIZE: u64 = i32::MAX as u64;

/// VLC `INPUT_UPDATE_TITLE` flag bit.
pub const INPUT_UPDATE_TITLE: u32 = 0x0002;

/// Native-endian signed 16-bit PCM fourcc (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// Recognized Game Music Emu container formats (`gme_identify_header` / `gme_identify_extension`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GmeFormat {
    Ay,
    Gbs,
    Gym,
    Hes,
    Kss,
    Nsf,
    Nsfe,
    Sap,
    Spc,
    Vgm,
    Vgz,
}

impl GmeFormat {
    /// Returns the upstream `gme_identify_header` type/extension string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ay => "AY",
            Self::Gbs => "GBS",
            Self::Gym => "GYM",
            Self::Hes => "HES",
            Self::Kss => "KSS",
            Self::Nsf => "NSF",
            Self::Nsfe => "NSFE",
            Self::Sap => "SAP",
            Self::Spc => "SPC",
            Self::Vgm => "VGM",
            Self::Vgz => "VGZ",
        }
    }

    /// Resolves a format string (case-insensitive) as `gme_identify_extension` does.
    pub fn from_extension(ext: &str) -> Option<Self> {
        if ext.eq_ignore_ascii_case("AY") {
            Some(Self::Ay)
        } else if ext.eq_ignore_ascii_case("GBS") {
            Some(Self::Gbs)
        } else if ext.eq_ignore_ascii_case("GYM") {
            Some(Self::Gym)
        } else if ext.eq_ignore_ascii_case("HES") {
            Some(Self::Hes)
        } else if ext.eq_ignore_ascii_case("KSS") {
            Some(Self::Kss)
        } else if ext.eq_ignore_ascii_case("NSF") {
            Some(Self::Nsf)
        } else if ext.eq_ignore_ascii_case("NSFE") {
            Some(Self::Nsfe)
        } else if ext.eq_ignore_ascii_case("SAP") {
            Some(Self::Sap)
        } else if ext.eq_ignore_ascii_case("SPC") {
            Some(Self::Spc)
        } else if ext.eq_ignore_ascii_case("VGM") {
            Some(Self::Vgm)
        } else if ext.eq_ignore_ascii_case("VGZ") {
            Some(Self::Vgz)
        } else {
            None
        }
    }
}

/// Identifies a GME format from the first 4+ bytes of a stream (`gme_identify_header`).
///
/// Mirrors libgme's magic header detection used in `Open()`.
pub fn identify_gme_header(peek: &[u8]) -> Option<GmeFormat> {
    if peek.len() < 4 {
        return None;
    }
    match &peek[..4] {
        b"ZXAY" => Some(GmeFormat::Ay),
        b"GYMX" => Some(GmeFormat::Gym),
        b"HESM" => Some(GmeFormat::Hes),
        b"KSCC" | b"KSSX" => Some(GmeFormat::Kss),
        b"NESM" => Some(GmeFormat::Nsf),
        b"NSFE" => Some(GmeFormat::Nsfe),
        b"SNES" => Some(GmeFormat::Spc),
        b"Vgm " => Some(GmeFormat::Vgm),
        _ if peek[..3] == *b"GBS" => Some(GmeFormat::Gbs),
        _ if peek[..3] == *b"SAP" && (peek[3] == b'\r' || peek[3] == b'\n') => Some(GmeFormat::Sap),
        _ if peek[0] == 0x1f && peek[1] == 0x8b => Some(GmeFormat::Vgz),
        _ => None,
    }
}

/// Module configuration passed to [`GmeDemuxer::open`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GmeConfig {
    /// Mirrors `"gme-playback-limit"` boolean variable.
    pub playback_limit: bool,
}

/// Audio elementary stream format initialized in `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GmeAudioFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub channels: u16,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub bitrate: u32,
}

impl Default for GmeAudioFormat {
    fn default() -> Self {
        Self::gme_default()
    }
}

impl GmeAudioFormat {
    /// Constructs the fixed 48 kHz stereo S16N format used by `modules/demux/gme.c`.
    pub const fn gme_default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_S16N,
            rate: GME_RATE,
            bytes_per_frame: 4,
            frame_length: 4,
            channels: 2,
            block_align: 4,
            bits_per_sample: 16,
            bitrate: GME_RATE * 4,
        }
    }
}

/// VLC `date_t` sample-accurate PTS accumulator (`date_Init`, `date_Set`, `date_Get`, `date_Increment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GmeDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl GmeDate {
    /// Initializes a `GmeDate` clock (`date_Init`).
    pub const fn init(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Resets the current timestamp (`date_Set`).
    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the clock by `nb_samples` (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let total = (nb_samples as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(self.divider_den as u128)
            .saturating_add(self.remainder as u128);
        let num = self.divider_num as u128;
        let delta = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// Raw track metadata returned by `gme_track_info`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GmeRawTrackInfo {
    /// Track length in milliseconds (`-1` if unknown).
    pub length_ms: i32,
    /// Song title string.
    pub song: String,
}

/// VLC `input_title_t` representation built per GME track.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GmeTitle {
    pub length: VlcTick,
    pub name: Option<String>,
}

/// Demux step result matching `VLC_DEMUXER_SUCCESS` and `VLC_DEMUXER_EOF`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Stream abstraction mirroring `stream_t` operations used by `gme.c`.
pub trait GmeStream {
    /// Equivalent to `vlc_stream_GetSize`. Returns `None` if size is unavailable.
    fn size(&self) -> VlcResult<u64>;

    /// Equivalent to `vlc_stream_Peek`. Copies up to `buf.len()` bytes without consuming.
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Equivalent to `vlc_stream_Read`. Reads up to `buf.len()` bytes, returning bytes read.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Stream pause capability for `demux_vaControlHelper`.
    fn can_pause(&self) -> bool {
        true
    }

    /// Stream pace control capability for `demux_vaControlHelper`.
    fn can_control_pace(&self) -> bool {
        true
    }

    /// Default PTS delay in ticks (`demux_vaControlHelper`).
    fn pts_delay(&self) -> VlcTick {
        vlc_tick_from_ms(300)
    }
}

/// Simple in-memory `GmeStream` implementation.
#[derive(Debug, Clone)]
pub struct SliceStream<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SliceStream<'a> {
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
}

impl GmeStream for SliceStream<'_> {
    fn size(&self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }

    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        Ok(n)
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let n = self.peek(buf)?;
        self.pos += n;
        Ok(n)
    }
}

/// Elementary stream output sink mirroring `es_out_Add`, `es_out_SetPCR`, and `es_out_Send`.
pub trait GmeEsOut {
    type EsId: Copy;

    fn add_es(&mut self, fmt: &GmeAudioFormat) -> Option<Self::EsId>;
    fn set_pcr(&mut self, pts: VlcTick);
    fn send(&mut self, es: Self::EsId, frame: VlcFrame);
}

/// Safe `ReaderStream` callback matching `gme.c`: fails with `"short read"` if fewer
/// than `buf.len()` bytes can be read from `stream`.
pub fn reader_stream<S: GmeStream + ?Sized>(stream: &mut S, buf: &mut [u8]) -> Result<(), String> {
    let mut offset = 0usize;
    while offset < buf.len() {
        let n = stream
            .read(&mut buf[offset..])
            .map_err(|_| String::from("short read"))?;
        if n == 0 {
            return Err(String::from("short read"));
        }
        offset += n;
    }
    Ok(())
}

/// Abstraction over a `Music_Emu` instance (`<gme/gme.h>`).
pub trait GmeEmu {
    fn set_autoload_playback_limit(&mut self, enabled: bool);
    fn load_custom(&mut self, stream: &mut dyn GmeStream, total_size: u64) -> Result<(), String>;
    fn start_track(&mut self, track_id: u32) -> Result<(), String>;
    fn track_count(&self) -> u32;
    fn track_info(&self, track_id: u32) -> Result<GmeRawTrackInfo, String>;
    fn track_ended(&self) -> bool;
    /// Renders `samples.len()` interleaved `i16` samples (`2 * SAMPLES` for stereo).
    fn play(&mut self, samples: &mut [i16]) -> Result<(), String>;
    fn tell_ms(&self) -> i32;
    fn seek_ms(&mut self, ms: i32) -> Result<(), String>;
}

/// Factory trait mirroring `gme_new_emu(gme_identify_extension(type), RATE)`.
pub trait GmeEmuFactory {
    type Emu: GmeEmu;

    fn create_emu(&mut self, format: GmeFormat, sample_rate: u32) -> Option<Self::Emu>;
}

/// Demux control queries handled by `Control()` in `modules/demux/gme.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetTitleInfo,
    SetTitle(i32),
    TestAndClearFlags(u32),
    GetTitle,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

/// Typed control responses returned by [`GmeDemuxer::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxResponse {
    Ack,
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    TitleInfo {
        titles: Vec<GmeTitle>,
        title_offset: i32,
        chapter_offset: i32,
    },
    Flags(u32),
    Title(i32),
}

/// Stateful pure-Rust equivalent of `demux_sys_t` + `demux_t` callbacks in `modules/demux/gme.c`.
#[derive(Debug)]
pub struct GmeDemuxer<E: GmeEmu, EsId: Copy> {
    emu: E,
    track_id: u32,
    es: EsId,
    pts: GmeDate,
    titles: Vec<GmeTitle>,
    title_changed: bool,
    paused: bool,
}

impl<E: GmeEmu, EsId: Copy> GmeDemuxer<E, EsId> {
    /// Opens and initializes a GME demuxer (`Open()` in `modules/demux/gme.c`).
    pub fn open<S, O, F>(
        stream: &mut S,
        out: &mut O,
        factory: &mut F,
        config: GmeConfig,
    ) -> VlcResult<Self>
    where
        S: GmeStream,
        O: GmeEsOut<EsId = EsId>,
        F: GmeEmuFactory<Emu = E>,
    {
        let size = stream
            .size()
            .map_err(|_| VlcError::Generic("unable to query stream size".into()))?;
        if size > GME_MAX_STREAM_SIZE {
            return Err(VlcError::Generic("stream too big for GME".into()));
        }

        let mut peek_buf = [0u8; 4];
        let peeked = stream
            .peek(&mut peek_buf)
            .map_err(|_| VlcError::Generic("stream peek failed".into()))?;
        if peeked < 4 {
            return Err(VlcError::Generic("stream shorter than 4 bytes".into()));
        }

        let format = identify_gme_header(&peek_buf)
            .ok_or_else(|| VlcError::Generic("unrecognized GME header".into()))?;

        let mut emu = factory
            .create_emu(format, GME_RATE)
            .ok_or(VlcError::NoMem)?;

        emu.set_autoload_playback_limit(config.playback_limit);

        if let Err(err) = emu.load_custom(stream, size) {
            return Err(VlcError::Unsupported(err));
        }

        let track_id = 0u32;
        if let Err(err) = emu.start_track(track_id) {
            return Err(VlcError::Generic(err));
        }

        let fmt = GmeAudioFormat::gme_default();
        let es = out.add_es(&fmt).ok_or(VlcError::NoMem)?;

        let mut pts = GmeDate::init(GME_RATE, 1);
        pts.set(VLC_TICK_0);

        let track_count = emu.track_count();
        let mut titles = Vec::with_capacity(track_count as usize);
        for i in 0..track_count {
            let mut title = GmeTitle::default();
            if let Ok(info) = emu.track_info(i) {
                if info.length_ms != -1 {
                    title.length = vlc_tick_from_ms(info.length_ms as i64);
                }
                if !info.song.is_empty() {
                    title.name = Some(info.song);
                }
            }
            titles.push(title);
        }

        Ok(Self {
            emu,
            track_id,
            es,
            pts,
            titles,
            title_changed: false,
            paused: false,
        })
    }

    /// Demuxes a single 100 ms stereo PCM block (`Demux()` in `modules/demux/gme.c`).
    pub fn demux<O: GmeEsOut<EsId = EsId>>(&mut self, out: &mut O) -> DemuxStatus {
        if self.emu.track_ended() {
            self.track_id = self.track_id.saturating_add(1);
            if self.track_id >= self.emu.track_count() {
                return DemuxStatus::Eof;
            }
            self.title_changed = true;
            if self.emu.start_track(self.track_id).is_err() {
                return DemuxStatus::Eof;
            }
        }

        let mut pcm = vec![0i16; 2 * GME_SAMPLES];
        if self.emu.play(&mut pcm).is_err() {
            return DemuxStatus::Eof;
        }

        let mut bytes = Vec::with_capacity(pcm.len() * 2);
        for sample in pcm {
            bytes.extend_from_slice(&sample.to_ne_bytes());
        }

        let pts = self.pts.get();
        let mut frame = VlcFrame::new(bytes);
        frame.pts = pts;
        frame.dts = pts;
        frame.nb_samples = GME_SAMPLES as u32;

        out.set_pcr(pts);
        out.send(self.es, frame);
        self.pts.increment(GME_SAMPLES as u32);
        DemuxStatus::Success
    }

    /// Handles demuxer control queries (`Control()` in `modules/demux/gme.c`).
    pub fn control<S: GmeStream>(
        &mut self,
        stream: &S,
        query: DemuxQuery,
    ) -> VlcResult<DemuxResponse> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxResponse::Bool(true)),

            DemuxQuery::GetPosition => {
                let idx = self.track_id as usize;
                let pos = match self.titles.get(idx) {
                    Some(title) if title.length != 0 => {
                        let offset_ms = self.emu.tell_ms() as f64;
                        let length_ms = (title.length / 1000) as f64;
                        offset_ms / length_ms
                    }
                    _ => 0.0,
                };
                Ok(DemuxResponse::Position(pos))
            }

            DemuxQuery::SetPosition(pos) => {
                let idx = self.track_id as usize;
                let Some(title) = self.titles.get(idx) else {
                    return Err(VlcError::Generic("invalid track index".into()));
                };
                if title.length == 0 {
                    return Err(VlcError::Generic("track length unknown".into()));
                }
                let seek_f64 = (ms_from_vlc_tick(title.length) as f64) * pos;
                if !seek_f64.is_finite() || seek_f64 < 0.0 || seek_f64 > i32::MAX as f64 {
                    return Err(VlcError::Generic("seek position out of range".into()));
                }
                self.emu
                    .seek_ms(seek_f64 as i32)
                    .map_err(VlcError::Generic)?;
                Ok(DemuxResponse::Ack)
            }

            DemuxQuery::GetLength => {
                let idx = self.track_id as usize;
                let Some(title) = self.titles.get(idx) else {
                    return Err(VlcError::Generic("invalid track index".into()));
                };
                if title.length == 0 {
                    return Err(VlcError::Generic("track length unknown".into()));
                }
                Ok(DemuxResponse::Tick(title.length))
            }

            DemuxQuery::GetTime => {
                let ms = self.emu.tell_ms() as i64;
                Ok(DemuxResponse::Tick(vlc_tick_from_ms(ms)))
            }

            DemuxQuery::SetTime(time) => {
                let ms = ms_from_vlc_tick(time);
                if ms < 0 || ms > i32::MAX as i64 {
                    return Err(VlcError::Generic("seek time out of range".into()));
                }
                self.emu
                    .seek_ms(ms as i32)
                    .map_err(VlcError::Generic)?;
                Ok(DemuxResponse::Ack)
            }

            DemuxQuery::GetTitleInfo => Ok(DemuxResponse::TitleInfo {
                titles: self.titles.clone(),
                title_offset: 0,
                chapter_offset: 0,
            }),

            DemuxQuery::SetTitle(track_id) => {
                if track_id < 0 || (track_id as u32) >= self.emu.track_count() {
                    return Err(VlcError::Generic("track index out of range".into()));
                }
                let id = track_id as u32;
                self.emu.start_track(id).map_err(VlcError::Generic)?;
                self.title_changed = true;
                self.track_id = id;
                Ok(DemuxResponse::Ack)
            }

            DemuxQuery::TestAndClearFlags(flags) => {
                let out_flags = if (flags & INPUT_UPDATE_TITLE) != 0 && self.title_changed {
                    self.title_changed = false;
                    INPUT_UPDATE_TITLE
                } else {
                    0
                };
                Ok(DemuxResponse::Flags(out_flags))
            }

            DemuxQuery::GetTitle => Ok(DemuxResponse::Title(self.track_id as i32)),

            DemuxQuery::CanPause => Ok(DemuxResponse::Bool(stream.can_pause())),
            DemuxQuery::SetPauseState(paused) => {
                self.paused = paused;
                Ok(DemuxResponse::Ack)
            }
            DemuxQuery::CanControlPace => Ok(DemuxResponse::Bool(stream.can_control_pace())),
            DemuxQuery::GetPtsDelay => Ok(DemuxResponse::Tick(stream.pts_delay())),
        }
    }

    /// Returns the active track index.
    pub const fn track_id(&self) -> u32 {
        self.track_id
    }

    /// Returns the parsed track title list.
    pub fn titles(&self) -> &[GmeTitle] {
        &self.titles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockEmu {
        tracks: Vec<GmeRawTrackInfo>,
        current_track: u32,
        pos_ms: i32,
        frames_left_in_track: u32,
        playback_limit: bool,
        loaded_len: usize,
    }

    impl MockEmu {
        fn new(tracks: Vec<GmeRawTrackInfo>, frames_per_track: u32) -> Self {
            Self {
                tracks,
                current_track: 0,
                pos_ms: 0,
                frames_left_in_track: frames_per_track,
                playback_limit: false,
                loaded_len: 0,
            }
        }
    }

    impl GmeEmu for MockEmu {
        fn set_autoload_playback_limit(&mut self, enabled: bool) {
            self.playback_limit = enabled;
        }

        fn load_custom(&mut self, stream: &mut dyn GmeStream, total_size: u64) -> Result<(), String> {
            let mut buf = vec![0u8; total_size as usize];
            reader_stream(stream, &mut buf)?;
            self.loaded_len = buf.len();
            Ok(())
        }

        fn start_track(&mut self, track_id: u32) -> Result<(), String> {
            if track_id as usize >= self.tracks.len() {
                return Err("bad track".into());
            }
            self.current_track = track_id;
            self.pos_ms = 0;
            self.frames_left_in_track = 1;
            Ok(())
        }

        fn track_count(&self) -> u32 {
            self.tracks.len() as u32
        }

        fn track_info(&self, track_id: u32) -> Result<GmeRawTrackInfo, String> {
            self.tracks
                .get(track_id as usize)
                .cloned()
                .ok_or_else(|| "bad track".into())
        }

        fn track_ended(&self) -> bool {
            self.frames_left_in_track == 0
        }

        fn play(&mut self, samples: &mut [i16]) -> Result<(), String> {
            for (i, s) in samples.iter_mut().enumerate() {
                *s = ((i + self.current_track as usize) & 0x7fff) as i16;
            }
            self.pos_ms += 100;
            self.frames_left_in_track = self.frames_left_in_track.saturating_sub(1);
            Ok(())
        }

        fn tell_ms(&self) -> i32 {
            self.pos_ms
        }

        fn seek_ms(&mut self, ms: i32) -> Result<(), String> {
            self.pos_ms = ms;
            Ok(())
        }
    }

    struct MockFactory {
        tracks: Vec<GmeRawTrackInfo>,
    }

    impl GmeEmuFactory for MockFactory {
        type Emu = MockEmu;

        fn create_emu(&mut self, _format: GmeFormat, sample_rate: u32) -> Option<Self::Emu> {
            assert_eq!(sample_rate, GME_RATE);
            Some(MockEmu::new(self.tracks.clone(), 1))
        }
    }

    #[derive(Default)]
    struct MockEsOut {
        formats: Vec<GmeAudioFormat>,
        pcrs: Vec<VlcTick>,
        frames: Vec<(u32, VlcFrame)>,
    }

    impl GmeEsOut for MockEsOut {
        type EsId = u32;

        fn add_es(&mut self, fmt: &GmeAudioFormat) -> Option<Self::EsId> {
            self.formats.push(*fmt);
            Some(1)
        }

        fn set_pcr(&mut self, pts: VlcTick) {
            self.pcrs.push(pts);
        }

        fn send(&mut self, es: Self::EsId, frame: VlcFrame) {
            self.frames.push((es, frame));
        }
    }

    #[test]
    fn test_identify_header_and_extensions() {
        assert_eq!(identify_gme_header(b"Vgm \x00\x00"), Some(GmeFormat::Vgm));
        assert_eq!(identify_gme_header(b"SNES-SPC700"), Some(GmeFormat::Spc));
        assert_eq!(identify_gme_header(b"NESM\x1a"), Some(GmeFormat::Nsf));
        assert_eq!(identify_gme_header(b"NSFE"), Some(GmeFormat::Nsfe));
        assert_eq!(identify_gme_header(b"GBS\x01"), Some(GmeFormat::Gbs));
        assert_eq!(identify_gme_header(b"SAP\r"), Some(GmeFormat::Sap));
        assert_eq!(identify_gme_header(b"\x1f\x8b\x08\x00"), Some(GmeFormat::Vgz));
        assert_eq!(identify_gme_header(b"Vgm"), None);
        assert_eq!(identify_gme_header(b"RIFF"), None);
        assert_eq!(GmeFormat::from_extension("spc"), Some(GmeFormat::Spc));
        assert_eq!(GmeFormat::Vgm.as_str(), "VGM");
    }

    #[test]
    fn test_date_clock_increment() {
        let mut date = GmeDate::init(GME_RATE, 1);
        date.set(VLC_TICK_0);
        assert_eq!(date.get(), VLC_TICK_0);

        let next = date.increment(GME_SAMPLES as u32);
        assert_eq!(next, VLC_TICK_0 + vlc_tick_from_ms(100));
        let next2 = date.increment(GME_SAMPLES as u32);
        assert_eq!(next2, VLC_TICK_0 + vlc_tick_from_ms(200));
    }

    #[test]
    fn test_open_demux_and_track_transition() {
        let data = b"Vgm \x00\x00\x00\x00";
        let mut stream = SliceStream::new(data);
        let mut out = MockEsOut::default();
        let mut factory = MockFactory {
            tracks: vec![
                GmeRawTrackInfo {
                    length_ms: 2_000,
                    song: "Stage 1".into(),
                },
                GmeRawTrackInfo {
                    length_ms: -1,
                    song: String::new(),
                },
            ],
        };

        let mut demuxer =
            GmeDemuxer::open(&mut stream, &mut out, &mut factory, GmeConfig { playback_limit: true })
                .expect("open should succeed");

        assert_eq!(out.formats.len(), 1);
        assert_eq!(out.formats[0], GmeAudioFormat::gme_default());
        assert_eq!(demuxer.titles().len(), 2);
        assert_eq!(demuxer.titles()[0].length, vlc_tick_from_ms(2_000));
        assert_eq!(demuxer.titles()[0].name.as_deref(), Some("Stage 1"));
        assert_eq!(demuxer.titles()[1].length, 0);
        assert_eq!(demuxer.titles()[1].name, None);

        // Track 0 frame
        assert_eq!(demuxer.demux(&mut out), DemuxStatus::Success);
        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].1.data.len(), 2 * 2 * GME_SAMPLES);
        assert_eq!(out.frames[0].1.pts, VLC_TICK_0);

        // Track 0 ended -> transitions to track 1 and sets INPUT_UPDATE_TITLE
        assert_eq!(demuxer.demux(&mut out), DemuxStatus::Success);
        assert_eq!(demuxer.track_id(), 1);
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::TestAndClearFlags(INPUT_UPDATE_TITLE)),
            Ok(DemuxResponse::Flags(INPUT_UPDATE_TITLE))
        );
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::TestAndClearFlags(INPUT_UPDATE_TITLE)),
            Ok(DemuxResponse::Flags(0))
        );

        // Track 1 ended -> EOF
        assert_eq!(demuxer.demux(&mut out), DemuxStatus::Eof);
    }

    #[test]
    fn test_control_seek_and_title_queries() {
        let data = b"SNES-SPC700";
        let mut stream = SliceStream::new(data);
        let mut out = MockEsOut::default();
        let mut factory = MockFactory {
            tracks: vec![
                GmeRawTrackInfo {
                    length_ms: 4_000,
                    song: "Intro".into(),
                },
                GmeRawTrackInfo {
                    length_ms: 0,
                    song: "Loop".into(),
                },
            ],
        };

        let mut demuxer =
            GmeDemuxer::open(&mut stream, &mut out, &mut factory, GmeConfig::default()).unwrap();

        assert_eq!(
            demuxer.control(&stream, DemuxQuery::CanSeek),
            Ok(DemuxResponse::Bool(true))
        );
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::GetLength),
            Ok(DemuxResponse::Tick(vlc_tick_from_ms(4_000)))
        );
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::SetPosition(0.25)),
            Ok(DemuxResponse::Ack)
        );
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::GetTime),
            Ok(DemuxResponse::Tick(vlc_tick_from_ms(1_000)))
        );
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::GetPosition),
            Ok(DemuxResponse::Position(0.25))
        );
        assert!(demuxer
            .control(&stream, DemuxQuery::SetTime(vlc_tick_from_ms(i32::MAX as i64 + 1)))
            .is_err());

        assert_eq!(
            demuxer.control(&stream, DemuxQuery::SetTitle(1)),
            Ok(DemuxResponse::Ack)
        );
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::GetTitle),
            Ok(DemuxResponse::Title(1))
        );
        // Track 1 has length == 0, so GetLength errors and GetPosition returns 0.0
        assert!(demuxer.control(&stream, DemuxQuery::GetLength).is_err());
        assert_eq!(
            demuxer.control(&stream, DemuxQuery::GetPosition),
            Ok(DemuxResponse::Position(0.0))
        );
    }

    #[test]
    fn test_open_rejects_invalid_and_oversized_streams() {
        struct BadSizeStream;
        impl GmeStream for BadSizeStream {
            fn size(&self) -> VlcResult<u64> {
                Ok(GME_MAX_STREAM_SIZE + 1)
            }
            fn peek(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
                Ok(0)
            }
            fn read(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
                Ok(0)
            }
        }

        let mut out = MockEsOut::default();
        let mut factory = MockFactory { tracks: vec![] };

        let mut big = BadSizeStream;
        assert!(GmeDemuxer::open(&mut big, &mut out, &mut factory, GmeConfig::default()).is_err());

        let mut short = SliceStream::new(b"Vgm");
        assert!(GmeDemuxer::open(&mut short, &mut out, &mut factory, GmeConfig::default()).is_err());

        let mut unknown = SliceStream::new(b"RIFF1234");
        assert!(
            GmeDemuxer::open(&mut unknown, &mut out, &mut factory, GmeConfig::default()).is_err()
        );

        let mut exact = SliceStream::new(b"AB");
        let mut buf = [0u8; 4];
        assert_eq!(
            reader_stream(&mut exact, &mut buf),
            Err(String::from("short read"))
        );
    }
}
