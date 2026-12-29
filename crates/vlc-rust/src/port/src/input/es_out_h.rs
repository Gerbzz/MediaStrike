//! Pure-Rust port of `videolan/vlc` `src/input/es_out.h` (Input `es_out` interface & private controls).
//!
//! Copyright (C) 1998-2008 VLC authors and VideoLAN
//! Copyright (C) 2008 Laurent Aimar
//!
//! Upstream file: `src/input/es_out.h`
//! License: LGPL-2.1-or-later

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// First query value reserved for private input `es_out` controls (`ES_OUT_PRIVATE_START` in `vlc_es_out.h`).
pub const ES_OUT_PRIVATE_START: u32 = 0x10000;

/// Public `es_out` query code for emptiness check (`ES_OUT_IS_EMPTY` in `vlc_es_out.h`).
pub const ES_OUT_IS_EMPTY: u32 = 20;

/// Input thread kind (`enum input_type` from `src/input/input_internal.h`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputType {
    #[default]
    Playback = 0,
    Preparsing = 1,
    Thumbnailing = 2,
}

/// Elementary stream output selection mode (`enum es_out_mode_e`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutMode {
    /// Do not select anything (`ES_OUT_MODE_NONE`).
    #[default]
    None = 0,
    /// Select all streams, e.g. for stream output (`ES_OUT_MODE_ALL`).
    All = 1,
    /// Select best audio/video or follow track variables (`ES_OUT_MODE_AUTO`).
    Auto = 2,
    /// Select programs specified after `--programs` (`ES_OUT_MODE_PARTIAL`).
    Partial = 3,
    /// Mark the `es_out` as dead (`ES_OUT_MODE_END`).
    End = 4,
}

impl TryFrom<i32> for EsOutMode {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::All),
            2 => Ok(Self::Auto),
            3 => Ok(Self::Partial),
            4 => Ok(Self::End),
            _ => Err(VlcError::InvalidArg(format!("invalid es_out_mode_e: {value}"))),
        }
    }
}

impl fmt::Display for EsOutMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::None => "none",
            Self::All => "all",
            Self::Auto => "auto",
            Self::Partial => "partial",
            Self::End => "end",
        };
        f.write_str(name)
    }
}

/// Private `es_out` control query identifiers (`enum es_out_query_private_e`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EsOutPrivateQuery {
    SetMode = ES_OUT_PRIVATE_START,
    SetEs = ES_OUT_PRIVATE_START + 1,
    UnsetEs = ES_OUT_PRIVATE_START + 2,
    RestartEs = ES_OUT_PRIVATE_START + 3,
    GetWakeUp = ES_OUT_PRIVATE_START + 4,
    SetEsList = ES_OUT_PRIVATE_START + 5,
    SetEsCatIds = ES_OUT_PRIVATE_START + 6,
    StopAllEs = ES_OUT_PRIVATE_START + 7,
    StartAllEs = ES_OUT_PRIVATE_START + 8,
    GetBuffering = ES_OUT_PRIVATE_START + 9,
    SetEsDelay = ES_OUT_PRIVATE_START + 10,
    SetDelay = ES_OUT_PRIVATE_START + 11,
    SetRecordState = ES_OUT_PRIVATE_START + 12,
    SetPauseState = ES_OUT_PRIVATE_START + 13,
    SetRebufferState = ES_OUT_PRIVATE_START + 14,
    SetRate = ES_OUT_PRIVATE_START + 15,
    ResetPcrFramePrev = ES_OUT_PRIVATE_START + 16,
    SetFrameNext = ES_OUT_PRIVATE_START + 17,
    SetFramePrevious = ES_OUT_PRIVATE_START + 18,
    SetTimes = ES_OUT_PRIVATE_START + 19,
    SetJitter = ES_OUT_PRIVATE_START + 20,
    GetGroupForced = ES_OUT_PRIVATE_START + 21,
    SetEos = ES_OUT_PRIVATE_START + 22,
    FadeOut = ES_OUT_PRIVATE_START + 23,
    SetVbiPage = ES_OUT_PRIVATE_START + 24,
    SetVbiTransparency = ES_OUT_PRIVATE_START + 25,
}

impl EsOutPrivateQuery {
    /// Numeric query code matching `enum es_out_query_private_e`.
    pub const fn code(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for EsOutPrivateQuery {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            x if x == Self::SetMode as u32 => Ok(Self::SetMode),
            x if x == Self::SetEs as u32 => Ok(Self::SetEs),
            x if x == Self::UnsetEs as u32 => Ok(Self::UnsetEs),
            x if x == Self::RestartEs as u32 => Ok(Self::RestartEs),
            x if x == Self::GetWakeUp as u32 => Ok(Self::GetWakeUp),
            x if x == Self::SetEsList as u32 => Ok(Self::SetEsList),
            x if x == Self::SetEsCatIds as u32 => Ok(Self::SetEsCatIds),
            x if x == Self::StopAllEs as u32 => Ok(Self::StopAllEs),
            x if x == Self::StartAllEs as u32 => Ok(Self::StartAllEs),
            x if x == Self::GetBuffering as u32 => Ok(Self::GetBuffering),
            x if x == Self::SetEsDelay as u32 => Ok(Self::SetEsDelay),
            x if x == Self::SetDelay as u32 => Ok(Self::SetDelay),
            x if x == Self::SetRecordState as u32 => Ok(Self::SetRecordState),
            x if x == Self::SetPauseState as u32 => Ok(Self::SetPauseState),
            x if x == Self::SetRebufferState as u32 => Ok(Self::SetRebufferState),
            x if x == Self::SetRate as u32 => Ok(Self::SetRate),
            x if x == Self::ResetPcrFramePrev as u32 => Ok(Self::ResetPcrFramePrev),
            x if x == Self::SetFrameNext as u32 => Ok(Self::SetFrameNext),
            x if x == Self::SetFramePrevious as u32 => Ok(Self::SetFramePrevious),
            x if x == Self::SetTimes as u32 => Ok(Self::SetTimes),
            x if x == Self::SetJitter as u32 => Ok(Self::SetJitter),
            x if x == Self::GetGroupForced as u32 => Ok(Self::GetGroupForced),
            x if x == Self::SetEos as u32 => Ok(Self::SetEos),
            x if x == Self::FadeOut as u32 => Ok(Self::FadeOut),
            x if x == Self::SetVbiPage as u32 => Ok(Self::SetVbiPage),
            x if x == Self::SetVbiTransparency as u32 => Ok(Self::SetVbiTransparency),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown es_out_query_private_e code: 0x{value:x}"
            ))),
        }
    }
}

/// Identifier of an input source (`input_source_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct InputSource {
    pub id: u64,
    pub mrl: String,
    pub is_main: bool,
}

impl InputSource {
    pub fn new(id: u64, mrl: impl Into<String>, is_main: bool) -> Self {
        Self {
            id,
            mrl: mrl.into(),
            is_main,
        }
    }
}

/// Output handle for an elementary stream (`es_out_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EsOutId(pub u64);

/// Elementary stream identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    pub id: u64,
    pub string_id: String,
    pub category: EsCategory,
    pub group: i32,
    pub out_id: Option<EsOutId>,
    pub source: Option<InputSource>,
}

impl VlcEsId {
    pub fn new(
        id: u64,
        string_id: impl Into<String>,
        category: EsCategory,
        group: i32,
    ) -> Self {
        Self {
            id,
            string_id: string_id.into(),
            category,
            group,
            out_id: Some(EsOutId(id)),
            source: None,
        }
    }

    pub fn with_source(mut self, source: InputSource) -> Self {
        self.source = Some(source);
        self
    }

    pub fn with_out_id(mut self, out_id: Option<EsOutId>) -> Self {
        self.out_id = out_id;
        self
    }
}

/// Returns the underlying `es_out_id_t` associated with `id` (`vlc_es_id_get_out`).
pub fn vlc_es_id_get_out(id: &VlcEsId) -> Option<EsOutId> {
    id.out_id
}

/// Returns the originating `input_source_t` associated with `id` (`vlc_es_id_GetSource`).
pub fn vlc_es_id_get_source(id: &VlcEsId) -> Option<&InputSource> {
    id.source.as_ref()
}

/// Opaque saved ES selection state returned by `ES_OUT_PRIV_STOP_ALL_ES`
/// and consumed by `ES_OUT_PRIV_START_ALL_ES`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsOutStoppedContext {
    pub stopped_ids: Vec<VlcEsId>,
}

/// Timing snapshot passed to `ES_OUT_PRIV_SET_TIMES`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EsOutTimes {
    pub position: f64,
    pub time: VlcTick,
    pub normal_time: VlcTick,
    pub length: VlcTick,
    pub live: bool,
}

impl Default for EsOutTimes {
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

/// Jitter & clock-averaging parameters passed to `ES_OUT_PRIV_SET_JITTER`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsOutJitter {
    pub pts_delay: VlcTick,
    pub pts_jitter: VlcTick,
    pub cr_average: i32,
}

/// Type-safe representation of private control arguments replacing `va_list`.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutPrivControl<'a> {
    SetMode(EsOutMode),
    SetEs(&'a VlcEsId),
    UnsetEs(&'a VlcEsId),
    RestartEs(&'a VlcEsId),
    GetWakeUp,
    SetEsList {
        category: EsCategory,
        ids: &'a [VlcEsId],
    },
    SetEsCatIds {
        category: EsCategory,
        str_ids: &'a str,
    },
    StopAllEs,
    StartAllEs(EsOutStoppedContext),
    GetBuffering,
    SetEsDelay {
        es: &'a VlcEsId,
        delay: VlcTick,
    },
    SetDelay {
        category: EsCategory,
        delay: VlcTick,
    },
    SetRecordState {
        record: bool,
        dir_path: Option<&'a str>,
    },
    SetPauseState {
        source_paused: bool,
        paused: bool,
        date: VlcTick,
    },
    SetRebufferState {
        rebuffering: bool,
        date: VlcTick,
    },
    SetRate {
        source_rate: f64,
        rate: f64,
    },
    ResetPcrFramePrev {
        buffering_duration: VlcTick,
    },
    SetFrameNext,
    SetFramePrevious,
    SetTimes(EsOutTimes),
    SetJitter(EsOutJitter),
    GetGroupForced,
    SetEos,
    FadeOut,
    SetVbiPage {
        es: &'a VlcEsId,
        page: u32,
    },
    SetVbiTransparency {
        es: &'a VlcEsId,
        enabled: bool,
    },
}

impl EsOutPrivControl<'_> {
    /// Returns the corresponding `EsOutPrivateQuery` discriminant.
    pub const fn query(&self) -> EsOutPrivateQuery {
        match self {
            Self::SetMode(_) => EsOutPrivateQuery::SetMode,
            Self::SetEs(_) => EsOutPrivateQuery::SetEs,
            Self::UnsetEs(_) => EsOutPrivateQuery::UnsetEs,
            Self::RestartEs(_) => EsOutPrivateQuery::RestartEs,
            Self::GetWakeUp => EsOutPrivateQuery::GetWakeUp,
            Self::SetEsList { .. } => EsOutPrivateQuery::SetEsList,
            Self::SetEsCatIds { .. } => EsOutPrivateQuery::SetEsCatIds,
            Self::StopAllEs => EsOutPrivateQuery::StopAllEs,
            Self::StartAllEs(_) => EsOutPrivateQuery::StartAllEs,
            Self::GetBuffering => EsOutPrivateQuery::GetBuffering,
            Self::SetEsDelay { .. } => EsOutPrivateQuery::SetEsDelay,
            Self::SetDelay { .. } => EsOutPrivateQuery::SetDelay,
            Self::SetRecordState { .. } => EsOutPrivateQuery::SetRecordState,
            Self::SetPauseState { .. } => EsOutPrivateQuery::SetPauseState,
            Self::SetRebufferState { .. } => EsOutPrivateQuery::SetRebufferState,
            Self::SetRate { .. } => EsOutPrivateQuery::SetRate,
            Self::ResetPcrFramePrev { .. } => EsOutPrivateQuery::ResetPcrFramePrev,
            Self::SetFrameNext => EsOutPrivateQuery::SetFrameNext,
            Self::SetFramePrevious => EsOutPrivateQuery::SetFramePrevious,
            Self::SetTimes(_) => EsOutPrivateQuery::SetTimes,
            Self::SetJitter(_) => EsOutPrivateQuery::SetJitter,
            Self::GetGroupForced => EsOutPrivateQuery::GetGroupForced,
            Self::SetEos => EsOutPrivateQuery::SetEos,
            Self::FadeOut => EsOutPrivateQuery::FadeOut,
            Self::SetVbiPage { .. } => EsOutPrivateQuery::SetVbiPage,
            Self::SetVbiTransparency { .. } => EsOutPrivateQuery::SetVbiTransparency,
        }
    }
}

/// Typed result payload returned by [`VlcInputEsOutOps::priv_control`].
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutPrivResponse {
    Ack,
    WakeUp(VlcTick),
    StoppedContext(EsOutStoppedContext),
    Buffering(bool),
    GroupForced(i32),
}

/// Monotonic VLC tick clock (`vlc_tick_now()`) backed by a process-wide anchor.
pub fn vlc_tick_now() -> VlcTick {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = EPOCH.get_or_init(Instant::now);
    let micros = epoch.elapsed().as_micros();
    let clamped = micros.min(i64::MAX as u128 - VLC_TICK_0 as u128) as i64;
    VLC_TICK_0 + clamped
}

/// Base `es_out_t` contract referenced by `struct vlc_input_es_out`.
pub trait EsOutBase {
    /// Returns whether the `es_out` has no remaining data to play (`ES_OUT_IS_EMPTY`).
    fn is_empty(&self) -> VlcResult<bool>;

    /// Releases resources owned by this `es_out` (`es_out_Delete`).
    fn destroy(&mut self);
}

/// Private input `es_out` operations (`struct vlc_input_es_out_ops`).
pub trait VlcInputEsOutOps: EsOutBase {
    /// Executes a private control command, optionally scoped to an `input_source_t`.
    fn priv_control(
        &mut self,
        source: Option<&InputSource>,
        cmd: EsOutPrivControl<'_>,
    ) -> VlcResult<EsOutPrivResponse>;
}

/// Wrapper pairing an `EsOutBase` + `VlcInputEsOutOps` implementation (`struct vlc_input_es_out`),
/// exposing the exact inline helper methods from `src/input/es_out.h`.
#[derive(Debug)]
pub struct VlcInputEsOut<T: VlcInputEsOutOps> {
    pub inner: T,
}

impl<T: VlcInputEsOutOps> VlcInputEsOut<T> {
    pub fn new(inner: T) -> Self {
        Self { inner }
    }

    /// `es_out_vaPrivControl` / `es_out_PrivControl` with `source = None`.
    pub fn es_out_priv_control(&mut self, cmd: EsOutPrivControl<'_>) -> VlcResult<EsOutPrivResponse> {
        self.inner.priv_control(None, cmd)
    }

    /// `es_out_SetMode`
    pub fn es_out_set_mode(&mut self, mode: EsOutMode) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetMode(mode))?;
        Ok(())
    }

    /// `es_out_SetEs`
    pub fn es_out_set_es(&mut self, id: &VlcEsId) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetEs(id))?;
        Ok(())
    }

    /// `es_out_UnsetEs`
    pub fn es_out_unset_es(&mut self, id: &VlcEsId) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::UnsetEs(id))?;
        Ok(())
    }

    /// `es_out_RestartEs`
    pub fn es_out_restart_es(&mut self, id: &VlcEsId) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::RestartEs(id))?;
        Ok(())
    }

    /// `es_out_GetWakeup`
    pub fn es_out_get_wakeup(&mut self) -> VlcResult<VlcTick> {
        match self.es_out_priv_control(EsOutPrivControl::GetWakeUp)? {
            EsOutPrivResponse::WakeUp(wu) => Ok(wu),
            other => Err(VlcError::Generic(format!(
                "unexpected response for ES_OUT_PRIV_GET_WAKE_UP: {other:?}"
            ))),
        }
    }

    /// `es_out_SetEsList`
    pub fn es_out_set_es_list(&mut self, cat: EsCategory, ids: &[VlcEsId]) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetEsList { category: cat, ids })?;
        Ok(())
    }

    /// `es_out_SetEsCatIds`
    pub fn es_out_set_es_cat_ids(&mut self, cat: EsCategory, str_ids: &str) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetEsCatIds {
            category: cat,
            str_ids,
        })?;
        Ok(())
    }

    /// `es_out_StopAllEs`
    pub fn es_out_stop_all_es(&mut self) -> VlcResult<EsOutStoppedContext> {
        match self.es_out_priv_control(EsOutPrivControl::StopAllEs)? {
            EsOutPrivResponse::StoppedContext(ctx) => Ok(ctx),
            other => Err(VlcError::Generic(format!(
                "unexpected response for ES_OUT_PRIV_STOP_ALL_ES: {other:?}"
            ))),
        }
    }

    /// `es_out_StartAllEs`
    pub fn es_out_start_all_es(&mut self, context: EsOutStoppedContext) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::StartAllEs(context))?;
        Ok(())
    }

    /// `es_out_GetBuffering`
    pub fn es_out_get_buffering(&mut self) -> VlcResult<bool> {
        match self.es_out_priv_control(EsOutPrivControl::GetBuffering)? {
            EsOutPrivResponse::Buffering(b) => Ok(b),
            other => Err(VlcError::Generic(format!(
                "unexpected response for ES_OUT_PRIV_GET_BUFFERING: {other:?}"
            ))),
        }
    }

    /// `es_out_IsEmpty`
    pub fn es_out_is_empty(&self) -> VlcResult<bool> {
        self.inner.is_empty()
    }

    /// `es_out_SetEsDelay`
    pub fn es_out_set_es_delay(&mut self, es: &VlcEsId, delay: VlcTick) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetEsDelay { es, delay })?;
        Ok(())
    }

    /// `es_out_SetDelay`
    pub fn es_out_set_delay(&mut self, cat: EsCategory, delay: VlcTick) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetDelay {
            category: cat,
            delay,
        })?;
        Ok(())
    }

    /// `es_out_SetRecordState`
    pub fn es_out_set_record_state(
        &mut self,
        record: bool,
        dir_path: Option<&str>,
    ) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetRecordState { record, dir_path })?;
        Ok(())
    }

    /// `es_out_SetPauseState`
    pub fn es_out_set_pause_state(
        &mut self,
        source_paused: bool,
        paused: bool,
        date: VlcTick,
    ) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetPauseState {
            source_paused,
            paused,
            date,
        })?;
        Ok(())
    }

    /// `es_out_SetRebufferState` (uses `vlc_tick_now()`, matching C inline wrapper).
    pub fn es_out_set_rebuffer_state(&mut self, rebuffering: bool) -> VlcResult<()> {
        self.es_out_set_rebuffer_state_at(rebuffering, vlc_tick_now())
    }

    /// Deterministic variant of `es_out_SetRebufferState` accepting an explicit `date`.
    pub fn es_out_set_rebuffer_state_at(
        &mut self,
        rebuffering: bool,
        date: VlcTick,
    ) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetRebufferState { rebuffering, date })?;
        Ok(())
    }

    /// `es_out_SetRate`
    pub fn es_out_set_rate(&mut self, source_rate: f32, rate: f32) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetRate {
            source_rate: source_rate as f64,
            rate: rate as f64,
        })?;
        Ok(())
    }

    /// `ES_OUT_PRIV_RESET_PCR_FRAME_PREV`
    pub fn es_out_reset_pcr_frame_prev(&mut self, buffering_duration: VlcTick) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::ResetPcrFramePrev { buffering_duration })?;
        Ok(())
    }

    /// `es_out_SetFrameNext`
    pub fn es_out_set_frame_next(&mut self) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetFrameNext)?;
        Ok(())
    }

    /// `es_out_SetFramePrevious`
    pub fn es_out_set_frame_previous(&mut self) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetFramePrevious)?;
        Ok(())
    }

    /// `es_out_SetTimes`
    pub fn es_out_set_times(
        &mut self,
        position: f64,
        time: VlcTick,
        normal_time: VlcTick,
        length: VlcTick,
        live: bool,
    ) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetTimes(EsOutTimes {
            position,
            time,
            normal_time,
            length,
            live,
        }))?;
        Ok(())
    }

    /// `es_out_SetJitter`
    pub fn es_out_set_jitter(
        &mut self,
        pts_delay: VlcTick,
        pts_jitter: VlcTick,
        cr_average: i32,
    ) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetJitter(EsOutJitter {
            pts_delay,
            pts_jitter,
            cr_average,
        }))?;
        Ok(())
    }

    /// `es_out_GetGroupForced`
    pub fn es_out_get_group_forced(&mut self) -> VlcResult<i32> {
        match self.es_out_priv_control(EsOutPrivControl::GetGroupForced)? {
            EsOutPrivResponse::GroupForced(group) => Ok(group),
            other => Err(VlcError::Generic(format!(
                "unexpected response for ES_OUT_PRIV_GET_GROUP_FORCED: {other:?}"
            ))),
        }
    }

    /// `es_out_Eos`
    pub fn es_out_eos(&mut self) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetEos)?;
        Ok(())
    }

    /// `es_out_FadeOut` — returns `true` iff fade-out succeeded (`== VLC_SUCCESS`).
    pub fn es_out_fade_out(&mut self) -> bool {
        self.es_out_priv_control(EsOutPrivControl::FadeOut).is_ok()
    }

    /// `es_out_SetVbiPage`
    pub fn es_out_set_vbi_page(&mut self, id: &VlcEsId, page: u32) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetVbiPage { es: id, page })?;
        Ok(())
    }

    /// `es_out_SetVbiTransparency`
    pub fn es_out_set_vbi_transparency(&mut self, id: &VlcEsId, enabled: bool) -> VlcResult<()> {
        self.es_out_priv_control(EsOutPrivControl::SetVbiTransparency { es: id, enabled })?;
        Ok(())
    }

    /// `vlc_input_es_out_Delete`
    pub fn delete(mut self) {
        self.inner.destroy();
    }
}

/// Pure-Rust stateful implementation of the private `vlc_input_es_out` control surface
/// backing `input_EsOutNew`, `input_EsOutTimeshiftNew`, and `input_EsOutSourceNew`.
#[derive(Debug, Clone)]
pub struct InputEsOutState {
    pub main_source: Option<InputSource>,
    pub input_type: InputType,
    pub mode: EsOutMode,
    pub rate: f64,
    pub source_rate: f64,
    pub timeshift_enabled: bool,
    pub registered_es: HashMap<u64, VlcEsId>,
    pub selected_es: HashSet<u64>,
    pub category_ids: HashMap<EsCategory, Vec<String>>,
    pub es_delays: HashMap<u64, VlcTick>,
    pub category_delays: HashMap<EsCategory, VlcTick>,
    pub wakeup: VlcTick,
    pub buffering: bool,
    pub empty: bool,
    pub paused: bool,
    pub source_paused: bool,
    pub pause_date: VlcTick,
    pub rebuffering: bool,
    pub rebuffer_date: VlcTick,
    pub recording: bool,
    pub record_dir: Option<String>,
    pub times: EsOutTimes,
    pub jitter: EsOutJitter,
    pub forced_group: i32,
    pub eos: bool,
    pub fade_out_armed: bool,
    pub vbi_pages: HashMap<u64, u32>,
    pub vbi_transparency: HashMap<u64, bool>,
    pub frame_step_offset: i64,
    pub pcr_reset_buffering: Option<VlcTick>,
    pub destroyed: bool,
}

impl InputEsOutState {
    /// Registers an ES track so selection, delay, and VBI controls can validate it.
    pub fn register_es(&mut self, es: VlcEsId) {
        let id = es.id;
        let auto_select = matches!(self.mode, EsOutMode::All)
            || (matches!(self.mode, EsOutMode::Auto)
                && !self.has_selected_in_category(es.category));
        self.registered_es.insert(id, es);
        if auto_select {
            self.selected_es.insert(id);
        }
    }

    /// Unregisters an ES track.
    pub fn unregister_es(&mut self, id: u64) {
        self.registered_es.remove(&id);
        self.selected_es.remove(&id);
        self.es_delays.remove(&id);
        self.vbi_pages.remove(&id);
        self.vbi_transparency.remove(&id);
    }

    fn has_selected_in_category(&self, cat: EsCategory) -> bool {
        self.selected_es.iter().any(|id| {
            self.registered_es
                .get(id)
                .is_some_and(|es| es.category == cat)
        })
    }

    fn ensure_active(&self) -> VlcResult<()> {
        if self.destroyed || self.mode == EsOutMode::End {
            return Err(VlcError::Generic("es_out is ended or destroyed".to_owned()));
        }
        Ok(())
    }

    fn ensure_es_registered(&self, es: &VlcEsId) -> VlcResult<()> {
        if !self.registered_es.contains_key(&es.id) {
            return Err(VlcError::NotFound(format!("unknown ES id {}", es.id)));
        }
        Ok(())
    }
}

impl EsOutBase for InputEsOutState {
    fn is_empty(&self) -> VlcResult<bool> {
        Ok(self.empty)
    }

    fn destroy(&mut self) {
        self.mode = EsOutMode::End;
        self.selected_es.clear();
        self.destroyed = true;
    }
}

impl VlcInputEsOutOps for InputEsOutState {
    fn priv_control(
        &mut self,
        _source: Option<&InputSource>,
        cmd: EsOutPrivControl<'_>,
    ) -> VlcResult<EsOutPrivResponse> {
        match cmd {
            EsOutPrivControl::SetMode(mode) => {
                self.mode = mode;
                if mode == EsOutMode::None || mode == EsOutMode::End {
                    self.selected_es.clear();
                } else if mode == EsOutMode::All {
                    let all_ids: Vec<u64> = self.registered_es.keys().copied().collect();
                    self.selected_es.extend(all_ids);
                }
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetEs(es) => {
                self.ensure_active()?;
                self.ensure_es_registered(es)?;
                self.selected_es.insert(es.id);
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::UnsetEs(es) => {
                self.ensure_active()?;
                if !self.selected_es.remove(&es.id) {
                    return Err(VlcError::NotFound(format!(
                        "ES id {} is not currently selected",
                        es.id
                    )));
                }
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::RestartEs(es) => {
                self.ensure_active()?;
                self.ensure_es_registered(es)?;
                self.selected_es.remove(&es.id);
                self.selected_es.insert(es.id);
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::GetWakeUp => Ok(EsOutPrivResponse::WakeUp(self.wakeup)),
            EsOutPrivControl::SetEsList { category, ids } => {
                self.ensure_active()?;
                for es in ids {
                    if es.category != category {
                        return Err(VlcError::InvalidArg(format!(
                            "ES id {} category {:?} does not match {:?}",
                            es.id, es.category, category
                        )));
                    }
                    self.ensure_es_registered(es)?;
                }
                self.selected_es.retain(|id| {
                    self.registered_es
                        .get(id)
                        .is_some_and(|es| es.category != category)
                });
                for es in ids {
                    self.selected_es.insert(es.id);
                }
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetEsCatIds { category, str_ids } => {
                let parsed: Vec<String> = str_ids
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToOwned::to_owned)
                    .collect();
                self.category_ids.insert(category, parsed);
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::StopAllEs => {
                let mut stopped_ids: Vec<VlcEsId> = self
                    .selected_es
                    .iter()
                    .filter_map(|id| self.registered_es.get(id).cloned())
                    .collect();
                stopped_ids.sort_by_key(|es| es.id);
                self.selected_es.clear();
                Ok(EsOutPrivResponse::StoppedContext(EsOutStoppedContext {
                    stopped_ids,
                }))
            }
            EsOutPrivControl::StartAllEs(ctx) => {
                self.ensure_active()?;
                for es in ctx.stopped_ids {
                    if self.registered_es.contains_key(&es.id) {
                        self.selected_es.insert(es.id);
                    }
                }
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::GetBuffering => Ok(EsOutPrivResponse::Buffering(self.buffering)),
            EsOutPrivControl::SetEsDelay { es, delay } => {
                self.es_delays.insert(es.id, delay);
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetDelay { category, delay } => {
                self.category_delays.insert(category, delay);
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetRecordState { record, dir_path } => {
                self.ensure_active()?;
                if record && dir_path.is_some_and(str::is_empty) {
                    return Err(VlcError::InvalidArg(
                        "record directory path cannot be empty".to_owned(),
                    ));
                }
                self.recording = record;
                self.record_dir = if record {
                    dir_path.map(ToOwned::to_owned)
                } else {
                    None
                };
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetPauseState {
                source_paused,
                paused,
                date,
            } => {
                self.ensure_active()?;
                self.source_paused = source_paused;
                self.paused = paused;
                self.pause_date = date;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetRebufferState { rebuffering, date } => {
                self.rebuffering = rebuffering;
                self.rebuffer_date = date;
                self.buffering = rebuffering;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetRate { source_rate, rate } => {
                self.ensure_active()?;
                if !rate.is_finite() || rate <= 0.0 || !source_rate.is_finite() || source_rate <= 0.0 {
                    return Err(VlcError::InvalidArg(
                        "playback rates must be finite and positive".to_owned(),
                    ));
                }
                self.source_rate = source_rate;
                self.rate = rate;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::ResetPcrFramePrev { buffering_duration } => {
                self.pcr_reset_buffering = Some(buffering_duration);
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetFrameNext => {
                self.ensure_active()?;
                if !self.paused {
                    return Err(VlcError::Generic(
                        "frame-next requires paused state".to_owned(),
                    ));
                }
                self.frame_step_offset += 1;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetFramePrevious => {
                self.ensure_active()?;
                if !self.paused {
                    return Err(VlcError::Generic(
                        "frame-previous requires paused state".to_owned(),
                    ));
                }
                self.frame_step_offset -= 1;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetTimes(times) => {
                self.times = times;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetJitter(jitter) => {
                self.jitter = jitter;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::GetGroupForced => Ok(EsOutPrivResponse::GroupForced(self.forced_group)),
            EsOutPrivControl::SetEos => {
                self.eos = true;
                self.empty = true;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::FadeOut => {
                if !self.fade_out_armed {
                    return Err(VlcError::Unsupported("no fade-out is configured".to_owned()));
                }
                self.fade_out_armed = false;
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetVbiPage { es, page } => {
                self.ensure_active()?;
                self.ensure_es_registered(es)?;
                self.vbi_pages.insert(es.id, page);
                Ok(EsOutPrivResponse::Ack)
            }
            EsOutPrivControl::SetVbiTransparency { es, enabled } => {
                self.ensure_active()?;
                self.ensure_es_registered(es)?;
                self.vbi_transparency.insert(es.id, enabled);
                Ok(EsOutPrivResponse::Ack)
            }
        }
    }
}

/// Creates a primary input `es_out` (`input_EsOutNew`).
pub fn input_es_out_new(
    main_source: Option<InputSource>,
    rate: f32,
    input_type: InputType,
) -> VlcInputEsOut<InputEsOutState> {
    let valid_rate = if rate.is_finite() && rate > 0.0 {
        rate as f64
    } else {
        1.0
    };
    VlcInputEsOut::new(InputEsOutState {
        main_source,
        input_type,
        mode: EsOutMode::None,
        rate: valid_rate,
        source_rate: valid_rate,
        timeshift_enabled: false,
        registered_es: HashMap::new(),
        selected_es: HashSet::new(),
        category_ids: HashMap::new(),
        es_delays: HashMap::new(),
        category_delays: HashMap::new(),
        wakeup: VLC_TICK_INVALID,
        buffering: false,
        empty: true,
        paused: false,
        source_paused: false,
        pause_date: VLC_TICK_INVALID,
        rebuffering: false,
        rebuffer_date: VLC_TICK_INVALID,
        recording: false,
        record_dir: None,
        times: EsOutTimes::default(),
        jitter: EsOutJitter::default(),
        forced_group: 0,
        eos: false,
        fade_out_armed: false,
        vbi_pages: HashMap::new(),
        vbi_transparency: HashMap::new(),
        frame_step_offset: 0,
        pcr_reset_buffering: None,
        destroyed: false,
    })
}

/// Wraps an input `es_out` with timeshifting enabled (`input_EsOutTimeshiftNew`).
pub fn input_es_out_timeshift_new(
    mut master_out: VlcInputEsOut<InputEsOutState>,
    rate: f32,
) -> VlcInputEsOut<InputEsOutState> {
    master_out.inner.timeshift_enabled = true;
    if rate.is_finite() && rate > 0.0 {
        master_out.inner.rate = rate as f64;
        master_out.inner.source_rate = rate as f64;
    }
    master_out
}

/// Creates a secondary source `es_out` bound to `source` (`input_EsOutSourceNew`).
pub fn input_es_out_source_new(
    master_out: &VlcInputEsOut<InputEsOutState>,
    source: InputSource,
) -> VlcInputEsOut<InputEsOutState> {
    let mut state = master_out.inner.clone();
    state.main_source = Some(source);
    state.registered_es.clear();
    state.selected_es.clear();
    VlcInputEsOut::new(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_query_codes_and_modes_roundtrip() {
        assert_eq!(ES_OUT_PRIVATE_START, 0x10000);
        assert_eq!(EsOutPrivateQuery::SetMode.code(), 0x10000);
        assert_eq!(EsOutPrivateQuery::SetVbiTransparency.code(), 0x10019);

        for code in ES_OUT_PRIVATE_START..=EsOutPrivateQuery::SetVbiTransparency.code() {
            let parsed = EsOutPrivateQuery::try_from(code).expect("valid query code");
            assert_eq!(parsed.code(), code);
        }
        assert!(EsOutPrivateQuery::try_from(ES_OUT_PRIVATE_START - 1).is_err());

        assert_eq!(EsOutMode::try_from(2), Ok(EsOutMode::Auto));
        assert!(EsOutMode::try_from(99).is_err());
    }

    #[test]
    fn stop_all_and_start_all_restores_selected_es_context() {
        let src = InputSource::new(1, "file:///movie.mkv", true);
        let mut es_out = input_es_out_new(Some(src.clone()), 1.0, InputType::Playback);
        es_out.es_out_set_mode(EsOutMode::Auto).unwrap();

        let vid = VlcEsId::new(10, "video/0", EsCategory::Video, 1).with_source(src.clone());
        let aud1 = VlcEsId::new(20, "audio/0", EsCategory::Audio, 1).with_source(src.clone());
        let aud2 = VlcEsId::new(21, "audio/1", EsCategory::Audio, 1).with_source(src);

        assert_eq!(vlc_es_id_get_out(&vid), Some(EsOutId(10)));
        assert_eq!(vlc_es_id_get_source(&vid).map(|s| s.id), Some(1));

        es_out.inner.register_es(vid.clone());
        es_out.inner.register_es(aud1.clone());
        es_out.inner.register_es(aud2.clone());

        es_out
            .es_out_set_es_list(EsCategory::Audio, &[aud2.clone()])
            .unwrap();
        assert!(es_out.inner.selected_es.contains(&vid.id));
        assert!(!es_out.inner.selected_es.contains(&aud1.id));
        assert!(es_out.inner.selected_es.contains(&aud2.id));

        let ctx = es_out.es_out_stop_all_es().unwrap();
        assert!(es_out.inner.selected_es.is_empty());
        assert_eq!(ctx.stopped_ids.len(), 2);

        es_out.es_out_start_all_es(ctx).unwrap();
        assert!(es_out.inner.selected_es.contains(&vid.id));
        assert!(es_out.inner.selected_es.contains(&aud2.id));
    }

    #[test]
    fn pause_frame_stepping_rate_and_fade_out_transitions() {
        let mut es_out = input_es_out_new(None, 1.0, InputType::Playback);
        es_out = input_es_out_timeshift_new(es_out, 1.5);
        assert!(es_out.inner.timeshift_enabled);
        assert_eq!(es_out.inner.rate, 1.5);

        // Frame stepping requires paused state.
        assert!(es_out.es_out_set_frame_next().is_err());
        es_out
            .es_out_set_pause_state(true, true, vlc_tick_from_sec(12))
            .unwrap();
        es_out.es_out_set_frame_next().unwrap();
        es_out.es_out_set_frame_next().unwrap();
        es_out.es_out_set_frame_previous().unwrap();
        assert_eq!(es_out.inner.frame_step_offset, 1);

        // Invalid rates are rejected.
        assert!(es_out.es_out_set_rate(1.0, 0.0).is_err());
        assert!(es_out.es_out_set_rate(1.0, -2.0).is_err());
        es_out.es_out_set_rate(1.0, 2.0).unwrap();
        assert_eq!(es_out.inner.rate, 2.0);

        // Fade-out fails unless armed, then consumes armed state.
        assert!(!es_out.es_out_fade_out());
        es_out.inner.fade_out_armed = true;
        assert!(es_out.es_out_fade_out());
        assert!(!es_out.es_out_fade_out());
    }

    #[test]
    fn delays_times_jitter_vbi_and_eos_state_updates() {
        let mut es_out = input_es_out_new(None, 1.0, InputType::Playback);
        let spu = VlcEsId::new(30, "spu/0", EsCategory::Spu, 0);
        es_out.inner.register_es(spu.clone());

        es_out
            .es_out_set_es_delay(&spu, vlc_tick_from_ms(250))
            .unwrap();
        es_out
            .es_out_set_delay(EsCategory::Audio, vlc_tick_from_ms(-50))
            .unwrap();
        es_out.es_out_set_vbi_page(&spu, 888).unwrap();
        es_out.es_out_set_vbi_transparency(&spu, true).unwrap();
        es_out
            .es_out_set_times(
                0.5,
                vlc_tick_from_sec(30),
                vlc_tick_from_sec(30),
                vlc_tick_from_sec(60),
                false,
            )
            .unwrap();
        es_out
            .es_out_set_jitter(vlc_tick_from_ms(300), vlc_tick_from_ms(40), 40)
            .unwrap();
        es_out
            .es_out_set_es_cat_ids(EsCategory::Audio, "eng, jpn , ")
            .unwrap();
        es_out.es_out_set_rebuffer_state(true).unwrap();

        assert!(es_out.es_out_get_buffering().unwrap());
        assert_eq!(es_out.inner.es_delays.get(&spu.id), Some(&250_000));
        assert_eq!(
            es_out.inner.category_delays.get(&EsCategory::Audio),
            Some(&-50_000)
        );
        assert_eq!(es_out.inner.vbi_pages.get(&spu.id), Some(&888));
        assert_eq!(es_out.inner.vbi_transparency.get(&spu.id), Some(&true));
        assert_eq!(
            es_out.inner.category_ids.get(&EsCategory::Audio),
            Some(&vec!["eng".to_owned(), "jpn".to_owned()])
        );

        es_out.es_out_eos().unwrap();
        assert!(es_out.inner.eos);
        assert!(es_out.es_out_is_empty().unwrap());

        es_out.delete();
    }
}
