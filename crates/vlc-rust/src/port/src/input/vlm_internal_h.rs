//! Pure-Rust port of `videolan/vlc` `src/input/vlm_internal.h` (internal VLM structures).
//!
//! Upstream source: `src/input/vlm_internal.h`
//! Copyright (C) 1998-2006 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream VideoLAN provenance.

use std::fmt;
use std::sync::{Condvar, Mutex};

use crate::prelude::*;

/// Event IDs corresponding to `enum vlm_event_type_e` (`<vlc_vlm.h>`).
pub const VLM_EVENT_MEDIA_ADDED: i32 = 0x100;
pub const VLM_EVENT_MEDIA_REMOVED: i32 = 0x101;
pub const VLM_EVENT_MEDIA_CHANGED: i32 = 0x102;
pub const VLM_EVENT_MEDIA_INSTANCE_STARTED: i32 = 0x200;
pub const VLM_EVENT_MEDIA_INSTANCE_STOPPED: i32 = 0x201;
pub const VLM_EVENT_MEDIA_INSTANCE_STATE: i32 = 0x202;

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

/// VLM input instance state (`enum vlm_state_e`).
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

/// VLM event payload (`vlm_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmEvent {
    pub i_type: VlmEventType,
    pub id: i64,
    pub psz_name: String,
    pub psz_instance_name: Option<String>,
    pub input_state: VlmState,
}

/// Broadcast-specific configuration inside `vlm_media_t`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlmBroadcastCfg {
    pub b_loop: bool,
}

/// Public VLM media configuration (`vlm_media_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlmMedia {
    pub id: i64,
    pub b_enabled: bool,
    pub psz_name: Option<String>,
    pub ppsz_input: Vec<String>,
    pub ppsz_option: Vec<String>,
    pub psz_output: Option<String>,
    pub broadcast: VlmBroadcastCfg,
}

impl VlmMedia {
    /// Mirrors `vlm_media_New` / `vlm_media_Init`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `vlm_media_Init`.
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// Mirrors `vlm_media_Clean`.
    pub fn clean(&mut self) {
        self.psz_name = None;
        self.ppsz_input.clear();
        self.ppsz_option.clear();
        self.psz_output = None;
        self.b_enabled = false;
        self.broadcast.b_loop = false;
    }

    /// Mirrors `vlm_media_Copy`.
    pub fn copy_from(&mut self, src: &Self) {
        *self = src.clone();
    }

    /// Mirrors `vlm_media_Duplicate`.
    pub fn duplicate(&self) -> Self {
        self.clone()
    }
}

/// Public snapshot of a running VLM media instance (`vlm_media_instance_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlmMediaInstance {
    pub psz_name: Option<String>,
    pub i_time: VlcTick,
    pub i_length: VlcTick,
    pub d_position: f64,
    pub b_paused: bool,
    pub f_rate: f32,
}

impl Default for VlmMediaInstance {
    fn default() -> Self {
        Self {
            psz_name: None,
            i_time: 0,
            i_length: 0,
            d_position: 0.0,
            b_paused: false,
            f_rate: 1.0,
        }
    }
}

/// Lightweight safe representation of `input_item_t` referenced by `vlm_media_instance_sys_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlmInputItem {
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub options: Vec<String>,
    pub meta: VlcMeta,
}

impl VlmInputItem {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: None,
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
            meta: VlcMeta::new(),
        }
    }
}

/// Lightweight safe representation of `vlc_player_t` state referenced by `vlm_media_instance_sys_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlmPlayerState {
    pub state: VlmState,
    pub time: VlcTick,
    pub length: VlcTick,
    pub position: f64,
    pub paused: bool,
    pub rate: f32,
}

impl Default for VlmPlayerState {
    fn default() -> Self {
        Self {
            state: VlmState::Init,
            time: 0,
            length: 0,
            position: 0.0,
            paused: false,
            rate: 1.0,
        }
    }
}

/// Internal VLM media instance (`vlm_media_instance_sys_t` in `src/input/vlm_internal.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlmMediaInstanceSys {
    /// Instance name (`psz_name`).
    pub psz_name: Option<String>,
    /// Playlist index (`i_index`).
    pub i_index: i32,
    /// Input item (`p_item`).
    pub p_item: Option<VlmInputItem>,
    /// Player handle/state (`player`).
    pub player: Option<VlmPlayerState>,
    /// Registered player listener ID (`listener`).
    pub listener: Option<u64>,
    /// Whether playback for this instance has finished (`finished`).
    pub finished: bool,
}

impl Default for VlmMediaInstanceSys {
    fn default() -> Self {
        Self {
            psz_name: None,
            i_index: 0,
            p_item: None,
            player: None,
            listener: None,
            finished: false,
        }
    }
}

impl VlmMediaInstanceSys {
    pub fn new(name: Option<String>, index: i32, item: Option<VlmInputItem>) -> Self {
        Self {
            psz_name: name,
            i_index: index,
            p_item: item,
            player: Some(VlmPlayerState {
                state: VlmState::Playing,
                ..VlmPlayerState::default()
            }),
            listener: None,
            finished: false,
        }
    }

    /// Converts internal instance state into the public `VlmMediaInstance` snapshot.
    pub fn to_public(&self) -> VlmMediaInstance {
        let player = self.player.as_ref();
        VlmMediaInstance {
            psz_name: self.psz_name.clone(),
            i_time: player.map_or(0, |p| p.time),
            i_length: player.map_or(0, |p| p.length),
            d_position: player.map_or(0.0, |p| p.position),
            b_paused: player.is_some_and(|p| p.paused),
            f_rate: player.map_or(1.0, |p| p.rate),
        }
    }
}

/// Internal VLM media entry (`vlm_media_sys_t` in `src/input/vlm_internal.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlmMediaSys {
    /// Owning VLM object ID (safe counterpart to `vlm_t *vlm`).
    pub vlm_id: Option<i64>,
    /// Media configuration (`cfg`).
    pub cfg: VlmMedia,
    /// Active input instances (`instance` / `i_instance`).
    pub instance: Vec<VlmMediaInstanceSys>,
}

impl VlmMediaSys {
    pub fn new(vlm_id: Option<i64>, cfg: VlmMedia) -> Self {
        Self {
            vlm_id,
            cfg,
            instance: Vec::new(),
        }
    }

    /// Mirrors `i_instance` count from `vlm_media_sys_t`.
    pub fn i_instance(&self) -> usize {
        self.instance.len()
    }
}

/// VLM hierarchical command message (`struct vlm_message_t` in `<vlc_vlm.h>`).
///
/// Parent nodes hold `(name, None)` on success or `(name, Some(error))` on error.
/// A node with children should not carry a scalar `psz_value`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmMessage {
    pub psz_name: String,
    pub psz_value: Option<String>,
    pub child: Vec<VlmMessage>,
}

impl VlmMessage {
    /// Mirrors `vlm_MessageSimpleNew`.
    pub fn simple_new(name: impl Into<String>) -> Self {
        Self {
            psz_name: name.into(),
            psz_value: None,
            child: Vec::new(),
        }
    }

    /// Mirrors `vlm_MessageNew`.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            psz_name: name.into(),
            psz_value: Some(value.into()),
            child: Vec::new(),
        }
    }

    /// Mirrors `vlm_MessageAdd`.
    pub fn add_child(&mut self, child: VlmMessage) {
        self.psz_value = None;
        self.child.push(child);
    }
}

/// Safe metadata mirror of `struct vlc_object_t obj` inside `struct vlm_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlmObjectMeta {
    pub object_type: String,
    pub object_id: i64,
}

impl Default for VlmObjectMeta {
    fn default() -> Self {
        Self {
            object_type: "vlm".to_string(),
            object_id: 1,
        }
    }
}

/// Internal VLM instance (`struct vlm_t` in `src/input/vlm_internal.h`).
pub struct Vlm {
    /// VLC object header (`obj`).
    pub obj: VlmObjectMeta,
    /// Primary state lock (`lock`).
    pub lock: Mutex<()>,
    /// Whether the management thread is active (`thread`).
    pub thread_active: bool,
    /// Management lock (`lock_manage`).
    pub lock_manage: Mutex<()>,
    /// Management condition variable (`wait_manage`).
    pub wait_manage: Condvar,
    /// Active user reference count (`users`).
    pub users: u32,
    /// Signals VLM management thread that an input state changed (`input_state_changed`).
    pub input_state_changed: bool,
    /// Signals VLM management thread to exit (`exiting`).
    pub exiting: bool,
    /// Monotonic media ID allocator (`i_id`).
    pub i_id: i64,
    /// Registered media entries (`media` / `i_media`).
    pub media: Vec<VlmMediaSys>,
    /// Emitted VLM events (mirrors `intf-event` notifications).
    pub events: Vec<VlmEvent>,
    /// Monotonic listener ID allocator for player listeners.
    next_listener_id: u64,
}

pub type VlmT = Vlm;

impl fmt::Debug for Vlm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vlm")
            .field("obj", &self.obj)
            .field("thread_active", &self.thread_active)
            .field("users", &self.users)
            .field("input_state_changed", &self.input_state_changed)
            .field("exiting", &self.exiting)
            .field("i_id", &self.i_id)
            .field("i_media", &self.media.len())
            .finish()
    }
}

impl Default for Vlm {
    fn default() -> Self {
        Self::new()
    }
}

impl Vlm {
    /// Creates a new `Vlm` internal state matching `vlm_New` initialization.
    pub fn new() -> Self {
        Self {
            obj: VlmObjectMeta::default(),
            lock: Mutex::new(()),
            thread_active: false,
            lock_manage: Mutex::new(()),
            wait_manage: Condvar::new(),
            users: 1,
            input_state_changed: false,
            exiting: false,
            i_id: 0,
            media: Vec::new(),
            events: Vec::new(),
            next_listener_id: 1,
        }
    }

    /// Mirrors `i_media` count from `struct vlm_t`.
    pub fn i_media(&self) -> usize {
        self.media.len()
    }

    /// Signals the management condition variable (`input_state_changed = true`).
    pub fn notify_manage(&mut self) {
        self.input_state_changed = true;
        let _guard = self.lock_manage.lock();
        self.wait_manage.notify_all();
    }

    /// Dispatches an internal control query (`vlm_ControlInternal`).
    pub fn control_internal(&mut self, query: VlmControlQuery) -> VlcResult<VlmControlResponse> {
        vlm_control_internal(self, query)
    }

    /// Executes a textual VLM shell command (`ExecuteCommand`).
    pub fn execute_command(&mut self, command: &str) -> VlcResult<VlmMessage> {
        execute_command(self, command)
    }

    fn push_event(
        &mut self,
        i_type: VlmEventType,
        id: i64,
        psz_name: impl Into<String>,
        psz_instance_name: Option<String>,
        input_state: VlmState,
    ) {
        self.events.push(VlmEvent {
            i_type,
            id,
            psz_name: psz_name.into(),
            psz_instance_name,
            input_state,
        });
    }

    fn find_media_index(&self, id: i64) -> Option<usize> {
        self.media.iter().position(|m| m.cfg.id == id)
    }

    fn find_media_index_by_name(&self, name: &str) -> Option<usize> {
        self.media
            .iter()
            .position(|m| m.cfg.psz_name.as_deref() == Some(name))
    }

    fn allocate_listener_id(&mut self) -> u64 {
        let id = self.next_listener_id;
        self.next_listener_id = self.next_listener_id.saturating_add(1);
        id
    }
}

/// Typed control queries corresponding to `enum vlm_query_e` and `vlm_ControlInternal`.
#[derive(Debug, Clone, PartialEq)]
pub enum VlmControlQuery {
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
        time: VlcTick,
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

/// Typed response returned by [`vlm_control_internal`].
#[derive(Debug, Clone, PartialEq)]
pub enum VlmControlResponse {
    Ack,
    MediaId(i64),
    Media(VlmMedia),
    Medias(Vec<VlmMedia>),
    Instances(Vec<VlmMediaInstance>),
    Time(VlcTick),
    Position(f64),
}

fn find_instance_index(media: &VlmMediaSys, instance_name: Option<&str>) -> Option<usize> {
    let target = instance_name.unwrap_or("default");
    media
        .instance
        .iter()
        .position(|inst| inst.psz_name.as_deref().unwrap_or("default") == target)
}

/// Safe Rust counterpart to `int vlm_ControlInternal( vlm_t *p_vlm, int i_query, ... )`.
pub fn vlm_control_internal(
    p_vlm: &mut Vlm,
    query: VlmControlQuery,
) -> VlcResult<VlmControlResponse> {
    match query {
        VlmControlQuery::GetMedias => {
            let list = p_vlm.media.iter().map(|m| m.cfg.clone()).collect();
            Ok(VlmControlResponse::Medias(list))
        }
        VlmControlQuery::ClearMedias => {
            let removed: Vec<(i64, String)> = p_vlm
                .media
                .iter()
                .map(|m| (m.cfg.id, m.cfg.psz_name.clone().unwrap_or_default()))
                .collect();
            for (id, name) in removed {
                p_vlm.push_event(VlmEventType::MediaRemoved, id, name, None, VlmState::Init);
            }
            p_vlm.media.clear();
            p_vlm.notify_manage();
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::AddMedia(mut cfg) => {
            let name = cfg
                .psz_name
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| VlcError::InvalidArg("media name must not be empty".to_string()))?
                .to_string();
            if p_vlm.find_media_index_by_name(&name).is_some() {
                return Err(VlcError::InvalidArg(format!("media '{name}' already exists")));
            }
            p_vlm.i_id = p_vlm.i_id.saturating_add(1);
            let assigned_id = p_vlm.i_id;
            cfg.id = assigned_id;
            let entry = VlmMediaSys::new(Some(p_vlm.obj.object_id), cfg);
            p_vlm.media.push(entry);
            p_vlm.push_event(
                VlmEventType::MediaAdded,
                assigned_id,
                name,
                None,
                VlmState::Init,
            );
            Ok(VlmControlResponse::MediaId(assigned_id))
        }
        VlmControlQuery::DelMedia(id) => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let removed = p_vlm.media.remove(idx);
            let name = removed.cfg.psz_name.unwrap_or_default();
            p_vlm.push_event(VlmEventType::MediaRemoved, id, name, None, VlmState::Init);
            p_vlm.notify_manage();
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::ChangeMedia(cfg) => {
            let idx = p_vlm
                .find_media_index(cfg.id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {}", cfg.id)))?;
            let name = cfg
                .psz_name
                .as_deref()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| VlcError::InvalidArg("media name must not be empty".to_string()))?
                .to_string();
            if p_vlm
                .find_media_index_by_name(&name)
                .is_some_and(|other_idx| other_idx != idx)
            {
                return Err(VlcError::InvalidArg(format!(
                    "media '{name}' already exists"
                )));
            }
            let id = cfg.id;
            p_vlm.media[idx].cfg.copy_from(&cfg);
            p_vlm.push_event(VlmEventType::MediaChanged, id, name, None, VlmState::Init);
            p_vlm.notify_manage();
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::GetMedia(id) => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            Ok(VlmControlResponse::Media(p_vlm.media[idx].cfg.clone()))
        }
        VlmControlQuery::GetMediaId(name) => {
            let idx = p_vlm
                .find_media_index_by_name(&name)
                .ok_or_else(|| VlcError::NotFound(format!("media '{name}'")))?;
            Ok(VlmControlResponse::MediaId(p_vlm.media[idx].cfg.id))
        }
        VlmControlQuery::GetMediaInstances(id) => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let instances = p_vlm.media[idx]
                .instance
                .iter()
                .map(VlmMediaInstanceSys::to_public)
                .collect();
            Ok(VlmControlResponse::Instances(instances))
        }
        VlmControlQuery::ClearMediaInstances(id) => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let media_name = p_vlm.media[idx].cfg.psz_name.clone().unwrap_or_default();
            let stopped_names: Vec<Option<String>> = p_vlm.media[idx]
                .instance
                .drain(..)
                .map(|inst| inst.psz_name)
                .collect();
            for inst_name in stopped_names {
                p_vlm.push_event(
                    VlmEventType::MediaInstanceStopped,
                    id,
                    media_name.clone(),
                    inst_name,
                    VlmState::End,
                );
            }
            p_vlm.notify_manage();
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::StartMediaBroadcastInstance {
            id,
            instance_name,
            input_index,
        } => {
            let listener_id = p_vlm.allocate_listener_id();
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let (media_name, uri, options) = {
                let m = &p_vlm.media[idx];
                if !m.cfg.b_enabled {
                    return Err(VlcError::Generic(format!(
                        "media '{}' is disabled",
                        m.cfg.psz_name.as_deref().unwrap_or("")
                    )));
                }
                let uri = m.cfg.ppsz_input.get(input_index).cloned().ok_or_else(|| {
                    VlcError::InvalidArg(format!("input index {input_index} out of range"))
                })?;
                (
                    m.cfg.psz_name.clone().unwrap_or_default(),
                    uri,
                    m.cfg.ppsz_option.clone(),
                )
            };

            let resolved_name = instance_name.or_else(|| Some("default".to_string()));
            if find_instance_index(&p_vlm.media[idx], resolved_name.as_deref()).is_some() {
                return Err(VlcError::Generic(format!(
                    "instance '{}' already started",
                    resolved_name.as_deref().unwrap_or("default")
                )));
            }

            let mut item = VlmInputItem::new(uri);
            item.name = Some(media_name.clone());
            item.options = options;

            let mut inst = VlmMediaInstanceSys::new(
                resolved_name.clone(),
                i32::try_from(input_index).unwrap_or(i32::MAX),
                Some(item),
            );
            inst.listener = Some(listener_id);

            p_vlm.media[idx].instance.push(inst);
            p_vlm.push_event(
                VlmEventType::MediaInstanceStarted,
                id,
                media_name,
                resolved_name,
                VlmState::Playing,
            );
            p_vlm.notify_manage();
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::StopMediaInstance { id, instance_name } => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let inst_idx = find_instance_index(&p_vlm.media[idx], instance_name.as_deref())
                .ok_or_else(|| VlcError::NotFound("media instance not found".to_string()))?;
            let removed = p_vlm.media[idx].instance.remove(inst_idx);
            let media_name = p_vlm.media[idx].cfg.psz_name.clone().unwrap_or_default();
            p_vlm.push_event(
                VlmEventType::MediaInstanceStopped,
                id,
                media_name,
                removed.psz_name,
                VlmState::End,
            );
            p_vlm.notify_manage();
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::PauseMediaInstance { id, instance_name } => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let inst_idx = find_instance_index(&p_vlm.media[idx], instance_name.as_deref())
                .ok_or_else(|| VlcError::NotFound("media instance not found".to_string()))?;
            let media_name = p_vlm.media[idx].cfg.psz_name.clone().unwrap_or_default();
            let (resolved_name, new_state) = {
                let inst = &mut p_vlm.media[idx].instance[inst_idx];
                let player = inst.player.get_or_insert_with(VlmPlayerState::default);
                player.paused = !player.paused;
                player.state = if player.paused {
                    VlmState::Pause
                } else {
                    VlmState::Playing
                };
                let new_state = player.state;
                (inst.psz_name.clone(), new_state)
            };
            p_vlm.push_event(
                VlmEventType::MediaInstanceState,
                id,
                media_name,
                resolved_name,
                new_state,
            );
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::GetMediaInstanceTime { id, instance_name } => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let inst_idx = find_instance_index(&p_vlm.media[idx], instance_name.as_deref())
                .ok_or_else(|| VlcError::NotFound("media instance not found".to_string()))?;
            let time = p_vlm.media[idx].instance[inst_idx]
                .player
                .as_ref()
                .map_or(0, |p| p.time);
            Ok(VlmControlResponse::Time(time))
        }
        VlmControlQuery::SetMediaInstanceTime {
            id,
            instance_name,
            time,
        } => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let inst_idx = find_instance_index(&p_vlm.media[idx], instance_name.as_deref())
                .ok_or_else(|| VlcError::NotFound("media instance not found".to_string()))?;
            let player = p_vlm.media[idx].instance[inst_idx]
                .player
                .get_or_insert_with(VlmPlayerState::default);
            player.time = time.max(0);
            if player.length > 0 {
                player.position = (player.time as f64 / player.length as f64).clamp(0.0, 1.0);
            }
            Ok(VlmControlResponse::Ack)
        }
        VlmControlQuery::GetMediaInstancePosition { id, instance_name } => {
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let inst_idx = find_instance_index(&p_vlm.media[idx], instance_name.as_deref())
                .ok_or_else(|| VlcError::NotFound("media instance not found".to_string()))?;
            let pos = p_vlm.media[idx].instance[inst_idx]
                .player
                .as_ref()
                .map_or(0.0, |p| p.position);
            Ok(VlmControlResponse::Position(pos))
        }
        VlmControlQuery::SetMediaInstancePosition {
            id,
            instance_name,
            position,
        } => {
            if !position.is_finite() || !(0.0..=1.0).contains(&position) {
                return Err(VlcError::InvalidArg(
                    "position must be within [0.0, 1.0]".to_string(),
                ));
            }
            let idx = p_vlm
                .find_media_index(id)
                .ok_or_else(|| VlcError::NotFound(format!("media id {id}")))?;
            let inst_idx = find_instance_index(&p_vlm.media[idx], instance_name.as_deref())
                .ok_or_else(|| VlcError::NotFound("media instance not found".to_string()))?;
            let player = p_vlm.media[idx].instance[inst_idx]
                .player
                .get_or_insert_with(VlmPlayerState::default);
            player.position = position;
            if player.length > 0 {
                player.time = (position * player.length as f64).round() as VlcTick;
            }
            Ok(VlmControlResponse::Ack)
        }
    }
}

fn split_vlm_args(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for ch in line.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
            continue;
        }
        match quote {
            Some(q) => {
                if ch == '\\' {
                    escaped = true;
                } else if ch == q {
                    quote = None;
                } else {
                    cur.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !cur.is_empty() {
                        args.push(std::mem::take(&mut cur));
                    }
                } else if ch == '\\' {
                    escaped = true;
                } else {
                    cur.push(ch);
                }
            }
        }
    }
    if !cur.is_empty() {
        args.push(cur);
    }
    args
}

/// Safe Rust counterpart to `int ExecuteCommand( vlm_t *, const char *, vlm_message_t ** )`.
pub fn execute_command(p_vlm: &mut Vlm, command: &str) -> VlcResult<VlmMessage> {
    let trimmed = command.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return Ok(VlmMessage::simple_new(""));
    }

    let args = split_vlm_args(trimmed);
    let Some(cmd) = args.first().map(String::as_str) else {
        return Ok(VlmMessage::simple_new(""));
    };

    match cmd {
        "new" => {
            if args.len() < 3 {
                return Ok(VlmMessage::new("new", "Wrong command syntax"));
            }
            let name = args[1].clone();
            let kind = args[2].as_str();
            if kind != "broadcast" {
                return Ok(VlmMessage::new("new", format!("{kind}: Unknown media type")));
            }
            let mut media = VlmMedia::new();
            media.psz_name = Some(name);
            for prop in &args[3..] {
                match prop.as_str() {
                    "enabled" => media.b_enabled = true,
                    "disabled" => media.b_enabled = false,
                    "loop" => media.broadcast.b_loop = true,
                    _ => {}
                }
            }
            match vlm_control_internal(p_vlm, VlmControlQuery::AddMedia(media)) {
                Ok(_) => Ok(VlmMessage::simple_new("new")),
                Err(err) => Ok(VlmMessage::new("new", err.to_string())),
            }
        }
        "setup" => {
            if args.len() < 3 {
                return Ok(VlmMessage::new("setup", "Wrong command syntax"));
            }
            let name = &args[1];
            let id = match vlm_control_internal(p_vlm, VlmControlQuery::GetMediaId(name.clone())) {
                Ok(VlmControlResponse::MediaId(id)) => id,
                Ok(_) => return Ok(VlmMessage::new("setup", "Unexpected response")),
                Err(_) => return Ok(VlmMessage::new("setup", format!("{name}: media unknown"))),
            };
            let mut media = match vlm_control_internal(p_vlm, VlmControlQuery::GetMedia(id))? {
                VlmControlResponse::Media(m) => m,
                _ => return Ok(VlmMessage::new("setup", "Unexpected response")),
            };

            let mut idx = 2;
            while idx < args.len() {
                match args[idx].as_str() {
                    "enabled" => media.b_enabled = true,
                    "disabled" => media.b_enabled = false,
                    "loop" => media.broadcast.b_loop = true,
                    "unloop" => media.broadcast.b_loop = false,
                    "input" => {
                        idx += 1;
                        if idx >= args.len() {
                            return Ok(VlmMessage::new("setup", "Missing argument for input"));
                        }
                        media.ppsz_input.push(args[idx].clone());
                    }
                    "output" => {
                        idx += 1;
                        if idx >= args.len() {
                            return Ok(VlmMessage::new("setup", "Missing argument for output"));
                        }
                        media.psz_output = Some(args[idx].clone());
                    }
                    "option" => {
                        idx += 1;
                        if idx >= args.len() {
                            return Ok(VlmMessage::new("setup", "Missing argument for option"));
                        }
                        media.ppsz_option.push(args[idx].clone());
                    }
                    unknown => {
                        return Ok(VlmMessage::new(
                            "setup",
                            format!("{unknown}: Unknown setup option"),
                        ));
                    }
                }
                idx += 1;
            }
            match vlm_control_internal(p_vlm, VlmControlQuery::ChangeMedia(media)) {
                Ok(_) => Ok(VlmMessage::simple_new("setup")),
                Err(err) => Ok(VlmMessage::new("setup", err.to_string())),
            }
        }
        "del" => {
            if args.len() < 2 {
                return Ok(VlmMessage::new("del", "Wrong command syntax"));
            }
            let target = args[1].as_str();
            if target == "all" {
                vlm_control_internal(p_vlm, VlmControlQuery::ClearMedias)?;
                return Ok(VlmMessage::simple_new("del"));
            }
            match vlm_control_internal(p_vlm, VlmControlQuery::GetMediaId(target.to_string())) {
                Ok(VlmControlResponse::MediaId(id)) => {
                    vlm_control_internal(p_vlm, VlmControlQuery::DelMedia(id))?;
                    Ok(VlmMessage::simple_new("del"))
                }
                _ => Ok(VlmMessage::new("del", format!("{target}: media unknown"))),
            }
        }
        "control" => {
            if args.len() < 3 {
                return Ok(VlmMessage::new("control", "Wrong command syntax"));
            }
            let name = &args[1];
            let id = match vlm_control_internal(p_vlm, VlmControlQuery::GetMediaId(name.clone())) {
                Ok(VlmControlResponse::MediaId(id)) => id,
                _ => return Ok(VlmMessage::new("control", format!("{name}: media unknown"))),
            };
            let (instance_name, action) = if args.len() >= 4 {
                (Some(args[2].clone()), args[3].as_str())
            } else {
                (None, args[2].as_str())
            };
            let res = match action {
                "play" => vlm_control_internal(
                    p_vlm,
                    VlmControlQuery::StartMediaBroadcastInstance {
                        id,
                        instance_name,
                        input_index: 0,
                    },
                ),
                "stop" => vlm_control_internal(
                    p_vlm,
                    VlmControlQuery::StopMediaInstance { id, instance_name },
                ),
                "pause" => vlm_control_internal(
                    p_vlm,
                    VlmControlQuery::PauseMediaInstance { id, instance_name },
                ),
                other => {
                    return Ok(VlmMessage::new(
                        "control",
                        format!("{other}: unknown control command"),
                    ));
                }
            };
            match res {
                Ok(_) => Ok(VlmMessage::simple_new("control")),
                Err(err) => Ok(VlmMessage::new("control", err.to_string())),
            }
        }
        "show" => {
            let mut root = VlmMessage::simple_new("show");
            let mut media_node = VlmMessage::simple_new("media");
            for m in &p_vlm.media {
                let mut child = VlmMessage::simple_new(m.cfg.psz_name.as_deref().unwrap_or(""));
                child.add_child(VlmMessage::new("type", "broadcast"));
                child.add_child(VlmMessage::new(
                    "enabled",
                    if m.cfg.b_enabled { "yes" } else { "no" },
                ));
                child.add_child(VlmMessage::new(
                    "loop",
                    if m.cfg.broadcast.b_loop { "yes" } else { "no" },
                ));
                let mut instances_node = VlmMessage::simple_new("instances");
                for inst in &m.instance {
                    let mut inst_node =
                        VlmMessage::simple_new(inst.psz_name.as_deref().unwrap_or("default"));
                    let state_str = match inst.player.as_ref().map(|p| p.state) {
                        Some(VlmState::Playing) => "playing",
                        Some(VlmState::Pause) => "paused",
                        Some(VlmState::Opening) => "opening",
                        Some(VlmState::End) => "end",
                        Some(VlmState::Error) => "error",
                        Some(VlmState::Init) | None => "init",
                    };
                    inst_node.add_child(VlmMessage::new("state", state_str));
                    instances_node.add_child(inst_node);
                }
                child.add_child(instances_node);
                media_node.add_child(child);
            }
            root.add_child(media_node);
            Ok(root)
        }
        "help" => {
            let mut root = VlmMessage::simple_new("help");
            for item in ["new", "setup", "del", "control", "show", "help"] {
                root.add_child(VlmMessage::simple_new(item));
            }
            Ok(root)
        }
        other => Ok(VlmMessage::new(other, format!("{other}: Unknown command"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_constants_and_state_defaults_match_upstream() {
        assert_eq!(VLM_EVENT_MEDIA_ADDED, 0x100);
        assert_eq!(VLM_EVENT_MEDIA_REMOVED, 0x101);
        assert_eq!(VLM_EVENT_MEDIA_CHANGED, 0x102);
        assert_eq!(VLM_EVENT_MEDIA_INSTANCE_STARTED, 0x200);
        assert_eq!(VLM_EVENT_MEDIA_INSTANCE_STOPPED, 0x201);
        assert_eq!(VLM_EVENT_MEDIA_INSTANCE_STATE, 0x202);

        let inst = VlmMediaInstanceSys::default();
        assert_eq!(inst.i_index, 0);
        assert!(!inst.finished);
        assert!(inst.player.is_none());
        assert_eq!(VlmState::default(), VlmState::Init);
    }

    #[test]
    fn vlm_control_internal_media_and_instance_lifecycle() {
        let mut vlm = Vlm::new();

        let mut cfg = VlmMedia::new();
        cfg.psz_name = Some("stream1".to_string());
        cfg.b_enabled = true;
        cfg.ppsz_input.push("file:///tmp/test.ts".to_string());

        let id = match vlm_control_internal(&mut vlm, VlmControlQuery::AddMedia(cfg)).unwrap() {
            VlmControlResponse::MediaId(id) => id,
            other => panic!("unexpected response: {other:?}"),
        };
        assert_eq!(id, 1);
        assert_eq!(vlm.i_media(), 1);

        vlm_control_internal(
            &mut vlm,
            VlmControlQuery::StartMediaBroadcastInstance {
                id,
                instance_name: Some("instA".to_string()),
                input_index: 0,
            },
        )
        .unwrap();
        assert_eq!(vlm.media[0].i_instance(), 1);
        assert!(vlm.input_state_changed);

        let tick_5s = vlc_tick_from_sec(5);
        vlm_control_internal(
            &mut vlm,
            VlmControlQuery::SetMediaInstanceTime {
                id,
                instance_name: Some("instA".to_string()),
                time: tick_5s,
            },
        )
        .unwrap();
        let time = vlm_control_internal(
            &mut vlm,
            VlmControlQuery::GetMediaInstanceTime {
                id,
                instance_name: Some("instA".to_string()),
            },
        )
        .unwrap();
        assert_eq!(time, VlmControlResponse::Time(tick_5s));

        vlm_control_internal(
            &mut vlm,
            VlmControlQuery::PauseMediaInstance {
                id,
                instance_name: Some("instA".to_string()),
            },
        )
        .unwrap();
        let instances = match vlm_control_internal(
            &mut vlm,
            VlmControlQuery::GetMediaInstances(id),
        )
        .unwrap()
        {
            VlmControlResponse::Instances(v) => v,
            other => panic!("unexpected response: {other:?}"),
        };
        assert_eq!(instances.len(), 1);
        assert!(instances[0].b_paused);

        vlm_control_internal(
            &mut vlm,
            VlmControlQuery::StopMediaInstance {
                id,
                instance_name: Some("instA".to_string()),
            },
        )
        .unwrap();
        assert_eq!(vlm.media[0].i_instance(), 0);
    }

    #[test]
    fn execute_command_parses_new_setup_control_show_del() {
        let mut vlm = Vlm::new();

        let msg = execute_command(&mut vlm, "new ch1 broadcast enabled loop").unwrap();
        assert_eq!(msg.psz_name, "new");
        assert!(msg.psz_value.is_none());

        let msg = execute_command(&mut vlm, "setup ch1 input \"file:///my movie.mp4\"").unwrap();
        assert!(msg.psz_value.is_none());

        let msg = execute_command(&mut vlm, "control ch1 play").unwrap();
        assert!(msg.psz_value.is_none());

        let show = execute_command(&mut vlm, "show").unwrap();
        assert_eq!(show.psz_name, "show");
        assert_eq!(show.child.len(), 1);
        assert_eq!(show.child[0].child[0].psz_name, "ch1");

        let del = execute_command(&mut vlm, "del ch1").unwrap();
        assert!(del.psz_value.is_none());
        assert_eq!(vlm.i_media(), 0);
    }

    #[test]
    fn control_rejects_invalid_position_and_duplicate_media() {
        let mut vlm = Vlm::new();

        let mut cfg = VlmMedia::new();
        cfg.psz_name = Some("dup".to_string());
        cfg.b_enabled = true;
        cfg.ppsz_input.push("udp://@239.0.0.1:1234".to_string());

        let id = match vlm.control_internal(VlmControlQuery::AddMedia(cfg.clone())).unwrap() {
            VlmControlResponse::MediaId(id) => id,
            _ => unreachable!(),
        };
        assert!(matches!(
            vlm.control_internal(VlmControlQuery::AddMedia(cfg)),
            Err(VlcError::InvalidArg(_))
        ));

        vlm.control_internal(VlmControlQuery::StartMediaBroadcastInstance {
            id,
            instance_name: None,
            input_index: 0,
        })
        .unwrap();

        assert!(matches!(
            vlm.control_internal(VlmControlQuery::SetMediaInstancePosition {
                id,
                instance_name: None,
                position: 1.5,
            }),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
