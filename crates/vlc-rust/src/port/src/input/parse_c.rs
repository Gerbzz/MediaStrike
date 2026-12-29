//! Pure-Rust port of `videolan/vlc` `src/input/parse.c` (`input_item` parsing management).
//!
//! Upstream provenance:
//! - Source file: `src/input/parse.c`
//! - Copyright (C) 1998-2004 VLC authors and VideoLAN
//! - Authors: Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Input thread lifecycle state (`input_state_e` from `src/input/input_internal.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputState {
    #[default]
    Init = 0,
    Opening = 1,
    Playing = 2,
    Pause = 3,
    End = 4,
    Error = 5,
}

/// Input thread operating mode (`enum input_type` from `src/input/input_internal.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputType {
    #[default]
    Playback,
    Preparsing,
    Thumbnailing,
}

/// Hardware decoding configuration for an input thread (`vlc_input_thread_cfg::hw_dec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputHwDecCfg {
    #[default]
    Default,
    Disabled,
    Enabled,
}

/// Attachment payload carried by `INPUT_EVENT_ATTACHMENTS` (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    /// Creates a new attachment record.
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        }
    }
}

/// Media item descriptor (`input_item_t` from `include/vlc_input_item.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub name: String,
    pub uri: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub options: Vec<String>,
    pub net: bool,
}

impl InputItem {
    /// Creates a new `InputItem` with `VLC_TICK_INVALID` duration.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            uri: uri.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            options: Vec::new(),
            net: false,
        }
    }

    /// Updates the item's duration (`input_item_SetDuration`).
    pub fn set_duration(&mut self, duration: VlcTick) {
        self.duration = duration;
    }

    /// Returns the item's current duration in VLC ticks.
    pub fn duration(&self) -> VlcTick {
        self.duration
    }
}

/// Tree node holding discovered subitems (`input_item_node_t` from `include/vlc_input_item.h`).
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub item: Arc<Mutex<InputItem>>,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a root node for `item` (`input_item_node_Create`).
    pub fn create(item: Arc<Mutex<InputItem>>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child item as a new node (`input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: Arc<Mutex<InputItem>>) -> usize {
        self.children.push(Self::create(item));
        self.children.len() - 1
    }

    /// Appends an existing child node (`input_item_node_AppendNode`).
    pub fn append_node(&mut self, child: InputItemNode) {
        self.children.push(child);
    }

    /// Deletes the node and its subtree (`input_item_node_Delete`).
    pub fn delete(self) {
        drop(self);
    }
}

/// Timing fields for `INPUT_EVENT_TIMES` (`struct vlc_input_event_times`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcInputEventTimes {
    pub position: f64,
    pub time: VlcTick,
    pub normal_time: VlcTick,
    pub length: VlcTick,
    pub live: bool,
}

impl Default for VlcInputEventTimes {
    fn default() -> Self {
        Self {
            position: 0.0,
            time: VLC_TICK_INVALID,
            normal_time: VLC_TICK_INVALID,
            length: VLC_TICK_INVALID,
            live: false,
        }
    }
}

/// State transition payload for `INPUT_EVENT_STATE` (`struct vlc_input_event_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcInputEventState {
    pub value: InputState,
    pub date: VlcTick,
}

impl Default for VlcInputEventState {
    fn default() -> Self {
        Self {
            value: InputState::Init,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Input thread event (`struct vlc_input_event` / `input_event_type_e`).
#[derive(Debug, Clone)]
pub enum VlcInputEvent {
    State(VlcInputEventState),
    Dead,
    Eof,
    Rate(f32),
    Capabilities(u32),
    Times(VlcInputEventTimes),
    Subitems(InputItemNode),
    Attachments(Vec<InputAttachment>),
    Cache(f32),
    Other(String),
}

/// Thread-safe event callback invoked by an `InputThread`.
pub type InputEventCallback =
    Arc<Mutex<dyn FnMut(&InputThread, VlcInputEvent) -> bool + Send>>;

/// Configuration used to construct an `InputThread` (`struct vlc_input_thread_cfg`).
#[derive(Clone)]
pub struct VlcInputThreadCfg {
    pub input_type: InputType,
    pub hw_dec: InputHwDecCfg,
    pub on_event: InputEventCallback,
    pub preparsing_subitems: bool,
    pub interact: bool,
}

/// Optional runtime hooks for simulating or driving an `InputThread` backend.
pub trait InputThreadDriver: Send + Sync {
    /// Called when `input_Create` initializes the thread. Returns `Err` to fail creation.
    fn on_create(&self, _cfg: &VlcInputThreadCfg) -> VlcResult<()> {
        Ok(())
    }

    /// Called when `input_Start` starts the thread. Returns `Err` to fail startup.
    fn on_start(&self, _input: &InputThread) -> VlcResult<()> {
        Ok(())
    }

    /// Called when `input_Stop` interrupts the thread.
    fn on_stop(&self, _input: &InputThread) {}

    /// Called when `input_Close` tears down the thread.
    fn on_close(&self, _input: &InputThread) {}
}

/// Default no-op driver for in-process / event-driven `InputThread` execution.
#[derive(Debug, Default)]
pub struct DefaultInputDriver;

impl InputThreadDriver for DefaultInputDriver {}

/// Parent VLC object context (`vlc_object_t`) passed to `input_item_parse`.
#[derive(Clone)]
pub struct VlcObject {
    pub name: String,
    pub start_time: VlcTick,
    pub stop_time: VlcTick,
    pub driver: Arc<dyn InputThreadDriver>,
}

impl VlcObject {
    /// Creates a new `VlcObject` with the default driver and zero start/stop bounds.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            start_time: 0,
            stop_time: 0,
            driver: Arc::new(DefaultInputDriver),
        }
    }

    /// Attaches a custom `InputThreadDriver` for lifecycle control or testing.
    pub fn with_driver(mut self, driver: Arc<dyn InputThreadDriver>) -> Self {
        self.driver = driver;
        self
    }

    /// Sets explicit `:start-time` and `:stop-time` bounds in VLC ticks.
    pub fn with_time_bounds(mut self, start_time: VlcTick, stop_time: VlcTick) -> Self {
        self.start_time = start_time;
        self.stop_time = stop_time;
        self
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct InputThreadStatus {
    started: bool,
    stopped: bool,
    closed: bool,
}

/// Safe representation of VLC's `input_thread_t`.
#[derive(Clone)]
pub struct InputThread {
    pub input_type: InputType,
    pub hw_dec: InputHwDecCfg,
    pub preparsing_subitems: bool,
    pub interact: bool,
    pub start_time: VlcTick,
    pub stop_time: VlcTick,
    item: Arc<Mutex<InputItem>>,
    on_event: InputEventCallback,
    driver: Arc<dyn InputThreadDriver>,
    status: Arc<Mutex<InputThreadStatus>>,
}

impl InputThread {
    /// Returns the associated `InputItem` (`input_GetItem`).
    pub fn item(&self) -> &Arc<Mutex<InputItem>> {
        &self.item
    }

    /// Computes effective item duration from `:start-time`, `:stop-time`, and demuxed `duration`
    /// (`input_GetItemDuration`).
    pub fn get_item_duration(&self, duration: VlcTick) -> VlcTick {
        if self.stop_time > 0 {
            let effective_stop = if duration > 0 && duration < self.stop_time {
                duration
            } else {
                self.stop_time
            };
            (effective_stop - self.start_time).max(0)
        } else if duration > 0 {
            (duration - self.start_time).max(0)
        } else {
            VLC_TICK_INVALID
        }
    }

    /// Dispatches an input event to the configured event callback.
    pub fn emit_event(&self, event: VlcInputEvent) -> bool {
        let cb = Arc::clone(&self.on_event);
        let mut guard = match cb.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        (&mut *guard)(self, event)
    }

    /// Starts the input thread (`input_Start`).
    pub fn start(&self) -> VlcResult<()> {
        self.driver.on_start(self)?;
        let mut status = match self.status.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        status.started = true;
        Ok(())
    }

    /// Requests interruption of the input thread (`input_Stop`).
    pub fn stop(&self) {
        {
            let mut status = match self.status.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if status.stopped {
                return;
            }
            status.stopped = true;
        }
        self.driver.on_stop(self);
    }

    /// Closes and releases input thread resources (`input_Close`).
    pub fn close(&self) {
        {
            let mut status = match self.status.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if status.closed {
                return;
            }
            status.closed = true;
        }
        self.driver.on_close(self);
    }

    /// Returns whether `start` has succeeded.
    pub fn is_started(&self) -> bool {
        self.status
            .lock()
            .map(|s| s.started)
            .unwrap_or_else(|p| p.into_inner().started)
    }

    /// Returns whether `stop` has been requested.
    pub fn is_stopped(&self) -> bool {
        self.status
            .lock()
            .map(|s| s.stopped)
            .unwrap_or_else(|p| p.into_inner().stopped)
    }

    /// Returns whether `close` has been called.
    pub fn is_closed(&self) -> bool {
        self.status
            .lock()
            .map(|s| s.closed)
            .unwrap_or_else(|p| p.into_inner().closed)
    }
}

/// Creates a new `InputThread` (`input_Create`).
pub fn input_create(
    obj: &VlcObject,
    item: Arc<Mutex<InputItem>>,
    cfg: VlcInputThreadCfg,
) -> VlcResult<InputThread> {
    obj.driver.on_create(&cfg)?;
    Ok(InputThread {
        input_type: cfg.input_type,
        hw_dec: cfg.hw_dec,
        preparsing_subitems: cfg.preparsing_subitems,
        interact: cfg.interact,
        start_time: obj.start_time,
        stop_time: obj.stop_time,
        item,
        on_event: cfg.on_event,
        driver: Arc::clone(&obj.driver),
        status: Arc::new(Mutex::new(InputThreadStatus {
            started: false,
            stopped: false,
            closed: false,
        })),
    })
}

/// Updates an `InputItem`'s duration (`input_item_SetDuration`).
pub fn input_item_set_duration(item: &Arc<Mutex<InputItem>>, duration: VlcTick) {
    let mut guard = match item.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.set_duration(duration);
}

/// Mandatory callback invoked when parsing finishes (`input_item_parser_cbs_t::on_ended`).
pub type OnEndedCb = Box<dyn FnMut(&Arc<Mutex<InputItem>>, VlcResult<()>) + Send>;

/// Optional callback invoked when subitems are discovered (`input_item_parser_cbs_t::on_subtree_added`).
pub type OnSubtreeAddedCb = Box<dyn FnMut(&Arc<Mutex<InputItem>>, InputItemNode) + Send>;

/// Optional callback invoked when attachments are discovered (`input_item_parser_cbs_t::on_attachments_added`).
pub type OnAttachmentsAddedCb =
    Box<dyn FnMut(&Arc<Mutex<InputItem>>, &[InputAttachment]) + Send>;

/// Parser event callbacks (`input_item_parser_cbs_t` from `include/vlc_input_item.h`).
pub struct InputItemParserCbs {
    pub on_ended: OnEndedCb,
    pub on_subtree_added: Option<OnSubtreeAddedCb>,
    pub on_attachments_added: Option<OnAttachmentsAddedCb>,
}

impl InputItemParserCbs {
    /// Creates callbacks with the mandatory `on_ended` handler and no optional handlers.
    pub fn new(on_ended: OnEndedCb) -> Self {
        Self {
            on_ended,
            on_subtree_added: None,
            on_attachments_added: None,
        }
    }

    /// Sets the optional `on_subtree_added` callback.
    pub fn with_subtree_added(mut self, cb: OnSubtreeAddedCb) -> Self {
        self.on_subtree_added = Some(cb);
        self
    }

    /// Sets the optional `on_attachments_added` callback.
    pub fn with_attachments_added(mut self, cb: OnAttachmentsAddedCb) -> Self {
        self.on_attachments_added = Some(cb);
        self
    }
}

/// Configuration for `input_item_parse` (`struct input_item_parser_cfg`).
pub struct InputItemParserCfg {
    pub cbs: InputItemParserCbs,
    pub subitems: bool,
    pub interact: bool,
}

impl InputItemParserCfg {
    /// Creates a parser configuration with default flags (`subitems = false`, `interact = false`).
    pub fn new(cbs: InputItemParserCbs) -> Self {
        Self {
            cbs,
            subitems: false,
            interact: false,
        }
    }
}

/// Shared parser state updated by `input_item_parser_input_event`.
struct InputItemParserInner {
    state: Arc<Mutex<InputState>>,
    cbs: Arc<Mutex<InputItemParserCbs>>,
}

/// Opaque parser handle returned by `input_item_parse` (`input_item_parser_id_t`).
pub struct InputItemParserId {
    input: InputThread,
    state: Arc<Mutex<InputState>>,
    released: bool,
}

impl InputItemParserId {
    /// Returns a reference to the underlying `InputThread`.
    pub fn input(&self) -> &InputThread {
        &self.input
    }

    /// Returns the last observed `InputState` recorded by the parser.
    pub fn state(&self) -> InputState {
        self.state
            .lock()
            .map(|s| *s)
            .unwrap_or_else(|p| *p.into_inner())
    }

    /// Interrupts and cancels parsing (`input_item_parser_id_Interrupt`).
    pub fn interrupt(&self) {
        input_item_parser_id_interrupt(self);
    }

    /// Interrupts, closes, and releases the parser (`input_item_parser_id_Release`).
    pub fn release(self) {
        input_item_parser_id_release(self);
    }
}

impl Drop for InputItemParserId {
    fn drop(&mut self) {
        if !self.released {
            self.input.stop();
            self.input.close();
            self.released = true;
        }
    }
}

/// Handles events emitted by the preparsing `InputThread` (`input_item_parser_InputEvent`).
fn input_item_parser_input_event(
    input: &InputThread,
    event: VlcInputEvent,
    inner: &InputItemParserInner,
) -> bool {
    match event {
        VlcInputEvent::Times(times) => {
            let duration = input.get_item_duration(times.length);
            input_item_set_duration(input.item(), duration);
            true
        }
        VlcInputEvent::State(state_evt) => {
            let mut guard = match inner.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            *guard = state_evt.value;
            true
        }
        VlcInputEvent::Dead => {
            let current_state = match inner.state.lock() {
                Ok(g) => *g,
                Err(poisoned) => *poisoned.into_inner(),
            };
            let status = if current_state == InputState::End {
                Ok(())
            } else {
                Err(VlcError::Generic(format!(
                    "input item parsing ended in state {current_state:?}"
                )))
            };
            let mut cbs = match inner.cbs.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            (cbs.on_ended)(input.item(), status);
            true
        }
        VlcInputEvent::Subitems(subitems) => {
            let mut cbs = match inner.cbs.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if let Some(ref mut on_subtree_added) = cbs.on_subtree_added {
                on_subtree_added(input.item(), subitems);
            } else {
                subitems.delete();
            }
            true
        }
        VlcInputEvent::Attachments(attachments) => {
            let mut cbs = match inner.cbs.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if let Some(ref mut on_attachments_added) = cbs.on_attachments_added {
                on_attachments_added(input.item(), &attachments);
            }
            true
        }
        _ => false,
    }
}

/// Starts asynchronous preparsing of `item` (`input_item_Parse`).
///
/// Mirrors `src/input/parse.c`:
/// - Initializes parser state to `InputState::Init`.
/// - Creates an `InputType::Preparsing` input thread with `InputHwDecCfg::Disabled`.
/// - Starts the input thread; if `input_Start` fails, closes the input thread and
///   returns the error.
pub fn input_item_parse(
    obj: &VlcObject,
    item: Arc<Mutex<InputItem>>,
    cfg: InputItemParserCfg,
) -> VlcResult<InputItemParserId> {
    let state = Arc::new(Mutex::new(InputState::Init));
    let cbs = Arc::new(Mutex::new(cfg.cbs));

    let inner = Arc::new(InputItemParserInner {
        state: Arc::clone(&state),
        cbs,
    });

    let on_event_inner = Arc::clone(&inner);
    let on_event: InputEventCallback = Arc::new(Mutex::new(move |input: &InputThread, evt| {
        input_item_parser_input_event(input, evt, &on_event_inner)
    }));

    let input_cfg = VlcInputThreadCfg {
        input_type: InputType::Preparsing,
        hw_dec: InputHwDecCfg::Disabled,
        on_event,
        preparsing_subitems: cfg.subitems,
        interact: cfg.interact,
    };

    let input = input_create(obj, item, input_cfg)?;
    if let Err(err) = input.start() {
        input.close();
        return Err(err);
    }

    Ok(InputItemParserId {
        input,
        state,
        released: false,
    })
}

/// Interrupts and cancels parsing (`input_item_parser_id_Interrupt`).
pub fn input_item_parser_id_interrupt(parser: &InputItemParserId) {
    parser.input.stop();
}

/// Interrupts, closes, and releases a parser (`input_item_parser_id_Release`).
pub fn input_item_parser_id_release(mut parser: InputItemParserId) {
    input_item_parser_id_interrupt(&parser);
    parser.input.close();
    parser.released = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[test]
    fn test_parse_times_and_successful_end_transition() {
        let ended_status: Arc<Mutex<Option<VlcResult<()>>>> = Arc::new(Mutex::new(None));
        let ended_status_cb = Arc::clone(&ended_status);

        let item = Arc::new(Mutex::new(InputItem::new(
            "file:///media/sample.mkv",
            "sample.mkv",
        )));
        let obj = VlcObject::new("preparser").with_time_bounds(vlc_tick_from_sec(2), 0);

        let cfg = InputItemParserCfg {
            cbs: InputItemParserCbs::new(Box::new(move |_item, status| {
                *ended_status_cb.lock().unwrap() = Some(status);
            })),
            subitems: true,
            interact: false,
        };

        let parser = input_item_parse(&obj, Arc::clone(&item), cfg).unwrap();
        assert_eq!(parser.state(), InputState::Init);
        assert_eq!(parser.input().input_type, InputType::Preparsing);
        assert_eq!(parser.input().hw_dec, InputHwDecCfg::Disabled);
        assert!(parser.input().preparsing_subitems);
        assert!(!parser.input().interact);
        assert!(parser.input().is_started());

        assert!(parser.input().emit_event(VlcInputEvent::Times(
            VlcInputEventTimes {
                length: vlc_tick_from_sec(12),
                ..Default::default()
            }
        )));
        assert_eq!(item.lock().unwrap().duration(), vlc_tick_from_sec(10));

        assert!(parser.input().emit_event(VlcInputEvent::State(
            VlcInputEventState {
                value: InputState::End,
                date: VLC_TICK_0,
            }
        )));
        assert_eq!(parser.state(), InputState::End);

        assert!(parser.input().emit_event(VlcInputEvent::Dead));
        assert_eq!(*ended_status.lock().unwrap(), Some(Ok(())));

        // Unhandled events return false.
        assert!(!parser.input().emit_event(VlcInputEvent::Eof));

        input_item_parser_id_release(parser);
    }

    #[test]
    fn test_parse_dead_before_end_reports_generic_error() {
        let ended_status: Arc<Mutex<Option<VlcResult<()>>>> = Arc::new(Mutex::new(None));
        let ended_status_cb = Arc::clone(&ended_status);

        let item = Arc::new(Mutex::new(InputItem::new("http://example.org/live", "live")));
        let obj = VlcObject::new("preparser");

        let cfg = InputItemParserCfg::new(InputItemParserCbs::new(Box::new(move |_, status| {
            *ended_status_cb.lock().unwrap() = Some(status);
        })));

        let parser = input_item_parse(&obj, item, cfg).unwrap();
        parser.input().emit_event(VlcInputEvent::State(VlcInputEventState {
            value: InputState::Error,
            date: VLC_TICK_0,
        }));
        parser.input().emit_event(VlcInputEvent::Dead);

        assert!(matches!(
            *ended_status.lock().unwrap(),
            Some(Err(VlcError::Generic(_)))
        ));
    }

    #[test]
    fn test_subitems_and_attachments_callbacks() {
        let subtree_count = Arc::new(AtomicUsize::new(0));
        let attachment_count = Arc::new(AtomicUsize::new(0));
        let subtree_count_cb = Arc::clone(&subtree_count);
        let attachment_count_cb = Arc::clone(&attachment_count);

        let root_item = Arc::new(Mutex::new(InputItem::new("file:///dir", "dir")));
        let obj = VlcObject::new("preparser");

        let cbs = InputItemParserCbs::new(Box::new(|_, _| {}))
            .with_subtree_added(Box::new(move |_, node| {
                subtree_count_cb.store(node.children.len(), Ordering::SeqCst);
            }))
            .with_attachments_added(Box::new(move |_, attachments| {
                attachment_count_cb.store(attachments.len(), Ordering::SeqCst);
            }));

        let parser = input_item_parse(&obj, Arc::clone(&root_item), InputItemParserCfg::new(cbs))
            .unwrap();

        let mut node = InputItemNode::create(Arc::clone(&root_item));
        node.append_item(Arc::new(Mutex::new(InputItem::new(
            "file:///dir/track1.mp3",
            "track1.mp3",
        ))));
        node.append_item(Arc::new(Mutex::new(InputItem::new(
            "file:///dir/track2.mp3",
            "track2.mp3",
        ))));
        assert!(parser.input().emit_event(VlcInputEvent::Subitems(node)));
        assert_eq!(subtree_count.load(Ordering::SeqCst), 2);

        let attachments = vec![InputAttachment::new(
            "cover.jpg",
            "image/jpeg",
            "Album cover",
            vec![0xFF, 0xD8, 0xFF],
        )];
        assert!(parser
            .input()
            .emit_event(VlcInputEvent::Attachments(attachments)));
        assert_eq!(attachment_count.load(Ordering::SeqCst), 1);

        input_item_parser_id_interrupt(&parser);
        assert!(parser.input().is_stopped());
        input_item_parser_id_release(parser);
    }

    #[test]
    fn test_start_failure_closes_input_thread() {
        struct FailingStartDriver {
            closed: Arc<AtomicBool>,
        }

        impl InputThreadDriver for FailingStartDriver {
            fn on_start(&self, _input: &InputThread) -> VlcResult<()> {
                Err(VlcError::Io("mock start failure".to_string()))
            }

            fn on_close(&self, _input: &InputThread) {
                self.closed.store(true, Ordering::SeqCst);
            }
        }

        let closed = Arc::new(AtomicBool::new(false));
        let obj = VlcObject::new("preparser").with_driver(Arc::new(FailingStartDriver {
            closed: Arc::clone(&closed),
        }));
        let item = Arc::new(Mutex::new(InputItem::new("file:///bad.mp4", "bad.mp4")));
        let cfg = InputItemParserCfg::new(InputItemParserCbs::new(Box::new(|_, _| {})));

        let res = input_item_parse(&obj, item, cfg);
        assert!(matches!(res, Err(VlcError::Io(_))));
        assert!(closed.load(Ordering::SeqCst));
    }
}
