//! Pure-Rust port of `videolan/vlc` `src/input/vlm.c` (VLM interface plugin).
//!
//! Upstream file: `src/input/vlm.c` (along with core structures from
//! `include/vlc_vlm.h`, `src/input/vlm_internal.h`, and `src/input/vlm_event.h`).
//!
//! Copyright (C) 2000-2009 VLC authors and VideoLAN
//! Upstream authors: Simon Latapie <garf@videolan.org>,
//!                   Laurent Aimar <fenrir@videolan.org>,
//!                   Gildas Bazin <gbazin@videolan.org>
//!
//! License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Input option flag indicating a trusted option (`VLC_INPUT_OPTION_TRUSTED`).
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x02;

/// VLM event type constants (`enum vlm_event_type_e`).
pub const VLM_EVENT_MEDIA_ADDED: i32 = 0x100;
pub const VLM_EVENT_MEDIA_REMOVED: i32 = 0x101;
pub const VLM_EVENT_MEDIA_CHANGED: i32 = 0x102;
pub const VLM_EVENT_MEDIA_INSTANCE_STARTED: i32 = 0x200;
pub const VLM_EVENT_MEDIA_INSTANCE_STOPPED: i32 = 0x201;
pub const VLM_EVENT_MEDIA_INSTANCE_STATE: i32 = 0x202;

/// Numeric query IDs mirroring `enum vlm_query_e`.
pub const VLM_GET_MEDIAS: i32 = 0;
pub const VLM_CLEAR_MEDIAS: i32 = 1;
pub const VLM_ADD_MEDIA: i32 = 2;
pub const VLM_DEL_MEDIA: i32 = 3;
pub const VLM_CHANGE_MEDIA: i32 = 4;
pub const VLM_GET_MEDIA: i32 = 5;
pub const VLM_GET_MEDIA_ID: i32 = 6;
pub const VLM_GET_MEDIA_INSTANCES: i32 = 7;
pub const VLM_CLEAR_MEDIA_INSTANCES: i32 = 8;
pub const VLM_START_MEDIA_BROADCAST_INSTANCE: i32 = 9;
pub const VLM_STOP_MEDIA_INSTANCE: i32 = 10;
pub const VLM_PAUSE_MEDIA_INSTANCE: i32 = 11;
pub const VLM_GET_MEDIA_INSTANCE_TIME: i32 = 12;
pub const VLM_SET_MEDIA_INSTANCE_TIME: i32 = 13;
pub const VLM_GET_MEDIA_INSTANCE_POSITION: i32 = 14;
pub const VLM_SET_MEDIA_INSTANCE_POSITION: i32 = 15;

/// Convert a `VlcTick` to microseconds (`US_FROM_VLC_TICK`).
pub const fn us_from_vlc_tick(tick: VlcTick) -> i64 {
    tick / (CLOCK_FREQ / 1_000_000)
}

/// Convert microseconds to a `VlcTick` (`VLC_TICK_FROM_US`).
pub const fn vlc_tick_from_us(us: i64) -> VlcTick {
    us.saturating_mul(CLOCK_FREQ / 1_000_000)
}

/// VLM input instance state (`vlm_state_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VlmState {
    #[default]
    Init = 0,
    Opening = 1,
    Playing = 2,
    Pause = 3,
    End = 4,
    Error = 5,
}

/// Player state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// VLM event type (`enum vlm_event_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VlmEventType {
    MediaAdded = VLM_EVENT_MEDIA_ADDED,
    MediaRemoved = VLM_EVENT_MEDIA_REMOVED,
    MediaChanged = VLM_EVENT_MEDIA_CHANGED,
    MediaInstanceStarted = VLM_EVENT_MEDIA_INSTANCE_STARTED,
    MediaInstanceStopped = VLM_EVENT_MEDIA_INSTANCE_STOPPED,
    MediaInstanceState = VLM_EVENT_MEDIA_INSTANCE_STATE,
}

/// Event emitted by VLM (`vlm_event_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlmEvent {
    pub event_type: VlmEventType,
    pub id: i64,
    pub name: String,
    pub instance_name: Option<String>,
    pub input_state: VlmState,
}

/// Broadcast-specific media configuration (`vlm_media_t::broadcast`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlmBroadcastConfig {
    pub loop_enabled: bool,
}

/// VLM media configuration descriptor (`vlm_media_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlmMedia {
    pub id: i64,
    pub enabled: bool,
    pub name: String,
    pub inputs: Vec<String>,
    pub options: Vec<String>,
    pub output: Option<String>,
    pub broadcast: VlmBroadcastConfig,
}

impl VlmMedia {
    /// Initialize an empty `VlmMedia` (`vlm_media_Init`).
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: 0,
            enabled: false,
            name: name.into(),
            inputs: Vec::new(),
            options: Vec::new(),
            output: None,
            broadcast: VlmBroadcastConfig { loop_enabled: false },
        }
    }

    /// Reset all fields to defaults (`vlm_media_Clean`).
    pub fn clean(&mut self) {
        self.id = 0;
        self.enabled = false;
        self.name.clear();
        self.inputs.clear();
        self.options.clear();
        self.output = None;
        self.broadcast.loop_enabled = false;
    }

    /// Copy from another `VlmMedia` (`vlm_media_Copy`).
    pub fn copy_from(&mut self, src: &VlmMedia) {
        *self = src.clone();
    }

    /// Duplicate this `VlmMedia` (`vlm_media_Duplicate`).
    pub fn duplicate(&self) -> Self {
        self.clone()
    }
}

/// Public snapshot of a VLM media instance (`vlm_media_instance_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlmMediaInstance {
    pub name: Option<String>,
    pub time_us: i64,
    pub length_us: i64,
    pub position: f64,
    pub paused: bool,
    pub rate: f32,
}

impl Default for VlmMediaInstance {
    fn default() -> Self {
        Self {
            name: None,
            time_us: 0,
            length_us: 0,
            position: 0.0,
            paused: false,
            rate: 1.0,
        }
    }
}

impl VlmMediaInstance {
    /// Initialize default `VlmMediaInstance` (`vlm_media_instance_Init`).
    pub fn new() -> Self {
        Self::default()
    }
}

/// Hierarchical command response message (`vlm_message_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlmMessage {
    pub name: String,
    pub value: Option<String>,
    pub children: Vec<VlmMessage>,
}

impl VlmMessage {
    /// Create a node without a value (`vlm_MessageSimpleNew`).
    pub fn simple_new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: None,
            children: Vec::new(),
        }
    }

    /// Create a node with a string value (`vlm_MessageNew`).
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: Some(value.into()),
            children: Vec::new(),
        }
    }

    /// Append a child message (`vlm_MessageAdd`).
    pub fn add(&mut self, child: VlmMessage) {
        self.children.push(child);
    }
}

/// Lightweight pure-Rust representation of `input_item_t` used by VLM instances.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcInputItem {
    pub uri: String,
    pub options: Vec<(String, u32)>,
}

impl VlcInputItem {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            options: Vec::new(),
        }
    }

    pub fn set_uri(&mut self, uri: impl Into<String>) {
        self.uri = uri.into();
    }

    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) {
        self.options.push((option.into(), flags));
    }
}

type PlayerStateCallback = Arc<dyn Fn(VlcPlayerState, bool) + Send + Sync>;

#[derive(Default)]
struct VlmPlayerInner {
    state: VlcPlayerState,
    has_error: bool,
    current_media: Option<VlcInputItem>,
    time: VlcTick,
    length: VlcTick,
    position: f64,
    paused: bool,
    rate: f32,
    next_listener_id: u64,
    listeners: Vec<(u64, PlayerStateCallback)>,
}

/// Pure-Rust representation of `vlc_player_t` for VLM media instances.
pub struct VlmPlayer {
    inner: Mutex<VlmPlayerInner>,
}

impl VlmPlayer {
    /// Allocate a new player instance (`vlc_player_New`).
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(VlmPlayerInner {
                state: VlcPlayerState::Stopped,
                has_error: false,
                current_media: None,
                time: VLC_TICK_INVALID,
                length: VLC_TICK_INVALID,
                position: 0.0,
                paused: false,
                rate: 1.0,
                next_listener_id: 1,
                listeners: Vec::new(),
            }),
        })
    }

    /// Register a state-change listener (`vlc_player_AddListener`).
    pub fn add_listener(&self, cb: PlayerStateCallback) -> u64 {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let id = inner.next_listener_id;
        inner.next_listener_id = inner.next_listener_id.saturating_add(1);
        inner.listeners.push((id, cb));
        id
    }

    /// Remove a previously registered listener (`vlc_player_RemoveListener`).
    pub fn remove_listener(&self, listener_id: u64) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.listeners.retain(|(id, _)| *id != listener_id);
    }

    pub fn set_current_media(&self, item: VlcInputItem) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.current_media = Some(item);
    }

    pub fn has_current_media(&self) -> bool {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.current_media.is_some()
    }

    pub fn current_media(&self) -> Option<VlcInputItem> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.current_media.clone()
    }

    pub fn start(&self) {
        self.transition_state(VlcPlayerState::Playing, false, false, Some(VLC_TICK_0));
    }

    pub fn stop(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.state = VlcPlayerState::Stopped;
        inner.paused = false;
        inner.current_media = None;
        inner.time = VLC_TICK_INVALID;
        inner.position = 0.0;
    }

    /// Drive an asynchronous/external player state transition and notify listeners.
    pub fn notify_state(&self, new_state: VlcPlayerState, has_error: bool) {
        let listeners: Vec<PlayerStateCallback> = {
            let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            inner.state = new_state;
            inner.has_error = has_error;
            inner.paused = matches!(new_state, VlcPlayerState::Paused);
            if matches!(new_state, VlcPlayerState::Stopped) {
                inner.current_media = None;
            }
            inner.listeners.iter().map(|(_, cb)| Arc::clone(cb)).collect()
        };
        for cb in listeners {
            cb(new_state, has_error);
        }
    }

    fn transition_state(
        &self,
        new_state: VlcPlayerState,
        has_error: bool,
        paused: bool,
        time: Option<VlcTick>,
    ) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.state = new_state;
        inner.has_error = has_error;
        inner.paused = paused;
        if let Some(t) = time {
            inner.time = t;
        }
    }

    pub fn toggle_pause(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.paused = !inner.paused;
        inner.state = if inner.paused {
            VlcPlayerState::Paused
        } else {
            VlcPlayerState::Playing
        };
    }

    pub fn resume(&self) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.paused = false;
        inner.state = VlcPlayerState::Playing;
    }

    pub fn is_paused(&self) -> bool {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.paused
    }

    pub fn state(&self) -> VlcPlayerState {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.state
    }

    pub fn get_error(&self) -> bool {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.has_error
    }

    pub fn get_time(&self) -> VlcTick {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.time
    }

    pub fn set_time(&self, time: VlcTick) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.time = time;
        if inner.length > 0 {
            inner.position = (time as f64 / inner.length as f64).clamp(0.0, 1.0);
        }
    }

    pub fn get_length(&self) -> VlcTick {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.length
    }

    pub fn set_length(&self, length: VlcTick) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.length = length;
    }

    pub fn get_position(&self) -> f64 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.position
    }

    pub fn set_position(&self, position: f64) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.position = position;
        if inner.length > 0 {
            let clamped = position.clamp(0.0, 1.0);
            inner.time = (clamped * inner.length as f64) as VlcTick;
        }
    }

    pub fn get_rate(&self) -> f32 {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.rate
    }

    pub fn set_rate(&self, rate: f32) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.rate = rate;
    }
}

/// Convert a local filesystem path to a `file://` (or custom scheme) URI (`vlc_path2uri`).
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> String {
    let scheme = scheme.unwrap_or("file");

    // Windows UNC path: \\server\share\... -> file://server/share/...
    if let Some(unc) = path.strip_prefix("\\\\") {
        let normalized = unc.replace('\\', "/");
        return format!("{scheme}://{}", percent_encode_uri_path(&normalized, false));
    }

    // Windows drive path: C:\... or C:/... -> file:///C:/...
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let normalized = path.replace('\\', "/");
        return format!("{scheme}:///{}", percent_encode_uri_path(&normalized, true));
    }

    // POSIX absolute path
    if path.starts_with('/') {
        return format!("{scheme}://{}", percent_encode_uri_path(path, false));
    }

    // Relative path: resolve against current directory when available.
    let resolved = match std::env::current_dir() {
        Ok(cwd) => cwd.join(path).to_string_lossy().into_owned(),
        Err(_) => format!("/{path}"),
    };
    let normalized = resolved.replace('\\', "/");
    let has_drive = normalized.as_bytes().len() >= 2
        && normalized.as_bytes()[0].is_ascii_alphabetic()
        && normalized.as_bytes()[1] == b':';
    if normalized.starts_with('/') {
        format!("{scheme}://{}", percent_encode_uri_path(&normalized, has_drive))
    } else {
        format!("{scheme}:///{}", percent_encode_uri_path(&normalized, has_drive))
    }
}

fn percent_encode_uri_path(input: &str, allow_drive_colon: bool) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, &b) in input.as_bytes().iter().enumerate() {
        let is_unreserved = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/')
            || (allow_drive_colon && idx == 1 && b == b':');
        if is_unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0f;
            let lo = b & 0x0f;
            out.push(hex_digit(hi));
            out.push(hex_digit(lo));
        }
    }
    out
}

const fn hex_digit(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'A' + (nibble - 10)) as char,
    }
}

/// Strongly-typed VLM control query (`enum vlm_query_e`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlmQuery {
    GetMedias,
    ClearMedias,
    AddMedia(VlmMedia),
    DelMedia(i64),
    ChangeMedia(VlmMedia),
    GetMedia(i64),
    GetMediaId(String),
    GetMediaInstances(i64),
    ClearMediaInstances(i64),
    StartMediaBroadcastInstance {
        id: i64,
        instance_name: Option<String>,
        input_index: usize,
    },
    StopMediaInstance {
        id: i64,
        instance_name: Option<String>,
    },
    PauseMediaInstance {
        id: i64,
        instance_name: Option<String>,
    },
    GetMediaInstanceTime {
        id: i64,
        instance_name: Option<String>,
    },
    SetMediaInstanceTime {
        id: i64,
        instance_name: Option<String>,
        time_us: i64,
    },
    GetMediaInstancePosition {
        id: i64,
        instance_name: Option<String>,
    },
    SetMediaInstancePosition {
        id: i64,
        instance_name: Option<String>,
        position: f64,
    },
}

impl VlmQuery {
    /// Return the corresponding `VLM_*` numeric query code.
    pub const fn code(&self) -> i32 {
        match self {
            Self::GetMedias => VLM_GET_MEDIAS,
            Self::ClearMedias => VLM_CLEAR_MEDIAS,
            Self::AddMedia(_) => VLM_ADD_MEDIA,
            Self::DelMedia(_) => VLM_DEL_MEDIA,
            Self::ChangeMedia(_) => VLM_CHANGE_MEDIA,
            Self::GetMedia(_) => VLM_GET_MEDIA,
            Self::GetMediaId(_) => VLM_GET_MEDIA_ID,
            Self::GetMediaInstances(_) => VLM_GET_MEDIA_INSTANCES,
            Self::ClearMediaInstances(_) => VLM_CLEAR_MEDIA_INSTANCES,
            Self::StartMediaBroadcastInstance { .. } => VLM_START_MEDIA_BROADCAST_INSTANCE,
            Self::StopMediaInstance { .. } => VLM_STOP_MEDIA_INSTANCE,
            Self::PauseMediaInstance { .. } => VLM_PAUSE_MEDIA_INSTANCE,
            Self::GetMediaInstanceTime { .. } => VLM_GET_MEDIA_INSTANCE_TIME,
            Self::SetMediaInstanceTime { .. } => VLM_SET_MEDIA_INSTANCE_TIME,
            Self::GetMediaInstancePosition { .. } => VLM_GET_MEDIA_INSTANCE_POSITION,
            Self::SetMediaInstancePosition { .. } => VLM_SET_MEDIA_INSTANCE_POSITION,
        }
    }
}

/// Typed reply returned by [`Vlm::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlmControlResult {
    Ok,
    Id(i64),
    Media(VlmMedia),
    Medias(Vec<VlmMedia>),
    Instances(Vec<VlmMediaInstance>),
    TimeUs(i64),
    Position(f64),
}

struct ManageWakeupState {
    input_state_changed: bool,
    exiting: bool,
}

struct ManageSignal {
    lock_manage: Mutex<ManageWakeupState>,
    wait_manage: Condvar,
}

impl ManageSignal {
    fn new() -> Self {
        Self {
            lock_manage: Mutex::new(ManageWakeupState {
                input_state_changed: false,
                exiting: false,
            }),
            wait_manage: Condvar::new(),
        }
    }

    fn notify_state_changed(&self) {
        let mut st = self.lock_manage.lock().unwrap_or_else(|e| e.into_inner());
        st.input_state_changed = true;
        self.wait_manage.notify_one();
    }

    fn signal_exit(&self) {
        let mut st = self.lock_manage.lock().unwrap_or_else(|e| e.into_inner());
        st.exiting = true;
        self.wait_manage.notify_all();
    }
}

type EventSubscriber = Box<dyn FnMut(&VlmEvent) + Send>;

struct EventBus {
    next_id: u64,
    subscribers: Vec<(u64, EventSubscriber)>,
    history: Vec<VlmEvent>,
}

impl EventBus {
    fn new() -> Self {
        Self {
            next_id: 1,
            subscribers: Vec::new(),
            history: Vec::new(),
        }
    }

    fn emit(&mut self, event: VlmEvent) {
        for (_, cb) in &mut self.subscribers {
            cb(&event);
        }
        self.history.push(event);
    }
}

/// Internal runtime state for a single media instance (`vlm_media_instance_sys_t`).
struct VlmMediaInstanceSys {
    name: Option<String>,
    index: usize,
    item: VlcInputItem,
    player: Arc<VlmPlayer>,
    listener_id: u64,
    finished: Arc<AtomicBool>,
}

/// Internal runtime state for a media entry (`vlm_media_sys_t`).
struct VlmMediaSys {
    cfg: VlmMedia,
    shared_name: Arc<Mutex<String>>,
    instances: Vec<VlmMediaInstanceSys>,
}

struct VlmStateInner {
    next_id: i64,
    medias: Vec<VlmMediaSys>,
    events: Arc<Mutex<EventBus>>,
    manage: Arc<ManageSignal>,
}

impl VlmStateInner {
    fn send_event_media_added(&self, id: i64, name: &str) {
        self.emit_event(VlmEvent {
            event_type: VlmEventType::MediaAdded,
            id,
            name: name.to_owned(),
            instance_name: None,
            input_state: VlmState::Init,
        });
    }

    fn send_event_media_removed(&self, id: i64, name: &str) {
        self.emit_event(VlmEvent {
            event_type: VlmEventType::MediaRemoved,
            id,
            name: name.to_owned(),
            instance_name: None,
            input_state: VlmState::Init,
        });
    }

    fn send_event_media_changed(&self, id: i64, name: &str) {
        self.emit_event(VlmEvent {
            event_type: VlmEventType::MediaChanged,
            id,
            name: name.to_owned(),
            instance_name: None,
            input_state: VlmState::Init,
        });
    }

    fn send_event_media_instance_started(&self, id: i64, name: &str) {
        self.emit_event(VlmEvent {
            event_type: VlmEventType::MediaInstanceStarted,
            id,
            name: name.to_owned(),
            instance_name: None,
            input_state: VlmState::Init,
        });
    }

    fn send_event_media_instance_stopped(&self, id: i64, name: &str) {
        self.emit_event(VlmEvent {
            event_type: VlmEventType::MediaInstanceStopped,
            id,
            name: name.to_owned(),
            instance_name: None,
            input_state: VlmState::Init,
        });
    }

    fn emit_event(&self, event: VlmEvent) {
        let mut bus = self.events.lock().unwrap_or_else(|e| e.into_inner());
        bus.emit(event);
    }

    fn media_index_by_id(&self, id: i64) -> Option<usize> {
        self.medias.iter().position(|m| m.cfg.id == id)
    }

    fn media_index_by_name(&self, name: &str) -> Option<usize> {
        self.medias.iter().position(|m| m.cfg.name == name)
    }

    /// `vlm_MediaDescriptionCheck`
    fn media_description_check(&self, cfg: &VlmMedia) -> VlcResult<()> {
        if cfg.name.is_empty() || cfg.name == "all" || cfg.name == "media" {
            return Err(VlcError::InvalidArg(format!(
                "invalid media name: {:?}",
                cfg.name
            )));
        }

        for media in &self.medias {
            if media.cfg.id == cfg.id {
                continue;
            }
            if media.cfg.name == cfg.name {
                return Err(VlcError::Generic(format!(
                    "duplicate media name: {}",
                    cfg.name
                )));
            }
        }
        Ok(())
    }

    /// `vlm_OnMediaUpdate`
    fn on_media_update(&self, id: i64, name: &str) -> VlcResult<()> {
        self.send_event_media_changed(id, name);
        Ok(())
    }

    /// `vlm_ControlMediaChange`
    fn control_media_change(&mut self, cfg: &VlmMedia) -> VlcResult<()> {
        let idx = self
            .media_index_by_id(cfg.id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {}", cfg.id)))?;
        self.media_description_check(cfg)?;

        let media = &mut self.medias[idx];
        media.cfg.clean();
        media.cfg.copy_from(cfg);
        {
            let mut shared_name = media.shared_name.lock().unwrap_or_else(|e| e.into_inner());
            *shared_name = cfg.name.clone();
        }
        let id = media.cfg.id;
        let name = media.cfg.name.clone();
        self.on_media_update(id, &name)
    }

    /// `vlm_ControlMediaAdd`
    fn control_media_add(&mut self, cfg: &VlmMedia) -> VlcResult<i64> {
        self.media_description_check(cfg)?;
        if self.media_index_by_name(&cfg.name).is_some() {
            return Err(VlcError::Generic("invalid media description".to_owned()));
        }

        let mut assigned = cfg.duplicate();
        assigned.id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);

        let id = assigned.id;
        let name = assigned.name.clone();
        let shared_name = Arc::new(Mutex::new(name.clone()));

        self.medias.push(VlmMediaSys {
            cfg: assigned,
            shared_name,
            instances: Vec::new(),
        });

        self.send_event_media_added(id, &name);
        self.on_media_update(id, &name)?;
        Ok(id)
    }

    /// `vlm_ControlMediaDel`
    fn control_media_del(&mut self, id: i64) -> VlcResult<()> {
        let idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;

        loop {
            let next_instance_name = self.medias[idx]
                .instances
                .first()
                .map(|inst| inst.name.clone());
            match next_instance_name {
                Some(inst_name) => {
                    self.control_media_instance_stop(id, inst_name.as_deref())?;
                }
                None => break,
            }
        }

        let media_name = self.medias[idx].cfg.name.clone();
        self.send_event_media_removed(id, &media_name);
        self.medias[idx].cfg.clean();
        self.medias.remove(idx);
        Ok(())
    }

    /// `vlm_ControlMediaGets`
    fn control_media_gets(&self) -> Vec<VlmMedia> {
        self.medias.iter().map(|m| m.cfg.duplicate()).collect()
    }

    /// `vlm_ControlMediaClear`
    fn control_media_clear(&mut self) -> VlcResult<()> {
        while let Some(first) = self.medias.first() {
            let id = first.cfg.id;
            self.control_media_del(id)?;
        }
        Ok(())
    }

    /// `vlm_ControlMediaGet`
    fn control_media_get(&self, id: i64) -> VlcResult<VlmMedia> {
        let idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        Ok(self.medias[idx].cfg.duplicate())
    }

    /// `vlm_ControlMediaGetId`
    fn control_media_get_id(&self, name: &str) -> VlcResult<i64> {
        let idx = self
            .media_index_by_name(name)
            .ok_or_else(|| VlcError::NotFound(format!("media {name:?}")))?;
        Ok(self.medias[idx].cfg.id)
    }

    fn find_instance_index(media: &VlmMediaSys, instance_name: Option<&str>) -> Option<usize> {
        media
            .instances
            .iter()
            .position(|inst| inst.name.as_deref() == instance_name)
    }

    /// `vlm_MediaInstanceNew`
    fn media_instance_new(
        media_id: i64,
        shared_name: Arc<Mutex<String>>,
        events: Arc<Mutex<EventBus>>,
        manage: Arc<ManageSignal>,
        instance_name: Option<&str>,
    ) -> VlmMediaInstanceSys {
        let player = VlmPlayer::new();
        let finished = Arc::new(AtomicBool::new(false));
        let owned_inst_name = instance_name.map(str::to_owned);

        let cb_inst_name = owned_inst_name.clone();
        let cb_finished = Arc::clone(&finished);
        let cb_events = Arc::clone(&events);
        let cb_manage = Arc::clone(&manage);
        let listener_id = player.add_listener(Arc::new(move |new_state, has_error| {
            player_on_state_changed(
                media_id,
                &shared_name,
                cb_inst_name.as_deref(),
                &cb_finished,
                &cb_events,
                &cb_manage,
                new_state,
                has_error,
            );
        }));

        VlmMediaInstanceSys {
            name: owned_inst_name,
            index: 0,
            item: VlcInputItem::default(),
            player,
            listener_id,
            finished,
        }
    }

    /// `vlm_MediaInstanceDelete`
    fn media_instance_delete(
        &mut self,
        media_idx: usize,
        inst_idx: usize,
        id: i64,
    ) {
        let inst = self.medias[media_idx].instances.remove(inst_idx);
        let media_name = self.medias[media_idx].cfg.name.clone();

        inst.player.remove_listener(inst.listener_id);
        let had_media = inst.player.has_current_media();
        inst.player.stop();

        if had_media {
            self.send_event_media_instance_stopped(id, &media_name);
        }
    }

    /// `vlm_ControlMediaInstanceStart`
    fn control_media_instance_start(
        &mut self,
        id: i64,
        instance_name: Option<&str>,
        input_index: usize,
    ) -> VlcResult<()> {
        let media_idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;

        if !self.medias[media_idx].cfg.enabled || self.medias[media_idx].cfg.inputs.is_empty() {
            return Err(VlcError::Generic("media disabled or has no inputs".to_owned()));
        }
        if input_index >= self.medias[media_idx].cfg.inputs.len() {
            return Err(VlcError::InvalidArg(format!(
                "input index {input_index} out of bounds"
            )));
        }

        let inst_idx = match Self::find_instance_index(&self.medias[media_idx], instance_name) {
            Some(i) => i,
            None => {
                let shared_name = Arc::clone(&self.medias[media_idx].shared_name);
                let mut new_inst = Self::media_instance_new(
                    id,
                    shared_name,
                    Arc::clone(&self.events),
                    Arc::clone(&self.manage),
                    instance_name,
                );
                if let Some(output) = self.medias[media_idx].cfg.output.as_deref() {
                    new_inst
                        .item
                        .add_option(format!("sout={output}"), VLC_INPUT_OPTION_TRUSTED);
                }
                for opt in &self.medias[media_idx].cfg.options {
                    new_inst.item.add_option(opt.clone(), VLC_INPUT_OPTION_TRUSTED);
                }
                self.medias[media_idx].instances.push(new_inst);
                self.medias[media_idx].instances.len() - 1
            }
        };

        let player = Arc::clone(&self.medias[media_idx].instances[inst_idx].player);
        let media_name = self.medias[media_idx].cfg.name.clone();

        if player.has_current_media() {
            if self.medias[media_idx].instances[inst_idx].index == input_index {
                if player.is_paused() {
                    player.resume();
                }
                return Ok(());
            }
            player.stop();
            self.send_event_media_instance_stopped(id, &media_name);
        }

        let input_src = self.medias[media_idx].cfg.inputs[input_index].clone();
        let uri = if input_src.contains("://") {
            input_src
        } else {
            vlc_path2uri(&input_src, None)
        };

        let item = {
            let inst = &mut self.medias[media_idx].instances[inst_idx];
            inst.index = input_index;
            inst.item.set_uri(uri);
            inst.finished.store(false, Ordering::Release);
            inst.item.clone()
        };

        player.set_current_media(item);
        player.start();

        self.send_event_media_instance_started(id, &media_name);
        Ok(())
    }

    /// `vlm_ControlMediaInstanceStop`
    fn control_media_instance_stop(
        &mut self,
        id: i64,
        instance_name: Option<&str>,
    ) -> VlcResult<()> {
        let media_idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        let inst_idx = Self::find_instance_index(&self.medias[media_idx], instance_name)
            .ok_or_else(|| VlcError::NotFound("media instance".to_owned()))?;
        self.media_instance_delete(media_idx, inst_idx, id);
        Ok(())
    }

    /// `vlm_ControlMediaInstancePause`
    fn control_media_instance_pause(
        &mut self,
        id: i64,
        instance_name: Option<&str>,
    ) -> VlcResult<()> {
        let media_idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        let inst_idx = Self::find_instance_index(&self.medias[media_idx], instance_name)
            .ok_or_else(|| VlcError::NotFound("media instance".to_owned()))?;
        self.medias[media_idx].instances[inst_idx].player.toggle_pause();
        Ok(())
    }

    /// `vlm_ControlMediaInstanceGetTimePosition`
    fn control_media_instance_get_time_position(
        &self,
        id: i64,
        instance_name: Option<&str>,
    ) -> VlcResult<(i64, f64)> {
        let media_idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        let inst_idx = Self::find_instance_index(&self.medias[media_idx], instance_name)
            .ok_or_else(|| VlcError::NotFound("media instance".to_owned()))?;
        let player = &self.medias[media_idx].instances[inst_idx].player;
        let time_us = us_from_vlc_tick(player.get_time());
        let pos = player.get_position();
        Ok((time_us, pos))
    }

    /// `vlm_ControlMediaInstanceSetTimePosition`
    fn control_media_instance_set_time_position(
        &self,
        id: i64,
        instance_name: Option<&str>,
        time_us: i64,
        position: f64,
    ) -> VlcResult<()> {
        let media_idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        let inst_idx = Self::find_instance_index(&self.medias[media_idx], instance_name)
            .ok_or_else(|| VlcError::NotFound("media instance".to_owned()))?;
        let player = &self.medias[media_idx].instances[inst_idx].player;
        if time_us >= 0 {
            player.set_time(vlc_tick_from_us(time_us));
        } else if (0.0..=100.0).contains(&position) {
            player.set_position(position);
        }
        Ok(())
    }

    /// `vlm_ControlMediaInstanceGets`
    fn control_media_instance_gets(&self, id: i64) -> VlcResult<Vec<VlmMediaInstance>> {
        let media_idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        let media = &self.medias[media_idx];
        let mut out = Vec::with_capacity(media.instances.len());
        for inst in &media.instances {
            out.push(VlmMediaInstance {
                name: inst.name.clone(),
                time_us: us_from_vlc_tick(inst.player.get_time()),
                length_us: us_from_vlc_tick(inst.player.get_length()),
                position: inst.player.get_position(),
                paused: inst.player.is_paused(),
                rate: inst.player.get_rate(),
            });
        }
        Ok(out)
    }

    /// `vlm_ControlMediaInstanceClear`
    fn control_media_instance_clear(&mut self, id: i64) -> VlcResult<()> {
        let media_idx = self
            .media_index_by_id(id)
            .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
        while let Some(first) = self.medias[media_idx].instances.first() {
            let inst_name = first.name.clone();
            self.control_media_instance_stop(id, inst_name.as_deref())?;
        }
        Ok(())
    }

    /// `vlm_vaControlInternal` / `vlm_ControlInternal`
    fn control_internal(&mut self, query: VlmQuery) -> VlcResult<VlmControlResult> {
        match query {
            VlmQuery::GetMedias => Ok(VlmControlResult::Medias(self.control_media_gets())),
            VlmQuery::ClearMedias => {
                self.control_media_clear()?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::ChangeMedia(cfg) => {
                self.control_media_change(&cfg)?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::AddMedia(cfg) => {
                let id = self.control_media_add(&cfg)?;
                Ok(VlmControlResult::Id(id))
            }
            VlmQuery::DelMedia(id) => {
                self.control_media_del(id)?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::GetMedia(id) => Ok(VlmControlResult::Media(self.control_media_get(id)?)),
            VlmQuery::GetMediaId(name) => Ok(VlmControlResult::Id(self.control_media_get_id(&name)?)),
            VlmQuery::GetMediaInstances(id) => Ok(VlmControlResult::Instances(
                self.control_media_instance_gets(id)?,
            )),
            VlmQuery::ClearMediaInstances(id) => {
                self.control_media_instance_clear(id)?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::StartMediaBroadcastInstance {
                id,
                instance_name,
                input_index,
            } => {
                self.control_media_instance_start(id, instance_name.as_deref(), input_index)?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::StopMediaInstance { id, instance_name } => {
                self.control_media_instance_stop(id, instance_name.as_deref())?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::PauseMediaInstance { id, instance_name } => {
                self.control_media_instance_pause(id, instance_name.as_deref())?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::GetMediaInstanceTime { id, instance_name } => {
                let (time_us, _) =
                    self.control_media_instance_get_time_position(id, instance_name.as_deref())?;
                Ok(VlmControlResult::TimeUs(time_us))
            }
            VlmQuery::GetMediaInstancePosition { id, instance_name } => {
                let (_, pos) =
                    self.control_media_instance_get_time_position(id, instance_name.as_deref())?;
                Ok(VlmControlResult::Position(pos))
            }
            VlmQuery::SetMediaInstanceTime {
                id,
                instance_name,
                time_us,
            } => {
                self.control_media_instance_set_time_position(
                    id,
                    instance_name.as_deref(),
                    time_us,
                    -1.0,
                )?;
                Ok(VlmControlResult::Ok)
            }
            VlmQuery::SetMediaInstancePosition {
                id,
                instance_name,
                position,
            } => {
                self.control_media_instance_set_time_position(
                    id,
                    instance_name.as_deref(),
                    -1,
                    position,
                )?;
                Ok(VlmControlResult::Ok)
            }
        }
    }

    /// One pass of the `Manage()` loop across all media instances.
    fn manage_step(&mut self) {
        let mut i = 0;
        while i < self.medias.len() {
            let mut j = 0;
            while j < self.medias[i].instances.len() {
                if self.medias[i].instances[j].finished.load(Ordering::Acquire) {
                    let media_id = self.medias[i].cfg.id;
                    let inst_name = self.medias[i].instances[j].name.clone();
                    let loop_enabled = self.medias[i].cfg.broadcast.loop_enabled;
                    let input_count = self.medias[i].cfg.inputs.len();
                    let mut next_input_index = self.medias[i].instances[j].index + 1;

                    if loop_enabled && next_input_index >= input_count {
                        next_input_index = 0;
                    }

                    if next_input_index >= input_count {
                        let _ = self.control_internal(VlmQuery::StopMediaInstance {
                            id: media_id,
                            instance_name: inst_name,
                        });
                    } else {
                        let _ = self.control_internal(VlmQuery::StartMediaBroadcastInstance {
                            id: media_id,
                            instance_name: inst_name,
                            input_index: next_input_index,
                        });
                    }
                    j = 0;
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
    }
}

/// Callback matching `player_on_state_changed` in `src/input/vlm.c`.
#[allow(clippy::too_many_arguments)]
fn player_on_state_changed(
    media_id: i64,
    shared_name: &Mutex<String>,
    instance_name: Option<&str>,
    finished: &AtomicBool,
    events: &Mutex<EventBus>,
    manage: &ManageSignal,
    new_state: VlcPlayerState,
    has_error: bool,
) {
    let vlm_state = match new_state {
        VlcPlayerState::Stopped => {
            if has_error {
                VlmState::Error
            } else {
                VlmState::Init
            }
        }
        VlcPlayerState::Started => VlmState::Opening,
        VlcPlayerState::Playing => VlmState::Playing,
        VlcPlayerState::Paused => VlmState::Pause,
        VlcPlayerState::Stopping => {
            finished.store(true, Ordering::Release);
            if has_error {
                VlmState::Error
            } else {
                VlmState::End
            }
        }
    };

    let media_name = shared_name
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    {
        let mut bus = events.lock().unwrap_or_else(|e| e.into_inner());
        bus.emit(VlmEvent {
            event_type: VlmEventType::MediaInstanceState,
            id: media_id,
            name: media_name,
            instance_name: instance_name.map(str::to_owned),
            input_state: vlm_state,
        });
    }

    manage.notify_state_changed();
}

/// Reference-counted host container mirroring `libvlc_priv(libvlc)->p_vlm` + `vlm_mutex`.
pub struct VlmHost {
    state: Mutex<Option<Arc<Vlm>>>,
}

impl Default for VlmHost {
    fn default() -> Self {
        Self::new()
    }
}

impl VlmHost {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(None),
        }
    }

    /// Return the currently attached VLM instance, if any.
    pub fn current(&self) -> Option<Arc<Vlm>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Main VideoLAN Manager (`vlm_t`).
pub struct Vlm {
    lock: Mutex<VlmStateInner>,
    manage: Arc<ManageSignal>,
    events: Arc<Mutex<EventBus>>,
    thread: Mutex<Option<JoinHandle<()>>>,
    users: AtomicU64,
}

impl Vlm {
    /// Create a standalone `Vlm` daemon (`vlm_New(libvlc, psz_vlmconf)`).
    pub fn new(vlm_conf: Option<&str>) -> VlcResult<Arc<Self>> {
        let manage = Arc::new(ManageSignal::new());
        let events = Arc::new(Mutex::new(EventBus::new()));

        let vlm = Arc::new(Self {
            lock: Mutex::new(VlmStateInner {
                next_id: 1,
                medias: Vec::new(),
                events: Arc::clone(&events),
                manage: Arc::clone(&manage),
            }),
            manage,
            events,
            thread: Mutex::new(None),
            users: AtomicU64::new(1),
        });

        let weak = Arc::downgrade(&vlm);
        let handle = thread::Builder::new()
            .name("vlc-vlm".to_owned())
            .spawn(move || manage_thread(weak))
            .map_err(|e| VlcError::Generic(format!("failed to spawn vlc-vlm thread: {e}")))?;

        *vlm.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);

        if let Some(conf_path) = vlm_conf {
            let cmd = format!("load {conf_path}");
            let _ = vlm.execute_command(&cmd);
        }

        Ok(vlm)
    }

    /// Acquire or share the `Vlm` singleton attached to `host` (`vlm_New`).
    pub fn acquire(host: &VlmHost, vlm_conf: Option<&str>) -> VlcResult<Arc<Self>> {
        let existing = {
            let mut guard = host.state.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(vlm) = guard.as_ref() {
                let prev = vlm.users.load(Ordering::Acquire);
                if prev >= u32::MAX as u64 {
                    return Err(VlcError::Generic("VLM user count overflow".to_owned()));
                }
                vlm.users.fetch_add(1, Ordering::AcqRel);
                return Ok(Arc::clone(vlm));
            }
            let created = Self::new(None)?;
            *guard = Some(Arc::clone(&created));
            created
        };

        if let Some(conf_path) = vlm_conf {
            let cmd = format!("load {conf_path}");
            let _ = existing.execute_command(&cmd);
        }

        Ok(existing)
    }

    /// Release a reference acquired from `VlmHost` (`vlm_Delete`).
    pub fn release(vlm: &Arc<Self>, host: Option<&VlmHost>) {
        let should_destroy = if let Some(h) = host {
            let mut host_guard = h.state.lock().unwrap_or_else(|e| e.into_inner());
            let prev = vlm
                .users
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |cur| cur.checked_sub(1));
            if matches!(prev, Ok(1)) {
                *host_guard = None;
                true
            } else {
                false
            }
        } else {
            let prev = vlm
                .users
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |cur| cur.checked_sub(1));
            matches!(prev, Ok(1))
        };

        if should_destroy {
            vlm.shutdown();
        }
    }

    /// Return current `users` reference count.
    pub fn user_count(&self) -> u64 {
        self.users.load(Ordering::Acquire)
    }

    /// Clear all medias, stop the `Manage` thread, and join it.
    pub fn shutdown(&self) {
        {
            let mut inner = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            let _ = inner.control_internal(VlmQuery::ClearMedias);
            self.manage.signal_exit();
        }
        let handle = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(h) = handle {
            let _ = h.join();
        }
    }

    /// Execute a VLM control query under `vlm->lock` (`vlm_Control`).
    pub fn control(&self, query: VlmQuery) -> VlcResult<VlmControlResult> {
        let mut inner = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        inner.control_internal(query)
    }

    /// Execute a VLM shell command under `vlm->lock` (`vlm_ExecuteCommand`).
    pub fn execute_command(&self, command: &str) -> Result<VlmMessage, (VlcError, VlmMessage)> {
        let mut inner = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        execute_command_inner(&mut inner, command)
    }

    /// Subscribe to VLM events (`intf-event`). Returns subscriber ID.
    pub fn add_event_listener(&self, cb: EventSubscriber) -> u64 {
        let mut bus = self.events.lock().unwrap_or_else(|e| e.into_inner());
        let id = bus.next_id;
        bus.next_id = bus.next_id.saturating_add(1);
        bus.subscribers.push((id, cb));
        id
    }

    /// Unsubscribe from VLM events.
    pub fn remove_event_listener(&self, subscriber_id: u64) {
        let mut bus = self.events.lock().unwrap_or_else(|e| e.into_inner());
        bus.subscribers.retain(|(id, _)| *id != subscriber_id);
    }

    /// Snapshot all recorded VLM events.
    pub fn events(&self) -> Vec<VlmEvent> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .history
            .clone()
    }

    /// Access the underlying `VlmPlayer` for a media instance (useful for state updates/testing).
    pub fn media_instance_player(
        &self,
        media_id: i64,
        instance_name: Option<&str>,
    ) -> Option<Arc<VlmPlayer>> {
        let inner = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let media = inner.medias.iter().find(|m| m.cfg.id == media_id)?;
        let inst = media
            .instances
            .iter()
            .find(|inst| inst.name.as_deref() == instance_name)?;
        Some(Arc::clone(&inst.player))
    }

    /// Synchronously run one `Manage()` pass (useful for deterministic verification).
    pub fn manage_once(&self) {
        let mut inner = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        inner.manage_step();
    }
}

impl Drop for Vlm {
    fn drop(&mut self) {
        self.manage.signal_exit();
        if let Some(handle) = self.thread.get_mut().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = handle.join();
        }
    }
}

/// Top-level `vlm_New` function mirroring `src/input/vlm.c`.
pub fn vlm_new(host: Option<&VlmHost>, vlm_conf: Option<&str>) -> VlcResult<Arc<Vlm>> {
    match host {
        Some(h) => Vlm::acquire(h, vlm_conf),
        None => Vlm::new(vlm_conf),
    }
}

/// Top-level `vlm_Delete` function mirroring `src/input/vlm.c`.
pub fn vlm_delete(vlm: &Arc<Vlm>, host: Option<&VlmHost>) {
    Vlm::release(vlm, host);
}

/// Top-level `vlm_ExecuteCommand` function mirroring `src/input/vlm.c`.
pub fn vlm_execute_command(
    vlm: &Vlm,
    command: &str,
) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    vlm.execute_command(command)
}

/// Top-level `vlm_Control` function mirroring `src/input/vlm.c`.
pub fn vlm_control(vlm: &Vlm, query: VlmQuery) -> VlcResult<VlmControlResult> {
    vlm.control(query)
}

/// Background `Manage()` thread loop (`src/input/vlm.c`).
fn manage_thread(weak_vlm: Weak<Vlm>) {
    loop {
        let Some(vlm) = weak_vlm.upgrade() else {
            break;
        };

        {
            let mut inner = vlm.lock.lock().unwrap_or_else(|e| e.into_inner());
            inner.manage_step();
        }

        let manage = Arc::clone(&vlm.manage);
        // Drop strong Arc before sleeping so `Vlm::drop` can run if external refs vanish.
        drop(vlm);

        let mut st = manage.lock_manage.lock().unwrap_or_else(|e| e.into_inner());
        let mut exiting = st.exiting;
        while !st.input_state_changed && !exiting {
            st = manage
                .wait_manage
                .wait(st)
                .unwrap_or_else(|e| e.into_inner());
            exiting = st.exiting;
        }
        st.input_state_changed = false;
        if exiting {
            break;
        }
    }
}

/// Built-in VLM command dispatcher (`ExecuteCommand`) supporting `load`, `new`,
/// `setup`, `del`, `control`, `show`, and `help`.
fn execute_command_inner(
    inner: &mut VlmStateInner,
    command: &str,
) -> Result<VlmMessage, (VlcError, VlmMessage)> {
    let tokens = tokenize_command(command);
    let Some(cmd) = tokens.first().map(String::as_str) else {
        return Ok(VlmMessage::simple_new(""));
    };

    match cmd {
        "help" => {
            let mut msg = VlmMessage::simple_new("help");
            msg.add(VlmMessage::simple_new(
                "Commands: new, setup, del, control, show, load, help",
            ));
            Ok(msg)
        }
        "load" => {
            let Some(path) = tokens.get(1) else {
                let err = VlcError::InvalidArg("load requires a file path".to_owned());
                let msg = VlmMessage::new("load", err.to_string());
                return Err((err, msg));
            };
            let contents = std::fs::read_to_string(path).map_err(|e| {
                let err = VlcError::Io(format!("unable to load {path}: {e}"));
                let msg = VlmMessage::new("load", err.to_string());
                (err, msg)
            })?;
            for line in contents.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                execute_command_inner(inner, trimmed)?;
            }
            Ok(VlmMessage::simple_new("load"))
        }
        "new" => {
            if tokens.len() < 3 {
                let err = VlcError::InvalidArg("new <name> broadcast [options...]".to_owned());
                return Err((err.clone(), VlmMessage::new("new", err.to_string())));
            }
            let name = tokens[1].as_str();
            if tokens[2] != "broadcast" {
                let err = VlcError::Unsupported(format!("unsupported media type: {}", tokens[2]));
                return Err((err.clone(), VlmMessage::new("new", err.to_string())));
            }
            let mut media = VlmMedia::new(name);
            apply_media_tokens(&mut media, &tokens[3..]).map_err(|e| {
                let msg = VlmMessage::new("new", e.to_string());
                (e, msg)
            })?;
            inner.control_media_add(&media).map_err(|e| {
                let msg = VlmMessage::new("new", e.to_string());
                (e, msg)
            })?;
            Ok(VlmMessage::simple_new("new"))
        }
        "setup" => {
            if tokens.len() < 3 {
                let err = VlcError::InvalidArg("setup <name> <property...>".to_owned());
                return Err((err.clone(), VlmMessage::new("setup", err.to_string())));
            }
            let name = &tokens[1];
            let id = inner.control_media_get_id(name).map_err(|e| {
                let msg = VlmMessage::new("setup", e.to_string());
                (e, msg)
            })?;
            let mut media = inner.control_media_get(id).map_err(|e| {
                let msg = VlmMessage::new("setup", e.to_string());
                (e, msg)
            })?;
            apply_media_tokens(&mut media, &tokens[2..]).map_err(|e| {
                let msg = VlmMessage::new("setup", e.to_string());
                (e, msg)
            })?;
            inner.control_media_change(&media).map_err(|e| {
                let msg = VlmMessage::new("setup", e.to_string());
                (e, msg)
            })?;
            Ok(VlmMessage::simple_new("setup"))
        }
        "del" => {
            let Some(target) = tokens.get(1) else {
                let err = VlcError::InvalidArg("del <name|all|media>".to_owned());
                return Err((err.clone(), VlmMessage::new("del", err.to_string())));
            };
            if target == "all" || target == "media" {
                inner.control_media_clear().map_err(|e| {
                    let msg = VlmMessage::new("del", e.to_string());
                    (e, msg)
                })?;
            } else {
                let id = inner.control_media_get_id(target).map_err(|e| {
                    let msg = VlmMessage::new("del", e.to_string());
                    (e, msg)
                })?;
                inner.control_media_del(id).map_err(|e| {
                    let msg = VlmMessage::new("del", e.to_string());
                    (e, msg)
                })?;
            }
            Ok(VlmMessage::simple_new("del"))
        }
        "control" => {
            if tokens.len() < 3 {
                let err = VlcError::InvalidArg("control <name> [instance] <cmd>".to_owned());
                return Err((err.clone(), VlmMessage::new("control", err.to_string())));
            }
            let name = &tokens[1];
            let id = inner.control_media_get_id(name).map_err(|e| {
                let msg = VlmMessage::new("control", e.to_string());
                (e, msg)
            })?;
            let (inst_name, action_idx) = match tokens[2].as_str() {
                "play" | "stop" | "pause" | "seek" => (None, 2usize),
                inst => {
                    if tokens.len() < 4 {
                        let err = VlcError::InvalidArg("missing control action".to_owned());
                        return Err((err.clone(), VlmMessage::new("control", err.to_string())));
                    }
                    (Some(inst), 3usize)
                }
            };
            let res = match tokens[action_idx].as_str() {
                "play" => {
                    let input_idx = tokens
                        .get(action_idx + 1)
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(0);
                    inner.control_media_instance_start(id, inst_name, input_idx)
                }
                "stop" => inner.control_media_instance_stop(id, inst_name),
                "pause" => inner.control_media_instance_pause(id, inst_name),
                "seek" => {
                    let arg = tokens
                        .get(action_idx + 1)
                        .ok_or_else(|| VlcError::InvalidArg("seek requires value".to_owned()))
                        .map_err(|e| {
                            let msg = VlmMessage::new("control", e.to_string());
                            (e, msg)
                        })?;
                    if let Some(pct_str) = arg.strip_suffix('%') {
                        let pct = pct_str.parse::<f64>().map_err(|_| {
                            let err = VlcError::InvalidArg(format!("invalid seek percentage: {arg}"));
                            (err.clone(), VlmMessage::new("control", err.to_string()))
                        })?;
                        inner.control_media_instance_set_time_position(id, inst_name, -1, pct / 100.0)
                    } else {
                        let ms = arg.parse::<i64>().map_err(|_| {
                            let err = VlcError::InvalidArg(format!("invalid seek time: {arg}"));
                            (err.clone(), VlmMessage::new("control", err.to_string()))
                        })?;
                        inner.control_media_instance_set_time_position(
                            id,
                            inst_name,
                            ms.saturating_mul(1_000),
                            -1.0,
                        )
                    }
                }
                other => Err(VlcError::InvalidArg(format!("unknown control command: {other}"))),
            };
            res.map_err(|e| {
                let msg = VlmMessage::new("control", e.to_string());
                (e, msg)
            })?;
            Ok(VlmMessage::simple_new("control"))
        }
        "show" => {
            let mut root = VlmMessage::simple_new("show");
            let mut media_node = VlmMessage::simple_new("media");
            if let Some(target) = tokens.get(1).filter(|s| s.as_str() != "media") {
                let id = inner.control_media_get_id(target).map_err(|e| {
                    let msg = VlmMessage::new("show", e.to_string());
                    (e, msg)
                })?;
                let media = inner.control_media_get(id).map_err(|e| {
                    let msg = VlmMessage::new("show", e.to_string());
                    (e, msg)
                })?;
                let instances = inner.control_media_instance_gets(id).map_err(|e| {
                    let msg = VlmMessage::new("show", e.to_string());
                    (e, msg)
                })?;
                media_node.add(build_show_media_node(&media, &instances));
            } else {
                for media in inner.control_media_gets() {
                    let instances = inner
                        .control_media_instance_gets(media.id)
                        .unwrap_or_default();
                    media_node.add(build_show_media_node(&media, &instances));
                }
            }
            root.add(media_node);
            Ok(root)
        }
        other => {
            let err = VlcError::InvalidArg(format!("{other}: Unknown command"));
            let msg = VlmMessage::new(other, "Unknown command");
            Err((err, msg))
        }
    }
}

fn build_show_media_node(media: &VlmMedia, instances: &[VlmMediaInstance]) -> VlmMessage {
    let mut node = VlmMessage::simple_new(media.name.as_str());
    node.add(VlmMessage::new("type", "broadcast"));
    node.add(VlmMessage::new(
        "enabled",
        if media.enabled { "yes" } else { "no" },
    ));
    node.add(VlmMessage::new(
        "loop",
        if media.broadcast.loop_enabled { "yes" } else { "no" },
    ));
    let mut inputs = VlmMessage::simple_new("inputs");
    for (idx, inp) in media.inputs.iter().enumerate() {
        inputs.add(VlmMessage::new((idx + 1).to_string(), inp.as_str()));
    }
    node.add(inputs);
    if let Some(output) = &media.output {
        node.add(VlmMessage::new("output", output.as_str()));
    }
    let mut inst_node = VlmMessage::simple_new("instances");
    for inst in instances {
        let mut entry = VlmMessage::simple_new(inst.name.as_deref().unwrap_or("default"));
        entry.add(VlmMessage::new("time", inst.time_us.to_string()));
        entry.add(VlmMessage::new("length", inst.length_us.to_string()));
        entry.add(VlmMessage::new("position", format!("{:.6}", inst.position)));
        inst_node.add(entry);
    }
    node.add(inst_node);
    node
}

fn apply_media_tokens(media: &mut VlmMedia, tokens: &[String]) -> VlcResult<()> {
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "enabled" => media.enabled = true,
            "disabled" => media.enabled = false,
            "loop" => media.broadcast.loop_enabled = true,
            "unloop" => media.broadcast.loop_enabled = false,
            "input" => {
                i += 1;
                let val = tokens
                    .get(i)
                    .ok_or_else(|| VlcError::InvalidArg("input requires value".to_owned()))?;
                media.inputs.push(val.clone());
            }
            "inputdel" => {
                i += 1;
                let val = tokens
                    .get(i)
                    .ok_or_else(|| VlcError::InvalidArg("inputdel requires value".to_owned()))?;
                if val == "all" {
                    media.inputs.clear();
                } else {
                    media.inputs.retain(|x| x != val);
                }
            }
            "output" => {
                i += 1;
                let val = tokens
                    .get(i)
                    .ok_or_else(|| VlcError::InvalidArg("output requires value".to_owned()))?;
                media.output = Some(val.clone());
            }
            "option" => {
                i += 1;
                let val = tokens
                    .get(i)
                    .ok_or_else(|| VlcError::InvalidArg("option requires value".to_owned()))?;
                media.options.push(val.clone());
            }
            other => {
                return Err(VlcError::InvalidArg(format!(
                    "unknown media property: {other}"
                )));
            }
        }
        i += 1;
    }
    Ok(())
}

fn tokenize_command(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes: Option<char> = None;
    let mut escaped = false;

    for ch in line.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes != Some('\'') => {
                escaped = true;
            }
            '\'' | '"' => {
                if in_quotes == Some(ch) {
                    in_quotes = None;
                } else if in_quotes.is_none() {
                    in_quotes = Some(ch);
                } else {
                    current.push(ch);
                }
            }
            c if c.is_whitespace() && in_quotes.is_none() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(ch),
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_host_refcounting_and_validation() {
        let host = VlmHost::new();
        let vlm1 = vlm_new(Some(&host), None).expect("first vlm_new");
        let vlm2 = vlm_new(Some(&host), None).expect("second vlm_new");
        assert!(Arc::ptr_eq(&vlm1, &vlm2));
        assert_eq!(vlm1.user_count(), 2);

        // Reserved names "all" and "media" must be rejected.
        assert!(vlm_control(&vlm1, VlmQuery::AddMedia(VlmMedia::new("all"))).is_err());
        assert!(vlm_control(&vlm1, VlmQuery::AddMedia(VlmMedia::new("media"))).is_err());

        // Release first handle; VLM stays alive on host.
        vlm_delete(&vlm2, Some(&host));
        assert_eq!(vlm1.user_count(), 1);
        assert!(host.current().is_some());

        // Release final handle; VLM is cleared from host.
        vlm_delete(&vlm1, Some(&host));
        assert_eq!(vlm1.user_count(), 0);
        assert!(host.current().is_none());
    }

    #[test]
    fn test_media_and_instance_lifecycle_controls() {
        let vlm = vlm_new(None, None).expect("vlm_new");

        let mut cfg = VlmMedia::new("cam1");
        cfg.enabled = true;
        cfg.inputs.push("rtsp://example.com/stream0".to_owned());
        cfg.options.push("network-caching=300".to_owned());
        cfg.output = Some("#standard{access=http,mux=ts,dst=:8080}".to_owned());

        let id = match vlm_control(&vlm, VlmQuery::AddMedia(cfg)).expect("add media") {
            VlmControlResult::Id(id) => id,
            other => panic!("unexpected result: {other:?}"),
        };
        assert_eq!(id, 1);

        // Duplicate name must fail.
        assert!(vlm_control(&vlm, VlmQuery::AddMedia(VlmMedia::new("cam1"))).is_err());

        // Start default broadcast instance and verify sout + options + URI.
        vlm_control(
            &vlm,
            VlmQuery::StartMediaBroadcastInstance {
                id,
                instance_name: None,
                input_index: 0,
            },
        )
        .expect("start instance");

        let player = vlm
            .media_instance_player(id, None)
            .expect("player must exist");
        player.set_length(vlc_tick_from_sec(100));
        let item = player.current_media().expect("current media");
        assert_eq!(item.uri, "rtsp://example.com/stream0");
        assert!(item
            .options
            .iter()
            .any(|(o, f)| o == "sout=#standard{access=http,mux=ts,dst=:8080}" && *f == VLC_INPUT_OPTION_TRUSTED));
        assert!(item
            .options
            .iter()
            .any(|(o, f)| o == "network-caching=300" && *f == VLC_INPUT_OPTION_TRUSTED));

        // Pause, seek by time and position, then verify snapshot.
        vlm_control(
            &vlm,
            VlmQuery::PauseMediaInstance {
                id,
                instance_name: None,
            },
        )
        .expect("pause");
        vlm_control(
            &vlm,
            VlmQuery::SetMediaInstanceTime {
                id,
                instance_name: None,
                time_us: us_from_vlc_tick(vlc_tick_from_ms(2_500)),
            },
        )
        .expect("set time");

        let instances = match vlm_control(&vlm, VlmQuery::GetMediaInstances(id)).expect("get instances") {
            VlmControlResult::Instances(v) => v,
            other => panic!("unexpected result: {other:?}"),
        };
        assert_eq!(instances.len(), 1);
        assert!(instances[0].paused);
        assert_eq!(instances[0].time_us, 2_500_000);

        vlm_control(
            &vlm,
            VlmQuery::StopMediaInstance {
                id,
                instance_name: None,
            },
        )
        .expect("stop instance");

        let events = vlm.events();
        assert!(events.iter().any(|e| e.event_type == VlmEventType::MediaAdded));
        assert!(events.iter().any(|e| e.event_type == VlmEventType::MediaInstanceStarted));
        assert!(events.iter().any(|e| e.event_type == VlmEventType::MediaInstanceStopped));

        vlm_delete(&vlm, None);
    }

    #[test]
    fn test_manage_loop_and_playlist_advance() {
        let vlm = vlm_new(None, None).expect("vlm_new");

        let mut cfg = VlmMedia::new("playlist");
        cfg.enabled = true;
        cfg.broadcast.loop_enabled = true;
        cfg.inputs.push("http://example.com/a.mp4".to_owned());
        cfg.inputs.push("http://example.com/b.mp4".to_owned());

        let id = match vlm_control(&vlm, VlmQuery::AddMedia(cfg)).expect("add") {
            VlmControlResult::Id(id) => id,
            _ => unreachable!(),
        };

        vlm_control(
            &vlm,
            VlmQuery::StartMediaBroadcastInstance {
                id,
                instance_name: Some("inst1".to_owned()),
                input_index: 0,
            },
        )
        .expect("start");

        // Trigger Stopping state -> finished = true -> Manage advances to input 1.
        let player = vlm
            .media_instance_player(id, Some("inst1"))
            .expect("player");
        player.notify_state(VlcPlayerState::Stopping, false);
        vlm.manage_once();

        let uri_after_first = vlm
            .media_instance_player(id, Some("inst1"))
            .and_then(|p| p.current_media())
            .map(|m| m.uri);
        assert_eq!(uri_after_first.as_deref(), Some("http://example.com/b.mp4"));

        // Trigger Stopping again -> loop_enabled wraps back to input 0.
        let player = vlm
            .media_instance_player(id, Some("inst1"))
            .expect("player");
        player.notify_state(VlcPlayerState::Stopping, false);
        vlm.manage_once();

        let uri_after_wrap = vlm
            .media_instance_player(id, Some("inst1"))
            .and_then(|p| p.current_media())
            .map(|m| m.uri);
        assert_eq!(uri_after_wrap.as_deref(), Some("http://example.com/a.mp4"));

        // Verify VlmState mapping on error vs clean stop.
        player.notify_state(VlcPlayerState::Stopped, true);
        let has_error_event = vlm.events().iter().any(|e| {
            e.event_type == VlmEventType::MediaInstanceState
                && e.input_state == VlmState::Error
                && e.instance_name.as_deref() == Some("inst1")
        });
        assert!(has_error_event);

        vlm_delete(&vlm, None);
    }

    #[test]
    fn test_path2uri_and_execute_command() {
        assert_eq!(
            vlc_path2uri("/var/media/my video.mp4", None),
            "file:///var/media/my%20video.mp4"
        );
        assert_eq!(
            vlc_path2uri("C:\\Media\\clip #1.mkv", None),
            "file:///C:/Media/clip%20%231.mkv"
        );

        let vlm = vlm_new(None, None).expect("vlm_new");
        vlm_execute_command(
            &vlm,
            "new ch1 broadcast enabled loop input \"/tmp/a b.ts\" output \"#udp{dst=127.0.0.1:1234}\"",
        )
        .expect("new command");
        let show = vlm_execute_command(&vlm, "show ch1").expect("show command");
        assert_eq!(show.name, "show");
        assert_eq!(show.children[0].children[0].name, "ch1");

        vlm_execute_command(&vlm, "control ch1 play").expect("play command");
        let id = match vlm_control(&vlm, VlmQuery::GetMediaId("ch1".to_owned())).expect("get id") {
            VlmControlResult::Id(id) => id,
            _ => unreachable!(),
        };
        let uri = vlm
            .media_instance_player(id, None)
            .and_then(|p| p.current_media())
            .map(|m| m.uri);
        assert_eq!(uri.as_deref(), Some("file:///tmp/a%20b.ts"));

        vlm_delete(&vlm, None);
    }
}
