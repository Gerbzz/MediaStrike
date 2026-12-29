//! Pure-Rust port of `videolan/vlc` `include/vlc_demux.h` — Demuxer descriptor, queries and methods.
//!
//! Upstream source: `include/vlc_demux.h` (videolan/vlc).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later, preserving upstream VideoLAN provenance.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

// ============================================================================
// Return values for pf_demux / DemuxHandler::demux
// ============================================================================

/// End of stream reached (`VLC_DEMUXER_EOF`).
pub const VLC_DEMUXER_EOF: i32 = 0;
/// Generic demuxer error (`VLC_DEMUXER_EGENERIC`).
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
/// Demux step succeeded (`VLC_DEMUXER_SUCCESS`).
pub const VLC_DEMUXER_SUCCESS: i32 = 1;
/// Demuxer has temporary control of buffering and is recovering from an underrun (`VLC_DEMUXER_BUFFERING`).
/// A paced input should pause the clock accordingly. Not an error.
pub const VLC_DEMUXER_BUFFERING: i32 = 2;

/// Typed representation of `pf_demux` return codes.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    /// Generic error (`VLC_DEMUXER_EGENERIC = -1`).
    GenericError = VLC_DEMUXER_EGENERIC,
    /// End of stream (`VLC_DEMUXER_EOF = 0`).
    Eof = VLC_DEMUXER_EOF,
    /// Frame/packet demuxed successfully (`VLC_DEMUXER_SUCCESS = 1`).
    Success = VLC_DEMUXER_SUCCESS,
    /// Buffering / underrun recovery (`VLC_DEMUXER_BUFFERING = 2`).
    Buffering = VLC_DEMUXER_BUFFERING,
}

impl DemuxStatus {
    /// Converts a raw C `pf_demux` integer code into `DemuxStatus`.
    pub const fn from_i32(code: i32) -> Option<Self> {
        match code {
            VLC_DEMUXER_EGENERIC => Some(Self::GenericError),
            VLC_DEMUXER_EOF => Some(Self::Eof),
            VLC_DEMUXER_SUCCESS => Some(Self::Success),
            VLC_DEMUXER_BUFFERING => Some(Self::Buffering),
            _ => None,
        }
    }

    /// Converts this status to the upstream `VLC_DEMUXER_*` integer code.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

impl From<DemuxStatus> for i32 {
    fn from(status: DemuxStatus) -> Self {
        status as i32
    }
}

// ============================================================================
// DEMUX_TEST_AND_CLEAR_FLAGS bitmasks
// ============================================================================

/// Current title index changed (`INPUT_UPDATE_TITLE`).
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
/// Current seekpoint/chapter index changed (`INPUT_UPDATE_SEEKPOINT`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;
/// Stream metadata updated (`INPUT_UPDATE_META`).
pub const INPUT_UPDATE_META: u32 = 0x0040;
/// Title list changed (`INPUT_UPDATE_TITLE_LIST`).
pub const INPUT_UPDATE_TITLE_LIST: u32 = 0x0100;

/// Helper wrapper around `INPUT_UPDATE_*` bitflags used with `DEMUX_TEST_AND_CLEAR_FLAGS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DemuxUpdateFlags(pub u32);

impl DemuxUpdateFlags {
    pub const NONE: Self = Self(0);
    pub const TITLE: Self = Self(INPUT_UPDATE_TITLE);
    pub const SEEKPOINT: Self = Self(INPUT_UPDATE_SEEKPOINT);
    pub const META: Self = Self(INPUT_UPDATE_META);
    pub const TITLE_LIST: Self = Self(INPUT_UPDATE_TITLE_LIST);

    /// Tests which bits in `mask` are set and clears them in `self`, returning the cleared bits.
    pub fn test_and_clear(&mut self, mask: u32) -> u32 {
        let hit = self.0 & mask;
        self.0 &= !mask;
        hit
    }

    /// Sets one or more `INPUT_UPDATE_*` flags.
    pub fn set(&mut self, flags: u32) {
        self.0 |= flags;
    }

    /// Returns whether any of `flags` are currently set.
    pub const fn contains(self, flags: u32) -> bool {
        (self.0 & flags) != 0
    }
}

/// Demux module descriptor helper (`add_file_extension(ext)` -> `"ext-<ext>"` shortcut).
pub fn add_file_extension(ext: &str) -> String {
    format!("ext-{ext}")
}

// ============================================================================
// Supporting structures referenced by vlc_demux.h
// ============================================================================

/// Attachment retrieved from a demuxer or metadata reader (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Chapter / seekpoint within an input title (`seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: Option<String>,
}

/// Input title descriptor (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<Seekpoint>,
}

/// Title list information returned by `DEMUX_GET_TITLE_INFO`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DemuxTitleInfo {
    pub titles: Vec<InputTitle>,
    pub title_offset: i32,
    pub seekpoint_offset: i32,
}

/// Metadata container returned by a `"meta reader"` module to the demuxer (`demux_meta_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DemuxMeta {
    /// Identifier/URI of the input item being read (`p_item`).
    pub item_uri: Option<String>,
    /// Extracted metadata (`p_meta`).
    pub meta: VlcMeta,
    /// Attachments extracted alongside metadata (`attachments`).
    pub attachments: Vec<InputAttachment>,
}

/// Elementary stream format descriptor used with `demux_PacketizerNew` (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DemuxEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
}

/// Lightweight packetizer handle created by `demux_PacketizerNew` (`decoder_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxPacketizer {
    pub format: DemuxEsFormat,
    pub module_name: String,
    pub active: bool,
}

/// Elementary stream output sink trait (`es_out_t`).
pub trait DemuxEsOut: Send {
    /// Sends a demuxed elementary stream frame to the output.
    fn send(&mut self, es_id: i32, frame: VlcFrame) -> VlcResult<()>;

    /// Signals a PCR / clock update.
    fn set_pcr(&mut self, pcr: VlcTick) -> VlcResult<()> {
        let _ = pcr;
        Ok(())
    }
}

/// No-op elementary stream output sink useful in tests or headless probing.
#[derive(Debug, Default)]
pub struct NullEsOut;

impl DemuxEsOut for NullEsOut {
    fn send(&mut self, _es_id: i32, _frame: VlcFrame) -> VlcResult<()> {
        Ok(())
    }
}

/// Input byte-stream abstraction (`stream_t`) used by synchronous demuxers and `demux_vaControlHelper`.
pub trait DemuxStream: Send {
    /// Current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Total stream size in bytes if known (`stream_GetSize`).
    fn size(&self) -> Option<u64>;

    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Reads up to `buf.len()` bytes (`vlc_stream_Read`), returning `0` on EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Whether the underlying stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool {
        false
    }

    /// Whether the underlying stream supports pausing (`STREAM_CAN_PAUSE`).
    fn can_pause(&self) -> bool {
        false
    }

    /// Whether the underlying stream can be pace-controlled (`STREAM_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool {
        true
    }

    /// Sets the pause state on the underlying stream (`STREAM_SET_PAUSE_STATE`).
    fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
        let _ = paused;
        Err(VlcError::Unsupported("stream pause not supported".to_string()))
    }

    /// Returns the underlying stream's PTS delay (`STREAM_GET_PTS_DELAY`).
    fn pts_delay(&self) -> VlcResult<VlcTick> {
        Err(VlcError::Unsupported("pts delay unavailable".to_string()))
    }

    /// Returns the stream's MIME/content type (`STREAM_GET_CONTENT_TYPE`).
    fn content_type(&self) -> Option<&str> {
        None
    }

    /// Returns whether the stream matches `mime_type` (`stream_IsMimeType`).
    fn is_mime_type(&self, mime_type: &str) -> bool {
        self.content_type()
            .is_some_and(|ct| ct.eq_ignore_ascii_case(mime_type))
    }

    /// Returns the current title index if tracked by the stream (`STREAM_GET_TITLE`).
    fn stream_title(&self) -> VlcResult<u32> {
        Err(VlcError::Unsupported("stream title unavailable".to_string()))
    }

    /// Returns the current seekpoint index if tracked by the stream (`STREAM_GET_SEEKPOINT`).
    fn stream_seekpoint(&self) -> VlcResult<u32> {
        Err(VlcError::Unsupported("stream seekpoint unavailable".to_string()))
    }
}

/// In-memory seekable `DemuxStream` implementation backed by a `Vec<u8>`.
#[derive(Debug, Clone, Default)]
pub struct MemoryDemuxStream {
    data: Vec<u8>,
    pos: u64,
    mime_type: Option<String>,
    pts_delay: VlcTick,
    paused: bool,
    title: Option<u32>,
    seekpoint: Option<u32>,
}

impl MemoryDemuxStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            mime_type: None,
            pts_delay: vlc_tick_from_ms(300),
            paused: false,
            title: None,
            seekpoint: None,
        }
    }

    pub fn with_mime_type(mut self, mime: impl Into<String>) -> Self {
        self.mime_type = Some(mime.into());
        self
    }

    pub fn with_title_and_seekpoint(mut self, title: u32, seekpoint: u32) -> Self {
        self.title = Some(title);
        self.seekpoint = Some(seekpoint);
        self
    }

    pub fn set_title_and_seekpoint(&mut self, title: u32, seekpoint: u32) {
        self.title = Some(title);
        self.seekpoint = Some(seekpoint);
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }
}

impl DemuxStream for MemoryDemuxStream {
    fn tell(&self) -> u64 {
        self.pos
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if offset > self.data.len() as u64 {
            return Err(VlcError::InvalidArg("seek beyond end of stream".to_string()));
        }
        self.pos = offset;
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let start = self.pos as usize;
        if start >= self.data.len() {
            return Ok(0);
        }
        let avail = &self.data[start..];
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        self.pos += n as u64;
        Ok(n)
    }

    fn can_seek(&self) -> bool {
        true
    }

    fn can_pause(&self) -> bool {
        true
    }

    fn can_control_pace(&self) -> bool {
        true
    }

    fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
        self.paused = paused;
        Ok(())
    }

    fn pts_delay(&self) -> VlcResult<VlcTick> {
        Ok(self.pts_delay)
    }

    fn content_type(&self) -> Option<&str> {
        self.mime_type.as_deref()
    }

    fn stream_title(&self) -> VlcResult<u32> {
        self.title
            .ok_or_else(|| VlcError::Unsupported("no stream title".to_string()))
    }

    fn stream_seekpoint(&self) -> VlcResult<u32> {
        self.seekpoint
            .ok_or_else(|| VlcError::Unsupported("no stream seekpoint".to_string()))
    }
}

// ============================================================================
// enum demux_query_e
// ============================================================================

/// Control query identifiers for use with `DemuxHandler::control` (`enum demux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxQuery {
    /// Checks whether the stream supports seeking (`bool *`).
    CanSeek = 0x000,
    /// Checks whether (long) pause then stream resumption is supported (`bool *`).
    CanPause = 0x002,
    /// Whether the stream can be read at an arbitrary pace (`bool *`).
    CanControlPace = 0x003,

    /// Retrieves the PTS delay (`vlc_tick_t *`).
    GetPtsDelay = 0x101,
    /// Retrieves stream meta-data (`vlc_meta_t *`).
    GetMeta = 0x105,
    /// Retrieves an estimate of signal quality and strength (`double *quality, double *strength`).
    GetSignal = 0x107,
    /// Retrieves the demuxed content type (`int *`).
    GetType = 0x109,

    /// Sets the paused (`true`) or playing/resumed (`false`) state (`bool`).
    SetPauseState = 0x200,
    /// Seeks to the beginning of a title (`int`).
    SetTitle = 0x201,
    /// Seeks to the beginning of a chapter of the current title (`int`).
    SetSeekpoint = 0x202,
    /// Check which `INPUT_UPDATE_*` flag is set and reset the ones set (`unsigned *`).
    TestAndClearFlags = 0x203,
    /// Read the title number currently playing (`int *`).
    GetTitle = 0x204,
    /// Read the seekpoint/chapter currently playing (`int *`).
    GetSeekpoint = 0x205,

    /// Normalized position between `0.0` and `1.0` (`double *`).
    GetPosition = 0x300,
    /// Seek to normalized position (`double, bool b_precise`).
    SetPosition = 0x301,
    /// Stream length in microseconds, `0` if unknown (`vlc_tick_t *`).
    GetLength = 0x302,
    /// Get current time and live state (`vlc_tick_t *, bool *`).
    GetTime = 0x303,
    /// Seek to time in microseconds (`vlc_tick_t, bool b_precise`).
    SetTime = 0x304,
    /// Normal or original time, used mainly by TS (`vlc_tick_t *`).
    GetNormalTime = 0x305,
    /// Fetch title and seekpoint metadata (`input_title_t ***, int *, int *, int *`).
    GetTitleInfo = 0x306,
    /// Hint to select default ES group.
    SetGroupDefault = 0x307,
    /// Hint to select all ES groups.
    SetGroupAll = 0x308,
    /// Hint to select a list of ES groups (`size_t, const int *`).
    SetGroupList = 0x309,
    /// Hint to select a single elementary stream (`int`).
    SetEs = 0x30a,
    /// Hint to select a list of elementary streams (`size_t, const int *`).
    SetEsList = 0x30b,
    /// Ask demuxer to demux until the given date on next `pf_demux` call (`vlc_tick_t`).
    SetNextDemuxTime = 0x30c,
    /// FPS for subtitle handling (`double *`).
    GetFps = 0x30d,
    /// Check whether demuxer saw unsupported metadata (`bool *`).
    HasUnsupportedMeta = 0x30e,
    /// Fetch attachments owned by the demuxer (`input_attachment_t ***, int *`).
    GetAttachments = 0x30f,
    /// Whether stream can be recorded unmodified (`bool *`).
    CanRecord = 0x310,
    /// Start/stop recording (`bool, const char *dir_path, const char *ext`).
    SetRecordState = 0x311,
    /// Whether playback rate can be changed (`bool *`).
    CanControlRate = 0x312,
    /// Set playback rate; returns actual rate used (`float *`).
    SetRate = 0x313,

    /// Activate selected navigation item.
    NavActivate = 0x314,
    /// Navigate up.
    NavUp = 0x315,
    /// Navigate down.
    NavDown = 0x316,
    /// Navigate left.
    NavLeft = 0x317,
    /// Navigate right.
    NavRight = 0x318,
    /// Activate popup menu (e.g. Blu-ray).
    NavPopup = 0x319,
    /// Activate disc root menu.
    NavMenu = 0x31a,

    /// Enable a demux filter.
    FilterEnable = 0x31b,
    /// Disable a demux filter.
    FilterDisable = 0x31c,
}

impl DemuxQuery {
    /// Converts a raw integer discriminant from `enum demux_query_e` into `DemuxQuery`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0x000 => Some(Self::CanSeek),
            0x002 => Some(Self::CanPause),
            0x003 => Some(Self::CanControlPace),
            0x101 => Some(Self::GetPtsDelay),
            0x105 => Some(Self::GetMeta),
            0x107 => Some(Self::GetSignal),
            0x109 => Some(Self::GetType),
            0x200 => Some(Self::SetPauseState),
            0x201 => Some(Self::SetTitle),
            0x202 => Some(Self::SetSeekpoint),
            0x203 => Some(Self::TestAndClearFlags),
            0x204 => Some(Self::GetTitle),
            0x205 => Some(Self::GetSeekpoint),
            0x300 => Some(Self::GetPosition),
            0x301 => Some(Self::SetPosition),
            0x302 => Some(Self::GetLength),
            0x303 => Some(Self::GetTime),
            0x304 => Some(Self::SetTime),
            0x305 => Some(Self::GetNormalTime),
            0x306 => Some(Self::GetTitleInfo),
            0x307 => Some(Self::SetGroupDefault),
            0x308 => Some(Self::SetGroupAll),
            0x309 => Some(Self::SetGroupList),
            0x30a => Some(Self::SetEs),
            0x30b => Some(Self::SetEsList),
            0x30c => Some(Self::SetNextDemuxTime),
            0x30d => Some(Self::GetFps),
            0x30e => Some(Self::HasUnsupportedMeta),
            0x30f => Some(Self::GetAttachments),
            0x310 => Some(Self::CanRecord),
            0x311 => Some(Self::SetRecordState),
            0x312 => Some(Self::CanControlRate),
            0x313 => Some(Self::SetRate),
            0x314 => Some(Self::NavActivate),
            0x315 => Some(Self::NavUp),
            0x316 => Some(Self::NavDown),
            0x317 => Some(Self::NavLeft),
            0x318 => Some(Self::NavRight),
            0x319 => Some(Self::NavPopup),
            0x31a => Some(Self::NavMenu),
            0x31b => Some(Self::FilterEnable),
            0x31c => Some(Self::FilterDisable),
            _ => None,
        }
    }
}

/// Type-safe control request and argument binding mirroring C `demux_vaControl` / `demux_Control`.
#[derive(Debug)]
pub enum DemuxControl<'a> {
    CanSeek(&'a mut bool),
    CanPause(&'a mut bool),
    CanControlPace(&'a mut bool),
    GetPtsDelay(&'a mut VlcTick),
    GetMeta(&'a mut VlcMeta),
    GetSignal {
        quality: &'a mut f64,
        strength: &'a mut f64,
    },
    GetType(&'a mut i32),
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    TestAndClearFlags(&'a mut u32),
    GetTitle(&'a mut i32),
    GetSeekpoint(&'a mut i32),
    GetPosition(&'a mut f64),
    SetPosition {
        position: f64,
        precise: bool,
    },
    GetLength(&'a mut VlcTick),
    GetTime {
        time: &'a mut VlcTick,
        live: Option<&'a mut bool>,
    },
    SetTime {
        time: VlcTick,
        precise: bool,
    },
    GetNormalTime(&'a mut VlcTick),
    GetTitleInfo(&'a mut DemuxTitleInfo),
    SetGroupDefault,
    SetGroupAll,
    SetGroupList(&'a [i32]),
    SetEs(i32),
    SetEsList(&'a [i32]),
    SetNextDemuxTime(VlcTick),
    GetFps(&'a mut f64),
    HasUnsupportedMeta(&'a mut bool),
    GetAttachments(&'a mut Vec<InputAttachment>),
    CanRecord(&'a mut bool),
    SetRecordState {
        enabled: bool,
        dir_path: Option<&'a str>,
        ext: Option<&'a str>,
    },
    CanControlRate(&'a mut bool),
    SetRate(&'a mut f32),
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    FilterEnable,
    FilterDisable,
}

impl DemuxControl<'_> {
    /// Returns the `DemuxQuery` identifier associated with this control request.
    pub const fn query(&self) -> DemuxQuery {
        match self {
            Self::CanSeek(_) => DemuxQuery::CanSeek,
            Self::CanPause(_) => DemuxQuery::CanPause,
            Self::CanControlPace(_) => DemuxQuery::CanControlPace,
            Self::GetPtsDelay(_) => DemuxQuery::GetPtsDelay,
            Self::GetMeta(_) => DemuxQuery::GetMeta,
            Self::GetSignal { .. } => DemuxQuery::GetSignal,
            Self::GetType(_) => DemuxQuery::GetType,
            Self::SetPauseState(_) => DemuxQuery::SetPauseState,
            Self::SetTitle(_) => DemuxQuery::SetTitle,
            Self::SetSeekpoint(_) => DemuxQuery::SetSeekpoint,
            Self::TestAndClearFlags(_) => DemuxQuery::TestAndClearFlags,
            Self::GetTitle(_) => DemuxQuery::GetTitle,
            Self::GetSeekpoint(_) => DemuxQuery::GetSeekpoint,
            Self::GetPosition(_) => DemuxQuery::GetPosition,
            Self::SetPosition { .. } => DemuxQuery::SetPosition,
            Self::GetLength(_) => DemuxQuery::GetLength,
            Self::GetTime { .. } => DemuxQuery::GetTime,
            Self::SetTime { .. } => DemuxQuery::SetTime,
            Self::GetNormalTime(_) => DemuxQuery::GetNormalTime,
            Self::GetTitleInfo(_) => DemuxQuery::GetTitleInfo,
            Self::SetGroupDefault => DemuxQuery::SetGroupDefault,
            Self::SetGroupAll => DemuxQuery::SetGroupAll,
            Self::SetGroupList(_) => DemuxQuery::SetGroupList,
            Self::SetEs(_) => DemuxQuery::SetEs,
            Self::SetEsList(_) => DemuxQuery::SetEsList,
            Self::SetNextDemuxTime(_) => DemuxQuery::SetNextDemuxTime,
            Self::GetFps(_) => DemuxQuery::GetFps,
            Self::HasUnsupportedMeta(_) => DemuxQuery::HasUnsupportedMeta,
            Self::GetAttachments(_) => DemuxQuery::GetAttachments,
            Self::CanRecord(_) => DemuxQuery::CanRecord,
            Self::SetRecordState { .. } => DemuxQuery::SetRecordState,
            Self::CanControlRate(_) => DemuxQuery::CanControlRate,
            Self::SetRate(_) => DemuxQuery::SetRate,
            Self::NavActivate => DemuxQuery::NavActivate,
            Self::NavUp => DemuxQuery::NavUp,
            Self::NavDown => DemuxQuery::NavDown,
            Self::NavLeft => DemuxQuery::NavLeft,
            Self::NavRight => DemuxQuery::NavRight,
            Self::NavPopup => DemuxQuery::NavPopup,
            Self::NavMenu => DemuxQuery::NavMenu,
            Self::FilterEnable => DemuxQuery::FilterEnable,
            Self::FilterDisable => DemuxQuery::FilterDisable,
        }
    }
}

// ============================================================================
// Demux handler contract & main Demux struct (`demux_t`)
// ============================================================================

/// Trait implemented by concrete demultiplexer modules (`pf_demux` and `pf_control`).
pub trait DemuxHandler: Send {
    /// Demuxes one logical unit/chunk (`pf_demux`).
    fn demux(&mut self, stream: Option<&mut (dyn DemuxStream + '_)>) -> DemuxStatus;

    /// Handles a demux control query (`pf_control`).
    fn control(
        &mut self,
        stream: Option<&mut (dyn DemuxStream + '_)>,
        ctrl: DemuxControl<'_>,
    ) -> VlcResult<()>;
}

/// Core demultiplexer instance (`demux_t`).
pub struct Demux {
    /// Module name (`psz_name`), e.g. `"mp4"` or `"mkv"`.
    pub module_name: Option<String>,
    /// Original URL (`psz_url`).
    pub url: Option<String>,
    /// Local filesystem path (`psz_filepath`) if applicable.
    pub filepath: Option<String>,
    /// Location string (`psz_location`) when `filepath` is `None`.
    pub location: Option<String>,
    /// Optional input byte stream (`s`); `None` for access-demuxers.
    pub stream: Option<Box<dyn DemuxStream>>,
    /// Elementary stream output sink (`out`).
    pub out: Option<Box<dyn DemuxEsOut>>,
    /// Concrete demuxer implementation (`pf_demux`, `pf_control`).
    handler: Box<dyn DemuxHandler>,
}

impl Demux {
    /// Creates a new demuxer instance (`demux_New`).
    pub fn new(
        module_name: Option<impl Into<String>>,
        url: Option<impl Into<String>>,
        stream: Option<Box<dyn DemuxStream>>,
        out: Option<Box<dyn DemuxEsOut>>,
        handler: Box<dyn DemuxHandler>,
    ) -> Self {
        let url_str = url.map(Into::into);
        Self {
            module_name: module_name.map(Into::into),
            filepath: None,
            location: url_str.clone(),
            url: url_str,
            stream,
            out,
            handler,
        }
    }

    /// Sets the local file path (`psz_filepath`) used by `demux_IsPathExtension`.
    pub fn set_filepath(&mut self, path: Option<impl Into<String>>) {
        self.filepath = path.map(Into::into);
    }

    /// Sets the location fallback (`psz_location`) used by `demux_IsPathExtension`.
    pub fn set_location(&mut self, location: Option<impl Into<String>>) {
        self.location = location.map(Into::into);
    }

    /// Executes one demux step (`demux_Demux`).
    pub fn demux(&mut self) -> DemuxStatus {
        self.handler.demux(self.stream.as_deref_mut())
    }

    /// Dispatches a control query to the demuxer (`demux_vaControl` / `demux_Control`).
    pub fn control(&mut self, ctrl: DemuxControl<'_>) -> VlcResult<()> {
        self.handler.control(self.stream.as_deref_mut(), ctrl)
    }
}

/// Creates a new `Demux` (`demux_New`).
pub fn demux_new(
    module_name: Option<&str>,
    url: Option<&str>,
    stream: Option<Box<dyn DemuxStream>>,
    out: Option<Box<dyn DemuxEsOut>>,
    handler: Box<dyn DemuxHandler>,
) -> Demux {
    Demux::new(module_name, url, stream, out, handler)
}

/// Destroys a `Demux` (`demux_Delete`).
pub fn demux_delete(demux: Demux) {
    drop(demux);
}

/// Executes one demux iteration (`demux_Demux`).
pub fn demux_demux(demux: &mut Demux) -> DemuxStatus {
    demux.demux()
}

/// Sends a control query to `demux` (`demux_Control` / `demux_vaControl`).
pub fn demux_control(demux: &mut Demux, ctrl: DemuxControl<'_>) -> VlcResult<()> {
    demux.control(ctrl)
}

/// Standard byte-stream control helper (`demux_vaControlHelper`).
///
/// Computes `DEMUX_GET_POSITION`, `DEMUX_SET_POSITION`, `DEMUX_GET_LENGTH`,
/// `DEMUX_GET_TIME`, and `DEMUX_SET_TIME` from byte offsets `[start, end)` and
/// average bitrate `bitrate` (bits per second), aligning seeks to `align`.
/// Stream capability queries are delegated to `stream`.
pub fn demux_va_control_helper(
    stream: &mut (dyn DemuxStream + '_),
    start: i64,
    end: i64,
    bitrate: i64,
    align: i32,
    ctrl: DemuxControl<'_>,
) -> VlcResult<()> {
    let start_u64 = start.max(0) as u64;
    let resolved_end = if end > 0 {
        end as u64
    } else {
        stream.size().unwrap_or(0)
    };
    let align_u64 = if align > 1 { align as u64 } else { 1 };

    match ctrl {
        DemuxControl::GetPtsDelay(delay) => {
            *delay = stream.pts_delay()?;
            Ok(())
        }
        DemuxControl::CanSeek(can_seek) => {
            *can_seek = stream.can_seek();
            Ok(())
        }
        DemuxControl::CanPause(can_pause) => {
            *can_pause = stream.can_pause();
            Ok(())
        }
        DemuxControl::CanControlPace(can_pace) => {
            *can_pace = stream.can_control_pace();
            Ok(())
        }
        DemuxControl::SetPauseState(paused) => stream.set_pause_state(paused),
        DemuxControl::GetPosition(pos) => {
            let tell = stream.tell();
            if resolved_end > start_u64 {
                let raw = (tell.saturating_sub(start_u64)) as f64
                    / (resolved_end - start_u64) as f64;
                *pos = raw.clamp(0.0, 1.0);
            } else {
                *pos = 0.0;
            }
            Ok(())
        }
        DemuxControl::SetPosition { position, .. } => {
            if !stream.can_seek() || resolved_end <= start_u64 {
                return Err(VlcError::Unsupported(
                    "stream cannot seek or length unknown".to_string(),
                ));
            }
            let clamped = if position.is_nan() {
                0.0
            } else {
                position.clamp(0.0, 1.0)
            };
            let span = (resolved_end - start_u64) as f64;
            let mut offset = start_u64 + (clamped * span).round() as u64;
            if align_u64 > 1 {
                let rel = offset.saturating_sub(start_u64);
                offset = start_u64 + (rel / align_u64) * align_u64;
            }
            if offset > resolved_end {
                offset = resolved_end;
            }
            stream.seek(offset)
        }
        DemuxControl::GetLength(length) => {
            if bitrate > 0 && resolved_end > start_u64 {
                let bytes = (resolved_end - start_u64) as i128;
                let ticks = (bytes * 8 * CLOCK_FREQ as i128) / (bitrate as i128);
                *length = ticks.clamp(0, i64::MAX as i128) as VlcTick;
            } else {
                *length = 0;
            }
            Ok(())
        }
        DemuxControl::GetTime { time, live } => {
            if let Some(is_live) = live {
                *is_live = false;
            }
            if bitrate > 0 {
                let tell = stream.tell();
                let bytes = tell.saturating_sub(start_u64) as i128;
                let ticks = (bytes * 8 * CLOCK_FREQ as i128) / (bitrate as i128);
                *time = ticks.clamp(0, i64::MAX as i128) as VlcTick;
                Ok(())
            } else {
                *time = 0;
                Err(VlcError::Generic("bitrate unknown for time calculation".to_string()))
            }
        }
        DemuxControl::SetTime { time, .. } => {
            if bitrate <= 0 || !stream.can_seek() {
                return Err(VlcError::Unsupported(
                    "cannot seek by time without bitrate and seekable stream".to_string(),
                ));
            }
            let safe_time = time.max(0) as i128;
            let rel_bytes = (safe_time * bitrate as i128) / (8 * CLOCK_FREQ as i128);
            let mut offset = start_u64.saturating_add(rel_bytes.max(0) as u64);
            if align_u64 > 1 {
                let rel = offset.saturating_sub(start_u64);
                offset = start_u64 + (rel / align_u64) * align_u64;
            }
            if resolved_end > start_u64 && offset > resolved_end {
                offset = resolved_end;
            }
            stream.seek(offset)
        }
        _ => Err(VlcError::Unsupported(format!(
            "unsupported demux helper query {:?}",
            ctrl.query()
        ))),
    }
}

// ============================================================================
// Miscellaneous helpers for demuxers (vlc_demux_* inline wrappers)
// ============================================================================

pub fn vlc_demux_can_seek(demux: &mut Demux) -> bool {
    let mut can_seek = false;
    let _ = demux.control(DemuxControl::CanSeek(&mut can_seek));
    can_seek
}

pub fn vlc_demux_can_pause(demux: &mut Demux) -> bool {
    let mut can_pause = false;
    let _ = demux.control(DemuxControl::CanPause(&mut can_pause));
    can_pause
}

pub fn vlc_demux_can_pace(demux: &mut Demux) -> bool {
    let mut can_control_pace = false;
    let _ = demux.control(DemuxControl::CanControlPace(&mut can_control_pace));
    can_control_pace
}

pub fn vlc_demux_can_rate(demux: &mut Demux) -> bool {
    let mut can_control_rate = false;
    let _ = demux.control(DemuxControl::CanControlRate(&mut can_control_rate));
    can_control_rate
}

pub fn vlc_demux_can_record(demux: &mut Demux) -> bool {
    let mut can_record = false;
    let _ = demux.control(DemuxControl::CanRecord(&mut can_record));
    can_record
}

pub fn vlc_demux_has_unsupported_meta(demux: &mut Demux) -> bool {
    let mut has_unsupported = false;
    let _ = demux.control(DemuxControl::HasUnsupportedMeta(&mut has_unsupported));
    has_unsupported
}

pub fn vlc_demux_get_pts_delay(demux: &mut Demux) -> VlcResult<VlcTick> {
    let mut pts_delay = 0;
    demux.control(DemuxControl::GetPtsDelay(&mut pts_delay))?;
    Ok(pts_delay)
}

pub fn vlc_demux_get_seekpoint(demux: &mut Demux) -> VlcResult<i32> {
    let mut seekpoint = 0;
    demux.control(DemuxControl::GetSeekpoint(&mut seekpoint))?;
    Ok(seekpoint)
}

pub fn vlc_demux_get_signal(demux: &mut Demux) -> VlcResult<(f64, f64)> {
    let mut quality = 0.0;
    let mut strength = 0.0;
    demux.control(DemuxControl::GetSignal {
        quality: &mut quality,
        strength: &mut strength,
    })?;
    Ok((quality, strength))
}

pub fn vlc_demux_get_title(demux: &mut Demux) -> VlcResult<i32> {
    let mut title = 0;
    demux.control(DemuxControl::GetTitle(&mut title))?;
    Ok(title)
}

pub fn vlc_demux_get_meta(demux: &mut Demux, meta: &mut VlcMeta) -> VlcResult<()> {
    demux.control(DemuxControl::GetMeta(meta))
}

pub fn vlc_demux_get_type(demux: &mut Demux) -> VlcResult<i32> {
    let mut kind = 0;
    demux.control(DemuxControl::GetType(&mut kind))?;
    Ok(kind)
}

pub fn vlc_demux_get_title_info(demux: &mut Demux) -> VlcResult<DemuxTitleInfo> {
    let mut info = DemuxTitleInfo::default();
    demux.control(DemuxControl::GetTitleInfo(&mut info))?;
    Ok(info)
}

pub fn vlc_demux_get_position(demux: &mut Demux) -> VlcResult<f64> {
    let mut pos = 0.0;
    demux.control(DemuxControl::GetPosition(&mut pos))?;
    Ok(pos)
}

pub fn vlc_demux_get_length(demux: &mut Demux) -> VlcResult<VlcTick> {
    let mut len = 0;
    demux.control(DemuxControl::GetLength(&mut len))?;
    Ok(len)
}

pub fn vlc_demux_get_time(demux: &mut Demux) -> VlcResult<VlcTick> {
    let mut time = 0;
    demux.control(DemuxControl::GetTime {
        time: &mut time,
        live: None,
    })?;
    Ok(time)
}

pub fn vlc_demux_get_normal_time(demux: &mut Demux) -> VlcResult<VlcTick> {
    let mut normal_time = 0;
    demux.control(DemuxControl::GetNormalTime(&mut normal_time))?;
    Ok(normal_time)
}

pub fn vlc_demux_get_fps(demux: &mut Demux) -> VlcResult<f64> {
    let mut fps = 0.0;
    demux.control(DemuxControl::GetFps(&mut fps))?;
    Ok(fps)
}

pub fn vlc_demux_get_attachments(demux: &mut Demux) -> VlcResult<Vec<InputAttachment>> {
    let mut attachments = Vec::new();
    demux.control(DemuxControl::GetAttachments(&mut attachments))?;
    Ok(attachments)
}

pub fn vlc_demux_set_pause_state(demux: &mut Demux, pause_state: bool) -> VlcResult<()> {
    demux.control(DemuxControl::SetPauseState(pause_state))
}

pub fn vlc_demux_set_seekpoint(demux: &mut Demux, seekpoint: i32) -> VlcResult<()> {
    demux.control(DemuxControl::SetSeekpoint(seekpoint))
}

pub fn vlc_demux_set_title(demux: &mut Demux, title: i32) -> VlcResult<()> {
    demux.control(DemuxControl::SetTitle(title))
}

pub fn vlc_demux_set_rate(demux: &mut Demux, rate: &mut f32) -> VlcResult<()> {
    demux.control(DemuxControl::SetRate(rate))
}

pub fn vlc_demux_set_record_state(
    demux: &mut Demux,
    record_state: bool,
    dir_path: Option<&str>,
    ext: Option<&str>,
) -> VlcResult<()> {
    demux.control(DemuxControl::SetRecordState {
        enabled: record_state,
        dir_path,
        ext,
    })
}

pub fn vlc_demux_nav_activate(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::NavActivate)
}

pub fn vlc_demux_nav_up(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::NavUp)
}

pub fn vlc_demux_nav_down(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::NavDown)
}

pub fn vlc_demux_nav_left(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::NavLeft)
}

pub fn vlc_demux_nav_right(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::NavRight)
}

pub fn vlc_demux_nav_popup(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::NavPopup)
}

pub fn vlc_demux_nav_menu(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::NavMenu)
}

pub fn vlc_demux_filter_enable(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::FilterEnable)
}

pub fn vlc_demux_filter_disable(demux: &mut Demux) -> VlcResult<()> {
    demux.control(DemuxControl::FilterDisable)
}

/// Polls title and seekpoint from the demuxer's underlying stream and sets
/// `INPUT_UPDATE_TITLE` / `INPUT_UPDATE_SEEKPOINT` in `updatep` when changed
/// (`demux_UpdateTitleFromStream`).
pub fn demux_update_title_from_stream(
    demux: &Demux,
    titlep: &mut i32,
    seekpointp: &mut i32,
    updatep: &mut u32,
) {
    let Some(stream) = demux.stream.as_deref() else {
        return;
    };

    if let Ok(title) = stream.stream_title() {
        if title as i32 != *titlep {
            *titlep = title as i32;
            *updatep |= INPUT_UPDATE_TITLE;
        }
    }

    if let Ok(seekpoint) = stream.stream_seekpoint() {
        if seekpoint as i32 != *seekpointp {
            *seekpointp = seekpoint as i32;
            *updatep |= INPUT_UPDATE_SEEKPOINT;
        }
    }
}

/// Checks whether the demuxer's filepath or location ends with `extension` (case-insensitive),
/// matching `demux_IsPathExtension` (including the leading `.`, e.g. `".mkv"`).
pub fn demux_is_path_extension(demux: &Demux, extension: &str) -> bool {
    let Some(name) = demux.filepath.as_deref().or(demux.location.as_deref()) else {
        return false;
    };
    let Some(dot_idx) = name.rfind('.') else {
        return false;
    };
    name[dot_idx..].eq_ignore_ascii_case(extension)
}

/// Checks whether the underlying stream has the given MIME content type (`demux_IsContentType`).
pub fn demux_is_content_type(demux: &Demux, content_type: &str) -> bool {
    demux
        .stream
        .as_deref()
        .is_some_and(|s| s.is_mime_type(content_type))
}

/// Checks whether this demuxer was explicitly forced under `name` (`demux_IsForced`).
pub fn demux_is_forced(demux: &Demux, name: &str) -> bool {
    demux.module_name.as_deref() == Some(name)
}

/// Clamps `pos` to `[0.0, 1.0]` and issues `DEMUX_SET_POSITION` (`demux_SetPosition`).
pub fn demux_set_position(demux: &mut Demux, pos: f64, precise: bool) -> VlcResult<()> {
    let clamped = if pos < 0.0 || pos.is_nan() {
        0.0
    } else if pos > 1.0 {
        1.0
    } else {
        pos
    };
    demux.control(DemuxControl::SetPosition {
        position: clamped,
        precise,
    })
}

/// Clamps negative `time` to `0` and issues `DEMUX_SET_TIME` (`demux_SetTime`).
pub fn demux_set_time(demux: &mut Demux, time: VlcTick, precise: bool) -> VlcResult<()> {
    let clamped = time.max(0);
    demux.control(DemuxControl::SetTime {
        time: clamped,
        precise,
    })
}

// ============================================================================
// Packetizer creation/destruction (`demux_PacketizerNew` / `demux_PacketizerDestroy`)
// ============================================================================

/// Creates a packetizer suitable for a demuxer that parses an elementary stream
/// (`demux_PacketizerNew`).
pub fn demux_packetizer_new(
    format: DemuxEsFormat,
    module_msg: &str,
) -> VlcResult<DemuxPacketizer> {
    if format.codec == VlcFourcc::default() {
        return Err(VlcError::InvalidArg(format!(
            "cannot create packetizer ({module_msg}) with null fourcc"
        )));
    }
    Ok(DemuxPacketizer {
        format,
        module_name: module_msg.to_string(),
        active: true,
    })
}

/// Destroys a packetizer created by `demux_packetizer_new` (`demux_PacketizerDestroy`).
pub fn demux_packetizer_destroy(mut packetizer: DemuxPacketizer) {
    packetizer.active = false;
    packetizer.format.extra.clear();
}

// ============================================================================
// Chained demultiplexer (`vlc_demux_chained_t`)
// ============================================================================

#[derive(Debug, Default)]
struct ChainedFifoState {
    queue: VecDeque<u8>,
    eof: bool,
    total_read: u64,
    last_time: VlcTick,
}

/// FIFO-backed `DemuxStream` given to the worker thread of a `VlcDemuxChained`.
pub struct ChainedStreamReader {
    shared: Arc<(Mutex<ChainedFifoState>, Condvar)>,
}

impl DemuxStream for ChainedStreamReader {
    fn tell(&self) -> u64 {
        let guard = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.total_read
    }

    fn size(&self) -> Option<u64> {
        None
    }

    fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "chained demuxer FIFO stream is not seekable".to_string(),
        ))
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut guard = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        while guard.queue.is_empty() && !guard.eof {
            guard = self.shared.1.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        if guard.queue.is_empty() && guard.eof {
            return Ok(0);
        }
        let n = buf.len().min(guard.queue.len());
        for slot in buf.iter_mut().take(n) {
            *slot = guard.queue.pop_front().unwrap_or(0);
        }
        guard.total_read += n as u64;
        Ok(n)
    }

    fn can_seek(&self) -> bool {
        false
    }

    fn can_pause(&self) -> bool {
        false
    }

    fn can_control_pace(&self) -> bool {
        false
    }
}

/// Chained demultiplexer (`vlc_demux_chained_t`).
///
/// Runs a subordinate demuxer asynchronously in a dedicated worker thread fed by
/// an in-memory byte FIFO via `send` (`vlc_demux_chained_Send`).
pub struct VlcDemuxChained {
    name: String,
    shared: Arc<(Mutex<ChainedFifoState>, Condvar)>,
    worker: Option<JoinHandle<()>>,
}

impl VlcDemuxChained {
    /// Creates and starts a chained demuxer thread (`vlc_demux_chained_New`).
    ///
    /// `builder` constructs the inner `Demux` from the FIFO `ChainedStreamReader`.
    pub fn new<F>(name: impl Into<String>, builder: F) -> VlcResult<Self>
    where
        F: FnOnce(ChainedStreamReader) -> VlcResult<Demux> + Send + 'static,
    {
        let name = name.into();
        let shared = Arc::new((Mutex::new(ChainedFifoState::default()), Condvar::new()));
        let reader = ChainedStreamReader {
            shared: Arc::clone(&shared),
        };
        let thread_shared = Arc::clone(&shared);

        let worker = thread::Builder::new()
            .name(format!("vlc-chained-{name}"))
            .spawn(move || {
                let Ok(mut demux) = builder(reader) else {
                    return;
                };
                loop {
                    match demux.demux() {
                        DemuxStatus::Success | DemuxStatus::Buffering => {
                            let mut t: VlcTick = 0;
                            if demux
                                .control(DemuxControl::GetTime {
                                    time: &mut t,
                                    live: None,
                                })
                                .is_ok()
                            {
                                let mut guard =
                                    thread_shared.0.lock().unwrap_or_else(|e| e.into_inner());
                                guard.last_time = t;
                            }
                        }
                        DemuxStatus::Eof | DemuxStatus::GenericError => break,
                    }
                }
            })
            .map_err(|e| VlcError::Generic(format!("failed to spawn chained demux thread: {e}")))?;

        Ok(Self {
            name,
            shared,
            worker: Some(worker),
        })
    }

    /// Returns the chained demux module name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Queues data for the chained demuxer to consume (`vlc_demux_chained_Send`).
    pub fn send(&self, block: VlcFrame) {
        if block.data.is_empty() {
            return;
        }
        let mut guard = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.eof {
            guard.queue.extend(block.data);
            self.shared.1.notify_all();
        }
    }

    /// Sends a control request to the chained demuxer (`vlc_demux_chained_Control`).
    ///
    /// As documented in `vlc_demux.h`, most demux controls cannot be executed
    /// synchronously across the FIFO thread boundary and return `VlcError::Generic`.
    pub fn control(&self, ctrl: DemuxControl<'_>) -> VlcResult<()> {
        match ctrl {
            DemuxControl::GetTime { time, live } => {
                let guard = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
                *time = guard.last_time;
                if let Some(is_live) = live {
                    *is_live = false;
                }
                Ok(())
            }
            _ => Err(VlcError::Generic(
                "control unsupported on asynchronous chained demuxer".to_string(),
            )),
        }
    }

    /// Signals end-of-stream and waits for the chained demuxer thread to exit (`vlc_demux_chained_Delete`).
    pub fn delete(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        {
            let mut guard = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
            guard.eof = true;
            self.shared.1.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for VlcDemuxChained {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Creates a chained demuxer (`vlc_demux_chained_New`).
pub fn vlc_demux_chained_new<F>(name: &str, builder: F) -> VlcResult<VlcDemuxChained>
where
    F: FnOnce(ChainedStreamReader) -> VlcResult<Demux> + Send + 'static,
{
    VlcDemuxChained::new(name, builder)
}

/// Destroys a chained demuxer (`vlc_demux_chained_Delete`).
pub fn vlc_demux_chained_delete(chained: VlcDemuxChained) {
    chained.delete();
}

/// Queues a frame/block into a chained demuxer (`vlc_demux_chained_Send`).
pub fn vlc_demux_chained_send(chained: &VlcDemuxChained, block: VlcFrame) {
    chained.send(block);
}

/// Sends a control request to a chained demuxer (`vlc_demux_chained_Control`).
pub fn vlc_demux_chained_control(
    chained: &VlcDemuxChained,
    ctrl: DemuxControl<'_>,
) -> VlcResult<()> {
    chained.control(ctrl)
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyDemux {
        packets_left: usize,
        paused: bool,
        rate: f32,
        flags: DemuxUpdateFlags,
    }

    impl Default for DummyDemux {
        fn default() -> Self {
            Self {
                packets_left: 2,
                paused: false,
                rate: 1.0,
                flags: DemuxUpdateFlags(INPUT_UPDATE_TITLE | INPUT_UPDATE_META),
            }
        }
    }

    impl DemuxHandler for DummyDemux {
        fn demux(&mut self, stream: Option<&mut (dyn DemuxStream + '_)>) -> DemuxStatus {
            if self.packets_left == 0 {
                return DemuxStatus::Eof;
            }
            self.packets_left -= 1;
            if let Some(s) = stream {
                let mut buf = [0u8; 4];
                let _ = s.read(&mut buf);
            }
            DemuxStatus::Success
        }

        fn control(
            &mut self,
            stream: Option<&mut (dyn DemuxStream + '_)>,
            ctrl: DemuxControl<'_>,
        ) -> VlcResult<()> {
            match ctrl {
                DemuxControl::TestAndClearFlags(mask) => {
                    *mask = self.flags.test_and_clear(*mask);
                    Ok(())
                }
                DemuxControl::SetPauseState(p) => {
                    self.paused = p;
                    Ok(())
                }
                DemuxControl::SetRate(r) => {
                    *r = (*r).clamp(0.25, 4.0);
                    self.rate = *r;
                    Ok(())
                }
                other => {
                    if let Some(s) = stream {
                        demux_va_control_helper(s, 0, 1000, 8000, 4, other)
                    } else {
                        Err(VlcError::Unsupported("no stream".to_string()))
                    }
                }
            }
        }
    }

    #[test]
    fn test_demux_status_and_query_constants() {
        assert_eq!(DemuxStatus::from_i32(VLC_DEMUXER_EOF), Some(DemuxStatus::Eof));
        assert_eq!(
            DemuxStatus::from_i32(VLC_DEMUXER_EGENERIC),
            Some(DemuxStatus::GenericError)
        );
        assert_eq!(
            DemuxStatus::from_i32(VLC_DEMUXER_SUCCESS),
            Some(DemuxStatus::Success)
        );
        assert_eq!(
            DemuxStatus::from_i32(VLC_DEMUXER_BUFFERING),
            Some(DemuxStatus::Buffering)
        );
        assert_eq!(DemuxStatus::from_i32(99), None);

        assert_eq!(DemuxQuery::CanPause as i32, 0x002);
        assert_eq!(DemuxQuery::GetPtsDelay as i32, 0x101);
        assert_eq!(DemuxQuery::SetPauseState as i32, 0x200);
        assert_eq!(DemuxQuery::GetPosition as i32, 0x300);
        assert_eq!(DemuxQuery::FilterDisable as i32, 0x31c);
        assert_eq!(DemuxQuery::from_i32(0x303), Some(DemuxQuery::GetTime));
        assert_eq!(add_file_extension("mkv"), "ext-mkv");
    }

    #[test]
    fn test_va_control_helper_position_time_and_clamping() {
        let data = vec![0xAAu8; 1000];
        let stream = MemoryDemuxStream::new(data).with_mime_type("video/mp4");
        let mut demux = demux_new(
            Some("mp4"),
            Some("file:///movie.MKV"),
            Some(Box::new(stream)),
            None,
            Box::new(DummyDemux::default()),
        );
        demux.set_filepath(Some("/media/sample.MKV"));

        assert!(demux_is_path_extension(&demux, ".mkv"));
        assert!(!demux_is_path_extension(&demux, ".mp4"));
        assert!(demux_is_content_type(&demux, "VIDEO/MP4"));
        assert!(demux_is_forced(&demux, "mp4"));

        // 1000 bytes at 8000 bps = 1 second = CLOCK_FREQ ticks
        let len = vlc_demux_get_length(&mut demux).unwrap();
        assert_eq!(len, CLOCK_FREQ);

        // Position clamping > 1.0 seeks to end (1000) and alignment 4 keeps it aligned
        demux_set_position(&mut demux, 1.5, true).unwrap();
        let pos = vlc_demux_get_position(&mut demux).unwrap();
        assert!((pos - 1.0).abs() < 1e-9);

        // Negative time clamps to 0
        demux_set_time(&mut demux, -500, false).unwrap();
        assert_eq!(vlc_demux_get_time(&mut demux).unwrap(), 0);

        // Seek to 0.501s -> 501 bytes -> aligned down to 500 bytes (align=4) -> 0.5s
        demux_set_time(&mut demux, vlc_tick_from_ms(501), true).unwrap();
        assert_eq!(vlc_demux_get_time(&mut demux).unwrap(), vlc_tick_from_ms(500));
    }

    #[test]
    fn test_update_title_and_flags_clear() {
        let stream = MemoryDemuxStream::new(vec![1, 2, 3, 4, 5, 6, 7, 8])
            .with_title_and_seekpoint(2, 5);
        let mut demux = demux_new(
            Some("ts"),
            None,
            Some(Box::new(stream)),
            None,
            Box::new(DummyDemux::default()),
        );

        let mut title = 0;
        let mut seekpoint = 0;
        let mut update = 0;
        demux_update_title_from_stream(&demux, &mut title, &mut seekpoint, &mut update);
        assert_eq!(title, 2);
        assert_eq!(seekpoint, 5);
        assert_eq!(update, INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT);

        let mut mask = INPUT_UPDATE_TITLE;
        demux_control(&mut demux, DemuxControl::TestAndClearFlags(&mut mask)).unwrap();
        assert_eq!(mask, INPUT_UPDATE_TITLE);

        let mut mask_again = INPUT_UPDATE_TITLE | INPUT_UPDATE_META;
        demux_control(&mut demux, DemuxControl::TestAndClearFlags(&mut mask_again)).unwrap();
        assert_eq!(mask_again, INPUT_UPDATE_META);
    }

    #[test]
    fn test_chained_demux_fifo_and_shutdown() {
        struct FifoSumDemux {
            total_bytes: usize,
        }

        impl DemuxHandler for FifoSumDemux {
            fn demux(&mut self, stream: Option<&mut (dyn DemuxStream + '_)>) -> DemuxStatus {
                let Some(s) = stream else {
                    return DemuxStatus::GenericError;
                };
                let mut buf = [0u8; 4];
                match s.read(&mut buf) {
                    Ok(0) => DemuxStatus::Eof,
                    Ok(n) => {
                        self.total_bytes += n;
                        DemuxStatus::Success
                    }
                    Err(_) => DemuxStatus::GenericError,
                }
            }

            fn control(
                &mut self,
                _stream: Option<&mut (dyn DemuxStream + '_)>,
                ctrl: DemuxControl<'_>,
            ) -> VlcResult<()> {
                match ctrl {
                    DemuxControl::GetTime { time, live } => {
                        *time = vlc_tick_from_ms(self.total_bytes as i64);
                        if let Some(l) = live {
                            *l = false;
                        }
                        Ok(())
                    }
                    _ => Err(VlcError::Unsupported("unsupported".to_string())),
                }
            }
        }

        let chained = vlc_demux_chained_new("ts", |reader| {
            Ok(demux_new(
                Some("ts"),
                None,
                Some(Box::new(reader)),
                None,
                Box::new(FifoSumDemux { total_bytes: 0 }),
            ))
        })
        .unwrap();

        vlc_demux_chained_send(&chained, VlcFrame::new(vec![1, 2, 3, 4, 5]));
        // Unsupported synchronous controls return VlcError::Generic per header contract.
        let mut can_seek = false;
        assert!(matches!(
            vlc_demux_chained_control(&chained, DemuxControl::CanSeek(&mut can_seek)),
            Err(VlcError::Generic(_))
        ));

        vlc_demux_chained_delete(chained);
    }

    #[test]
    fn test_packetizer_lifecycle_and_demux_controls() {
        let fmt = DemuxEsFormat {
            category: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"h264"),
            id: 1,
            ..DemuxEsFormat::default()
        };
        let pkt = demux_packetizer_new(fmt, "h264 packetizer").unwrap();
        assert!(pkt.active);
        assert_eq!(pkt.format.codec, VlcFourcc::from_bytes(*b"h264"));
        demux_packetizer_destroy(pkt);

        let invalid_fmt = DemuxEsFormat::default();
        assert!(demux_packetizer_new(invalid_fmt, "bad").is_err());

        let mut handler = DummyDemux::default();
        assert_eq!(handler.demux(None), DemuxStatus::Success);
        handler.control(None, DemuxControl::SetPauseState(true)).unwrap();
        assert!(handler.paused);
        let mut rate = 8.0_f32;
        handler.control(None, DemuxControl::SetRate(&mut rate)).unwrap();
        assert_eq!(rate, 4.0);
        assert_eq!(handler.rate, 4.0);

        let mut mem = MemoryDemuxStream::new(vec![0u8; 16]);
        mem.set_pause_state(true).unwrap();
        assert!(mem.is_paused());
    }
}
