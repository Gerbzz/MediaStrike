//! Pure-Rust port of `videolan/vlc` `src/input/event.h` (Input event functions).
//!
//! Upstream file: `src/input/event.h`
//! Copyright (C) 2008 Laurent Aimar
//! Authors: Laurent Aimar <fenrir _AT_ videolan _DOT_ fr>
//!
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Input capability bitflags (`VLC_INPUT_CAPABILITIES_*` from `input_internal.h`).
pub const VLC_INPUT_CAPABILITIES_SEEKABLE: i32 = 1 << 0;
pub const VLC_INPUT_CAPABILITIES_PAUSEABLE: i32 = 1 << 1;
pub const VLC_INPUT_CAPABILITIES_CHANGE_RATE: i32 = 1 << 2;
pub const VLC_INPUT_CAPABILITIES_REWINDABLE: i32 = 1 << 3;

/// Input title flags (`INPUT_TITLE_*` from `vlc_input.h`).
pub const INPUT_TITLE_MENU: u32 = 0x01;
pub const INPUT_TITLE_INTERACTIVE: u32 = 0x02;
pub const INPUT_TITLE_MAIN: u32 = 0x04;

/// Minimal playback rate (`INPUT_RATE_MIN`).
pub const INPUT_RATE_MIN: f32 = 0.03125;
/// Maximal playback rate (`INPUT_RATE_MAX`).
pub const INPUT_RATE_MAX: f32 = 31.25;

/// Input thread state (`input_state_e`).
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

impl TryFrom<i32> for InputState {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, VlcError> {
        match value {
            0 => Ok(Self::Init),
            1 => Ok(Self::Opening),
            2 => Ok(Self::Playing),
            3 => Ok(Self::Pause),
            4 => Ok(Self::End),
            5 => Ok(Self::Error),
            other => Err(VlcError::InvalidArg(format!("unknown input_state_e: {other}"))),
        }
    }
}

/// Input event discriminant (`input_event_type_e`).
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

/// Elementary stream identifier (`vlc_es_id_t` handle representation).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcEsId {
    pub id: u64,
    pub category: EsCategory,
    pub str_id: String,
}

impl VlcEsId {
    pub fn new(id: u64, category: EsCategory, str_id: impl Into<String>) -> Self {
        Self {
            id,
            category,
            str_id: str_id.into(),
        }
    }
}

/// Video output ordering (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    Primary,
    Secondary,
}

/// Seek point / chapter (`struct seekpoint_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: Option<String>,
}

impl Seekpoint {
    pub fn new(time_offset: VlcTick, name: Option<impl Into<String>>) -> Self {
        Self {
            time_offset,
            name: name.map(Into::into),
        }
    }
}

/// Input title (`struct input_title_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoints: Vec<Seekpoint>,
}

/// Input statistics (`struct input_stats_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputStats {
    pub read_bytes: u64,
    pub demux_read_bytes: u64,
    pub input_bitrate: f32,
    pub demux_bitrate: f32,
    pub demux_corrupted: u64,
    pub demux_discontinuity: u64,
    pub decoded_audio: u64,
    pub decoded_video: u64,
    pub played_abuffers: u64,
    pub lost_abuffers: u64,
    pub displayed_pictures: u64,
    pub late_pictures: u64,
    pub lost_pictures: u64,
}

/// Input item tree node (`input_item_node_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItemNode {
    pub name: String,
    pub uri: String,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            children: Vec::new(),
        }
    }

    pub fn add_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

/// State change payload (`struct vlc_input_event_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InputEventState {
    pub value: InputState,
    /// Only valid for `Pause` and `Playing` states.
    pub date: VlcTick,
}

/// Playback timing payload (`struct vlc_input_event_times`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct InputEventTimes {
    pub position: f64,
    pub time: VlcTick,
    pub normal_time: VlcTick,
    pub length: VlcTick,
    pub live: bool,
}

/// Output clock payload (`struct vlc_input_event_output_clock`).
#[derive(Debug, Clone, PartialEq)]
pub struct InputEventOutputClock {
    pub id: Option<VlcEsId>,
    pub master: bool,
    pub system_ts: VlcTick,
    pub ts: VlcTick,
    pub rate: f64,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Title event payload (`struct vlc_input_event_title`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputEventTitle {
    NewList(Vec<InputTitle>),
    Selected(usize),
}

/// Chapter / seekpoint payload (`struct vlc_input_event_chapter`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct InputEventChapter {
    pub title: i32,
    pub seekpoint: i32,
}

/// Program event action (`vlc_input_event_program::action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputProgramAction {
    Added,
    Deleted,
    Updated,
    Selected,
    Scrambled,
}

/// Program event payload (`struct vlc_input_event_program`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputEventProgram {
    pub action: InputProgramAction,
    pub id: i32,
    pub title: Option<String>,
    pub scrambled: bool,
}

/// Elementary stream event action (`vlc_input_event_es::action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputEsAction {
    Added,
    Deleted,
    Updated,
    Selected,
    Unselected,
}

/// Elementary stream event payload (`struct vlc_input_event_es`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEventEs {
    pub action: InputEsAction,
    pub id: Option<VlcEsId>,
    pub title: Option<String>,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub forced: bool,
    pub vout_order: VlcVoutOrder,
}

impl Default for InputEventEs {
    fn default() -> Self {
        Self {
            action: InputEsAction::Added,
            id: None,
            title: None,
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            forced: false,
            vout_order: VlcVoutOrder::Primary,
        }
    }
}

/// Signal quality/strength payload (`struct vlc_input_event_signal`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct InputEventSignal {
    pub quality: f32,
    pub strength: f32,
}

/// Vout event action (`vlc_input_event_vout::action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputVoutAction {
    Started,
    Stopped,
}

/// Video output event payload (`struct vlc_input_event_vout`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEventVout {
    pub action: InputVoutAction,
    pub vout_id: u64,
    pub order: VlcVoutOrder,
    pub id: Option<VlcEsId>,
}

/// Output state action (`vlc_input_event_output_state::action`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputOutputStateAction {
    Resumed,
    Paused,
}

/// Output state event payload (`struct vlc_input_event_output_state`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputEventOutputState {
    pub action: InputOutputStateAction,
    pub paused_date: VlcTick,
    pub id: Option<VlcEsId>,
}

/// Attachment descriptor (`struct input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Typed payload for `VlcInputEvent` (mirrors the union inside `struct vlc_input_event`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputEventPayload {
    None,
    State(InputEventState),
    Rate(f32),
    Capabilities(i32),
    Times(InputEventTimes),
    OutputClock(InputEventOutputClock),
    Title(InputEventTitle),
    Chapter(InputEventChapter),
    Program(InputEventProgram),
    Es(InputEventEs),
    Record(bool),
    Statistics(InputStats),
    Signal(InputEventSignal),
    Cache(f32),
    Vout(InputEventVout),
    OutputState(InputEventOutputState),
    Subitems(InputItemNode),
    VbiPage(u32),
    VbiTransparency(bool),
    SubsFps(f32),
    Attachments(Vec<InputAttachment>),
    NavFailed(i32),
    FrameNextStatus(i32),
    FramePreviousStatus(i32),
}

/// Input event (`struct vlc_input_event`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcInputEvent {
    pub event_type: InputEventType,
    pub payload: InputEventPayload,
}

impl VlcInputEvent {
    pub fn new(event_type: InputEventType, payload: InputEventPayload) -> Self {
        Self {
            event_type,
            payload,
        }
    }

    pub fn simple(event_type: InputEventType) -> Self {
        Self {
            event_type,
            payload: InputEventPayload::None,
        }
    }
}

/// Immutable input thread context passed to event callbacks without borrow conflicts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputThreadContext {
    pub id: u64,
    pub name: String,
}

/// Callback handler trait mirroring `struct vlc_input_thread_callbacks`.
pub trait InputEventCallback: Send {
    fn on_event(&mut self, ctx: &InputThreadContext, event: &VlcInputEvent) -> bool;
}

impl<F> InputEventCallback for F
where
    F: FnMut(&InputThreadContext, &VlcInputEvent) -> bool + Send,
{
    fn on_event(&mut self, ctx: &InputThreadContext, event: &VlcInputEvent) -> bool {
        (self)(ctx, event)
    }
}

/// Input thread representation (`input_thread_t` / `input_thread_private_t` event slice).
pub struct InputThread {
    pub ctx: InputThreadContext,
    cbs: Option<Box<dyn InputEventCallback>>,
}

impl InputThread {
    /// Creates a new `InputThread` without an event callback attached.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            ctx: InputThreadContext {
                id,
                name: name.into(),
            },
            cbs: None,
        }
    }

    /// Creates a new `InputThread` with an attached `on_event` callback.
    pub fn with_callback<C>(id: u64, name: impl Into<String>, callback: C) -> Self
    where
        C: InputEventCallback + 'static,
    {
        Self {
            ctx: InputThreadContext {
                id,
                name: name.into(),
            },
            cbs: Some(Box::new(callback)),
        }
    }

    /// Replaces or clears the event callback.
    pub fn set_callback<C>(&mut self, callback: Option<C>)
    where
        C: InputEventCallback + 'static,
    {
        self.cbs = callback.map(|c| Box::new(c) as Box<dyn InputEventCallback>);
    }

    /// Returns `true` if a callback is currently registered.
    pub fn has_callback(&self) -> bool {
        self.cbs.is_some()
    }

    /// Dispatches an event through `input_send_event`.
    pub fn send_event(&mut self, event: &VlcInputEvent) -> bool {
        input_send_event(self, event)
    }
}

/// Dispatches `event` to `p_input`'s registered `on_event` callback.
///
/// Mirrors `input_SendEvent`: returns `false` if no callback is set, otherwise
/// returns the boolean result of `cbs->on_event(...)`.
pub fn input_send_event(p_input: &mut InputThread, event: &VlcInputEvent) -> bool {
    match p_input.cbs.as_mut() {
        Some(cb) => cb.on_event(&p_input.ctx, event),
        None => false,
    }
}

// ============================================================================
// Event for input.c
// ============================================================================

/// Sends `INPUT_EVENT_DEAD` (`input_SendEventDead`).
pub fn input_send_event_dead(p_input: &mut InputThread) {
    input_send_event(p_input, &VlcInputEvent::simple(InputEventType::Dead));
}

/// Sends `INPUT_EVENT_CAPABILITIES` (`input_SendEventCapabilities`).
pub fn input_send_event_capabilities(p_input: &mut InputThread, i_capabilities: i32) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Capabilities,
            InputEventPayload::Capabilities(i_capabilities),
        ),
    );
}

/// Sends `INPUT_EVENT_TIMES` (`input_SendEventTimes`).
pub fn input_send_event_times(
    p_input: &mut InputThread,
    f_position: f64,
    i_time: VlcTick,
    i_normal_time: VlcTick,
    i_length: VlcTick,
    b_live: bool,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Times,
            InputEventPayload::Times(InputEventTimes {
                position: f_position,
                time: i_time,
                normal_time: i_normal_time,
                length: i_length,
                live: b_live,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_OUTPUT_CLOCK` (`input_SendEventOutputClock`).
#[allow(clippy::too_many_arguments)]
pub fn input_send_event_output_clock(
    p_input: &mut InputThread,
    id: Option<VlcEsId>,
    master: bool,
    system_ts: VlcTick,
    ts: VlcTick,
    rate: f64,
    frame_rate: u32,
    frame_rate_base: u32,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::OutputClock,
            InputEventPayload::OutputClock(InputEventOutputClock {
                id,
                master,
                system_ts,
                ts,
                rate,
                frame_rate,
                frame_rate_base,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_STATISTICS` (`input_SendEventStatistics`).
pub fn input_send_event_statistics(p_input: &mut InputThread, stats: &InputStats) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Statistics,
            InputEventPayload::Statistics(stats.clone()),
        ),
    );
}

/// Sends `INPUT_EVENT_RATE` (`input_SendEventRate`).
pub fn input_send_event_rate(p_input: &mut InputThread, rate: f32) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(InputEventType::Rate, InputEventPayload::Rate(rate)),
    );
}

/// Sends `INPUT_EVENT_RECORD` (`input_SendEventRecord`).
pub fn input_send_event_record(p_input: &mut InputThread, b_recording: bool) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(InputEventType::Record, InputEventPayload::Record(b_recording)),
    );
}

/// Sends `INPUT_EVENT_TITLE` (`input_SendEventTitle`).
pub fn input_send_event_title(p_input: &mut InputThread, title: &InputEventTitle) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Title,
            InputEventPayload::Title(title.clone()),
        ),
    );
}

/// Sends `INPUT_EVENT_CHAPTER` (`input_SendEventSeekpoint`).
pub fn input_send_event_seekpoint(
    p_input: &mut InputThread,
    i_title: i32,
    i_seekpoint: i32,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Chapter,
            InputEventPayload::Chapter(InputEventChapter {
                title: i_title,
                seekpoint: i_seekpoint,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_SIGNAL` (`input_SendEventSignal`).
pub fn input_send_event_signal(
    p_input: &mut InputThread,
    f_quality: f64,
    f_strength: f64,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Signal,
            InputEventPayload::Signal(InputEventSignal {
                quality: f_quality as f32,
                strength: f_strength as f32,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_STATE` (`input_SendEventState`).
pub fn input_send_event_state(
    p_input: &mut InputThread,
    state: InputState,
    state_date: VlcTick,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::State,
            InputEventPayload::State(InputEventState {
                value: state,
                date: state_date,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_CACHE` (`input_SendEventCache`).
pub fn input_send_event_cache(p_input: &mut InputThread, f_level: f64) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Cache,
            InputEventPayload::Cache(f_level as f32),
        ),
    );
}

/// Sends `INPUT_EVENT_ITEM_META` (`input_SendEventMeta`).
pub fn input_send_event_meta(p_input: &mut InputThread) {
    input_send_event(p_input, &VlcInputEvent::simple(InputEventType::ItemMeta));
}

/// Sends `INPUT_EVENT_ITEM_INFO` (`input_SendEventMetaInfo`).
pub fn input_send_event_meta_info(p_input: &mut InputThread) {
    input_send_event(p_input, &VlcInputEvent::simple(InputEventType::ItemInfo));
}

/// Sends `INPUT_EVENT_ITEM_EPG` (`input_SendEventMetaEpg`).
pub fn input_send_event_meta_epg(p_input: &mut InputThread) {
    input_send_event(p_input, &VlcInputEvent::simple(InputEventType::ItemEpg));
}

/// Sends `INPUT_EVENT_SUBS_FPS` (`input_SendEventSubsFPS`).
pub fn input_send_event_subs_fps(p_input: &mut InputThread, fps: f32) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(InputEventType::SubsFps, InputEventPayload::SubsFps(fps)),
    );
}

// ============================================================================
// Event for es_out.c
// ============================================================================

/// Sends `INPUT_EVENT_PROGRAM` with `VLC_INPUT_PROGRAM_ADDED` (`input_SendEventProgramAdd`).
pub fn input_send_event_program_add(
    p_input: &mut InputThread,
    i_program: i32,
    psz_text: Option<&str>,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Program,
            InputEventPayload::Program(InputEventProgram {
                action: InputProgramAction::Added,
                id: i_program,
                title: psz_text.map(str::to_owned),
                scrambled: false,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_PROGRAM` with `VLC_INPUT_PROGRAM_UPDATED` (`input_SendEventProgramUpdated`).
pub fn input_send_event_program_updated(
    p_input: &mut InputThread,
    i_program: i32,
    psz_text: Option<&str>,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Program,
            InputEventPayload::Program(InputEventProgram {
                action: InputProgramAction::Updated,
                id: i_program,
                title: psz_text.map(str::to_owned),
                scrambled: false,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_PROGRAM` with `VLC_INPUT_PROGRAM_DELETED` (`input_SendEventProgramDel`).
pub fn input_send_event_program_del(p_input: &mut InputThread, i_program: i32) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Program,
            InputEventPayload::Program(InputEventProgram {
                action: InputProgramAction::Deleted,
                id: i_program,
                title: None,
                scrambled: false,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_PROGRAM` with `VLC_INPUT_PROGRAM_SELECTED` (`input_SendEventProgramSelect`).
pub fn input_send_event_program_select(p_input: &mut InputThread, i_program: i32) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Program,
            InputEventPayload::Program(InputEventProgram {
                action: InputProgramAction::Selected,
                id: i_program,
                title: None,
                scrambled: false,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_PROGRAM` with `VLC_INPUT_PROGRAM_SCRAMBLED` (`input_SendEventProgramScrambled`).
pub fn input_send_event_program_scrambled(
    p_input: &mut InputThread,
    i_group: i32,
    b_scrambled: bool,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Program,
            InputEventPayload::Program(InputEventProgram {
                action: InputProgramAction::Scrambled,
                id: i_group,
                title: None,
                scrambled: b_scrambled,
            }),
        ),
    );
}

/// Sends `INPUT_EVENT_ES` (`input_SendEventEs`).
pub fn input_send_event_es(p_input: &mut InputThread, es_event: &InputEventEs) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(InputEventType::Es, InputEventPayload::Es(es_event.clone())),
    );
}

/// Sends `INPUT_EVENT_SUBITEMS` (`input_SendEventParsing`).
pub fn input_send_event_parsing(p_input: &mut InputThread, p_root: &InputItemNode) -> bool {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Subitems,
            InputEventPayload::Subitems(p_root.clone()),
        ),
    )
}

/// Sends `INPUT_EVENT_VBI_PAGE` (`input_SendEventVbiPage`).
pub fn input_send_event_vbi_page(p_input: &mut InputThread, page: u32) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(InputEventType::VbiPage, InputEventPayload::VbiPage(page)),
    );
}

/// Sends `INPUT_EVENT_VBI_TRANSPARENCY` (`input_SendEventVbiTransparency`).
pub fn input_send_event_vbi_transparency(p_input: &mut InputThread, transparent: bool) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::VbiTransparency,
            InputEventPayload::VbiTransparency(transparent),
        ),
    );
}

// ============================================================================
// Event for resource.c
// ============================================================================

/// Sends `INPUT_EVENT_VOUT` (`input_SendEventVout`).
pub fn input_send_event_vout(p_input: &mut InputThread, event: &InputEventVout) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::Vout,
            InputEventPayload::Vout(event.clone()),
        ),
    );
}

/// Sends `INPUT_EVENT_OUTPUT_STATE` (`input_SendEventOutputState`).
pub fn input_send_event_output_state(
    p_input: &mut InputThread,
    state: &InputEventOutputState,
) {
    input_send_event(
        p_input,
        &VlcInputEvent::new(
            InputEventType::OutputState,
            InputEventPayload::OutputState(state.clone()),
        ),
    );
}

// ============================================================================
// Event for control.c/input.c
// ============================================================================

/// Sends `INPUT_EVENT_BOOKMARK` (`input_SendEventBookmark`).
pub fn input_send_event_bookmark(p_input: &mut InputThread) {
    input_send_event(p_input, &VlcInputEvent::simple(InputEventType::Bookmark));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn make_recording_input(ret: bool) -> (InputThread, Arc<Mutex<Vec<VlcInputEvent>>>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let log_clone = Arc::clone(&log);
        let input = InputThread::with_callback(
            42,
            "test-input",
            move |_ctx: &InputThreadContext, ev: &VlcInputEvent| {
                log_clone.lock().unwrap().push(ev.clone());
                ret
            },
        );
        (input, log)
    }

    #[test]
    fn send_event_without_and_with_callback() {
        let mut bare = InputThread::new(1, "no-cb");
        assert!(!bare.has_callback());
        assert!(!input_send_event(
            &mut bare,
            &VlcInputEvent::simple(InputEventType::Dead)
        ));

        let (mut input_true, log_true) = make_recording_input(true);
        assert!(input_true.has_callback());
        assert!(input_send_event_parsing(
            &mut input_true,
            &InputItemNode::new("playlist", "file:///playlist.m3u")
        ));
        let events = log_true.lock().unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, InputEventType::Subitems);

        let (mut input_false, _) = make_recording_input(false);
        assert!(!input_send_event_parsing(
            &mut input_false,
            &InputItemNode::new("sub", "file:///a.mp4")
        ));
    }

    #[test]
    fn input_core_events_and_conversions() {
        let (mut input, log) = make_recording_input(true);

        input_send_event_dead(&mut input);
        input_send_event_capabilities(
            &mut input,
            VLC_INPUT_CAPABILITIES_SEEKABLE | VLC_INPUT_CAPABILITIES_PAUSEABLE,
        );
        input_send_event_times(
            &mut input,
            0.25,
            vlc_tick_from_sec(15),
            VLC_TICK_0,
            vlc_tick_from_sec(60),
            false,
        );
        input_send_event_state(&mut input, InputState::Playing, vlc_tick_from_ms(500));
        input_send_event_signal(&mut input, 0.9, 0.75);
        input_send_event_cache(&mut input, 0.85);
        input_send_event_rate(&mut input, 1.5);
        input_send_event_record(&mut input, true);
        input_send_event_subs_fps(&mut input, 23.976);
        input_send_event_meta(&mut input);
        input_send_event_meta_info(&mut input);
        input_send_event_meta_epg(&mut input);
        input_send_event_bookmark(&mut input);

        let events = log.lock().unwrap();
        assert_eq!(events.len(), 13);
        assert_eq!(events[0].event_type, InputEventType::Dead);
        assert_eq!(
            events[1].payload,
            InputEventPayload::Capabilities(
                VLC_INPUT_CAPABILITIES_SEEKABLE | VLC_INPUT_CAPABILITIES_PAUSEABLE
            )
        );
        assert_eq!(
            events[3].payload,
            InputEventPayload::State(InputEventState {
                value: InputState::Playing,
                date: vlc_tick_from_ms(500),
            })
        );
        assert_eq!(
            events[4].payload,
            InputEventPayload::Signal(InputEventSignal {
                quality: 0.9f64 as f32,
                strength: 0.75f64 as f32,
            })
        );
        assert_eq!(events[12].event_type, InputEventType::Bookmark);

        assert_eq!(InputState::try_from(2), Ok(InputState::Playing));
        assert!(InputState::try_from(99).is_err());
    }

    #[test]
    fn title_chapter_program_and_es_events() {
        let (mut input, log) = make_recording_input(true);

        let mut title = InputTitle {
            name: Some("Main Movie".into()),
            length: vlc_tick_from_sec(3600),
            flags: INPUT_TITLE_MAIN,
            seekpoints: Vec::new(),
        };
        title
            .seekpoints
            .push(Seekpoint::new(VLC_TICK_INVALID, Some("Intro")));
        input_send_event_title(&mut input, &InputEventTitle::NewList(vec![title]));
        input_send_event_seekpoint(&mut input, 0, 1);

        input_send_event_program_add(&mut input, 101, Some("HD Feed"));
        input_send_event_program_updated(&mut input, 101, Some("HD Feed 2"));
        input_send_event_program_select(&mut input, 101);
        input_send_event_program_scrambled(&mut input, 101, true);
        input_send_event_program_del(&mut input, 101);

        let es_id = VlcEsId::new(7, EsCategory::Video, "video/0");
        input_send_event_es(
            &mut input,
            &InputEventEs {
                action: InputEsAction::Selected,
                id: Some(es_id),
                title: Some("H264".into()),
                category: EsCategory::Video,
                codec: VlcFourcc::from_bytes(*b"h264"),
                forced: true,
                vout_order: VlcVoutOrder::Primary,
            },
        );

        let events = log.lock().unwrap();
        assert_eq!(events.len(), 8);
        assert_eq!(
            events[1],
            VlcInputEvent::new(
                InputEventType::Chapter,
                InputEventPayload::Chapter(InputEventChapter {
                    title: 0,
                    seekpoint: 1
                })
            )
        );
        assert_eq!(
            events[5].payload,
            InputEventPayload::Program(InputEventProgram {
                action: InputProgramAction::Scrambled,
                id: 101,
                title: None,
                scrambled: true,
            })
        );
        assert_eq!(events[7].event_type, InputEventType::Es);
    }

    #[test]
    fn clock_stats_vbi_and_vout_events() {
        let (mut input, log) = make_recording_input(true);
        let es_id = VlcEsId::new(3, EsCategory::Audio, "audio/0");

        input_send_event_output_clock(
            &mut input,
            Some(es_id.clone()),
            true,
            vlc_tick_from_ms(100),
            vlc_tick_from_ms(200),
            1.0,
            24000,
            1001,
        );
        input_send_event_statistics(
            &mut input,
            &InputStats {
                read_bytes: 4096,
                decoded_audio: 12,
                ..InputStats::default()
            },
        );
        input_send_event_vbi_page(&mut input, 888);
        input_send_event_vbi_transparency(&mut input, true);
        input_send_event_vout(
            &mut input,
            &InputEventVout {
                action: InputVoutAction::Started,
                vout_id: 99,
                order: VlcVoutOrder::Primary,
                id: Some(es_id.clone()),
            },
        );
        input_send_event_output_state(
            &mut input,
            &InputEventOutputState {
                action: InputOutputStateAction::Paused,
                paused_date: vlc_tick_from_sec(10),
                id: Some(es_id),
            },
        );

        let events = log.lock().unwrap();
        assert_eq!(events.len(), 6);
        assert_eq!(events[0].event_type, InputEventType::OutputClock);
        assert_eq!(events[1].event_type, InputEventType::Statistics);
        assert_eq!(events[2].payload, InputEventPayload::VbiPage(888));
        assert_eq!(events[3].payload, InputEventPayload::VbiTransparency(true));
        assert_eq!(events[4].event_type, InputEventType::Vout);
        assert_eq!(events[5].event_type, InputEventType::OutputState);
    }
}
