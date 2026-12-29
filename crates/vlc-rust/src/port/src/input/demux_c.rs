//! Pure-Rust port of `videolan/vlc` `src/input/demux.c` for MediaStrike.
//!
//! Upstream source: `videolan/vlc` — `src/input/demux.c` (with interface types
//! from `src/input/demux.h`, `include/vlc_demux.h`, and `include/vlc_stream.h`).
//!
//! Copyright (C) 1999-2004 VLC authors and VideoLAN
//! Author: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC provenance.

use std::any::Any;
use std::cmp::Ordering;
use std::collections::HashMap;

use crate::prelude::*;

// ============================================================================
// Upstream Return Codes, Update Flags, and Control Query Identifiers
// ============================================================================

/// Demuxer reached end-of-stream (`VLC_DEMUXER_EOF`).
pub const VLC_DEMUXER_EOF: i32 = 0;
/// Demuxer encountered a generic/fatal error (`VLC_DEMUXER_EGENERIC`).
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
/// Demuxer succeeded and should be called again (`VLC_DEMUXER_SUCCESS`).
pub const VLC_DEMUXER_SUCCESS: i32 = 1;
/// Demuxer is temporarily buffering (`VLC_DEMUXER_BUFFERING`).
pub const VLC_DEMUXER_BUFFERING: i32 = 2;

/// `DEMUX_TEST_AND_CLEAR_FLAGS` bitmask constants.
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;
pub const INPUT_UPDATE_META: u32 = 0x0040;
pub const INPUT_UPDATE_TITLE_LIST: u32 = 0x0100;

/// Typed representation of `pf_demux` return status.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxStatus {
    Eof,
    GenericError,
    Success,
    Buffering,
    Code(i32),
}

impl DemuxStatus {
    pub const fn from_raw(code: i32) -> Self {
        match code {
            VLC_DEMUXER_EOF => Self::Eof,
            VLC_DEMUXER_EGENERIC => Self::GenericError,
            VLC_DEMUXER_SUCCESS => Self::Success,
            VLC_DEMUXER_BUFFERING => Self::Buffering,
            other => Self::Code(other),
        }
    }

    pub const fn to_raw(self) -> i32 {
        match self {
            Self::Eof => VLC_DEMUXER_EOF,
            Self::GenericError => VLC_DEMUXER_EGENERIC,
            Self::Success => VLC_DEMUXER_SUCCESS,
            Self::Buffering => VLC_DEMUXER_BUFFERING,
            Self::Code(c) => c,
        }
    }
}

/// Numeric query constants matching `enum demux_query_e` (`include/vlc_demux.h`).
pub mod demux_query {
    pub const DEMUX_CAN_SEEK: u32 = 0x0000;
    pub const DEMUX_CAN_PAUSE: u32 = 0x0002;
    pub const DEMUX_CAN_CONTROL_PACE: u32 = 0x0003;

    pub const DEMUX_GET_PTS_DELAY: u32 = 0x0101;
    pub const DEMUX_GET_META: u32 = 0x0105;
    pub const DEMUX_GET_SIGNAL: u32 = 0x0107;
    pub const DEMUX_GET_TYPE: u32 = 0x0109;

    pub const DEMUX_SET_PAUSE_STATE: u32 = 0x0200;
    pub const DEMUX_SET_TITLE: u32 = 0x0201;
    pub const DEMUX_SET_SEEKPOINT: u32 = 0x0202;
    pub const DEMUX_TEST_AND_CLEAR_FLAGS: u32 = 0x0203;
    pub const DEMUX_GET_TITLE: u32 = 0x0204;
    pub const DEMUX_GET_SEEKPOINT: u32 = 0x0205;

    pub const DEMUX_GET_POSITION: u32 = 0x0300;
    pub const DEMUX_SET_POSITION: u32 = 0x0301;
    pub const DEMUX_GET_LENGTH: u32 = 0x0302;
    pub const DEMUX_GET_TIME: u32 = 0x0303;
    pub const DEMUX_SET_TIME: u32 = 0x0304;
    pub const DEMUX_GET_NORMAL_TIME: u32 = 0x0305;
    pub const DEMUX_GET_TITLE_INFO: u32 = 0x0306;
    pub const DEMUX_SET_GROUP_DEFAULT: u32 = 0x0307;
    pub const DEMUX_SET_GROUP_ALL: u32 = 0x0308;
    pub const DEMUX_SET_GROUP_LIST: u32 = 0x0309;
    pub const DEMUX_SET_ES: u32 = 0x030a;
    pub const DEMUX_SET_ES_LIST: u32 = 0x030b;
    pub const DEMUX_SET_NEXT_DEMUX_TIME: u32 = 0x030c;
    pub const DEMUX_GET_FPS: u32 = 0x030d;
    pub const DEMUX_HAS_UNSUPPORTED_META: u32 = 0x030e;
    pub const DEMUX_GET_ATTACHMENTS: u32 = 0x030f;
    pub const DEMUX_CAN_RECORD: u32 = 0x0310;
    pub const DEMUX_SET_RECORD_STATE: u32 = 0x0311;
    pub const DEMUX_CAN_CONTROL_RATE: u32 = 0x0312;
    pub const DEMUX_SET_RATE: u32 = 0x0313;
    pub const DEMUX_NAV_ACTIVATE: u32 = 0x0314;
    pub const DEMUX_NAV_UP: u32 = 0x0315;
    pub const DEMUX_NAV_DOWN: u32 = 0x0316;
    pub const DEMUX_NAV_LEFT: u32 = 0x0317;
    pub const DEMUX_NAV_RIGHT: u32 = 0x0318;
    pub const DEMUX_NAV_POPUP: u32 = 0x0319;
    pub const DEMUX_NAV_MENU: u32 = 0x031a;
    pub const DEMUX_FILTER_ENABLE: u32 = 0x031b;
    pub const DEMUX_FILTER_DISABLE: u32 = 0x031c;
}

/// Numeric query constants matching `enum stream_query_e` (`include/vlc_stream.h`).
pub mod stream_query {
    pub const STREAM_CAN_SEEK: u32 = 0x0000;
    pub const STREAM_CAN_FASTSEEK: u32 = 0x0001;
    pub const STREAM_CAN_PAUSE: u32 = 0x0002;
    pub const STREAM_CAN_CONTROL_PACE: u32 = 0x0003;
    pub const STREAM_CAN_DOWNLOAD: u32 = 0x0004;
    pub const STREAM_GET_SIZE: u32 = 0x0006;
    pub const STREAM_GET_MTIME: u32 = 0x0007;

    pub const STREAM_GET_PTS_DELAY: u32 = 0x0101;
    pub const STREAM_GET_TITLE_INFO: u32 = 0x0102;
    pub const STREAM_GET_TITLE: u32 = 0x0103;
    pub const STREAM_GET_SEEKPOINT: u32 = 0x0104;
    pub const STREAM_GET_META: u32 = 0x0105;
    pub const STREAM_GET_CONTENT_TYPE: u32 = 0x0106;
    pub const STREAM_GET_SIGNAL: u32 = 0x0107;
    pub const STREAM_GET_TAGS: u32 = 0x0108;
    pub const STREAM_GET_TYPE: u32 = 0x0109;

    pub const STREAM_SET_PAUSE_STATE: u32 = 0x0200;
    pub const STREAM_SET_TITLE: u32 = 0x0201;
    pub const STREAM_SET_SEEKPOINT: u32 = 0x0202;
    pub const STREAM_SET_RECORD_STATE: u32 = 0x0203;
}

// Compile-time equivalent of `static_control_match` in `src/input/demux.c`.
const _: () = {
    assert!(demux_query::DEMUX_CAN_PAUSE == stream_query::STREAM_CAN_PAUSE);
    assert!(demux_query::DEMUX_CAN_CONTROL_PACE == stream_query::STREAM_CAN_CONTROL_PACE);
    assert!(demux_query::DEMUX_GET_PTS_DELAY == stream_query::STREAM_GET_PTS_DELAY);
    assert!(demux_query::DEMUX_GET_META == stream_query::STREAM_GET_META);
    assert!(demux_query::DEMUX_GET_SIGNAL == stream_query::STREAM_GET_SIGNAL);
    assert!(demux_query::DEMUX_GET_TYPE == stream_query::STREAM_GET_TYPE);
    assert!(demux_query::DEMUX_SET_PAUSE_STATE == stream_query::STREAM_SET_PAUSE_STATE);
};

// ============================================================================
// MIME-Type to Demux Module Mapping
// ============================================================================

/// Entry in the sorted MIME-to-demux table (`demux_mapping`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DemuxMapping {
    pub key: &'static str,
    pub name: &'static str,
}

/// Sorted in ascending ASCII case-insensitive order, matching `demux.c`.
pub const DEMUX_MIME_MAPPINGS: &[DemuxMapping] = &[
    DemuxMapping { key: "audio/aac", name: "m4a" },
    DemuxMapping { key: "audio/aacp", name: "m4a" },
    DemuxMapping { key: "audio/mpeg", name: "mp3" },
    // { "video/MP1S", "es,mpgv" }, !b_force (disabled upstream)
    DemuxMapping { key: "video/dv", name: "rawdv" },
    DemuxMapping { key: "video/MP2P", name: "ps" },
    DemuxMapping { key: "video/MP2T", name: "ts" },
    DemuxMapping { key: "video/nsa", name: "nsv" },
    DemuxMapping { key: "video/nsv", name: "nsv" },
];

/// ASCII case-insensitive comparison mirroring `vlc_ascii_strcasecmp` / `demux_mapping_cmp`.
pub fn demux_mapping_cmp(a: &str, b: &str) -> Ordering {
    let mut ia = a.bytes().map(|c| c.to_ascii_lowercase());
    let mut ib = b.bytes().map(|c| c.to_ascii_lowercase());
    loop {
        match (ia.next(), ib.next()) {
            (Some(ca), Some(cb)) => match ca.cmp(&cb) {
                Ordering::Equal => continue,
                non_eq => return non_eq,
            },
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (None, None) => return Ordering::Equal,
        }
    }
}

/// Resolves a MIME type string to a VLC demuxer module name using binary search,
/// returning `"any"` when no mapping matches (`demux_NameFromMimeType`).
pub fn demux_NameFromMimeType(mime: &str) -> &'static str {
    let idx = DEMUX_MIME_MAPPINGS.binary_search_by(|entry| demux_mapping_cmp(entry.key, mime));
    match idx {
        Ok(i) => DEMUX_MIME_MAPPINGS[i].name,
        Err(_) => "any",
    }
}

// ============================================================================
// Tick / Sample Conversion Helpers (`vlc_tick.h`)
// ============================================================================

/// Converts a sample/bit count and rate into `VlcTick` (`vlc_tick_from_samples`).
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u64) -> VlcTick {
    if samp_rate == 0 {
        return VLC_TICK_INVALID;
    }
    let ticks = (CLOCK_FREQ as i128).saturating_mul(samples as i128) / (samp_rate as i128);
    ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
}

/// Converts a `VlcTick` and rate into a sample/bit count (`samples_from_vlc_tick`).
pub fn samples_from_vlc_tick(t: VlcTick, samp_rate: u64) -> i64 {
    let samples = (t as i128).saturating_mul(samp_rate as i128) / (CLOCK_FREQ as i128);
    samples.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

// ============================================================================
// Self-Contained Core Input / ES / Stream / Module Abstractions
// ============================================================================

/// Seekpoint within an `InputTitle`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Seekpoint {
    pub name: Option<String>,
    pub time_offset: VlcTick,
}

/// Input title metadata (`input_title_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<Seekpoint>,
}

/// Input attachment (`input_attachment_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

/// Input item descriptor (`input_item_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

/// Tree node built by directory demuxers (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a root node for `item` (`input_item_node_Create`).
    pub fn create(item: InputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child item node.
    pub fn append_item(&mut self, item: InputItem) -> &mut InputItemNode {
        self.children.push(InputItemNode::create(item));
        let len = self.children.len();
        &mut self.children[len - 1]
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc::default())
    }
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: codec,
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            packetized: true,
            extra: Vec::new(),
            language: None,
            description: None,
        }
    }

    /// Resets/cleans an `EsFormat` (`es_format_Clean`).
    pub fn clean(&mut self) {
        self.extra.clear();
        self.language = None;
        self.description = None;
        self.cat = EsCategory::Unknown;
        self.codec = VlcFourcc::default();
        self.original_fourcc = VlcFourcc::default();
    }
}

/// Elementary stream output sink (`es_out_t`).
pub trait EsOut {
    /// Handles `ES_OUT_POST_SUBNODE` when a directory demuxer finishes reading.
    fn post_subnode(&mut self, node: InputItemNode) -> VlcResult<()>;
}

/// Typed control requests sent to an underlying byte `VlcStream`.
pub enum StreamControl<'a> {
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
}

/// Byte stream interface (`stream_t`) consumed by demuxers.
pub trait VlcStream {
    /// Current stream byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;
    /// Seeks to absolute byte offset `offset` (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
    /// Total stream byte size if known (`stream_Size`).
    fn size(&self) -> Option<u64>;
    /// Optional MIME type reported by the stream (`stream_MimeType`).
    fn mime_type(&self) -> Option<String>;
    /// Dispatches a stream control query (`vlc_stream_vaControl` / `vlc_stream_Control`).
    fn control(&mut self, query: StreamControl<'_>) -> VlcResult<()>;
}

// ============================================================================
// Demux Control Requests & Operations Table
// ============================================================================

/// Typed control request matching `enum demux_query_e` (`demux_vaControl`).
pub enum DemuxControl<'a> {
    CanSeek(&'a mut bool),
    CanPause(&'a mut bool),
    CanRecord(&'a mut bool),
    CanControlPace(&'a mut bool),
    CanControlRate(&'a mut bool),
    HasUnsupportedMeta(&'a mut bool),
    GetPtsDelay(&'a mut VlcTick),
    GetTitleInfo {
        titles: &'a mut Vec<InputTitle>,
        title_offset: &'a mut i32,
        seekpoint_offset: &'a mut i32,
    },
    GetTitle(&'a mut i32),
    GetSeekpoint(&'a mut i32),
    GetMeta(&'a mut VlcMeta),
    GetSignal {
        quality: &'a mut f64,
        strength: &'a mut f64,
    },
    GetType(&'a mut i32),
    GetPosition(&'a mut f64),
    GetLength(&'a mut VlcTick),
    GetTime(&'a mut VlcTick),
    GetNormalTime(&'a mut VlcTick),
    GetFps(&'a mut f64),
    GetAttachments(&'a mut Vec<InputAttachment>),
    SetSeekpoint(i32),
    SetTitle(i32),
    SetPauseState(bool),
    SetRecordState {
        enabled: bool,
        dir_path: Option<&'a str>,
    },
    SetPosition {
        position: f64,
        precise: bool,
    },
    SetTime {
        time: VlcTick,
        precise: bool,
    },
    SetNextDemuxTime(VlcTick),
    SetRate(&'a mut f32),
    SetGroupDefault,
    SetGroupAll,
    SetGroupList(&'a [i32]),
    SetEs(i32),
    SetEsList(Option<&'a [i32]>),
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    FilterEnable,
    FilterDisable,
    TestAndClearFlags(&'a mut u32),
}

impl DemuxControl<'_> {
    /// Returns the numeric `DEMUX_*` query constant corresponding to this request.
    pub const fn query_id(&self) -> u32 {
        use demux_query::*;
        match self {
            Self::CanSeek(_) => DEMUX_CAN_SEEK,
            Self::CanPause(_) => DEMUX_CAN_PAUSE,
            Self::CanRecord(_) => DEMUX_CAN_RECORD,
            Self::CanControlPace(_) => DEMUX_CAN_CONTROL_PACE,
            Self::CanControlRate(_) => DEMUX_CAN_CONTROL_RATE,
            Self::HasUnsupportedMeta(_) => DEMUX_HAS_UNSUPPORTED_META,
            Self::GetPtsDelay(_) => DEMUX_GET_PTS_DELAY,
            Self::GetTitleInfo { .. } => DEMUX_GET_TITLE_INFO,
            Self::GetTitle(_) => DEMUX_GET_TITLE,
            Self::GetSeekpoint(_) => DEMUX_GET_SEEKPOINT,
            Self::GetMeta(_) => DEMUX_GET_META,
            Self::GetSignal { .. } => DEMUX_GET_SIGNAL,
            Self::GetType(_) => DEMUX_GET_TYPE,
            Self::GetPosition(_) => DEMUX_GET_POSITION,
            Self::GetLength(_) => DEMUX_GET_LENGTH,
            Self::GetTime(_) => DEMUX_GET_TIME,
            Self::GetNormalTime(_) => DEMUX_GET_NORMAL_TIME,
            Self::GetFps(_) => DEMUX_GET_FPS,
            Self::GetAttachments(_) => DEMUX_GET_ATTACHMENTS,
            Self::SetSeekpoint(_) => DEMUX_SET_SEEKPOINT,
            Self::SetTitle(_) => DEMUX_SET_TITLE,
            Self::SetPauseState(_) => DEMUX_SET_PAUSE_STATE,
            Self::SetRecordState { .. } => DEMUX_SET_RECORD_STATE,
            Self::SetPosition { .. } => DEMUX_SET_POSITION,
            Self::SetTime { .. } => DEMUX_SET_TIME,
            Self::SetNextDemuxTime(_) => DEMUX_SET_NEXT_DEMUX_TIME,
            Self::SetRate(_) => DEMUX_SET_RATE,
            Self::SetGroupDefault => DEMUX_SET_GROUP_DEFAULT,
            Self::SetGroupAll => DEMUX_SET_GROUP_ALL,
            Self::SetGroupList(_) => DEMUX_SET_GROUP_LIST,
            Self::SetEs(_) => DEMUX_SET_ES,
            Self::SetEsList(_) => DEMUX_SET_ES_LIST,
            Self::NavActivate => DEMUX_NAV_ACTIVATE,
            Self::NavUp => DEMUX_NAV_UP,
            Self::NavDown => DEMUX_NAV_DOWN,
            Self::NavLeft => DEMUX_NAV_LEFT,
            Self::NavRight => DEMUX_NAV_RIGHT,
            Self::NavPopup => DEMUX_NAV_POPUP,
            Self::NavMenu => DEMUX_NAV_MENU,
            Self::FilterEnable => DEMUX_FILTER_ENABLE,
            Self::FilterDisable => DEMUX_FILTER_DISABLE,
            Self::TestAndClearFlags(_) => DEMUX_TEST_AND_CLEAR_FLAGS,
        }
    }
}

/// Callback table mirroring `struct vlc_stream_operations` (demux union arm).
#[derive(Copy, Clone, Default)]
pub struct DemuxCallbacks {
    pub can_seek: Option<fn(&mut Demux) -> bool>,
    pub can_pause: Option<fn(&mut Demux) -> bool>,
    pub can_control_pace: Option<fn(&mut Demux) -> bool>,
    pub get_signal: Option<fn(&mut Demux, &mut f64, &mut f64) -> VlcResult<()>>,
    pub get_meta: Option<fn(&mut Demux, &mut VlcMeta) -> VlcResult<()>>,
    pub get_type: Option<fn(&mut Demux, &mut i32) -> VlcResult<()>>,
    pub set_pause_state: Option<fn(&mut Demux, bool) -> VlcResult<()>>,
    pub set_seek_point: Option<fn(&mut Demux, i32) -> VlcResult<()>>,
    pub set_title: Option<fn(&mut Demux, i32) -> VlcResult<()>>,
    pub close: Option<fn(&mut Demux)>,

    // `ops->demux.*`
    pub can_record: Option<fn(&mut Demux) -> bool>,
    pub can_control_rate: Option<fn(&mut Demux) -> bool>,
    pub demux: Option<fn(&mut Demux) -> i32>,
    pub readdir: Option<fn(&mut Demux, &mut InputItemNode) -> VlcResult<()>>,
    pub has_unsupported_meta: Option<fn(&mut Demux) -> bool>,
    pub get_title: Option<fn(&mut Demux, &mut i32) -> VlcResult<()>>,
    pub get_seekpoint: Option<fn(&mut Demux, &mut i32) -> VlcResult<()>>,
    pub get_position: Option<fn(&mut Demux) -> f64>,
    pub get_length: Option<fn(&mut Demux) -> VlcTick>,
    pub get_time: Option<fn(&mut Demux) -> VlcTick>,
    pub get_normal_time: Option<fn(&mut Demux, &mut VlcTick) -> VlcResult<()>>,
    pub get_title_info:
        Option<fn(&mut Demux, &mut Vec<InputTitle>, &mut i32, &mut i32) -> VlcResult<()>>,
    pub get_fps: Option<fn(&mut Demux, &mut f64) -> VlcResult<()>>,
    pub get_attachments: Option<fn(&mut Demux, &mut Vec<InputAttachment>) -> VlcResult<()>>,
    pub get_pts_delay: Option<fn(&mut Demux, &mut VlcTick) -> VlcResult<()>>,
    pub set_position: Option<fn(&mut Demux, f64, bool) -> VlcResult<()>>,
    pub set_time: Option<fn(&mut Demux, VlcTick, bool) -> VlcResult<()>>,
    pub set_next_demux_time: Option<fn(&mut Demux, VlcTick) -> VlcResult<()>>,
    pub set_record_state: Option<fn(&mut Demux, bool, Option<&str>) -> VlcResult<()>>,
    pub set_rate: Option<fn(&mut Demux, &mut f32) -> VlcResult<()>>,
    pub set_group_default: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub set_group_all: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub set_group_list: Option<fn(&mut Demux, &[i32]) -> VlcResult<()>>,
    pub set_es: Option<fn(&mut Demux, i32) -> VlcResult<()>>,
    pub set_es_list: Option<fn(&mut Demux, Option<&[i32]>) -> VlcResult<()>>,
    pub nav_activate: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub nav_up: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub nav_down: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub nav_left: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub nav_right: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub nav_popup: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub nav_menu: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub filter_enable: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub filter_disable: Option<fn(&mut Demux) -> VlcResult<()>>,
    pub test_and_clear_flags: Option<fn(&mut Demux, &mut u32) -> VlcResult<()>>,
}

// ============================================================================
// Module Registry & Probing Abstractions
// ============================================================================

/// Descriptor of a loadable demux or demux_filter module (`module_t`).
#[derive(Clone)]
pub struct DemuxModule {
    pub object_name: &'static str,
    pub short_name: &'static str,
    pub long_name: &'static str,
    /// `"demux"` or `"demux_filter"`.
    pub capability: &'static str,
    pub shortcuts: &'static [&'static str],
    pub score: i32,
    pub open: fn(&mut Demux) -> VlcResult<()>,
}

/// Metadata retained for the active module (`struct vlc_demux_private`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedModule {
    pub object_name: String,
    pub short_name: String,
    pub long_name: String,
}

/// Descriptor of a packetizer module (`decoder_t` / `packetizer`).
#[derive(Clone)]
pub struct PacketizerModule {
    pub name: &'static str,
    pub cat: EsCategory,
    pub codec: Option<VlcFourcc>,
    pub open: fn(&mut PacketizerOwner) -> VlcResult<()>,
}

/// Registry of available demux, demux_filter, and packetizer modules.
#[derive(Default, Clone)]
pub struct ModuleRegistry {
    pub demux_modules: Vec<DemuxModule>,
    pub packetizer_modules: Vec<PacketizerModule>,
}

impl ModuleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_demux(&mut self, module: DemuxModule) {
        self.demux_modules.push(module);
    }

    pub fn register_packetizer(&mut self, module: PacketizerModule) {
        self.packetizer_modules.push(module);
    }

    fn matches_name(m: &DemuxModule, target: &str) -> bool {
        m.object_name.eq_ignore_ascii_case(target)
            || m.short_name.eq_ignore_ascii_case(target)
            || m.shortcuts
                .iter()
                .any(|s| s.eq_ignore_ascii_case(target))
    }
}

// ============================================================================
// Demux Struct (`demux_t` + `vlc_demux_private`)
// ============================================================================

/// Upstream source of a `Demux`: either an underlying byte stream or an
/// upstream `Demux` when acting as a `demux_filter`.
pub enum DemuxSource {
    Stream(Box<dyn VlcStream>),
    Demux(Box<Demux>),
}

/// Pure-Rust representation of VLC's `demux_t` and `struct vlc_demux_private`.
pub struct Demux {
    pub psz_name: Option<String>,
    pub psz_url: Option<String>,
    pub psz_location: Option<String>,
    pub psz_filepath: Option<String>,
    pub b_preparsing: bool,
    pub force: bool,
    pub p_input_item: Option<InputItem>,

    pub source: Option<DemuxSource>,
    pub out: Option<Box<dyn EsOut>>,

    pub pf_readdir: Option<fn(&mut Demux, &mut InputItemNode) -> VlcResult<()>>,
    pub pf_demux: Option<fn(&mut Demux) -> i32>,
    pub pf_control: Option<fn(&mut Demux, DemuxControl<'_>) -> VlcResult<()>>,
    pub ops: Option<DemuxCallbacks>,
    pub sys: Option<Box<dyn Any>>,

    /// Loaded module metadata (`struct vlc_demux_private`).
    pub module: Option<LoadedModule>,
    /// Object variables (e.g. `"module-name"`).
    pub vars: HashMap<String, VlcValue>,
    /// Optional module-level configuration chain options parsed for filters.
    pub chain_config: Vec<(String, Option<String>)>,
}

impl Demux {
    /// Returns a shared reference to the underlying `VlcStream` if `source` is a byte stream.
    pub fn stream(&self) -> Option<&dyn VlcStream> {
        match self.source.as_ref() {
            Some(DemuxSource::Stream(s)) => Some(s.as_ref()),
            _ => None,
        }
    }

    /// Returns a mutable reference to the underlying `VlcStream` if `source` is a byte stream.
    pub fn stream_mut(&mut self) -> Option<&mut dyn VlcStream> {
        match self.source.as_mut() {
            Some(DemuxSource::Stream(s)) => Some(s.as_mut()),
            _ => None,
        }
    }

    /// Returns the upstream `Demux` if this instance is a `demux_filter`.
    pub fn next_demux(&self) -> Option<&Demux> {
        match self.source.as_ref() {
            Some(DemuxSource::Demux(d)) => Some(d.as_ref()),
            _ => None,
        }
    }

    /// Returns a mutable reference to the upstream `Demux` if this instance is a `demux_filter`.
    pub fn next_demux_mut(&mut self) -> Option<&mut Demux> {
        match self.source.as_mut() {
            Some(DemuxSource::Demux(d)) => Some(d.as_mut()),
            _ => None,
        }
    }

    /// Clears temporary callback/resource state on failed module probe (`vlc_objres_clear`).
    fn clear_probe_state(&mut self) {
        self.ops = None;
        self.pf_demux = None;
        self.pf_readdir = None;
        self.pf_control = None;
        self.sys = None;
        self.vars.clear();
    }
}

impl Drop for Demux {
    fn drop(&mut self) {
        // Mirrors `demux_DestroyDemux` + module close hook (`module_unneed`).
        if let Some(cb) = self.ops.and_then(|o| o.close) {
            cb(self);
        }
        self.module = None;
        self.sys = None;
        self.source = None;
        self.psz_filepath = None;
        self.psz_name = None;
        self.psz_url = None;
        self.psz_location = None;
    }
}

// ============================================================================
// URI-to-Path & Config Chain Parsing Helpers
// ============================================================================

/// Pure-Rust port of `vlc_uri2path` for `file://` URLs.
pub fn vlc_uri2path(url: &str) -> Option<String> {
    let rest = if url.len() >= 7 && url[..7].eq_ignore_ascii_case("file://") {
        &url[7..]
    } else {
        return None;
    };

    // Strip optional host ("file:///path" or "file://localhost/path").
    let path_part = if rest.starts_with('/') {
        rest
    } else if let Some(slash) = rest.find('/') {
        let host = &rest[..slash];
        if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
            return None;
        }
        &rest[slash..]
    } else {
        return None;
    };

    let bytes = path_part.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                let val = ((a << 4) | b) as u8;
                if val == 0 {
                    return None;
                }
                decoded.push(val);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }

    let mut path = String::from_utf8(decoded).ok()?;
    // Handle Windows drive URI form `/C:/...` -> `C:/...`.
    let pb = path.as_bytes();
    if pb.len() >= 3 && pb[0] == b'/' && pb[1].is_ascii_alphabetic() && pb[2] == b':' {
        path.remove(0);
    }
    Some(path)
}

/// Parses one segment from a VLC filter chain (`config_ChainCreate`).
///
/// Returns `(module_name, parsed_options, rest_of_chain)`.
pub fn config_ChainCreate(chain: &str) -> (String, Vec<(String, Option<String>)>, Option<String>) {
    let trimmed = chain.trim_start_matches([' ', '\t']);
    let name_end = trimmed
        .find(['{', ':', ' ', '\t'])
        .unwrap_or(trimmed.len());
    let name = trimmed[..name_end].to_string();
    let mut rest = trimmed[name_end..].trim_start_matches([' ', '\t']);
    let mut opts = Vec::new();

    if let Some(after_open) = rest.strip_prefix('{') {
        let mut depth = 1usize;
        let mut in_quote: Option<char> = None;
        let mut escaped = false;
        let mut close_idx = after_open.len();

        for (idx, ch) in after_open.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if let Some(q) = in_quote {
                if ch == q {
                    in_quote = None;
                }
                continue;
            }
            match ch {
                '\'' | '"' => in_quote = Some(ch),
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close_idx = idx;
                        break;
                    }
                }
                _ => {}
            }
        }

        let inner = &after_open[..close_idx];
        for pair in inner.split(',') {
            let p = pair.trim();
            if p.is_empty() {
                continue;
            }
            if let Some((k, v)) = p.split_once('=') {
                opts.push((k.trim().to_string(), Some(v.trim().to_string())));
            } else {
                opts.push((p.to_string(), None));
            }
        }

        rest = if close_idx < after_open.len() {
            after_open[close_idx + 1..].trim_start_matches([' ', '\t'])
        } else {
            ""
        };
    }

    let next_chain = rest.strip_prefix(':').map(|s| s.to_string());
    (name, opts, next_chain)
}

// ============================================================================
// Demux Probing & Construction (`demux_Probe`, `demux_New`, `demux_NewAdvanced`)
// ============================================================================

/// Probes a candidate demux module (`demux_Probe`), rewinding the stream to
/// offset 0 if a previous failed probe left it non-zero.
pub fn demux_Probe(demux: &mut Demux, module: &DemuxModule, forced: bool) -> VlcResult<()> {
    if let Some(stream) = demux.stream_mut() {
        if stream.tell() != 0 {
            if stream.seek(0).is_err() {
                return Err(VlcError::Generic(
                    "seek failure before probing".to_string(),
                ));
            }
        }
    }

    demux.force = forced;
    let res = (module.open)(demux);
    if res.is_err() {
        demux.clear_probe_state();
    }
    res
}

fn load_demux_module(
    demux: &mut Demux,
    registry: &ModuleRegistry,
    capability: &str,
    name: &str,
    strict: bool,
) -> Option<LoadedModule> {
    let mut candidates: Vec<&DemuxModule> = registry
        .demux_modules
        .iter()
        .filter(|m| m.capability == capability)
        .collect();

    candidates.sort_by(|a, b| b.score.cmp(&a.score));

    if strict {
        for m in candidates {
            if ModuleRegistry::matches_name(m, name) {
                if demux_Probe(demux, m, true).is_ok() {
                    return Some(LoadedModule {
                        object_name: m.object_name.to_string(),
                        short_name: m.short_name.to_string(),
                        long_name: m.long_name.to_string(),
                    });
                }
            }
        }
        return None;
    }

    // Non-strict: first try matching modules with score > 0, then all others with score > 0.
    let mut tried = Vec::new();
    for (idx, m) in candidates.iter().enumerate() {
        if m.score > 0 && !name.eq_ignore_ascii_case("any") && ModuleRegistry::matches_name(m, name)
        {
            tried.push(idx);
            if demux_Probe(demux, m, false).is_ok() {
                return Some(LoadedModule {
                    object_name: m.object_name.to_string(),
                    short_name: m.short_name.to_string(),
                    long_name: m.long_name.to_string(),
                });
            }
        }
    }

    for (idx, m) in candidates.iter().enumerate() {
        if tried.contains(&idx) {
            continue;
        }
        if m.score > 0 {
            if demux_Probe(demux, m, false).is_ok() {
                return Some(LoadedModule {
                    object_name: m.object_name.to_string(),
                    short_name: m.short_name.to_string(),
                    long_name: m.long_name.to_string(),
                });
            }
        }
    }

    None
}

/// Creates a new demuxer using `demux_NewAdvanced` with `input_item = None`
/// and `preparsing = false` (`demux_New`).
pub fn demux_New(
    module: &str,
    url: &str,
    s: Box<dyn VlcStream>,
    out: Option<Box<dyn EsOut>>,
    registry: &ModuleRegistry,
) -> VlcResult<Box<Demux>> {
    demux_NewAdvanced(None, module, url, s, out, false, registry)
}

/// Creates and probes a demuxer from a module hint, URL, byte stream, and ES output
/// (`demux_NewAdvanced`).
pub fn demux_NewAdvanced(
    input_item: Option<InputItem>,
    module: &str,
    url: &str,
    s: Box<dyn VlcStream>,
    out: Option<Box<dyn EsOut>>,
    b_preparsing: bool,
    registry: &ModuleRegistry,
) -> VlcResult<Box<Demux>> {
    let colon_idx = url
        .find(':')
        .ok_or_else(|| VlcError::InvalidArg("URL missing ':' scheme separator".to_string()))?;

    let mut location = &url[colon_idx + 1..];
    if let Some(stripped) = location.strip_prefix("//") {
        location = stripped;
    }

    let filepath = vlc_uri2path(url);

    let mut demux = Box::new(Demux {
        psz_name: Some(module.to_string()),
        psz_url: Some(url.to_string()),
        psz_location: Some(location.to_string()),
        psz_filepath: filepath,
        b_preparsing,
        force: false,
        p_input_item: input_item,
        source: Some(DemuxSource::Stream(s)),
        out,
        pf_readdir: None,
        pf_demux: None,
        pf_control: None,
        ops: None,
        sys: None,
        module: None,
        vars: HashMap::new(),
        chain_config: Vec::new(),
    });

    let mut resolved_module = module.to_string();
    let mut strict = true;

    if module.eq_ignore_ascii_case("any") || module.is_empty() {
        if let Some(mime) = demux.stream().and_then(|st| st.mime_type()) {
            resolved_module = demux_NameFromMimeType(&mime).to_string();
        }
        strict = false;
    }

    if resolved_module.eq_ignore_ascii_case("any") {
        if let Some(ref fp) = demux.psz_filepath {
            if let Some(dot_idx) = fp.rfind('.') {
                let ext = &fp[dot_idx..];
                if b_preparsing && ext.eq_ignore_ascii_case(".mp3") {
                    resolved_module = "mpga".to_string();
                } else {
                    resolved_module = format!("ext-{}", &ext[1..]);
                }
            }
        }
        strict = false;
    }

    let loaded = load_demux_module(&mut demux, registry, "demux", &resolved_module, strict)
        .ok_or_else(|| {
            VlcError::NotFound(format!("no demux module matched '{resolved_module}'"))
        })?;

    demux.vars.insert(
        "module-name".to_string(),
        VlcValue::String(loaded.object_name.clone()),
    );
    demux.module = Some(loaded);

    Ok(demux)
}

/// Deletes a demuxer (`demux_Delete` / `demux_DestroyDemux`).
pub fn demux_Delete(demux: Box<Demux>) {
    drop(demux);
}

// ============================================================================
// Demux Execution & Directory Reading (`demux_ReadDir`, `demux_Demux`)
// ============================================================================

fn demux_ReadDir(demux: &mut Demux, node: &mut InputItemNode) -> VlcResult<()> {
    if let Some(readdir) = demux.ops.and_then(|o| o.readdir) {
        return readdir(demux, node);
    }
    if let Some(pf_readdir) = demux.pf_readdir {
        return pf_readdir(demux, node);
    }
    Err(VlcError::Generic("missing readdir callback".to_string()))
}

/// Executes one demux step (`demux_Demux`).
///
/// Handles standard packet demuxing as well as directory-listing demuxers
/// that populate an `InputItemNode` and post it via `ES_OUT_POST_SUBNODE`.
pub fn demux_Demux(demux: &mut Demux) -> i32 {
    if let Some(cb) = demux.ops.and_then(|o| o.demux) {
        return cb(demux);
    }
    if let Some(pf_demux) = demux.pf_demux {
        return pf_demux(demux);
    }

    let has_readdir = demux.ops.and_then(|o| o.readdir).is_some() || demux.pf_readdir.is_some();
    if has_readdir {
        if let Some(item) = demux.p_input_item.clone() {
            let mut node = InputItemNode::create(item);
            if demux_ReadDir(demux, &mut node).is_err() {
                return VLC_DEMUXER_EGENERIC;
            }
            if let Some(out) = demux.out.as_mut() {
                let _ = out.post_subnode(node);
            }
            return VLC_DEMUXER_EOF;
        }
    }

    VLC_DEMUXER_SUCCESS
}

// ============================================================================
// Demux Control Dispatch (`demux_vaControl`, `demux_Control`)
// ============================================================================

/// Dispatches a typed control query to a `Demux` (`demux_vaControl`).
///
/// When `demux.ops` is `None`, delegates to legacy `demux.pf_control`.
pub fn demux_vaControl(demux: &mut Demux, query: DemuxControl<'_>) -> VlcResult<()> {
    let Some(ops) = demux.ops else {
        return match demux.pf_control {
            Some(pf_control) => pf_control(demux, query),
            None => Err(VlcError::Generic("demux has no control handler".to_string())),
        };
    };

    match query {
        DemuxControl::CanSeek(out) => {
            *out = ops.can_seek.map_or(false, |f| f(demux));
            Ok(())
        }
        DemuxControl::CanPause(out) => {
            *out = ops.can_pause.map_or(false, |f| f(demux));
            Ok(())
        }
        DemuxControl::CanRecord(out) => {
            *out = ops.can_record.map_or(false, |f| f(demux));
            Ok(())
        }
        DemuxControl::CanControlPace(out) => {
            *out = ops.can_control_pace.map_or(false, |f| f(demux));
            Ok(())
        }
        DemuxControl::CanControlRate(out) => {
            *out = ops.can_control_rate.map_or(false, |f| f(demux));
            Ok(())
        }
        DemuxControl::HasUnsupportedMeta(out) => {
            *out = ops.has_unsupported_meta.map_or(false, |f| f(demux));
            Ok(())
        }
        DemuxControl::GetPtsDelay(pts_delay) => match ops.get_pts_delay {
            Some(f) => f(demux, pts_delay),
            None => Err(VlcError::Generic("DEMUX_GET_PTS_DELAY unsupported".to_string())),
        },
        DemuxControl::GetTitleInfo {
            titles,
            title_offset,
            seekpoint_offset,
        } => match ops.get_title_info {
            Some(f) => f(demux, titles, title_offset, seekpoint_offset),
            None => Err(VlcError::Generic("DEMUX_GET_TITLE_INFO unsupported".to_string())),
        },
        DemuxControl::GetTitle(title) => match ops.get_title {
            Some(f) => f(demux, title),
            None => Err(VlcError::Generic("DEMUX_GET_TITLE unsupported".to_string())),
        },
        DemuxControl::GetSeekpoint(seekpoint) => match ops.get_seekpoint {
            Some(f) => f(demux, seekpoint),
            None => Err(VlcError::Generic("DEMUX_GET_SEEKPOINT unsupported".to_string())),
        },
        DemuxControl::GetMeta(meta) => match ops.get_meta {
            Some(f) => f(demux, meta),
            None => Err(VlcError::Generic("DEMUX_GET_META unsupported".to_string())),
        },
        DemuxControl::GetSignal { quality, strength } => match ops.get_signal {
            Some(f) => f(demux, quality, strength),
            None => Err(VlcError::Generic("DEMUX_GET_SIGNAL unsupported".to_string())),
        },
        DemuxControl::GetType(ty) => match ops.get_type {
            Some(f) => f(demux, ty),
            None => Err(VlcError::Generic("DEMUX_GET_TYPE unsupported".to_string())),
        },
        DemuxControl::GetPosition(pos) => match ops.get_position {
            Some(f) => {
                *pos = f(demux);
                Ok(())
            }
            None => Err(VlcError::Generic("DEMUX_GET_POSITION unsupported".to_string())),
        },
        DemuxControl::GetLength(length) => match ops.get_length {
            Some(f) => {
                *length = f(demux);
                Ok(())
            }
            None => Err(VlcError::Generic("DEMUX_GET_LENGTH unsupported".to_string())),
        },
        DemuxControl::GetTime(time) => match ops.get_time {
            Some(f) => {
                *time = f(demux);
                Ok(())
            }
            None => Err(VlcError::Generic("DEMUX_GET_TIME unsupported".to_string())),
        },
        DemuxControl::GetNormalTime(normal_time) => match ops.get_normal_time {
            Some(f) => f(demux, normal_time),
            None => Err(VlcError::Generic("DEMUX_GET_NORMAL_TIME unsupported".to_string())),
        },
        DemuxControl::GetFps(fps) => match ops.get_fps {
            Some(f) => f(demux, fps),
            None => Err(VlcError::Generic("DEMUX_GET_FPS unsupported".to_string())),
        },
        DemuxControl::GetAttachments(attachments) => match ops.get_attachments {
            Some(f) => f(demux, attachments),
            None => Err(VlcError::Generic("DEMUX_GET_ATTACHMENTS unsupported".to_string())),
        },
        DemuxControl::SetSeekpoint(seekpoint) => match ops.set_seek_point {
            Some(f) => f(demux, seekpoint),
            None => Err(VlcError::Generic("DEMUX_SET_SEEKPOINT unsupported".to_string())),
        },
        DemuxControl::SetTitle(title) => match ops.set_title {
            Some(f) => f(demux, title),
            None => Err(VlcError::Generic("DEMUX_SET_TITLE unsupported".to_string())),
        },
        DemuxControl::SetPauseState(pause_state) => match ops.set_pause_state {
            Some(f) => f(demux, pause_state),
            None => Err(VlcError::Generic("DEMUX_SET_PAUSE_STATE unsupported".to_string())),
        },
        DemuxControl::SetRecordState { enabled, dir_path } => match ops.set_record_state {
            Some(f) => f(demux, enabled, if enabled { dir_path } else { None }),
            None => Err(VlcError::Generic("DEMUX_SET_RECORD_STATE unsupported".to_string())),
        },
        DemuxControl::SetPosition { position, precise } => match ops.set_position {
            Some(f) => f(demux, position, precise),
            None => Err(VlcError::Generic("DEMUX_SET_POSITION unsupported".to_string())),
        },
        DemuxControl::SetTime { time, precise } => match ops.set_time {
            Some(f) => f(demux, time, precise),
            None => Err(VlcError::Generic("DEMUX_SET_TIME unsupported".to_string())),
        },
        DemuxControl::SetNextDemuxTime(next_demux_time) => match ops.set_next_demux_time {
            Some(f) => f(demux, next_demux_time),
            None => Err(VlcError::Generic("DEMUX_SET_NEXT_DEMUX_TIME unsupported".to_string())),
        },
        // Upstream C checks `set_next_demux_time != NULL` before calling `set_rate`;
        // in safe Rust we check `ops.set_rate` directly to avoid a null-fn hazard.
        DemuxControl::SetRate(rate) => match ops.set_rate {
            Some(f) => f(demux, rate),
            None => Err(VlcError::Generic("DEMUX_SET_RATE unsupported".to_string())),
        },
        DemuxControl::SetGroupDefault => match ops.set_group_default {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_SET_GROUP_DEFAULT unsupported".to_string())),
        },
        DemuxControl::SetGroupAll => match ops.set_group_all {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_SET_GROUP_ALL unsupported".to_string())),
        },
        DemuxControl::SetGroupList(ids) => match ops.set_group_list {
            Some(f) => f(demux, ids),
            None => Err(VlcError::Generic("DEMUX_SET_GROUP_LIST unsupported".to_string())),
        },
        DemuxControl::SetEs(es) => match ops.set_es {
            Some(f) => f(demux, es),
            None => Err(VlcError::Generic("DEMUX_SET_ES unsupported".to_string())),
        },
        DemuxControl::SetEsList(ids) => match ops.set_es_list {
            Some(f) => f(demux, ids),
            None => Err(VlcError::Generic("DEMUX_SET_ES_LIST unsupported".to_string())),
        },
        DemuxControl::NavActivate => match ops.nav_activate {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_NAV_ACTIVATE unsupported".to_string())),
        },
        DemuxControl::NavUp => match ops.nav_up {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_NAV_UP unsupported".to_string())),
        },
        DemuxControl::NavDown => match ops.nav_down {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_NAV_DOWN unsupported".to_string())),
        },
        DemuxControl::NavLeft => match ops.nav_left {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_NAV_LEFT unsupported".to_string())),
        },
        DemuxControl::NavRight => match ops.nav_right {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_NAV_RIGHT unsupported".to_string())),
        },
        DemuxControl::NavPopup => match ops.nav_popup {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_NAV_POPUP unsupported".to_string())),
        },
        DemuxControl::NavMenu => match ops.nav_menu {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_NAV_MENU unsupported".to_string())),
        },
        DemuxControl::FilterEnable => match ops.filter_enable {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_FILTER_ENABLE unsupported".to_string())),
        },
        DemuxControl::FilterDisable => match ops.filter_disable {
            Some(f) => f(demux),
            None => Err(VlcError::Generic("DEMUX_FILTER_DISABLE unsupported".to_string())),
        },
        DemuxControl::TestAndClearFlags(flags) => match ops.test_and_clear_flags {
            Some(f) => f(demux, flags),
            None => Err(VlcError::Generic(
                "DEMUX_TEST_AND_CLEAR_FLAGS unsupported".to_string(),
            )),
        },
    }
}

/// Convenience wrapper for `demux_vaControl` (`demux_Control`).
#[inline]
pub fn demux_Control(demux: &mut Demux, query: DemuxControl<'_>) -> VlcResult<()> {
    demux_vaControl(demux, query)
}

// ============================================================================
// Demux Control Helper (`demux_vaControlHelper`)
// ============================================================================

/// Generic stream-backed `pf_control` helper (`demux_vaControlHelper`).
///
/// Computes length, time, position, and seek offsets from `[i_start, i_end)`,
/// `i_bitrate` (bits/sec), and block alignment `i_align` (bytes), while
/// forwarding capability/metadata queries directly to `s`.
pub fn demux_vaControlHelper(
    s: &mut dyn VlcStream,
    mut i_start: i64,
    mut i_end: i64,
    i_bitrate: i64,
    mut i_align: i32,
    query: DemuxControl<'_>,
) -> VlcResult<()> {
    if i_end < 0 {
        i_end = s.size().unwrap_or(0).min(i64::MAX as u64) as i64;
    }
    if i_start < 0 {
        i_start = 0;
    }
    if i_align <= 0 {
        i_align = 1;
    }
    let i_tell = s.tell().min(i64::MAX as u64) as i64;

    match query {
        DemuxControl::CanSeek(b) => {
            if (i_bitrate <= 0 && i_start >= i_end)
                || s.control(StreamControl::CanSeek(b)).is_err()
            {
                *b = false;
            }
            Ok(())
        }
        DemuxControl::CanPause(b) => s.control(StreamControl::CanPause(b)),
        DemuxControl::CanControlPace(b) => s.control(StreamControl::CanControlPace(b)),
        DemuxControl::GetPtsDelay(delay) => s.control(StreamControl::GetPtsDelay(delay)),
        DemuxControl::GetMeta(meta) => s.control(StreamControl::GetMeta(meta)),
        DemuxControl::GetSignal { quality, strength } => {
            s.control(StreamControl::GetSignal { quality, strength })
        }
        DemuxControl::GetType(ty) => s.control(StreamControl::GetType(ty)),
        DemuxControl::SetPauseState(paused) => s.control(StreamControl::SetPauseState(paused)),

        DemuxControl::GetLength(length) => {
            if i_bitrate > 0 && i_end > i_start {
                let bits = (i_end - i_start).saturating_mul(8);
                *length = vlc_tick_from_samples(bits, i_bitrate as u64);
                Ok(())
            } else {
                Err(VlcError::Generic("unknown length".to_string()))
            }
        }

        DemuxControl::GetTime(time) => {
            if i_bitrate > 0 && i_tell >= i_start {
                let bits = (i_tell - i_start).saturating_mul(8);
                *time = vlc_tick_from_samples(bits, i_bitrate as u64);
                Ok(())
            } else {
                Err(VlcError::Generic("unknown time".to_string()))
            }
        }

        DemuxControl::GetPosition(pf) => {
            if i_start < i_end {
                *pf = (i_tell - i_start) as f64 / (i_end - i_start) as f64;
                Ok(())
            } else {
                Err(VlcError::Generic("unknown position".to_string()))
            }
        }

        DemuxControl::GetNormalTime(_) => {
            Err(VlcError::Generic("normal time unsupported".to_string()))
        }

        DemuxControl::SetPosition { position: f, .. } => {
            if i_start < i_end && (0.0..=1.0).contains(&f) {
                let i_block = ((f * (i_end - i_start) as f64) / i_align as f64) as i64;
                let target = i_start.saturating_add(i_block.saturating_mul(i_align as i64));
                s.seek(target.max(0) as u64)
                    .map_err(|_| VlcError::Generic("seek failed".to_string()))
            } else {
                Err(VlcError::Generic("invalid position".to_string()))
            }
        }

        DemuxControl::SetTime { time: i64_val, .. } => {
            if i_bitrate > 0 && i64_val >= 0 {
                let denom = 8_i64.saturating_mul(i_align as i64);
                let i_block = samples_from_vlc_tick(i64_val, i_bitrate as u64) / denom;
                let target = i_start.saturating_add(i_block.saturating_mul(i_align as i64));
                s.seek(target.max(0) as u64)
                    .map_err(|_| VlcError::Generic("seek failed".to_string()))
            } else {
                Err(VlcError::Generic("invalid time".to_string()))
            }
        }

        DemuxControl::GetFps(_)
        | DemuxControl::HasUnsupportedMeta(_)
        | DemuxControl::SetNextDemuxTime(_)
        | DemuxControl::GetTitleInfo { .. }
        | DemuxControl::SetGroupDefault
        | DemuxControl::SetGroupAll
        | DemuxControl::SetGroupList(_)
        | DemuxControl::SetEs(_)
        | DemuxControl::SetEsList(_)
        | DemuxControl::GetAttachments(_)
        | DemuxControl::CanRecord(_)
        | DemuxControl::TestAndClearFlags(_)
        | DemuxControl::GetTitle(_)
        | DemuxControl::GetSeekpoint(_)
        | DemuxControl::NavActivate
        | DemuxControl::NavUp
        | DemuxControl::NavDown
        | DemuxControl::NavLeft
        | DemuxControl::NavRight
        | DemuxControl::NavPopup
        | DemuxControl::NavMenu
        | DemuxControl::FilterEnable
        | DemuxControl::FilterDisable => {
            Err(VlcError::Generic("unsupported helper query".to_string()))
        }

        DemuxControl::SetTitle(_)
        | DemuxControl::SetSeekpoint(_)
        | DemuxControl::SetRecordState { .. } => {
            Err(VlcError::InvalidArg(format!(
                "invalid query 0x{:x} in demux_vaControlHelper",
                query.query_id()
            )))
        }

        DemuxControl::CanControlRate(_) | DemuxControl::SetRate(_) => {
            Err(VlcError::Generic(format!(
                "unknown query 0x{:x} in demux_vaControlHelper",
                query.query_id()
            )))
        }
    }
}

// ============================================================================
// Packetizer Lifecycle (`demux_PacketizerNew`, `demux_PacketizerDestroy`)
// ============================================================================

/// Owns a packetizer `decoder_t` along with its input/output `EsFormat`
/// (`struct packetizer_owner`).
pub struct PacketizerOwner {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub description: Option<VlcMeta>,
    pub module_name: Option<String>,
    pub packetize: Option<fn(&mut PacketizerOwner, VlcFrame) -> Vec<VlcFrame>>,
    pub sys: Option<Box<dyn Any>>,
}

/// Allocates and initializes a packetizer for an elementary stream
/// (`demux_PacketizerNew`).
pub fn demux_PacketizerNew(
    p_fmt: &mut EsFormat,
    psz_msg: &str,
    registry: &ModuleRegistry,
) -> VlcResult<Box<PacketizerOwner>> {
    p_fmt.packetized = false;
    let fmt_in = p_fmt.clone();
    let fmt_out = EsFormat::init(fmt_in.cat, VlcFourcc::default());

    let mut owner = Box::new(PacketizerOwner {
        fmt_in,
        fmt_out,
        description: None,
        module_name: None,
        packetize: None,
        sys: None,
    });

    for m in &registry.packetizer_modules {
        let cat_match = m.cat == EsCategory::Unknown || m.cat == owner.fmt_in.cat;
        let codec_match = m.codec.map_or(true, |c| c == owner.fmt_in.codec);
        if cat_match && codec_match && (m.open)(&mut owner).is_ok() {
            owner.module_name = Some(m.name.to_string());
            return Ok(owner);
        }
    }

    p_fmt.clean();
    Err(VlcError::NotFound(format!(
        "cannot find packetizer for {psz_msg}"
    )))
}

/// Destroys a packetizer created by `demux_PacketizerNew` (`demux_PacketizerDestroy`).
pub fn demux_PacketizerDestroy(mut packetizer: Box<PacketizerOwner>) {
    packetizer.fmt_in.clean();
    packetizer.fmt_out.clean();
    packetizer.description = None;
    packetizer.sys = None;
}

// ============================================================================
// Utility Query Helpers
// ============================================================================

/// Tests and clears pending `INPUT_UPDATE_*` flags (`demux_TestAndClearFlags`).
pub fn demux_TestAndClearFlags(demux: &mut Demux, flags: u32) -> u32 {
    let mut update = flags;
    if demux_Control(demux, DemuxControl::TestAndClearFlags(&mut update)).is_err() {
        return 0;
    }
    update
}

/// Queries the current title index (`demux_GetTitle`), returning `0` on failure.
pub fn demux_GetTitle(demux: &mut Demux) -> i32 {
    let mut title = 0;
    if demux_Control(demux, DemuxControl::GetTitle(&mut title)).is_err() {
        return 0;
    }
    title
}

/// Queries the current seekpoint index (`demux_GetSeekpoint`), returning `0` on failure.
pub fn demux_GetSeekpoint(demux: &mut Demux) -> i32 {
    let mut seekpoint = 0;
    if demux_Control(demux, DemuxControl::GetSeekpoint(&mut seekpoint)).is_err() {
        return 0;
    }
    seekpoint
}

/// Clamps `pos` to `[0.0, 1.0]` and sends `DEMUX_SET_POSITION` (`demux_SetPosition`).
pub fn demux_SetPosition(demux: &mut Demux, pos: f64, precise: bool) -> VlcResult<()> {
    let clamped = pos.clamp(0.0, 1.0);
    demux_Control(
        demux,
        DemuxControl::SetPosition {
            position: clamped,
            precise,
        },
    )
}

/// Clamps `time` to `>= 0` and sends `DEMUX_SET_TIME` (`demux_SetTime`).
pub fn demux_SetTime(demux: &mut Demux, time: VlcTick, precise: bool) -> VlcResult<()> {
    demux_Control(
        demux,
        DemuxControl::SetTime {
            time: time.max(0),
            precise,
        },
    )
}

/// Checks whether the demux filepath or location ends with `extension` (`demux_IsPathExtension`).
pub fn demux_IsPathExtension(demux: &Demux, extension: &str) -> bool {
    let name = demux
        .psz_filepath
        .as_deref()
        .or(demux.psz_location.as_deref())
        .unwrap_or("");
    match name.rfind('.') {
        Some(idx) => name[idx..].eq_ignore_ascii_case(extension),
        None => false,
    }
}

/// Checks whether `psz_name` was explicitly forced as the demux name (`demux_IsForced`).
pub fn demux_IsForced(demux: &Demux, name: &str) -> bool {
    demux.psz_name.as_deref() == Some(name)
}

// ============================================================================
// Demux Filter Chain (`demux_FilterNew`, `demux_FilterChainNew`, Enable/Disable)
// ============================================================================

fn demux_FilterNew(
    p_next: Box<Demux>,
    p_name: Option<&str>,
    chain_cfg: Vec<(String, Option<String>)>,
    registry: &ModuleRegistry,
) -> Result<Box<Demux>, Box<Demux>> {
    let mut filter = Box::new(Demux {
        psz_name: None,
        psz_url: None,
        psz_location: None,
        psz_filepath: None,
        b_preparsing: false,
        force: false,
        p_input_item: None,
        source: Some(DemuxSource::Demux(p_next)),
        out: None,
        pf_readdir: None,
        pf_demux: None,
        pf_control: None,
        ops: None,
        sys: None,
        module: None,
        vars: HashMap::new(),
        chain_config: chain_cfg,
    });

    let target = p_name.unwrap_or("");
    let strict = p_name.is_some();

    if let Some(loaded) = load_demux_module(&mut filter, registry, "demux_filter", target, strict)
    {
        filter.module = Some(loaded);
        Ok(filter)
    } else {
        // Recover ownership of `p_next` without running `Drop` on it.
        let prev = match filter.source.take() {
            Some(DemuxSource::Demux(d)) => d,
            _ => unreachable!(),
        };
        Err(prev)
    }
}

/// Wraps `demux` in a colon-separated chain of `demux_filter` modules
/// (`demux_FilterChainNew`).
pub fn demux_FilterChainNew(
    mut p_demux: Box<Demux>,
    psz_chain: &str,
    registry: &ModuleRegistry,
) -> Box<Demux> {
    if psz_chain.is_empty() {
        return p_demux;
    }

    let mut parser = Some(psz_chain.to_string());
    while let Some(current) = parser {
        let (name, cfg, rest) = config_ChainCreate(&current);
        parser = rest;

        let opt_name = if name.is_empty() { None } else { Some(name.as_str()) };
        match demux_FilterNew(p_demux, opt_name, cfg, registry) {
            Ok(filter) => p_demux = filter,
            Err(original) => p_demux = original,
        }
    }

    p_demux
}

fn demux_filter_enable_disable(p_demux: &mut Demux, psz_demux: &str, b_enable: bool) -> bool {
    if psz_demux.is_empty() {
        return false;
    }

    let matches = p_demux.module.as_ref().is_some_and(|m| {
        m.short_name == psz_demux || m.long_name == psz_demux
    });

    if matches {
        let query = if b_enable {
            DemuxControl::FilterEnable
        } else {
            DemuxControl::FilterDisable
        };
        let _ = demux_Control(p_demux, query);
        return true;
    }

    false
}

/// Enables a matching demux filter (`demux_FilterEnable`).
pub fn demux_FilterEnable(p_demux_chain: &mut Demux, psz_demux: &str) -> bool {
    demux_filter_enable_disable(p_demux_chain, psz_demux, true)
}

/// Disables a matching demux filter (`demux_FilterDisable`).
pub fn demux_FilterDisable(p_demux_chain: &mut Demux, psz_demux: &str) -> bool {
    demux_filter_enable_disable(p_demux_chain, psz_demux, false)
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    struct MockStream {
        pos: u64,
        data_len: u64,
        mime: Option<String>,
        seekable: bool,
        pausable: bool,
        paused: bool,
        pts_delay: VlcTick,
        fail_seek: bool,
    }

    impl MockStream {
        fn new(data_len: u64) -> Self {
            Self {
                pos: 0,
                data_len,
                mime: None,
                seekable: true,
                pausable: true,
                paused: false,
                pts_delay: vlc_tick_from_ms(300),
                fail_seek: false,
            }
        }
    }

    impl VlcStream for MockStream {
        fn tell(&self) -> u64 {
            self.pos
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            if self.fail_seek || offset > self.data_len {
                return Err(VlcError::Io("seek failed".to_string()));
            }
            self.pos = offset;
            Ok(())
        }

        fn size(&self) -> Option<u64> {
            Some(self.data_len)
        }

        fn mime_type(&self) -> Option<String> {
            self.mime.clone()
        }

        fn control(&mut self, query: StreamControl<'_>) -> VlcResult<()> {
            match query {
                StreamControl::CanSeek(b) => *b = self.seekable,
                StreamControl::CanPause(b) => *b = self.pausable,
                StreamControl::CanControlPace(b) => *b = true,
                StreamControl::GetPtsDelay(d) => *d = self.pts_delay,
                StreamControl::SetPauseState(p) => self.paused = p,
                _ => return Err(VlcError::Unsupported("unsupported".to_string())),
            }
            Ok(())
        }
    }

    struct MockEsOut {
        posted: Rc<RefCell<Vec<InputItemNode>>>,
    }

    impl EsOut for MockEsOut {
        fn post_subnode(&mut self, node: InputItemNode) -> VlcResult<()> {
            self.posted.borrow_mut().push(node);
            Ok(())
        }
    }

    #[test]
    fn mime_type_mapping_matches_upstream_table() {
        assert_eq!(demux_NameFromMimeType("audio/aac"), "m4a");
        assert_eq!(demux_NameFromMimeType("audio/aacp"), "m4a");
        assert_eq!(demux_NameFromMimeType("Audio/MPEG"), "mp3");
        assert_eq!(demux_NameFromMimeType("video/dv"), "rawdv");
        assert_eq!(demux_NameFromMimeType("video/mp2p"), "ps");
        assert_eq!(demux_NameFromMimeType("VIDEO/MP2T"), "ts");
        assert_eq!(demux_NameFromMimeType("video/nsa"), "nsv");
        assert_eq!(demux_NameFromMimeType("video/nsv"), "nsv");
        assert_eq!(demux_NameFromMimeType("video/MP1S"), "any");
        assert_eq!(demux_NameFromMimeType("application/octet-stream"), "any");
    }

    #[test]
    fn new_advanced_url_parsing_probe_rewind_and_ext_resolution() {
        fn fail_after_advance(d: &mut Demux) -> VlcResult<()> {
            // Advance stream offset before failing so next probe must rewind to 0.
            let _ = d.stream_mut().unwrap().seek(64);
            d.pf_demux = Some(|_| VLC_DEMUXER_EOF);
            Err(VlcError::NotFound("probe mismatch".to_string()))
        }

        fn open_mpga(d: &mut Demux) -> VlcResult<()> {
            // Verify demux_Probe rewound the stream offset back to 0.
            assert_eq!(d.stream().unwrap().tell(), 0);
            assert!(!d.force);
            d.pf_demux = Some(|_| VLC_DEMUXER_SUCCESS);
            Ok(())
        }

        let mut reg = ModuleRegistry::new();
        reg.register_demux(DemuxModule {
            object_name: "bad_probe",
            short_name: "bad",
            long_name: "Bad Probe",
            capability: "demux",
            shortcuts: &["mpga"],
            score: 100,
            open: fail_after_advance,
        });
        reg.register_demux(DemuxModule {
            object_name: "mpga_real",
            short_name: "mpga",
            long_name: "MPEG Audio",
            capability: "demux",
            shortcuts: &["mpga", "ext-mp3"],
            score: 50,
            open: open_mpga,
        });

        // Missing ':' must fail with InvalidArg.
        assert!(matches!(
            demux_NewAdvanced(None, "any", "no_scheme.mp3", Box::new(MockStream::new(1024)), None, false, &reg),
            Err(VlcError::InvalidArg(_))
        ));

        let demux = demux_NewAdvanced(
            None,
            "any",
            "file:///music/test%20song.MP3",
            Box::new(MockStream::new(1024)),
            None,
            true,
            &reg,
        )
        .expect("should resolve .MP3 in preparsing mode to mpga");

        assert_eq!(demux.psz_filepath.as_deref(), Some("/music/test song.MP3"));
        assert_eq!(demux.psz_location.as_deref(), Some("/music/test%20song.MP3"));
        assert_eq!(
            demux.vars.get("module-name"),
            Some(&VlcValue::String("mpga_real".to_string()))
        );
    }

    #[test]
    fn control_helper_computes_time_length_position_and_aligned_seek() {
        // 1_000_000 bits/sec = 125_000 bytes/sec; 250_000 bytes => 2 seconds.
        let mut stream = MockStream::new(250_000);
        stream.seek(125_000).unwrap();

        let mut can_seek = false;
        demux_vaControlHelper(
            &mut stream,
            0,
            -1,
            1_000_000,
            16,
            DemuxControl::CanSeek(&mut can_seek),
        )
        .unwrap();
        assert!(can_seek);

        let mut length = 0;
        demux_vaControlHelper(
            &mut stream,
            0,
            -1,
            1_000_000,
            16,
            DemuxControl::GetLength(&mut length),
        )
        .unwrap();
        assert_eq!(length, vlc_tick_from_sec(2));

        let mut time = 0;
        demux_vaControlHelper(
            &mut stream,
            0,
            -1,
            1_000_000,
            16,
            DemuxControl::GetTime(&mut time),
        )
        .unwrap();
        assert_eq!(time, vlc_tick_from_sec(1));

        let mut pos = 0.0;
        demux_vaControlHelper(
            &mut stream,
            0,
            -1,
            1_000_000,
            16,
            DemuxControl::GetPosition(&mut pos),
        )
        .unwrap();
        assert!((pos - 0.5).abs() < 1e-9);

        // Seek to 0.25 with align=16: floor((0.25 * 250_000) / 16) * 16 = 3906 * 16 = 62496.
        demux_vaControlHelper(
            &mut stream,
            0,
            -1,
            1_000_000,
            16,
            DemuxControl::SetPosition {
                position: 0.25,
                precise: true,
            },
        )
        .unwrap();
        assert_eq!(stream.tell(), 62_496);

        // Seek by time = 1.5s => 1_500_000 bits / (8 * 16) = 11718 blocks => 187488 bytes.
        demux_vaControlHelper(
            &mut stream,
            0,
            -1,
            1_000_000,
            16,
            DemuxControl::SetTime {
                time: vlc_tick_from_ms(1500),
                precise: false,
            },
        )
        .unwrap();
        assert_eq!(stream.tell(), 187_488);
    }

    #[test]
    fn demux_control_dispatch_and_directory_readdir() {
        let posted = Rc::new(RefCell::new(Vec::new()));

        fn open_dir(d: &mut Demux) -> VlcResult<()> {
            d.ops = Some(DemuxCallbacks {
                readdir: Some(|_d, node| {
                    node.append_item(InputItem {
                        uri: "file:///a.mkv".to_string(),
                        name: "a.mkv".to_string(),
                        ..Default::default()
                    });
                    Ok(())
                }),
                get_title: Some(|_d, t| {
                    *t = 3;
                    Ok(())
                }),
                test_and_clear_flags: Some(|_d, flags| {
                    *flags &= INPUT_UPDATE_TITLE;
                    Ok(())
                }),
                ..Default::default()
            });
            Ok(())
        }

        let mut reg = ModuleRegistry::new();
        reg.register_demux(DemuxModule {
            object_name: "dir_demux",
            short_name: "dir",
            long_name: "Directory",
            capability: "demux",
            shortcuts: &["dir"],
            score: 10,
            open: open_dir,
        });

        let mut demux = demux_NewAdvanced(
            Some(InputItem {
                uri: "file:///folder".to_string(),
                name: "folder".to_string(),
                ..Default::default()
            }),
            "dir",
            "file:///folder",
            Box::new(MockStream::new(0)),
            Some(Box::new(MockEsOut {
                posted: Rc::clone(&posted),
            })),
            false,
            &reg,
        )
        .unwrap();

        // Unimplemented capability returns false with Ok(()).
        let mut can_seek = true;
        demux_Control(&mut demux, DemuxControl::CanSeek(&mut can_seek)).unwrap();
        assert!(!can_seek);

        assert_eq!(demux_GetTitle(&mut demux), 3);
        assert_eq!(demux_GetSeekpoint(&mut demux), 0);
        assert_eq!(
            demux_TestAndClearFlags(&mut demux, INPUT_UPDATE_TITLE | INPUT_UPDATE_META),
            INPUT_UPDATE_TITLE
        );

        let status = demux_Demux(&mut demux);
        assert_eq!(status, VLC_DEMUXER_EOF);
        assert_eq!(posted.borrow().len(), 1);
        assert_eq!(posted.borrow()[0].children.len(), 1);
        assert_eq!(posted.borrow()[0].children[0].item.name, "a.mkv");
    }

    #[test]
    fn filter_chain_parsing_enable_disable_and_packetizer() {
        fn open_base(d: &mut Demux) -> VlcResult<()> {
            d.pf_demux = Some(|_| VLC_DEMUXER_SUCCESS);
            Ok(())
        }

        fn open_filter(d: &mut Demux) -> VlcResult<()> {
            d.sys = Some(Box::new(false));
            d.ops = Some(DemuxCallbacks {
                filter_enable: Some(|d| {
                    if let Some(flag) = d.sys.as_mut().and_then(|s| s.downcast_mut::<bool>()) {
                        *flag = true;
                    }
                    Ok(())
                }),
                filter_disable: Some(|d| {
                    if let Some(flag) = d.sys.as_mut().and_then(|s| s.downcast_mut::<bool>()) {
                        *flag = false;
                    }
                    Ok(())
                }),
                ..Default::default()
            });
            Ok(())
        }

        let mut reg = ModuleRegistry::new();
        reg.register_demux(DemuxModule {
            object_name: "base",
            short_name: "base",
            long_name: "Base",
            capability: "demux",
            shortcuts: &[],
            score: 10,
            open: open_base,
        });
        reg.register_demux(DemuxModule {
            object_name: "demux_stl",
            short_name: "stl",
            long_name: "STL Filter",
            capability: "demux_filter",
            shortcuts: &[],
            score: 10,
            open: open_filter,
        });
        reg.register_packetizer(PacketizerModule {
            name: "h264_packetizer",
            cat: EsCategory::Video,
            codec: Some(VlcFourcc::from_bytes(*b"h264")),
            open: |_owner| Ok(()),
        });

        let base = demux_New("base", "file:///clip.mp4", Box::new(MockStream::new(100)), None, &reg)
            .unwrap();
        let mut chain = demux_FilterChainNew(base, "missing_filter:stl{offset=10}", &reg);

        assert_eq!(
            chain.chain_config,
            vec![("offset".to_string(), Some("10".to_string()))]
        );
        assert!(demux_FilterEnable(&mut chain, "stl"));
        assert_eq!(
            chain.sys.as_ref().and_then(|s| s.downcast_ref::<bool>()).copied(),
            Some(true)
        );
        assert!(demux_FilterDisable(&mut chain, "STL Filter"));
        assert_eq!(
            chain.sys.as_ref().and_then(|s| s.downcast_ref::<bool>()).copied(),
            Some(false)
        );
        assert!(!demux_FilterEnable(&mut chain, "other"));

        let mut fmt = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let pkt = demux_PacketizerNew(&mut fmt, "h264", &reg).unwrap();
        assert!(!fmt.packetized);
        assert_eq!(pkt.module_name.as_deref(), Some("h264_packetizer"));
        demux_PacketizerDestroy(pkt);
    }
}
