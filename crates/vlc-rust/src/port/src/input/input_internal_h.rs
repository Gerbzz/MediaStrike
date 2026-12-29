//! Pure-Rust port of `videolan/vlc` `src/input/input_internal.h`.
//!
//! Upstream provenance:
//! - File: `src/input/input_internal.h` (Internal input structures)
//! - Copyright (C) 1998-2006 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later compatible.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Input capability flag: stream supports seeking (`VLC_INPUT_CAPABILITIES_SEEKABLE`).
pub const VLC_INPUT_CAPABILITIES_SEEKABLE: u32 = 1 << 0;
/// Input capability flag: stream supports pausing (`VLC_INPUT_CAPABILITIES_PAUSEABLE`).
pub const VLC_INPUT_CAPABILITIES_PAUSEABLE: u32 = 1 << 1;
/// Input capability flag: stream supports playback rate changes (`VLC_INPUT_CAPABILITIES_CHANGE_RATE`).
pub const VLC_INPUT_CAPABILITIES_CHANGE_RATE: u32 = 1 << 2;
/// Input capability flag: stream supports rewinding (`VLC_INPUT_CAPABILITIES_REWINDABLE`).
pub const VLC_INPUT_CAPABILITIES_REWINDABLE: u32 = 1 << 3;

/// Maximum number of queued control commands in the input FIFO (`INPUT_CONTROL_FIFO_SIZE`).
pub const INPUT_CONTROL_FIFO_SIZE: usize = 100;

/// Upper bound on PTS delay (`INPUT_PTS_DELAY_MAX = VLC_TICK_FROM_SEC(60)`).
pub const INPUT_PTS_DELAY_MAX: VlcTick = vlc_tick_from_sec(60);

/// Mode of an input thread (`enum input_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputType {
    #[default]
    Playback,
    Preparsing,
    Thumbnailing,
}

/// Input lifecycle state (`enum input_state_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum InputState {
    #[default]
    Init = 0,
    Opening = 1,
    Playing = 2,
    Pause = 3,
    End = 4,
    Error = 5,
}

/// Input event discriminant (`enum input_event_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputEventType {
    State,
    Dead,
    Eof,
    Rate,
    Capabilities,
    Times,
    OutputClock,
    Title,
    Chapter,
    Program,
    Es,
    Record,
    ItemMeta,
    ItemInfo,
    ItemEpg,
    Statistics,
    Signal,
    Bookmark,
    Cache,
    Vout,
    OutputState,
    Subitems,
    VbiPage,
    VbiTransparency,
    SubsFps,
    ThumbnailReady,
    Attachments,
    NavFailed,
    MouseLeft,
    FrameNextStatus,
    FramePreviousStatus,
}

/// Mouse pause policy (`enum vlc_mouse_pause_policy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMousePausePolicy {
    #[default]
    Disabled,
    ImmediatePauseOnReleased,
}

/// Hardware decoding preference in input configuration (`hw_dec` enum in `vlc_input_thread_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputHwDecCfg {
    #[default]
    Default,
    Disabled,
    Enabled,
}

/// Video output ordering (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    Primary,
    Secondary,
}

/// Elementary stream track identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub id: u64,
    pub str_id: String,
    pub category: EsCategory,
}

impl VlcEsId {
    pub fn new(id: u64, str_id: impl Into<String>, category: EsCategory) -> Self {
        Self {
            id,
            str_id: str_id.into(),
            category,
        }
    }
}

/// Spherical/360° viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Mouse pointer state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: i32,
    pub b_double_click: bool,
}

/// Input title metadata (`input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: String,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoint_count: usize,
}

/// Input binary attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Elementary stream format summary (`es_format_t` projection).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub language: Option<String>,
    pub description: Option<String>,
    pub bitrate: u32,
}

/// Snapshot of input statistics (`input_stats_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct InputStatsSnapshot {
    pub i_read_packets: u64,
    pub i_read_bytes: u64,
    pub f_input_bitrate: f32,
    pub i_demux_read_packets: u64,
    pub i_demux_read_bytes: u64,
    pub f_demux_bitrate: f32,
    pub i_demux_corrupted: u64,
    pub i_demux_discontinuity: u64,
    pub i_decoded_audio: u64,
    pub i_decoded_video: u64,
    pub i_played_abuffers: u64,
    pub i_lost_abuffers: u64,
    pub i_displayed_pictures: u64,
    pub i_late_pictures: u64,
    pub i_lost_pictures: u64,
}

/// Lightweight descriptor for an input item (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

/// Node in a preparsed subitem tree (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemNode {
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

/// Slave media source descriptor (`input_item_slave_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemSlave {
    pub uri: String,
    pub category: EsCategory,
    pub priority: u32,
    pub forced: bool,
}

/// Opaque handle representing a video output thread (`vout_thread_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutThread {
    pub id: u64,
    pub name: String,
}

/// Opaque handle representing a picture thumbnail (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPicture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub frame: VlcFrame,
}

/// Opaque handle representing a renderer target (`vlc_renderer_item_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcRendererItem {
    pub name: String,
    pub renderer_type: String,
    pub sout: String,
}

/// Opaque handle representing an input resource pool (`input_resource_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputResource {
    pub name: String,
}

/// Opaque handle representing an input source (`input_source_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputSource {
    pub uri: String,
    pub can_pace_control: bool,
}

/// Opaque handle representing a stream output (`sout_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SoutStream {
    pub chain: String,
}

/// Opaque handle representing an input ES output (`struct vlc_input_es_out`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcInputEsOut {
    pub name: String,
}

/// Base VLC object metadata (`struct vlc_object_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObject {
    pub name: String,
    pub obj_type: String,
}

/// State change event payload (`struct vlc_input_event_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcInputEventState {
    pub value: InputState,
    /// Only valid for `InputState::Pause` and `InputState::Playing`.
    pub date: VlcTick,
}

/// Playback timing event payload (`struct vlc_input_event_times`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcInputEventTimes {
    pub position: f64,
    pub time: VlcTick,
    pub normal_time: VlcTick,
    pub length: VlcTick,
    pub live: bool,
}

/// Output clock synchronization payload (`struct vlc_input_event_output_clock`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInputEventOutputClock {
    pub id: Option<VlcEsId>,
    pub master: bool,
    pub system_ts: VlcTick,
    pub ts: VlcTick,
    pub rate: f64,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Title event action (`struct vlc_input_event_title`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcInputEventTitle {
    NewList(Vec<InputTitle>),
    Selected(usize),
}

/// Chapter change payload (`struct vlc_input_event_chapter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcInputEventChapter {
    pub title: i32,
    pub seekpoint: i32,
}

/// Program event action (`struct vlc_input_event_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcInputProgramAction {
    Added { title: Option<String> },
    Deleted,
    Updated { title: Option<String> },
    Selected,
    Scrambled(bool),
}

/// Program event payload (`struct vlc_input_event_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputEventProgram {
    pub id: i32,
    pub action: VlcInputProgramAction,
}

/// ES track event action (`struct vlc_input_event_es`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcInputEsAction {
    Added,
    Deleted,
    Updated,
    Selected,
    Unselected,
}

/// Elementary stream event payload (`struct vlc_input_event_es`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputEventEs {
    pub action: VlcInputEsAction,
    pub id: Option<VlcEsId>,
    pub title: Option<String>,
    pub fmt: Option<InputEsFormat>,
    pub forced: bool,
    pub vout_order: VlcVoutOrder,
}

/// Demux signal quality/strength payload (`struct vlc_input_event_signal`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcInputEventSignal {
    pub quality: f32,
    pub strength: f32,
}

/// Vout lifecycle action (`struct vlc_input_event_vout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcInputVoutAction {
    Started,
    Stopped,
}

/// Video output event payload (`struct vlc_input_event_vout`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputEventVout {
    pub action: VlcInputVoutAction,
    pub vout: Option<VoutThread>,
    pub order: VlcVoutOrder,
    pub id: Option<VlcEsId>,
}

/// Output state action (`struct vlc_input_event_output_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcInputOutputStateAction {
    Resumed,
    Paused,
}

/// Output pause/resume payload (`struct vlc_input_event_output_state`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputEventOutputState {
    pub action: VlcInputOutputStateAction,
    pub paused_date: VlcTick,
    pub id: Option<VlcEsId>,
}

/// Attachments event payload (`struct vlc_input_event_attachments`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputEventAttachments {
    pub attachments: Vec<InputAttachment>,
}

/// Mouse event payload (`struct vlc_input_event_mouse`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcInputEventMouse {
    pub oldmouse: VlcMouse,
    pub newmouse: VlcMouse,
}

/// Unified input event tagged union (`struct vlc_input_event`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcInputEvent {
    State(VlcInputEventState),
    Dead,
    Eof,
    Rate(f32),
    Capabilities(u32),
    Times(VlcInputEventTimes),
    OutputClock(VlcInputEventOutputClock),
    Title(VlcInputEventTitle),
    Chapter(VlcInputEventChapter),
    Program(VlcInputEventProgram),
    Es(VlcInputEventEs),
    Record(bool),
    ItemMeta,
    ItemInfo,
    ItemEpg,
    Statistics(InputStatsSnapshot),
    Signal(VlcInputEventSignal),
    Bookmark,
    Cache(f32),
    Vout(VlcInputEventVout),
    OutputState(VlcInputEventOutputState),
    Subitems(InputItemNode),
    VbiPage(u32),
    VbiTransparency(bool),
    SubsFps(f32),
    ThumbnailReady(VlcPicture),
    Attachments(VlcInputEventAttachments),
    NavFailed(i32),
    MouseLeft(VlcInputEventMouse),
    FrameNextStatus(i32),
    FramePreviousStatus(i32),
}

impl VlcInputEvent {
    /// Returns the corresponding `InputEventType` discriminant for this event.
    pub fn event_type(&self) -> InputEventType {
        match self {
            Self::State(_) => InputEventType::State,
            Self::Dead => InputEventType::Dead,
            Self::Eof => InputEventType::Eof,
            Self::Rate(_) => InputEventType::Rate,
            Self::Capabilities(_) => InputEventType::Capabilities,
            Self::Times(_) => InputEventType::Times,
            Self::OutputClock(_) => InputEventType::OutputClock,
            Self::Title(_) => InputEventType::Title,
            Self::Chapter(_) => InputEventType::Chapter,
            Self::Program(_) => InputEventType::Program,
            Self::Es(_) => InputEventType::Es,
            Self::Record(_) => InputEventType::Record,
            Self::ItemMeta => InputEventType::ItemMeta,
            Self::ItemInfo => InputEventType::ItemInfo,
            Self::ItemEpg => InputEventType::ItemEpg,
            Self::Statistics(_) => InputEventType::Statistics,
            Self::Signal(_) => InputEventType::Signal,
            Self::Bookmark => InputEventType::Bookmark,
            Self::Cache(_) => InputEventType::Cache,
            Self::Vout(_) => InputEventType::Vout,
            Self::OutputState(_) => InputEventType::OutputState,
            Self::Subitems(_) => InputEventType::Subitems,
            Self::VbiPage(_) => InputEventType::VbiPage,
            Self::VbiTransparency(_) => InputEventType::VbiTransparency,
            Self::SubsFps(_) => InputEventType::SubsFps,
            Self::ThumbnailReady(_) => InputEventType::ThumbnailReady,
            Self::Attachments(_) => InputEventType::Attachments,
            Self::NavFailed(_) => InputEventType::NavFailed,
            Self::MouseLeft(_) => InputEventType::MouseLeft,
            Self::FrameNextStatus(_) => InputEventType::FrameNextStatus,
            Self::FramePreviousStatus(_) => InputEventType::FramePreviousStatus,
        }
    }
}

/// Callback interface equivalent to `struct vlc_input_thread_callbacks`.
pub type InputEventCallback = Arc<dyn Fn(&InputThread, &VlcInputEvent) -> bool + Send + Sync>;

/// Input thread creation configuration (`struct vlc_input_thread_cfg`).
#[derive(Clone, Default)]
pub struct VlcInputThreadCfg {
    pub input_type: InputType,
    pub hw_dec: InputHwDecCfg,
    pub resource: Option<InputResource>,
    pub renderer: Option<VlcRendererItem>,
    pub on_event: Option<InputEventCallback>,
    pub preparsing_subitems: bool,
    pub interact: bool,
}

impl fmt::Debug for VlcInputThreadCfg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcInputThreadCfg")
            .field("input_type", &self.input_type)
            .field("hw_dec", &self.hw_dec)
            .field("resource", &self.resource)
            .field("renderer", &self.renderer)
            .field("has_on_event", &self.on_event.is_some())
            .field("preparsing_subitems", &self.preparsing_subitems)
            .field("interact", &self.interact)
            .finish()
    }
}

/// Control command identifiers (`enum input_control_e`).
///
/// Note: `NavActivate`..`NavMenu` maintain contiguous ordering matching
/// upstream `INPUT_NAV_*` / `DEMUX_NAV_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum InputControlType {
    SetState = 0,
    SetRate,
    SetPosition,
    SetTime,
    SetProgram,
    SetTitle,
    SetTitleNext,
    SetTitlePrev,
    SetSeekpoint,
    SetSeekpointNext,
    SetSeekpointPrev,
    SetBookmark,
    ResetPosition,
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    SetEs,
    SetEsList,
    UnsetEs,
    RestartEs,
    SetEsCatIds,
    SetViewpoint,
    SetInitialViewpoint,
    UpdateViewpoint,
    SetCategoryDelay,
    SetEsDelay,
    AddSlave,
    SetSubsFps,
    SetRecordState,
    SetFrameNext,
    SetFramePrevious,
    NeedDataFrameNext,
    SeekFramePrevious,
    SetRenderer,
    SetVbiPage,
    SetVbiTransparency,
}

/// Parameter union for an input control command (`input_control_param_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputControlParam {
    None,
    Val(VlcValue),
    Viewpoint(VlcViewpoint),
    Id(VlcEsId),
    List {
        cat: EsCategory,
        ids: Vec<VlcEsId>,
    },
    Time {
        fast_seek: bool,
        val: VlcTick,
    },
    Pos {
        fast_seek: bool,
        val: f64,
    },
    CatDelay {
        cat: EsCategory,
        delay: VlcTick,
    },
    CatIds {
        cat: EsCategory,
        str_ids: String,
    },
    EsDelay {
        id: VlcEsId,
        delay: VlcTick,
    },
    VbiPage {
        id: VlcEsId,
        page: u32,
    },
    VbiTransparency {
        id: VlcEsId,
        enabled: bool,
    },
    RecordState {
        enabled: bool,
        dir_path: Option<String>,
    },
    FramePreviousSeek {
        pts: VlcTick,
        frame_rate: u32,
        frame_rate_base: u32,
        steps: i32,
        failed: bool,
    },
}

/// Queued control entry (`input_control_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputControl {
    pub control_type: InputControlType,
    pub param: InputControlParam,
}

/// Previous-frame stepping state inside `input_thread_private_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct InputPrevFrameState {
    pub last_pts: VlcTick,
    pub enabled: bool,
    pub end: bool,
}

/// Sliding two-sample rate estimator (`input_rate_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct InputRateSample {
    pub value: u64,
    pub date: VlcTick,
}

/// Thread-safe bitrate/packet rate tracker (`input_rate_t`).
#[derive(Debug, Default)]
pub struct InputRate {
    inner: Mutex<InputRateInner>,
}

#[derive(Debug, Default)]
struct InputRateInner {
    updates: u64,
    value: u64,
    samples: [InputRateSample; 2],
}

impl InputRate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records `value` bytes/packets at timestamp `date` (`input_rate_Add`).
    pub fn add(&self, value: u64, date: VlcTick) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.updates = inner.updates.saturating_add(1);
        inner.value = inner.value.saturating_add(value);

        if inner.samples[0].date == VLC_TICK_INVALID {
            inner.samples[0] = InputRateSample {
                value: inner.value,
                date,
            };
            inner.samples[1] = inner.samples[0];
        } else if date.saturating_sub(inner.samples[0].date) >= vlc_tick_from_sec(1) {
            inner.samples[1] = inner.samples[0];
            inner.samples[0] = InputRateSample {
                value: inner.value,
                date,
            };
        }
    }

    /// Computes instantaneous byte/unit rate per microsecond tick window as bits/sec
    /// (or units/sec scaled to `CLOCK_FREQ`), matching VLC's two-sample window.
    pub fn compute_bitrate_bps(&self) -> f32 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let dt = inner.samples[0].date.saturating_sub(inner.samples[1].date);
        if dt <= 0 {
            return 0.0;
        }
        let dbytes = inner.samples[0]
            .value
            .saturating_sub(inner.samples[1].value);
        ((dbytes as f64 * 8.0 * CLOCK_FREQ as f64) / dt as f64) as f32
    }

    pub fn total_updates(&self) -> u64 {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .updates
    }

    pub fn total_value(&self) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).value
    }
}

/// Atomic input statistics (`struct input_stats`).
#[derive(Debug, Default)]
pub struct InputStats {
    pub input_bitrate: InputRate,
    pub demux_bitrate: InputRate,
    pub demux_corrupted: AtomicU64,
    pub demux_discontinuity: AtomicU64,
    pub decoded_audio: AtomicU64,
    pub decoded_video: AtomicU64,
    pub played_abuffers: AtomicU64,
    pub lost_abuffers: AtomicU64,
    pub displayed_pictures: AtomicU64,
    pub late_pictures: AtomicU64,
    pub lost_pictures: AtomicU64,
}

impl InputStats {
    /// Creates zero-initialized input stats (`input_stats_Create`).
    pub fn create() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Computes a consistent snapshot (`input_stats_Compute`).
    pub fn compute(&self) -> InputStatsSnapshot {
        InputStatsSnapshot {
            i_read_packets: self.input_bitrate.total_updates(),
            i_read_bytes: self.input_bitrate.total_value(),
            f_input_bitrate: self.input_bitrate.compute_bitrate_bps(),
            i_demux_read_packets: self.demux_bitrate.total_updates(),
            i_demux_read_bytes: self.demux_bitrate.total_value(),
            f_demux_bitrate: self.demux_bitrate.compute_bitrate_bps(),
            i_demux_corrupted: self.demux_corrupted.load(Ordering::Relaxed),
            i_demux_discontinuity: self.demux_discontinuity.load(Ordering::Relaxed),
            i_decoded_audio: self.decoded_audio.load(Ordering::Relaxed),
            i_decoded_video: self.decoded_video.load(Ordering::Relaxed),
            i_played_abuffers: self.played_abuffers.load(Ordering::Relaxed),
            i_lost_abuffers: self.lost_abuffers.load(Ordering::Relaxed),
            i_displayed_pictures: self.displayed_pictures.load(Ordering::Relaxed),
            i_late_pictures: self.late_pictures.load(Ordering::Relaxed),
            i_lost_pictures: self.lost_pictures.load(Ordering::Relaxed),
        }
    }
}

/// Private state of an input thread (`struct input_thread_private_t`).
pub struct InputThreadPrivate {
    pub obj: VlcObject,
    pub on_event: Option<InputEventCallback>,

    pub input_type: InputType,
    pub hw_dec: bool,
    pub preparse_subitems: bool,

    // Current state
    pub state: Mutex<InputState>,
    pub is_running: Mutex<bool>,
    pub is_stopped: Mutex<bool>,
    pub b_recording: Mutex<bool>,
    pub b_pause_after_buffering: Mutex<bool>,
    pub rate: Mutex<f32>,

    // Playtime configuration and state
    pub i_start: VlcTick,
    pub i_stop: VlcTick,

    // Delays
    pub b_low_delay: bool,
    pub i_jitter_max: VlcTick,
    pub category_delays: Mutex<[(EsCategory, VlcTick); 5]>,
    pub es_cat_ids: Mutex<Vec<(EsCategory, String)>>,
    pub program_id: Mutex<Option<i32>>,

    // Output
    pub b_out_pace_control: bool,
    pub sout: Option<SoutStream>,
    pub es_out: Option<VlcInputEsOut>,
    pub es_out_display: Option<VlcInputEsOut>,
    pub viewpoint: Mutex<VlcViewpoint>,
    pub viewpoint_changed: Mutex<bool>,
    pub renderer: Option<VlcRendererItem>,

    pub i_title_offset: i32,
    pub i_seekpoint_offset: i32,

    // Attachments
    pub attachments: Mutex<Vec<InputAttachment>>,

    // Main input item & sources
    pub item: Mutex<InputItem>,
    pub master: Option<InputSource>,
    pub slaves: Mutex<Vec<InputSource>>,
    pub slave_subs_rate: f32,

    // Resources & stats
    pub resource: Option<InputResource>,
    pub stats: Arc<InputStats>,

    // Control FIFO (`lock_control` / `wait_control` / `control[INPUT_CONTROL_FIFO_SIZE]`)
    control_lock: Mutex<VecDeque<InputControl>>,
    control_wait: Condvar,

    // Previous/next frame state
    pub prev_frame: Mutex<InputPrevFrameState>,
    pub next_frame_need_data: Mutex<bool>,
}

impl fmt::Debug for InputThreadPrivate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputThreadPrivate")
            .field("obj", &self.obj)
            .field("input_type", &self.input_type)
            .field("hw_dec", &self.hw_dec)
            .field("i_start", &self.i_start)
            .field("i_stop", &self.i_stop)
            .field("b_out_pace_control", &self.b_out_pace_control)
            .finish()
    }
}

/// Public handle to a VLC input thread (`input_thread_t`).
#[derive(Debug, Clone)]
pub struct InputThread {
    priv_data: Arc<InputThreadPrivate>,
}

impl InputThread {
    /// Creates a new `InputThread` (`input_Create`).
    pub fn create(
        parent: Option<VlcObject>,
        item: InputItem,
        cfg: VlcInputThreadCfg,
    ) -> VlcResult<Self> {
        let hw_dec = match cfg.hw_dec {
            InputHwDecCfg::Disabled => false,
            InputHwDecCfg::Default | InputHwDecCfg::Enabled => true,
        };
        let obj = parent.unwrap_or_else(|| VlcObject {
            name: "input".to_string(),
            obj_type: "input_thread_t".to_string(),
        });

        let priv_data = Arc::new(InputThreadPrivate {
            obj,
            on_event: cfg.on_event,
            input_type: cfg.input_type,
            hw_dec,
            preparse_subitems: cfg.preparsing_subitems,
            state: Mutex::new(InputState::Init),
            is_running: Mutex::new(false),
            is_stopped: Mutex::new(false),
            b_recording: Mutex::new(false),
            b_pause_after_buffering: Mutex::new(false),
            rate: Mutex::new(1.0),
            i_start: 0,
            i_stop: 0,
            b_low_delay: false,
            i_jitter_max: 0,
            category_delays: Mutex::new([
                (EsCategory::Unknown, 0),
                (EsCategory::Video, 0),
                (EsCategory::Audio, 0),
                (EsCategory::Spu, 0),
                (EsCategory::Data, 0),
            ]),
            es_cat_ids: Mutex::new(Vec::new()),
            program_id: Mutex::new(None),
            b_out_pace_control: false,
            sout: None,
            es_out: None,
            es_out_display: None,
            viewpoint: Mutex::new(VlcViewpoint::default()),
            viewpoint_changed: Mutex::new(false),
            renderer: cfg.renderer,
            i_title_offset: 0,
            i_seekpoint_offset: 0,
            attachments: Mutex::new(Vec::new()),
            item: Mutex::new(item),
            master: Some(InputSource {
                uri: String::new(),
                can_pace_control: true,
            }),
            slaves: Mutex::new(Vec::new()),
            slave_subs_rate: 1.0,
            resource: cfg.resource,
            stats: InputStats::create(),
            control_lock: Mutex::new(VecDeque::with_capacity(INPUT_CONTROL_FIFO_SIZE)),
            control_wait: Condvar::new(),
            prev_frame: Mutex::new(InputPrevFrameState::default()),
            next_frame_need_data: Mutex::new(false),
        });

        Ok(Self { priv_data })
    }

    /// Returns a reference to the private input state (`input_priv`).
    pub fn input_priv(&self) -> &InputThreadPrivate {
        &self.priv_data
    }

    /// Constructs a handle with custom private state (useful for tests/subsystems).
    pub fn from_private(priv_data: Arc<InputThreadPrivate>) -> Self {
        Self { priv_data }
    }

    /// Starts the input thread (`input_Start`).
    pub fn start(&self) -> VlcResult<()> {
        let mut running = self
            .priv_data
            .is_running
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut stopped = self
            .priv_data
            .is_stopped
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *running {
            return Err(VlcError::Generic("input thread is already running".to_string()));
        }
        *stopped = false;
        *running = true;
        drop(stopped);
        drop(running);

        *self
            .priv_data
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = InputState::Opening;
        self.emit_event(&VlcInputEvent::State(VlcInputEventState {
            value: InputState::Opening,
            date: VLC_TICK_INVALID,
        }));
        Ok(())
    }

    /// Requests the input thread to stop (`input_Stop`).
    pub fn stop(&self) {
        let mut stopped = self
            .priv_data
            .is_stopped
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *stopped = true;
        drop(stopped);

        let mut running = self
            .priv_data
            .is_running
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *running = false;
        drop(running);

        self.priv_data.control_wait.notify_all();
    }

    /// Closes the input thread and clears pending controls (`input_Close`).
    pub fn close(self) {
        self.stop();
        let mut fifo = self
            .priv_data
            .control_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        fifo.clear();
    }

    /// Emits an input event to the registered callback, if any.
    pub fn emit_event(&self, event: &VlcInputEvent) -> bool {
        if let Some(cb) = &self.priv_data.on_event {
            cb(self, event)
        } else {
            false
        }
    }

    /// Pushes a control message into the FIFO (`input_ControlPush`).
    pub fn control_push(
        &self,
        control_type: InputControlType,
        param: InputControlParam,
    ) -> VlcResult<()> {
        let mut fifo = self
            .priv_data
            .control_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if fifo.len() >= INPUT_CONTROL_FIFO_SIZE {
            return Err(VlcError::Generic(format!(
                "input control FIFO full ({INPUT_CONTROL_FIFO_SIZE})"
            )));
        }
        fifo.push_back(InputControl {
            control_type,
            param,
        });
        self.priv_data.control_wait.notify_one();
        Ok(())
    }

    /// Helper wrapping `VlcValue` into `InputControlParam` (`input_ControlPushHelper`).
    pub fn control_push_helper(
        &self,
        control_type: InputControlType,
        val: Option<VlcValue>,
    ) -> VlcResult<()> {
        let param = match val {
            Some(v) => InputControlParam::Val(v),
            None => InputControlParam::None,
        };
        self.control_push(control_type, param)
    }

    /// Helper for ES track controls (`input_ControlPushEsHelper`).
    pub fn control_push_es_helper(
        &self,
        control_type: InputControlType,
        id: VlcEsId,
    ) -> VlcResult<()> {
        if !matches!(
            control_type,
            InputControlType::SetEs | InputControlType::UnsetEs | InputControlType::RestartEs
        ) {
            return Err(VlcError::InvalidArg(format!(
                "invalid control type {control_type:?} for ES helper"
            )));
        }
        self.control_push(control_type, InputControlParam::Id(id))
    }

    /// Pops the next queued control command, if any.
    pub fn pop_control(&self) -> Option<InputControl> {
        self.priv_data
            .control_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .pop_front()
    }

    /// Returns the number of pending control commands in the FIFO.
    pub fn pending_control_count(&self) -> usize {
        self.priv_data
            .control_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Requests seeking to an absolute timestamp (`input_SetTime`).
    pub fn set_time(&self, time: VlcTick, fast: bool) -> VlcResult<()> {
        self.control_push(
            InputControlType::SetTime,
            InputControlParam::Time {
                fast_seek: fast,
                val: time,
            },
        )
    }

    /// Requests seeking to a normalized position `[0.0, 1.0]` (`input_SetPosition`).
    pub fn set_position(&self, position: f64, fast: bool) -> VlcResult<()> {
        self.control_push(
            InputControlType::SetPosition,
            InputControlParam::Pos {
                fast_seek: fast,
                val: position,
            },
        )
    }

    /// Sets the delay of an ES identifier (`input_SetEsIdDelay`).
    pub fn set_es_id_delay(&self, es_id: VlcEsId, delay: VlcTick) -> VlcResult<()> {
        self.control_push(
            InputControlType::SetEsDelay,
            InputControlParam::EsDelay { id: es_id, delay },
        )
    }

    /// Returns a cloned snapshot of the input item (`input_GetItem`).
    pub fn get_item(&self) -> InputItem {
        self.priv_data
            .item
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Sets the active program id (`input_SetProgramId`).
    pub fn set_program_id(&self, group_id: i32) -> VlcResult<()> {
        *self
            .priv_data
            .program_id
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some(group_id);
        let is_running = *self
            .priv_data
            .is_running
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if is_running {
            self.control_push_helper(
                InputControlType::SetProgram,
                Some(VlcValue::Int(i64::from(group_id))),
            )?;
        }
        Ok(())
    }

    /// Sets default delay for an ES category (`input_SetEsCatDelay`).
    ///
    /// Applies synchronously if the input is not running yet; otherwise pushes
    /// `InputControlType::SetCategoryDelay`.
    pub fn set_es_cat_delay(&self, cat: EsCategory, delay: VlcTick) -> VlcResult<()> {
        {
            let mut delays = self
                .priv_data
                .category_delays
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            for entry in delays.iter_mut() {
                if entry.0 == cat {
                    entry.1 = delay;
                    break;
                }
            }
        }
        let is_running = *self
            .priv_data
            .is_running
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if is_running {
            self.control_push(
                InputControlType::SetCategoryDelay,
                InputControlParam::CatDelay { cat, delay },
            )?;
        }
        Ok(())
    }

    /// Sets the list of string ES IDs to enable for a category (`input_SetEsCatIds`).
    pub fn set_es_cat_ids(&self, cat: EsCategory, str_ids: &str) -> VlcResult<()> {
        {
            let mut list = self
                .priv_data
                .es_cat_ids
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some(existing) = list.iter_mut().find(|(c, _)| *c == cat) {
                existing.1 = str_ids.to_string();
            } else {
                list.push((cat, str_ids.to_string()));
            }
        }
        let is_running = *self
            .priv_data
            .is_running
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if is_running {
            self.control_push(
                InputControlType::SetEsCatIds,
                InputControlParam::CatIds {
                    cat,
                    str_ids: str_ids.to_string(),
                },
            )?;
        }
        Ok(())
    }

    /// Returns whether the input thread has been stopped (`input_Stopped`).
    pub fn stopped(&self) -> bool {
        *self
            .priv_data
            .is_stopped
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    /// Returns all input attachments (`input_GetAttachments`).
    pub fn get_attachments(&self) -> Vec<InputAttachment> {
        self.priv_data
            .attachments
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Looks up a single attachment by name (`input_GetAttachment`).
    pub fn get_attachment(&self, name: &str) -> Option<InputAttachment> {
        self.priv_data
            .attachments
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .find(|att| att.name == name)
            .cloned()
    }

    /// Returns whether the input supports pace control (`input_CanPaceControl`).
    pub fn can_pace_control(&self) -> bool {
        self.priv_data
            .master
            .as_ref()
            .map(|src| src.can_pace_control)
            .unwrap_or(false)
    }

    /// Calculates effective item duration based on start/stop bounds (`input_GetItemDuration`).
    ///
    /// If `i_stop == 0` (unset), `duration` is treated as the stop time relative to `i_start`.
    /// Otherwise `i_stop - i_start` is used.
    pub fn get_item_duration(&self, duration: VlcTick) -> VlcTick {
        let stop = if self.priv_data.i_stop == 0 {
            duration
        } else {
            self.priv_data.i_stop
        };
        if stop <= self.priv_data.i_start {
            0
        } else {
            stop.saturating_sub(self.priv_data.i_start)
        }
    }

    /// Extracts an attachment by name and caches its art URL on the item metadata
    /// (`input_ExtractAttachmentAndCacheArt`).
    pub fn extract_attachment_and_cache_art(&self, name: &str) -> VlcResult<()> {
        let attachment = self
            .get_attachment(name)
            .ok_or_else(|| VlcError::NotFound(format!("attachment '{name}' not found")))?;
        let mut item = self
            .priv_data
            .item
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        item.meta
            .set("ArtworkURL", format!("attachment://{}", attachment.name));
        Ok(())
    }
}

/// Checks whether a filename has a recognized subtitle extension (`subtitles_Filter`).
pub fn subtitles_filter(filename: &str) -> bool {
    const SUBTITLE_EXTENSIONS: &[&str] = &[
        "srt", "sub", "ssa", "ass", "smi", "txt", "mpl", "vtt", "idx", "sup", "usf", "jss",
        "rt", "aqt", "pjs", "psb", "lrc", "sbv", "ttml", "dfxp",
    ];
    let Some((_, ext)) = filename.rsplit_once('.') else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    SUBTITLE_EXTENSIONS.iter().any(|&known| known == lower)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn constants_and_capabilities_match_upstream() {
        assert_eq!(VLC_INPUT_CAPABILITIES_SEEKABLE, 1);
        assert_eq!(VLC_INPUT_CAPABILITIES_PAUSEABLE, 2);
        assert_eq!(VLC_INPUT_CAPABILITIES_CHANGE_RATE, 4);
        assert_eq!(VLC_INPUT_CAPABILITIES_REWINDABLE, 8);
        assert_eq!(INPUT_CONTROL_FIFO_SIZE, 100);
        assert_eq!(INPUT_PTS_DELAY_MAX, 60 * CLOCK_FREQ);
        assert_eq!(InputState::Init as i32, 0);
        // Contiguous navigation control ordering
        assert_eq!(
            InputControlType::NavMenu as i32 - InputControlType::NavActivate as i32,
            6
        );
    }

    #[test]
    fn control_fifo_push_pop_and_es_helper_validation() {
        let item = InputItem {
            uri: "file:///test.mkv".to_string(),
            name: "test.mkv".to_string(),
            duration: vlc_tick_from_sec(120),
            meta: VlcMeta::new(),
        };
        let input = InputThread::create(None, item, VlcInputThreadCfg::default()).unwrap();

        let es_id = VlcEsId::new(1, "video/0", EsCategory::Video);
        input
            .control_push_es_helper(InputControlType::SetEs, es_id.clone())
            .unwrap();
        assert_eq!(input.pending_control_count(), 1);

        // Non-ES control type must be rejected by control_push_es_helper
        let err = input
            .control_push_es_helper(InputControlType::SetRate, es_id.clone())
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let popped = input.pop_control().unwrap();
        assert_eq!(popped.control_type, InputControlType::SetEs);
        assert_eq!(popped.param, InputControlParam::Id(es_id));
        assert_eq!(input.pending_control_count(), 0);

        // Capacity enforcement at INPUT_CONTROL_FIFO_SIZE
        for i in 0..INPUT_CONTROL_FIFO_SIZE {
            input
                .control_push_helper(InputControlType::SetTitle, Some(VlcValue::Int(i as i64)))
                .unwrap();
        }
        assert!(input
            .control_push_helper(InputControlType::SetTitle, None)
            .is_err());
    }

    #[test]
    fn lifecycle_events_and_item_duration_calculation() {
        let event_count = Arc::new(AtomicUsize::new(0));
        let event_count_cb = Arc::clone(&event_count);

        let cfg = VlcInputThreadCfg {
            input_type: InputType::Playback,
            hw_dec: InputHwDecCfg::Enabled,
            on_event: Some(Arc::new(move |_input, ev| {
                assert_eq!(ev.event_type(), InputEventType::State);
                event_count_cb.fetch_add(1, Ordering::SeqCst);
                true
            })),
            ..Default::default()
        };

        let input = InputThread::create(None, InputItem::default(), cfg).unwrap();
        assert!(!input.stopped());
        input.start().unwrap();
        assert_eq!(event_count.load(Ordering::SeqCst), 1);

        // Default start=0, stop=0 => returns passed duration
        assert_eq!(
            input.get_item_duration(vlc_tick_from_sec(90)),
            vlc_tick_from_sec(90)
        );
        assert_eq!(input.get_item_duration(VLC_TICK_INVALID), 0);

        // Custom private bounds: start=10s, stop=45s => 35s
        let mut priv_custom = InputThreadPrivate {
            obj: VlcObject::default(),
            on_event: None,
            input_type: InputType::Playback,
            hw_dec: true,
            preparse_subitems: false,
            state: Mutex::new(InputState::Init),
            is_running: Mutex::new(false),
            is_stopped: Mutex::new(false),
            b_recording: Mutex::new(false),
            b_pause_after_buffering: Mutex::new(false),
            rate: Mutex::new(1.0),
            i_start: vlc_tick_from_sec(10),
            i_stop: vlc_tick_from_sec(45),
            b_low_delay: false,
            i_jitter_max: 0,
            category_delays: Mutex::new([
                (EsCategory::Unknown, 0),
                (EsCategory::Video, 0),
                (EsCategory::Audio, 0),
                (EsCategory::Spu, 0),
                (EsCategory::Data, 0),
            ]),
            es_cat_ids: Mutex::new(Vec::new()),
            program_id: Mutex::new(None),
            b_out_pace_control: false,
            sout: None,
            es_out: None,
            es_out_display: None,
            viewpoint: Mutex::new(VlcViewpoint::default()),
            viewpoint_changed: Mutex::new(false),
            renderer: None,
            i_title_offset: 0,
            i_seekpoint_offset: 0,
            attachments: Mutex::new(vec![InputAttachment {
                name: "cover.jpg".to_string(),
                mime: "image/jpeg".to_string(),
                description: "Cover".to_string(),
                data: vec![0xff, 0xd8],
            }]),
            item: Mutex::new(InputItem::default()),
            master: None,
            slaves: Mutex::new(Vec::new()),
            slave_subs_rate: 1.0,
            resource: None,
            stats: InputStats::create(),
            control_lock: Mutex::new(VecDeque::new()),
            control_wait: Condvar::new(),
            prev_frame: Mutex::new(InputPrevFrameState::default()),
            next_frame_need_data: Mutex::new(false),
        };
        priv_custom.b_out_pace_control = true;
        let custom = InputThread::from_private(Arc::new(priv_custom));
        assert_eq!(
            custom.get_item_duration(vlc_tick_from_sec(100)),
            vlc_tick_from_sec(35)
        );
        custom.extract_attachment_and_cache_art("cover.jpg").unwrap();
        assert_eq!(
            custom.get_item().meta.get("ArtworkURL"),
            Some("attachment://cover.jpg")
        );

        input.stop();
        assert!(input.stopped());
    }

    #[test]
    fn input_stats_rate_computation_and_subtitle_filter() {
        let stats = InputStats::create();
        stats.input_bitrate.add(10_000, vlc_tick_from_sec(1));
        stats.input_bitrate.add(20_000, vlc_tick_from_sec(2));
        stats.decoded_video.fetch_add(42, Ordering::Relaxed);

        let snap = stats.compute();
        assert_eq!(snap.i_read_packets, 2);
        assert_eq!(snap.i_read_bytes, 30_000);
        // 20_000 bytes over 1 second = 160_000 bits/sec
        assert!((snap.f_input_bitrate - 160_000.0).abs() < 1e-2);
        assert_eq!(snap.i_decoded_video, 42);

        assert!(subtitles_filter("movie.SRT"));
        assert!(subtitles_filter("episode.ass"));
        assert!(!subtitles_filter("video.mkv"));
    }
}
