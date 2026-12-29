//! Elementary streams output (`es_out`) descriptor, queries, and methods.
//!
//! Pure-Rust port of `videolan/vlc` upstream `include/vlc_es_out.h`.
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 1999-2004 VLC authors and VideoLAN
//! - Authors: Laurent Aimar `<fenrir@via.ecp.fr>`
//! - Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// First query value usable for private `es_out` controls (`ES_OUT_PRIVATE_START`).
pub const ES_OUT_PRIVATE_START: u32 = 0x10000;

/// Elementary stream output query codes (`enum es_out_query_e`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum EsOutQuery {
    /// Set or change the selected ES in its category (audio/video/spu).
    SetEs = 0,
    /// Unset selected ES (can fail).
    UnsetEs = 1,
    /// Restart the selected ES.
    RestartEs = 2,
    /// Set 'default' tag on ES (copied across from container).
    SetEsDefault = 3,
    /// Force (un)selection of the ES (bypass current mode; does not change other ES).
    SetEsState = 4,
    /// Query whether an ES is currently selected.
    GetEsState = 5,
    /// Set ES selection policy for a category when in auto mode.
    SetEsCatPolicy = 6,
    /// Select active program/group ID.
    SetGroup = 7,
    /// Update PCR for default group 0 (controls pace and DTS/PTS computation).
    SetPcr = 8,
    /// Update PCR for a specific program/group ID.
    SetGroupPcr = 9,
    /// Reset the PCR / clock state.
    ResetPcr = 10,
    /// Update the ES format, drain, and restart the decoder (same category and ID).
    SetEsFmt = 11,
    /// Allow preroll of data (frames with DTS/PTS < `next_display_time` are decoded but not displayed).
    SetNextDisplayTime = 12,
    /// Set dynamic metadata for a specific group.
    SetGroupMeta = 13,
    /// Set dynamic EPG for a specific group.
    SetGroupEpg = 14,
    /// Update a single EPG event for a specific group.
    SetGroupEpgEvent = 15,
    /// Set EPG reference time for a group.
    SetEpgTime = 16,
    /// Delete a program/group.
    DelGroup = 17,
    /// Set scrambled state for an ES in a group.
    SetEsScrambledState = 18,
    /// Stop buffering and drain immediately (non-blocking; caller must call `ResetPcr` on success).
    Drain = 19,
    /// Ask whether `es_out` has no more data to play.
    IsEmpty = 20,
    /// Set global stream metadata.
    SetMeta = 21,
    /// Post a node of sub-items.
    PostSubnode = 22,
    /// Register a mouse event callback on a video ES.
    VoutSetMouseEvent = 23,
    /// Add a subpicture overlay to a video ES and obtain its channel ID.
    VoutAddOverlay = 24,
    /// Remove a subpicture overlay from a video ES by channel ID.
    VoutDelOverlay = 25,
    /// Configure SPU highlight region/palette on an SPU ES.
    SpuSetHighlight = 26,
    /// First value usable for private controls (`0x10000`).
    PrivateStart = ES_OUT_PRIVATE_START,
}

impl EsOutQuery {
    /// Convert a raw `u32` query code into an [`EsOutQuery`] if it matches a standard query.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::SetEs),
            1 => Some(Self::UnsetEs),
            2 => Some(Self::RestartEs),
            3 => Some(Self::SetEsDefault),
            4 => Some(Self::SetEsState),
            5 => Some(Self::GetEsState),
            6 => Some(Self::SetEsCatPolicy),
            7 => Some(Self::SetGroup),
            8 => Some(Self::SetPcr),
            9 => Some(Self::SetGroupPcr),
            10 => Some(Self::ResetPcr),
            11 => Some(Self::SetEsFmt),
            12 => Some(Self::SetNextDisplayTime),
            13 => Some(Self::SetGroupMeta),
            14 => Some(Self::SetGroupEpg),
            15 => Some(Self::SetGroupEpgEvent),
            16 => Some(Self::SetEpgTime),
            17 => Some(Self::DelGroup),
            18 => Some(Self::SetEsScrambledState),
            19 => Some(Self::Drain),
            20 => Some(Self::IsEmpty),
            21 => Some(Self::SetMeta),
            22 => Some(Self::PostSubnode),
            23 => Some(Self::VoutSetMouseEvent),
            24 => Some(Self::VoutAddOverlay),
            25 => Some(Self::VoutDelOverlay),
            26 => Some(Self::SpuSetHighlight),
            ES_OUT_PRIVATE_START => Some(Self::PrivateStart),
            _ => None,
        }
    }

    /// Returns `true` if `raw` lies in the private control range (`>= ES_OUT_PRIVATE_START`).
    pub const fn is_private(raw: u32) -> bool {
        raw >= ES_OUT_PRIVATE_START
    }
}

pub const ES_OUT_SET_ES: u32 = EsOutQuery::SetEs as u32;
pub const ES_OUT_UNSET_ES: u32 = EsOutQuery::UnsetEs as u32;
pub const ES_OUT_RESTART_ES: u32 = EsOutQuery::RestartEs as u32;
pub const ES_OUT_SET_ES_DEFAULT: u32 = EsOutQuery::SetEsDefault as u32;
pub const ES_OUT_SET_ES_STATE: u32 = EsOutQuery::SetEsState as u32;
pub const ES_OUT_GET_ES_STATE: u32 = EsOutQuery::GetEsState as u32;
pub const ES_OUT_SET_ES_CAT_POLICY: u32 = EsOutQuery::SetEsCatPolicy as u32;
pub const ES_OUT_SET_GROUP: u32 = EsOutQuery::SetGroup as u32;
pub const ES_OUT_SET_PCR: u32 = EsOutQuery::SetPcr as u32;
pub const ES_OUT_SET_GROUP_PCR: u32 = EsOutQuery::SetGroupPcr as u32;
pub const ES_OUT_RESET_PCR: u32 = EsOutQuery::ResetPcr as u32;
pub const ES_OUT_SET_ES_FMT: u32 = EsOutQuery::SetEsFmt as u32;
pub const ES_OUT_SET_NEXT_DISPLAY_TIME: u32 = EsOutQuery::SetNextDisplayTime as u32;
pub const ES_OUT_SET_GROUP_META: u32 = EsOutQuery::SetGroupMeta as u32;
pub const ES_OUT_SET_GROUP_EPG: u32 = EsOutQuery::SetGroupEpg as u32;
pub const ES_OUT_SET_GROUP_EPG_EVENT: u32 = EsOutQuery::SetGroupEpgEvent as u32;
pub const ES_OUT_SET_EPG_TIME: u32 = EsOutQuery::SetEpgTime as u32;
pub const ES_OUT_DEL_GROUP: u32 = EsOutQuery::DelGroup as u32;
pub const ES_OUT_SET_ES_SCRAMBLED_STATE: u32 = EsOutQuery::SetEsScrambledState as u32;
pub const ES_OUT_DRAIN: u32 = EsOutQuery::Drain as u32;
pub const ES_OUT_IS_EMPTY: u32 = EsOutQuery::IsEmpty as u32;
pub const ES_OUT_SET_META: u32 = EsOutQuery::SetMeta as u32;
pub const ES_OUT_POST_SUBNODE: u32 = EsOutQuery::PostSubnode as u32;
pub const ES_OUT_VOUT_SET_MOUSE_EVENT: u32 = EsOutQuery::VoutSetMouseEvent as u32;
pub const ES_OUT_VOUT_ADD_OVERLAY: u32 = EsOutQuery::VoutAddOverlay as u32;
pub const ES_OUT_VOUT_DEL_OVERLAY: u32 = EsOutQuery::VoutDelOverlay as u32;
pub const ES_OUT_SPU_SET_HIGHLIGHT: u32 = EsOutQuery::SpuSetHighlight as u32;

/// ES selection policy per category (`enum es_out_policy_e`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutPolicy {
    /// Enforces single ES selection only.
    #[default]
    Exclusive = 0,
    /// Allows multiple ES per category simultaneously.
    Simultaneous = 1,
    /// Exclusive by default, and simultaneous if specifically requested for more than one track.
    Auto = 2,
}

impl EsOutPolicy {
    /// Convert a raw `u32` policy value into [`EsOutPolicy`].
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Exclusive),
            1 => Some(Self::Simultaneous),
            2 => Some(Self::Auto),
            _ => None,
        }
    }
}

pub const ES_OUT_ES_POLICY_EXCLUSIVE: EsOutPolicy = EsOutPolicy::Exclusive;
pub const ES_OUT_ES_POLICY_SIMULTANEOUS: EsOutPolicy = EsOutPolicy::Simultaneous;
pub const ES_OUT_ES_POLICY_AUTO: EsOutPolicy = EsOutPolicy::Auto;

/// Opaque elementary stream handle returned by `es_out_Add` (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EsOutId(pub u64);

impl EsOutId {
    /// Sentinel invalid handle.
    pub const INVALID: Self = Self(0);

    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

/// Input source descriptor passed to `add` / `control` (`input_source_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct InputSource {
    pub id: u64,
    pub name: Option<String>,
}

impl InputSource {
    pub fn new(id: u64, name: impl Into<Option<String>>) -> Self {
        Self { id, name: name.into() }
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            id: -1,
            group: 0,
            priority: 0,
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            bitrate: 0,
            profile: -1,
            level: -1,
            language: None,
            description: None,
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }
}

/// Electronic Program Guide (EPG) event descriptor (`vlc_epg_event_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgEvent {
    pub id: u16,
    pub start: i64,
    pub duration: u32,
    pub name: String,
    pub short_description: Option<String>,
    pub description: Option<String>,
    pub rating: u8,
}

impl EpgEvent {
    pub fn new(id: u16, start: i64, duration: u32, name: impl Into<String>) -> Self {
        Self {
            id,
            start,
            duration,
            name: name.into(),
            short_description: None,
            description: None,
            rating: 0,
        }
    }
}

/// Electronic Program Guide (EPG) schedule descriptor (`vlc_epg_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EpgInfo {
    pub id: u16,
    pub source_id: u16,
    pub name: String,
    pub events: Vec<EpgEvent>,
    pub current_event_id: Option<u16>,
}

impl EpgInfo {
    pub fn new(id: u16, source_id: u16, name: impl Into<String>) -> Self {
        Self {
            id,
            source_id,
            name: name.into(),
            events: Vec::new(),
            current_event_id: None,
        }
    }
}

/// Sub-item tree node posted via `ES_OUT_POST_SUBNODE` (`input_item_node_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemNode {
    pub title: String,
    pub uri: Option<String>,
    pub meta: VlcMeta,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    pub fn new(title: impl Into<String>, uri: impl Into<Option<String>>) -> Self {
        Self {
            title: title.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
            children: Vec::new(),
        }
    }
}

/// Mouse event payload forwarded to a video ES mouse callback (`vlc_mouse_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MouseEvent {
    pub x: i32,
    pub y: i32,
    pub buttons: u32,
    pub wheel_delta: i32,
}

/// Safe wrapper for the `vlc_mouse_event` callback registered via `ES_OUT_VOUT_SET_MOUSE_EVENT`.
#[derive(Clone)]
pub struct MouseEventHandler(pub Arc<dyn Fn(MouseEvent) + Send + Sync>);

impl fmt::Debug for MouseEventHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MouseEventHandler(<fn>)")
    }
}

/// Subpicture overlay payload passed to `ES_OUT_VOUT_ADD_OVERLAY` (`subpicture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureOverlay {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub alpha: u8,
    pub ephemeral: bool,
    pub data: Vec<u8>,
}

impl Default for SubpictureOverlay {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            alpha: 255,
            ephemeral: false,
            data: Vec::new(),
        }
    }
}

/// SPU highlight rectangle and CLUT palette (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

/// Strongly-typed control command mirroring `es_out_query_e` and its varargs payload.
#[derive(Debug, Clone)]
pub enum EsOutControl {
    SetEs(EsOutId),
    UnsetEs(EsOutId),
    RestartEs(EsOutId),
    SetEsDefault(EsOutId),
    SetEsState {
        id: EsOutId,
        selected: bool,
    },
    GetEsState(EsOutId),
    SetEsCatPolicy {
        cat: EsCategory,
        policy: EsOutPolicy,
    },
    SetGroup(i32),
    SetPcr(VlcTick),
    SetGroupPcr {
        group: i32,
        pcr: VlcTick,
    },
    ResetPcr,
    /// Note: upstream `ES_OUT_SET_ES_FMT` documents `(es_out_id_t*, es_format_t*)`
    /// while `es_out_SetESFmt` only forwarded `es_format_t*`; `id` is `Option<EsOutId>`
    /// so callers can provide the explicit handle or fall back to matching `(cat, fmt.id)`.
    SetEsFmt {
        id: Option<EsOutId>,
        fmt: EsFormat,
    },
    SetNextDisplayTime(VlcTick),
    SetGroupMeta {
        group: i32,
        meta: VlcMeta,
    },
    SetGroupEpg {
        group: i32,
        epg: EpgInfo,
    },
    SetGroupEpgEvent {
        group: i32,
        event: EpgEvent,
    },
    SetEpgTime {
        group: i32,
        epg_time: i64,
    },
    DelGroup(i32),
    SetEsScrambledState {
        group: i32,
        id: EsOutId,
        scrambled: bool,
    },
    Drain,
    IsEmpty,
    SetMeta(VlcMeta),
    PostSubnode(InputItemNode),
    VoutSetMouseEvent {
        id: EsOutId,
        handler: Option<MouseEventHandler>,
    },
    VoutAddOverlay {
        id: EsOutId,
        overlay: SubpictureOverlay,
    },
    VoutDelOverlay {
        id: EsOutId,
        channel: usize,
    },
    SpuSetHighlight {
        id: EsOutId,
        highlight: SpuHighlight,
    },
    /// Private control (`query >= ES_OUT_PRIVATE_START`).
    Private {
        query: u32,
        args: Vec<VlcValue>,
    },
}

impl EsOutControl {
    /// Returns the raw `u32` query code corresponding to this command.
    pub const fn query_code(&self) -> u32 {
        match self {
            Self::SetEs(_) => ES_OUT_SET_ES,
            Self::UnsetEs(_) => ES_OUT_UNSET_ES,
            Self::RestartEs(_) => ES_OUT_RESTART_ES,
            Self::SetEsDefault(_) => ES_OUT_SET_ES_DEFAULT,
            Self::SetEsState { .. } => ES_OUT_SET_ES_STATE,
            Self::GetEsState(_) => ES_OUT_GET_ES_STATE,
            Self::SetEsCatPolicy { .. } => ES_OUT_SET_ES_CAT_POLICY,
            Self::SetGroup(_) => ES_OUT_SET_GROUP,
            Self::SetPcr(_) => ES_OUT_SET_PCR,
            Self::SetGroupPcr { .. } => ES_OUT_SET_GROUP_PCR,
            Self::ResetPcr => ES_OUT_RESET_PCR,
            Self::SetEsFmt { .. } => ES_OUT_SET_ES_FMT,
            Self::SetNextDisplayTime(_) => ES_OUT_SET_NEXT_DISPLAY_TIME,
            Self::SetGroupMeta { .. } => ES_OUT_SET_GROUP_META,
            Self::SetGroupEpg { .. } => ES_OUT_SET_GROUP_EPG,
            Self::SetGroupEpgEvent { .. } => ES_OUT_SET_GROUP_EPG_EVENT,
            Self::SetEpgTime { .. } => ES_OUT_SET_EPG_TIME,
            Self::DelGroup(_) => ES_OUT_DEL_GROUP,
            Self::SetEsScrambledState { .. } => ES_OUT_SET_ES_SCRAMBLED_STATE,
            Self::Drain => ES_OUT_DRAIN,
            Self::IsEmpty => ES_OUT_IS_EMPTY,
            Self::SetMeta(_) => ES_OUT_SET_META,
            Self::PostSubnode(_) => ES_OUT_POST_SUBNODE,
            Self::VoutSetMouseEvent { .. } => ES_OUT_VOUT_SET_MOUSE_EVENT,
            Self::VoutAddOverlay { .. } => ES_OUT_VOUT_ADD_OVERLAY,
            Self::VoutDelOverlay { .. } => ES_OUT_VOUT_DEL_OVERLAY,
            Self::SpuSetHighlight { .. } => ES_OUT_SPU_SET_HIGHLIGHT,
            Self::Private { query, .. } => *query,
        }
    }

    /// Returns the standard [`EsOutQuery`] variant if this is not a custom private query.
    pub const fn query_kind(&self) -> Option<EsOutQuery> {
        EsOutQuery::from_raw(self.query_code())
    }
}

/// Reply returned by [`EsOutCallbacks::control`] for query-style controls.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutControlReply {
    /// Command completed with no output payload.
    Ack,
    /// Reply to [`EsOutControl::GetEsState`].
    EsState(bool),
    /// Reply to [`EsOutControl::IsEmpty`].
    IsEmpty(bool),
    /// Reply to [`EsOutControl::VoutAddOverlay`] (assigned channel ID).
    OverlayChannel(usize),
    /// Generic reply for private controls.
    Value(VlcValue),
}

/// Callback table trait mirroring `struct es_out_callbacks` and `struct es_out_t`.
pub trait EsOutCallbacks {
    fn add(&mut self, source: Option<&InputSource>, fmt: &EsFormat) -> VlcResult<EsOutId>;
    fn send(&mut self, id: EsOutId, block: VlcFrame) -> VlcResult<()>;
    fn del(&mut self, id: EsOutId);
    fn control(
        &mut self,
        source: Option<&InputSource>,
        cmd: EsOutControl,
    ) -> VlcResult<EsOutControlReply>;

    /// Tear down the `es_out` instance (`es_out_callbacks::destroy`).
    fn destroy(&mut self) {}
}

/// Owned `es_out_t` wrapper exposing all inline helper functions from `include/vlc_es_out.h`.
#[derive(Debug)]
pub struct EsOut<C: EsOutCallbacks> {
    cbs: C,
    destroyed: bool,
}

impl<C: EsOutCallbacks> EsOut<C> {
    /// Wrap a callback implementation as an `es_out_t`.
    pub fn new(cbs: C) -> Self {
        Self {
            cbs,
            destroyed: false,
        }
    }

    /// Borrow the underlying callback implementation.
    pub fn inner(&self) -> &C {
        &self.cbs
    }

    /// Mutably borrow the underlying callback implementation.
    pub fn inner_mut(&mut self) -> &mut C {
        &mut self.cbs
    }

    /// Register a new elementary stream (`es_out_Add`).
    pub fn add(&mut self, fmt: &EsFormat) -> VlcResult<EsOutId> {
        self.cbs.add(None, fmt)
    }

    /// Register a new elementary stream bound to an explicit [`InputSource`].
    pub fn add_from_source(&mut self, source: &InputSource, fmt: &EsFormat) -> VlcResult<EsOutId> {
        self.cbs.add(Some(source), fmt)
    }

    /// Remove an elementary stream (`es_out_Del`).
    pub fn del(&mut self, id: EsOutId) {
        self.cbs.del(id);
    }

    /// Send a media frame/block to an elementary stream (`es_out_Send`).
    pub fn send(&mut self, id: EsOutId, block: VlcFrame) -> VlcResult<()> {
        self.cbs.send(id, block)
    }

    /// Dispatch a control command with an optional source (`es_out_vaControl`).
    pub fn va_control(
        &mut self,
        source: Option<&InputSource>,
        cmd: EsOutControl,
    ) -> VlcResult<EsOutControlReply> {
        self.cbs.control(source, cmd)
    }

    /// Dispatch a control command (`es_out_Control`).
    pub fn control(&mut self, cmd: EsOutControl) -> VlcResult<EsOutControlReply> {
        self.cbs.control(None, cmd)
    }

    /// Destroy and consume this `es_out_t` (`es_out_Delete`).
    pub fn delete(mut self) {
        if !self.destroyed {
            self.destroyed = true;
            self.cbs.destroy();
        }
    }

    /// Set PCR for default group 0 (`es_out_SetPCR`).
    pub fn set_pcr(&mut self, pcr: VlcTick) -> VlcResult<()> {
        self.control(EsOutControl::SetPcr(pcr)).map(|_| ())
    }

    /// Set PCR for a specific group (`ES_OUT_SET_GROUP_PCR`).
    pub fn set_group_pcr(&mut self, group: i32, pcr: VlcTick) -> VlcResult<()> {
        self.control(EsOutControl::SetGroupPcr { group, pcr })
            .map(|_| ())
    }

    /// Reset PCR (`es_out_ResetPCR`).
    pub fn reset_pcr(&mut self) -> VlcResult<()> {
        self.control(EsOutControl::ResetPcr).map(|_| ())
    }

    /// Select an ES in its category (`es_out_SetES`).
    pub fn set_es(&mut self, id: EsOutId) -> VlcResult<()> {
        self.control(EsOutControl::SetEs(id)).map(|_| ())
    }

    /// Unset a selected ES (`es_out_UnsetES`).
    pub fn unset_es(&mut self, id: EsOutId) -> VlcResult<()> {
        self.control(EsOutControl::UnsetEs(id)).map(|_| ())
    }

    /// Restart an ES (`es_out_RestartES`).
    pub fn restart_es(&mut self, id: EsOutId) -> VlcResult<()> {
        self.control(EsOutControl::RestartEs(id)).map(|_| ())
    }

    /// Mark an ES as default (`es_out_SetESDefault`).
    pub fn set_es_default(&mut self, id: EsOutId) -> VlcResult<()> {
        self.control(EsOutControl::SetEsDefault(id)).map(|_| ())
    }

    /// Force selection state of an ES without altering other tracks (`es_out_SetESState`).
    pub fn set_es_state(&mut self, id: EsOutId, state: bool) -> VlcResult<()> {
        self.control(EsOutControl::SetEsState {
            id,
            selected: state,
        })
        .map(|_| ())
    }

    /// Update the format of an ES (`es_out_SetESFmt` with explicit handle or format match).
    pub fn set_es_fmt(&mut self, id: Option<EsOutId>, fmt: EsFormat) -> VlcResult<()> {
        self.control(EsOutControl::SetEsFmt { id, fmt }).map(|_| ())
    }

    /// Set the selection policy for an ES category (`es_out_SetESCatPolicy`).
    pub fn set_es_cat_policy(&mut self, cat: EsCategory, policy: EsOutPolicy) -> VlcResult<()> {
        self.control(EsOutControl::SetEsCatPolicy { cat, policy })
            .map(|_| ())
    }

    /// Query whether an ES is currently selected (`es_out_GetESState`).
    pub fn get_es_state(&mut self, id: EsOutId) -> bool {
        match self.control(EsOutControl::GetEsState(id)) {
            Ok(EsOutControlReply::EsState(state)) => state,
            _ => false,
        }
    }

    /// Fallible version of [`EsOut::get_es_state`].
    pub fn try_get_es_state(&mut self, id: EsOutId) -> VlcResult<bool> {
        match self.control(EsOutControl::GetEsState(id))? {
            EsOutControlReply::EsState(state) => Ok(state),
            _ => Err(VlcError::Generic(
                "unexpected reply for ES_OUT_GET_ES_STATE".to_string(),
            )),
        }
    }

    /// Set preroll display threshold (`es_out_SetNextDisplayTime`).
    pub fn set_next_display_time(&mut self, ndt: VlcTick) -> VlcResult<()> {
        self.control(EsOutControl::SetNextDisplayTime(ndt))
            .map(|_| ())
    }

    /// Set global metadata (`es_out_SetMeta` / `es_out_ControlSetMeta`).
    pub fn set_meta(&mut self, meta: VlcMeta) -> VlcResult<()> {
        self.control(EsOutControl::SetMeta(meta)).map(|_| ())
    }

    /// Alias matching `#define es_out_ControlSetMeta es_out_SetMeta`.
    pub fn control_set_meta(&mut self, meta: VlcMeta) -> VlcResult<()> {
        self.set_meta(meta)
    }

    /// Select active program group (`ES_OUT_SET_GROUP`).
    pub fn set_group(&mut self, group: i32) -> VlcResult<()> {
        self.control(EsOutControl::SetGroup(group)).map(|_| ())
    }

    /// Delete a program group (`ES_OUT_DEL_GROUP`).
    pub fn del_group(&mut self, group: i32) -> VlcResult<()> {
        self.control(EsOutControl::DelGroup(group)).map(|_| ())
    }

    /// Set metadata for a specific group (`ES_OUT_SET_GROUP_META`).
    pub fn set_group_meta(&mut self, group: i32, meta: VlcMeta) -> VlcResult<()> {
        self.control(EsOutControl::SetGroupMeta { group, meta })
            .map(|_| ())
    }

    /// Set EPG for a specific group (`ES_OUT_SET_GROUP_EPG`).
    pub fn set_group_epg(&mut self, group: i32, epg: EpgInfo) -> VlcResult<()> {
        self.control(EsOutControl::SetGroupEpg { group, epg })
            .map(|_| ())
    }

    /// Update a single EPG event for a specific group (`ES_OUT_SET_GROUP_EPG_EVENT`).
    pub fn set_group_epg_event(&mut self, group: i32, event: EpgEvent) -> VlcResult<()> {
        self.control(EsOutControl::SetGroupEpgEvent { group, event })
            .map(|_| ())
    }

    /// Set EPG reference timestamp for a group (`ES_OUT_SET_EPG_TIME`).
    pub fn set_epg_time(&mut self, group: i32, epg_time: i64) -> VlcResult<()> {
        self.control(EsOutControl::SetEpgTime { group, epg_time })
            .map(|_| ())
    }

    /// Mark an ES scrambled/unscrambled (`ES_OUT_SET_ES_SCRAMBLED_STATE`).
    pub fn set_es_scrambled_state(
        &mut self,
        group: i32,
        id: EsOutId,
        scrambled: bool,
    ) -> VlcResult<()> {
        self.control(EsOutControl::SetEsScrambledState {
            group,
            id,
            scrambled,
        })
        .map(|_| ())
    }

    /// Drain buffered frames immediately (`ES_OUT_DRAIN`).
    pub fn drain(&mut self) -> VlcResult<()> {
        self.control(EsOutControl::Drain).map(|_| ())
    }

    /// Query whether no buffered data remains (`ES_OUT_IS_EMPTY`).
    pub fn is_empty(&mut self) -> VlcResult<bool> {
        match self.control(EsOutControl::IsEmpty)? {
            EsOutControlReply::IsEmpty(empty) => Ok(empty),
            _ => Err(VlcError::Generic(
                "unexpected reply for ES_OUT_IS_EMPTY".to_string(),
            )),
        }
    }

    /// Post a sub-item tree node (`ES_OUT_POST_SUBNODE`).
    pub fn post_subnode(&mut self, node: InputItemNode) -> VlcResult<()> {
        self.control(EsOutControl::PostSubnode(node)).map(|_| ())
    }

    /// Register or clear a video ES mouse event callback (`ES_OUT_VOUT_SET_MOUSE_EVENT`).
    pub fn vout_set_mouse_event(
        &mut self,
        id: EsOutId,
        handler: Option<MouseEventHandler>,
    ) -> VlcResult<()> {
        self.control(EsOutControl::VoutSetMouseEvent { id, handler })
            .map(|_| ())
    }

    /// Add a subpicture overlay to a video ES (`ES_OUT_VOUT_ADD_OVERLAY`).
    pub fn vout_add_overlay(
        &mut self,
        id: EsOutId,
        overlay: SubpictureOverlay,
    ) -> VlcResult<usize> {
        match self.control(EsOutControl::VoutAddOverlay { id, overlay })? {
            EsOutControlReply::OverlayChannel(ch) => Ok(ch),
            _ => Err(VlcError::Generic(
                "unexpected reply for ES_OUT_VOUT_ADD_OVERLAY".to_string(),
            )),
        }
    }

    /// Remove a subpicture overlay from a video ES (`ES_OUT_VOUT_DEL_OVERLAY`).
    pub fn vout_del_overlay(&mut self, id: EsOutId, channel: usize) -> VlcResult<()> {
        self.control(EsOutControl::VoutDelOverlay { id, channel })
            .map(|_| ())
    }

    /// Set SPU highlight rectangle and palette (`ES_OUT_SPU_SET_HIGHLIGHT`).
    pub fn spu_set_highlight(&mut self, id: EsOutId, highlight: SpuHighlight) -> VlcResult<()> {
        self.control(EsOutControl::SpuSetHighlight { id, highlight })
            .map(|_| ())
    }
}

impl<C: EsOutCallbacks> Drop for EsOut<C> {
    fn drop(&mut self) {
        if !self.destroyed {
            self.destroyed = true;
            self.cbs.destroy();
        }
    }
}

/// Per-track state managed by [`SimpleEsOut`].
#[derive(Debug, Clone)]
pub struct EsTrackState {
    pub id: EsOutId,
    pub source: Option<InputSource>,
    pub fmt: EsFormat,
    pub selected: bool,
    pub default: bool,
    pub scrambled: bool,
    pub restart_count: u64,
    pub queued_frames: Vec<VlcFrame>,
    pub mouse_handler: Option<MouseEventHandler>,
    pub overlays: BTreeMap<usize, SubpictureOverlay>,
    pub spu_highlight: Option<SpuHighlight>,
}

/// Per-group state managed by [`SimpleEsOut`].
#[derive(Debug, Clone, Default)]
pub struct EsGroupState {
    pub group_id: i32,
    pub pcr: VlcTick,
    pub meta: VlcMeta,
    pub epg: Option<EpgInfo>,
    pub epg_time: Option<i64>,
}

/// Reference in-memory implementation of [`EsOutCallbacks`] enforcing VLC's
/// selection policies, group PCR tracking, preroll threshold, overlays, and drain semantics.
#[derive(Debug, Default)]
pub struct SimpleEsOut {
    next_id: u64,
    next_overlay_channel: usize,
    active_group: i32,
    next_display_time: VlcTick,
    global_meta: VlcMeta,
    policies: HashMap<EsCategory, EsOutPolicy>,
    tracks: BTreeMap<EsOutId, EsTrackState>,
    groups: BTreeMap<i32, EsGroupState>,
    subnodes: Vec<InputItemNode>,
    destroyed: bool,
}

impl SimpleEsOut {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            next_overlay_channel: 1,
            ..Self::default()
        }
    }

    pub fn active_group(&self) -> i32 {
        self.active_group
    }

    pub fn next_display_time(&self) -> VlcTick {
        self.next_display_time
    }

    pub fn global_meta(&self) -> &VlcMeta {
        &self.global_meta
    }

    pub fn policy_for(&self, cat: EsCategory) -> EsOutPolicy {
        self.policies.get(&cat).copied().unwrap_or_default()
    }

    pub fn track(&self, id: EsOutId) -> Option<&EsTrackState> {
        self.tracks.get(&id)
    }

    pub fn group(&self, group_id: i32) -> Option<&EsGroupState> {
        self.groups.get(&group_id)
    }

    pub fn subnodes(&self) -> &[InputItemNode] {
        &self.subnodes
    }

    pub fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    fn resolve_fmt_target(&self, id: Option<EsOutId>, fmt: &EsFormat) -> Option<EsOutId> {
        if let Some(explicit) = id {
            if self.tracks.contains_key(&explicit) {
                return Some(explicit);
            }
            return None;
        }
        self.tracks
            .values()
            .find(|t| t.fmt.cat == fmt.cat && t.fmt.id == fmt.id)
            .map(|t| t.id)
    }

    fn ensure_group_mut(&mut self, group_id: i32) -> &mut EsGroupState {
        self.groups.entry(group_id).or_insert_with(|| EsGroupState {
            group_id,
            pcr: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
            epg: None,
            epg_time: None,
        })
    }
}

impl EsOutCallbacks for SimpleEsOut {
    fn add(&mut self, source: Option<&InputSource>, fmt: &EsFormat) -> VlcResult<EsOutId> {
        let id = EsOutId::new(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.ensure_group_mut(fmt.group);

        let cat = fmt.cat;
        let policy = self.policy_for(cat);
        let any_selected_in_cat = self
            .tracks
            .values()
            .any(|t| t.fmt.cat == cat && t.selected);

        let auto_select = match policy {
            EsOutPolicy::Exclusive | EsOutPolicy::Auto => !any_selected_in_cat,
            EsOutPolicy::Simultaneous => true,
        };

        self.tracks.insert(
            id,
            EsTrackState {
                id,
                source: source.cloned(),
                fmt: fmt.clone(),
                selected: auto_select,
                default: false,
                scrambled: false,
                restart_count: 0,
                queued_frames: Vec::new(),
                mouse_handler: None,
                overlays: BTreeMap::new(),
                spu_highlight: None,
            },
        );
        Ok(id)
    }

    fn send(&mut self, id: EsOutId, block: VlcFrame) -> VlcResult<()> {
        let track = self
            .tracks
            .get_mut(&id)
            .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
        if track.selected {
            track.queued_frames.push(block);
        }
        Ok(())
    }

    fn del(&mut self, id: EsOutId) {
        self.tracks.remove(&id);
    }

    fn control(
        &mut self,
        _source: Option<&InputSource>,
        cmd: EsOutControl,
    ) -> VlcResult<EsOutControlReply> {
        match cmd {
            EsOutControl::SetEs(id) => {
                let target = self
                    .tracks
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                let cat = target.fmt.cat;
                let policy = self.policy_for(cat);
                if matches!(policy, EsOutPolicy::Exclusive | EsOutPolicy::Auto) {
                    for track in self.tracks.values_mut() {
                        if track.fmt.cat == cat {
                            track.selected = track.id == id;
                        }
                    }
                } else if let Some(track) = self.tracks.get_mut(&id) {
                    track.selected = true;
                }
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::UnsetEs(id) => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                if !track.selected {
                    return Err(VlcError::InvalidArg("ES is not currently selected".to_string()));
                }
                track.selected = false;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::RestartEs(id) => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                track.restart_count = track.restart_count.saturating_add(1);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetEsDefault(id) => {
                let cat = self
                    .tracks
                    .get(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?
                    .fmt
                    .cat;
                for track in self.tracks.values_mut() {
                    if track.fmt.cat == cat {
                        track.default = track.id == id;
                    }
                }
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetEsState { id, selected } => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                track.selected = selected;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::GetEsState(id) => {
                let selected = self.tracks.get(&id).map(|t| t.selected).unwrap_or(false);
                Ok(EsOutControlReply::EsState(selected))
            }
            EsOutControl::SetEsCatPolicy { cat, policy } => {
                self.policies.insert(cat, policy);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetGroup(group) => {
                self.active_group = group;
                self.ensure_group_mut(group);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetPcr(pcr) => {
                self.ensure_group_mut(0).pcr = pcr;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetGroupPcr { group, pcr } => {
                self.ensure_group_mut(group).pcr = pcr;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::ResetPcr => {
                for g in self.groups.values_mut() {
                    g.pcr = VLC_TICK_INVALID;
                }
                self.next_display_time = VLC_TICK_INVALID;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetEsFmt { id, fmt } => {
                let target_id = self
                    .resolve_fmt_target(id, &fmt)
                    .ok_or_else(|| VlcError::NotFound("matching ES track not found".to_string()))?;
                let track = self.tracks.get_mut(&target_id).ok_or_else(|| {
                    VlcError::NotFound(format!("unknown ES id {}", target_id.get()))
                })?;
                if track.fmt.cat != fmt.cat || track.fmt.id != fmt.id {
                    return Err(VlcError::InvalidArg(
                        "ES_OUT_SET_ES_FMT requires same category and id".to_string(),
                    ));
                }
                track.queued_frames.clear();
                track.fmt = fmt;
                track.restart_count = track.restart_count.saturating_add(1);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetNextDisplayTime(ndt) => {
                self.next_display_time = ndt;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetGroupMeta { group, meta } => {
                self.ensure_group_mut(group).meta = meta;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetGroupEpg { group, epg } => {
                self.ensure_group_mut(group).epg = Some(epg);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetGroupEpgEvent { group, event } => {
                let g = self.ensure_group_mut(group);
                match &mut g.epg {
                    Some(epg) => {
                        if let Some(existing) = epg.events.iter_mut().find(|e| e.id == event.id) {
                            *existing = event;
                        } else {
                            epg.events.push(event);
                        }
                    }
                    None => {
                        let mut epg = EpgInfo::new(0, 0, format!("Group {group}"));
                        epg.events.push(event);
                        g.epg = Some(epg);
                    }
                }
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetEpgTime { group, epg_time } => {
                self.ensure_group_mut(group).epg_time = Some(epg_time);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::DelGroup(group) => {
                self.groups.remove(&group);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SetEsScrambledState {
                group: _,
                id,
                scrambled,
            } => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                track.scrambled = scrambled;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::Drain => {
                for track in self.tracks.values_mut() {
                    track.queued_frames.clear();
                }
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::IsEmpty => {
                let empty = self.tracks.values().all(|t| t.queued_frames.is_empty());
                Ok(EsOutControlReply::IsEmpty(empty))
            }
            EsOutControl::SetMeta(meta) => {
                self.global_meta = meta;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::PostSubnode(node) => {
                self.subnodes.push(node);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::VoutSetMouseEvent { id, handler } => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                if track.fmt.cat != EsCategory::Video {
                    return Err(VlcError::InvalidArg(
                        "VoutSetMouseEvent requires a video ES".to_string(),
                    ));
                }
                track.mouse_handler = handler;
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::VoutAddOverlay { id, overlay } => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                if track.fmt.cat != EsCategory::Video {
                    return Err(VlcError::InvalidArg(
                        "VoutAddOverlay requires a video ES".to_string(),
                    ));
                }
                let channel = self.next_overlay_channel;
                self.next_overlay_channel = self.next_overlay_channel.saturating_add(1);
                track.overlays.insert(channel, overlay);
                Ok(EsOutControlReply::OverlayChannel(channel))
            }
            EsOutControl::VoutDelOverlay { id, channel } => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                if track.overlays.remove(&channel).is_none() {
                    return Err(VlcError::NotFound(format!(
                        "unknown overlay channel {channel}"
                    )));
                }
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::SpuSetHighlight { id, highlight } => {
                let track = self
                    .tracks
                    .get_mut(&id)
                    .ok_or_else(|| VlcError::NotFound(format!("unknown ES id {}", id.get())))?;
                if track.fmt.cat != EsCategory::Spu {
                    return Err(VlcError::InvalidArg(
                        "SpuSetHighlight requires an SPU ES".to_string(),
                    ));
                }
                track.spu_highlight = Some(highlight);
                Ok(EsOutControlReply::Ack)
            }
            EsOutControl::Private { query, .. } => {
                if !EsOutQuery::is_private(query) {
                    return Err(VlcError::InvalidArg(format!(
                        "query 0x{query:x} is below ES_OUT_PRIVATE_START"
                    )));
                }
                Err(VlcError::Unsupported(format!(
                    "private query 0x{query:x} not handled"
                )))
            }
        }
    }

    fn destroy(&mut self) {
        self.destroyed = true;
        self.tracks.clear();
        self.groups.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_codes_and_policies_match_upstream() {
        assert_eq!(ES_OUT_SET_ES, 0);
        assert_eq!(ES_OUT_SET_PCR, 8);
        assert_eq!(ES_OUT_SPU_SET_HIGHLIGHT, 26);
        assert_eq!(ES_OUT_PRIVATE_START, 0x10000);
        assert_eq!(EsOutQuery::from_raw(0), Some(EsOutQuery::SetEs));
        assert_eq!(
            EsOutQuery::from_raw(26),
            Some(EsOutQuery::SpuSetHighlight)
        );
        assert_eq!(EsOutQuery::from_raw(0x10000), Some(EsOutQuery::PrivateStart));
        assert!(EsOutQuery::is_private(0x10001));
        assert!(!EsOutQuery::is_private(26));

        assert_eq!(EsOutPolicy::from_raw(0), Some(ES_OUT_ES_POLICY_EXCLUSIVE));
        assert_eq!(
            EsOutPolicy::from_raw(1),
            Some(ES_OUT_ES_POLICY_SIMULTANEOUS)
        );
        assert_eq!(EsOutPolicy::from_raw(2), Some(ES_OUT_ES_POLICY_AUTO));
        assert_eq!(EsOutPolicy::from_raw(3), None);
    }

    #[test]
    fn es_selection_policies_and_forced_state() {
        let mut out = EsOut::new(SimpleEsOut::new());
        let mut a1_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        a1_fmt.id = 1;
        let mut a2_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"ac3 "));
        a2_fmt.id = 2;

        let a1 = out.add(&a1_fmt).unwrap();
        let a2 = out.add(&a2_fmt).unwrap();
        // Exclusive default selects first track only.
        assert!(out.get_es_state(a1));
        assert!(!out.get_es_state(a2));

        // SetES switches exclusive selection.
        out.set_es(a2).unwrap();
        assert!(!out.get_es_state(a1));
        assert!(out.get_es_state(a2));

        // SetESState forces selection without disturbing other ES.
        out.set_es_state(a1, true).unwrap();
        assert!(out.get_es_state(a1));
        assert!(out.get_es_state(a2));

        // Simultaneous policy selects newly added tracks automatically.
        out.set_es_cat_policy(EsCategory::Spu, EsOutPolicy::Simultaneous)
            .unwrap();
        let s1 = out
            .add(&EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt")))
            .unwrap();
        let s2 = out
            .add(&EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"spu ")))
            .unwrap();
        assert!(out.get_es_state(s1));
        assert!(out.get_es_state(s2));
    }

    #[test]
    fn pcr_frames_drain_and_is_empty() {
        let mut out = EsOut::new(SimpleEsOut::new());
        let mut v_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        v_fmt.id = 10;
        let vid = out.add(&v_fmt).unwrap();

        assert!(out.is_empty().unwrap());
        out.set_pcr(vlc_tick_from_ms(100)).unwrap();
        out.set_next_display_time(vlc_tick_from_ms(50)).unwrap();
        assert_eq!(out.inner().group(0).unwrap().pcr, vlc_tick_from_ms(100));
        assert_eq!(out.inner().next_display_time(), vlc_tick_from_ms(50));

        out.send(vid, VlcFrame::new(vec![0, 0, 0, 1])).unwrap();
        assert!(!out.is_empty().unwrap());

        out.drain().unwrap();
        assert!(out.is_empty().unwrap());

        out.reset_pcr().unwrap();
        assert_eq!(out.inner().group(0).unwrap().pcr, VLC_TICK_INVALID);
        assert_eq!(out.inner().next_display_time(), VLC_TICK_INVALID);
    }

    #[test]
    fn fmt_update_metadata_overlays_and_highlight_validation() {
        let mut out = EsOut::new(SimpleEsOut::new());
        let mut v_fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        v_fmt.id = 1;
        let vid = out.add(&v_fmt).unwrap();

        let mut s_fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"spu "));
        s_fmt.id = 2;
        let spu = out.add(&s_fmt).unwrap();

        // Update format on matching category + id.
        let mut v_fmt_new = v_fmt.clone();
        v_fmt_new.bitrate = 4_000_000;
        out.set_es_fmt(Some(vid), v_fmt_new).unwrap();
        assert_eq!(out.inner().track(vid).unwrap().fmt.bitrate, 4_000_000);
        assert_eq!(out.inner().track(vid).unwrap().restart_count, 1);

        // Mismatched category must fail.
        let bad_fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        assert!(out.set_es_fmt(Some(vid), bad_fmt).is_err());

        // Overlay on video ES succeeds, on SPU ES fails.
        let ch = out
            .vout_add_overlay(vid, SubpictureOverlay::default())
            .unwrap();
        assert!(out.vout_add_overlay(spu, SubpictureOverlay::default()).is_err());
        out.vout_del_overlay(vid, ch).unwrap();
        assert!(out.vout_del_overlay(vid, ch).is_err());

        // Highlight on SPU ES succeeds, on video ES fails.
        let hl = SpuHighlight {
            x_start: 10,
            x_end: 100,
            y_start: 20,
            y_end: 60,
            palette: [0xff0000ff, 0x00ff00ff, 0x0000ffff, 0xffffffff],
        };
        out.spu_set_highlight(spu, hl).unwrap();
        assert!(out.spu_set_highlight(vid, hl).is_err());

        // Metadata and EPG.
        let mut meta = VlcMeta::new();
        meta.set("title", "MediaStrike Test");
        out.control_set_meta(meta).unwrap();
        assert_eq!(out.inner().global_meta().get("title"), Some("MediaStrike Test"));

        out.set_group_epg_event(1, EpgEvent::new(7, 1000, 1800, "News"))
            .unwrap();
        assert_eq!(out.inner().group(1).unwrap().epg.as_ref().unwrap().events.len(), 1);
    }

    #[test]
    fn delete_invokes_destroy() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct DestroyTracker {
            inner: SimpleEsOut,
            destroyed_calls: Arc<AtomicUsize>,
        }

        impl EsOutCallbacks for DestroyTracker {
            fn add(&mut self, source: Option<&InputSource>, fmt: &EsFormat) -> VlcResult<EsOutId> {
                self.inner.add(source, fmt)
            }
            fn send(&mut self, id: EsOutId, block: VlcFrame) -> VlcResult<()> {
                self.inner.send(id, block)
            }
            fn del(&mut self, id: EsOutId) {
                self.inner.del(id);
            }
            fn control(
                &mut self,
                source: Option<&InputSource>,
                cmd: EsOutControl,
            ) -> VlcResult<EsOutControlReply> {
                self.inner.control(source, cmd)
            }
            fn destroy(&mut self) {
                self.destroyed_calls.fetch_add(1, Ordering::SeqCst);
                self.inner.destroy();
            }
        }

        let calls = Arc::new(AtomicUsize::new(0));
        let out = EsOut::new(DestroyTracker {
            inner: SimpleEsOut::new(),
            destroyed_calls: Arc::clone(&calls),
        });
        out.delete();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
