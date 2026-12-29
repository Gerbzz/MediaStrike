//! Pure-Rust port of `videolan/vlc` `include/vlc_stream.h`
//! (Stream between access and demux descriptor and methods).
//!
//! Upstream provenance:
//! - File: `include/vlc_stream.h` (~747 LOC)
//! - Copyright (C) 1999-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Possible commands to send to `vlc_stream_control` (`enum stream_query_e`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamQuery {
    /* capabilities */
    /// `arg1=(bool *)` `res=cannot fail`
    CanSeek = 0,
    /// `arg1=(bool *)` `res=cannot fail`
    CanFastSeek = 1,
    /// `arg1=(bool *)` `res=cannot fail`
    CanPause = 2,
    /// `arg1=(bool *)` `res=cannot fail`
    CanControlPace = 3,
    /// `arg1=(bool *)` `res=can fail`
    CanDownload = 4,

    /// `arg1=(uint64_t *)` `res=can fail`
    GetSize = 6,
    /// `arg1=(uint64_t *)` `res=can fail` — Returns last modified time in seconds since epoch.
    GetMTime = 7,

    /// `arg1=(vlc_tick_t *)` `res=cannot fail`
    GetPtsDelay = 0x101,
    /// `arg1=(input_title_t ***)` `arg2=(int *)` `res=can fail`
    GetTitleInfo = 0x102,
    /// `arg1=(unsigned *)` `res=can fail`
    GetTitle = 0x103,
    /// `arg1=(unsigned *)` `res=can fail`
    GetSeekpoint = 0x104,
    /// `arg1=(vlc_meta_t *)` `res=can fail`
    GetMeta = 0x105,
    /// `arg1=(char **)` `res=can fail`
    GetContentType = 0x106,
    /// `arg1=(double *pf_quality)` `arg2=(double *pf_strength)` `res=can fail`
    GetSignal = 0x107,
    /// `arg1=(const block_t **)` `res=can fail`
    GetTags = 0x108,
    /// `arg1=(int *)` `res=can fail`
    GetType = 0x109,

    /// `arg1=(bool)` `res=can fail`
    SetPauseState = 0x200,
    /// `arg1=(int)` `res=can fail`
    SetTitle = 0x201,
    /// `arg1=(int)` `res=can fail`
    SetSeekpoint = 0x202,
    /// `arg1=bool`, `arg2=const char *dir_path`, `arg3=const char *psz_ext` `res=can fail`
    SetRecordState = 0x203,

    /// `arg1=(int i_private_data)` `arg2=(bool b_selected)` `res=can fail`
    SetPrivateIdState = 0x1000,
    /// `arg1=(void *)` (`en50221_capmt_info_t`)
    SetPrivateIdCa = 0x1001,
    /// `arg1=(int i_private_data)` `arg2=(bool *)` `res=can fail`
    GetPrivateIdState = 0x1002,
}

impl StreamQuery {
    /// Converts a raw integer `stream_query_e` discriminant into `StreamQuery`.
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::CanSeek),
            1 => Some(Self::CanFastSeek),
            2 => Some(Self::CanPause),
            3 => Some(Self::CanControlPace),
            4 => Some(Self::CanDownload),
            6 => Some(Self::GetSize),
            7 => Some(Self::GetMTime),
            0x101 => Some(Self::GetPtsDelay),
            0x102 => Some(Self::GetTitleInfo),
            0x103 => Some(Self::GetTitle),
            0x104 => Some(Self::GetSeekpoint),
            0x105 => Some(Self::GetMeta),
            0x106 => Some(Self::GetContentType),
            0x107 => Some(Self::GetSignal),
            0x108 => Some(Self::GetTags),
            0x109 => Some(Self::GetType),
            0x200 => Some(Self::SetPauseState),
            0x201 => Some(Self::SetTitle),
            0x202 => Some(Self::SetSeekpoint),
            0x203 => Some(Self::SetRecordState),
            0x1000 => Some(Self::SetPrivateIdState),
            0x1001 => Some(Self::SetPrivateIdCa),
            0x1002 => Some(Self::GetPrivateIdState),
            _ => None,
        }
    }

    pub const fn code(self) -> u32 {
        self as u32
    }
}

pub const STREAM_CAN_SEEK: u32 = StreamQuery::CanSeek as u32;
pub const STREAM_CAN_FASTSEEK: u32 = StreamQuery::CanFastSeek as u32;
pub const STREAM_CAN_PAUSE: u32 = StreamQuery::CanPause as u32;
pub const STREAM_CAN_CONTROL_PACE: u32 = StreamQuery::CanControlPace as u32;
pub const STREAM_CAN_DOWNLOAD: u32 = StreamQuery::CanDownload as u32;
pub const STREAM_GET_SIZE: u32 = StreamQuery::GetSize as u32;
pub const STREAM_GET_MTIME: u32 = StreamQuery::GetMTime as u32;
pub const STREAM_GET_PTS_DELAY: u32 = StreamQuery::GetPtsDelay as u32;
pub const STREAM_GET_TITLE_INFO: u32 = StreamQuery::GetTitleInfo as u32;
pub const STREAM_GET_TITLE: u32 = StreamQuery::GetTitle as u32;
pub const STREAM_GET_SEEKPOINT: u32 = StreamQuery::GetSeekpoint as u32;
pub const STREAM_GET_META: u32 = StreamQuery::GetMeta as u32;
pub const STREAM_GET_CONTENT_TYPE: u32 = StreamQuery::GetContentType as u32;
pub const STREAM_GET_SIGNAL: u32 = StreamQuery::GetSignal as u32;
pub const STREAM_GET_TAGS: u32 = StreamQuery::GetTags as u32;
pub const STREAM_GET_TYPE: u32 = StreamQuery::GetType as u32;
pub const STREAM_SET_PAUSE_STATE: u32 = StreamQuery::SetPauseState as u32;
pub const STREAM_SET_TITLE: u32 = StreamQuery::SetTitle as u32;
pub const STREAM_SET_SEEKPOINT: u32 = StreamQuery::SetSeekpoint as u32;
pub const STREAM_SET_RECORD_STATE: u32 = StreamQuery::SetRecordState as u32;
pub const STREAM_SET_PRIVATE_ID_STATE: u32 = StreamQuery::SetPrivateIdState as u32;
pub const STREAM_SET_PRIVATE_ID_CA: u32 = StreamQuery::SetPrivateIdCa as u32;
pub const STREAM_GET_PRIVATE_ID_STATE: u32 = StreamQuery::GetPrivateIdState as u32;

/// Signal quality and strength reported by `STREAM_GET_SIGNAL`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct StreamSignal {
    pub quality: f64,
    pub strength: f64,
}

/// Seekpoint descriptor (`seekpoint_t` subset used by `stream_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamSeekpoint {
    pub position: i64,
    pub time_offset: VlcTick,
    pub name: String,
}

/// Title descriptor (`input_title_t` subset used by `STREAM_GET_TITLE_INFO`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<StreamSeekpoint>,
}

/// Title info response returned by `STREAM_GET_TITLE_INFO` / `demux.get_title_info`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamTitleInfo {
    pub titles: Vec<StreamTitle>,
    pub title_offset: i32,
    pub seekpoint_offset: i32,
}

/// Attachment descriptor (`input_attachment_t` subset used by `demux.get_attachments`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamInputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Directory item tree node (`input_item_node_t` subset populated by `readdir`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamInputItemNode {
    pub name: String,
    pub uri: String,
    pub item_type: i32,
    pub children: Vec<StreamInputItemNode>,
}

impl StreamInputItemNode {
    pub fn new(name: impl Into<String>, uri: impl Into<String>, item_type: i32) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            item_type,
            children: Vec::new(),
        }
    }

    pub fn push_child(&mut self, child: StreamInputItemNode) {
        self.children.push(child);
    }
}

/// CA PMT payload (`en50221_capmt_info_t` representation for `STREAM_SET_PRIVATE_ID_CA`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamCaPmt {
    pub program_number: u16,
    pub raw_pmt: Vec<u8>,
}

/// Demuxer step status (`VLC_DEMUXER_*` return convention for `demux()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxStatus {
    /// Demuxed at least one packet/frame (`VLC_DEMUXER_SUCCESS = 1`).
    Success = 1,
    /// Reached end of demuxed stream (`VLC_DEMUXER_EOF = 0`).
    Eof = 0,
    /// Non-recoverable error (`VLC_DEMUXER_EGENERIC = -1`).
    Error = -1,
}

/// Type-safe control command & response payload mirroring `vlc_stream_Control`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControl {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    CanDownload,
    GetSize,
    GetMTime,
    GetPtsDelay,
    GetTitleInfo,
    GetTitle,
    GetSeekpoint,
    GetMeta,
    GetContentType,
    GetSignal,
    GetTags,
    GetType,
    SetPauseState(bool),
    SetTitle(i32),
    SetSeekpoint(i32),
    SetRecordState {
        enabled: bool,
        dir_path: Option<String>,
        ext: Option<String>,
    },
    SetPrivateIdState {
        priv_id: i32,
        selected: bool,
    },
    SetPrivateIdCa(StreamCaPmt),
    GetPrivateIdState {
        priv_id: i32,
    },
}

impl StreamControl {
    pub const fn query(&self) -> StreamQuery {
        match self {
            Self::CanSeek => StreamQuery::CanSeek,
            Self::CanFastSeek => StreamQuery::CanFastSeek,
            Self::CanPause => StreamQuery::CanPause,
            Self::CanControlPace => StreamQuery::CanControlPace,
            Self::CanDownload => StreamQuery::CanDownload,
            Self::GetSize => StreamQuery::GetSize,
            Self::GetMTime => StreamQuery::GetMTime,
            Self::GetPtsDelay => StreamQuery::GetPtsDelay,
            Self::GetTitleInfo => StreamQuery::GetTitleInfo,
            Self::GetTitle => StreamQuery::GetTitle,
            Self::GetSeekpoint => StreamQuery::GetSeekpoint,
            Self::GetMeta => StreamQuery::GetMeta,
            Self::GetContentType => StreamQuery::GetContentType,
            Self::GetSignal => StreamQuery::GetSignal,
            Self::GetTags => StreamQuery::GetTags,
            Self::GetType => StreamQuery::GetType,
            Self::SetPauseState(_) => StreamQuery::SetPauseState,
            Self::SetTitle(_) => StreamQuery::SetTitle,
            Self::SetSeekpoint(_) => StreamQuery::SetSeekpoint,
            Self::SetRecordState { .. } => StreamQuery::SetRecordState,
            Self::SetPrivateIdState { .. } => StreamQuery::SetPrivateIdState,
            Self::SetPrivateIdCa(_) => StreamQuery::SetPrivateIdCa,
            Self::GetPrivateIdState { .. } => StreamQuery::GetPrivateIdState,
        }
    }
}

/// Typed output of `vlc_stream_control`.
#[derive(Debug, Clone, PartialEq)]
pub enum StreamControlValue {
    Unit,
    Bool(bool),
    U32(u32),
    I32(i32),
    U64(u64),
    Tick(VlcTick),
    String(String),
    Signal(StreamSignal),
    Meta(VlcMeta),
    TitleInfo(StreamTitleInfo),
    Tags(VlcFrame),
}

/// Common operations shared by both byte-stream and demux arms of `struct vlc_stream_operations`.
pub trait VlcStreamBackend {
    /// Cannot fail (`can_seek`).
    fn can_seek(&mut self) -> bool {
        false
    }

    /// Cannot fail (`can_pause`).
    fn can_pause(&mut self) -> bool {
        false
    }

    /// Cannot fail (`can_control_pace`).
    fn can_control_pace(&mut self) -> bool {
        false
    }

    fn get_signal(&mut self) -> VlcResult<StreamSignal> {
        Err(VlcError::Unsupported("get_signal".to_string()))
    }

    fn get_meta(&mut self, _meta: &mut VlcMeta) -> VlcResult<()> {
        Err(VlcError::Unsupported("get_meta".to_string()))
    }

    fn get_type(&mut self) -> VlcResult<i32> {
        Err(VlcError::Unsupported("get_type".to_string()))
    }

    fn set_pause_state(&mut self, _paused: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_pause_state".to_string()))
    }

    fn set_seek_point(&mut self, _seekpoint: i32) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_seek_point".to_string()))
    }

    fn set_title(&mut self, _title: i32) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_title".to_string()))
    }

    fn close(&mut self) {}
}

/// Byte-stream operations (`vlc_stream_operations.stream`).
pub trait VlcByteStreamOps: VlcStreamBackend {
    fn can_fastseek(&mut self) -> bool {
        false
    }

    fn can_download(&mut self) -> VlcResult<bool> {
        Err(VlcError::Unsupported("can_download".to_string()))
    }

    /// Reads up to `buf.len()` bytes into `buf`.
    /// Returns `Ok(0)` on end of stream, or `Err(VlcError::Timeout)` / `Err(VlcError::Io(_))`
    /// when no data is available yet or an error occurs.
    fn read(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
        Err(VlcError::Unsupported("read".to_string()))
    }

    /// Reads a block of data; sets `*eof = true` on end of stream.
    fn block(&mut self, _eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        Err(VlcError::Unsupported("block".to_string()))
    }

    fn readdir(&mut self, _node: &mut StreamInputItemNode) -> VlcResult<()> {
        Err(VlcError::Unsupported("readdir".to_string()))
    }

    fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported("seek".to_string()))
    }

    fn get_title(&mut self) -> VlcResult<u32> {
        Err(VlcError::Unsupported("get_title".to_string()))
    }

    fn get_seekpoint(&mut self) -> VlcResult<u32> {
        Err(VlcError::Unsupported("get_seekpoint".to_string()))
    }

    fn get_size(&mut self) -> VlcResult<u64> {
        Err(VlcError::Unsupported("get_size".to_string()))
    }

    fn get_mtime(&mut self) -> VlcResult<u64> {
        Err(VlcError::Unsupported("get_mtime".to_string()))
    }

    fn get_title_info(&mut self) -> VlcResult<StreamTitleInfo> {
        Err(VlcError::Unsupported("get_title_info".to_string()))
    }

    fn get_content_type(&mut self) -> VlcResult<String> {
        Err(VlcError::Unsupported("get_content_type".to_string()))
    }

    fn get_tags(&mut self) -> VlcResult<VlcFrame> {
        Err(VlcError::Unsupported("get_tags".to_string()))
    }

    fn get_private_id_state(&mut self, _priv_id: i32) -> VlcResult<bool> {
        Err(VlcError::Unsupported("get_private_id_state".to_string()))
    }

    fn get_pts_delay(&mut self) -> VlcTick {
        0
    }

    fn set_record_state(
        &mut self,
        _enabled: bool,
        _dir_path: Option<&str>,
        _ext: Option<&str>,
    ) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_record_state".to_string()))
    }

    fn set_private_id_state(&mut self, _priv_id: i32, _selected: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_private_id_state".to_string()))
    }

    fn set_private_id_ca(&mut self, _ca: StreamCaPmt) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_private_id_ca".to_string()))
    }
}

/// Demuxer operations (`vlc_stream_operations.demux`).
pub trait VlcDemuxOps: VlcStreamBackend {
    fn can_record(&mut self) -> bool {
        false
    }

    fn can_control_rate(&mut self) -> bool {
        false
    }

    fn demux(&mut self) -> VlcResult<DemuxStatus> {
        Err(VlcError::Unsupported("demux".to_string()))
    }

    fn readdir(&mut self, _node: &mut StreamInputItemNode) -> VlcResult<()> {
        Err(VlcError::Unsupported("readdir".to_string()))
    }

    fn has_unsupported_meta(&mut self) -> bool {
        false
    }

    fn get_title(&mut self) -> VlcResult<i32> {
        Err(VlcError::Unsupported("get_title".to_string()))
    }

    fn get_seekpoint(&mut self) -> VlcResult<i32> {
        Err(VlcError::Unsupported("get_seekpoint".to_string()))
    }

    fn get_position(&mut self) -> f64 {
        0.0
    }

    fn get_length(&mut self) -> VlcTick {
        VLC_TICK_INVALID
    }

    fn get_time(&mut self) -> VlcTick {
        VLC_TICK_INVALID
    }

    fn get_normal_time(&mut self) -> VlcResult<VlcTick> {
        Err(VlcError::Unsupported("get_normal_time".to_string()))
    }

    fn get_title_info(&mut self) -> VlcResult<StreamTitleInfo> {
        Err(VlcError::Unsupported("get_title_info".to_string()))
    }

    fn get_fps(&mut self) -> VlcResult<f64> {
        Err(VlcError::Unsupported("get_fps".to_string()))
    }

    fn get_attachments(&mut self) -> VlcResult<Vec<StreamInputAttachment>> {
        Err(VlcError::Unsupported("get_attachments".to_string()))
    }

    fn get_pts_delay(&mut self) -> VlcResult<VlcTick> {
        Err(VlcError::Unsupported("get_pts_delay".to_string()))
    }

    fn set_position(&mut self, _pos: f64, _accurate: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_position".to_string()))
    }

    fn set_time(&mut self, _time: VlcTick, _accurate: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_time".to_string()))
    }

    fn set_next_demux_time(&mut self, _time: VlcTick) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_next_demux_time".to_string()))
    }

    fn set_record_state(&mut self, _enabled: bool, _dir_path: Option<&str>) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_record_state".to_string()))
    }

    fn set_rate(&mut self, _rate: &mut f32) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_rate".to_string()))
    }

    fn set_group_default(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_group_default".to_string()))
    }

    fn set_group_all(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_group_all".to_string()))
    }

    fn set_group_list(&mut self, _ids: &[i32]) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_group_list".to_string()))
    }

    fn set_es(&mut self, _id: i32) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_es".to_string()))
    }

    fn set_es_list(&mut self, _ids: &[i32]) -> VlcResult<()> {
        Err(VlcError::Unsupported("set_es_list".to_string()))
    }

    fn nav_activate(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("nav_activate".to_string()))
    }

    fn nav_up(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("nav_up".to_string()))
    }

    fn nav_down(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("nav_down".to_string()))
    }

    fn nav_left(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("nav_left".to_string()))
    }

    fn nav_right(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("nav_right".to_string()))
    }

    fn nav_popup(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("nav_popup".to_string()))
    }

    fn nav_menu(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("nav_menu".to_string()))
    }

    fn filter_enable(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("filter_enable".to_string()))
    }

    fn filter_disable(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("filter_disable".to_string()))
    }

    fn test_and_clear_flags(&mut self, _flags: &mut u32) -> VlcResult<()> {
        Err(VlcError::Unsupported("test_and_clear_flags".to_string()))
    }
}

/// Discriminated union corresponding to `vlc_stream_operations` (`stream` vs `demux`).
pub enum VlcStreamKind {
    Stream(Box<dyn VlcByteStreamOps + Send>),
    Demux(Box<dyn VlcDemuxOps + Send>),
}

/// Safe pure-Rust representation of `struct stream_t`.
pub struct VlcStream {
    /// Module/stream name (`psz_name`).
    pub name: String,
    /// Full URL or MRL (`psz_url`).
    pub url: Option<String>,
    /// Location (URL with the scheme stripped, `psz_location`).
    pub location: Option<String>,
    /// Local file path if applicable (`psz_filepath`).
    pub filepath: Option<String>,
    /// True if this access is used to preparse (`b_preparsing`).
    pub preparsing: bool,
    /// Optional input item identifier/URI associated with `p_input_item`.
    pub input_item_uri: Option<String>,
    /// Optional upstream byte stream or demuxer (`stream_t *s`).
    pub source: Option<Box<VlcStream>>,
    /// Stream or demuxer operations (`ops`).
    pub ops: VlcStreamKind,

    offset: u64,
    eof: bool,
    peek_buf: Vec<u8>,
    closed: bool,
}

impl Drop for VlcStream {
    fn drop(&mut self) {
        self.close_internal();
    }
}

impl VlcStream {
    /// Allocates and initializes a stream (`vlc_stream_CommonNew`).
    pub fn common_new(name: impl Into<String>, ops: VlcStreamKind) -> Self {
        Self {
            name: name.into(),
            url: None,
            location: None,
            filepath: None,
            preparsing: false,
            input_item_uri: None,
            source: None,
            ops,
            offset: 0,
            eof: false,
            peek_buf: Vec::new(),
            closed: false,
        }
    }

    /// Creates a byte stream from a `VlcByteStreamOps` implementation.
    pub fn from_byte_stream<B>(name: impl Into<String>, backend: B) -> Self
    where
        B: VlcByteStreamOps + Send + 'static,
    {
        Self::common_new(name, VlcStreamKind::Stream(Box::new(backend)))
    }

    /// Creates a demuxer stream from a `VlcDemuxOps` implementation.
    pub fn from_demux<D>(name: impl Into<String>, demux: D) -> Self
    where
        D: VlcDemuxOps + Send + 'static,
    {
        Self::common_new(name, VlcStreamKind::Demux(Box::new(demux)))
    }

    /// Sets `url` and automatically derives `location` (scheme stripped at `"://"`).
    pub fn set_url(&mut self, url: impl Into<String>) {
        let u = url.into();
        self.location = strip_url_scheme(&u).map(ToString::to_string);
        self.url = Some(u);
    }

    /// Closes the stream backend idempotently (`vlc_stream_Delete`).
    pub fn delete(mut self) {
        self.close_internal();
    }

    fn close_internal(&mut self) {
        if !self.closed {
            self.closed = true;
            match &mut self.ops {
                VlcStreamKind::Stream(s) => s.close(),
                VlcStreamKind::Demux(d) => d.close(),
            }
        }
    }

    fn byte_ops_mut(&mut self) -> VlcResult<&mut (dyn VlcByteStreamOps + Send)> {
        match &mut self.ops {
            VlcStreamKind::Stream(s) => Ok(s.as_mut()),
            VlcStreamKind::Demux(_) => Err(VlcError::Unsupported(
                "byte-stream operation called on demuxer".to_string(),
            )),
        }
    }

    fn demux_ops_mut(&mut self) -> VlcResult<&mut (dyn VlcDemuxOps + Send)> {
        match &mut self.ops {
            VlcStreamKind::Demux(d) => Ok(d.as_mut()),
            VlcStreamKind::Stream(_) => Err(VlcError::Unsupported(
                "demux operation called on byte stream".to_string(),
            )),
        }
    }

    fn backend_mut(&mut self) -> &mut dyn VlcStreamBackend {
        match &mut self.ops {
            VlcStreamKind::Stream(s) => s.as_mut(),
            VlcStreamKind::Demux(d) => d.as_mut(),
        }
    }

    /// Reads at most `buf.len()` bytes via the backend `read` or `block` callback.
    fn pull_backend(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let read_res = self.byte_ops_mut()?.read(buf);
        match read_res {
            Ok(n) => Ok(n),
            Err(VlcError::Unsupported(_)) => {
                let mut blk_eof = false;
                let blk_res = self.byte_ops_mut()?.block(&mut blk_eof)?;
                match blk_res {
                    Some(frame) if !frame.data.is_empty() => {
                        let n = buf.len().min(frame.data.len());
                        buf[..n].copy_from_slice(&frame.data[..n]);
                        if n < frame.data.len() {
                            // Keep unread tail in peek buffer so no bytes are lost.
                            self.peek_buf.extend_from_slice(&frame.data[n..]);
                        }
                        Ok(n)
                    }
                    _ => Ok(0),
                }
            }
            Err(e) => Err(e),
        }
    }

    /// Reads exact number of bytes (`buf.len()`) unless EOF or fatal error occurs (`vlc_stream_Read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut total = 0usize;

        if !self.peek_buf.is_empty() {
            let take = buf.len().min(self.peek_buf.len());
            buf[..take].copy_from_slice(&self.peek_buf[..take]);
            self.peek_buf.drain(..take);
            self.offset = self.offset.saturating_add(take as u64);
            total += take;
            if total == buf.len() {
                return Ok(total);
            }
        }

        while total < buf.len() {
            // If a previous block pull populated peek_buf, consume from it first.
            if !self.peek_buf.is_empty() {
                let take = (buf.len() - total).min(self.peek_buf.len());
                buf[total..total + take].copy_from_slice(&self.peek_buf[..take]);
                self.peek_buf.drain(..take);
                self.offset = self.offset.saturating_add(take as u64);
                total += take;
                continue;
            }
            match self.pull_backend(&mut buf[total..]) {
                Ok(0) => {
                    self.eof = true;
                    break;
                }
                Ok(n) => {
                    self.offset = self.offset.saturating_add(n as u64);
                    total += n;
                }
                Err(e) => return Err(e),
            }
        }

        Ok(total)
    }

    /// Skips `len` forward bytes even on non-seekable streams (`vlc_stream_Read(s, NULL, len)`).
    pub fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let mut remaining = len;
        let mut skipped = 0usize;

        if !self.peek_buf.is_empty() {
            let take = remaining.min(self.peek_buf.len());
            self.peek_buf.drain(..take);
            self.offset = self.offset.saturating_add(take as u64);
            skipped += take;
            remaining -= take;
        }

        let mut scratch = [0u8; 4096];
        while remaining > 0 {
            let chunk = remaining.min(scratch.len());
            match self.read(&mut scratch[..chunk]) {
                Ok(0) => break,
                Ok(n) => {
                    skipped += n;
                    remaining -= n;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(skipped)
    }

    /// Reads currently available data without waiting for full `buf.len()` (`vlc_stream_ReadPartial`).
    pub fn read_partial(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if !self.peek_buf.is_empty() {
            let take = buf.len().min(self.peek_buf.len());
            buf[..take].copy_from_slice(&self.peek_buf[..take]);
            self.peek_buf.drain(..take);
            self.offset = self.offset.saturating_add(take as u64);
            return Ok(take);
        }
        match self.pull_backend(buf) {
            Ok(0) => {
                self.eof = true;
                Ok(0)
            }
            Ok(n) => {
                self.offset = self.offset.saturating_add(n as u64);
                Ok(n)
            }
            Err(e) => Err(e),
        }
    }

    /// Buffers up to `len` bytes without advancing `tell()` (`vlc_stream_Peek`).
    /// Note: unlike `read()`, `peek()` does not latch `eof` as read-past-end, though
    /// the returned slice will be shorter than `len` if EOF is reached.
    pub fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        if len == 0 {
            return Ok(&[]);
        }
        while self.peek_buf.len() < len {
            let needed = len - self.peek_buf.len();
            let mut tmp = vec![0u8; needed.min(65536)];
            let prev_peek_len = self.peek_buf.len();
            match self.pull_backend(&mut tmp) {
                Ok(0) => break,
                Ok(n) => {
                    // pull_backend may have appended leftover block bytes after n;
                    // splice the n bytes right at prev_peek_len to preserve ordering.
                    if self.peek_buf.len() == prev_peek_len {
                        self.peek_buf.extend_from_slice(&tmp[..n]);
                    } else {
                        let tail = self.peek_buf.split_off(prev_peek_len);
                        self.peek_buf.extend_from_slice(&tmp[..n]);
                        self.peek_buf.extend_from_slice(&tail);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        let avail = len.min(self.peek_buf.len());
        Ok(&self.peek_buf[..avail])
    }

    /// Dequeues a single block of backend-chosen size (`vlc_stream_ReadBlock`).
    pub fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
        if !self.peek_buf.is_empty() {
            let data = std::mem::take(&mut self.peek_buf);
            self.offset = self.offset.saturating_add(data.len() as u64);
            return Ok(Some(VlcFrame::new(data)));
        }
        let mut blk_eof = false;
        let blk_res = self.byte_ops_mut()?.block(&mut blk_eof);
        match blk_res {
            Ok(Some(frame)) => {
                self.offset = self.offset.saturating_add(frame.data.len() as u64);
                if blk_eof {
                    self.eof = true;
                }
                Ok(Some(frame))
            }
            Ok(None) => {
                if blk_eof {
                    self.eof = true;
                }
                Ok(None)
            }
            Err(VlcError::Unsupported(_)) => {
                let mut buf = vec![0u8; 4096];
                match self.pull_backend(&mut buf) {
                    Ok(0) => {
                        self.eof = true;
                        Ok(None)
                    }
                    Ok(n) => {
                        buf.truncate(n);
                        self.offset = self.offset.saturating_add(n as u64);
                        Ok(Some(VlcFrame::new(buf)))
                    }
                    Err(e) => Err(e),
                }
            }
            Err(e) => Err(e),
        }
    }

    /// Reads up to `size` bytes into a single `VlcFrame` (`vlc_stream_Block`).
    pub fn block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>> {
        let mut buf = vec![0u8; size];
        let n = self.read(&mut buf)?;
        if n == 0 && size > 0 {
            return Ok(None);
        }
        buf.truncate(n);
        Ok(Some(VlcFrame::new(buf)))
    }

    /// Reads one text line, stripping trailing `\r\n` or `\n` (`vlc_stream_ReadLine`).
    /// Returns `Ok(None)` at immediate EOF.
    pub fn read_line(&mut self) -> VlcResult<Option<String>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            let n = self.read(&mut byte)?;
            if n == 0 {
                if line.is_empty() {
                    return Ok(None);
                }
                break;
            }
            if byte[0] == b'\n' {
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                break;
            }
            line.push(byte[0]);
        }
        Ok(Some(String::from_utf8_lossy(&line).into_owned()))
    }

    /// Returns the current byte offset from the beginning of the stream (`vlc_stream_Tell`).
    pub fn tell(&self) -> u64 {
        self.offset
    }

    /// Returns whether the last read hit end-of-stream (`vlc_stream_Eof`).
    pub fn eof(&self) -> bool {
        self.eof
    }

    /// Seeks to `offset` bytes from the start of the stream (`vlc_stream_Seek`).
    /// On error, `offset` and `eof` are left unchanged.
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let stream = self.byte_ops_mut()?;
        stream.seek(offset)?;
        self.peek_buf.clear();
        self.offset = offset;
        self.eof = false;
        Ok(())
    }

    /// Fills `node` with directory items (`vlc_stream_ReadDir`).
    pub fn read_dir(&mut self, node: &mut StreamInputItemNode) -> VlcResult<()> {
        match &mut self.ops {
            VlcStreamKind::Stream(s) => s.readdir(node),
            VlcStreamKind::Demux(d) => d.readdir(node),
        }
    }

    /// Dispatches a `StreamControl` request (`vlc_stream_Control` / `vlc_stream_vaControl`).
    pub fn control(&mut self, cmd: StreamControl) -> VlcResult<StreamControlValue> {
        match cmd {
            StreamControl::CanSeek => Ok(StreamControlValue::Bool(self.backend_mut().can_seek())),
            StreamControl::CanFastSeek => Ok(StreamControlValue::Bool(match &mut self.ops {
                VlcStreamKind::Stream(s) => s.can_fastseek(),
                VlcStreamKind::Demux(_) => false,
            })),
            StreamControl::CanPause => Ok(StreamControlValue::Bool(self.backend_mut().can_pause())),
            StreamControl::CanControlPace => Ok(StreamControlValue::Bool(
                self.backend_mut().can_control_pace(),
            )),
            StreamControl::CanDownload => {
                let v = self.byte_ops_mut()?.can_download()?;
                Ok(StreamControlValue::Bool(v))
            }
            StreamControl::GetSize => {
                let v = self.byte_ops_mut()?.get_size()?;
                Ok(StreamControlValue::U64(v))
            }
            StreamControl::GetMTime => {
                let v = self.byte_ops_mut()?.get_mtime()?;
                Ok(StreamControlValue::U64(v))
            }
            StreamControl::GetPtsDelay => {
                let v = match &mut self.ops {
                    VlcStreamKind::Stream(s) => s.get_pts_delay(),
                    VlcStreamKind::Demux(d) => d.get_pts_delay()?,
                };
                Ok(StreamControlValue::Tick(v))
            }
            StreamControl::GetTitleInfo => {
                let v = match &mut self.ops {
                    VlcStreamKind::Stream(s) => s.get_title_info()?,
                    VlcStreamKind::Demux(d) => d.get_title_info()?,
                };
                Ok(StreamControlValue::TitleInfo(v))
            }
            StreamControl::GetTitle => match &mut self.ops {
                VlcStreamKind::Stream(s) => Ok(StreamControlValue::U32(s.get_title()?)),
                VlcStreamKind::Demux(d) => Ok(StreamControlValue::I32(d.get_title()?)),
            },
            StreamControl::GetSeekpoint => match &mut self.ops {
                VlcStreamKind::Stream(s) => Ok(StreamControlValue::U32(s.get_seekpoint()?)),
                VlcStreamKind::Demux(d) => Ok(StreamControlValue::I32(d.get_seekpoint()?)),
            },
            StreamControl::GetMeta => {
                let mut meta = VlcMeta::new();
                self.backend_mut().get_meta(&mut meta)?;
                Ok(StreamControlValue::Meta(meta))
            }
            StreamControl::GetContentType => {
                let v = self.byte_ops_mut()?.get_content_type()?;
                Ok(StreamControlValue::String(v))
            }
            StreamControl::GetSignal => {
                let v = self.backend_mut().get_signal()?;
                Ok(StreamControlValue::Signal(v))
            }
            StreamControl::GetTags => {
                let v = self.byte_ops_mut()?.get_tags()?;
                Ok(StreamControlValue::Tags(v))
            }
            StreamControl::GetType => {
                let v = self.backend_mut().get_type()?;
                Ok(StreamControlValue::I32(v))
            }
            StreamControl::SetPauseState(paused) => {
                self.backend_mut().set_pause_state(paused)?;
                Ok(StreamControlValue::Unit)
            }
            StreamControl::SetTitle(title) => {
                self.backend_mut().set_title(title)?;
                Ok(StreamControlValue::Unit)
            }
            StreamControl::SetSeekpoint(sp) => {
                self.backend_mut().set_seek_point(sp)?;
                Ok(StreamControlValue::Unit)
            }
            StreamControl::SetRecordState {
                enabled,
                dir_path,
                ext,
            } => {
                match &mut self.ops {
                    VlcStreamKind::Stream(s) => {
                        s.set_record_state(enabled, dir_path.as_deref(), ext.as_deref())?
                    }
                    VlcStreamKind::Demux(d) => d.set_record_state(enabled, dir_path.as_deref())?,
                }
                Ok(StreamControlValue::Unit)
            }
            StreamControl::SetPrivateIdState { priv_id, selected } => {
                self.byte_ops_mut()?.set_private_id_state(priv_id, selected)?;
                Ok(StreamControlValue::Unit)
            }
            StreamControl::SetPrivateIdCa(ca) => {
                self.byte_ops_mut()?.set_private_id_ca(ca)?;
                Ok(StreamControlValue::Unit)
            }
            StreamControl::GetPrivateIdState { priv_id } => {
                let v = self.byte_ops_mut()?.get_private_id_state(priv_id)?;
                Ok(StreamControlValue::Bool(v))
            }
        }
    }

    pub fn can_seek(&mut self) -> bool {
        matches!(self.control(StreamControl::CanSeek), Ok(StreamControlValue::Bool(true)))
    }

    pub fn can_fast_seek(&mut self) -> bool {
        matches!(
            self.control(StreamControl::CanFastSeek),
            Ok(StreamControlValue::Bool(true))
        )
    }

    pub fn can_pause(&mut self) -> bool {
        matches!(
            self.control(StreamControl::CanPause),
            Ok(StreamControlValue::Bool(true))
        )
    }

    pub fn can_pace(&mut self) -> bool {
        matches!(
            self.control(StreamControl::CanControlPace),
            Ok(StreamControlValue::Bool(true))
        )
    }

    pub fn can_download(&mut self) -> bool {
        matches!(
            self.control(StreamControl::CanDownload),
            Ok(StreamControlValue::Bool(true))
        )
    }

    pub fn get_pts_delay(&mut self) -> VlcTick {
        match self.control(StreamControl::GetPtsDelay) {
            Ok(StreamControlValue::Tick(t)) => t,
            _ => 0,
        }
    }

    pub fn get_seekpoint(&mut self) -> VlcResult<u32> {
        match self.control(StreamControl::GetSeekpoint)? {
            StreamControlValue::U32(v) => Ok(v),
            StreamControlValue::I32(v) => Ok(v.max(0) as u32),
            _ => Err(VlcError::Generic("unexpected seekpoint type".to_string())),
        }
    }

    pub fn get_signal(&mut self) -> VlcResult<StreamSignal> {
        match self.control(StreamControl::GetSignal)? {
            StreamControlValue::Signal(s) => Ok(s),
            _ => Err(VlcError::Generic("unexpected signal type".to_string())),
        }
    }

    pub fn get_title(&mut self) -> VlcResult<u32> {
        match self.control(StreamControl::GetTitle)? {
            StreamControlValue::U32(v) => Ok(v),
            StreamControlValue::I32(v) => Ok(v.max(0) as u32),
            _ => Err(VlcError::Generic("unexpected title type".to_string())),
        }
    }

    pub fn get_meta(&mut self, meta: &mut VlcMeta) -> VlcResult<()> {
        self.backend_mut().get_meta(meta)
    }

    pub fn get_type(&mut self) -> VlcResult<i32> {
        match self.control(StreamControl::GetType)? {
            StreamControlValue::I32(v) => Ok(v),
            _ => Err(VlcError::Generic("unexpected type".to_string())),
        }
    }

    pub fn get_size(&mut self) -> VlcResult<u64> {
        match self.control(StreamControl::GetSize)? {
            StreamControlValue::U64(v) => Ok(v),
            _ => Err(VlcError::Generic("unexpected size type".to_string())),
        }
    }

    pub fn get_mtime(&mut self) -> VlcResult<u64> {
        match self.control(StreamControl::GetMTime)? {
            StreamControlValue::U64(v) => Ok(v),
            _ => Err(VlcError::Generic("unexpected mtime type".to_string())),
        }
    }

    pub fn get_title_info(&mut self) -> VlcResult<StreamTitleInfo> {
        match self.control(StreamControl::GetTitleInfo)? {
            StreamControlValue::TitleInfo(info) => Ok(info),
            _ => Err(VlcError::Generic("unexpected title info type".to_string())),
        }
    }

    pub fn get_content_type(&mut self) -> VlcResult<String> {
        match self.control(StreamControl::GetContentType)? {
            StreamControlValue::String(ct) => Ok(ct),
            _ => Err(VlcError::Generic("unexpected content_type".to_string())),
        }
    }

    pub fn get_tags(&mut self) -> VlcResult<VlcFrame> {
        match self.control(StreamControl::GetTags)? {
            StreamControlValue::Tags(frame) => Ok(frame),
            _ => Err(VlcError::Generic("unexpected tags type".to_string())),
        }
    }

    pub fn get_private_id_state(&mut self, priv_id: i32) -> VlcResult<bool> {
        match self.control(StreamControl::GetPrivateIdState { priv_id })? {
            StreamControlValue::Bool(v) => Ok(v),
            _ => Err(VlcError::Generic("unexpected private id state".to_string())),
        }
    }

    pub fn set_pause_state(&mut self, pause_state: bool) -> VlcResult<()> {
        self.control(StreamControl::SetPauseState(pause_state))
            .map(|_| ())
    }

    pub fn set_seek_point(&mut self, seekpoint: i32) -> VlcResult<()> {
        self.control(StreamControl::SetSeekpoint(seekpoint))
            .map(|_| ())
    }

    pub fn set_title(&mut self, title: i32) -> VlcResult<()> {
        self.control(StreamControl::SetTitle(title)).map(|_| ())
    }

    pub fn set_record_state(
        &mut self,
        enabled: bool,
        dir_path: Option<&str>,
        ext: Option<&str>,
    ) -> VlcResult<()> {
        self.control(StreamControl::SetRecordState {
            enabled,
            dir_path: dir_path.map(ToString::to_string),
            ext: ext.map(ToString::to_string),
        })
        .map(|_| ())
    }

    pub fn set_private_id_state(&mut self, priv_id: i32, state: bool) -> VlcResult<()> {
        self.control(StreamControl::SetPrivateIdState {
            priv_id,
            selected: state,
        })
        .map(|_| ())
    }

    pub fn set_private_id_ca(&mut self, ca: StreamCaPmt) -> VlcResult<()> {
        self.control(StreamControl::SetPrivateIdCa(ca)).map(|_| ())
    }

    /// Executes a single demux step (`demux()`).
    pub fn demux_step(&mut self) -> VlcResult<DemuxStatus> {
        self.demux_ops_mut()?.demux()
    }

    /// Returns stream size clamped to `1 << 62` on overflow or `0` on error (`stream_Size`).
    pub fn stream_size(&mut self) -> i64 {
        let Ok(pos) = self.get_size() else {
            return 0;
        };
        if (pos >> 62) != 0 {
            1i64 << 62
        } else {
            pos as i64
        }
    }

    /// Checks whether `filepath` (or `url`) ends with `extension` case-insensitively (`stream_HasExtension`).
    pub fn has_extension(&self, extension: &str) -> bool {
        let Some(name) = self.filepath.as_deref().or(self.url.as_deref()) else {
            return false;
        };
        let Some(dot_idx) = name.rfind('.') else {
            return false;
        };
        name[dot_idx..].eq_ignore_ascii_case(extension)
    }

    /// Returns Content-Type of the stream or `None` if unknown (`stream_ContentType`).
    pub fn content_type(&mut self) -> Option<String> {
        self.get_content_type().ok()
    }

    /// Returns MIME type stripped of parameters (`" ;"`) or `None` (`stream_MimeType`).
    pub fn mime_type(&mut self) -> Option<String> {
        let mut ct = self.content_type()?;
        if let Some(pos) = ct.find([' ', ';']) {
            ct.truncate(pos);
        }
        Some(ct)
    }

    /// Checks whether the stream's MIME type matches `mime` case-insensitively (`stream_IsMimeType`).
    pub fn is_mime_type(&mut self, mime: &str) -> bool {
        let Some(actual) = self.mime_type() else {
            return false;
        };
        actual.eq_ignore_ascii_case(mime)
    }

    /// Creates a seekable in-memory byte stream (`vlc_stream_MemoryNew`).
    pub fn memory_new(data: Vec<u8>) -> Self {
        Self::from_byte_stream("memory", MemoryStream::new(data))
    }

    /// Wraps an open stream with a stream filter (`vlc_stream_FilterNew`).
    pub fn filter_new<F, B>(source: VlcStream, filter_name: impl Into<String>, make_filter: F) -> Self
    where
        F: FnOnce(&VlcStream) -> B,
        B: VlcByteStreamOps + Send + 'static,
    {
        let name = filter_name.into();
        let backend = make_filter(&source);
        let mut filtered = Self::from_byte_stream(name, backend);
        filtered.url = source.url.clone();
        filtered.location = source.location.clone();
        filtered.filepath = source.filepath.clone();
        filtered.preparsing = source.preparsing;
        filtered.input_item_uri = source.input_item_uri.clone();
        filtered.source = Some(Box::new(source));
        filtered
    }
}

/// Strips the URL scheme (`scheme://rest` -> `rest`).
pub fn strip_url_scheme(url: &str) -> Option<&str> {
    url.find("://").map(|idx| &url[idx + 3..])
}

/// In-memory byte stream backing `vlc_stream_MemoryNew`.
#[derive(Debug, Clone)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: usize,
    content_type: Option<String>,
}

impl MemoryStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            content_type: None,
        }
    }

    pub fn with_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }
}

impl VlcStreamBackend for MemoryStream {
    fn can_seek(&mut self) -> bool {
        true
    }

    fn can_pause(&mut self) -> bool {
        true
    }

    fn can_control_pace(&mut self) -> bool {
        true
    }
}

impl VlcByteStreamOps for MemoryStream {
    fn can_fastseek(&mut self) -> bool {
        true
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let n = buf.len().min(self.data.len() - self.pos);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        if self.pos >= self.data.len() {
            *eof = true;
            return Ok(None);
        }
        let chunk = self.data[self.pos..].to_vec();
        self.pos = self.data.len();
        *eof = true;
        Ok(Some(VlcFrame::new(chunk)))
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let off = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset exceeds usize".to_string()))?;
        self.pos = off;
        Ok(())
    }

    fn get_size(&mut self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }

    fn get_content_type(&mut self) -> VlcResult<String> {
        self.content_type
            .clone()
            .ok_or_else(|| VlcError::NotFound("no content-type set".to_string()))
    }
}

#[derive(Debug, Default)]
struct FifoState {
    queue: VecDeque<Vec<u8>>,
    front_offset: usize,
    writer_closed: bool,
    reader_closed: bool,
}

#[derive(Debug, Default)]
struct FifoShared {
    state: Mutex<FifoState>,
    cv: Condvar,
}

/// Producer end of an in-memory anonymous FIFO stream (`vlc_stream_fifo_t`).
#[derive(Debug, Clone)]
pub struct VlcStreamFifo {
    shared: Arc<FifoShared>,
    closed: bool,
}

struct FifoReaderBackend {
    shared: Arc<FifoShared>,
}

impl VlcStreamFifo {
    /// Creates a `(writer, reader)` FIFO stream pair (`vlc_stream_fifo_New`).
    pub fn new() -> (Self, VlcStream) {
        let shared = Arc::new(FifoShared::default());
        let writer = Self {
            shared: Arc::clone(&shared),
            closed: false,
        };
        let reader = VlcStream::from_byte_stream("fifo", FifoReaderBackend { shared });
        (writer, reader)
    }

    /// Writes a `VlcFrame` block to the FIFO stream (`vlc_stream_fifo_Queue`).
    /// Returns `Err(VlcError::Io(_))` if the reader end has already been closed (`EPIPE`).
    pub fn queue(&self, block: VlcFrame) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::InvalidArg("FIFO writer already closed".to_string()));
        }
        let mut guard = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("FIFO mutex poisoned".to_string()))?;
        if guard.reader_closed {
            return Err(VlcError::Io("FIFO reader closed (EPIPE)".to_string()));
        }
        if !block.data.is_empty() {
            guard.queue.push_back(block.data);
            self.shared.cv.notify_all();
        }
        Ok(())
    }

    /// Writes a byte slice to the FIFO stream (`vlc_stream_fifo_Write`).
    pub fn write(&self, buf: &[u8]) -> VlcResult<usize> {
        let len = buf.len();
        self.queue(VlcFrame::new(buf.to_vec()))?;
        Ok(len)
    }

    /// Terminates the FIFO stream (`vlc_stream_fifo_Close`).
    pub fn close(mut self) {
        self.close_internal();
    }

    fn close_internal(&mut self) {
        if !self.closed {
            self.closed = true;
            if let Ok(mut guard) = self.shared.state.lock() {
                guard.writer_closed = true;
                self.shared.cv.notify_all();
            }
        }
    }
}

impl Drop for VlcStreamFifo {
    fn drop(&mut self) {
        self.close_internal();
    }
}

impl VlcStreamBackend for FifoReaderBackend {
    fn close(&mut self) {
        if let Ok(mut guard) = self.shared.state.lock() {
            guard.reader_closed = true;
            guard.queue.clear();
            self.shared.cv.notify_all();
        }
    }
}

impl VlcByteStreamOps for FifoReaderBackend {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut guard = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("FIFO mutex poisoned".to_string()))?;

        while guard.queue.is_empty() && !guard.writer_closed {
            guard = self
                .shared
                .cv
                .wait(guard)
                .map_err(|_| VlcError::Generic("FIFO mutex poisoned".to_string()))?;
        }

        let (take, front_len) = {
            let Some(front) = guard.queue.front() else {
                return Ok(0);
            };
            let offset = guard.front_offset;
            let avail = front.len().saturating_sub(offset);
            let take = buf.len().min(avail);
            buf[..take].copy_from_slice(&front[offset..offset + take]);
            (take, front.len())
        };
        guard.front_offset += take;
        if guard.front_offset >= front_len {
            guard.queue.pop_front();
            guard.front_offset = 0;
        }
        Ok(take)
    }

    fn block(&mut self, eof: &mut bool) -> VlcResult<Option<VlcFrame>> {
        let mut guard = self
            .shared
            .state
            .lock()
            .map_err(|_| VlcError::Generic("FIFO mutex poisoned".to_string()))?;

        while guard.queue.is_empty() && !guard.writer_closed {
            guard = self
                .shared
                .cv
                .wait(guard)
                .map_err(|_| VlcError::Generic("FIFO mutex poisoned".to_string()))?;
        }

        let Some(mut front) = guard.queue.pop_front() else {
            *eof = true;
            return Ok(None);
        };
        if guard.front_offset > 0 {
            front.drain(..guard.front_offset);
            guard.front_offset = 0;
        }
        Ok(Some(VlcFrame::new(front)))
    }
}

// ---------------------------------------------------------------------------
// C-style free-function wrappers matching `include/vlc_stream.h`
// ---------------------------------------------------------------------------

pub fn vlc_stream_read(s: &mut VlcStream, buf: &mut [u8]) -> VlcResult<usize> {
    s.read(buf)
}

pub fn vlc_stream_read_partial(s: &mut VlcStream, buf: &mut [u8]) -> VlcResult<usize> {
    s.read_partial(buf)
}

pub fn vlc_stream_peek(s: &mut VlcStream, len: usize) -> VlcResult<&[u8]> {
    s.peek(len)
}

pub fn vlc_stream_read_block(s: &mut VlcStream) -> VlcResult<Option<VlcFrame>> {
    s.read_block()
}

pub fn vlc_stream_tell(s: &VlcStream) -> u64 {
    s.tell()
}

pub fn vlc_stream_eof(s: &VlcStream) -> bool {
    s.eof()
}

pub fn vlc_stream_seek(s: &mut VlcStream, offset: u64) -> VlcResult<()> {
    s.seek(offset)
}

pub fn vlc_stream_control(
    s: &mut VlcStream,
    cmd: StreamControl,
) -> VlcResult<StreamControlValue> {
    s.control(cmd)
}

pub fn vlc_stream_block(s: &mut VlcStream, size: usize) -> VlcResult<Option<VlcFrame>> {
    s.block(size)
}

pub fn vlc_stream_read_line(s: &mut VlcStream) -> VlcResult<Option<String>> {
    s.read_line()
}

pub fn vlc_stream_read_dir(s: &mut VlcStream, node: &mut StreamInputItemNode) -> VlcResult<()> {
    s.read_dir(node)
}

pub fn vlc_stream_delete(s: VlcStream) {
    s.delete();
}

pub fn vlc_stream_memory_new(data: Vec<u8>) -> VlcStream {
    VlcStream::memory_new(data)
}

pub fn vlc_stream_fifo_new() -> (VlcStreamFifo, VlcStream) {
    VlcStreamFifo::new()
}

pub fn vlc_stream_fifo_queue(s: &VlcStreamFifo, block: VlcFrame) -> VlcResult<()> {
    s.queue(block)
}

pub fn vlc_stream_fifo_write(s: &VlcStreamFifo, buf: &[u8]) -> VlcResult<usize> {
    s.write(buf)
}

pub fn vlc_stream_fifo_close(s: VlcStreamFifo) {
    s.close();
}

pub fn stream_size(s: &mut VlcStream) -> i64 {
    s.stream_size()
}

pub fn stream_has_extension(s: &VlcStream, extension: &str) -> bool {
    s.has_extension(extension)
}

pub fn stream_content_type(s: &mut VlcStream) -> Option<String> {
    s.content_type()
}

pub fn stream_mime_type(s: &mut VlcStream) -> Option<String> {
    s.mime_type()
}

pub fn stream_is_mime_type(s: &mut VlcStream, mime: &str) -> bool {
    s.is_mime_type(mime)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stream_query_codes_and_size_clamping() {
        assert_eq!(StreamQuery::from_code(STREAM_CAN_SEEK), Some(StreamQuery::CanSeek));
        assert_eq!(StreamQuery::from_code(STREAM_GET_SIZE), Some(StreamQuery::GetSize));
        assert_eq!(
            StreamQuery::from_code(STREAM_GET_PTS_DELAY),
            Some(StreamQuery::GetPtsDelay)
        );
        assert_eq!(
            StreamQuery::from_code(STREAM_SET_PAUSE_STATE),
            Some(StreamQuery::SetPauseState)
        );
        assert_eq!(
            StreamQuery::from_code(STREAM_GET_PRIVATE_ID_STATE),
            Some(StreamQuery::GetPrivateIdState)
        );
        assert_eq!(StreamQuery::from_code(0xDEAD_BEEF), None);

        struct HugeStream;
        impl VlcStreamBackend for HugeStream {}
        impl VlcByteStreamOps for HugeStream {
            fn get_size(&mut self) -> VlcResult<u64> {
                Ok(u64::MAX)
            }
        }

        let mut huge = VlcStream::from_byte_stream("huge", HugeStream);
        assert_eq!(stream_size(&mut huge), 1i64 << 62);
    }

    #[test]
    fn test_memory_stream_peek_read_seek_and_eof() {
        let mut s = vlc_stream_memory_new(b"hello\r\nworld\n!".to_vec());
        assert!(s.can_seek());
        assert!(s.can_fast_seek());
        assert_eq!(vlc_stream_tell(&s), 0);
        assert!(!vlc_stream_eof(&s));

        // Peek does not advance tell().
        assert_eq!(vlc_stream_peek(&mut s, 5).unwrap(), b"hello");
        assert_eq!(vlc_stream_tell(&s), 0);

        // Read lines consumes peek buffer seamlessly.
        assert_eq!(vlc_stream_read_line(&mut s).unwrap().as_deref(), Some("hello"));
        assert_eq!(vlc_stream_read_line(&mut s).unwrap().as_deref(), Some("world"));
        assert_eq!(vlc_stream_read_line(&mut s).unwrap().as_deref(), Some("!"));
        assert!(vlc_stream_eof(&s));
        assert_eq!(vlc_stream_read_line(&mut s).unwrap(), None);

        // Seek resets EOF and updates tell().
        vlc_stream_seek(&mut s, 7).unwrap();
        assert!(!vlc_stream_eof(&s));
        assert_eq!(vlc_stream_tell(&s), 7);
        let mut buf = [0u8; 5];
        assert_eq!(vlc_stream_read(&mut s, &mut buf).unwrap(), 5);
        assert_eq!(&buf, b"world");
    }

    #[test]
    fn test_extension_and_mime_type_helpers() {
        let mem = MemoryStream::new(Vec::new()).with_content_type("audio/mpeg; charset=utf-8");
        let mut s = VlcStream::from_byte_stream("http", mem);
        s.set_url("https://example.org/media/Track.MP3");
        assert_eq!(s.location.as_deref(), Some("example.org/media/Track.MP3"));

        assert!(stream_has_extension(&s, ".mp3"));
        assert!(!stream_has_extension(&s, ".ogg"));
        assert_eq!(
            stream_content_type(&mut s).as_deref(),
            Some("audio/mpeg; charset=utf-8")
        );
        assert_eq!(stream_mime_type(&mut s).as_deref(), Some("audio/mpeg"));
        assert!(stream_is_mime_type(&mut s, "AUDIO/MPEG"));
        assert!(!stream_is_mime_type(&mut s, "video/mp4"));
    }

    #[test]
    fn test_fifo_stream_write_read_and_epipe() {
        let (writer, mut reader) = vlc_stream_fifo_new();
        assert_eq!(vlc_stream_fifo_write(&writer, b"abc").unwrap(), 3);
        vlc_stream_fifo_queue(&writer, VlcFrame::new(b"def".to_vec())).unwrap();
        vlc_stream_fifo_close(writer);

        let mut out = [0u8; 6];
        assert_eq!(vlc_stream_read(&mut reader, &mut out).unwrap(), 6);
        assert_eq!(&out, b"abcdef");

        let mut tail = [0u8; 1];
        assert_eq!(vlc_stream_read(&mut reader, &mut tail).unwrap(), 0);
        assert!(vlc_stream_eof(&reader));

        // Closing the reader causes subsequent writer operations to fail with Io (EPIPE).
        let (writer2, reader2) = vlc_stream_fifo_new();
        vlc_stream_delete(reader2);
        assert!(matches!(
            vlc_stream_fifo_write(&writer2, b"x"),
            Err(VlcError::Io(_))
        ));
    }

    #[test]
    fn test_demux_stream_control_and_step() {
        struct DummyDemux {
            paused: bool,
            steps: u32,
        }
        impl VlcStreamBackend for DummyDemux {
            fn can_pause(&mut self) -> bool {
                true
            }
            fn get_type(&mut self) -> VlcResult<i32> {
                Ok(i32::from(self.paused))
            }
            fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
                self.paused = paused;
                Ok(())
            }
        }
        impl VlcDemuxOps for DummyDemux {
            fn demux(&mut self) -> VlcResult<DemuxStatus> {
                self.steps += 1;
                Ok(if self.steps == 1 {
                    DemuxStatus::Success
                } else {
                    DemuxStatus::Eof
                })
            }
            fn get_pts_delay(&mut self) -> VlcResult<VlcTick> {
                Ok(vlc_tick_from_ms(300))
            }
        }

        let mut d = VlcStream::from_demux(
            "dummy_demux",
            DummyDemux {
                paused: false,
                steps: 0,
            },
        );
        assert!(d.can_pause());
        assert_eq!(d.get_pts_delay(), vlc_tick_from_ms(300));
        d.set_pause_state(true).unwrap();
        assert_eq!(d.get_type().unwrap(), 1);
        assert_eq!(d.demux_step().unwrap(), DemuxStatus::Success);
        assert_eq!(d.demux_step().unwrap(), DemuxStatus::Eof);
    }
}
