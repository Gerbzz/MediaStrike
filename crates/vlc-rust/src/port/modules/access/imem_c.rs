//! Pure-Rust port of `videolan/vlc` `modules/access/imem.c`.
//!
//! Upstream provenance:
//! - File: `modules/access/imem.c` (Memory input for VLC)
//! - Copyright (C) 2009-2010 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides both an `access` stream mode (`cat=4` / `ImemCategory::Data`) and an
//! `access_demux` mode (`Audio`, `Video`, `Subtitle`) driven by user-supplied
//! `get` and `release` memory-buffer callbacks, MRL option parsing, ES format
//! construction, PCR/timestamp scheduling, and stream/demux control queries.

use std::fmt;

use crate::prelude::*;

/// Default PTS delay in VLC ticks (300 ms, matching `DEFAULT_PTS_DELAY`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Module metadata constants matching the upstream `vlc_module_begin()` block.
pub const MODULE_SHORTNAME: &str = "Memory input";
pub const MODULE_DESCRIPTION: &str = "Memory input";
pub const MODULE_SHORTCUT: &str = "imem";
pub const DEMUX_CAPABILITY_PRIORITY: i32 = 1;
pub const ACCESS_CAPABILITY_PRIORITY: i32 = 0;

/// Option names exposed by `imem.c`.
pub const OPT_GET: &str = "imem-get";
pub const OPT_RELEASE: &str = "imem-release";
pub const OPT_COOKIE: &str = "imem-cookie";
pub const OPT_DATA: &str = "imem-data";
pub const OPT_ID: &str = "imem-id";
pub const OPT_GROUP: &str = "imem-group";
pub const OPT_CAT: &str = "imem-cat";
pub const OPT_CODEC: &str = "imem-codec";
pub const OPT_LANGUAGE: &str = "imem-language";
pub const OPT_SAMPLERATE: &str = "imem-samplerate";
pub const OPT_CHANNELS: &str = "imem-channels";
pub const OPT_WIDTH: &str = "imem-width";
pub const OPT_HEIGHT: &str = "imem-height";
pub const OPT_DAR: &str = "imem-dar";
pub const OPT_FPS: &str = "imem-fps";
pub const OPT_SIZE: &str = "imem-size";

/// Category integer values from `cat_values[]` in `imem.c`.
pub const CAT_VALUES: [i32; 5] = [0, 1, 2, 3, 4];

/// Category labels from `cat_texts[]` in `imem.c`.
pub const CAT_TEXTS: [&str; 5] = ["Unknown", "Audio", "Video", "Subtitle", "Data"];

/// Elementary stream category selector (`imem-cat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum ImemCategory {
    #[default]
    Unknown = 0,
    Audio = 1,
    Video = 2,
    Subtitle = 3,
    Data = 4,
}

impl ImemCategory {
    /// Converts a raw integer `imem-cat` value into [`ImemCategory`].
    pub const fn from_i32(value: i32) -> Self {
        match value {
            1 => Self::Audio,
            2 => Self::Video,
            3 => Self::Subtitle,
            4 => Self::Data,
            _ => Self::Unknown,
        }
    }

    /// Maps `imem-cat` to [`EsCategory`] following `GetCategory()` in `imem.c`.
    ///
    /// Note that `cat == 4` (`Data`) maps to `EsCategory::Unknown` in `GetCategory()`
    /// so that `OpenDemux` rejects it while `OpenAccess` accepts `cat == 4`.
    pub const fn to_demux_es_category(self) -> EsCategory {
        match self {
            Self::Audio => EsCategory::Audio,
            Self::Video => EsCategory::Video,
            Self::Subtitle => EsCategory::Spu,
            Self::Data | Self::Unknown => EsCategory::Unknown,
        }
    }
}

/// Configuration variables matching all `add_string` / `add_integer` declarations in `imem.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImemConfig {
    pub cookie: Option<String>,
    pub id: i32,
    pub group: i32,
    pub cat: i32,
    pub codec: Option<String>,
    pub language: Option<String>,
    pub samplerate: u32,
    pub channels: u32,
    pub width: u32,
    pub height: u32,
    pub dar: Option<String>,
    pub fps: Option<String>,
    pub size: u64,
}

impl Default for ImemConfig {
    fn default() -> Self {
        Self {
            cookie: None,
            id: -1,
            group: 0,
            cat: 0,
            codec: None,
            language: None,
            samplerate: 0,
            channels: 0,
            width: 0,
            height: 0,
            dar: None,
            fps: None,
            size: 0,
        }
    }
}

impl ImemConfig {
    /// Parses the MRL (`option1=value1[:option2=value2[...]]`) onto a copy of `self`.
    ///
    /// Matches `ParseMRL()` in `imem.c`: `get`, `release`, `data`, and `size` are
    /// deliberately not parsed from the MRL to avoid security risks.
    pub fn parse_mrl(&mut self, mrl_path: &str) {
        if mrl_path.is_empty() {
            return;
        }

        for segment in mrl_path.split(':') {
            let Some((option, value)) = segment.split_once('=') else {
                continue;
            };

            match option {
                "id" => self.id = parse_c_strtol(value).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                "group" => {
                    self.group =
                        parse_c_strtol(value).clamp(i32::MIN as i64, i32::MAX as i64) as i32
                }
                "cat" => self.cat = parse_c_strtol(value).clamp(i32::MIN as i64, i32::MAX as i64) as i32,
                "samplerate" => {
                    let v = parse_c_strtol(value);
                    self.samplerate = v.clamp(0, u32::MAX as i64) as u32;
                }
                "channels" => {
                    let v = parse_c_strtol(value);
                    self.channels = v.clamp(0, u32::MAX as i64) as u32;
                }
                "width" => {
                    let v = parse_c_strtol(value);
                    self.width = v.clamp(0, u32::MAX as i64) as u32;
                }
                "height" => {
                    let v = parse_c_strtol(value);
                    self.height = v.clamp(0, u32::MAX as i64) as u32;
                }
                "cookie" => self.cookie = Some(value.to_owned()),
                "codec" => self.codec = Some(value.to_owned()),
                "language" => self.language = Some(value.to_owned()),
                "dar" => self.dar = Some(value.to_owned()),
                "fps" => self.fps = Some(value.to_owned()),
                _ => {
                    // `get`, `release`, `data`, `size`, and unknown keys are ignored.
                }
            }
        }
    }
}

/// Buffer returned by [`ImemSource::get`] (safe representation of `imem_get_t` outputs).
///
/// The clock origin for `dts` and `pts` is assumed to be `0`.
/// A negative value means unknown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImemBuffer {
    pub dts: i64,
    pub pts: i64,
    pub flags: u32,
    pub data: Vec<u8>,
    pub token: u64,
}

impl ImemBuffer {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            dts: -1,
            pts: -1,
            flags: 0,
            data,
            token: 0,
        }
    }

    pub fn with_timestamps(dts: i64, pts: i64, data: Vec<u8>) -> Self {
        Self {
            dts,
            pts,
            flags: 0,
            data,
            token: 0,
        }
    }
}

/// Safe trait replacing the C `imem_get_t` and `imem_release_t` callback pair.
pub trait ImemSource {
    /// Retrieve the next memory buffer (`imem_get_t`).
    ///
    /// `need_timestamps` is `false` in `access` mode (`dts`/`pts` pointers are NULL)
    /// and `true` in `access_demux` mode. Returning `Err(VlcError::Eof)` (or any `Err`)
    /// signals end-of-stream.
    fn get(&mut self, cookie: Option<&str>, need_timestamps: bool) -> VlcResult<ImemBuffer>;

    /// Release a buffer previously returned by `get` (`imem_release_t`).
    fn release(&mut self, cookie: Option<&str>, buffer_size: usize, token: u64);
}

/// Closure-backed [`ImemSource`] implementation for ergonomic pure-Rust wiring.
pub struct ClosureImemSource<G, R> {
    get_fn: Option<G>,
    release_fn: Option<R>,
}

impl<G, R> ClosureImemSource<G, R>
where
    G: FnMut(Option<&str>, bool) -> VlcResult<ImemBuffer>,
    R: FnMut(Option<&str>, usize, u64),
{
    pub fn new(get_fn: G, release_fn: R) -> Self {
        Self {
            get_fn: Some(get_fn),
            release_fn: Some(release_fn),
        }
    }

    pub fn from_optional(get_fn: Option<G>, release_fn: Option<R>) -> VlcResult<Self> {
        if get_fn.is_none() || release_fn.is_none() {
            return Err(VlcError::Generic(
                "both imem-get and imem-release callbacks are required".into(),
            ));
        }
        Ok(Self { get_fn, release_fn })
    }
}

impl<G, R> ImemSource for ClosureImemSource<G, R>
where
    G: FnMut(Option<&str>, bool) -> VlcResult<ImemBuffer>,
    R: FnMut(Option<&str>, usize, u64),
{
    fn get(&mut self, cookie: Option<&str>, need_timestamps: bool) -> VlcResult<ImemBuffer> {
        let Some(f) = self.get_fn.as_mut() else {
            return Err(VlcError::Generic("missing imem-get callback".into()));
        };
        f(cookie, need_timestamps)
    }

    fn release(&mut self, cookie: Option<&str>, buffer_size: usize, token: u64) {
        if let Some(f) = self.release_fn.as_mut() {
            f(cookie, buffer_size, token);
        }
    }
}

/// Stream access control queries (`ControlAccess` in `imem.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Stream access control query result.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AccessControlResult {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// Demux control queries (`ControlDemux` in `imem.c`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanPause,
    CanControlPace,
    SetPauseState(bool),
    GetPtsDelay,
    GetPosition,
    GetTime,
    GetLength,
    SetNextDemuxTime(VlcTick),
    CanSeek,
    SetPosition(f64),
    SetTime(VlcTick),
    Unsupported(i32),
}

/// Demux control query result.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResult {
    Bool(bool),
    PtsDelay(VlcTick),
    Position(f64),
    Time(VlcTick),
    Length(VlcTick),
    Ack,
}

/// Return status of a single [`ImemDemux::demux`] call.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success = 1,
    Eof = 0,
}

/// Opaque elementary stream identifier returned by [`ImemEsOut::add`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ImemEsId(pub usize);

/// Audio stream format parameters (`audio_format_t` fields used in `imem.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ImemAudioFormat {
    pub channels: u32,
    pub rate: u32,
}

/// Video stream format parameters (`video_format_t` fields used in `imem.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ImemVideoFormat {
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Subtitle stream format parameters (`subs_format_t` fields used in `imem.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ImemSubsFormat {
    pub original_frame_width: u32,
    pub original_frame_height: u32,
}

/// Elementary stream format descriptor (`es_format_t` subset initialized in `OpenDemux`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ImemEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub language: Option<String>,
    pub audio: ImemAudioFormat,
    pub video: ImemVideoFormat,
    pub subs: ImemSubsFormat,
}

/// Output sink for demuxed elementary stream packets (`es_out_t` subset used in `imem.c`).
pub trait ImemEsOut {
    fn add(&mut self, fmt: &ImemEsFormat) -> Option<ImemEsId>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, es: ImemEsId, frame: VlcFrame) -> VlcResult<()>;
}

/// In-memory [`ImemEsOut`] recorder useful for pipelines and unit tests.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RecordingEsOut {
    pub streams: Vec<ImemEsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub packets: Vec<(ImemEsId, VlcFrame)>,
}

impl ImemEsOut for RecordingEsOut {
    fn add(&mut self, fmt: &ImemEsFormat) -> Option<ImemEsId> {
        let id = ImemEsId(self.streams.len());
        self.streams.push(fmt.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es: ImemEsId, frame: VlcFrame) -> VlcResult<()> {
        self.packets.push((es, frame));
        Ok(())
    }
}

/// Common runtime state (`imem_sys_t` in `imem.c`).
struct ImemCommon<S: ImemSource> {
    source: S,
    cookie: Option<String>,
    config: ImemConfig,
    dts: VlcTick,
    deadline: VlcTick,
}

impl<S: ImemSource> fmt::Debug for ImemCommon<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImemCommon")
            .field("cookie", &self.cookie)
            .field("dts", &self.dts)
            .field("deadline", &self.deadline)
            .finish()
    }
}

fn open_common<S: ImemSource>(
    base_config: &ImemConfig,
    mrl_path: &str,
    source: S,
) -> ImemCommon<S> {
    let mut config = base_config.clone();
    if !mrl_path.is_empty() {
        config.parse_mrl(mrl_path);
    }
    let cookie = config.cookie.clone();
    ImemCommon {
        source,
        cookie,
        config,
        dts: 0,
        deadline: VLC_TICK_INVALID,
    }
}

/// Byte-stream memory input (`OpenAccess` / `CloseAccess` / `Block` / `ControlAccess`).
pub struct ImemAccess<S: ImemSource> {
    sys: ImemCommon<S>,
}

impl<S: ImemSource> ImemAccess<S> {
    /// Opens an `imem` byte-stream access (`OpenAccess`).
    ///
    /// Requires `imem-cat == 4` (`ImemCategory::Data`), otherwise returns `VlcError::Generic`.
    pub fn open(base_config: &ImemConfig, mrl_path: &str, source: S) -> VlcResult<Self> {
        let sys = open_common(base_config, mrl_path, source);
        if sys.config.cat != ImemCategory::Data as i32 {
            return Err(VlcError::Generic(
                "imem access requires imem-cat == 4 (Data)".into(),
            ));
        }
        Ok(Self { sys })
    }

    /// Reads the next block using `get()`, copies its payload into a [`VlcFrame`],
    /// and releases the source buffer via `release()` (`Block`).
    ///
    /// Returns `(Some(frame), false)` when `buffer_size > 0`, `(None, false)` when
    /// `buffer_size == 0`, or `(None, true)` when `get()` signals EOF/failure.
    pub fn block(&mut self) -> (Option<VlcFrame>, bool) {
        let cookie = self.sys.cookie.as_deref();
        let buf = match self.sys.source.get(cookie, false) {
            Ok(buf) => buf,
            Err(_) => return (None, true),
        };

        let buffer_size = buf.data.len();
        let token = buf.token;
        let frame = if buffer_size > 0 {
            Some(VlcFrame::new(buf.data))
        } else {
            None
        };

        self.sys.source.release(cookie, buffer_size, token);
        (frame, false)
    }

    /// Handles stream control queries (`ControlAccess`).
    pub fn control(&self, query: AccessControlQuery) -> VlcResult<AccessControlResult> {
        match query {
            AccessControlQuery::CanSeek | AccessControlQuery::CanFastSeek => {
                Ok(AccessControlResult::Bool(false))
            }
            AccessControlQuery::CanPause | AccessControlQuery::CanControlPace => {
                Ok(AccessControlResult::Bool(true))
            }
            AccessControlQuery::GetSize => {
                if self.sys.config.size != 0 {
                    Ok(AccessControlResult::Size(self.sys.config.size))
                } else {
                    Err(VlcError::Generic("stream size unknown".into()))
                }
            }
            AccessControlQuery::GetPtsDelay => Ok(AccessControlResult::PtsDelay(DEFAULT_PTS_DELAY)),
            AccessControlQuery::SetPauseState(_) => Ok(AccessControlResult::Ack),
            AccessControlQuery::Unsupported(_) => {
                Err(VlcError::Generic("unsupported access control query".into()))
            }
        }
    }

    pub fn config(&self) -> &ImemConfig {
        &self.sys.config
    }

    /// Closes the access instance (`CloseAccess` / `CloseCommon`) and returns the source.
    pub fn close(self) -> S {
        self.sys.source
    }
}

/// Elementary-stream demuxing memory input (`OpenDemux` / `CloseDemux` / `Demux` / `ControlDemux`).
pub struct ImemDemux<S: ImemSource, O: ImemEsOut> {
    sys: ImemCommon<S>,
    es_out: O,
    es_id: ImemEsId,
    format: ImemEsFormat,
}

impl<S: ImemSource, O: ImemEsOut> ImemDemux<S, O> {
    /// Opens an `imem` access-demuxer (`OpenDemux`).
    pub fn open(
        base_config: &ImemConfig,
        mrl_path: &str,
        source: S,
        mut es_out: O,
    ) -> VlcResult<Self> {
        let sys = open_common(base_config, mrl_path, source);

        let cat = ImemCategory::from_i32(sys.config.cat).to_demux_es_category();
        let codec = sys
            .config
            .codec
            .as_deref()
            .map(|c| fourcc_from_string(cat, c))
            .unwrap_or_default();

        let mut fmt = ImemEsFormat {
            cat,
            codec,
            id: sys.config.id,
            group: sys.config.group,
            language: sys.config.language.clone(),
            ..Default::default()
        };

        match fmt.cat {
            EsCategory::Audio => {
                fmt.audio.channels = sys.config.channels;
                fmt.audio.rate = sys.config.samplerate;
            }
            EsCategory::Video => {
                fmt.video.width = sys.config.width;
                fmt.video.height = sys.config.height;
                if let Some(dar) = sys.config.dar.as_deref().and_then(parse_urational) {
                    if dar.num > 0
                        && dar.den > 0
                        && fmt.video.width != 0
                        && fmt.video.height != 0
                    {
                        fmt.video.sar_num = dar.num.saturating_mul(fmt.video.height);
                        fmt.video.sar_den = dar.den.saturating_mul(fmt.video.width);
                    }
                }
                if let Some(fps) = sys.config.fps.as_deref().and_then(parse_urational) {
                    if fps.num > 0 && fps.den > 0 {
                        fmt.video.frame_rate = fps.num;
                        fmt.video.frame_rate_base = fps.den;
                    }
                }
            }
            EsCategory::Spu => {
                fmt.subs.original_frame_width = sys.config.width;
                fmt.subs.original_frame_height = sys.config.height;
            }
            EsCategory::Unknown | EsCategory::Data => {
                return Err(VlcError::Generic("Invalid ES category".into()));
            }
        }

        let Some(es_id) = es_out.add(&fmt) else {
            return Err(VlcError::Generic("es_out_Add failed".into()));
        };

        Ok(Self {
            sys,
            es_out,
            es_id,
            format: fmt,
        })
    }

    /// Retrieves packets via `get()`, sends them to `es_out`, and releases them via `release()` (`Demux`).
    pub fn demux(&mut self) -> DemuxStatus {
        if self.sys.deadline == VLC_TICK_INVALID {
            self.sys.deadline = self.sys.dts.saturating_add(1);
        }

        loop {
            if self.sys.deadline <= self.sys.dts {
                break;
            }

            let cookie = self.sys.cookie.as_deref();
            let buf = match self.sys.source.get(cookie, true) {
                Ok(buf) => buf,
                Err(_) => return DemuxStatus::Eof,
            };

            let mut dts = buf.dts;
            let pts = buf.pts;
            if dts < 0 {
                dts = pts;
            }

            let buffer_size = buf.data.len();
            let token = buf.token;

            if buffer_size > 0 {
                let mut frame = VlcFrame::new(buf.data);
                frame.dts = if dts >= 0 {
                    VLC_TICK_0.saturating_add(dts)
                } else {
                    VLC_TICK_INVALID
                };
                frame.pts = if pts >= 0 {
                    VLC_TICK_0.saturating_add(pts)
                } else {
                    VLC_TICK_INVALID
                };

                self.es_out.set_pcr(frame.dts);
                let _ = self.es_out.send(self.es_id, frame);
            }

            self.sys.dts = dts;
            self.sys.source.release(cookie, buffer_size, token);
        }

        self.sys.deadline = VLC_TICK_INVALID;
        DemuxStatus::Success
    }

    /// Handles demux control queries (`ControlDemux`).
    pub fn control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxControlQuery::CanPause | DemuxControlQuery::CanControlPace => {
                Ok(DemuxControlResult::Bool(true))
            }
            DemuxControlQuery::SetPauseState(_) => Ok(DemuxControlResult::Ack),
            DemuxControlQuery::GetPtsDelay => Ok(DemuxControlResult::PtsDelay(DEFAULT_PTS_DELAY)),
            DemuxControlQuery::GetPosition => Ok(DemuxControlResult::Position(0.0)),
            DemuxControlQuery::GetTime => Ok(DemuxControlResult::Time(self.sys.dts)),
            DemuxControlQuery::GetLength => Ok(DemuxControlResult::Length(0)),
            DemuxControlQuery::SetNextDemuxTime(deadline) => {
                self.sys.deadline = deadline;
                Ok(DemuxControlResult::Ack)
            }
            DemuxControlQuery::CanSeek
            | DemuxControlQuery::SetPosition(_)
            | DemuxControlQuery::SetTime(_)
            | DemuxControlQuery::Unsupported(_) => {
                Err(VlcError::Generic("unsupported demux control query".into()))
            }
        }
    }

    pub fn format(&self) -> &ImemEsFormat {
        &self.format
    }

    pub fn es_out(&self) -> &O {
        &self.es_out
    }

    pub fn es_out_mut(&mut self) -> &mut O {
        &mut self.es_out
    }

    pub fn dts(&self) -> VlcTick {
        self.sys.dts
    }

    pub fn deadline(&self) -> VlcTick {
        self.sys.deadline
    }

    /// Closes the demux instance (`CloseDemux` / `CloseCommon`).
    pub fn close(self) -> (S, O) {
        (self.sys.source, self.es_out)
    }
}

/// Parses an integer in the manner of C `strtol(s, NULL, 0)` (decimal, `0x` hex, or `0` octal).
pub fn parse_c_strtol(s: &str) -> i64 {
    let mut s = s.trim_start();
    let mut neg = false;
    if let Some(rest) = s.strip_prefix('-') {
        neg = true;
        s = rest;
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest;
    }

    let (radix, digits) = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        (16, rest)
    } else if s.starts_with('0') {
        (8, s)
    } else {
        (10, s)
    };

    let mut acc: u64 = 0;
    for ch in digits.chars() {
        let Some(d) = ch.to_digit(radix) else {
            break;
        };
        acc = acc.saturating_mul(radix as u64).saturating_add(d as u64);
    }

    if neg {
        if acc >= (i64::MAX as u64) + 1 {
            i64::MIN
        } else {
            -(acc as i64)
        }
    } else {
        acc.min(i64::MAX as u64) as i64
    }
}

/// Parses an unsigned rational expression (`num/den`, `num:den`, integer, or decimal float)
/// mirroring `var_InheritURational()` in VLC.
pub fn parse_urational(input: &str) -> Option<VlcRational> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }

    if let Some((a, b)) = s.split_once('/').or_else(|| s.split_once(':')) {
        let num = a.trim().parse::<u32>().ok()?;
        let den = b.trim().parse::<u32>().ok()?;
        return Some(reduce_rational(num, den));
    }

    if let Ok(num) = s.parse::<u32>() {
        return Some(VlcRational::new(num, 1));
    }

    if let Some((whole_str, frac_str)) = s.split_once('.') {
        if whole_str.starts_with('-') || frac_str.is_empty() || !frac_str.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let whole: u64 = if whole_str.is_empty() {
            0
        } else {
            whole_str.parse().ok()?
        };
        let mut den: u64 = 1;
        let mut frac: u64 = 0;
        for ch in frac_str.chars().take(6) {
            den = den.checked_mul(10)?;
            frac = frac.checked_mul(10)?.checked_add(ch.to_digit(10)? as u64)?;
        }
        let num = whole.checked_mul(den)?.checked_add(frac)?;
        let g = gcd_u64(num, den);
        let r_num = u32::try_from(num / g).ok()?;
        let r_den = u32::try_from(den / g).ok()?;
        return Some(VlcRational::new(r_num, r_den));
    }

    None
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

const fn reduce_rational(num: u32, den: u32) -> VlcRational {
    if den == 0 {
        return VlcRational::new(num, 0);
    }
    let g = gcd_u64(num as u64, den as u64) as u32;
    VlcRational::new(num / g, den / g)
}

/// Resolves a codec name or FourCC string (`vlc_fourcc_GetCodecFromString` subset).
pub fn fourcc_from_string(cat: EsCategory, s: &str) -> VlcFourcc {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return VlcFourcc(0);
    }

    let lower = trimmed.to_ascii_lowercase();
    let alias = match (cat, lower.as_str()) {
        (EsCategory::Video, "h264" | "avc" | "avc1" | "x264") => Some(*b"h264"),
        (EsCategory::Video, "hevc" | "h265" | "x265") => Some(*b"hevc"),
        (EsCategory::Video, "mp4v" | "mpeg4") => Some(*b"mp4v"),
        (EsCategory::Video, "mpgv" | "mpeg2" | "mp2v") => Some(*b"mpgv"),
        (EsCategory::Video, "vp8" | "vp80") => Some(*b"VP80"),
        (EsCategory::Video, "vp9" | "vp90") => Some(*b"VP90"),
        (EsCategory::Video, "av1" | "av01") => Some(*b"av01"),
        (EsCategory::Video, "mjpg" | "mjpeg") => Some(*b"MJPG"),
        (EsCategory::Audio, "mp4a" | "aac") => Some(*b"mp4a"),
        (EsCategory::Audio, "mpga" | "mp3" | "mp2") => Some(*b"mpga"),
        (EsCategory::Audio, "ac3" | "a52") => Some(*b"a52 "),
        (EsCategory::Audio, "eac3") => Some(*b"eac3"),
        (EsCategory::Audio, "dts") => Some(*b"dts "),
        (EsCategory::Audio, "opus") => Some(*b"Opus"),
        (EsCategory::Audio, "vorb" | "vorbis") => Some(*b"vorb"),
        (EsCategory::Audio, "flac") => Some(*b"flac"),
        (EsCategory::Audio, "pcm" | "s16l") => Some(*b"s16l"),
        (EsCategory::Spu, "subt" | "text") => Some(*b"subt"),
        (EsCategory::Spu, "ssa" | "ass") => Some(*b"ssa "),
        _ => None,
    };

    if let Some(bytes) = alias {
        return VlcFourcc::from_bytes(bytes);
    }

    let bytes = trimmed.as_bytes();
    if bytes.len() == 4 {
        return VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    }

    VlcFourcc(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct QueueSource {
        items: VecDeque<ImemBuffer>,
        released: Vec<(Option<String>, usize, u64)>,
    }

    impl QueueSource {
        fn new(items: Vec<ImemBuffer>) -> Self {
            Self {
                items: items.into_iter().collect(),
                released: Vec::new(),
            }
        }
    }

    impl ImemSource for QueueSource {
        fn get(&mut self, _cookie: Option<&str>, _need_timestamps: bool) -> VlcResult<ImemBuffer> {
            self.items.pop_front().ok_or(VlcError::Eof)
        }

        fn release(&mut self, cookie: Option<&str>, buffer_size: usize, token: u64) {
            self.released
                .push((cookie.map(str::to_owned), buffer_size, token));
        }
    }

    #[test]
    fn test_parse_mrl_security_and_options() {
        let mut cfg = ImemConfig::default();
        cfg.size = 4096;
        cfg.parse_mrl(
            "id=0x10:group=2:cat=2:width=1920:height=1080:dar=16/9:fps=30000/1001:codec=h264:language=eng:cookie=cam0:get=0xdead:release=0xbeef:data=0x1234:size=999:badopt",
        );

        assert_eq!(cfg.id, 16);
        assert_eq!(cfg.group, 2);
        assert_eq!(cfg.cat, 2);
        assert_eq!(cfg.width, 1920);
        assert_eq!(cfg.height, 1080);
        assert_eq!(cfg.dar.as_deref(), Some("16/9"));
        assert_eq!(cfg.fps.as_deref(), Some("30000/1001"));
        assert_eq!(cfg.codec.as_deref(), Some("h264"));
        assert_eq!(cfg.language.as_deref(), Some("eng"));
        assert_eq!(cfg.cookie.as_deref(), Some("cam0"));
        // `size`, `get`, `release`, `data` are never overwritten by MRL parsing.
        assert_eq!(cfg.size, 4096);
    }

    #[test]
    fn test_parse_urational_and_fourcc() {
        assert_eq!(parse_urational("16:9"), Some(VlcRational::new(16, 9)));
        assert_eq!(
            parse_urational("30000/1001"),
            Some(VlcRational::new(30000, 1001))
        );
        assert_eq!(parse_urational("25"), Some(VlcRational::new(25, 1)));
        assert_eq!(parse_urational("29.97"), Some(VlcRational::new(2997, 100)));
        assert_eq!(parse_urational(""), None);

        assert_eq!(
            fourcc_from_string(EsCategory::Video, "RV24"),
            VlcFourcc::from_bytes(*b"RV24")
        );
        assert_eq!(
            fourcc_from_string(EsCategory::Audio, "aac"),
            VlcFourcc::from_bytes(*b"mp4a")
        );
    }

    #[test]
    fn test_access_open_block_and_control() {
        let mut bad_cfg = ImemConfig::default();
        bad_cfg.cat = 2; // Video, not Data (4)
        let res = ImemAccess::open(&bad_cfg, "", QueueSource::new(vec![]));
        assert!(res.is_err());

        let mut cfg = ImemConfig::default();
        cfg.size = 1024;
        let src = QueueSource::new(vec![
            ImemBuffer {
                dts: -1,
                pts: -1,
                flags: 0,
                data: vec![1, 2, 3, 4],
                token: 42,
            },
            ImemBuffer {
                dts: -1,
                pts: -1,
                flags: 0,
                data: Vec::new(),
                token: 43,
            },
        ]);

        let mut access = ImemAccess::open(&cfg, "cat=4:cookie=buf1", src).unwrap();
        assert_eq!(
            access.control(AccessControlQuery::CanSeek),
            Ok(AccessControlResult::Bool(false))
        );
        assert_eq!(
            access.control(AccessControlQuery::CanPause),
            Ok(AccessControlResult::Bool(true))
        );
        assert_eq!(
            access.control(AccessControlQuery::GetSize),
            Ok(AccessControlResult::Size(1024))
        );
        assert_eq!(
            access.control(AccessControlQuery::GetPtsDelay),
            Ok(AccessControlResult::PtsDelay(DEFAULT_PTS_DELAY))
        );

        let (b1, eof1) = access.block();
        assert!(!eof1);
        assert_eq!(b1.unwrap().data, vec![1, 2, 3, 4]);

        let (b2, eof2) = access.block();
        assert!(!eof2);
        assert!(b2.is_none());

        let (b3, eof3) = access.block();
        assert!(eof3);
        assert!(b3.is_none());

        let src = access.close();
        assert_eq!(
            src.released,
            vec![
                (Some("buf1".into()), 4, 42),
                (Some("buf1".into()), 0, 43),
            ]
        );
    }

    #[test]
    fn test_demux_video_sar_and_timestamps() {
        let cfg = ImemConfig::default();
        let src = QueueSource::new(vec![
            ImemBuffer {
                dts: -1,
                pts: 500,
                flags: 0,
                data: vec![0xAA, 0xBB],
                token: 1,
            },
            ImemBuffer {
                dts: 1000,
                pts: -1,
                flags: 0,
                data: vec![0xCC],
                token: 2,
            },
        ]);

        let mut demux = ImemDemux::open(
            &cfg,
            "cat=2:codec=h264:width=720:height=480:dar=16/9:fps=30000/1001:cookie=vid",
            src,
            RecordingEsOut::default(),
        )
        .unwrap();

        assert_eq!(demux.format().cat, EsCategory::Video);
        assert_eq!(demux.format().video.sar_num, 16 * 480);
        assert_eq!(demux.format().video.sar_den, 9 * 720);
        assert_eq!(demux.format().video.frame_rate, 30000);
        assert_eq!(demux.format().video.frame_rate_base, 1001);

        // Set deadline to 1000 so both packets (dts=500, dts=1000) are drained in one call.
        assert_eq!(
            demux.control(DemuxControlQuery::SetNextDemuxTime(1000)),
            Ok(DemuxControlResult::Ack)
        );
        assert_eq!(demux.demux(), DemuxStatus::Success);
        assert_eq!(demux.dts(), 1000);
        assert_eq!(
            demux.control(DemuxControlQuery::GetTime),
            Ok(DemuxControlResult::Time(1000))
        );

        // Next demux call hits EOF.
        assert_eq!(demux.demux(), DemuxStatus::Eof);

        let (src, es_out) = demux.close();
        assert_eq!(es_out.pcrs, vec![VLC_TICK_0 + 500, VLC_TICK_0 + 1000]);
        assert_eq!(es_out.packets.len(), 2);
        assert_eq!(es_out.packets[0].1.dts, VLC_TICK_0 + 500);
        assert_eq!(es_out.packets[0].1.pts, VLC_TICK_0 + 500);
        assert_eq!(es_out.packets[1].1.dts, VLC_TICK_0 + 1000);
        assert_eq!(es_out.packets[1].1.pts, VLC_TICK_INVALID);
        assert_eq!(src.released.len(), 2);
    }

    #[test]
    fn test_demux_rejects_data_and_failed_es_out() {
        let cfg = ImemConfig::default();
        assert!(
            ImemDemux::open(
                &cfg,
                "cat=4",
                QueueSource::new(vec![]),
                RecordingEsOut::default()
            )
            .is_err()
        );

        struct RejectEsOut;
        impl ImemEsOut for RejectEsOut {
            fn add(&mut self, _fmt: &ImemEsFormat) -> Option<ImemEsId> {
                None
            }
            fn set_pcr(&mut self, _pcr: VlcTick) {}
            fn send(&mut self, _es: ImemEsId, _frame: VlcFrame) -> VlcResult<()> {
                Ok(())
            }
        }

        assert!(
            ImemDemux::open(&cfg, "cat=1:channels=2:samplerate=48000", QueueSource::new(vec![]), RejectEsOut)
                .is_err()
        );
    }
}
