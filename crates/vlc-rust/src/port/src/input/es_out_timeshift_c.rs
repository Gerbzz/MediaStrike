//! Pure-Rust port of `videolan/vlc` `src/input/es_out_timeshift.c`.
//!
//! Upstream provenance:
//! - Source: `src/input/es_out_timeshift.c` (Copyright (C) 2008 Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), matching VideoLAN VLC.
//!
//! Implements the elementary stream output (`es_out`) timeshift proxy:
//! - Transparent pass-through when playback is unpaused at normal source rate.
//! - Automatic transition into delayed timeshift mode (`TsStart`) on pause or
//!   playback rate changes when the input does not support pace control.
//! - Segmented command + media payload spooling (`TsStorage`) writing `VlcFrame`
//!   data to temporary files bounded by configurable granularity (`input-timeshift-granularity`).
//! - Paced replay worker (`TsThread`) tracking pause delay, buffering delay,
//!   rate-drift delay, and automatic rate reset on buffer exhaustion, plus
//!   automatic teardown (`TsAutoStop`) once caught up.

use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Default temporary storage segment limit: 50 MiB (`50 * 1024 * 1024`).
pub const DEFAULT_TIMESHIFT_GRANULARITY_BYTES: usize = 50 * 1024 * 1024;

/// Minimum temporary storage segment limit: 1 MiB (`1 * 1024 * 1024`).
pub const MIN_TIMESHIFT_GRANULARITY_BYTES: usize = 1 * 1024 * 1024;

/// Preallocated command capacity per storage segment (`TS_STORAGE_COMMAND_PREALLOC`).
pub const TS_STORAGE_COMMAND_PREALLOC: usize = 30_000;

/// Thread name used by the timeshift replay thread (`vlc-timeshift`).
pub const TIMESHIFT_THREAD_NAME: &str = "vlc-timeshift";

/// Serialized binary header size for a spooled `VlcFrame` in the temporary backing file:
/// `pts (i64) + dts (i64) + length (i64) + flags (u32) + nb_samples (u32) + data_len (u64)` = 40 bytes.
const SPOOLED_FRAME_HEADER_BYTES: usize = 40;

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();
static TMP_FILE_COUNTER: AtomicU64 = AtomicU64::new(1);
static NEXT_ES_ID: AtomicU64 = AtomicU64::new(1);

/// Monotonic VLC tick clock matching `vlc_tick_now()` (`>= VLC_TICK_0`).
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let micros = epoch.elapsed().as_micros();
    let clamped = micros.min(i64::MAX as u128 - VLC_TICK_0 as u128) as i64;
    VLC_TICK_0 + clamped
}

/// ES selection mode (`enum es_out_mode_e` in `src/input/es_out.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutMode {
    None,
    All,
    #[default]
    Auto,
    Partial,
    End,
}

/// ES selection policy in auto mode (`enum es_out_policy_e` in `include/vlc_es_out.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutPolicy {
    #[default]
    Exclusive = 0,
    Simultaneous = 1,
    Auto = 2,
}

/// Opaque input source handle passed through `es_out` operations (`input_source_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct InputSourceId(pub u64);

/// Opaque timeshift-wrapped ES handle (`struct es_out_id_t` in `es_out_timeshift.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TsEsId(pub u64);

/// Opaque downstream ES handle returned by the underlying `es_out` backend.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct DownstreamEsId(pub u64);

/// Elementary stream format descriptor (`es_format_t`) carried by `C_ADD` and `ES_OUT_SET_ES_FMT`.
#[derive(Debug, Clone, PartialEq)]
pub struct TsEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
}

impl Default for TsEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            profile: -1,
            level: -1,
            language: None,
            description: None,
            extra: Vec::new(),
        }
    }
}

/// Electronic Program Guide event (`vlc_epg_event_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsEpgEvent {
    pub id: u16,
    pub start: i64,
    pub duration: u32,
    pub name: Option<String>,
    pub short_description: Option<String>,
    pub description: Option<String>,
    pub rating: u8,
}

/// Electronic Program Guide (`vlc_epg_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsEpg {
    pub id: u32,
    pub source_id: u16,
    pub name: Option<String>,
    pub events: Vec<TsEpgEvent>,
    pub current_event_id: Option<u16>,
}

/// Mouse event callback payload (`ES_OUT_VOUT_SET_MOUSE_EVENT`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsMouseEventSpec {
    pub callback_tag: u64,
    pub user_data_tag: u64,
}

/// Subpicture overlay payload (`ES_OUT_VOUT_ADD_OVERLAY`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsVoutOverlay {
    pub overlay_id: u64,
}

/// SPU highlight payload (`ES_OUT_SPU_SET_HIGHLIGHT`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsSpuHighlight {
    pub start_pts: VlcTick,
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

/// Sub-item node (`input_item_node_t`) forwarded by `ES_OUT_POST_SUBNODE`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsInputItemNode {
    pub uri: String,
    pub name: String,
    pub children: Vec<TsInputItemNode>,
}

/// Command discriminant (`enum ts_storage_cmd_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i8)]
pub enum TsCmdType {
    Add = 0,
    Send = 1,
    Del = 2,
    Control = 3,
    PrivControl = 4,
}

/// Pass-through and ES-mapped control commands (`ES_OUT_*`) that may be delayed.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutControlCmd {
    SetGroup(i32),
    DelGroup(i32),
    SetPcr(VlcTick),
    SetNextDisplayTime(VlcTick),
    SetGroupPcr { group: i32, pcr: VlcTick },
    ResetPcr,
    Drain,
    SetMeta(VlcMeta),
    SetGroupMeta { group: i32, meta: VlcMeta },
    SetGroupEpg { group: i32, epg: TsEpg },
    SetGroupEpgEvent { group: i32, event: TsEpgEvent },
    SetEpgTime(i64),
    SetEsScrambledState { es_id: TsEsId, scrambled: bool },
    SetEs(Option<TsEsId>),
    UnsetEs(Option<TsEsId>),
    RestartEs(Option<TsEsId>),
    SetEsDefault(Option<TsEsId>),
    SetEsCatPolicy { category: EsCategory, policy: EsOutPolicy },
    SetEsState { es_id: TsEsId, enabled: bool },
    SetEsFmt { es_id: TsEsId, fmt: TsEsFormat },
}

/// Synchronous `es_out` queries that do not go into the timeshift queue (`ControlLocked`).
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutSyncQuery {
    GetEsState { es_id: TsEsId },
    IsEmpty,
    VoutSetMouseEvent { es_id: TsEsId, event: TsMouseEventSpec },
    VoutAddOverlay { es_id: TsEsId, overlay: TsVoutOverlay },
    VoutDelOverlay { es_id: TsEsId, channel: usize },
    SpuSetHighlight { es_id: TsEsId, highlight: TsSpuHighlight },
    PostSubnode { node: TsInputItemNode },
}

/// Response returned by synchronous `EsOutSyncQuery` execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EsOutSyncReply {
    Unit,
    Bool(bool),
    Channel(usize),
}

/// Private control commands (`ES_OUT_PRIV_*`) that are queued when delayed.
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutPrivControlCmd {
    SetMode(EsOutMode),
    SetJitter {
        pts_delay: VlcTick,
        pts_jitter: VlcTick,
        cr_average: i32,
    },
    SetTimes {
        position: f64,
        time: VlcTick,
        normal_time: VlcTick,
        length: VlcTick,
        live: bool,
    },
    SetEos,
}

/// Synchronous / stateful private `es_out` queries (`PrivControlLocked`).
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutPrivQuery {
    GetWakeUp,
    GetBuffering,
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
        src_rate: f32,
        rate: f32,
    },
    ResetPcrFramePrev {
        duration: VlcTick,
    },
    SetFrameNext,
    SetFramePrevious,
    GetGroupForced,
    FadeOut,
}

/// Response returned by synchronous `EsOutPrivQuery` execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EsOutPrivReply {
    Unit,
    Tick(VlcTick),
    Bool(bool),
    Group(i32),
}

/// Downstream ES output interface (`struct vlc_input_es_out`).
///
/// The timeshift wrapper forwards immediate or delayed commands to an implementation
/// of this trait.
pub trait EsOutBackend: Send + Sync {
    fn add(
        &self,
        source: Option<InputSourceId>,
        fmt: &TsEsFormat,
    ) -> VlcResult<DownstreamEsId>;

    fn send(&self, es: DownstreamEsId, frame: VlcFrame) -> VlcResult<()>;

    fn del(&self, es: DownstreamEsId);

    fn control_cmd(
        &self,
        source: Option<InputSourceId>,
        cmd: &DownstreamControlCmd,
    ) -> VlcResult<()>;

    fn control_sync(
        &self,
        source: Option<InputSourceId>,
        query: &DownstreamSyncQuery,
    ) -> VlcResult<EsOutSyncReply>;

    fn priv_control_cmd(
        &self,
        source: Option<InputSourceId>,
        cmd: &EsOutPrivControlCmd,
    ) -> VlcResult<()>;

    fn priv_control_sync(
        &self,
        source: Option<InputSourceId>,
        query: &EsOutPrivQuery,
    ) -> VlcResult<EsOutPrivReply>;
}

/// Downstream control command with `TsEsId` already resolved to `DownstreamEsId`.
#[derive(Debug, Clone, PartialEq)]
pub enum DownstreamControlCmd {
    SetGroup(i32),
    DelGroup(i32),
    SetPcr(VlcTick),
    SetNextDisplayTime(VlcTick),
    SetGroupPcr { group: i32, pcr: VlcTick },
    ResetPcr,
    Drain,
    SetMeta(VlcMeta),
    SetGroupMeta { group: i32, meta: VlcMeta },
    SetGroupEpg { group: i32, epg: TsEpg },
    SetGroupEpgEvent { group: i32, event: TsEpgEvent },
    SetEpgTime(i64),
    SetEsScrambledState { es: DownstreamEsId, scrambled: bool },
    SetEs(Option<DownstreamEsId>),
    UnsetEs(Option<DownstreamEsId>),
    RestartEs(Option<DownstreamEsId>),
    SetEsDefault(Option<DownstreamEsId>),
    SetEsCatPolicy { category: EsCategory, policy: EsOutPolicy },
    SetEsState { es: DownstreamEsId, enabled: bool },
    SetEsFmt { es: DownstreamEsId, fmt: TsEsFormat },
}

/// Downstream synchronous query with `TsEsId` resolved to `DownstreamEsId`.
#[derive(Debug, Clone, PartialEq)]
pub enum DownstreamSyncQuery {
    GetEsState { es: DownstreamEsId },
    IsEmpty,
    VoutSetMouseEvent { es: DownstreamEsId, event: TsMouseEventSpec },
    VoutAddOverlay { es: DownstreamEsId, overlay: TsVoutOverlay },
    VoutDelOverlay { es: DownstreamEsId, channel: usize },
    SpuSetHighlight { es: DownstreamEsId, highlight: TsSpuHighlight },
    PostSubnode { node: TsInputItemNode },
}

/// Host callbacks corresponding to `input_thread_t` functions used by `es_out_timeshift.c`.
pub trait TimeshiftInputHost: Send + Sync {
    /// Mirrors `input_CanPaceControl(p_input)`.
    fn can_pace_control(&self) -> bool;

    /// Mirrors `input_ControlPushHelper(p_input, INPUT_CONTROL_SET_RATE, &val)`.
    fn push_rate_reset(&self, rate: f32);

    /// Mirrors `msg_Dbg` / `msg_Warn` / `msg_Err`.
    fn log(&self, _level: TimeshiftLogLevel, _msg: &str) {}
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TimeshiftLogLevel {
    Debug,
    Warn,
    Error,
}

/// Default `TimeshiftInputHost` for standalone or non-pace-controlled inputs.
#[derive(Debug, Default)]
pub struct DefaultInputHost {
    pub pace_control: bool,
}

impl TimeshiftInputHost for DefaultInputHost {
    fn can_pace_control(&self) -> bool {
        self.pace_control
    }

    fn push_rate_reset(&self, _rate: f32) {}
}

/// Configuration mirroring `input-timeshift-granularity` and `input-timeshift-path`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsOutTimeshiftConfig {
    /// Maximum temporary file size per storage segment in bytes.
    pub tmp_size_max: usize,
    /// Directory for temporary timeshift spool files (`None` uses OS temp dir).
    pub tmp_path: Option<PathBuf>,
    /// Preallocated command slot budget per segment (defaults to `TS_STORAGE_COMMAND_PREALLOC`).
    pub command_capacity_per_segment: usize,
}

impl Default for EsOutTimeshiftConfig {
    fn default() -> Self {
        Self {
            tmp_size_max: DEFAULT_TIMESHIFT_GRANULARITY_BYTES,
            tmp_path: None,
            command_capacity_per_segment: TS_STORAGE_COMMAND_PREALLOC,
        }
    }
}

impl EsOutTimeshiftConfig {
    /// Mirrors upstream granularity normalization:
    /// - `< 0` -> `50 MiB` (`DEFAULT_TIMESHIFT_GRANULARITY_BYTES`)
    /// - `>= 0` -> `max(val_bytes, 1 MiB)` (`MIN_TIMESHIFT_GRANULARITY_BYTES`)
    pub fn from_granularity_bytes(granularity_bytes: i64, tmp_path: Option<PathBuf>) -> Self {
        let tmp_size_max = if granularity_bytes < 0 {
            DEFAULT_TIMESHIFT_GRANULARITY_BYTES
        } else {
            (granularity_bytes as usize).max(MIN_TIMESHIFT_GRANULARITY_BYTES)
        };
        Self {
            tmp_size_max,
            tmp_path: tmp_path.map(strip_trailing_separators),
            command_capacity_per_segment: TS_STORAGE_COMMAND_PREALLOC,
        }
    }

    /// Convenience constructor taking MiB (clamped identically to upstream).
    pub fn with_granularity_mib(granularity_mib: i32, tmp_path: Option<PathBuf>) -> Self {
        if granularity_mib < 0 {
            Self::from_granularity_bytes(-1, tmp_path)
        } else {
            let bytes = (granularity_mib as i64).saturating_mul(1024 * 1024);
            Self::from_granularity_bytes(bytes, tmp_path)
        }
    }
}

fn strip_trailing_separators(path: PathBuf) -> PathBuf {
    let s = path.to_string_lossy();
    let trimmed = s.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        path
    } else {
        PathBuf::from(trimmed)
    }
}

/// Command entry stored in `TsStorage` (`ts_cmd_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsCmd {
    pub date: VlcTick,
    pub payload: TsCmdPayload,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TsCmdPayload {
    Add {
        source: Option<InputSourceId>,
        es_id: TsEsId,
        fmt: TsEsFormat,
    },
    Send {
        es_id: TsEsId,
        frame: Option<VlcFrame>,
    },
    Del {
        es_id: TsEsId,
    },
    Control {
        source: Option<InputSourceId>,
        cmd: EsOutControlCmd,
    },
    PrivControl {
        source: Option<InputSourceId>,
        cmd: EsOutPrivControlCmd,
    },
}

impl TsCmd {
    pub fn cmd_type(&self) -> TsCmdType {
        match &self.payload {
            TsCmdPayload::Add { .. } => TsCmdType::Add,
            TsCmdPayload::Send { .. } => TsCmdType::Send,
            TsCmdPayload::Del { .. } => TsCmdType::Del,
            TsCmdPayload::Control { .. } => TsCmdType::Control,
            TsCmdPayload::PrivControl { .. } => TsCmdType::PrivControl,
        }
    }
}

/// Internal command slot stored in `TsStorage`: `Send` payloads are offloaded to disk.
#[derive(Debug, Clone, PartialEq)]
enum StoredCmd {
    Add {
        date: VlcTick,
        source: Option<InputSourceId>,
        es_id: TsEsId,
        fmt: TsEsFormat,
    },
    SendSpooled {
        date: VlcTick,
        es_id: TsEsId,
        offset: u64,
    },
    Del {
        date: VlcTick,
        es_id: TsEsId,
    },
    Control {
        date: VlcTick,
        source: Option<InputSourceId>,
        cmd: EsOutControlCmd,
    },
    PrivControl {
        date: VlcTick,
        source: Option<InputSourceId>,
        cmd: EsOutPrivControlCmd,
    },
}

/// Opens a unique temporary spool file in `dir` (creating it if needed) or falls back
/// to `std::env::temp_dir()`, mirroring `GetTmpFile` in `es_out_timeshift.c`.
fn create_tmp_spool_file(preferred_dir: Option<&Path>) -> VlcResult<(PathBuf, File, File)> {
    let seq = TMP_FILE_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let filename = format!("vlc-timeshift-{pid}-{seq}.tmp");

    let mut candidates = Vec::with_capacity(2);
    if let Some(dir) = preferred_dir {
        candidates.push(dir.to_path_buf());
    }
    candidates.push(std::env::temp_dir());

    let mut last_err = None;
    for dir in candidates {
        if let Err(e) = fs::create_dir_all(&dir) {
            last_err = Some(e);
            continue;
        }
        let path = dir.join(&filename);
        let write_file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .open(&path);
        match write_file {
            Ok(fw) => match OpenOptions::new().read(true).open(&path) {
                Ok(fr) => return Ok((path, fw, fr)),
                Err(e) => {
                    drop(fw);
                    let _ = fs::remove_file(&path);
                    last_err = Some(e);
                }
            },
            Err(e) => {
                last_err = Some(e);
            }
        }
    }

    Err(VlcError::Io(format!(
        "failed to create timeshift temp file: {}",
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "unknown I/O error".to_string())
    )))
}

/// Segment of queued timeshift commands backed by a temporary file for `VlcFrame` payloads
/// (`struct ts_storage_t`).
pub struct TsStorage {
    file_path: PathBuf,
    file_max: usize,
    file_size: u64,
    file_w: File,
    file_r: File,
    cmds: Vec<StoredCmd>,
    cmd_read_idx: usize,
    cmd_max: usize,
    packed: bool,
}

impl TsStorage {
    /// Creates a new storage segment (`TsStorageNew`).
    pub fn new(
        tmp_path: Option<&Path>,
        file_max: usize,
        cmd_max: usize,
    ) -> VlcResult<Self> {
        let cmd_max = cmd_max.max(1);
        let (file_path, file_w, file_r) = create_tmp_spool_file(tmp_path)?;
        Ok(Self {
            file_path,
            file_max,
            file_size: 0,
            file_w,
            file_r,
            cmds: Vec::with_capacity(cmd_max.min(TS_STORAGE_COMMAND_PREALLOC)),
            cmd_read_idx: 0,
            cmd_max,
            packed: false,
        })
    }

    /// Returns the backing spool file path.
    pub fn file_path(&self) -> &Path {
        &self.file_path
    }

    /// Returns the current number of bytes written to the backing file.
    pub fn file_size(&self) -> u64 {
        self.file_size
    }

    /// Returns the number of unread commands remaining in this segment.
    pub fn len(&self) -> usize {
        self.cmds.len().saturating_sub(self.cmd_read_idx)
    }

    /// Returns `true` if no unread commands remain (`TsStorageIsEmpty`).
    pub fn is_empty(&self) -> bool {
        self.cmd_read_idx >= self.cmds.len()
    }

    /// Returns `true` if adding `cmd` would exceed the segment file or command budget
    /// (`TsStorageIsFull`).
    pub fn is_full(&self, cmd: Option<&TsCmd>) -> bool {
        if self.packed {
            return true;
        }
        if let Some(TsCmd {
            payload: TsCmdPayload::Send { frame: Some(f), .. },
            ..
        }) = cmd
        {
            let needed = (SPOOLED_FRAME_HEADER_BYTES + f.data.len()) as u64;
            if self.file_size.saturating_add(needed) >= self.file_max as u64 {
                return true;
            }
        }
        self.cmds.len() >= self.cmd_max
    }

    /// Shrinks the command buffer when sealing a finished write segment (`TsStoragePack`).
    pub fn pack(&mut self) {
        self.packed = true;
        self.cmds.shrink_to_fit();
    }

    /// Appends a command, spooling `VlcFrame` bytes to the backing file (`TsStoragePushCmd`).
    pub fn push_cmd(&mut self, cmd: TsCmd, flush: bool) -> VlcResult<()> {
        if self.is_full(Some(&cmd)) {
            return Err(VlcError::Generic("timeshift storage segment is full".into()));
        }

        let stored = match cmd.payload {
            TsCmdPayload::Add { source, es_id, fmt } => StoredCmd::Add {
                date: cmd.date,
                source,
                es_id,
                fmt,
            },
            TsCmdPayload::Del { es_id } => StoredCmd::Del {
                date: cmd.date,
                es_id,
            },
            TsCmdPayload::Control { source, cmd: ctrl } => StoredCmd::Control {
                date: cmd.date,
                source,
                cmd: ctrl,
            },
            TsCmdPayload::PrivControl { source, cmd: pctrl } => StoredCmd::PrivControl {
                date: cmd.date,
                source,
                cmd: pctrl,
            },
            TsCmdPayload::Send { es_id, frame } => {
                let offset = self.file_size;
                let frame = frame.unwrap_or_else(|| VlcFrame::new(Vec::new()));
                let header = encode_frame_header(&frame);
                self.file_w
                    .seek(SeekFrom::Start(offset))
                    .map_err(|e| VlcError::Io(e.to_string()))?;
                self.file_w
                    .write_all(&header)
                    .map_err(|e| VlcError::Io(e.to_string()))?;
                self.file_size += SPOOLED_FRAME_HEADER_BYTES as u64;
                if !frame.data.is_empty() {
                    self.file_w
                        .write_all(&frame.data)
                        .map_err(|e| VlcError::Io(e.to_string()))?;
                    self.file_size += frame.data.len() as u64;
                }
                if flush {
                    self.file_w
                        .flush()
                        .map_err(|e| VlcError::Io(e.to_string()))?;
                }
                StoredCmd::SendSpooled {
                    date: cmd.date,
                    es_id,
                    offset,
                }
            }
        };

        self.cmds.push(stored);
        Ok(())
    }

    /// Pops the next command, reading spooled `VlcFrame` bytes from disk unless `flush` is set
    /// (`TsStoragePopCmd`).
    pub fn pop_cmd(&mut self, flush: bool) -> Option<TsCmd> {
        if self.is_empty() {
            return None;
        }
        let stored = self.cmds[self.cmd_read_idx].clone();
        self.cmd_read_idx += 1;

        let cmd = match stored {
            StoredCmd::Add {
                date,
                source,
                es_id,
                fmt,
            } => TsCmd {
                date,
                payload: TsCmdPayload::Add { source, es_id, fmt },
            },
            StoredCmd::Del { date, es_id } => TsCmd {
                date,
                payload: TsCmdPayload::Del { es_id },
            },
            StoredCmd::Control {
                date,
                source,
                cmd: ctrl,
            } => TsCmd {
                date,
                payload: TsCmdPayload::Control { source, cmd: ctrl },
            },
            StoredCmd::PrivControl {
                date,
                source,
                cmd: pctrl,
            } => TsCmd {
                date,
                payload: TsCmdPayload::PrivControl {
                    source,
                    cmd: pctrl,
                },
            },
            StoredCmd::SendSpooled {
                date,
                es_id,
                offset,
            } => {
                let frame = if flush {
                    None
                } else {
                    self.read_spooled_frame(offset).ok()
                };
                TsCmd {
                    date,
                    payload: TsCmdPayload::Send { es_id, frame },
                }
            }
        };

        Some(cmd)
    }

    fn read_spooled_frame(&mut self, offset: u64) -> VlcResult<VlcFrame> {
        self.file_r
            .seek(SeekFrom::Start(offset))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let mut hdr = [0u8; SPOOLED_FRAME_HEADER_BYTES];
        self.file_r
            .read_exact(&mut hdr)
            .map_err(|e| VlcError::Io(e.to_string()))?;

        let (pts, dts, length, flags, nb_samples, data_len) = decode_frame_header(&hdr);
        let mut data = vec![0u8; data_len];
        if data_len > 0 {
            self.file_r
                .read_exact(&mut data)
                .map_err(|e| VlcError::Io(e.to_string()))?;
        }
        Ok(VlcFrame {
            data,
            pts,
            dts,
            length,
            flags,
            nb_samples,
        })
    }
}

impl Drop for TsStorage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file_path);
    }
}

fn encode_frame_header(frame: &VlcFrame) -> [u8; SPOOLED_FRAME_HEADER_BYTES] {
    let mut out = [0u8; SPOOLED_FRAME_HEADER_BYTES];
    out[0..8].copy_from_slice(&frame.pts.to_le_bytes());
    out[8..16].copy_from_slice(&frame.dts.to_le_bytes());
    out[16..24].copy_from_slice(&frame.length.to_le_bytes());
    out[24..28].copy_from_slice(&frame.flags.to_le_bytes());
    out[28..32].copy_from_slice(&frame.nb_samples.to_le_bytes());
    out[32..40].copy_from_slice(&(frame.data.len() as u64).to_le_bytes());
    out
}

fn decode_frame_header(hdr: &[u8; SPOOLED_FRAME_HEADER_BYTES]) -> (VlcTick, VlcTick, VlcTick, u32, u32, usize) {
    let pts = i64::from_le_bytes(hdr[0..8].try_into().unwrap_or([0; 8]));
    let dts = i64::from_le_bytes(hdr[8..16].try_into().unwrap_or([0; 8]));
    let length = i64::from_le_bytes(hdr[16..24].try_into().unwrap_or([0; 8]));
    let flags = u32::from_le_bytes(hdr[24..28].try_into().unwrap_or([0; 4]));
    let nb_samples = u32::from_le_bytes(hdr[28..32].try_into().unwrap_or([0; 4]));
    let data_len = u64::from_le_bytes(hdr[32..40].try_into().unwrap_or([0; 8])) as usize;
    (pts, dts, length, flags, nb_samples, data_len)
}

/// Pure deterministic timing state machine extracted from `TsRun` / `TsChangePause` / `TsChangeRate`.
#[derive(Debug, Clone, PartialEq)]
pub struct TsTimingState {
    pub paused: bool,
    pub pause_date: Option<VlcTick>,
    pub rate: f32,
    pub rate_source: f32,
    pub rate_date: Option<VlcTick>,
    pub rate_delay: VlcTick,
    pub buffering_date: Option<VlcTick>,
    pub buffering_delay: VlcTick,
    pub cmd_delay: VlcTick,
}

/// Outcome of advancing `TsTimingState` for a popped command in `TsRun`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct TsTimingStep {
    /// Target execution deadline (`cmd.date + cmd_delay + rate_delay + buffering_delay`).
    pub deadline: VlcTick,
    /// If `Some(rate)`, the playback rate hit buffer exhaustion and auto-reset to `rate_source`.
    pub auto_reset_rate: Option<f32>,
}

impl TsTimingState {
    pub fn new(paused: bool, pause_date: Option<VlcTick>, rate_source: f32, rate: f32) -> Self {
        Self {
            paused,
            pause_date,
            rate,
            rate_source,
            rate_date: None,
            rate_delay: 0,
            buffering_date: None,
            buffering_delay: 0,
            cmd_delay: 0,
        }
    }

    /// Updates pause timing state after downstream `set_pause_state` succeeds (`TsChangePause`).
    pub fn on_pause_changed(&mut self, paused: bool, date: VlcTick) {
        if !paused {
            if let Some(prev_pause) = self.pause_date {
                self.cmd_delay = self.cmd_delay.saturating_add(date - prev_pause);
            }
        }
        self.paused = paused;
        self.pause_date = Some(date);
    }

    /// Updates rate timing state before downstream `set_rate` (`TsChangeRate`).
    pub fn on_rate_changed(&mut self, src_rate: f32, rate: f32) {
        self.cmd_delay = self.cmd_delay.saturating_add(self.rate_delay);
        self.rate_date = None;
        self.rate_delay = 0;
        self.rate = rate;
        self.rate_source = src_rate;
    }

    /// Advances buffering, rate-drift, and auto-rate-reset logic for one popped command (`TsRun`).
    pub fn advance_for_cmd(&mut self, cmd_date: VlcTick, buffering: bool) -> TsTimingStep {
        if buffering && self.buffering_date.is_none() {
            self.buffering_date = Some(cmd_date);
        } else if let Some(b_date) = self.buffering_date {
            // C comment: `p_ts->i_buffering_delay += i_buffering_date - cmd.header.i_date; /* It is < 0 */`
            self.buffering_delay = self.buffering_delay.saturating_add(b_date - cmd_date);
            self.buffering_date = if buffering { Some(cmd_date) } else { None };
        }

        if self.rate_date.is_none() {
            self.rate_date = Some(cmd_date);
        }

        self.rate_delay = 0;
        if self.rate_source != self.rate && self.rate > 0.0 {
            let duration = cmd_date - self.rate_date.unwrap_or(cmd_date);
            let scaled = (duration as f64) * (self.rate_source as f64) / (self.rate as f64);
            self.rate_delay = (scaled as i64).saturating_sub(duration);
        }

        let mut auto_reset_rate = None;
        let total_delay = self
            .cmd_delay
            .saturating_add(self.rate_delay)
            .saturating_add(self.buffering_delay);
        if total_delay < 0 && self.rate != self.rate_source {
            self.cmd_delay = 0;
            self.buffering_delay = 0;
            self.rate_delay = 0;
            self.rate_date = None;
            self.rate = self.rate_source;
            auto_reset_rate = Some(self.rate_source);
        }

        let deadline = cmd_date
            .saturating_add(self.cmd_delay)
            .saturating_add(self.rate_delay)
            .saturating_add(self.buffering_delay);

        TsTimingStep {
            deadline,
            auto_reset_rate,
        }
    }
}

/// Shared state protected by `ts_thread_t::lock` + `wait` condition variable.
struct TsWorkerState {
    config: EsOutTimeshiftConfig,
    timing: TsTimingState,
    storages: VecDeque<TsStorage>,
    done: bool,
    storage_error_warned: bool,
}

impl TsWorkerState {
    fn is_storage_empty(&self) -> bool {
        self.storages.front().is_none_or(TsStorage::is_empty)
    }

    fn is_unused(&self) -> bool {
        !self.timing.paused
            && self.timing.rate == self.timing.rate_source
            && self.is_storage_empty()
    }

    fn pop_cmd_locked(&mut self, flush: bool) -> Option<TsCmd> {
        let front = self.storages.front_mut()?;
        if front.is_empty() {
            return None;
        }
        let cmd = front.pop_cmd(flush);
        while self.storages.front().is_some_and(TsStorage::is_empty) && self.storages.len() > 1 {
            self.storages.pop_front();
        }
        cmd
    }

    fn push_cmd_locked(&mut self, cmd: TsCmd, input: &dyn TimeshiftInputHost) -> VlcResult<()> {
        let need_new = self
            .storages
            .back()
            .is_none_or(|s| s.is_full(Some(&cmd)));

        if need_new {
            match TsStorage::new(
                self.config.tmp_path.as_deref(),
                self.config.tmp_size_max,
                self.config.command_capacity_per_segment,
            ) {
                Ok(new_seg) => {
                    if let Some(prev) = self.storages.back_mut() {
                        prev.pack();
                    }
                    self.storages.push_back(new_seg);
                }
                Err(e) => {
                    if !self.storage_error_warned {
                        self.storage_error_warned = true;
                        input.log(
                            TimeshiftLogLevel::Error,
                            &format!("timeshift storage allocation failed: {e}"),
                        );
                    }
                    return Err(e);
                }
            }
        }

        let is_single = self.storages.len() == 1;
        if let Some(back) = self.storages.back_mut() {
            back.push_cmd(cmd, is_single)?;
        }
        Ok(())
    }
}

/// Active ES table and downstream router shared between direct mode and `TsRun` execution.
struct EsTable {
    map: HashMap<TsEsId, Option<DownstreamEsId>>,
}

impl EsTable {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
        }
    }

    fn register_placeholder(&mut self) -> TsEsId {
        let id = TsEsId(NEXT_ES_ID.fetch_add(1, Ordering::Relaxed));
        self.map.insert(id, None);
        id
    }

    fn set_downstream(&mut self, es_id: TsEsId, downstream: DownstreamEsId) {
        self.map.insert(es_id, Some(downstream));
    }

    fn get_downstream(&self, es_id: TsEsId) -> Option<DownstreamEsId> {
        self.map.get(&es_id).copied().flatten()
    }

    fn remove(&mut self, es_id: TsEsId) -> Option<DownstreamEsId> {
        self.map.remove(&es_id).flatten()
    }

    fn all_ids(&self) -> Vec<TsEsId> {
        self.map.keys().copied().collect()
    }
}

/// Executes queued or immediate commands against `backend` and `es_table`.
struct CommandExecutor {
    backend: Arc<dyn EsOutBackend>,
    es_table: Mutex<EsTable>,
}

impl CommandExecutor {
    fn new(backend: Arc<dyn EsOutBackend>) -> Self {
        Self {
            backend,
            es_table: Mutex::new(EsTable::new()),
        }
    }

    fn register_es(&self) -> TsEsId {
        let mut table = self.es_table.lock().expect("es_table lock poisoned");
        table.register_placeholder()
    }

    fn resolve_es(&self, es_id: TsEsId) -> VlcResult<DownstreamEsId> {
        let table = self.es_table.lock().expect("es_table lock poisoned");
        table
            .get_downstream(es_id)
            .ok_or_else(|| VlcError::NotFound(format!("unknown or uncreated ES {:?}", es_id)))
    }

    fn execute_add(
        &self,
        source: Option<InputSourceId>,
        es_id: TsEsId,
        fmt: &TsEsFormat,
    ) -> VlcResult<()> {
        let downstream = self.backend.add(source, fmt)?;
        let mut table = self.es_table.lock().expect("es_table lock poisoned");
        table.set_downstream(es_id, downstream);
        Ok(())
    }

    fn execute_send(&self, es_id: TsEsId, frame: Option<VlcFrame>) -> VlcResult<()> {
        let Some(frame) = frame else {
            return Err(VlcError::Generic("missing frame payload".into()));
        };
        let downstream = {
            let table = self.es_table.lock().expect("es_table lock poisoned");
            table.get_downstream(es_id)
        };
        match downstream {
            Some(ds) => self.backend.send(ds, frame),
            None => Err(VlcError::Generic("ES has no downstream handle".into())),
        }
    }

    fn execute_del(&self, es_id: TsEsId) {
        let downstream = {
            let mut table = self.es_table.lock().expect("es_table lock poisoned");
            table.remove(es_id)
        };
        if let Some(ds) = downstream {
            self.backend.del(ds);
        }
    }

    fn execute_control(
        &self,
        source: Option<InputSourceId>,
        cmd: &EsOutControlCmd,
    ) -> VlcResult<()> {
        let table = self.es_table.lock().expect("es_table lock poisoned");
        let resolve_opt = |opt: Option<TsEsId>| -> Option<DownstreamEsId> {
            opt.and_then(|id| table.get_downstream(id))
        };
        let resolve_req = |id: TsEsId| -> VlcResult<DownstreamEsId> {
            table
                .get_downstream(id)
                .ok_or_else(|| VlcError::NotFound(format!("unknown ES {:?}", id)))
        };

        let ds_cmd = match cmd {
            EsOutControlCmd::SetGroup(g) => DownstreamControlCmd::SetGroup(*g),
            EsOutControlCmd::DelGroup(g) => DownstreamControlCmd::DelGroup(*g),
            EsOutControlCmd::SetPcr(t) => DownstreamControlCmd::SetPcr(*t),
            EsOutControlCmd::SetNextDisplayTime(t) => DownstreamControlCmd::SetNextDisplayTime(*t),
            EsOutControlCmd::SetGroupPcr { group, pcr } => DownstreamControlCmd::SetGroupPcr {
                group: *group,
                pcr: *pcr,
            },
            EsOutControlCmd::ResetPcr => DownstreamControlCmd::ResetPcr,
            EsOutControlCmd::Drain => DownstreamControlCmd::Drain,
            EsOutControlCmd::SetMeta(m) => DownstreamControlCmd::SetMeta(m.clone()),
            EsOutControlCmd::SetGroupMeta { group, meta } => DownstreamControlCmd::SetGroupMeta {
                group: *group,
                meta: meta.clone(),
            },
            EsOutControlCmd::SetGroupEpg { group, epg } => DownstreamControlCmd::SetGroupEpg {
                group: *group,
                epg: epg.clone(),
            },
            EsOutControlCmd::SetGroupEpgEvent { group, event } => {
                DownstreamControlCmd::SetGroupEpgEvent {
                    group: *group,
                    event: event.clone(),
                }
            }
            EsOutControlCmd::SetEpgTime(t) => DownstreamControlCmd::SetEpgTime(*t),
            EsOutControlCmd::SetEsScrambledState { es_id, scrambled } => {
                DownstreamControlCmd::SetEsScrambledState {
                    es: resolve_req(*es_id)?,
                    scrambled: *scrambled,
                }
            }
            EsOutControlCmd::SetEs(id) => DownstreamControlCmd::SetEs(resolve_opt(*id)),
            EsOutControlCmd::UnsetEs(id) => DownstreamControlCmd::UnsetEs(resolve_opt(*id)),
            EsOutControlCmd::RestartEs(id) => DownstreamControlCmd::RestartEs(resolve_opt(*id)),
            EsOutControlCmd::SetEsDefault(id) => {
                DownstreamControlCmd::SetEsDefault(resolve_opt(*id))
            }
            EsOutControlCmd::SetEsCatPolicy { category, policy } => {
                DownstreamControlCmd::SetEsCatPolicy {
                    category: *category,
                    policy: *policy,
                }
            }
            EsOutControlCmd::SetEsState { es_id, enabled } => DownstreamControlCmd::SetEsState {
                es: resolve_req(*es_id)?,
                enabled: *enabled,
            },
            EsOutControlCmd::SetEsFmt { es_id, fmt } => DownstreamControlCmd::SetEsFmt {
                es: resolve_req(*es_id)?,
                fmt: fmt.clone(),
            },
        };
        drop(table);
        self.backend.control_cmd(source, &ds_cmd)
    }

    fn execute_priv_control(
        &self,
        source: Option<InputSourceId>,
        cmd: &EsOutPrivControlCmd,
    ) -> VlcResult<()> {
        self.backend.priv_control_cmd(source, cmd)
    }

    fn execute_cmd(&self, cmd: TsCmd) {
        match cmd.payload {
            TsCmdPayload::Add { source, es_id, fmt } => {
                let _ = self.execute_add(source, es_id, &fmt);
            }
            TsCmdPayload::Send { es_id, frame } => {
                let _ = self.execute_send(es_id, frame);
            }
            TsCmdPayload::Del { es_id } => {
                self.execute_del(es_id);
            }
            TsCmdPayload::Control { source, cmd } => {
                let _ = self.execute_control(source, &cmd);
            }
            TsCmdPayload::PrivControl { source, cmd } => {
                let _ = self.execute_priv_control(source, &cmd);
            }
        }
    }
}

/// Active background timeshift worker (`ts_thread_t`).
struct TsThread {
    shared: Arc<(Mutex<TsWorkerState>, Condvar)>,
    done_signal: Arc<(Mutex<bool>, Condvar)>,
    stopped: AtomicBool,
    handle: Option<JoinHandle<()>>,
}

impl TsThread {
    #[allow(clippy::too_many_arguments)]
    fn start(
        config: EsOutTimeshiftConfig,
        executor: Arc<CommandExecutor>,
        input: Arc<dyn TimeshiftInputHost>,
        paused: bool,
        rate_source: f32,
        rate: f32,
    ) -> VlcResult<Self> {
        let pause_date = if paused { Some(vlc_tick_now()) } else { None };
        let timing = TsTimingState::new(paused, pause_date, rate_source, rate);

        let shared = Arc::new((
            Mutex::new(TsWorkerState {
                config,
                timing,
                storages: VecDeque::new(),
                done: false,
                storage_error_warned: false,
            }),
            Condvar::new(),
        ));
        let done_signal = Arc::new((Mutex::new(false), Condvar::new()));

        let worker_shared = Arc::clone(&shared);
        let worker_done = Arc::clone(&done_signal);
        let worker_exec = Arc::clone(&executor);
        let worker_input = Arc::clone(&input);

        let handle = thread::Builder::new()
            .name(TIMESHIFT_THREAD_NAME.to_string())
            .spawn(move || {
                ts_run_loop(worker_shared, worker_done, worker_exec, worker_input);
            })
            .map_err(|e| VlcError::Generic(format!("cannot create timeshift thread: {e}")))?;

        Ok(Self {
            shared,
            done_signal,
            stopped: AtomicBool::new(false),
            handle: Some(handle),
        })
    }

    fn push_cmd(&self, cmd: TsCmd, input: &dyn TimeshiftInputHost) {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock.lock().expect("ts worker lock poisoned");
        let _ = guard.push_cmd_locked(cmd, input);
        cvar.notify_one();
    }

    fn has_cmd(&self) -> bool {
        let (lock, _) = &*self.shared;
        let guard = lock.lock().expect("ts worker lock poisoned");
        !guard.is_storage_empty()
    }

    fn is_unused(&self) -> bool {
        let (lock, _) = &*self.shared;
        let guard = lock.lock().expect("ts worker lock poisoned");
        guard.is_unused()
    }

    fn change_pause(
        &self,
        backend: &dyn EsOutBackend,
        source_paused: bool,
        paused: bool,
        date: VlcTick,
    ) -> VlcResult<()> {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock.lock().expect("ts worker lock poisoned");

        let res = if paused {
            if source_paused {
                return Err(VlcError::InvalidArg(
                    "source_paused must be false when pausing timeshift".into(),
                ));
            }
            backend.priv_control_sync(
                None,
                &EsOutPrivQuery::SetPauseState {
                    source_paused: true,
                    paused: true,
                    date,
                },
            )
        } else {
            backend.priv_control_sync(
                None,
                &EsOutPrivQuery::SetPauseState {
                    source_paused: false,
                    paused: false,
                    date,
                },
            )
        };

        if res.is_ok() {
            guard.timing.on_pause_changed(paused, date);
            cvar.notify_one();
        }
        res.map(|_| ())
    }

    fn change_rate(
        &self,
        backend: &dyn EsOutBackend,
        src_rate: f32,
        rate: f32,
    ) -> VlcResult<()> {
        let (lock, _) = &*self.shared;
        let mut guard = lock.lock().expect("ts worker lock poisoned");
        guard.timing.on_rate_changed(src_rate, rate);
        backend
            .priv_control_sync(
                None,
                &EsOutPrivQuery::SetRate {
                    src_rate: rate,
                    rate,
                },
            )
            .map(|_| ())
    }

    fn stop(&mut self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        {
            let (done_lock, done_cvar) = &*self.done_signal;
            let mut d = done_lock.lock().expect("done_signal lock poisoned");
            *d = true;
            done_cvar.notify_all();
        }
        {
            let (lock, cvar) = &*self.shared;
            let mut guard = lock.lock().expect("ts worker lock poisoned");
            guard.done = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let (lock, _) = &*self.shared;
        let mut guard = lock.lock().expect("ts worker lock poisoned");
        while guard.pop_cmd_locked(true).is_some() {}
        guard.storages.clear();
    }
}

impl Drop for TsThread {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Worker loop (`TsRun`) executing spooled commands at the paced deadline.
fn ts_run_loop(
    shared: Arc<(Mutex<TsWorkerState>, Condvar)>,
    done_signal: Arc<(Mutex<bool>, Condvar)>,
    executor: Arc<CommandExecutor>,
    input: Arc<dyn TimeshiftInputHost>,
) {
    let (lock, cvar) = &*shared;
    let mut guard = lock.lock().expect("ts worker lock poisoned");

    while !guard.done {
        let buffering = matches!(
            executor
                .backend
                .priv_control_sync(None, &EsOutPrivQuery::GetBuffering),
            Ok(EsOutPrivReply::Bool(true))
        );

        let cmd = if guard.timing.paused && !buffering {
            None
        } else {
            guard.pop_cmd_locked(false)
        };

        let Some(cmd) = cmd else {
            guard = cvar.wait(guard).expect("ts worker lock poisoned");
            continue;
        };

        let step = guard.timing.advance_for_cmd(cmd.date, buffering);
        if let Some(reset_rate) = step.auto_reset_rate {
            input.log(
                TimeshiftLogLevel::Warn,
                &format!("es out timeshift: auto reset rate to {reset_rate}"),
            );
            if executor
                .backend
                .priv_control_sync(
                    None,
                    &EsOutPrivQuery::SetRate {
                        src_rate: reset_rate,
                        rate: reset_rate,
                    },
                )
                .is_ok()
            {
                input.push_rate_reset(reset_rate);
            }
        }

        drop(guard);

        // Regulate command replay speed (`vlc_sem_timedwait(&p_ts->done, i_deadline)`).
        if wait_until_tick_or_done(&done_signal, step.deadline) {
            return;
        }

        executor.execute_cmd(cmd);

        guard = lock.lock().expect("ts worker lock poisoned");
    }
}

/// Waits until `deadline` (in `vlc_tick_now()` units) or until `done_signal` becomes `true`.
/// Returns `true` if `done_signal` fired before execution should proceed.
fn wait_until_tick_or_done(done_signal: &(Mutex<bool>, Condvar), deadline: VlcTick) -> bool {
    let (lock, cvar) = done_signal;
    let mut done = lock.lock().expect("done_signal lock poisoned");
    loop {
        if *done {
            return true;
        }
        let now = vlc_tick_now();
        if now >= deadline {
            return false;
        }
        let wait_us = (deadline - now) as u64;
        let (next, _) = cvar
            .wait_timeout(done, Duration::from_micros(wait_us))
            .expect("done_signal lock poisoned");
        done = next;
    }
}

struct TimeshiftInner {
    input: Arc<dyn TimeshiftInputHost>,
    config: EsOutTimeshiftConfig,
    executor: Arc<CommandExecutor>,
    delayed: bool,
    ts: Option<TsThread>,
    input_paused: bool,
    input_paused_source: bool,
    input_rate: f32,
    input_rate_source: f32,
}

impl TimeshiftInner {
    fn ts_start(&mut self) -> VlcResult<()> {
        if self.delayed {
            return Ok(());
        }
        let paused = self.input_paused && !self.input_paused_source;
        let ts = TsThread::start(
            self.config.clone(),
            Arc::clone(&self.executor),
            Arc::clone(&self.input),
            paused,
            self.input_rate_source,
            self.input_rate,
        )?;
        self.ts = Some(ts);
        self.delayed = true;
        Ok(())
    }

    fn ts_auto_stop(&mut self) {
        if !self.delayed {
            return;
        }
        let unused = self.ts.as_ref().is_some_and(TsThread::is_unused);
        if !unused {
            return;
        }
        self.input
            .log(TimeshiftLogLevel::Warn, "es out timeshift: auto stop");
        if let Some(mut ts) = self.ts.take() {
            ts.stop();
        }
        self.delayed = false;
    }

    fn ts_stop(&mut self) {
        if let Some(mut ts) = self.ts.take() {
            ts.stop();
        }
        self.delayed = false;
    }
}

/// Timeshift `es_out` proxy (`struct es_out_timeshift`).
///
/// Wraps a downstream [`EsOutBackend`] and transparently buffers commands and media frames
/// whenever playback pauses or diverges from the input's native pace.
pub struct EsOutTimeshift {
    inner: Mutex<TimeshiftInner>,
}

impl EsOutTimeshift {
    /// Creates a new timeshift proxy (`input_EsOutTimeshiftNew`).
    pub fn new(
        input: Arc<dyn TimeshiftInputHost>,
        backend: Arc<dyn EsOutBackend>,
        rate: f32,
        config: EsOutTimeshiftConfig,
    ) -> Self {
        input.log(
            TimeshiftLogLevel::Debug,
            &format!(
                "using timeshift granularity of {} MiB",
                config.tmp_size_max / (1024 * 1024)
            ),
        );
        if let Some(ref p) = config.tmp_path {
            input.log(
                TimeshiftLogLevel::Debug,
                &format!("using timeshift path: {}", p.display()),
            );
        } else {
            input.log(TimeshiftLogLevel::Debug, "using default timeshift path");
        }

        let executor = Arc::new(CommandExecutor::new(backend));
        Self {
            inner: Mutex::new(TimeshiftInner {
                input,
                config,
                executor,
                delayed: false,
                ts: None,
                input_paused: false,
                input_paused_source: false,
                input_rate: rate,
                input_rate_source: rate,
            }),
        }
    }

    /// Returns whether the timeshift buffer thread is currently active (`b_delayed`).
    pub fn is_delayed(&self) -> bool {
        self.inner.lock().expect("timeshift lock poisoned").delayed
    }

    /// Returns the configured maximum segment file size in bytes.
    pub fn tmp_size_max(&self) -> usize {
        self.inner
            .lock()
            .expect("timeshift lock poisoned")
            .config
            .tmp_size_max
    }

    /// Returns the configured temporary spool directory, if explicitly set.
    pub fn tmp_path(&self) -> Option<PathBuf> {
        self.inner
            .lock()
            .expect("timeshift lock poisoned")
            .config
            .tmp_path
            .clone()
    }

    /// Registers a new elementary stream (`Add`).
    pub fn add(
        &self,
        source: Option<InputSourceId>,
        fmt: TsEsFormat,
    ) -> VlcResult<TsEsId> {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_auto_stop();

        let es_id = inner.executor.register_es();
        if inner.delayed {
            let cmd = TsCmd {
                date: vlc_tick_now(),
                payload: TsCmdPayload::Add { source, es_id, fmt },
            };
            if let Some(ref ts) = inner.ts {
                ts.push_cmd(cmd, inner.input.as_ref());
            }
            Ok(es_id)
        } else {
            if let Err(e) = inner.executor.execute_add(source, es_id, &fmt) {
                inner.executor.execute_del(es_id);
                return Err(e);
            }
            Ok(es_id)
        }
    }

    /// Sends a frame/block for an elementary stream (`Send`).
    pub fn send(&self, es_id: TsEsId, frame: VlcFrame) -> VlcResult<()> {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_auto_stop();

        if inner.delayed {
            let cmd = TsCmd {
                date: vlc_tick_now(),
                payload: TsCmdPayload::Send {
                    es_id,
                    frame: Some(frame),
                },
            };
            if let Some(ref ts) = inner.ts {
                ts.push_cmd(cmd, inner.input.as_ref());
            }
            Ok(())
        } else {
            inner.executor.execute_send(es_id, Some(frame))
        }
    }

    /// Deletes an elementary stream (`Del`).
    pub fn del(&self, es_id: TsEsId) {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_auto_stop();

        if inner.delayed {
            let cmd = TsCmd {
                date: vlc_tick_now(),
                payload: TsCmdPayload::Del { es_id },
            };
            if let Some(ref ts) = inner.ts {
                ts.push_cmd(cmd, inner.input.as_ref());
            }
        } else {
            inner.executor.execute_del(es_id);
        }
    }

    /// Executes a queueable `es_out` control command (`ControlLocked` pass-through branch).
    pub fn control(
        &self,
        source: Option<InputSourceId>,
        cmd: EsOutControlCmd,
    ) -> VlcResult<()> {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_auto_stop();

        if inner.delayed {
            let ts_cmd = TsCmd {
                date: vlc_tick_now(),
                payload: TsCmdPayload::Control { source, cmd },
            };
            if let Some(ref ts) = inner.ts {
                ts.push_cmd(ts_cmd, inner.input.as_ref());
            }
            Ok(())
        } else {
            inner.executor.execute_control(source, &cmd)
        }
    }

    /// Executes a synchronous `es_out` query (`ControlLocked` immediate branch).
    pub fn control_sync(
        &self,
        source: Option<InputSourceId>,
        query: EsOutSyncQuery,
    ) -> VlcResult<EsOutSyncReply> {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_auto_stop();

        match query {
            EsOutSyncQuery::GetEsState { es_id } => {
                if inner.delayed {
                    Ok(EsOutSyncReply::Bool(true))
                } else {
                    let ds = inner.executor.resolve_es(es_id)?;
                    inner
                        .executor
                        .backend
                        .control_sync(source, &DownstreamSyncQuery::GetEsState { es: ds })
                }
            }
            EsOutSyncQuery::IsEmpty => {
                if inner.delayed && inner.ts.as_ref().is_some_and(TsThread::has_cmd) {
                    Ok(EsOutSyncReply::Bool(false))
                } else {
                    inner
                        .executor
                        .backend
                        .control_sync(source, &DownstreamSyncQuery::IsEmpty)
                }
            }
            EsOutSyncQuery::VoutSetMouseEvent { es_id, event } => {
                let ds = inner.executor.resolve_es(es_id)?;
                inner.executor.backend.control_sync(
                    source,
                    &DownstreamSyncQuery::VoutSetMouseEvent { es: ds, event },
                )
            }
            EsOutSyncQuery::VoutAddOverlay { es_id, overlay } => {
                let ds = inner.executor.resolve_es(es_id)?;
                inner.executor.backend.control_sync(
                    source,
                    &DownstreamSyncQuery::VoutAddOverlay { es: ds, overlay },
                )
            }
            EsOutSyncQuery::VoutDelOverlay { es_id, channel } => {
                let ds = inner.executor.resolve_es(es_id)?;
                inner.executor.backend.control_sync(
                    source,
                    &DownstreamSyncQuery::VoutDelOverlay { es: ds, channel },
                )
            }
            EsOutSyncQuery::SpuSetHighlight { es_id, highlight } => {
                let ds = inner.executor.resolve_es(es_id)?;
                inner.executor.backend.control_sync(
                    source,
                    &DownstreamSyncQuery::SpuSetHighlight {
                        es: ds,
                        highlight,
                    },
                )
            }
            EsOutSyncQuery::PostSubnode { node } => inner
                .executor
                .backend
                .control_sync(source, &DownstreamSyncQuery::PostSubnode { node }),
        }
    }

    /// Executes a queueable private `es_out` control command (`PrivControlLocked` pass-through branch).
    pub fn priv_control(
        &self,
        source: Option<InputSourceId>,
        cmd: EsOutPrivControlCmd,
    ) -> VlcResult<()> {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_auto_stop();

        if inner.delayed {
            let ts_cmd = TsCmd {
                date: vlc_tick_now(),
                payload: TsCmdPayload::PrivControl { source, cmd },
            };
            if let Some(ref ts) = inner.ts {
                ts.push_cmd(ts_cmd, inner.input.as_ref());
            }
            Ok(())
        } else {
            inner.executor.execute_priv_control(source, &cmd)
        }
    }

    /// Executes a synchronous/stateful private `es_out` query (`PrivControlLocked` immediate branch).
    pub fn priv_control_sync(
        &self,
        source: Option<InputSourceId>,
        query: EsOutPrivQuery,
    ) -> VlcResult<EsOutPrivReply> {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_auto_stop();

        match query {
            EsOutPrivQuery::GetWakeUp => {
                if inner.delayed {
                    if inner.input.can_pace_control() {
                        return Err(VlcError::Generic(
                            "delayed timeshift invariant violated: input has pace control".into(),
                        ));
                    }
                    Ok(EsOutPrivReply::Tick(0))
                } else {
                    inner
                        .executor
                        .backend
                        .priv_control_sync(source, &EsOutPrivQuery::GetWakeUp)
                }
            }
            EsOutPrivQuery::GetBuffering => {
                if inner.delayed {
                    Ok(EsOutPrivReply::Bool(true))
                } else {
                    inner
                        .executor
                        .backend
                        .priv_control_sync(source, &EsOutPrivQuery::GetBuffering)
                }
            }
            EsOutPrivQuery::SetPauseState {
                source_paused,
                paused,
                date,
            } => {
                let res = if !inner.delayed && (source_paused == paused) {
                    inner
                        .executor
                        .backend
                        .priv_control_sync(
                            source,
                            &EsOutPrivQuery::SetPauseState {
                                source_paused,
                                paused,
                                date,
                            },
                        )
                        .map(|_| ())
                } else if !inner.input.can_pace_control() {
                    if !inner.delayed {
                        inner.ts_start()?;
                    }
                    if let Some(ref ts) = inner.ts {
                        ts.change_pause(
                            inner.executor.backend.as_ref(),
                            source_paused,
                            paused,
                            date,
                        )
                    } else {
                        Err(VlcError::Generic("timeshift worker not running".into()))
                    }
                } else {
                    inner.input.log(
                        TimeshiftLogLevel::Error,
                        "EsOutTimeshift does not work with streams that have pace control",
                    );
                    Err(VlcError::Generic(
                        "EsOutTimeshift does not work with streams that have pace control".into(),
                    ))
                };

                if res.is_ok() {
                    inner.input_paused_source = source_paused;
                    inner.input_paused = paused;
                }
                res.map(|()| EsOutPrivReply::Unit)
            }
            EsOutPrivQuery::SetRate { src_rate, rate } => {
                let res = if !inner.delayed && src_rate == rate {
                    inner
                        .executor
                        .backend
                        .priv_control_sync(source, &EsOutPrivQuery::SetRate { src_rate, rate })
                        .map(|_| ())
                } else if !inner.input.can_pace_control() {
                    if !inner.delayed {
                        inner.ts_start()?;
                    }
                    if let Some(ref ts) = inner.ts {
                        ts.change_rate(inner.executor.backend.as_ref(), src_rate, rate)
                    } else {
                        Err(VlcError::Generic("timeshift worker not running".into()))
                    }
                } else {
                    inner.input.log(
                        TimeshiftLogLevel::Error,
                        "EsOutTimeshift does not work with streams that have pace control",
                    );
                    Err(VlcError::Generic(
                        "EsOutTimeshift does not work with streams that have pace control".into(),
                    ))
                };

                if res.is_ok() {
                    inner.input_rate_source = src_rate;
                    inner.input_rate = rate;
                }
                res.map(|()| EsOutPrivReply::Unit)
            }
            other @ (EsOutPrivQuery::SetRebufferState { .. }
            | EsOutPrivQuery::ResetPcrFramePrev { .. }
            | EsOutPrivQuery::SetFrameNext
            | EsOutPrivQuery::SetFramePrevious
            | EsOutPrivQuery::GetGroupForced
            | EsOutPrivQuery::FadeOut) => inner.executor.backend.priv_control_sync(source, &other),
        }
    }

    /// Stops any active timeshift worker and deletes all remaining ES handles (`Destroy`).
    pub fn destroy(&self) {
        let mut inner = self.inner.lock().expect("timeshift lock poisoned");
        inner.ts_stop();
        let remaining = {
            let table = inner
                .executor
                .es_table
                .lock()
                .expect("es_table lock poisoned");
            table.all_ids()
        };
        for es_id in remaining {
            inner.executor.execute_del(es_id);
        }
    }
}

impl Drop for EsOutTimeshift {
    fn drop(&mut self) {
        self.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackendState {
        next_ds_id: u64,
        added: Vec<(DownstreamEsId, TsEsFormat)>,
        sent: Vec<(DownstreamEsId, VlcFrame)>,
        deleted: Vec<DownstreamEsId>,
        controls: Vec<DownstreamControlCmd>,
        priv_controls: Vec<EsOutPrivControlCmd>,
        buffering: bool,
        paused: bool,
        rate: f32,
        rate_source: f32,
    }

    struct MockBackend {
        state: Mutex<MockBackendState>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                state: Mutex::new(MockBackendState {
                    next_ds_id: 1,
                    added: Vec::new(),
                    sent: Vec::new(),
                    deleted: Vec::new(),
                    controls: Vec::new(),
                    priv_controls: Vec::new(),
                    buffering: false,
                    paused: false,
                    rate: 1.0,
                    rate_source: 1.0,
                }),
            }
        }
    }

    impl EsOutBackend for MockBackend {
        fn add(
            &self,
            _source: Option<InputSourceId>,
            fmt: &TsEsFormat,
        ) -> VlcResult<DownstreamEsId> {
            let mut st = self.state.lock().unwrap();
            let id = DownstreamEsId(st.next_ds_id);
            st.next_ds_id += 1;
            st.added.push((id, fmt.clone()));
            Ok(id)
        }

        fn send(&self, es: DownstreamEsId, frame: VlcFrame) -> VlcResult<()> {
            self.state.lock().unwrap().sent.push((es, frame));
            Ok(())
        }

        fn del(&self, es: DownstreamEsId) {
            self.state.lock().unwrap().deleted.push(es);
        }

        fn control_cmd(
            &self,
            _source: Option<InputSourceId>,
            cmd: &DownstreamControlCmd,
        ) -> VlcResult<()> {
            self.state.lock().unwrap().controls.push(cmd.clone());
            Ok(())
        }

        fn control_sync(
            &self,
            _source: Option<InputSourceId>,
            query: &DownstreamSyncQuery,
        ) -> VlcResult<EsOutSyncReply> {
            match query {
                DownstreamSyncQuery::IsEmpty => Ok(EsOutSyncReply::Bool(true)),
                DownstreamSyncQuery::GetEsState { .. } => Ok(EsOutSyncReply::Bool(false)),
                _ => Ok(EsOutSyncReply::Unit),
            }
        }

        fn priv_control_cmd(
            &self,
            _source: Option<InputSourceId>,
            cmd: &EsOutPrivControlCmd,
        ) -> VlcResult<()> {
            self.state.lock().unwrap().priv_controls.push(cmd.clone());
            Ok(())
        }

        fn priv_control_sync(
            &self,
            _source: Option<InputSourceId>,
            query: &EsOutPrivQuery,
        ) -> VlcResult<EsOutPrivReply> {
            let mut st = self.state.lock().unwrap();
            match query {
                EsOutPrivQuery::GetWakeUp => Ok(EsOutPrivReply::Tick(42)),
                EsOutPrivQuery::GetBuffering => Ok(EsOutPrivReply::Bool(st.buffering)),
                EsOutPrivQuery::SetPauseState { paused, .. } => {
                    st.paused = *paused;
                    Ok(EsOutPrivReply::Unit)
                }
                EsOutPrivQuery::SetRate { src_rate, rate } => {
                    st.rate_source = *src_rate;
                    st.rate = *rate;
                    Ok(EsOutPrivReply::Unit)
                }
                _ => Ok(EsOutPrivReply::Unit),
            }
        }
    }

    #[test]
    fn granularity_clamping_matches_vlc_defaults() {
        let def = EsOutTimeshiftConfig::with_granularity_mib(-1, None);
        assert_eq!(def.tmp_size_max, 50 * 1024 * 1024);

        let zero = EsOutTimeshiftConfig::with_granularity_mib(0, None);
        assert_eq!(zero.tmp_size_max, 1 * 1024 * 1024);

        let custom = EsOutTimeshiftConfig::with_granularity_mib(8, Some(PathBuf::from("/tmp/ts/")));
        assert_eq!(custom.tmp_size_max, 8 * 1024 * 1024);
        assert_eq!(custom.tmp_path, Some(PathBuf::from("/tmp/ts")));
    }

    #[test]
    fn ts_storage_spools_frames_to_disk_and_cleans_up() {
        let mut storage = TsStorage::new(None, 4096, 16).expect("storage creation");
        let path = storage.file_path().to_path_buf();
        assert!(path.exists());

        let mut frame = VlcFrame::new(vec![0xAA, 0xBB, 0xCC, 0xDD]);
        frame.pts = vlc_tick_from_ms(1234);
        frame.dts = vlc_tick_from_ms(1200);
        frame.length = vlc_tick_from_ms(40);
        frame.flags = 0x10;
        frame.nb_samples = 960;

        storage
            .push_cmd(
                TsCmd {
                    date: 500,
                    payload: TsCmdPayload::Send {
                        es_id: TsEsId(7),
                        frame: Some(frame.clone()),
                    },
                },
                true,
            )
            .unwrap();
        storage
            .push_cmd(
                TsCmd {
                    date: 600,
                    payload: TsCmdPayload::Control {
                        source: None,
                        cmd: EsOutControlCmd::SetPcr(999),
                    },
                },
                true,
            )
            .unwrap();

        assert_eq!(storage.len(), 2);
        assert!(!storage.is_empty());
        assert_eq!(storage.file_size(), (SPOOLED_FRAME_HEADER_BYTES + 4) as u64);

        let first = storage.pop_cmd(false).expect("first cmd");
        assert_eq!(first.date, 500);
        match first.payload {
            TsCmdPayload::Send { es_id, frame: got } => {
                assert_eq!(es_id, TsEsId(7));
                assert_eq!(got, Some(frame));
            }
            other => panic!("unexpected payload: {other:?}"),
        }

        let second = storage.pop_cmd(false).expect("second cmd");
        assert_eq!(
            second.payload,
            TsCmdPayload::Control {
                source: None,
                cmd: EsOutControlCmd::SetPcr(999)
            }
        );
        assert!(storage.is_empty());

        storage.pack();
        assert!(storage.is_full(None));

        drop(storage);
        assert!(!path.exists());
    }

    #[test]
    fn timing_state_computes_pause_rate_and_auto_reset() {
        let mut timing = TsTimingState::new(true, Some(1_000_000), 1.0, 1.0);
        // Unpause 2 seconds later -> cmd_delay = 2_000_000 us
        timing.on_pause_changed(false, 3_000_000);
        assert!(!timing.paused);
        assert_eq!(timing.cmd_delay, 2_000_000);

        // Speed up playback to 2.0x -> rate_delay is negative as time catches up.
        timing.on_rate_changed(1.0, 2.0);
        let step1 = timing.advance_for_cmd(4_000_000, false);
        assert_eq!(step1.auto_reset_rate, None);
        assert_eq!(step1.deadline, 6_000_000);

        // After 5 seconds of media at 2x, rate_delay = 5s/2 - 5s = -2.5s; total = -0.5s < 0 => auto reset!
        let step2 = timing.advance_for_cmd(9_000_000, false);
        assert_eq!(step2.auto_reset_rate, Some(1.0));
        assert_eq!(timing.rate, 1.0);
        assert_eq!(timing.cmd_delay, 0);
        assert_eq!(step2.deadline, 9_000_000);
    }

    #[test]
    fn timeshift_passthrough_pause_and_autostop_flow() {
        let host = Arc::new(DefaultInputHost { pace_control: false });
        let backend = Arc::new(MockBackend::new());
        let ts = EsOutTimeshift::new(
            host,
            Arc::clone(&backend) as Arc<dyn EsOutBackend>,
            1.0,
            EsOutTimeshiftConfig::default(),
        );

        assert!(!ts.is_delayed());

        // Direct pass-through before pause
        let es1 = ts
            .add(
                None,
                TsEsFormat {
                    category: EsCategory::Video,
                    codec: VlcFourcc::from_bytes(*b"h264"),
                    ..TsEsFormat::default()
                },
            )
            .unwrap();
        ts.send(es1, VlcFrame::new(vec![1, 2, 3])).unwrap();
        assert_eq!(backend.state.lock().unwrap().sent.len(), 1);

        // Pause triggers delayed mode when source_paused != paused
        let now = vlc_tick_now();
        ts.priv_control_sync(
            None,
            EsOutPrivQuery::SetPauseState {
                source_paused: false,
                paused: true,
                date: now,
            },
        )
        .unwrap();
        assert!(ts.is_delayed());

        // Delayed queries reflect timeshift state
        assert_eq!(
            ts.priv_control_sync(None, EsOutPrivQuery::GetBuffering)
                .unwrap(),
            EsOutPrivReply::Bool(true)
        );
        assert_eq!(
            ts.priv_control_sync(None, EsOutPrivQuery::GetWakeUp)
                .unwrap(),
            EsOutPrivReply::Tick(0)
        );
        assert_eq!(
            ts.control_sync(None, EsOutSyncQuery::GetEsState { es_id: es1 })
                .unwrap(),
            EsOutSyncReply::Bool(true)
        );

        // Queue a frame while paused -> IsEmpty must report false
        ts.send(es1, VlcFrame::new(vec![4, 5, 6])).unwrap();
        assert_eq!(
            ts.control_sync(None, EsOutSyncQuery::IsEmpty).unwrap(),
            EsOutSyncReply::Bool(false)
        );

        // Unpause and let worker drain, then wait briefly for replay
        ts.priv_control_sync(
            None,
            EsOutPrivQuery::SetPauseState {
                source_paused: false,
                paused: false,
                date: now + 1_000,
            },
        )
        .unwrap();

        for _ in 0..50 {
            if backend.state.lock().unwrap().sent.len() == 2 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(backend.state.lock().unwrap().sent.len(), 2);

        // Subsequent call triggers TsAutoStop now that unpaused & queue empty
        ts.control(None, EsOutControlCmd::SetPcr(vlc_tick_now()))
            .unwrap();
        assert!(!ts.is_delayed());
    }

    #[test]
    fn timeshift_rejects_pace_controlled_streams() {
        let host = Arc::new(DefaultInputHost { pace_control: true });
        let backend = Arc::new(MockBackend::new());
        let ts = EsOutTimeshift::new(
            host,
            backend,
            1.0,
            EsOutTimeshiftConfig::default(),
        );

        let err = ts
            .priv_control_sync(
                None,
                EsOutPrivQuery::SetPauseState {
                    source_paused: false,
                    paused: true,
                    date: vlc_tick_now(),
                },
            )
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!ts.is_delayed());
    }
}
