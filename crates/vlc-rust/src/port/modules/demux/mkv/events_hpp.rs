//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/events.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/mkv/events.hpp` (Matroska demuxer event thread)
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module ports `mkv::event_thread_t`, `ESInfo`, `EventInfo`, and the
//! supporting mouse, SPU highlight, and DVD/Matroska navigation event types into
//! 100% safe, self-contained Rust.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Matroska codec identifier for DVD VOB button subtitle/control packets.
pub const MKV_CODEC_VOBBTN: &str = "B_VOBBTN";

/// Mouse button index for the primary (left) button (`MOUSE_BUTTON_LEFT`).
pub const MOUSE_BUTTON_LEFT: u8 = 0;
/// Mouse button index for the middle button (`MOUSE_BUTTON_CENTER`).
pub const MOUSE_BUTTON_CENTER: u8 = 1;
/// Mouse button index for the secondary (right) button (`MOUSE_BUTTON_RIGHT`).
pub const MOUSE_BUTTON_RIGHT: u8 = 2;

/// Opaque elementary stream output identifier (`es_out_id_t *`).
pub type EsOutId = u64;

/// Mouse state snapshot (`vlc_mouse_t` from `vlc_mouse.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: u32,
    pub b_double_click: bool,
}

impl VlcMouse {
    /// Initializes a mouse state to its default zeroed values (`vlc_mouse_Init`).
    pub const fn init() -> Self {
        Self {
            i_x: 0,
            i_y: 0,
            i_pressed: 0,
            b_double_click: false,
        }
    }

    /// Resets this mouse state in-place (`vlc_mouse_Init(&mouse_state)`).
    pub fn reset(&mut self) {
        *self = Self::init();
    }

    /// Returns `true` if `button` is currently pressed (`vlc_mouse_IsPressed`).
    pub const fn is_pressed(&self, button: u8) -> bool {
        if button >= 32 {
            return false;
        }
        (self.i_pressed & (1u32 << button)) != 0
    }

    /// Returns `true` if `button` transitioned from released to pressed (`vlc_mouse_HasPressed`).
    pub const fn has_pressed(old: &Self, new: &Self, button: u8) -> bool {
        !old.is_pressed(button) && new.is_pressed(button)
    }

    /// Returns `true` if `button` transitioned from pressed to released (`vlc_mouse_HasReleased`).
    pub const fn has_released(old: &Self, new: &Self, button: u8) -> bool {
        old.is_pressed(button) && !new.is_pressed(button)
    }

    /// Returns `true` if pointer coordinates changed (`vlc_mouse_HasMoved`).
    pub const fn has_moved(old: &Self, new: &Self) -> bool {
        old.i_x != new.i_x || old.i_y != new.i_y
    }
}

/// SPU highlight rectangle and palette state (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u8; 4],
    pub alpha: [u8; 4],
    pub pts: VlcTick,
}

/// DVD / Matroska menu navigation key (mirrors upstream `NavivationKey`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NavigationKey {
    Left,
    Right,
    Up,
    Down,
    Ok,
    Menu,
    Popup,
}

/// Type alias preserving the exact upstream spelling `NavivationKey` from `events.hpp`.
#[allow(non_camel_case_types)]
pub type NavivationKey = NavigationKey;

/// Demuxer navigation queries (`demux_query_e` subset handled by `SendEventNav`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxNavQuery {
    Left,
    Right,
    Up,
    Down,
    Activate,
    Menu,
    Popup,
    Unsupported(i32),
}

impl DemuxNavQuery {
    /// Maps a `demux_query_e` navigation query to a [`NavigationKey`].
    pub const fn to_nav_key(self) -> Option<NavigationKey> {
        match self {
            Self::Left => Some(NavigationKey::Left),
            Self::Right => Some(NavigationKey::Right),
            Self::Up => Some(NavigationKey::Up),
            Self::Down => Some(NavigationKey::Down),
            Self::Activate => Some(NavigationKey::Ok),
            Self::Menu => Some(NavigationKey::Menu),
            Self::Popup => Some(NavigationKey::Popup),
            Self::Unsupported(_) => None,
        }
    }
}

/// Track descriptor fields required by `mkv::event_thread_t` (`mkv_track_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MkvTrack {
    pub p_es: EsOutId,
    pub category: EsCategory,
    pub codec: String,
}

impl MkvTrack {
    pub fn new(p_es: EsOutId, category: EsCategory, codec: impl Into<String>) -> Self {
        Self {
            p_es,
            category,
            codec: codec.into(),
        }
    }
}

/// Per-ES mouse state tracked inside `event_thread_t::es_list` (`event_thread_t::ESInfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsInfo {
    pub track: MkvTrack,
    pub mouse_state: VlcMouse,
}

impl EsInfo {
    /// Constructs a new `ESInfo` with zeroed mouse state.
    pub fn new(track: MkvTrack) -> Self {
        Self {
            track,
            mouse_state: VlcMouse::init(),
        }
    }

    /// Equality against an `mkv_track_t` (`ESInfo::operator==(const mkv_track_t &)`).
    pub fn matches_track(&self, track: &MkvTrack) -> bool {
        self.track.p_es == track.p_es
    }
}

/// Queued event payload (`event_thread_t::EventInfo`).
#[derive(Debug, Clone, PartialEq)]
pub enum EventInfo {
    /// Video mouse transition (`ESMouseEvent`).
    EsMouseEvent {
        state_old: VlcMouse,
        state_new: VlcMouse,
    },
    /// Button/PCI payload packet (`ButtonDataEvent`, shared via `Arc<VlcFrame>`).
    ButtonDataEvent { button_data: Arc<VlcFrame> },
    /// Navigation key event (`nav.key`).
    NavKeyEvent { key: NavigationKey },
}

impl EventInfo {
    /// Constructs a mouse event (`EventInfo(const vlc_mouse_t &, const vlc_mouse_t &)`).
    pub const fn es_mouse(state_old: VlcMouse, state_new: VlcMouse) -> Self {
        Self::EsMouseEvent {
            state_old,
            state_new,
        }
    }

    /// Constructs a button data event (`EventInfo(block_t *)`).
    pub fn button_data(block: VlcFrame) -> Self {
        Self::ButtonDataEvent {
            button_data: Arc::new(block),
        }
    }
}

/// Handler callbacks invoked by [`EventThread`] for demuxer / ES-out integration.
pub trait MkvEventHandler: Send + Sync {
    /// Subscribes to video mouse events (`ES_OUT_VOUT_SET_MOUSE_EVENT`).
    fn subscribe_mouse_events(&self, _es_id: EsOutId) -> bool {
        true
    }

    /// Updates SPU highlight on an SPU ES (`ES_OUT_SPU_SET_HIGHLIGHT`).
    fn set_spu_highlight(&self, _es_id: EsOutId, _spu_hl: &VlcSpuHighlight) {}

    /// Processes a navigation key via the DVD/chapter interpreter (`HandleKeyEvent`).
    fn handle_key_event(&self, _key: NavigationKey) -> bool {
        false
    }

    /// Processes a left mouse button press at `(x, y)` (`HandleMousePressed`).
    fn handle_mouse_pressed(&self, _x: u32, _y: u32) {}

    /// Processes raw button/PCI data (`HandleButtonData(block_t *)`).
    fn handle_button_data(&self, _frame: &VlcFrame) {}
}

/// Default no-op handler for standalone construction.
#[derive(Debug, Default)]
pub struct NoopMkvEventHandler;

impl MkvEventHandler for NoopMkvEventHandler {}

struct EventThreadState {
    is_running: bool,
    b_abort: bool,
    es_list: VecDeque<EsInfo>,
    pending_events: VecDeque<EventInfo>,
}

/// Matroska demuxer asynchronous event thread (`mkv::event_thread_t`).
pub struct EventThread {
    handler: Arc<dyn MkvEventHandler>,
    shared: Arc<(Mutex<EventThreadState>, Condvar)>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

/// Type alias matching upstream `mkv::event_thread_t`.
#[allow(non_camel_case_types)]
pub type event_thread_t = EventThread;

impl EventThread {
    /// Creates an `event_thread_t` with the default no-op handler.
    pub fn new() -> Self {
        Self::with_handler(Arc::new(NoopMkvEventHandler))
    }

    /// Creates an `event_thread_t` bound to a custom [`MkvEventHandler`].
    pub fn with_handler(handler: Arc<dyn MkvEventHandler>) -> Self {
        Self {
            handler,
            shared: Arc::new((
                Mutex::new(EventThreadState {
                    is_running: false,
                    b_abort: false,
                    es_list: VecDeque::new(),
                    pending_events: VecDeque::new(),
                }),
                Condvar::new(),
            )),
            thread: Mutex::new(None),
        }
    }

    /// Returns whether the background event worker is currently running.
    pub fn is_running(&self) -> bool {
        let (lock, _) = &*self.shared;
        lock.lock().unwrap_or_else(|e| e.into_inner()).is_running
    }

    /// Queues a `B_VOBBTN` button data block if non-empty (`event_thread_t::SendData`).
    pub fn send_data(&self, track: &MkvTrack, block: VlcFrame) {
        if track.codec == MKV_CODEC_VOBBTN && !block.data.is_empty() {
            self.queue_event(EventInfo::button_data(block));
        }
    }

    /// Stops and joins the background event thread if running (`event_thread_t::AbortThread`).
    pub fn abort_thread(&self) {
        {
            let (lock, cvar) = &*self.shared;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            if !state.is_running {
                return;
            }
            state.b_abort = true;
            cvar.notify_all();
        }

        let handle = self
            .thread
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }

        let (lock, _) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.is_running = false;
    }

    /// Dispatches a navigation query if the event thread is running (`event_thread_t::SendEventNav`).
    pub fn send_event_nav(&self, nav_query: DemuxNavQuery) -> VlcResult<()> {
        let Some(key) = nav_query.to_nav_key() else {
            return Err(VlcError::Unsupported(format!(
                "unsupported navigation query: {nav_query:?}"
            )));
        };

        if !self.is_running() {
            return Err(VlcError::Generic("event thread is not running".to_string()));
        }

        if !self.handle_key_event(key) {
            return Err(VlcError::Generic(format!(
                "navigation key {key:?} rejected"
            )));
        }

        Ok(())
    }

    /// Forwards an SPU highlight update to every SPU ES in `es_list` (`event_thread_t::SetHighlight`).
    pub fn set_highlight(&self, spu_hl: &VlcSpuHighlight) {
        let spu_ids: Vec<EsOutId> = {
            let (lock, _) = &*self.shared;
            let state = lock.lock().unwrap_or_else(|e| e.into_inner());
            state
                .es_list
                .iter()
                .filter(|info| info.track.category == EsCategory::Spu)
                .map(|info| info.track.p_es)
                .collect()
        };

        for es_id in spu_ids {
            self.handler.set_spu_highlight(es_id, spu_hl);
        }
    }

    /// Registers a track in `es_list` and subscribes to mouse events for video tracks (`AddTrack`).
    pub fn add_track(&self, track: MkvTrack) -> bool {
        let es_id = track.p_es;
        let category = track.category;

        let (lock, _) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        state.es_list.push_front(EsInfo::new(track));

        if category == EsCategory::Video && !self.handler.subscribe_mouse_events(es_id) {
            if let Some(pos) = state.es_list.iter().position(|info| info.track.p_es == es_id) {
                state.es_list.remove(pos);
            }
            return false;
        }

        true
    }

    /// Removes a track from `es_list` (`event_thread_t::DelTrack`).
    pub fn del_track(&self, track: &MkvTrack) {
        let (lock, _) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(pos) = state.es_list.iter().position(|info| info.matches_track(track)) {
            state.es_list.remove(pos);
        }
    }

    /// Safe equivalent of the static `EventMouse(state, userdata)` callback for a tracked ES.
    pub fn event_mouse(&self, es_id: EsOutId, new_state: Option<&VlcMouse>) {
        let transition = {
            let (lock, _) = &*self.shared;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            let Some(info) = state
                .es_list
                .iter_mut()
                .find(|info| info.track.p_es == es_id)
            else {
                return;
            };

            match new_state {
                None => {
                    info.mouse_state.reset();
                    None
                }
                Some(&next) => {
                    let prev = info.mouse_state;
                    info.mouse_state = next;
                    Some(EventInfo::es_mouse(prev, next))
                }
            }
        };

        if let Some(ev) = transition {
            self.queue_event(ev);
        }
    }

    /// Queues an event and starts the worker thread on demand (`event_thread_t::QueueEvent`).
    pub fn queue_event(&self, event: EventInfo) {
        let (lock, cvar) = &*self.shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        self.ensure_thread_locked(&mut state);
        state.pending_events.push_back(event);
        cvar.notify_one();
    }

    fn ensure_thread_locked(&self, state: &mut EventThreadState) {
        if state.is_running || state.b_abort {
            return;
        }

        let shared = Arc::clone(&self.shared);
        let handler = Arc::clone(&self.handler);

        let spawned = thread::Builder::new()
            .name("vlc-mkv-events".to_string())
            .spawn(move || Self::event_thread_loop(shared, handler));

        if let Ok(handle) = spawned {
            state.is_running = true;
            *self.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
        }
    }

    fn event_thread_loop(
        shared: Arc<(Mutex<EventThreadState>, Condvar)>,
        handler: Arc<dyn MkvEventHandler>,
    ) {
        let (lock, cvar) = &*shared;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());

        loop {
            while !state.b_abort && state.pending_events.is_empty() {
                state = cvar.wait(state).unwrap_or_else(|e| e.into_inner());
            }

            if state.b_abort {
                break;
            }

            while let Some(ev) = state.pending_events.pop_front() {
                if state.es_list.is_empty() {
                    break;
                }

                drop(state);
                match &ev {
                    EventInfo::EsMouseEvent {
                        state_old,
                        state_new,
                    } => {
                        Self::handle_mouse_event(&*handler, state_old, state_new);
                    }
                    EventInfo::ButtonDataEvent { button_data } => {
                        handler.handle_button_data(button_data);
                    }
                    EventInfo::NavKeyEvent { key } => {
                        let _ = handler.handle_key_event(*key);
                    }
                }
                state = lock.lock().unwrap_or_else(|e| e.into_inner());
            }
        }
    }

    fn handle_key_event(&self, key: NavigationKey) -> bool {
        self.handler.handle_key_event(key)
    }

    fn handle_mouse_event(
        handler: &dyn MkvEventHandler,
        state_old: &VlcMouse,
        state_new: &VlcMouse,
    ) {
        if VlcMouse::has_pressed(state_old, state_new, MOUSE_BUTTON_LEFT) {
            let x = u32::try_from(state_new.i_x).unwrap_or(0);
            let y = u32::try_from(state_new.i_y).unwrap_or(0);
            handler.handle_mouse_pressed(x, y);
        } else if VlcMouse::has_moved(state_old, state_new) {
            // Upstream leaves hover selection commented out (`dvdnav_mouse_select`).
        }
    }
}

impl Default for EventThread {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for EventThread {
    fn drop(&mut self) {
        self.abort_thread();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Default)]
    struct RecordingHandler {
        state: Mutex<RecordedEvents>,
        done_cvar: Condvar,
        subscribe_ok: bool,
    }

    #[derive(Default)]
    struct RecordedEvents {
        subscribed: Vec<EsOutId>,
        highlights: Vec<(EsOutId, VlcSpuHighlight)>,
        keys: Vec<NavigationKey>,
        clicks: Vec<(u32, u32)>,
        button_payloads: Vec<Vec<u8>>,
    }

    impl RecordingHandler {
        fn new(subscribe_ok: bool) -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new(RecordedEvents::default()),
                done_cvar: Condvar::new(),
                subscribe_ok,
            })
        }
    }

    impl MkvEventHandler for RecordingHandler {
        fn subscribe_mouse_events(&self, es_id: EsOutId) -> bool {
            self.state.lock().unwrap().subscribed.push(es_id);
            self.subscribe_ok
        }

        fn set_spu_highlight(&self, es_id: EsOutId, spu_hl: &VlcSpuHighlight) {
            self.state.lock().unwrap().highlights.push((es_id, *spu_hl));
        }

        fn handle_key_event(&self, key: NavigationKey) -> bool {
            self.state.lock().unwrap().keys.push(key);
            true
        }

        fn handle_mouse_pressed(&self, x: u32, y: u32) {
            self.state.lock().unwrap().clicks.push((x, y));
            self.done_cvar.notify_all();
        }

        fn handle_button_data(&self, frame: &VlcFrame) {
            self.state
                .lock()
                .unwrap()
                .button_payloads
                .push(frame.data.clone());
            self.done_cvar.notify_all();
        }
    }

    #[test]
    fn mouse_state_transitions() {
        let mut m = VlcMouse::init();
        assert_eq!(m, VlcMouse::default());

        let pressed = VlcMouse {
            i_x: 120,
            i_y: 80,
            i_pressed: 1 << MOUSE_BUTTON_LEFT,
            b_double_click: false,
        };
        assert!(VlcMouse::has_pressed(&m, &pressed, MOUSE_BUTTON_LEFT));
        assert!(!VlcMouse::has_pressed(&pressed, &pressed, MOUSE_BUTTON_LEFT));
        assert!(VlcMouse::has_moved(&m, &pressed));

        m = pressed;
        m.reset();
        assert_eq!(m.i_x, 0);
        assert_eq!(m.i_pressed, 0);
        assert!(VlcMouse::has_released(&pressed, &m, MOUSE_BUTTON_LEFT));
    }

    #[test]
    fn track_registration_and_spu_highlight_filtering() {
        let handler = RecordingHandler::new(true);
        let events = EventThread::with_handler(handler.clone());

        let video = MkvTrack::new(10, EsCategory::Video, "V_MPEG4/ISO/AVC");
        let spu = MkvTrack::new(20, EsCategory::Spu, MKV_CODEC_VOBBTN);
        assert!(events.add_track(video.clone()));
        assert!(events.add_track(spu.clone()));

        let hl = VlcSpuHighlight {
            x_start: 10,
            x_end: 100,
            y_start: 20,
            y_end: 60,
            ..Default::default()
        };
        events.set_highlight(&hl);

        {
            let rec = handler.state.lock().unwrap();
            assert_eq!(rec.subscribed, vec![10]);
            assert_eq!(rec.highlights, vec![(20, hl)]);
        }

        events.del_track(&spu);
        events.set_highlight(&hl);
        assert_eq!(handler.state.lock().unwrap().highlights.len(), 1);

        // Failed video mouse subscription removes the track cleanly.
        let fail_handler = RecordingHandler::new(false);
        let fail_events = EventThread::with_handler(fail_handler);
        assert!(!fail_events.add_track(video));
    }

    #[test]
    fn nav_query_validation_and_codec_filtering() {
        let handler = RecordingHandler::new(true);
        let events = EventThread::with_handler(handler);

        assert!(matches!(
            events.send_event_nav(DemuxNavQuery::Unsupported(999)),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            events.send_event_nav(DemuxNavQuery::Activate),
            Err(VlcError::Generic(_))
        ));

        // Non-B_VOBBTN or empty frames must not spawn the event thread.
        let other = MkvTrack::new(1, EsCategory::Data, "S_TEXT/UTF8");
        events.send_data(&other, VlcFrame::new(vec![1, 2, 3]));
        assert!(!events.is_running());

        let btn = MkvTrack::new(2, EsCategory::Spu, MKV_CODEC_VOBBTN);
        events.send_data(&btn, VlcFrame::new(Vec::new()));
        assert!(!events.is_running());
    }

    #[test]
    fn async_event_dispatch_and_clean_abort() {
        let handler = RecordingHandler::new(true);
        let events = EventThread::with_handler(handler.clone());

        let video = MkvTrack::new(1, EsCategory::Video, "V_MPEG2");
        let btn = MkvTrack::new(2, EsCategory::Spu, MKV_CODEC_VOBBTN);
        assert!(events.add_track(video));
        assert!(events.add_track(btn.clone()));

        events.send_data(&btn, VlcFrame::new(vec![0x00, 0xaa, 0xbb]));
        events.event_mouse(
            1,
            Some(&VlcMouse {
                i_x: 320,
                i_y: 240,
                i_pressed: 1 << MOUSE_BUTTON_LEFT,
                b_double_click: false,
            }),
        );

        assert!(events.is_running());
        assert_eq!(events.send_event_nav(DemuxNavQuery::Left), Ok(()));

        let mut rec = handler.state.lock().unwrap();
        let deadline = Duration::from_millis(500);
        while rec.button_payloads.is_empty() || rec.clicks.is_empty() {
            let (next, timeout) = handler.done_cvar.wait_timeout(rec, deadline).unwrap();
            rec = next;
            assert!(!timeout.timed_out(), "timed out waiting for event thread");
        }
        assert_eq!(rec.button_payloads, vec![vec![0x00, 0xaa, 0xbb]]);
        assert_eq!(rec.clicks, vec![(320, 240)]);
        assert_eq!(rec.keys, vec![NavigationKey::Left]);
        drop(rec);

        events.abort_thread();
        assert!(!events.is_running());
    }
}
