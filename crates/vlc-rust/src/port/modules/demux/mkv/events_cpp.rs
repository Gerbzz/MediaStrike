//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/events.cpp`
//! (and its paired declaration `modules/demux/mkv/events.hpp`).
//!
//! Matroska demuxer DVD/menu event thread handling SPU highlights, mouse input,
//! navigation key queries, and `B_VOBBTN` PCI button packets.
//!
//! Provenance:
//! - Upstream file: `modules/demux/mkv/events.cpp`
//! - Copyright (C) 2003-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Navigation keys sent from demux queries to the Matroska DVD interpreter
/// (upstream `mkv::NavivationKey` in `chapter_command.hpp`).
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

/// Alias preserving the upstream VLC identifier spelling (`NavivationKey`).
pub type NavivationKey = NavigationKey;

/// Demuxer control query identifiers used by `EventThread::send_event_nav`
/// (upstream `enum demux_query_e` in `include/vlc_demux.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxQuery {
    NavActivate,
    NavUp,
    NavDown,
    NavLeft,
    NavRight,
    NavPopup,
    NavMenu,
    CanSeek,
    CanPause,
    SetPauseState,
    Other(u32),
}

/// Mouse button indices matching `enum vlc_mouse_button` in `include/vlc_mouse.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MouseButton {
    Left = 0,
    Center = 1,
    Right = 2,
    WheelUp = 3,
    WheelDown = 4,
    WheelLeft = 5,
    WheelRight = 6,
}

/// Mouse pointer and button bitmask state matching `vlc_mouse_t` in `include/vlc_mouse.h`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed: u32,
    pub double_click: bool,
}

impl VlcMouse {
    /// Resets the mouse state to its default initialized values (`vlc_mouse_Init`).
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Marks `button` as pressed (`vlc_mouse_SetPressed`).
    pub fn set_pressed(&mut self, button: MouseButton) {
        self.pressed |= 1u32 << (button as u8);
    }

    /// Marks `button` as released (`vlc_mouse_SetReleased`).
    pub fn set_released(&mut self, button: MouseButton) {
        self.pressed &= !(1u32 << (button as u8));
    }

    /// Updates pointer coordinates (`vlc_mouse_SetPosition`).
    pub fn set_position(&mut self, x: i32, y: i32) {
        self.x = x;
        self.y = y;
    }

    /// Returns true if `button` is currently pressed (`vlc_mouse_IsPressed`).
    pub fn is_pressed(&self, button: MouseButton) -> bool {
        (self.pressed & (1u32 << (button as u8))) != 0
    }

    /// Returns true if the pointer moved between `self` (old) and `new_state` (`vlc_mouse_HasMoved`).
    pub fn has_moved(&self, new_state: &Self) -> bool {
        self.x != new_state.x || self.y != new_state.y
    }

    /// Returns true if `button` transitioned from released in `self` (old) to pressed in `new_state`
    /// (`vlc_mouse_HasPressed`).
    pub fn has_pressed(&self, new_state: &Self, button: MouseButton) -> bool {
        let mask = 1u32 << (button as u8);
        (self.pressed & mask) == 0 && (new_state.pressed & mask) != 0
    }

    /// Returns true if `button` transitioned from pressed in `self` (old) to released in `new_state`
    /// (`vlc_mouse_HasReleased`).
    pub fn has_released(&self, new_state: &Self, button: MouseButton) -> bool {
        let mask = 1u32 << (button as u8);
        (self.pressed & mask) != 0 && (new_state.pressed & mask) == 0
    }
}

/// Subpicture highlight descriptor passed to `ES_OUT_SPU_SET_HIGHLIGHT` (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcSpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

/// Minimal Matroska track descriptor referenced by `EventThread` (`mkv_track_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MkvTrack {
    pub es_id: u64,
    pub cat: EsCategory,
    pub codec: String,
}

impl MkvTrack {
    pub fn new(es_id: u64, cat: EsCategory, codec: impl Into<String>) -> Self {
        Self {
            es_id,
            cat,
            codec: codec.into(),
        }
    }
}

/// Registered elementary stream entry tracked by `EventThread` (`event_thread_t::ESInfo`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsInfo {
    pub track: MkvTrack,
    pub mouse_state: VlcMouse,
}

impl EsInfo {
    pub fn new(track: MkvTrack) -> Self {
        Self {
            track,
            mouse_state: VlcMouse::default(),
        }
    }
}

/// Queued event payload processed by the Matroska event thread (`event_thread_t::EventInfo`).
#[derive(Debug, Clone, PartialEq)]
pub enum EventInfo {
    EsMouse {
        state_old: VlcMouse,
        state_new: VlcMouse,
    },
    ButtonData(VlcFrame),
}

/// Interface to the DVD chapter command interpreter (`dvd_command_interpretor_c`).
pub trait DvdCommandInterpreter {
    fn handle_key_event(&mut self, key: NavigationKey) -> bool;
    fn handle_mouse_pressed(&mut self, x: u32, y: u32);
    fn set_pci(&mut self, data: &[u8]);
}

/// Host callbacks required by `EventThread` to interact with the demuxer,
/// DVD command interpreter, and elementary stream output (`demux_t` / `es_out_t`).
pub trait MkvEventBackend: Send + Sync {
    /// Executes `f` while holding `demux_sys_t::lock_demuxer` and passes the active
    /// `DvdCommandInterpreter` if one is attached.
    fn with_dvd_interpreter(&self, f: &mut dyn FnMut(Option<&mut dyn DvdCommandInterpreter>));

    /// Subscribes to mouse events on a video ES (`ES_OUT_VOUT_SET_MOUSE_EVENT`).
    fn register_mouse_event(&self, es_id: u64) -> VlcResult<()>;

    /// Applies an SPU highlight to an SPU ES (`ES_OUT_SPU_SET_HIGHLIGHT`).
    fn set_spu_highlight(&self, es_id: u64, highlight: &VlcSpuHighlight) -> VlcResult<()>;

    /// Emits a demuxer diagnostic message (`msg_Dbg` / `msg_Warn`).
    fn log_message(&self, _is_warning: bool, _message: &str) {}
}

struct EventState {
    is_running: bool,
    b_abort: bool,
    thread: Option<JoinHandle<()>>,
    es_list: VecDeque<EsInfo>,
    pending_events: VecDeque<EventInfo>,
}

struct EventShared {
    state: Mutex<EventState>,
    wait: Condvar,
    backend: Arc<dyn MkvEventBackend>,
}

/// Asynchronous Matroska event worker thread (`mkv::event_thread_t`).
///
/// Handles DVD navigation keys, video output mouse events, `B_VOBBTN` PCI
/// button payloads, and SPU highlight updates across registered tracks.
pub struct EventThread {
    shared: Arc<EventShared>,
}

impl EventThread {
    /// Creates a new stopped `EventThread` bound to `backend` (`event_thread_t::event_thread_t`).
    pub fn new(backend: Arc<dyn MkvEventBackend>) -> Self {
        Self {
            shared: Arc::new(EventShared {
                state: Mutex::new(EventState {
                    is_running: false,
                    b_abort: false,
                    thread: None,
                    es_list: VecDeque::new(),
                    pending_events: VecDeque::new(),
                }),
                wait: Condvar::new(),
                backend,
            }),
        }
    }

    /// Returns whether the background event thread is currently marked running.
    pub fn is_running(&self) -> bool {
        self.shared
            .state
            .lock()
            .map(|g| g.is_running)
            .unwrap_or(false)
    }

    /// Returns the number of registered elementary streams in `es_list`.
    pub fn track_count(&self) -> usize {
        self.shared
            .state
            .lock()
            .map(|g| g.es_list.len())
            .unwrap_or(0)
    }

    /// Returns the number of queued events waiting for dispatch.
    pub fn pending_count(&self) -> usize {
        self.shared
            .state
            .lock()
            .map(|g| g.pending_events.len())
            .unwrap_or(0)
    }

    /// Forwards a demuxed block for `track` (`event_thread_t::SendData`).
    ///
    /// Non-empty `"B_VOBBTN"` packets are queued as `EventInfo::ButtonData`;
    /// all other packets are dropped immediately.
    pub fn send_data(&self, track: &MkvTrack, frame: VlcFrame) {
        if track.codec == "B_VOBBTN" && !frame.data.is_empty() {
            self.queue_event(EventInfo::ButtonData(frame));
        }
    }

    /// Signals and joins the background event thread if running (`event_thread_t::AbortThread`).
    pub fn abort_thread(&self) {
        let handle = {
            let mut guard = match self.shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            if !guard.is_running {
                return;
            }
            guard.b_abort = true;
            let handle = guard.thread.take();
            self.shared.wait.notify_all();
            handle
        };

        if let Some(join_handle) = handle {
            let _ = join_handle.join();
        }

        if let Ok(mut guard) = self.shared.state.lock() {
            guard.is_running = false;
        }
    }

    /// Translates a demux navigation query into a `NavigationKey` and dispatches it
    /// (`event_thread_t::SendEventNav`).
    pub fn send_event_nav(&self, nav_query: DemuxQuery) -> VlcResult<()> {
        let key = match nav_query {
            DemuxQuery::NavLeft => NavigationKey::Left,
            DemuxQuery::NavRight => NavigationKey::Right,
            DemuxQuery::NavUp => NavigationKey::Up,
            DemuxQuery::NavDown => NavigationKey::Down,
            DemuxQuery::NavActivate => NavigationKey::Ok,
            DemuxQuery::NavMenu => NavigationKey::Menu,
            DemuxQuery::NavPopup => NavigationKey::Popup,
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported navigation query: {nav_query:?}"
                )));
            }
        };

        if !self.is_running() {
            return Err(VlcError::Generic(
                "event thread is not running".to_string(),
            ));
        }

        if !Self::handle_key_event(&self.shared, key) {
            return Err(VlcError::Generic(
                "navigation key rejected by DVD interpreter".to_string(),
            ));
        }

        Ok(())
    }

    /// Processes a mouse state update for `es_id` (`event_thread_t::EventMouse`).
    ///
    /// Passing `None` resets the stored mouse state (`vlc_mouse_Init`); passing
    /// `Some(new_state)` queues an `EventInfo::EsMouse` transition and updates
    /// the stored mouse state.
    pub fn event_mouse(&self, es_id: u64, new_state: Option<&VlcMouse>) {
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        let Some(info) = guard.es_list.iter_mut().find(|e| e.track.es_id == es_id) else {
            return;
        };

        match new_state {
            None => info.mouse_state.init(),
            Some(&next_state) => {
                let prev_state = info.mouse_state;
                info.mouse_state = next_state;
                Self::ensure_thread_locked(&self.shared, &mut guard);
                guard.pending_events.push_back(EventInfo::EsMouse {
                    state_old: prev_state,
                    state_new: next_state,
                });
                self.shared.wait.notify_one();
            }
        }
    }

    /// Applies `spu_hl` to every registered SPU track (`event_thread_t::SetHighlight`).
    pub fn set_highlight(&self, spu_hl: &VlcSpuHighlight) {
        let spu_ids: Vec<u64> = {
            let guard = match self.shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard
                .es_list
                .iter()
                .filter(|info| info.track.cat == EsCategory::Spu)
                .map(|info| info.track.es_id)
                .collect()
        };

        for es_id in spu_ids {
            let _ = self.shared.backend.set_spu_highlight(es_id, spu_hl);
        }
    }

    /// Registers `track` in `es_list` and subscribes to video mouse events if applicable
    /// (`event_thread_t::AddTrack`).
    pub fn add_track(&self, track: MkvTrack) -> bool {
        let es_id = track.es_id;
        let is_video = track.cat == EsCategory::Video;

        {
            let mut guard = match self.shared.state.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.es_list.push_front(EsInfo::new(track));
        }

        if is_video && self.shared.backend.register_mouse_event(es_id).is_err() {
            self.shared
                .backend
                .log_message(true, "Unable to subscribe to mouse events");
            self.del_track_by_id(es_id);
            return false;
        }

        true
    }

    /// Removes `track` from `es_list` (`event_thread_t::DelTrack`).
    pub fn del_track(&self, track: &MkvTrack) {
        self.del_track_by_id(track.es_id);
    }

    /// Removes a track from `es_list` by elementary stream ID.
    pub fn del_track_by_id(&self, es_id: u64) {
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(pos) = guard.es_list.iter().position(|info| info.track.es_id == es_id) {
            guard.es_list.remove(pos);
        }
    }

    fn queue_event(&self, event: EventInfo) {
        let mut guard = match self.shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };
        Self::ensure_thread_locked(&self.shared, &mut guard);
        guard.pending_events.push_back(event);
        self.shared.wait.notify_one();
    }

    fn ensure_thread_locked(shared: &Arc<EventShared>, guard: &mut EventState) {
        if guard.is_running || guard.b_abort {
            return;
        }

        let thread_shared = Arc::clone(shared);
        match thread::Builder::new()
            .name("vlc-mkv-events".to_string())
            .spawn(move || Self::event_thread_loop(&thread_shared))
        {
            Ok(handle) => {
                guard.thread = Some(handle);
                guard.is_running = true;
            }
            Err(_) => {
                guard.is_running = false;
            }
        }
    }

    fn event_thread_loop(shared: &EventShared) {
        let mut guard = match shared.state.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        };

        loop {
            while !guard.b_abort && guard.pending_events.is_empty() {
                guard = match shared.wait.wait(guard) {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }

            if guard.b_abort {
                break;
            }

            while let Some(ev) = guard.pending_events.pop_front() {
                if guard.es_list.is_empty() {
                    break;
                }

                drop(guard);
                match ev {
                    EventInfo::EsMouse {
                        state_old,
                        state_new,
                    } => Self::handle_mouse_event(shared, &state_old, &state_new),
                    EventInfo::ButtonData(frame) => Self::handle_button_data(shared, &frame),
                }
                guard = match shared.state.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };

                if guard.b_abort {
                    return;
                }
            }
        }
    }

    fn handle_key_event(shared: &EventShared, key: NavigationKey) -> bool {
        let mut handled = false;
        shared.backend.with_dvd_interpreter(&mut |interp| {
            if let Some(dvd) = interp {
                handled = dvd.handle_key_event(key);
            }
        });
        handled
    }

    fn handle_mouse_event(shared: &EventShared, state_old: &VlcMouse, state_new: &VlcMouse) {
        if state_old.has_pressed(state_new, MouseButton::Left) {
            let x = u32::try_from(state_new.x).unwrap_or(0);
            let y = u32::try_from(state_new.y).unwrap_or(0);
            Self::handle_mouse_pressed(shared, x, y);
        } else if state_old.has_moved(state_new) {
            // Upstream: // dvdnav_mouse_select( NULL, pci, x, y );
        }
    }

    fn handle_button_data(shared: &EventShared, frame: &VlcFrame) {
        let payload = frame.data.get(1..).unwrap_or(&[]);
        shared.backend.with_dvd_interpreter(&mut |interp| {
            if let Some(dvd) = interp {
                dvd.set_pci(payload);
            }
        });
    }

    fn handle_mouse_pressed(shared: &EventShared, x: u32, y: u32) {
        shared.backend.log_message(
            false,
            &format!("Handle Mouse Event: Mouse clicked x({x})*y({y})"),
        );
        shared.backend.with_dvd_interpreter(&mut |interp| {
            if let Some(dvd) = interp {
                dvd.handle_mouse_pressed(x, y);
            }
        });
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
    use std::sync::mpsc;
    use std::time::Duration;

    #[derive(Default)]
    struct MockInterpreter {
        keys: Vec<NavigationKey>,
        clicks: Vec<(u32, u32)>,
        pci_packets: Vec<Vec<u8>>,
    }

    impl DvdCommandInterpreter for MockInterpreter {
        fn handle_key_event(&mut self, key: NavigationKey) -> bool {
            self.keys.push(key);
            true
        }

        fn handle_mouse_pressed(&mut self, x: u32, y: u32) {
            self.clicks.push((x, y));
        }

        fn set_pci(&mut self, data: &[u8]) {
            self.pci_packets.push(data.to_vec());
        }
    }

    struct MockBackend {
        interp: Mutex<Option<MockInterpreter>>,
        fail_mouse_register: bool,
        highlights: Mutex<Vec<(u64, VlcSpuHighlight)>>,
        notify_tx: Option<mpsc::Sender<&'static str>>,
    }

    impl MockBackend {
        fn new(notify_tx: Option<mpsc::Sender<&'static str>>) -> Self {
            Self {
                interp: Mutex::new(Some(MockInterpreter::default())),
                fail_mouse_register: false,
                highlights: Mutex::new(Vec::new()),
                notify_tx,
            }
        }
    }

    impl MkvEventBackend for MockBackend {
        fn with_dvd_interpreter(
            &self,
            f: &mut dyn FnMut(Option<&mut dyn DvdCommandInterpreter>),
        ) {
            let mut guard = self.interp.lock().unwrap();
            match guard.as_mut() {
                Some(dvd) => f(Some(dvd)),
                None => f(None),
            }
            if let Some(tx) = &self.notify_tx {
                let _ = tx.send("done");
            }
        }

        fn register_mouse_event(&self, _es_id: u64) -> VlcResult<()> {
            if self.fail_mouse_register {
                Err(VlcError::Generic("mouse subscribe failed".to_string()))
            } else {
                Ok(())
            }
        }

        fn set_spu_highlight(&self, es_id: u64, highlight: &VlcSpuHighlight) -> VlcResult<()> {
            self.highlights.lock().unwrap().push((es_id, *highlight));
            Ok(())
        }
    }

    #[test]
    fn nav_query_mapping_and_running_guard() {
        let backend = Arc::new(MockBackend::new(None));
        let ev = EventThread::new(backend);

        assert!(matches!(
            ev.send_event_nav(DemuxQuery::CanSeek),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            ev.send_event_nav(DemuxQuery::NavActivate),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn track_registration_rollback_and_spu_highlight_filter() {
        let mut backend_raw = MockBackend::new(None);
        backend_raw.fail_mouse_register = true;
        let backend = Arc::new(backend_raw);
        let ev = EventThread::new(Arc::clone(&backend) as Arc<dyn MkvEventBackend>);

        let video = MkvTrack::new(1, EsCategory::Video, "V_MPEG2");
        assert!(!ev.add_track(video));
        assert_eq!(ev.track_count(), 0);

        let spu1 = MkvTrack::new(10, EsCategory::Spu, "S_VOBSUB");
        let audio = MkvTrack::new(20, EsCategory::Audio, "A_AC3");
        let spu2 = MkvTrack::new(30, EsCategory::Spu, "S_VOBSUB");
        assert!(ev.add_track(spu1.clone()));
        assert!(ev.add_track(audio));
        assert!(ev.add_track(spu2));
        assert_eq!(ev.track_count(), 3);

        let hl = VlcSpuHighlight {
            x_start: 10,
            x_end: 100,
            y_start: 20,
            y_end: 60,
            palette: [1, 2, 3, 4],
        };
        ev.set_highlight(&hl);

        let recorded = backend.highlights.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], (30, hl));
        assert_eq!(recorded[1], (10, hl));
        drop(recorded);

        ev.del_track(&spu1);
        assert_eq!(ev.track_count(), 2);
    }

    #[test]
    fn vobbtn_and_mouse_events_dispatch_and_abort_cleanly() {
        let (tx, rx) = mpsc::channel();
        let backend = Arc::new(MockBackend::new(Some(tx)));
        let ev = EventThread::new(Arc::clone(&backend) as Arc<dyn MkvEventBackend>);

        let video = MkvTrack::new(1, EsCategory::Video, "V_MPEG2");
        let vobbtn = MkvTrack::new(2, EsCategory::Data, "B_VOBBTN");
        assert!(ev.add_track(video));

        // Non-B_VOBBTN or empty frames must not spin up the thread or queue work.
        ev.send_data(&MkvTrack::new(3, EsCategory::Audio, "A_AAC"), VlcFrame::new(vec![1, 2]));
        ev.send_data(&vobbtn, VlcFrame::new(Vec::new()));
        assert!(!ev.is_running());

        // Valid B_VOBBTN packet strips the leading byte (p_buffer[1..]) for SetPci.
        ev.send_data(&vobbtn, VlcFrame::new(vec![0x00, 0xAA, 0xBB, 0xCC]));
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(500)),
            Ok("done")
        );

        // Mouse press on left button dispatches click coordinates.
        let mut clicked = VlcMouse::default();
        clicked.set_position(120, 240);
        clicked.set_pressed(MouseButton::Left);
        ev.event_mouse(1, Some(&clicked));
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(500)),
            Ok("done")
        );

        // While running, SendEventNav forwards mapped keys.
        assert_eq!(ev.send_event_nav(DemuxQuery::NavLeft), Ok(()));
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(500)),
            Ok("done")
        );

        // Reset mouse state via None does not dispatch a click.
        ev.event_mouse(1, None);
        ev.abort_thread();
        assert!(!ev.is_running());

        let interp = backend.interp.lock().unwrap();
        let dvd = interp.as_ref().unwrap();
        assert_eq!(dvd.pci_packets, vec![vec![0xAA, 0xBB, 0xCC]]);
        assert_eq!(dvd.clicks, vec![(120, 240)]);
        assert_eq!(dvd.keys, vec![NavigationKey::Left]);
    }
}
